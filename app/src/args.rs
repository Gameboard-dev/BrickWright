//! The launch arguments. Every one is described in `docs/usage.md`, which
//! `--help` prints.

use crate::text;
use brickwright_core::form::{Form, Kind};
use std::path::PathBuf;

pub const USAGE: &str = include_str!("../../docs/usage.md");

#[derive(Clone, Debug, PartialEq)]
pub enum Scene {
    /// A generated landscape, for measuring frame times.
    #[cfg(feature = "dev")]
    Synthetic,
    /// Every shape of brick, for checking the renderer.
    #[cfg(feature = "dev")]
    Shapes,
    /// Bricks seen through, for checking how glass is drawn: one of
    /// `scene::GLASS_SCENES`.
    #[cfg(feature = "dev")]
    Glass(String),
    Form(Form),
    File(PathBuf),
}

/// What only a build for development takes: measuring frame times, test
/// scenes, and pictures of what the window shows only on request. A build
/// made with `--features dev` has it; any other build has none of it, and
/// says so of these arguments (see docs/usage.md).
#[cfg(feature = "dev")]
#[derive(Clone, Debug, PartialEq)]
pub struct Dev {
    /// About how many bricks the synthetic scene has.
    pub bricks: usize,
    pub vsync: bool,
    pub spin: bool,
    pub smoke: bool,
    pub bench: Option<u32>,
    /// Whether hidden mode measures resting in the background (see
    /// `crate::hidden`).
    pub rest_test: bool,
    /// What else a hidden screenshot shows: rulers, arrows, rings, the
    /// controls menu and the tools.
    pub show: Vec<String>,
    /// Whether only a software renderer is opened (WARP on Windows,
    /// lavapipe on Linux), to see the program as a computer with no card
    /// sees it.
    pub software: bool,
    /// A material, its intensity from 0 to 10, and a colour if one is
    /// given, for the whole scene: to see a material on a form, and to
    /// measure it over a large scene.
    pub material: Option<(u8, u8, Option<[u8; 3]>)>,
    /// The time in seconds that pictures drawn with no window are drawn at,
    /// which places a hologram's moving stripes.
    pub time: f32,
    /// Graphics settings as `key=value` pairs, for pictures and frame
    /// times with a setting other than what is best for the card.
    pub graphics: Option<String>,
}

#[cfg(feature = "dev")]
impl Default for Dev {
    fn default() -> Dev {
        Dev {
            bricks: 1_600_000,
            vsync: true,
            spin: false,
            smoke: false,
            bench: None,
            rest_test: false,
            show: Vec::new(),
            software: false,
            material: None,
            time: 0.0,
            graphics: None,
        }
    }
}

/// The arguments only a build for development takes.
#[cfg(not(feature = "dev"))]
const DEV_ONLY: [&str; 12] = [
    "--material",
    "--graphics",
    "--time",
    "--bricks",
    "--no-vsync",
    "--spin",
    "--smoke",
    "--bench",
    "--rest-test",
    "--show",
    "--software",
    "synthetic",
];

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub scene: Scene,
    pub size: (u32, u32),
    /// Degrees round the scene, degrees above the ground, and the distance
    /// as a multiple of the scene's size.
    pub view: [f32; 3],
    pub hidden: bool,
    pub screenshot: Option<PathBuf>,
    /// Whether a hidden screenshot shows the panel over the scene.
    pub panel: bool,
    #[cfg(feature = "dev")]
    pub dev: Dev,
    /// Whether the MCP server is started, and the port it listens on.
    pub claude: bool,
    pub port: u16,
    /// Whether the MCP server is started open, with no secret.
    pub no_secret: bool,
    /// Whether the program only prints the headers an AI model's client
    /// sends to the MCP server, and stops.
    pub mcp_headers: bool,
    /// Whether the window never rests in the background (see
    /// `crate::rest`).
    pub no_rest: bool,
    pub copy: bool,
    pub save_world: Option<String>,
    pub replace: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            scene: Scene::Form(Form::new("cube").expect("the cube is a form")),
            size: (1600, 900),
            view: [35.0, 30.0, 1.0],
            hidden: false,
            screenshot: None,
            panel: false,
            #[cfg(feature = "dev")]
            dev: Dev::default(),
            claude: false,
            port: 7878,
            no_secret: false,
            mcp_headers: false,
            no_rest: false,
            copy: false,
            save_world: None,
            replace: false,
        }
    }
}

/// What the program does where only a build for development could be told
/// otherwise: in any other build these are fixed, and the code that would
/// do otherwise is left out of it.
impl Options {
    /// Whether frames wait for the screen.
    pub fn vsync(&self) -> bool {
        #[cfg(feature = "dev")]
        return self.dev.vsync;
        #[cfg(not(feature = "dev"))]
        true
    }

    /// Whether the camera turns steadily, drawing frames with no input.
    pub fn spin(&self) -> bool {
        #[cfg(feature = "dev")]
        return self.dev.spin;
        #[cfg(not(feature = "dev"))]
        false
    }

    /// Whether this is the window's self-test.
    pub fn smoke(&self) -> bool {
        #[cfg(feature = "dev")]
        return self.dev.smoke;
        #[cfg(not(feature = "dev"))]
        false
    }

    /// How many frames to time, if frames are to be timed.
    pub fn bench(&self) -> Option<u32> {
        #[cfg(feature = "dev")]
        return self.dev.bench;
        #[cfg(not(feature = "dev"))]
        None
    }

    /// Whether hidden mode measures resting in the background.
    pub fn rest_test(&self) -> bool {
        #[cfg(feature = "dev")]
        return self.dev.rest_test;
        #[cfg(not(feature = "dev"))]
        false
    }

    /// Whether a hidden screenshot shows `what` (see `--show`).
    pub fn shows(&self, what: &str) -> bool {
        #[cfg(feature = "dev")]
        return self.dev.show.iter().any(|shown| shown == what);
        #[cfg(not(feature = "dev"))]
        {
            let _ = what;
            false
        }
    }

    /// Graphics settings given at launch, as `key=value` pairs.
    pub fn graphics(&self) -> Option<&str> {
        #[cfg(feature = "dev")]
        return self.dev.graphics.as_deref();
        #[cfg(not(feature = "dev"))]
        None
    }

    /// The time in seconds a picture drawn with no window is drawn at.
    pub fn time(&self) -> f32 {
        #[cfg(feature = "dev")]
        return self.dev.time;
        #[cfg(not(feature = "dev"))]
        0.0
    }

    /// Whether the card is opened only as a software renderer.
    pub fn software(&self) -> bool {
        #[cfg(feature = "dev")]
        return self.dev.software;
        #[cfg(not(feature = "dev"))]
        false
    }

    /// The editor these options start with: the scene's form as its
    /// document, and `backdrop` as bricks shown beside it.
    pub fn editor(&self, backdrop: Vec<brickwright_core::Brick>) -> crate::editor::Editor {
        use brickwright_core::document::Document;
        #[cfg_attr(not(feature = "dev"), allow(unused_mut))]
        let mut document = match &self.scene {
            Scene::Form(form) => Document::of(*form),
            _ => Document::default(),
        };
        #[cfg(feature = "dev")]
        if let Some(material) = self.dev.material {
            for id in document.forms().iter().map(|placed| placed.id).collect::<Vec<_>>() {
                document.change(id, |placed| {
                    (placed.material, placed.colour) = crate::scene::paint(material, placed.colour);
                });
            }
        }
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
        let mut value = |what: String| {
            args.next().ok_or_else(|| text::words!("launch", "needs", arg = arg, what = what))
        };
        match arg.as_str() {
            "--help" | "-h" => return Ok(None),
            #[cfg(feature = "dev")]
            "--no-vsync" => options.dev.vsync = false,
            #[cfg(feature = "dev")]
            "--spin" => options.dev.spin = true,
            #[cfg(feature = "dev")]
            "--smoke" => options.dev.smoke = true,
            #[cfg(feature = "dev")]
            "--rest-test" => options.dev.rest_test = true,
            #[cfg(feature = "dev")]
            "--software" => options.dev.software = true,
            #[cfg(feature = "dev")]
            "--time" => {
                let text = value(text::words!("launch", "time_value"))?;
                options.dev.time = number(&text, "--time", 0.0, 1e6)?;
            }
            #[cfg(feature = "dev")]
            "--graphics" => {
                options.dev.graphics = Some(value(text::words!("launch", "graphics_value"))?);
            }
            #[cfg(feature = "dev")]
            "--material" => {
                let text = value(text::words!("launch", "material_value"))?;
                let wrong = || text::words!("launch", "material", text = text);
                let parts: Vec<&str> = text.split(':').collect();
                let (material, intensity, colour) = match parts[..] {
                    [material, intensity] => (material, intensity, None),
                    [material, intensity, colour] => (material, intensity, Some(colour)),
                    _ => return Err(wrong()),
                };
                let most = brickwright_core::brick::MATERIALS - 1;
                let material = number(material, "--material", 0.0, most as f32)?;
                let intensity = number(intensity, "--material", 0.0, 10.0)?;
                let colour = match colour {
                    Some(hex) => {
                        let [r, g, b, _] =
                            crate::saves::colour_in(&format!("#{hex}")).ok_or_else(wrong)?;
                        Some([r, g, b])
                    }
                    None => None,
                };
                options.dev.material = Some((material as u8, intensity as u8, colour));
            }
            "--hidden" => options.hidden = true,
            "--panel" => options.panel = true,
            #[cfg(feature = "dev")]
            "--show" => {
                let text = value(text::words!("launch", "show_value"))?;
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
                        "flip",
                        "graphics",
                        "help",
                    ];
                    if !shown.contains(&what) {
                        let shown = shown.join(", ");
                        return Err(text::words!("launch", "show", what = what, shown = shown));
                    }
                    options.dev.show.push(what.to_string());
                }
            }
            "--copy" => options.copy = true,
            "--claude" => options.claude = true,
            "--no-secret" => options.no_secret = true,
            "--mcp-headers" => options.mcp_headers = true,
            "--no-rest" => options.no_rest = true,
            "--port" => {
                let text = value(text::words!("launch", "port_value"))?;
                options.port = number(&text, "--port", 0.0, 65535.0)? as u16;
            }
            "--replace" => options.replace = true,
            "--save-world" => {
                options.save_world = Some(value(text::words!("launch", "world_value"))?)
            }
            "--scene" => {
                let text = value(text::words!("launch", "scene_value"))?;
                let parts: Vec<&str> = text.split(':').collect();
                options.scene = match (&parts[..], form(&parts)) {
                    #[cfg(feature = "dev")]
                    (["synthetic"], _) => Scene::Synthetic,
                    #[cfg(feature = "dev")]
                    (["shapes"], _) => Scene::Shapes,
                    #[cfg(feature = "dev")]
                    (["glass", subject], _) if crate::scene::GLASS_SCENES.contains(subject) => {
                        Scene::Glass(subject.to_string())
                    }
                    #[cfg(feature = "dev")]
                    (["glass", ..], _) => {
                        let scenes = crate::scene::GLASS_SCENES.join(", ");
                        return Err(text::words!("launch", "glass", text = text, scenes = scenes));
                    }
                    #[cfg(not(feature = "dev"))]
                    (["synthetic" | "shapes"] | ["glass", ..], _) => return Err(dev_only(&text)),
                    (_, Some(form)) => Scene::Form(form?),
                    _ => Scene::File(text.into()),
                }
            }
            #[cfg(feature = "dev")]
            "--bricks" => {
                let text = value(text::words!("launch", "bricks_value"))?;
                options.dev.bricks = number(&text, "--bricks", 1.0, 16e6)? as usize;
            }
            #[cfg(feature = "dev")]
            "--bench" => {
                let text = value(text::words!("launch", "bench_value"))?;
                options.dev.bench = Some(number(&text, "--bench", 1.0, 1e6)? as u32);
            }
            "--screenshot" => {
                options.screenshot = Some(value(text::words!("launch", "screenshot_value"))?.into())
            }
            "--size" => {
                let text = value(text::words!("launch", "size_value"))?;
                let (w, h) = text
                    .split_once('x')
                    .ok_or_else(|| text::words!("launch", "size", text = text))?;
                let side = |text| number(text, "--size", 16.0, 8192.0).map(|n| n as u32);
                options.size = (side(w)?, side(h)?);
            }
            "--view" => {
                let text = value(text::words!("launch", "view_value"))?;
                let parts: Vec<&str> = text.split(',').collect();
                let [turn, tilt, distance] = parts[..] else {
                    return Err(text::words!("launch", "view", text = text));
                };
                options.view = [
                    number(turn, "--view", -3600.0, 3600.0)?,
                    number(tilt, "--view", -89.0, 89.0)?,
                    number(distance, "--view", 0.01, 100.0)?,
                ];
            }
            #[cfg(not(feature = "dev"))]
            other if DEV_ONLY.contains(&other) => return Err(dev_only(other)),
            other => return Err(text::words!("launch", "unknown", arg = other)),
        }
    }
    let exports = options.copy || options.save_world.is_some() || options.claude;
    let measures = options.bench().is_some() || options.rest_test();
    if options.hidden && options.screenshot.is_none() && !measures && !exports {
        return Err(text::words!("launch", "hidden_alone"));
    }
    if options.no_secret && !options.claude {
        return Err(text::words!("launch", "no_secret_alone"));
    }
    if options.replace && options.save_world.is_none() {
        return Err(text::words!("launch", "replace_alone"));
    }
    if !options.hidden && (options.screenshot.is_some() || measures) {
        return Err(text::words!("launch", "not_hidden"));
    }
    Ok(Some(options))
}

/// A form from `--scene`: its key, then its settings in the order of its
/// table, as `cube:17x4x9` or `circle:24x4x4x14x0:tube`. Numbers are joined by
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
        return Some(Err(text::words!("launch", "many_values", key = key, example = example)));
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
                // As the command line writes it: a choice's word bare, and
                // a flag as a digit.
                let allowed = match setting.kind {
                    Kind::Choice(words) => {
                        text::words!("launch", "choice", words = words.join(", "))
                    }
                    Kind::Flag => text::words!("launch", "flag"),
                    kind => crate::saves::wanted(kind),
                };
                return Some(Err(text::words!(
                    "launch",
                    "wrong_value",
                    key = key,
                    text = text,
                    setting = setting.key,
                    allowed = allowed,
                    example = example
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

/// Why an argument for development is refused by a build made without it.
#[cfg(not(feature = "dev"))]
fn dev_only(what: &str) -> String {
    text::words!("launch", "dev_only", arg = what)
}

fn number(text: &str, arg: &str, least: f32, most: f32) -> Result<f32, String> {
    match text.trim().parse::<f32>() {
        Ok(n) if (least..=most).contains(&n) => Ok(n),
        _ => Err(text::words!(
            "launch",
            "number",
            arg = arg,
            text = text,
            least = least,
            most = most
        )),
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
            parsed("--hidden --screenshot a.png --size 800x600 --view 10,20,2 --scene a.bwraw");
        let expected = Options {
            hidden: true,
            screenshot: Some("a.png".into()),
            size: (800, 600),
            view: [10.0, 20.0, 2.0],
            scene: Scene::File("a.bwraw".into()),
            ..Options::default()
        };
        assert_eq!(options, Ok(Some(expected)));
        assert_eq!(parsed(""), Ok(Some(Options::default())));
        assert_eq!(parsed("--help"), Ok(None));
    }

    /// A build for development reads what only it takes.
    #[cfg(feature = "dev")]
    #[test]
    fn arguments_for_development_are_read() {
        let line =
            "--hidden --bench 50 --no-vsync --show rulers,slice --software --scene synthetic";
        let options = parsed(&format!("{line} --material 4:7")).unwrap().unwrap();
        assert_eq!(options.dev.material, Some((4, 7, None)));
        assert_eq!(parsed(&format!("{line} --time 2.5")).unwrap().unwrap().time(), 2.5);
        let white = parsed(&format!("{line} --material 3:0:ffffff")).unwrap().unwrap();
        assert_eq!(white.dev.material, Some((3, 0, Some([255; 3]))));
        for wrong in ["4", "6:1", "4:11", "x:1", "4:1:fff", "4:1:ffffff:2"] {
            assert!(parsed(&format!("{line} --material {wrong}")).is_err(), "{wrong}");
        }
        assert_eq!(options.bench(), Some(50));
        assert!(!options.vsync() && options.software() && options.shows("slice"));
        assert!(!options.shows("rings") && options.scene == Scene::Synthetic);
        let glass = parsed("--hidden --bench 5 --scene glass:sphere").unwrap().unwrap();
        assert_eq!(glass.scene, Scene::Glass("sphere".into()));
        assert!(parsed("--hidden --bench 5 --scene glass:jar").unwrap_err().contains("sphere"));
    }

    /// Any other build leaves them out, and says how to build one that
    /// takes them.
    #[cfg(not(feature = "dev"))]
    #[test]
    fn arguments_for_development_are_refused_by_other_builds() {
        let lines = [
            "--spin",
            "--smoke",
            "--no-vsync",
            "--bench 5",
            "--show rulers",
            "--software",
            "--material 4:5",
            "--time 1",
            "--rest-test",
        ];
        let scenes = ["--scene synthetic", "--scene shapes", "--scene glass:panes"];
        for line in lines.into_iter().chain(["--bricks 9"]).chain(scenes) {
            // The argument refused is the first word, or for a scene the
            // scene's name.
            let said = parsed(line).unwrap_err();
            let words: Vec<&str> = line.split(' ').collect();
            assert!(words.iter().any(|word| said == dev_only(word)), "{line}: {said}");
        }
        let options = parsed("").unwrap().unwrap();
        assert!(
            options.vsync() && !options.spin() && !options.smoke() && options.bench().is_none()
        );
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
        assert!(parsed("--no-rest").unwrap().unwrap().no_rest);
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
