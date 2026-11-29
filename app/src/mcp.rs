//! MCP: the editor driven by an AI model, over HTTP on this computer.
//!
//! The server speaks the Model Context Protocol's JSON-RPC over one POST
//! endpoint, `/mcp`. Its tools are listed in `app/mcp/tools.json`. Every tool
//! that changes the forms makes the same [`Command`]s the panel makes.
//!
//! **Who may call it.** It starts only when asked for, with `--claude`, and
//! listens on 127.0.0.1 only. Any program on this computer could still
//! reach that address, including one run by another person signed in to
//! it, or one in WSL or a container, so every request must carry a secret
//! that only the user and the AI model's client know, sent as
//! `Authorization: Bearer <secret>`. The secret is kept in the system's own
//! store for secrets ([`crate::secret`]), or in [`SECRET_VARIABLE`] where
//! that is set, and the client asks for it with `--mcp-headers`. Where
//! neither can be had the server does not start, unless `--no-secret` says
//! to start it open, which is logged as a warning each time. A web page open in a browser on
//! this computer could also try to post to it, so a request is refused
//! unless it names this computer as its host, comes from no web origin but
//! a local one, and is JSON (which a page cannot send across origins
//! without asking first). Requests are bounded in size.
//! https://modelcontextprotocol.io/specification/2025-06-18/basic/transports#security-warning
//!
//! **Threads.** A server thread takes requests and answers the protocol's
//! own messages. A tool call is passed to the editor's thread as a [`Call`]
//! and the server thread waits for its answer, so the editor is only ever
//! touched from its own thread.

use crate::editor::{Command, Editor};
use crate::{saves, text};
use brickwright_core::form::{Form, Kind, Setting};
use serde_json::{json, Value};
use std::io::Read;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

/// The largest request body read, in bytes.
const MOST_BYTES: usize = 1 << 20;
/// The environment variable that holds the secret every request carries.
pub const SECRET_VARIABLE: &str = "BRICKWRIGHT_MCP_TOKEN";
/// The fewest characters a secret may have: 32 random characters are far
/// past guessing, one request at a time.
const FEWEST: usize = 32;
/// How long the server thread waits for the editor to answer a tool call.
const PATIENCE: Duration = Duration::from_secs(120);

/// A tool call on its way to the editor's thread.
pub struct Call {
    pub tool: String,
    pub arguments: Value,
    pub answer: Sender<Answer>,
}

/// What a tool gives back.
pub enum Answer {
    Text(String),
    /// A PNG's bytes.
    Picture(Vec<u8>),
    /// Why the tool could not do what was asked.
    Refused(String),
}

/// What a tool asks of the editor's host, beyond changing the forms.
pub enum Outcome {
    Done(Answer),
    /// A picture of the editor, with the panel or without.
    Screenshot {
        panel: bool,
    },
    Quit,
}

/// Starts the server on `port` of this computer (0 for any free port),
/// guarded by the secret (see [`secret`]), or `open` with none. Returns the
/// port it took and where tool calls arrive. `wake` is called from the
/// server thread whenever a call is waiting.
pub fn serve(
    port: u16,
    open: bool,
    wake: impl Fn() + Send + 'static,
) -> Result<(u16, Receiver<Call>), String> {
    let secret = match open {
        true => {
            crate::log("warn", "the MCP server is open, with no secret (--no-secret): any program on this computer that can reach 127.0.0.1, including another person's and one in WSL or a container, can drive the editor while it runs. Leave out --no-secret to use the secret kept for it (see docs/mcp.md).");
            None
        }
        false => Some(secret().map_err(|why| format!("the MCP server was not started: {why}"))?),
    };
    serve_with(port, secret, wake)
}

/// The secret requests must carry: the one kept in the system's store,
/// made there the first time, or where the system has no store,
/// [`SECRET_VARIABLE`]'s. Or why there is none.
///
/// The store comes first so that the editor and the client's helper agree
/// whatever their environments hold: Claude Code takes variables that look
/// like credentials out of a project helper's environment.
pub fn secret() -> Result<String, String> {
    crate::secret::kept().or_else(|why| match std::env::var(SECRET_VARIABLE).ok() {
        Some(value) => from_variable(value),
        None => Err(format!("{why}. Where the system has no store for secrets, as WSL and servers often have not, set {SECRET_VARIABLE} to a secret of at least {FEWEST} random characters, or on a computer only you use start with --no-secret (see docs/mcp.md)")),
    })
}

/// The headers an AI model's client sends with every request, as JSON:
/// what `--mcp-headers` prints, for Claude Code's `headersHelper`.
pub fn headers() -> Result<String, String> {
    Ok(json!({ "Authorization": format!("Bearer {}", secret()?) }).to_string())
}

/// The secret from [`SECRET_VARIABLE`]'s value: at least [`FEWEST`]
/// characters, none of them a space or a control character. Or why not.
fn from_variable(value: String) -> Result<String, String> {
    let fit = value.chars().count() >= FEWEST && value.bytes().all(|b| b.is_ascii_graphic());
    match fit {
        true => Ok(value),
        false => Err(format!("{SECRET_VARIABLE} is shorter than {FEWEST} characters, or has spaces or other characters a header cannot carry. Make it at least {FEWEST} random characters")),
    }
}

/// Whether `given` is the secret, compared in time that does not depend on
/// where they first differ, so that the time of a refusal does not tell
/// how much of a guess was right.
fn is_secret(given: &[u8], secret: &[u8]) -> bool {
    let differ = given.iter().zip(secret).fold(0, |differ, (a, b)| differ | (a ^ b));
    given.len() == secret.len() && differ == 0
}

/// Starts the server with `secret`, or open with none (see [`serve`]).
fn serve_with(
    port: u16,
    secret: Option<String>,
    wake: impl Fn() + Send + 'static,
) -> Result<(u16, Receiver<Call>), String> {
    let server = tiny_http::Server::http(("127.0.0.1", port)).map_err(|e| {
        format!("the MCP server could not listen on port {port} ({e}). Give --port another number, or 0 for any free port.")
    })?;
    let port = server.server_addr().to_ip().map_or(port, |address| address.port());
    let (calls, arriving) = channel();
    std::thread::spawn(move || {
        for mut request in server.incoming_requests() {
            let (status, body) = match received(&mut request, port, secret.as_deref()) {
                Err((status, why)) => (status, json!({ "error": why }).to_string()),
                Ok(message) => match reply(&message, &calls, &wake) {
                    Some(reply) => (200, reply.to_string()),
                    // A notification has no answer.
                    None => (202, String::new()),
                },
            };
            let json = tiny_http::Header::from_bytes("Content-Type", "application/json")
                .expect("a fixed header");
            let _ = request.respond(
                tiny_http::Response::from_string(body).with_status_code(status).with_header(json),
            );
        }
    });
    Ok((port, arriving))
}

/// A request's JSON, or the HTTP status and reason it is refused with.
fn received(
    request: &mut tiny_http::Request,
    port: u16,
    secret: Option<&str>,
) -> Result<Value, (u16, String)> {
    // The secret as it was sent: its case matters, so it is not lowered.
    let bearer = request
        .headers()
        .iter()
        .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case("authorization"))
        .and_then(|h| h.value.as_str().strip_prefix("Bearer "))
        .map(|given| given.as_bytes().to_vec());
    let header = |name: &str| {
        request
            .headers()
            .iter()
            .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name))
            .map(|h| h.value.as_str().to_ascii_lowercase())
    };
    let local = |host: &str| {
        let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
        ["127.0.0.1", "localhost"].contains(&name)
    };
    if *request.method() != tiny_http::Method::Post || request.url() != "/mcp" {
        return Err((404, "post JSON-RPC to /mcp".into()));
    }
    if !header("host").is_some_and(|host| local(&host)) {
        return Err((
            403,
            format!("the request must name this computer as its host (127.0.0.1:{port})"),
        ));
    }
    if header("origin").is_some_and(|origin| !local(origin.trim_start_matches("http://"))) {
        return Err((403, "requests from web pages are refused".into()));
    }
    let carried = |secret: &str| bearer.is_some_and(|given| is_secret(&given, secret.as_bytes()));
    if !secret.is_none_or(carried) {
        let why = format!(
            "the request must carry the secret in {SECRET_VARIABLE} as an Authorization: Bearer header"
        );
        return Err((401, why));
    }
    if !header("content-type").is_some_and(|kind| kind.starts_with("application/json")) {
        return Err((415, "the body must be application/json".into()));
    }
    if request.body_length().is_none_or(|length| length > MOST_BYTES) {
        return Err((
            413,
            format!("the body must say its length, and be at most {MOST_BYTES} bytes"),
        ));
    }
    let mut body = String::new();
    request
        .as_reader()
        .take(MOST_BYTES as u64)
        .read_to_string(&mut body)
        .map_err(|e| (400, format!("the body could not be read ({e})")))?;
    serde_json::from_str(&body).map_err(|e| (400, format!("the body is not JSON ({e})")))
}

/// The answer to one JSON-RPC message, or `None` if it is a notification.
fn reply(message: &Value, calls: &Sender<Call>, wake: &impl Fn()) -> Option<Value> {
    let id = message.get("id")?.clone();
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    let result = match message.get("method").and_then(Value::as_str).unwrap_or("") {
        "initialize" => Ok(json!({
            // The protocol version the client asked for is the one spoken:
            // only its basic messages are used, which every version has.
            "protocolVersion": params.get("protocolVersion").cloned().unwrap_or(json!("2025-06-18")),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "brickwright", "version": env!("CARGO_PKG_VERSION") },
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools() })),
        "tools/call" => {
            let tool = params.get("name").and_then(Value::as_str).unwrap_or("").to_string();
            let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
            let (answer, waiting) = channel();
            let sent = calls.send(Call { tool, arguments, answer }).is_ok();
            wake();
            let answer = match waiting.recv_timeout(PATIENCE) {
                Ok(answer) if sent => answer,
                _ => Answer::Refused("the editor did not answer; it may be closing.".into()),
            };
            Ok(match answer {
                Answer::Text(text) => {
                    json!({ "content": [{ "type": "text", "text": text }], "isError": false })
                }
                Answer::Refused(why) => {
                    json!({ "content": [{ "type": "text", "text": why }], "isError": true })
                }
                Answer::Picture(png) => {
                    use base64::Engine;
                    let data = base64::engine::general_purpose::STANDARD.encode(png);
                    json!({ "content": [{ "type": "image", "data": data, "mimeType": "image/png" }], "isError": false })
                }
            })
        }
        other => Err(
            json!({ "code": -32601, "message": format!("{other} is not a method this server has") }),
        ),
    };
    Some(match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err(error) => json!({ "jsonrpc": "2.0", "id": id, "error": error }),
    })
}

/// The tools, from `app/mcp/tools.json`, with the forms and their settings
/// written into the descriptions from the settings tables: a new form or
/// setting is listed here with no change to the JSON.
pub fn tools() -> Value {
    let mut tools: Value =
        serde_json::from_str(include_str!("../mcp/tools.json")).expect("tools.json parses");
    let mut forms = String::from(" The forms and their settings:");
    for key in Form::KEYS {
        let form = Form::new(key).expect("a listed form");
        forms += &format!(" {key} ({}):", text::form_help(key));
        for setting in form.settings() {
            let range = match setting.kind {
                Kind::Whole { min, max }
                | Kind::Unseen { min, max }
                | Kind::Plus { min, max, .. } => {
                    format!("a whole number from {min} to {max}, usually {}", setting.usual)
                }
                Kind::Choice(words) => format!(
                    "one of \"{}\", usually \"{}\"",
                    words.join("\", \""),
                    words[setting.usual as usize]
                ),
                Kind::Flag => format!("true or false, usually {}", setting.usual != 0),
            };
            forms +=
                &format!(" {} ({range}): {}", setting.key, text::setting(key, setting.key, "help"));
        }
    }
    for tool in tools.as_array_mut().into_iter().flatten() {
        if ["add_form", "update_form"].contains(&tool["name"].as_str().unwrap_or("")) {
            let described = format!("{}{forms}", tool["description"].as_str().unwrap_or(""));
            tool["description"] = json!(described);
        }
    }
    tools
}

/// Carries out a tool on the editor. Changes to the forms are made here;
/// what needs the card or the program's loop is handed back as an
/// [`Outcome`] for the host to do.
pub fn call(editor: &mut Editor, tool: &str, arguments: &Value) -> Outcome {
    let done = match tool {
        "get_workspace" => keys(arguments, &[]).map(|_| workspace(editor).to_string()),
        "add_form" => add(editor, arguments),
        "update_form" => update(editor, arguments),
        "update_grid" => update_grid(editor, arguments),
        "remove_form" => keys(arguments, &["id"]).and_then(|_| {
            let id = id(arguments)?;
            editor.apply(Command::Remove { id })?;
            Ok(format!("Removed form {id}."))
        }),
        "undo" | "redo" => keys(arguments, &[]).and_then(|_| {
            let (command, able) = if tool == "undo" {
                (Command::Undo, editor.can_undo())
            } else {
                (Command::Redo, editor.can_redo())
            };
            editor.apply(command)?;
            Ok(if able { format!("Done: {tool}.") } else { format!("There is nothing to {tool}.") })
        }),
        "screenshot" => match keys(arguments, &["panel"]) {
            Ok(_) => {
                return Outcome::Screenshot { panel: arguments["panel"].as_bool().unwrap_or(false) }
            }
            Err(why) => Err(why),
        },
        "quit" => return Outcome::Quit,
        other => Err(format!("{other} is not a tool. See tools/list.")),
    };
    Outcome::Done(done.map_or_else(Answer::Refused, Answer::Text))
}

fn keys(arguments: &Value, allowed: &[&str]) -> Result<(), String> {
    saves::keys(arguments, "the arguments", allowed).map(|_| ())
}

fn id(arguments: &Value) -> Result<u32, String> {
    arguments["id"]
        .as_u64()
        .and_then(|id| u32::try_from(id).ok())
        .ok_or_else(|| "id should be a form's id, a whole number.".into())
}

/// The workspace as JSON: the document as a save holds it, and what a save
/// does not hold.
fn workspace(editor: &Editor) -> Value {
    let mut workspace = saves::to_json(&editor.document);
    workspace["selected"] = json!(editor.selected);
    workspace["bricks"] = json!(editor.build().len() - editor.backdrop.len());
    workspace
}

fn add(editor: &mut Editor, arguments: &Value) -> Result<String, String> {
    keys(arguments, &["form", "grid", "at", "quarter", "flip", "colour", "material", "settings"])?;
    let form = arguments["form"].as_str().ok_or("form should be the kind of form, as a word.")?;
    let at = match arguments.get("at") {
        None => None,
        Some(at) => Some(saves::place(at).ok_or("at should be three whole numbers: x, y, z.")?),
    };
    let grid = match arguments.get("grid") {
        None => None,
        Some(grid) => Some(grid_id(grid)?),
    };
    // Adding the form and setting it up are one step of undo, and a call
    // does all it was asked or nothing.
    let (id, before) = editor.all_or_nothing(|editor| {
        let id = editor
            .apply(Command::Add { form: form.into(), grid, at })?
            .expect("an added form has an id");
        let before = editor.document.get(id).expect("just added").form;
        for command in changes(editor, id, arguments)? {
            editor.apply_more(command)?;
        }
        Ok((id, before))
    })?;
    Ok(format!("Added form {id}.{}", settled(editor, id, before, arguments)))
}

fn update(editor: &mut Editor, arguments: &Value) -> Result<String, String> {
    keys(
        arguments,
        &["id", "at", "quarter", "flip", "own_grid", "colour", "material", "settings"],
    )?;
    let id = id(arguments)?;
    let mut commands = changes(editor, id, arguments)?;
    let before = editor.document.get(id).expect("found by changes").form;
    if let Some(at) = arguments.get("at") {
        let at = saves::place(at).ok_or("at should be three whole numbers: x, y, z.")?;
        commands.push(Command::Move { id, at });
    }
    match arguments.get("own_grid").map(Value::as_bool) {
        None | Some(Some(false)) => {}
        Some(Some(true)) => commands.push(Command::OwnGrid { id }),
        Some(None) => return Err("own_grid should be true or false.".into()),
    }
    one_step(editor, commands)?;
    Ok(format!("Changed form {id}.{}", settled(editor, id, before, arguments)))
}

fn update_grid(editor: &mut Editor, arguments: &Value) -> Result<String, String> {
    keys(arguments, &["grid", "at", "turn"])?;
    let grid = grid_id(arguments.get("grid").unwrap_or(&Value::Null))?;
    let mut commands = Vec::new();
    // The turn first, then the place, which is exact.
    if let Some(turn) = arguments.get("turn") {
        let turn = saves::turn(turn)
            .ok_or("turn should be four numbers, a quaternion x, y, z, w; 0, 0, 0, 1 is level.")?;
        commands.push(Command::TurnGrid { grid, turn });
    }
    if let Some(at) = arguments.get("at") {
        let at = saves::grid_place(at).ok_or("at should be three numbers: x, y, z.")?;
        commands.push(Command::MoveGrid { grid, at });
    }
    if commands.is_empty() && editor.document.grid(grid).is_none() {
        return Err(format!("there is no grid {grid}. Use a grid from get_workspace."));
    }
    one_step(editor, commands)?;
    Ok(format!("Changed grid {grid}."))
}

/// Carries out commands as one step of undo, all of them or none.
fn one_step(editor: &mut Editor, commands: Vec<Command>) -> Result<(), String> {
    editor.all_or_nothing(|editor| {
        // The first change that changes anything is the step of undo.
        let before = editor.document.clone();
        for command in commands {
            if editor.document == before {
                editor.apply(command)?
            } else {
                editor.apply_more(command)?
            };
        }
        Ok(())
    })
}

fn grid_id(value: &Value) -> Result<u32, String> {
    value
        .as_u64()
        .and_then(|grid| u32::try_from(grid).ok())
        .ok_or_else(|| "grid should be a grid's id, a whole number.".into())
}

/// The commands that set a form's settings, colour and orientation from a
/// call's arguments. Every value is checked here, before any command is made.
fn changes(editor: &Editor, id: u32, arguments: &Value) -> Result<Vec<Command>, String> {
    let form = editor
        .document
        .get(id)
        .ok_or_else(|| format!("there is no form {id}. Use an id from get_workspace."))?
        .form;
    let mut commands = Vec::new();
    if let Some(settings) = arguments.get("settings") {
        // Every setting asked for is set, then the form is settled once.
        let mut shaped = form;
        let settings =
            settings.as_object().ok_or("settings should be an object of settings by key.")?;
        for (key, value) in settings {
            let index = form.index(key).ok_or_else(|| {
                let known: Vec<&str> = form.settings().iter().map(|s| s.key).collect();
                format!(
                    "a {} has no setting {key}. Its settings are: {}.",
                    form.key(),
                    known.join(", ")
                )
            })?;
            let value = saves::value_in(form.settings()[index].kind, value)
                .map_err(|wanted| format!("{key} should be {wanted}."))?;
            shaped.set(index, value);
        }
        commands.push(Command::Shape { id, form: shaped });
    }
    if let Some(colour) = arguments.get("colour") {
        let colour = colour
            .as_str()
            .and_then(saves::colour_in)
            .ok_or("colour should be written as #rrggbb or #rrggbbaa.")?;
        commands.push(Command::Paint { id, colour });
    }
    if let Some(material) = arguments.get("material") {
        use crate::export::{material_name, MATERIALS};
        let known = |material: &u64| (*material as usize) < MATERIALS.len();
        let material = material.as_u64().filter(known).ok_or_else(|| {
            let list: Vec<String> = MATERIALS
                .iter()
                .enumerate()
                .map(|(i, m)| format!("{i} {}", material_name(m.0)))
                .collect();
            format!("material should be one of these numbers: {}.", list.join(", "))
        })?;
        commands.push(Command::Material { id, material: material as u8 });
    }
    if let Some(quarter) = arguments.get("quarter") {
        let quarter = saves::quarter(quarter)
            .ok_or("quarter should be a whole number from 0 to 23; 16 is not turned.")?;
        commands.push(Command::Orient { id, quarter });
    }
    if let Some(value) = arguments.get("flip") {
        let flip = saves::axes_in(value)
            .ok_or("flip should be three of true and false: for x, y and z.")?;
        commands.push(Command::Fold { id, flip });
    }
    Ok(commands)
}

/// What to add to an answer for each setting that was built as something
/// other than was asked: what was asked and what was built, from the one
/// template, and then why that setting of that form is held and how, which
/// is the setting's own `limit` among its words. Whoever drives the editor
/// through these tools sees no picture, so it is told what a person sees.
///
/// A setting that was not named is one asked to stay as it was in
/// `before`: widening a pointed arch can raise it.
fn settled(editor: &Editor, id: u32, before: Form, arguments: &Value) -> String {
    let Some(placed) = editor.document.get(id) else {
        return String::new();
    };
    let form = placed.form;
    let said = |(index, setting): (usize, &Setting)| {
        let value = |form: &Form| saves::value_out(setting.kind, form.get(index));
        let asked =
            arguments["settings"].get(setting.key).cloned().unwrap_or_else(|| value(&before));
        let built = value(&form);
        let words = text::mcp("settled")
            .replace("{why}", &text::setting(form.key(), setting.key, "limit"))
            .replace("{setting}", setting.key)
            .replace("{asked}", &asked.to_string())
            .replace("{built}", &built.to_string());
        (built != asked).then(|| format!(" {words}"))
    };
    form.settings().iter().enumerate().filter_map(said).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn text_of(outcome: Outcome) -> Result<String, String> {
        match outcome {
            Outcome::Done(Answer::Text(text)) => Ok(text),
            Outcome::Done(Answer::Refused(why)) => Err(why),
            _ => panic!("not an answer in words"),
        }
    }

    fn tool(editor: &mut Editor, name: &str, arguments: Value) -> Result<String, String> {
        text_of(call(editor, name, &arguments))
    }

    #[test]
    fn forms_are_added_changed_and_removed_through_the_tools() {
        let mut editor = Editor::default();
        let said = tool(&mut editor, "add_form", json!({"form": "circle", "at": [5, 0, 0], "colour": "#ff0000", "settings": {"radius": 40, "depth": 4}})).unwrap();
        assert_eq!(said, "Added form 0.");
        let workspace: Value =
            serde_json::from_str(&tool(&mut editor, "get_workspace", json!({})).unwrap()).unwrap();
        let form = &workspace["forms"][0];
        // With no grid named, the form has a level grid of its own at `at`.
        assert_eq!(
            (&form["form"], &form["at"], &form["colour"]),
            (&json!("circle"), &json!([0, 0, 0]), &json!("#ff0000ff"))
        );
        assert_eq!(workspace["grids"][0]["at"], json!([5.0, 0.0, 0.0]));
        assert_eq!(
            (&form["settings"]["radius"], &form["settings"]["depth"]),
            (&json!(40), &json!(4))
        );
        assert!(workspace["bricks"].as_u64().unwrap() > 50);

        tool(
            &mut editor,
            "update_form",
            json!({"id": 0, "settings": {"depth": 9}, "at": [0, 0, 3]}),
        )
        .unwrap();
        let placed = editor.document.get(0).unwrap();
        assert_eq!((placed.at, placed.form.get(2)), ([0, 0, 3], 9));
        // One call is one step of undo, and adding with settings is too.
        tool(&mut editor, "undo", json!({})).unwrap();
        let placed = editor.document.get(0).unwrap();
        assert_eq!((placed.at, placed.form.get(2), placed.form.get(0)), ([0, 0, 0], 4, 40));
        tool(&mut editor, "undo", json!({})).unwrap();
        assert!(editor.document.forms().is_empty());
        assert_eq!(tool(&mut editor, "undo", json!({})).unwrap(), "There is nothing to undo.");
        tool(&mut editor, "redo", json!({})).unwrap();
        assert_eq!(tool(&mut editor, "remove_form", json!({"id": 0})).unwrap(), "Removed form 0.");
    }

    #[test]
    fn grids_are_turned_freely_and_forms_by_quarters() {
        let mut editor = Editor::default();
        tool(&mut editor, "add_form", json!({"form": "cube"})).unwrap();
        let said =
            tool(&mut editor, "add_form", json!({"form": "circle", "grid": 0, "quarter": 2}))
                .unwrap();
        assert_eq!(said, "Added form 1.");
        let (cube, circle) = (*editor.document.get(0).unwrap(), *editor.document.get(1).unwrap());
        assert_eq!((circle.grid, circle.quarter), (0, 2));
        tool(&mut editor, "update_form", json!({"id": 1, "flip": [false, false, true]})).unwrap();
        let circle = *editor.document.get(1).unwrap();
        assert_eq!(circle.flip, 0b100);
        assert!(
            circle.at[0] + circle.bounds().0[0] > cube.bounds().1[0],
            "set down clear of the cube"
        );

        // A grid takes any turn and any place, and both in one step of undo.
        tool(
            &mut editor,
            "update_grid",
            json!({"grid": 0, "turn": [0, 0, 0.3, 0.9539], "at": [1.5, 2.25, 10]}),
        )
        .unwrap();
        let grid = *editor.document.grid(0).unwrap();
        assert!(!grid.is_level() && grid.at == [1.5, 2.25, 10.0], "{grid:?}");
        assert!(workspace_of(&mut editor)["bricks"].as_u64().unwrap() > 50, "turned grids count");
        tool(&mut editor, "undo", json!({})).unwrap();
        assert!(editor.document.grid(0).unwrap().is_level());
        // Any place at all; off whole microbricks, a grid is its own.
        tool(&mut editor, "update_grid", json!({"grid": 0, "at": [1.4, 2.6, 10]})).unwrap();
        let grid = *editor.document.grid(0).unwrap();
        assert!(grid.at == [1.4, 2.6, 10.0] && !grid.is_level(), "{grid:?}");

        // A form moved onto a grid of its own stays where it stands.
        tool(&mut editor, "update_form", json!({"id": 1, "own_grid": true})).unwrap();
        let own = editor.document.get(1).unwrap().grid;
        assert_ne!(own, 0);
        assert_eq!(editor.document.grid(own).unwrap().at, [1.4, 2.6, 10.0]);
    }

    fn workspace_of(editor: &mut Editor) -> Value {
        serde_json::from_str(&tool(editor, "get_workspace", json!({})).unwrap()).unwrap()
    }

    #[test]
    fn a_setting_that_cannot_be_built_is_said_with_what_to_set() {
        let mut editor = Editor::default();
        let said = tool(
            &mut editor,
            "add_form",
            json!({"form": "arch", "settings": {"kind": "pointed", "span": 40, "rise": 12}}),
        )
        .unwrap();
        assert!(said.contains("Added") && said.contains("rise was asked or left as 12"), "{said}");
        assert!(said.contains("built as 20") && said.contains("two arcs"), "why, too: {said}");
        assert!(!said.contains("span was asked"), "and nothing of what was built as asked");
        let workspace: Value =
            serde_json::from_str(&tool(&mut editor, "get_workspace", json!({})).unwrap()).unwrap();
        let settings = &workspace["forms"][0]["settings"];
        assert_eq!(settings["rise"], json!(20), "the setting is what was built");
        assert_eq!(settings["kind"], json!("pointed"), "a choice is given as its word");

        // A setting that was not named is said too: here the span is
        // changed, and the rise moves.
        let said =
            tool(&mut editor, "update_form", json!({"id": 0, "settings": {"span": 60}})).unwrap();
        assert!(said.contains("rise was asked or left as 20 and was built as 30"), "{said}");
    }

    #[test]
    fn wrong_calls_are_refused_in_words_and_leave_everything_as_it_was() {
        let mut editor = Editor::default();
        tool(&mut editor, "add_form", json!({"form": "cube"})).unwrap();
        let before = editor.document.clone();
        let wrong = [
            ("add_form", json!({"form": "dodecahedron"})),
            ("add_form", json!({"form": "cube", "run": "calc.exe"})),
            ("add_form", json!({"form": "cube", "settings": {"width": "wide"}})),
            ("add_form", json!({"form": "cube", "settings": {"width": 5, "radius": 3}})),
            ("add_form", json!({"form": "cube", "at": [1, 2]})),
            ("add_form", json!({"form": "cube", "colour": "red"})),
            ("add_form", json!({"form": "cube", "grid": 9})),
            ("add_form", json!({"form": "cube", "quarter": 24})),
            ("add_form", json!({"form": "cube", "turn": [0, 0, 0, 1]})),
            ("update_form", json!({"id": 0, "quarter": "upside down"})),
            ("update_form", json!({"id": 0, "flip": [true, true]})),
            ("update_form", json!({"id": 0, "mirror": [true, false, false]})),
            ("update_form", json!({"id": 0, "own_grid": "yes"})),
            ("update_grid", json!({"grid": 9})),
            ("update_grid", json!({"grid": 9, "at": [0, 0, 0]})),
            ("update_grid", json!({"grid": 0, "turn": [0, 0, 0, 0]})),
            ("update_grid", json!({"grid": 0, "at": [0, 0, "up"]})),
            ("update_grid", json!({"at": [0, 0, 1]})),
            ("update_form", json!({"id": 0, "at": [9, 9, 9], "settings": {"width": -1}})),
            ("update_form", json!({"id": 7, "settings": {"width": 3}})),
            ("update_form", json!({"settings": {"width": 3}})),
            ("remove_form", json!({"id": "0; drop"})),
            ("get_workspace", json!({"path": "C:\\"})),
            ("format_disk", json!({})),
        ];
        for (name, arguments) in wrong {
            let said = tool(&mut editor, name, arguments.clone())
                .expect_err(&format!("{name} {arguments}"));
            assert!(said.len() > 15, "{name}: {said}");
            assert_eq!(editor.document, before, "{name} {arguments} changed something");
        }
    }

    #[test]
    fn the_tools_list_every_form_and_setting_from_the_tables() {
        let tools = tools();
        let described = tools.as_array().unwrap().iter().find(|t| t["name"] == "add_form").unwrap()
            ["description"]
            .as_str()
            .unwrap()
            .to_string();
        for key in Form::KEYS {
            for setting in Form::new(key).unwrap().settings() {
                assert!(
                    described.contains(&format!(" {} (", setting.key)),
                    "{key}.{} is not described",
                    setting.key
                );
            }
        }
        for tool in tools.as_array().unwrap() {
            assert_eq!(
                tool["inputSchema"]["additionalProperties"],
                json!(false),
                "{}",
                tool["name"]
            );
        }
    }

    /// One HTTP request to the server, written by hand, and its answer.
    fn post(port: u16, headers: &str, body: &str) -> String {
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(
            stream,
            "POST /mcp HTTP/1.1\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer
    }

    /// The secret must be set and long enough, and a header can carry it;
    /// only the secret itself, whole and in its own case, is taken.
    #[test]
    fn the_secret_must_be_long_and_whole() {
        assert!(from_variable("short".into()).is_err());
        assert!(from_variable(format!("{} ", "a".repeat(40))).is_err(), "a space");
        assert!(from_variable(format!("{}\r\nX: y", "a".repeat(40))).is_err(), "a line break");
        let good = "0123456789abcdef0123456789ABCDEF";
        assert_eq!(from_variable(good.into()).unwrap(), good);
        assert!(is_secret(good.as_bytes(), good.as_bytes()));
        for wrong in ["", "0123456789abcdef0123456789abcdef", "0123456789abcdef0123456789ABCDE"] {
            assert!(!is_secret(wrong.as_bytes(), good.as_bytes()), "{wrong}");
        }
        assert!(!is_secret(format!("{good}x").as_bytes(), good.as_bytes()), "longer");
    }

    #[test]
    fn the_server_answers_local_json_and_refuses_the_rest() {
        const SECRET: &str = "0123456789abcdef0123456789abcdef";
        let (port, calls) = serve_with(0, Some(SECRET.into()), || ()).unwrap();
        // The editor's side: answer each call as the host would.
        std::thread::spawn(move || {
            let mut editor = Editor::default();
            for call in calls {
                if let Outcome::Done(answer) = super::call(&mut editor, &call.tool, &call.arguments)
                {
                    let _ = call.answer.send(answer);
                }
            }
        });
        let host = format!("Host: 127.0.0.1:{port}\r\n");
        let bearer = format!("Authorization: Bearer {SECRET}\r\n");
        let good = format!("{host}{bearer}Content-Type: application/json\r\n");
        let asked = |method: &str, params: Value| {
            json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string()
        };

        let started =
            post(port, &good, &asked("initialize", json!({"protocolVersion": "2025-06-18"})));
        assert!(
            started.starts_with("HTTP/1.1 200") && started.contains("\"brickwright\""),
            "{started}"
        );
        assert!(post(port, &good, &asked("tools/list", json!({}))).contains("add_form"));
        let added = post(
            port,
            &good,
            &asked("tools/call", json!({"name": "add_form", "arguments": {"form": "cube"}})),
        );
        assert!(added.contains("Added form 0.") && added.contains("\"isError\":false"), "{added}");
        let refused = post(
            port,
            &good,
            &asked("tools/call", json!({"name": "add_form", "arguments": {"form": "x"}})),
        );
        assert!(refused.contains("\"isError\":true"), "{refused}");
        assert!(post(port, &good, &asked("no/such", json!({}))).contains("-32601"));
        let notified = post(
            port,
            &good,
            &json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string(),
        );
        assert!(notified.starts_with("HTTP/1.1 202"), "{notified}");

        let body = asked("tools/list", json!({}));
        let from_a_page = format!("{good}Origin: https://example.com\r\n");
        assert!(post(port, &from_a_page, &body).starts_with("HTTP/1.1 403"));
        let rebound = "Host: evil.example\r\nContent-Type: application/json\r\n";
        assert!(post(port, rebound, &body).starts_with("HTTP/1.1 403"));
        // Without the secret, with another, or with it in another case.
        let json = "Content-Type: application/json\r\n";
        let others = [
            "Authorization: Bearer nope\r\n",
            "Authorization: Bearer 0123456789ABCDEF0123456789abcdef\r\n",
        ];
        for wrong in [""].into_iter().chain(others) {
            let headers = format!("{host}{wrong}{json}");
            assert!(post(port, &headers, &body).starts_with("HTTP/1.1 401"), "{wrong}");
        }
        let as_a_form = format!("{host}{bearer}Content-Type: text/plain\r\n");
        assert!(post(port, &as_a_form, &body).starts_with("HTTP/1.1 415"));
        assert!(post(port, &good, "{not json").starts_with("HTTP/1.1 400"));
        let huge = format!("\"{}\"", "x".repeat(MOST_BYTES + 10));
        assert!(post(port, &good, &huge).starts_with("HTTP/1.1 413"));
    }

    /// Started open, with --no-secret, the server takes a request with no
    /// secret; everything else it checks still holds.
    #[test]
    fn an_open_server_takes_requests_with_no_secret() {
        let (port, _calls) = serve_with(0, None, || ()).unwrap();
        let body =
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}).to_string();
        let local = format!("Host: 127.0.0.1:{port}\r\nContent-Type: application/json\r\n");
        assert!(post(port, &local, &body).starts_with("HTTP/1.1 200"));
        let rebound = "Host: evil.example\r\nContent-Type: application/json\r\n";
        assert!(post(port, rebound, &body).starts_with("HTTP/1.1 403"));
    }
}
