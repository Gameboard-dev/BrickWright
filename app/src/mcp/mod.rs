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
//! store for secrets ([`secret`](mod@secret)), or in [`SECRET_VARIABLE`] where
//! that is set, and the client asks for it with `--mcp-headers`. Where
//! neither can be had the server does not start, unless `--no-secret` says
//! to start it open, which is logged as a warning each time. A web page open in a browser on
//! this computer could also try to post to it, so a request is refused
//! unless it names this computer as its host, comes from no web origin but
//! a local one, and is JSON (which a page cannot send across origins
//! without asking first). Requests are bounded in size and in time, and
//! a refused request's body is never read ([`http`]).
//! https://modelcontextprotocol.io/specification/2025-06-18/basic/transports#security-warning
//!
//! **Threads.** A server thread takes requests and answers the protocol's
//! own messages. A tool call is passed to the editor's thread as a [`Call`]
//! and the server thread waits for its answer, so the editor is only ever
//! touched from its own thread.

use crate::editor::saves;
use crate::editor::{Command, Editor};
use crate::text;
use brickwright_core::form::{Form, Setting};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

mod http;
pub mod secret;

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
    /// Told once the answer has been written and the connection closed.
    written: Receiver<()>,
}

impl Call {
    /// Answers the last call before the program ends, and returns once the
    /// answer has been written and the connection closed, or after
    /// [`http::TIMELY`] at the most; whether it went out. The program can
    /// then end at once, where a fixed wait might end it first.
    pub fn answer_last(self, answer: Answer) -> bool {
        self.answer.send(answer).is_ok() && self.written.recv_timeout(http::TIMELY).is_ok()
    }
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
/// guarded by the secret (see [`secret()`]), or `open` with none. Returns the
/// port it took and where tool calls arrive. `wake` is called from the
/// server thread whenever a call is waiting.
pub fn serve(port: u16, open: bool, wake: impl Fn() + Send + 'static) -> Result<(u16, Receiver<Call>), String> {
    let secret = match open {
        true => {
            crate::log("warn", &text::words!("mcp", "open"));
            None
        },
        false => Some(secret().map_err(|why| text::words!("mcp", "not_started", why = why))?),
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
    chosen(crate::mcp::secret::kept(), std::env::var(SECRET_VARIABLE).ok())
}

/// The secret from the store's answer, `kept`, or else from the variable's
/// value. Each must be long enough (see [`fit`]): another program running
/// as the user could have put an empty secret in the store, which an empty
/// `Bearer ` would match. A short one in the store is refused, rather than
/// passed over for the variable, so that the user hears of it.
fn chosen(kept: Result<String, String>, variable: Option<String>) -> Result<String, String> {
    match (kept, variable) {
        (Ok(kept), _) => fit(kept).ok_or_else(|| text::words!("mcp", "short_kept", fewest = FEWEST)),
        (Err(_), Some(value)) => {
            fit(value).ok_or_else(|| text::words!("mcp", "short_secret", variable = SECRET_VARIABLE, fewest = FEWEST))
        },
        (Err(why), None) => {
            Err(text::words!("mcp", "no_secret", why = why, variable = SECRET_VARIABLE, fewest = FEWEST))
        },
    }
}

/// The headers an AI model's client sends with every request, as JSON:
/// what `--mcp-headers` prints, for Claude Code's `headersHelper`.
pub fn headers() -> Result<String, String> {
    Ok(json!({ "Authorization": format!("Bearer {}", secret()?) }).to_string())
}

/// `secret` if it can be one: at least [`FEWEST`] characters, none of them
/// a space or a control character, which a header could not carry.
fn fit(secret: String) -> Option<String> {
    (secret.chars().count() >= FEWEST && secret.bytes().all(|b| b.is_ascii_graphic())).then_some(secret)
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
    let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|e| match e.kind() {
        std::io::ErrorKind::AddrInUse => text::words!("mcp", "port_taken", port = port, why = e),
        _ => text::words!("mcp", "no_port", port = port, why = e),
    })?;
    let port = listener.local_addr().map_or(port, |address| address.port());
    let (calls, arriving) = channel();
    std::thread::spawn(move || {
        // One connection at a time, on this one thread: answers are quick,
        // the server has one client, and a connection that sends nothing
        // holds it for at most `http::TIMELY`. Others wait in the system's
        // queue of connections, which is bounded, so no number of them
        // makes threads or memory grow.
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            // The head and the body go out as two writes, which Nagle's
            // algorithm would hold back until the first is acknowledged.
            let _ = stream.set_nodelay(true);
            let mut timed = http::Timed::new(&stream);
            let (written, told) = channel();
            let (status, body) = match received(&mut timed, port, secret.as_deref()) {
                Err((status, why)) => (status, json!({ "error": why }).to_string()),
                Ok(message) => match reply(&message, &calls, &wake, told) {
                    Some(reply) => (200, reply.to_string()),
                    // A notification has no answer.
                    None => (202, String::new()),
                },
            };
            timed.renew();
            let _ = http::answer(&mut timed, status, &body);
            // The answer is whole: the client is told so by the connection
            // closing, and the call by `written` (see `Call::answer_last`).
            let _ = stream.shutdown(std::net::Shutdown::Write);
            let _ = written.send(());
        }
    });
    Ok((port, arriving))
}

/// A request's JSON, read from `stream`, or the HTTP status and reason it
/// is refused with. Its body is read only once everything else is checked.
fn received(stream: &mut (impl Read + Write), port: u16, secret: Option<&str>) -> Result<Value, (u16, String)> {
    let head = http::head(stream)?;
    // The secret as it was sent: its case matters, so it is not lowered.
    let bearer = head.header("authorization").and_then(|value| value.strip_prefix(b"Bearer "));
    let header =
        |name: &str| head.header(name).and_then(|value| std::str::from_utf8(value).ok()).map(str::to_ascii_lowercase);
    let local = |host: &str| {
        let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
        ["127.0.0.1", "localhost"].contains(&name)
    };
    if head.method != "POST" || head.path != "/mcp" {
        return Err((404, text::words!("mcp", "post")));
    }
    if !header("host").is_some_and(|host| local(&host)) {
        return Err((403, text::words!("mcp", "host", port = port)));
    }
    if header("origin").is_some_and(|origin| !local(origin.trim_start_matches("http://"))) {
        return Err((403, text::words!("mcp", "origin")));
    }
    let carried = |secret: &str| bearer.is_some_and(|given| is_secret(given, secret.as_bytes()));
    if !secret.is_none_or(carried) {
        return Err((401, text::words!("mcp", "unauthorised")));
    }
    if !header("content-type").is_some_and(|kind| kind.starts_with("application/json")) {
        return Err((415, text::words!("mcp", "json_body")));
    }
    let length = head.length().filter(|&length| length <= MOST_BYTES);
    let length = length.ok_or_else(|| (413, text::words!("mcp", "length", most = MOST_BYTES)))?;
    let body = http::body(head, stream, length).map_err(|e| (400, text::words!("mcp", "unread", why = e)))?;
    serde_json::from_slice(&body).map_err(|e| (400, text::words!("mcp", "not_json", why = e)))
}

/// The answer to one JSON-RPC message, or `None` if it is a notification.
fn reply(message: &Value, calls: &Sender<Call>, wake: &impl Fn(), written: Receiver<()>) -> Option<Value> {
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
            let sent = calls.send(Call { tool, arguments, answer, written }).is_ok();
            wake();
            let answer = match waiting.recv_timeout(PATIENCE) {
                Ok(answer) if sent => answer,
                _ => Answer::Refused(text::words!("mcp", "no_answer")),
            };
            Ok(match answer {
                Answer::Text(text) => {
                    json!({ "content": [{ "type": "text", "text": text }], "isError": false })
                },
                Answer::Refused(why) => {
                    json!({ "content": [{ "type": "text", "text": why }], "isError": true })
                },
                Answer::Picture(png) => {
                    use base64::Engine;
                    let data = base64::engine::general_purpose::STANDARD.encode(png);
                    json!({ "content": [{ "type": "image", "data": data, "mimeType": "image/png" }], "isError": false })
                },
            })
        },
        other => Err(json!({ "code": -32601, "message": text::words!("mcp", "no_method", method = other) })),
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
    let mut tools: Value = serde_json::from_str(include_str!("../../mcp/tools.json")).expect("tools.json parses");
    let mut forms = format!(" {}", text::words!("mcp", "forms"));
    for key in Form::KEYS {
        let form = Form::new(key).expect("a listed form");
        forms += &format!(" {key} ({}):", text::form_help(key));
        for setting in form.settings() {
            // As JSON writes it: a number, a choice's word in quotes, or
            // true and false.
            let usual = saves::value_out(setting.kind, setting.usual);
            let range = text::words!("mcp", "usually", kind = saves::wanted(setting.kind), usual = usual);
            forms += &format!(" {} ({range}): {}", setting.key, text::setting(key, setting.key, "help"));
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
            Ok(text::words!("mcp", "removed", id = id))
        }),
        "undo" | "redo" => keys(arguments, &[]).and_then(|_| {
            let (command, able) =
                if tool == "undo" { (Command::Undo, editor.can_undo()) } else { (Command::Redo, editor.can_redo()) };
            editor.apply(command)?;
            Ok(match able {
                true => text::words!("mcp", "done", tool = tool),
                false => text::words!("mcp", "nothing", tool = tool),
            })
        }),
        "screenshot" => match keys(arguments, &["panel"]) {
            Ok(_) => return Outcome::Screenshot { panel: arguments["panel"].as_bool().unwrap_or(false) },
            Err(why) => Err(why),
        },
        "quit" => return Outcome::Quit,
        other => Err(text::words!("mcp", "no_tool", tool = other)),
    };
    Outcome::Done(done.map_or_else(Answer::Refused, Answer::Text))
}

fn keys(arguments: &Value, allowed: &[&str]) -> Result<(), String> {
    saves::keys(arguments, &text::words!("saves", "the_arguments"), allowed).map(|_| ())
}

fn id(arguments: &Value) -> Result<u32, String> {
    arguments["id"]
        .as_u64()
        .and_then(|id| u32::try_from(id).ok())
        .ok_or_else(|| text::words!("mcp", "id"))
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
    let form = arguments["form"].as_str().ok_or_else(|| text::words!("mcp", "form"))?;
    let at = match arguments.get("at") {
        None => None,
        Some(at) => Some(saves::place(at).ok_or_else(|| text::words!("mcp", "at"))?),
    };
    let grid = match arguments.get("grid") {
        None => None,
        Some(grid) => Some(grid_id(grid)?),
    };
    // Adding the form and setting it up are one step of undo, and a call
    // does all it was asked or nothing.
    let (id, before) = editor.all_or_nothing(|editor| {
        let id = editor.apply(Command::Add { form: form.into(), grid, at })?.expect("an added form has an id");
        let before = editor.document.get(id).expect("just added").form;
        for command in changes(editor, id, arguments)? {
            editor.apply_more(command)?;
        }
        Ok((id, before))
    })?;
    Ok(text::words!("mcp", "added", id = id) + &settled(editor, id, before, arguments))
}

fn update(editor: &mut Editor, arguments: &Value) -> Result<String, String> {
    keys(arguments, &["id", "at", "quarter", "flip", "own_grid", "colour", "material", "settings"])?;
    let id = id(arguments)?;
    let mut commands = changes(editor, id, arguments)?;
    let before = editor.document.get(id).expect("found by changes").form;
    if let Some(at) = arguments.get("at") {
        let at = saves::place(at).ok_or_else(|| text::words!("mcp", "at"))?;
        commands.push(Command::Move { id, at });
    }
    match arguments.get("own_grid").map(Value::as_bool) {
        None | Some(Some(false)) => {},
        Some(Some(true)) => commands.push(Command::OwnGrid { id }),
        Some(None) => return Err(text::words!("mcp", "own_grid")),
    }
    one_step(editor, commands)?;
    Ok(text::words!("mcp", "changed", id = id) + &settled(editor, id, before, arguments))
}

fn update_grid(editor: &mut Editor, arguments: &Value) -> Result<String, String> {
    keys(arguments, &["grid", "at", "turn"])?;
    let grid = grid_id(arguments.get("grid").unwrap_or(&Value::Null))?;
    let mut commands = Vec::new();
    // The turn first, then the place, which is exact.
    if let Some(turn) = arguments.get("turn") {
        let turn = saves::turn(turn).ok_or_else(|| text::words!("mcp", "turn"))?;
        commands.push(Command::TurnGrid { grid, turn });
    }
    if let Some(at) = arguments.get("at") {
        let at = saves::grid_place(at).ok_or_else(|| text::words!("mcp", "grid_at"))?;
        commands.push(Command::MoveGrid { grid, at });
    }
    if commands.is_empty() && editor.document.grid(grid).is_none() {
        return Err(text::words!("mcp", "no_grid", grid = grid));
    }
    one_step(editor, commands)?;
    Ok(text::words!("mcp", "grid_changed", grid = grid))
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
    value.as_u64().and_then(|grid| u32::try_from(grid).ok()).ok_or_else(|| text::words!("mcp", "grid"))
}

/// The commands that set a form's settings, colour and orientation from a
/// call's arguments. Every value is checked here, before any command is made.
fn changes(editor: &Editor, id: u32, arguments: &Value) -> Result<Vec<Command>, String> {
    let form = editor.document.get(id).ok_or_else(|| text::words!("mcp", "no_form", id = id))?.form;
    let mut commands = Vec::new();
    if let Some(settings) = arguments.get("settings") {
        // Every setting asked for is set, then the form is settled once.
        let mut shaped = form;
        let settings = settings.as_object().ok_or_else(|| text::words!("mcp", "settings"))?;
        for (key, value) in settings {
            let index = form.index(key).ok_or_else(|| crate::editor::no_setting(&form, key))?;
            let value = saves::value_in(form.settings()[index].kind, value)
                .map_err(|wanted| text::words!("mcp", "should_be", key = key, wanted = wanted))?;
            shaped.set(index, value);
        }
        commands.push(Command::Shape { id, form: shaped });
    }
    if let Some(colour) = arguments.get("colour") {
        let colour = colour.as_str().and_then(saves::colour_in).ok_or_else(|| text::words!("mcp", "colour"))?;
        commands.push(Command::Paint { id, colour });
    }
    if let Some(material) = arguments.get("material") {
        use crate::editor::materials::{name, MATERIALS};
        let known = |material: &u64| (*material as usize) < MATERIALS.len();
        let material = material.as_u64().filter(known).ok_or_else(|| {
            let list: Vec<String> = (0..MATERIALS.len() as u8).map(|m| format!("{m} {}", name(m))).collect();
            text::words!("mcp", "material", materials = list.join(", "))
        })?;
        commands.push(Command::Material { id, material: material as u8 });
    }
    if let Some(quarter) = arguments.get("quarter") {
        let quarter = saves::quarter(quarter).ok_or_else(|| text::words!("mcp", "quarter"))?;
        commands.push(Command::Orient { id, quarter });
    }
    if let Some(value) = arguments.get("flip") {
        let flip = saves::axes_in(value).ok_or_else(|| text::words!("mcp", "flip"))?;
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
        let asked = arguments["settings"].get(setting.key).cloned().unwrap_or_else(|| value(&before));
        let built = value(&form);
        let words = text::words!(
            "mcp",
            "settled",
            why = text::setting(form.key(), setting.key, "limit"),
            setting = setting.key,
            asked = asked,
            built = built
        );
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
        let said = tool(
            &mut editor,
            "add_form",
            json!({"form": "circle", "at": [5, 0, 0], "colour": "#ff0000", "settings": {"radius": 40, "depth": 4}}),
        )
        .unwrap();
        assert_eq!(said, text::words!("mcp", "added", id = 0));
        let workspace: Value = serde_json::from_str(&tool(&mut editor, "get_workspace", json!({})).unwrap()).unwrap();
        let form = &workspace["forms"][0];
        // With no grid named, the form has a level grid of its own at `at`.
        assert_eq!(
            (&form["form"], &form["at"], &form["colour"]),
            (&json!("circle"), &json!([0, 0, 0]), &json!("#ff0000ff"))
        );
        assert_eq!(workspace["grids"][0]["at"], json!([5.0, 0.0, 0.0]));
        assert_eq!((&form["settings"]["radius"], &form["settings"]["depth"]), (&json!(40), &json!(4)));
        assert!(workspace["bricks"].as_u64().unwrap() > 50);

        tool(&mut editor, "update_form", json!({"id": 0, "settings": {"depth": 9}, "at": [0, 0, 3]})).unwrap();
        let placed = editor.document.get(0).unwrap();
        assert_eq!((placed.at, placed.form.get(2)), ([0, 0, 3], 9));
        // One call is one step of undo, and adding with settings is too.
        tool(&mut editor, "undo", json!({})).unwrap();
        let placed = editor.document.get(0).unwrap();
        assert_eq!((placed.at, placed.form.get(2), placed.form.get(0)), ([0, 0, 0], 4, 40));
        tool(&mut editor, "undo", json!({})).unwrap();
        assert!(editor.document.forms().is_empty());
        let nothing = text::words!("mcp", "nothing", tool = "undo");
        assert_eq!(tool(&mut editor, "undo", json!({})).unwrap(), nothing);
        tool(&mut editor, "redo", json!({})).unwrap();
        let removed = text::words!("mcp", "removed", id = 0);
        assert_eq!(tool(&mut editor, "remove_form", json!({"id": 0})).unwrap(), removed);
    }

    #[test]
    fn grids_are_turned_freely_and_forms_by_quarters() {
        let mut editor = Editor::default();
        tool(&mut editor, "add_form", json!({"form": "cube"})).unwrap();
        let said = tool(&mut editor, "add_form", json!({"form": "circle", "grid": 0, "quarter": 2})).unwrap();
        assert_eq!(said, text::words!("mcp", "added", id = 1));
        let (cube, circle) = (*editor.document.get(0).unwrap(), *editor.document.get(1).unwrap());
        assert_eq!((circle.grid, circle.quarter), (0, 2));
        tool(&mut editor, "update_form", json!({"id": 1, "flip": [false, false, true]})).unwrap();
        let circle = *editor.document.get(1).unwrap();
        assert_eq!(circle.flip, 0b100);
        assert!(circle.at[0] + circle.bounds().0[0] > cube.bounds().1[0], "set down clear of the cube");

        // A grid takes any turn and any place, and both in one step of undo.
        tool(&mut editor, "update_grid", json!({"grid": 0, "turn": [0, 0, 0.3, 0.9539], "at": [1.5, 2.25, 10]}))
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
        // What was built as asked is not said; the rise is, with why.
        let rise = |asked: i64, built: i64| {
            let why = text::setting("arch", "rise", "limit");
            let words = text::words!("mcp", "settled", why = why, setting = "rise", asked = asked, built = built);
            format!(" {words}")
        };
        assert_eq!(said, text::words!("mcp", "added", id = 0) + &rise(12, 20));
        let workspace: Value = serde_json::from_str(&tool(&mut editor, "get_workspace", json!({})).unwrap()).unwrap();
        let settings = &workspace["forms"][0]["settings"];
        assert_eq!(settings["rise"], json!(20), "the setting is what was built");
        assert_eq!(settings["kind"], json!("pointed"), "a choice is given as its word");

        // A setting that was not named is said too: here the span is
        // changed, and the rise moves.
        let said = tool(&mut editor, "update_form", json!({"id": 0, "settings": {"span": 60}})).unwrap();
        assert_eq!(said, text::words!("mcp", "changed", id = 0) + &rise(20, 30));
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
            let said = tool(&mut editor, name, arguments.clone()).expect_err(&format!("{name} {arguments}"));
            assert!(said.len() > 15, "{name}: {said}");
            assert_eq!(editor.document, before, "{name} {arguments} changed something");
        }
    }

    #[test]
    fn the_tools_list_every_form_and_setting_from_the_tables() {
        let tools = tools();
        let described = tools.as_array().unwrap().iter().find(|t| t["name"] == "add_form").unwrap()["description"]
            .as_str()
            .unwrap()
            .to_string();
        for key in Form::KEYS {
            for setting in Form::new(key).unwrap().settings() {
                assert!(described.contains(&format!(" {} (", setting.key)), "{key}.{} is not described", setting.key);
            }
        }
        for tool in tools.as_array().unwrap() {
            assert_eq!(tool["inputSchema"]["additionalProperties"], json!(false), "{}", tool["name"]);
        }
    }

    /// One HTTP request to the server, written by hand, and its answer.
    fn post(port: u16, headers: &str, body: &str) -> String {
        let length = body.len();
        sent(
            port,
            &format!("POST /mcp HTTP/1.1\r\n{headers}Content-Length: {length}\r\nConnection: close\r\n\r\n{body}"),
        )
    }

    /// `request` sent as it is on a connection of its own, and the answer,
    /// or as much of it as came within 10 seconds.
    fn sent(port: u16, request: &str) -> String {
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut answer = String::new();
        let _ = stream.read_to_string(&mut answer);
        answer
    }

    /// The secret must be set and long enough, and a header can carry it;
    /// only the secret itself, whole and in its own case, is taken.
    #[test]
    fn the_secret_must_be_long_and_whole() {
        assert!(fit("short".into()).is_none());
        assert!(fit(format!("{} ", "a".repeat(40))).is_none(), "a space");
        assert!(fit(format!("{}\r\nX: y", "a".repeat(40))).is_none(), "a line break");
        let good = "0123456789abcdef0123456789ABCDEF";
        assert_eq!(fit(good.into()).unwrap(), good);
        assert!(is_secret(good.as_bytes(), good.as_bytes()));
        for wrong in ["", "0123456789abcdef0123456789abcdef", "0123456789abcdef0123456789ABCDE"] {
            assert!(!is_secret(wrong.as_bytes(), good.as_bytes()), "{wrong}");
        }
        assert!(!is_secret(format!("{good}x").as_bytes(), good.as_bytes()), "longer");
    }

    /// The secret in the system's store is held to the variable's rule: a
    /// short or empty one there refuses to start, whatever the variable
    /// holds (audit finding 11).
    #[test]
    fn a_short_secret_in_the_store_is_refused() {
        let good = "0123456789abcdef0123456789ABCDEF".to_string();
        let store = |kept: &str| Ok(kept.to_string());
        for short in ["", "short", "0123456789abcdef0123456789ABCDE"] {
            assert!(chosen(store(short), None).is_err(), "{short:?}");
            assert!(chosen(store(short), Some(good.clone())).is_err(), "{short:?} with the variable set");
        }
        assert_eq!(chosen(store(&good), Some("other".into())).unwrap(), good, "the store comes first");
        assert_eq!(chosen(Err("no store".into()), Some(good.clone())).unwrap(), good);
        assert!(chosen(Err("no store".into()), Some("short".into())).is_err());
        assert!(chosen(Err("no store".into()), None).is_err());
    }

    /// The last answer before the program ends has been written when
    /// `answer_last` returns, so the program can end at once: the client
    /// has the whole answer, which a fixed wait did not promise.
    #[test]
    fn the_last_answer_has_gone_out_when_it_returns() {
        const SECRET: &str = "0123456789abcdef0123456789abcdef";
        let (port, calls) = serve_with(0, Some(SECRET.into()), || ()).unwrap();
        let closing = text::words!("run", "closing");
        let said = closing.clone();
        // At most as long as the client waits, so that a refused request fails
        // the test and does not hang it.
        let editor = std::thread::spawn(move || {
            calls.recv_timeout(Duration::from_secs(10)).is_ok_and(|call| call.answer_last(Answer::Text(said)))
        });
        let headers =
            format!("Host: 127.0.0.1:{port}\r\nAuthorization: Bearer {SECRET}\r\nContent-Type: application/json\r\n");
        let quit = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "quit"}});
        let answer = post(port, &headers, &quit.to_string());
        assert!(editor.join().unwrap(), "the server said the answer was written");
        assert!(answer.starts_with("HTTP/1.1 200") && answer.contains(&closing), "{answer}");
    }

    #[test]
    fn the_server_answers_local_json_and_refuses_the_rest() {
        const SECRET: &str = "0123456789abcdef0123456789abcdef";
        let (port, calls) = serve_with(0, Some(SECRET.into()), || ()).unwrap();
        // The editor's side: answer each call as the host would.
        std::thread::spawn(move || {
            let mut editor = Editor::default();
            for call in calls {
                if let Outcome::Done(answer) = super::call(&mut editor, &call.tool, &call.arguments) {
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

        let started = post(port, &good, &asked("initialize", json!({"protocolVersion": "2025-06-18"})));
        assert!(started.starts_with("HTTP/1.1 200") && started.contains("\"brickwright\""), "{started}");
        assert!(post(port, &good, &asked("tools/list", json!({}))).contains("add_form"));
        let added = post(port, &good, &asked("tools/call", json!({"name": "add_form", "arguments": {"form": "cube"}})));
        let said = text::words!("mcp", "added", id = 0);
        assert!(added.contains(&said) && added.contains("\"isError\":false"), "{added}");
        let refused = post(port, &good, &asked("tools/call", json!({"name": "add_form", "arguments": {"form": "x"}})));
        assert!(refused.contains("\"isError\":true"), "{refused}");
        assert!(post(port, &good, &asked("no/such", json!({}))).contains("-32601"));
        let notified = post(port, &good, &json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string());
        assert!(notified.starts_with("HTTP/1.1 202"), "{notified}");

        let body = asked("tools/list", json!({}));
        let from_a_page = format!("{good}Origin: https://example.com\r\n");
        assert!(post(port, &from_a_page, &body).starts_with("HTTP/1.1 403"));
        let rebound = "Host: evil.example\r\nContent-Type: application/json\r\n";
        assert!(post(port, rebound, &body).starts_with("HTTP/1.1 403"));
        // Without the secret, with another, or with it in another case.
        let json = "Content-Type: application/json\r\n";
        let others = ["Authorization: Bearer nope\r\n", "Authorization: Bearer 0123456789ABCDEF0123456789abcdef\r\n"];
        for wrong in [""].into_iter().chain(others) {
            let headers = format!("{host}{wrong}{json}");
            assert!(post(port, &headers, &body).starts_with("HTTP/1.1 401"), "{wrong}");
        }
        let as_a_form = format!("{host}{bearer}Content-Type: text/plain\r\n");
        assert!(post(port, &as_a_form, &body).starts_with("HTTP/1.1 415"));
        assert!(post(port, &good, "{not json").starts_with("HTTP/1.1 400"));
        // A body too large is refused from its stated length, unread.
        let too_long = format!("{good}Content-Length: {}\r\n", MOST_BYTES + 1);
        assert!(sent(port, &format!("POST /mcp HTTP/1.1\r\n{too_long}\r\n")).starts_with("HTTP/1.1 413"));
        let unsaid = format!("POST /mcp HTTP/1.1\r\n{good}Transfer-Encoding: chunked\r\n\r\n");
        assert!(sent(port, &unsaid).starts_with("HTTP/1.1 413"), "a length the head does not say");
        let twice = format!("POST /mcp HTTP/1.1\r\n{good}Content-Length: 2\r\nContent-Length: 2\r\n\r\n{{}}");
        assert!(sent(port, &twice).starts_with("HTTP/1.1 413"), "two lengths");
    }

    /// Requests made to use up the server's memory or hold it, with no
    /// secret and with it (audit findings 1 and 4). Each is answered at
    /// once or cut off within the time limit, and the server goes on
    /// answering others.
    #[test]
    fn hostile_requests_neither_stop_nor_hold_the_server() {
        const SECRET: &str = "0123456789abcdef0123456789abcdef";
        let (port, _calls) = serve_with(0, Some(SECRET.into()), || ()).unwrap();
        let host = format!("Host: 127.0.0.1:{port}\r\nContent-Type: application/json\r\n");
        let bearer = format!("Authorization: Bearer {SECRET}\r\n");
        let ping = json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}).to_string();
        let alive = || post(port, &format!("{host}{bearer}"), &ping).starts_with("HTTP/1.1 200");

        // A body of 1 TiB declared and never sent: tiny_http allocated it
        // to drain it after the refusal, and the editor aborted.
        for headers in [host.clone(), format!("{host}{bearer}")] {
            let huge = format!("POST /mcp HTTP/1.1\r\n{headers}Content-Length: 1099511627776\r\n\r\n");
            let answer = sent(port, &huge);
            assert!(answer.starts_with("HTTP/1.1 401") || answer.starts_with("HTTP/1.1 413"), "{answer}");
            assert!(alive());
        }

        // A refused request whose body never comes, on a connection left
        // open: answered at once, and nothing waits on it.
        let started = std::time::Instant::now();
        let mut held = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(held, "POST /mcp HTTP/1.1\r\n{host}Content-Length: 5000\r\n\r\n").unwrap();
        held.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut answer = [0u8; 12];
        held.read_exact(&mut answer).unwrap();
        assert_eq!(&answer, b"HTTP/1.1 401");
        assert!(alive());
        assert!(started.elapsed() < http::TIMELY, "{:?}", started.elapsed());

        // With the secret, a body that never comes is waited for only until
        // the time limit, and then the connection is closed.
        let started = std::time::Instant::now();
        let mut slow = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(slow, "POST /mcp HTTP/1.1\r\n{host}{bearer}Content-Length: 100000\r\n\r\n{{\"").unwrap();
        assert!(alive());
        let waited = started.elapsed();
        assert!(waited >= http::TIMELY - Duration::from_millis(100) && waited < 3 * http::TIMELY, "{waited:?}");
        drop((held, slow));

        // A head with no end: refused once it fills the buffer, so that its
        // memory is bounded. Exactly the buffer is sent, so that nothing is
        // left unread when the connection closes.
        let endless = format!("POST /{}", "a".repeat(http::MOST_HEAD - 6));
        assert!(sent(port, &endless).starts_with("HTTP/1.1 431"));
        let many = (0..40).map(|i| format!("X-{i}: y\r\n")).collect::<String>();
        assert!(sent(port, &format!("POST /mcp HTTP/1.1\r\n{host}{many}\r\n")).starts_with("HTTP/1.1 431"));
        // Not HTTP: refused at once. (Not a TLS handshake, which a security
        // program's filter may hold back before it reaches the server.)
        let started = std::time::Instant::now();
        assert!(sent(port, "P\x01ST /mcp HTTP/1.1\r\n\r\n").starts_with("HTTP/1.1 400"));
        assert!(started.elapsed() < http::TIMELY, "{:?}", started.elapsed());
        assert!(alive());
    }

    /// A client that asks to be told to go on before it sends its body, as
    /// curl does for a body over 1 KiB, is told so and answered.
    #[test]
    fn a_client_that_waits_to_go_on_is_told_to() {
        let (port, _calls) = serve_with(0, None, || ()).unwrap();
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}).to_string();
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        let length = body.len();
        let head = "POST /mcp HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\n";
        write!(stream, "{head}Content-Length: {length}\r\nExpect: 100-continue\r\n\r\n").unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut go_on = [0u8; 25];
        stream.read_exact(&mut go_on).unwrap();
        assert_eq!(&go_on, b"HTTP/1.1 100 Continue\r\n\r\n");
        stream.write_all(body.as_bytes()).unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        assert!(answer.starts_with("HTTP/1.1 200") && answer.contains("Connection: close"), "{answer}");
    }

    /// Started open, with --no-secret, the server takes a request with no
    /// secret; everything else it checks still holds.
    #[test]
    fn an_open_server_takes_requests_with_no_secret() {
        let (port, _calls) = serve_with(0, None, || ()).unwrap();
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}).to_string();
        let local = format!("Host: 127.0.0.1:{port}\r\nContent-Type: application/json\r\n");
        assert!(post(port, &local, &body).starts_with("HTTP/1.1 200"));
        let rebound = "Host: evil.example\r\nContent-Type: application/json\r\n";
        assert!(post(port, rebound, &body).starts_with("HTTP/1.1 403"));
    }
}
