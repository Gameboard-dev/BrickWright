//! The Graphics menu: how the picture is drawn, within what the card can do
//! (see `brickwright_render::graphics`), and whether frames wait for the
//! screen. It opens from the Graphics button beside Controls, and is made
//! as the Controls menu is: a window of rows, each a name with its help
//! beneath and its control on the right.
//!
//! Every setting is a row of [`ROWS`]: its key in the words file and in the
//! saved file, what can be chosen, and where the choice is kept. The table
//! drives the menu, the file read and the file written, so a setting is
//! named once. Each row's words are in `languages/en.json` under
//! `graphics`.
//!
//! What can be chosen is what was found when the card was opened: only the
//! sample counts it can draw, and shadows only where they come out right.
//! "Best for this computer" sets each to what suits the card. The choice
//! is kept in `graphics.json` in the program's own folder, read as input
//! from outside, as `controls.json` is: only the known keys, each of its
//! own type, in a file of bounded size, and held to what the card can do
//! however the file was written. A web page keeps what is best.

use crate::{text, ui};
use brickwright_render::{Allowed, Graphics};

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
    #[cfg(not(target_arch = "wasm32"))]
    file: Option<std::path::PathBuf>,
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
    /// On or off, where the card allows it with the rest of the choice as
    /// it is. Where not, it is greyed, shows what is drawn, and its help is
    /// the words under its key's `unavailable`.
    Switch(fn(&Allowed, &Graphics) -> bool),
}

/// One setting: its key in the words file and in the saved file, what it
/// is, and where in the choice it is. A switch is kept as 0 or 1.
struct Row {
    key: &'static str,
    kind: Kind,
    get: fn(&Choice) -> u32,
    set: fn(&mut Choice, u32),
}

/// The settings, in the order of the menu.
const ROWS: [Row; 7] = [
    Row {
        key: "samples",
        kind: Kind::Number(|allowed| allowed.samples.clone()),
        get: |choice| choice.graphics.samples,
        set: |choice, n| choice.graphics.samples = n,
    },
    Row {
        key: "shrink",
        kind: Kind::Number(|_| (1..=brickwright_render::graphics::MOST_SHRINK).collect()),
        get: |choice| choice.graphics.shrink,
        set: |choice, n| choice.graphics.shrink = n,
    },
    Row {
        key: "shadows",
        kind: Kind::Switch(|allowed, _| allowed.shadows),
        get: |choice| choice.graphics.shadows as u32,
        set: |choice, on| choice.graphics.shadows = on != 0,
    },
    Row {
        key: "soft_shadows",
        // Soft shadows are shadows made soft: with none, there are none.
        kind: Kind::Switch(|allowed, graphics| allowed.shadows && graphics.shadows),
        get: |choice| choice.graphics.soft_shadows as u32,
        set: |choice, on| choice.graphics.soft_shadows = on != 0,
    },
    Row {
        key: "occlusion",
        kind: Kind::Switch(|_, _| true),
        get: |choice| choice.graphics.occlusion as u32,
        set: |choice, on| choice.graphics.occlusion = on != 0,
    },
    Row {
        key: "sheen",
        kind: Kind::Switch(|_, _| true),
        get: |choice| choice.graphics.sheen as u32,
        set: |choice, on| choice.graphics.sheen = on != 0,
    },
    Row {
        key: "vsync",
        kind: Kind::Switch(|_, _| true),
        get: |choice| choice.vsync as u32,
        set: |choice, on| choice.vsync = on != 0,
    },
];

impl GraphicsMenu {
    /// What is best for a card that can do `allowed`, kept nowhere.
    pub fn new(allowed: Allowed) -> GraphicsMenu {
        GraphicsMenu {
            chosen: allowed.best(),
            vsync: true,
            allowed,
            changed: true,
            #[cfg(not(target_arch = "wasm32"))]
            file: None,
        }
    }

    /// The choice as the user left it, held to what this card can do, and
    /// kept in its file from now on. A file that cannot be read leaves
    /// what is best, and says why in the log.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load(allowed: Allowed) -> GraphicsMenu {
        let mut menu = GraphicsMenu::new(allowed);
        menu.file = crate::places::load(&mut menu);
        menu
    }

    /// Takes settings given at launch (`--graphics`): `key=value` pairs
    /// with commas between, each key a row's, each value a number or `on`
    /// or `off`, read as a file of them would be.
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
                number => number.parse::<u64>().map_err(|_| wrong())?.into(),
            };
            object.insert(key.to_string(), value);
        }
        crate::places::Kept::take(self, &serde_json::Value::Object(object).to_string())?;
        self.changed = true;
        Ok(())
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
        ui::window(ctx, &text::panel("graphics_title"), [470.0, 380.0], open, |ui| {
            ui.label(ui::small(text::panel("graphics_how")));
            ui.add_space(6.0);
            for row in &ROWS {
                let name = text::graphics(row.key, "name");
                let help = match row.kind {
                    Kind::Switch(can) if !can(allowed, &asked.graphics) => {
                        text::graphics(row.key, "unavailable")
                    }
                    _ => text::graphics(row.key, "help"),
                };
                ui::setting(ui, (&name, "Menus/Graphics"), &help, |ui| {
                    let mut value = (row.get)(&asked);
                    match row.kind {
                        Kind::Number(offered) => {
                            egui::ComboBox::from_id_salt(row.key)
                                .selected_text(number(row.key, value))
                                .show_ui(ui, |ui| {
                                    for n in offered(allowed) {
                                        ui.selectable_value(&mut value, n, number(row.key, n));
                                    }
                                });
                        }
                        Kind::Switch(can) => {
                            let mut on = value != 0;
                            let can = can(allowed, &asked.graphics);
                            ui.add_enabled(can, egui::Checkbox::without_text(&mut on));
                            value = on as u32;
                        }
                    }
                    (row.set)(&mut asked, value);
                });
            }
            ui.add_space(6.0);
            let best = ui.button(text::panel("graphics_best"));
            if ui::Tip::tip(best, text::panel("graphics_best_help")).clicked() {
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
        #[cfg(not(target_arch = "wasm32"))]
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

#[cfg(not(target_arch = "wasm32"))]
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
                Kind::Number(_) => value.as_u64().filter(|n| *n <= 64).map(|n| n as u32),
                Kind::Switch(_) => value.as_bool().map(u32::from),
            };
            (row.set)(
                &mut asked,
                taken.ok_or_else(|| text::words!("files", "wrong_kind", key = key))?,
            );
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
                Kind::Number(_) => value.into(),
                Kind::Switch(_) => (value != 0).into(),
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
        Allowed { samples: vec![1, 2, 4], shadows: true, software: false, discrete: false }
    }

    /// A file is read as input from outside: what is known and of its kind
    /// is taken, held to what the card can do; anything else is refused
    /// whole, and what is best stays.
    #[test]
    fn a_kept_choice_is_held_to_the_card_and_a_hostile_file_is_refused() {
        let mut menu = GraphicsMenu::new(card());
        let file = r#"{"samples": 8, "shrink": 3, "shadows": false, "soft_shadows": true,
            "occlusion": false, "sheen": false, "vsync": false}"#;
        menu.take(file).unwrap();
        // Soft shadows asked for without shadows are not drawn.
        let held = Graphics {
            samples: 4,
            shrink: 3,
            shadows: false,
            soft_shadows: false,
            occlusion: false,
            sheen: false,
        };
        assert_eq!(menu.chosen, held);
        assert!(!menu.vsync);
        let written = menu.to_json();
        assert_eq!(written.as_object().unwrap().len(), ROWS.len(), "every row is written");
        let mut again = GraphicsMenu::new(card());
        again.take(&written.to_string()).unwrap();
        assert_eq!((again.chosen, again.vsync), (menu.chosen, menu.vsync), "reads back as written");
        for hostile in [
            "[]",
            "{\"samples\": \"4; rm -rf\"}",
            "{\"shrink\": -1}",
            "{\"samples\": 99999999999}",
            "{\"path\": \"C:/Windows\"}",
            "{\"shadows\": 1}",
            "{\"vsync\": \"yes\"}",
            "not json",
        ] {
            let mut menu = GraphicsMenu::new(card());
            assert!(menu.take(hostile).is_err(), "{hostile}");
            assert_eq!(menu.chosen, card().best(), "{hostile}: what is best stays");
        }
    }

    /// Every row has its name and help, and the words its kind needs.
    #[test]
    fn every_graphics_setting_has_its_words() {
        for row in &ROWS {
            let own = match row.kind {
                Kind::Number(_) => &["one", "many"][..],
                Kind::Switch(_) => &[],
            };
            for what in ["name", "help"].iter().chain(own) {
                let words = text::graphics(row.key, what);
                assert!(!words.starts_with("graphics."), "{} {what}", row.key);
            }
            if let Kind::Number(_) = row.kind {
                assert!(number(row.key, 2).contains('2'), "{}: {{n}} in `many`", row.key);
            }
        }
        // Where the card can't do it, a switch says why.
        for key in ["shadows", "soft_shadows"] {
            assert!(!text::graphics(key, "unavailable").starts_with("graphics."), "{key}");
        }
    }
}
