//! The launch arguments. Every one is described in `docs/usage.md`, which
//! `--help` prints.

use brickwright_core::form::{Form, Kind};
use std::path::PathBuf;

pub const USAGE: &str = include_str!("../../docs/usage.md");

#[derive(Clone, Debug, PartialEq)]
pub enum Scene {
    Synthetic,
    Shapes,
    Form(Form),
    File(PathBuf),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub scene: Scene,
    pub bricks: usize,
    pub size: (u32, u32),
    /// Degrees round the scene, degrees above the ground, and the distance
    /// as a multiple of the scene's size.
    pub view: [f32; 3],
    pub vsync: bool,
    pub spin: bool,
    pub smoke: bool,
    pub hidden: bool,
    pub screenshot: Option<PathBuf>,
    pub bench: Option<u32>,
    /// Whether a hidden screenshot shows the panel over the scene.
    pub panel: bool,
    /// What else a hidden screenshot shows: rulers, arrows, rings, and
    /// the controls menu.
    pub show: Vec<String>,
    /// Whether the MCP server is started, and the port it listens on.
    pub claude: bool,
    pub port: u16,
    pub copy: bool,
    pub save_world: Option<String>,
    pub replace: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            scene: Scene::Form(Form::new("cube").expect("the cube is a form")),
            bricks: 1_600_000,
            size: (1600, 900),
            view: [35.0, 30.0, 1.0],
            vsync: true,
            spin: false,
            smoke: false,
            hidden: false,
            screenshot: None,
            bench: None,
            panel: false,
            show: Vec::new(),
            claude: false,
            port: 7878,
            copy: false,
            save_world: None,
            replace: false,
        }
    }
}

impl Options {
    /// The editor these options start with: the scene's form as its
    /// document, and `backdrop` as bricks shown beside it.
    pub fn editor(&self, backdrop: Vec<brickwright_core::Brick>) -> crate::editor::Editor {
        use brickwright_core::document::Document;
        let document = match &self.scene {
            Scene::Form(form) => Document::of(*form),
            _ => Document::default(),
        };
        crate::editor::Editor::new(document, backdrop)
    }
}

/// Reads the arguments after the program's name. `Ok(None)` means the user
/// asked for the usage text. An error says which argument is wrong and what
/// it should be.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Option<Options>, String> {
    let mut options = Options::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let mut value = |what: &str| {
            args.next().ok_or_else(|| format!("{arg} needs {what} after it. See --help."))
        };
        match arg.as_str() {
            "--help" | "-h" => return Ok(None),
            "--no-vsync" => options.vsync = false,
            "--spin" => options.spin = true,
            "--smoke" => options.smoke = true,
            "--hidden" => options.hidden = true,
            "--panel" => options.panel = true,
            "--show" => {
                let text = value("what to show, such as rulers,arrows")?;
                for what in text.split(',') {
                    let shown = [
                        "rulers",
                        "arrows",
                        "rings",
                        "controls",
                        "console",
                        "grid",
                        "grids",
                        "slice",
                        "slice-choose",
                        "mirror",
                    ];
                    if !shown.contains(&what) {
                        return Err(format!("--show {what}: give any of rulers, arrows, rings, controls, console, grid, grids, slice, slice-choose and mirror, with commas between."));
                    }
                    options.show.push(what.to_string());
                }
            }
            "--copy" => options.copy = true,
            "--claude" => options.claude = true,
            "--port" => {
                let text = value("a port number")?;
                options.port = number(&text, "--port", 0.0, 65535.0)? as u16;
            }
            "--replace" => options.replace = true,
            "--save-world" => options.save_world = Some(value("a name for the world")?),
            "--scene" => {
                let text = value("\"synthetic\", a form or a file's path")?;
                let parts: Vec<&str> = text.split(':').collect();
                options.scene = match (&parts[..], form(&parts)) {
                    (["synthetic"], _) => Scene::Synthetic,
                    (["shapes"], _) => Scene::Shapes,
                    (_, Some(form)) => Scene::Form(form?),
                    _ => Scene::File(text.into()),
                }
            }
            "--bricks" => {
                let text = value("a number of bricks")?;
                options.bricks = number(&text, "--bricks", 1.0, 16e6)? as usize;
            }
            "--bench" => {
                let text = value("a number of frames")?;
                options.bench = Some(number(&text, "--bench", 1.0, 1e6)? as u32);
            }
            "--screenshot" => options.screenshot = Some(value("a PNG file's path")?.into()),
            "--size" => {
                let text = value("a size such as 1600x900")?;
                let (w, h) = text.split_once('x').ok_or_else(|| {
                    format!("--size {text}: write it as width x height, such as 1600x900.")
                })?;
                let side = |text| number(text, "--size", 16.0, 8192.0).map(|n| n as u32);
                options.size = (side(w)?, side(h)?);
            }
            "--view" => {
                let text = value("turn,tilt,distance such as 35,30,1")?;
                let parts: Vec<&str> = text.split(',').collect();
                let [turn, tilt, distance] = parts[..] else {
                    return Err(format!("--view {text}: write three numbers, such as 35,30,1."));
                };
                options.view = [
                    number(turn, "--view", -3600.0, 3600.0)?,
                    number(tilt, "--view", -89.0, 89.0)?,
                    number(distance, "--view", 0.01, 100.0)?,
                ];
            }
            other => {
                return Err(format!("{other} is not an argument Brickwright knows. See --help."))
            }
        }
    }
    let exports = options.copy || options.save_world.is_some() || options.claude;
    if options.hidden && options.screenshot.is_none() && options.bench.is_none() && !exports {
        return Err("--hidden opens no window, so it needs --screenshot <file>, --bench <frames>, --copy, --save-world <name> or --claude to have something to do.".into());
    }
    if options.replace && options.save_world.is_none() {
        return Err("--replace goes with --save-world <name>: it lets that save write over a world of the same name.".into());
    }
    if !options.hidden && (options.screenshot.is_some() || options.bench.is_some()) {
        return Err("--screenshot and --bench work only with --hidden. Add --hidden.".into());
    }
    Ok(Some(options))
}

/// A form from `--scene`: its key, then its settings in the order of its
/// table, as `cube:17x4x9:2` or `circle:24x4x4:x`. Numbers are joined by
/// `x`; a choice is written as its word. Settings left out are as the
/// form starts (see [`crate::previews`]).
fn form(parts: &[&str]) -> Option<Result<Form, String>> {
    let mut form = crate::previews::Previews::default().form(parts.first()?)?;
    let key = form.key();
    // A part with a digit in it is numbers joined by `x`; one without is a
    // word, which may itself be `x`.
    let numbers = |part: &&str| part.chars().any(|c| c.is_ascii_digit());
    let values: Vec<&str> = parts[1..]
        .iter()
        .flat_map(|part| if numbers(part) { part.split('x').collect() } else { vec![*part] })
        .collect();
    let example = example(&form);
    if values.len() > form.settings().len() {
        return Some(Err(format!("--scene {key}: too many values. Write it like {example}.")));
    }
    for (i, text) in values.iter().enumerate() {
        let setting = form.settings()[i];
        let value = match setting.kind {
            Kind::Choice(words) => words.iter().position(|word| word == text).map(|at| at as i64),
            _ => text.parse::<i64>().ok(),
        };
        match value {
            Some(value) if setting.kind.clamp(value) == value => form.set(i, value),
            _ => {
                let allowed = match setting.kind {
                    Kind::Whole { min, max }
                    | Kind::Unseen { min, max }
                    | Kind::Plus { min, max, .. } => format!("a whole number from {min} to {max}"),
                    Kind::Choice(words) => format!("one of {}", words.join(", ")),
                    Kind::Flag => "0 or 1".into(),
                };
                return Some(Err(format!(
                    "--scene {key}: {text} is not a value for {}. Give {allowed}. Write it like {example}.",
                    setting.key
                )));
            }
        }
    }
    Some(Ok(form))
}

/// How a form is written for `--scene`, with its usual values and what
/// each is: made from the form's table, so every form has one.
fn example(form: &Form) -> String {
    let mut written = form.key().to_string();
    let mut after_number = false;
    for setting in form.settings() {
        let (value, number) = match setting.kind {
            Kind::Choice(words) => (words[setting.usual as usize].to_string(), false),
            _ => (setting.usual.to_string(), true),
        };
        // Numbers in a row are joined by `x`; anything else by a colon.
        written += if after_number && number { "x" } else { ":" };
        written += &value;
        after_number = number;
    }
    let keys: Vec<&str> = form.settings().iter().map(|setting| setting.key).collect();
    format!("{written} ({})", keys.join(", "))
}

fn number(text: &str, arg: &str, least: f32, most: f32) -> Result<f32, String> {
    match text.trim().parse::<f32>() {
        Ok(n) if (least..=most).contains(&n) => Ok(n),
        _ => Err(format!("{arg} {text}: give a number from {least} to {most}.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(line: &str) -> Result<Option<Options>, String> {
        parse(line.split_whitespace().map(String::from))
    }

    #[test]
    fn arguments_are_read() {
        let options =
            parsed("--hidden --bench 50 --size 800x600 --view 10,20,2 --scene a.bwraw --no-vsync");
        let expected = Options {
            hidden: true,
            bench: Some(50),
            size: (800, 600),
            view: [10.0, 20.0, 2.0],
            scene: Scene::File("a.bwraw".into()),
            vsync: false,
            ..Options::default()
        };
        assert_eq!(options, Ok(Some(expected)));
        assert_eq!(parsed(""), Ok(Some(Options::default())));
        assert_eq!(parsed("--help"), Ok(None));
    }

    /// Every launch argument and environment variable is documented: the
    /// usage page names each one the program reads.
    #[test]
    fn every_argument_is_in_the_usage_page() {
        let source = include_str!("args.rs");
        let arguments = source
            .split('"')
            .filter(|word| word.starts_with("--") && word.len() > 2 && !word.contains(' '));
        for argument in arguments {
            assert!(USAGE.contains(&format!("`{argument}")), "{argument} is not in docs/usage.md");
        }
        for variable in [crate::export::save::FOLDER_VARIABLE] {
            assert!(USAGE.contains(variable), "{variable} is not in docs/usage.md");
        }
    }

    #[test]
    fn forms_and_exports_are_read() {
        let scene = |line: &str| parsed(line).unwrap().unwrap().scene;
        use brickwright_core::form::{Circle, Cube};
        let starts = crate::previews::Previews::default().form("cube").unwrap();
        assert_eq!(scene("--scene cube"), Scene::Form(starts), "as the cube starts");
        let sized = Cube { width: 17, depth: 4, height: 9, ..Default::default() };
        assert_eq!(scene("--scene cube:17x4x9"), Scene::Form(Form::Cube(sized)));
        let ring = Circle { radius: 30, thickness: 5, depth: 6, ..Circle::default() };
        assert_eq!(scene("--scene circle:30x5x6"), Scene::Form(Form::Circle(ring)));
        // Settings left out are as the form starts.
        let Some(Form::Arch(starts)) = crate::previews::Previews::default().form("arch") else {
            panic!("an arch starts as an arch")
        };
        let arch = brickwright_core::form::Arch { kind: 1, span: 30, ..starts };
        assert_eq!(scene("--scene arch:pointed:30"), Scene::Form(Form::Arch(arch)));
        assert_eq!(scene("--scene circle.bwraw"), Scene::File("circle.bwraw".into()));

        let options =
            parsed("--hidden --scene cube --copy --save-world tower --replace").unwrap().unwrap();
        assert!(options.copy && options.replace);
        let served = parsed("--claude --hidden --port 0").unwrap().unwrap();
        assert!(served.claude && served.port == 0);
        assert_eq!(parsed("--claude").unwrap().unwrap().port, 7878);
        assert_eq!(options.save_world.as_deref(), Some("tower"));
    }

    #[test]
    fn wrong_arguments_are_refused_with_what_to_do() {
        let wrong = [
            "--size 800",
            "--size 0x600",
            "--bricks many",
            "--bricks 99999999999",
            "--view 1,2",
            "--bench",
            "--hidden",
            "--screenshot a.png",
            "--colour red",
            "--scene cube:1x2x3x99999",
            "--scene cube:0x2x3",
            "--scene arch:gothic",
            "--replace",
            "--port 70000",
            "--show everything",
            "--port",
            "--scene",
        ];
        for line in wrong {
            let said = parsed(line).expect_err(line);
            assert!(said.contains("--"), "{line}: {said}");
        }
    }
}
