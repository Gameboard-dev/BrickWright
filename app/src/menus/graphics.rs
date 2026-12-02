//! The Graphics menu: how the picture is drawn, within what the card can do
//! (see `brickwright_render::graphics`), and whether frames wait for the
//! screen. It opens from the Graphics button beside Controls, and is made
//! as the Controls menu is: a window of rows, each a name with its ⓘ on the
//! left and its control on the right.
//!
//! Every setting is a row of [`ROWS`]: its key in the words file and in the
//! saved file, what can be chosen, and where the choice is kept. The table
//! drives the menu, the file read and the file written, so a setting is
//! named once. Each row's words are in `languages/en.json` under
//! `graphics`.
//!
//! What can be chosen is what was found when the card was opened: only the
//! sample counts it can draw. Recommended sets each to what suits the card.
//! The choice is kept in `graphics.json` in the program's own folder, read
//! as input from outside, as `controls.json` is: only the known keys, each
//! of its own type, in a file of bounded size, and held to what the card can
//! do however the file was written. The web page keeps it in the browser's
//! storage, read the same way (see [`crate::places::Place`]).

use crate::{text, ui};
use brickwright_render::graphics::{FULL_SCALE, LEAST_SCALE, SCALE_STEP};
use brickwright_render::{Allowed, Graphics, Shadows};

pub struct GraphicsMenu {
    /// How the picture is drawn now.
    pub chosen: Graphics,
    /// Whether frames wait for the screen.
    pub vsync: bool,
    /// What the card can do.
    allowed: Allowed,
    /// Set when the choice changed, for whoever draws to take it up.
    pub changed: bool,
    /// Where the choice is kept, if anywhere.
    file: Option<crate::places::Place>,
}

/// What the menu chooses, all of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Choice {
    graphics: Graphics,
    vsync: bool,
}

/// What a setting is.
enum Kind {
    /// A number, one of those the card allows. The words under its key say
    /// `one` for 1 and `many` for the rest, with `{n}` for the number.
    Number(fn(&Allowed) -> Vec<u32>),
    /// A percentage on a slider, from `least` to `most` in steps of `step`,
    /// with the words under its key's `unit` after the number.
    Percent { least: u32, most: u32, step: u32 },
    /// One of these words, kept as its number in the list and saved as the
    /// word. Each is named by the words under its key and the word.
    Words(&'static [&'static str]),
    /// On or off.
    Switch,
}

/// One setting: its key in the words file and in the saved file, what it
/// is, and where in the choice it is. A switch is kept as 0 or 1.
struct Row {
    key: &'static str,
    kind: Kind,
    get: fn(&Choice) -> u32,
    set: fn(&mut Choice, u32),
}

/// The words of the kinds of shadow, in the order of [`Shadows::ALL`].
const SHADOWS: [&str; 3] = ["none", "hard", "soft"];

/// The largest number a file may give a setting. Every setting's range is
/// far below it; a larger number is refused as written wrong, and a smaller
/// one is held to its setting's range.
const MOST_NUMBER: u64 = 1000;

/// The settings, in the order of the menu.
const ROWS: [Row; 6] = [
    Row {
        key: "anti_aliasing",
        kind: Kind::Number(|allowed| allowed.samples.clone()),
        get: |choice| choice.graphics.samples,
        set: |choice, n| choice.graphics.samples = n,
    },
    Row {
        key: "resolution",
        kind: Kind::Percent { least: LEAST_SCALE, most: FULL_SCALE, step: SCALE_STEP },
        get: |choice| choice.graphics.scale,
        set: |choice, n| choice.graphics.scale = n,
    },
    Row {
        key: "shadows",
        kind: Kind::Words(&SHADOWS),
        get: |choice| Shadows::ALL.iter().position(|kind| *kind == choice.graphics.shadows).unwrap_or(0) as u32,
        set: |choice, at| {
            let at = usize::try_from(at).unwrap_or(usize::MAX);
            choice.graphics.shadows = Shadows::ALL.get(at).copied().unwrap_or(Shadows::None);
        },
    },
    Row {
        key: "ambient_occlusion",
        kind: Kind::Switch,
        get: |choice| choice.graphics.occlusion as u32,
        set: |choice, on| choice.graphics.occlusion = on != 0,
    },
    Row {
        key: "shiny_plastic",
        kind: Kind::Switch,
        get: |choice| choice.graphics.sheen as u32,
        set: |choice, on| choice.graphics.sheen = on != 0,
    },
    Row {
        key: "vsync",
        kind: Kind::Switch,
        get: |choice| choice.vsync as u32,
        set: |choice, on| choice.vsync = on != 0,
    },
];

impl GraphicsMenu {
    /// What is best for a card that can do `allowed`, kept nowhere.
    pub fn new(allowed: Allowed) -> GraphicsMenu {
        GraphicsMenu { chosen: allowed.best(), vsync: true, allowed, changed: true, file: None }
    }

    /// The choice as the user left it, held to what this card can do, and
    /// kept in its file from now on. A file that cannot be read leaves
    /// what is best, and says why in the log.
    pub fn load(allowed: Allowed) -> GraphicsMenu {
        let mut menu = GraphicsMenu::new(allowed);
        menu.file = crate::places::load(&mut menu);
        menu
    }

    /// Takes settings given at launch (`--graphics`): `key=value` pairs
    /// with commas between, each key a row's, each value a number, `on` or
    /// `off`, or a word, read as a file of them would be.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn take_pairs(&mut self, pairs: &str) -> Result<(), String> {
        let keys = ROWS.map(|row| row.key).join(", ");
        let wrong = || text::words!("launch", "graphics", text = pairs, keys = keys);
        let mut object = serde_json::Map::new();
        for pair in pairs.split(',') {
            let (key, value) = pair.split_once('=').ok_or_else(wrong)?;
            let value = match value {
                "on" => true.into(),
                "off" => false.into(),
                number if number.starts_with(|c: char| c.is_ascii_digit()) => {
                    number.parse::<u64>().map_err(|_| wrong())?.into()
                },
                word => word.into(),
            };
            object.insert(key.to_string(), value);
        }
        crate::places::Kept::take(self, &serde_json::Value::Object(object).to_string())?;
        self.changed = true;
        Ok(())
    }

    /// Another card is drawn with, which can do `allowed`: the choice is
    /// held to it, and drawn with from the next frame.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn allow(&mut self, allowed: Allowed) {
        let asked = self.choice();
        self.allowed = allowed;
        self.hold(asked);
        self.changed = true;
    }

    fn choice(&self) -> Choice {
        Choice { graphics: self.chosen, vsync: self.vsync }
    }

    /// Takes `asked`, held to what the card can do.
    fn hold(&mut self, asked: Choice) {
        (self.chosen, self.vsync) = (self.allowed.hold(asked.graphics), asked.vsync);
    }

    /// The menu, in the middle of the window. `open` is set false when it
    /// is closed, and then it is not shown or laid out at all.
    pub fn show(&mut self, ctx: &egui::Context, open: &mut bool) {
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            *open = false;
        }
        let was = self.choice();
        let mut asked = was;
        let allowed = &self.allowed;
        ui::window(ctx, &text::panel("graphics_title"), [400.0, 290.0], open, |ui| {
            for row in &ROWS {
                let name = text::graphics(row.key, "name");
                ui::setting(ui, (&name, "Menus/Graphics"), |ui| {
                    let mut value = (row.get)(&asked);
                    match row.kind {
                        Kind::Number(offered) => {
                            let named = |n| number(row.key, n);
                            egui::ComboBox::from_id_salt(row.key).selected_text(named(value)).show_ui(ui, |ui| {
                                for n in offered(allowed) {
                                    ui.selectable_value(&mut value, n, named(n));
                                }
                            });
                        },
                        Kind::Percent { least, most, step } => {
                            let slider = egui::Slider::new(&mut value, least..=most)
                                .step_by(f64::from(step))
                                .suffix(text::graphics(row.key, "unit"));
                            ui.add(slider);
                        },
                        Kind::Words(words) => {
                            let named = |at: u32| {
                                let word = words.get(at as usize).copied().unwrap_or_default();
                                text::graphics(row.key, word)
                            };
                            egui::ComboBox::from_id_salt(row.key).selected_text(named(value)).show_ui(ui, |ui| {
                                for at in 0..words.len() as u32 {
                                    ui.selectable_value(&mut value, at, named(at));
                                }
                            });
                        },
                        Kind::Switch => {
                            let mut on = value != 0;
                            ui.add(egui::Checkbox::without_text(&mut on));
                            value = on as u32;
                        },
                    }
                    (row.set)(&mut asked, value);
                });
            }
            ui.add_space(6.0);
            if ui.button(text::panel("graphics_best")).clicked() {
                asked = Choice { graphics: allowed.best(), vsync: true };
            }
        });
        self.hold(asked);
        if self.choice() != was {
            self.changed = true;
            self.keep();
        }
    }

    /// Writes the choice to its file, if it has one.
    fn keep(&self) {
        if let Some(file) = &self.file {
            crate::places::keep(self, file);
        }
    }
}

/// A number of setting `key` as the menu names it.
fn number(key: &str, n: u32) -> String {
    match n {
        1 => text::graphics(key, "one"),
        n => text::filled(&["graphics", key, "many"], &[("n", &n)]),
    }
}

impl crate::places::Kept for GraphicsMenu {
    const FILE: &'static str = "graphics.json";
    /// A few short lines are all a file written here has.
    const MOST_BYTES: u64 = 4 << 10;

    /// Takes a choice from a file's text: an object of the rows' keys, each
    /// of its own type, any of them left out.
    fn take(&mut self, text: &str) -> Result<(), String> {
        let value: serde_json::Value =
            serde_json::from_str(text).map_err(|e| text::words!("files", "not_json", why = e))?;
        let object = value.as_object().ok_or_else(|| text::words!("files", "not_object"))?;
        let mut asked = self.choice();
        for (key, value) in object {
            let Some(row) = ROWS.iter().find(|row| row.key == key) else {
                return Err(text::words!("files", "not_graphics", key = key));
            };
            let taken = match row.kind {
                Kind::Number(_) | Kind::Percent { .. } => {
                    value.as_u64().filter(|n| *n <= MOST_NUMBER).and_then(|n| u32::try_from(n).ok())
                },
                Kind::Words(words) => {
                    value.as_str().and_then(|word| words.iter().position(|w| *w == word)).map(|at| at as u32)
                },
                Kind::Switch => value.as_bool().map(u32::from),
            };
            (row.set)(&mut asked, taken.ok_or_else(|| text::words!("files", "wrong_kind", key = key))?);
        }
        self.hold(asked);
        Ok(())
    }

    /// Each row's key with its setting.
    fn to_json(&self) -> serde_json::Value {
        let choice = self.choice();
        let rows = ROWS.iter().map(|row| {
            let value = (row.get)(&choice);
            let value = match row.kind {
                Kind::Number(_) | Kind::Percent { .. } => value.into(),
                Kind::Words(words) => words.get(value as usize).copied().unwrap_or_default().into(),
                Kind::Switch => (value != 0).into(),
            };
            (row.key.to_string(), value)
        });
        serde_json::Value::Object(rows.collect())
    }

    fn unused(file: &dyn std::fmt::Display, why: &dyn std::fmt::Display) -> String {
        text::words!("files", "graphics_unused", file = file, why = why)
    }

    fn unwritten(file: &dyn std::fmt::Display, why: &dyn std::fmt::Display) -> String {
        text::words!("files", "graphics_unwritten", file = file, why = why)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::places::Kept;

    fn card() -> Allowed {
        Allowed { samples: vec![1, 2, 4], software: false, discrete: false, slow_shadows: false }
    }

    /// A file is read as input from outside: what is known and of its kind
    /// is taken, held to what the card can do; anything else is refused
    /// whole, and what is best stays.
    #[test]
    fn a_kept_choice_is_held_to_the_card_and_a_hostile_file_is_refused() {
        let mut menu = GraphicsMenu::new(card());
        let file = r#"{"anti_aliasing": 8, "resolution": 62, "shadows": "hard",
            "ambient_occlusion": false, "shiny_plastic": false, "vsync": false}"#;
        menu.take(file).unwrap();
        // 8 samples, which the card can't draw, are held to its most, and
        // the scale to its nearest step.
        let held = Graphics { samples: 4, scale: 60, shadows: Shadows::Hard, occlusion: false, sheen: false };
        assert_eq!(menu.chosen, held);
        assert!(!menu.vsync);
        let written = menu.to_json();
        assert_eq!(written.as_object().unwrap().len(), ROWS.len(), "every row is written");
        assert_eq!(written["shadows"], "hard", "a choice of words is written as its word");
        let mut again = GraphicsMenu::new(card());
        again.take(&written.to_string()).unwrap();
        assert_eq!((again.chosen, again.vsync), (menu.chosen, menu.vsync), "reads back as written");
        for hostile in [
            "[]",
            "{\"anti_aliasing\": \"4; rm -rf\"}",
            "{\"resolution\": -1}",
            "{\"resolution\": 99999999999}",
            "{\"anti_aliasing\": 99999999999}",
            "{\"path\": \"C:/Windows\"}",
            "{\"shadows\": 1}",
            "{\"shadows\": \"soft & hard\"}",
            "{\"shadows\": true}",
            "{\"vsync\": \"yes\"}",
            "not json",
        ] {
            let mut menu = GraphicsMenu::new(card());
            assert!(menu.take(hostile).is_err(), "{hostile}");
            assert_eq!(menu.chosen, card().best(), "{hostile}: what is best stays");
        }
    }

    /// Settings given at launch are read as a file of them is: numbers,
    /// on and off, and words.
    #[test]
    fn settings_given_at_launch_are_taken() {
        let mut menu = GraphicsMenu::new(card());
        menu.take_pairs("shadows=none,resolution=50,ambient_occlusion=off,anti_aliasing=2").unwrap();
        let taken = Graphics { samples: 2, scale: 50, shadows: Shadows::None, occlusion: false, ..card().best() };
        assert_eq!(menu.chosen, taken);
        for wrong in ["shadows", "shadows=many", "resolution=5x", "vsync=1;off"] {
            assert!(GraphicsMenu::new(card()).take_pairs(wrong).is_err(), "{wrong}");
        }
    }

    /// Every row has its name, the words its kind needs, and its help.
    #[test]
    fn every_graphics_setting_has_its_words() {
        assert_eq!(SHADOWS.len(), Shadows::ALL.len(), "a word for every kind of shadow");
        for row in &ROWS {
            let own = match row.kind {
                Kind::Number(_) => &["one", "many"][..],
                Kind::Percent { .. } => &["unit"],
                Kind::Words(words) => words,
                Kind::Switch => &[],
            };
            for what in ["name"].iter().chain(own) {
                let words = text::graphics(row.key, what);
                assert!(!words.starts_with("graphics."), "{} {what}", row.key);
            }
            if let Kind::Number(_) = row.kind {
                assert!(number(row.key, 2).contains('2'), "{}: {{n}} in `many`", row.key);
            }
            // Its ⓘ opens the help at a heading of its name.
            let name = text::graphics(row.key, "name");
            assert!(crate::menus::help::has("Menus/Graphics", Some(&name)), "{name} has no heading in its help");
        }
    }
}
