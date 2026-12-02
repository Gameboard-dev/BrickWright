//! The MCP server's tools: what each does to the editor, on the editor's
//! own thread. Every tool that changes the forms makes the same
//! [`Command`]s the panel makes. The server ([`super`]) hands each call
//! here and sends back the [`Outcome`].

use super::{Answer, Outcome};
use crate::editor::saves;
use crate::editor::{Command, Editor};
use crate::text;
use brickwright_core::form::{Form, Setting};
use serde_json::{json, Value};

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

/// The workspace as JSON: the document as a save holds it, places in
/// cells, and what a save does not hold.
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
        // In positional units, two to a microbrick, as whole numbers.
        assert_eq!(workspace["grids"][0]["at"], json!([5, 0, 0]));
        assert_eq!(editor.document.grid(0).unwrap().at, [2.5, 0.0, 0.0]);
        assert_eq!((&form["settings"]["radius"], &form["settings"]["depth"]), (&json!(40), &json!(4)));
        assert!(workspace["bricks"].as_u64().unwrap() > 50);

        tool(&mut editor, "update_form", json!({"id": 0, "settings": {"depth": 9}, "at": [0, 0, 3]})).unwrap();
        let placed = editor.document.get(0).unwrap();
        assert_eq!((placed.at, placed.form.get(2)), ([0, 0, 3], 9));
        // An odd place is half a microbrick over, and the workspace says it
        // as it was given.
        tool(&mut editor, "update_form", json!({"id": 0, "at": [-1, 2, 7]})).unwrap();
        assert_eq!(editor.document.get(0).unwrap().at, [-1, 2, 7]);
        assert_eq!(workspace_of(&mut editor)["forms"][0]["at"], json!([-1, 2, 7]));
        tool(&mut editor, "undo", json!({})).unwrap();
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

    /// A form's place within its grid is a whole number of positional
    /// units: a decimal, even one with nothing after the point, is
    /// refused, so that an agent never has a place rounded for it.
    #[test]
    fn a_decimal_position_is_refused() {
        let mut editor = Editor::default();
        tool(&mut editor, "add_form", json!({"form": "cube", "at": [4, 0, 0]})).unwrap();
        let before = editor.document.clone();
        for bad in [
            json!([1.5, 0, 0]),
            json!([0, 3.0, 0]),
            json!([0, 0, -0.5]),
            json!(["1", 0, 0]),
            json!([0, 1e300, 0]),
        ] {
            let moved = tool(&mut editor, "update_form", json!({"id": 0, "at": bad}));
            assert_eq!(moved, Err(text::words!("mcp", "at")), "{bad}");
            let added = tool(&mut editor, "add_form", json!({"form": "cube", "grid": 0, "at": bad}));
            assert_eq!(added, Err(text::words!("mcp", "at")), "{bad}");
            assert_eq!(editor.document, before, "{bad} changed something");
        }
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

        // A grid takes any turn and any place, in positional units, and
        // both in one step of undo.
        tool(&mut editor, "update_grid", json!({"grid": 0, "turn": [0, 0, 0.3, 0.9539], "at": [3, 4.5, 20]})).unwrap();
        let grid = *editor.document.grid(0).unwrap();
        assert!(!grid.is_level() && grid.at == [1.5, 2.25, 10.0], "{grid:?}");
        assert_eq!(workspace_of(&mut editor)["grids"][0]["at"], json!([3, 4.5, 20]));
        assert!(workspace_of(&mut editor)["bricks"].as_u64().unwrap() > 50, "turned grids count");
        tool(&mut editor, "undo", json!({})).unwrap();
        assert!(editor.document.grid(0).unwrap().is_level());
        // Any place at all; off whole positional units, a grid is its own.
        tool(&mut editor, "update_grid", json!({"grid": 0, "at": [2.8, 5.2, 20]})).unwrap();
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
}
