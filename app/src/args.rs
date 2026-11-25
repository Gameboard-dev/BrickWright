//! The launch arguments. Every one is described in `usage.txt`, which
//! `--help` prints and the README points to.

use brickwright_core::form::{Circle, Cube, Form};
use std::path::PathBuf;

pub const USAGE: &str = include_str!("usage.txt");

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
    pub copy: bool,
    pub save_world: Option<String>,
    pub replace: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            scene: Scene::Synthetic,
            bricks: 1_600_000,
            size: (1600, 900),
            view: [35.0, 30.0, 1.0],
            vsync: true,
            spin: false,
            smoke: false,
            hidden: false,
            screenshot: None,
            bench: None,
            copy: false,
            save_world: None,
            replace: false,
        }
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
            "--copy" => options.copy = true,
            "--replace" => options.replace = true,
            "--save-world" => options.save_world = Some(value("a name for the world")?),
            "--scene" => {
                let text = value("\"synthetic\", a form or a file's path")?;
                options.scene = match text.split(':').collect::<Vec<_>>()[..] {
                    ["synthetic"] => Scene::Synthetic,
                    ["shapes"] => Scene::Shapes,
                    ["cube", ref rest @ ..] => Scene::Form(Form::Cube(cube(rest)?)),
                    ["circle", ref rest @ ..] => Scene::Form(Form::Circle(circle(rest)?)),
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
    let exports = options.copy || options.save_world.is_some();
    if options.hidden && options.screenshot.is_none() && options.bench.is_none() && !exports {
        return Err("--hidden opens no window, so it needs --screenshot <file>, --bench <frames>, --copy or --save-world <name> to have something to do.".into());
    }
    if options.replace && options.save_world.is_none() {
        return Err("--replace goes with --save-world <name>: it lets that save write over a world of the same name.".into());
    }
    if !options.hidden && (options.screenshot.is_some() || options.bench.is_some()) {
        return Err("--screenshot and --bench work only with --hidden. Add --hidden.".into());
    }
    Ok(Some(options))
}

/// Three sizes written as 17x4x9.
fn sizes(text: &str, what: &str) -> Result<[u32; 3], String> {
    let parts: Vec<&str> = text.split('x').collect();
    let [a, b, c] = parts[..] else {
        return Err(format!("--scene {what}:{text}: write three sizes, such as {what}:24x4x4."));
    };
    let size = |text| number(text, "--scene", 1.0, 4000.0).map(|n| n as u32);
    Ok([size(a)?, size(b)?, size(c)?])
}

/// A cube from what follows `cube` in `--scene`: nothing, its sizes, or its
/// sizes and a wall thickness.
fn cube(rest: &[&str]) -> Result<Cube, String> {
    let usual = Cube::default();
    match rest {
        [] => Ok(usual),
        [size] => Ok(Cube { size: sizes(size, "cube")?, ..usual }),
        [size, wall] => {
            Ok(Cube { size: sizes(size, "cube")?, wall: number(wall, "--scene", 0.0, 2000.0)? as u32 })
        }
        _ => Err("--scene cube: write it as cube, cube:17x4x9 or cube:17x4x9:2 (the last number is the wall thickness of a hollow cube).".into()),
    }
}

/// A circle from what follows `circle` in `--scene`: nothing, its radius,
/// thickness and depth, or those and the axis it faces.
fn circle(rest: &[&str]) -> Result<Circle, String> {
    let usual = Circle::default();
    let sized = |text: &str| {
        sizes(text, "circle").map(|[radius, thickness, depth]| Circle {
            radius,
            thickness,
            depth,
            ..usual
        })
    };
    match rest {
        [] => Ok(usual),
        [size] => sized(size),
        [size, axis] => {
            let facing = ["x", "y", "z"].iter().position(|a| a == axis).ok_or_else(|| {
                format!("--scene circle: {axis} is not an axis. Write x, y or z after the sizes.")
            })?;
            Ok(Circle { facing, ..sized(size)? })
        }
        _ => Err("--scene circle: write it as circle, circle:24x4x4 (radius, thickness, depth) or circle:24x4x4:x.".into()),
    }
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

    #[test]
    fn forms_and_exports_are_read() {
        let scene = |line: &str| parsed(line).unwrap().unwrap().scene;
        assert_eq!(scene("--scene cube"), Scene::Form(Form::Cube(Cube::default())));
        let hollow = Cube { size: [17, 4, 9], wall: 2 };
        assert_eq!(scene("--scene cube:17x4x9:2"), Scene::Form(Form::Cube(hollow)));
        let standing = Circle { radius: 30, thickness: 5, depth: 6, facing: 0 };
        assert_eq!(scene("--scene circle:30x5x6:x"), Scene::Form(Form::Circle(standing)));
        assert_eq!(scene("--scene circle.bwraw"), Scene::File("circle.bwraw".into()));

        let options =
            parsed("--hidden --scene cube --copy --save-world tower --replace").unwrap().unwrap();
        assert!(options.copy && options.replace);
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
            "--scene cube:1x2",
            "--scene cube:0x2x3",
            "--scene circle:24x4x4:w",
            "--replace",
            "--scene",
        ];
        for line in wrong {
            let said = parsed(line).expect_err(line);
            assert!(said.contains("--"), "{line}: {said}");
        }
    }
}
