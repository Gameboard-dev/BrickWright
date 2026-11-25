//! The launch arguments. Every one is described in `usage.txt`, which
//! `--help` prints and the README points to.

use std::path::PathBuf;

pub const USAGE: &str = include_str!("usage.txt");

#[derive(Clone, Debug, PartialEq)]
pub enum Scene {
    Synthetic,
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
            "--scene" => {
                options.scene = match value("\"synthetic\" or a file's path")?.as_str() {
                    "synthetic" => Scene::Synthetic,
                    path => Scene::File(path.into()),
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
    if options.hidden && options.screenshot.is_none() && options.bench.is_none() {
        return Err("--hidden opens no window, so it needs --screenshot <file> or --bench <frames> to have something to do.".into());
    }
    if !options.hidden && (options.screenshot.is_some() || options.bench.is_some()) {
        return Err("--screenshot and --bench work only with --hidden. Add --hidden.".into());
    }
    Ok(Some(options))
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
            "--scene",
        ];
        for line in wrong {
            let said = parsed(line).expect_err(line);
            assert!(said.contains("--"), "{line}: {said}");
        }
    }
}
