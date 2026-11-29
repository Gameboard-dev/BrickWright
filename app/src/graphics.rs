//! The Graphics menu: how the picture is drawn, within what the card can do
//! (see `brickwright_render::graphics`), and whether frames wait for the
//! screen. It opens from the Graphics button beside Controls, and is made
//! as the Controls menu is: a window of rows, each a name with its help
//! beneath and its control on the right.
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
use serde_json::{json, Value};

/// The largest graphics file read, in bytes: a few short lines are all a
/// file written here has.
#[cfg(not(target_arch = "wasm32"))]
const MOST_BYTES: u64 = 4 << 10;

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
        let Some(file) = crate::places::data().map(|data| data.join("graphics.json")) else {
            return menu;
        };
        if let Some(text) = crate::places::read_kept(&file, MOST_BYTES) {
            if let Err(why) = text.and_then(|text| menu.take(&text)) {
                let file = file.display();
                crate::log(
                    "warn",
                    &text::words!("files", "graphics_unused", file = file, why = why),
                );
            }
        }
        menu.file = Some(file);
        menu
    }

    /// Takes a choice from a file's text: an object of the four known
    /// keys, each of its own type, any of them left out.
    fn take(&mut self, text: &str) -> Result<(), String> {
        let value: Value =
            serde_json::from_str(text).map_err(|e| text::words!("files", "not_json", why = e))?;
        let object = value.as_object().ok_or_else(|| text::words!("files", "not_object"))?;
        let mut asked = self.chosen;
        let mut vsync = self.vsync;
        for (key, value) in object {
            let whole = || value.as_u64().filter(|n| *n <= 64).map(|n| n as u32);
            let wrong = || text::words!("files", "wrong_kind", key = key);
            match key.as_str() {
                "samples" => asked.samples = whole().ok_or_else(wrong)?,
                "shrink" => asked.shrink = whole().ok_or_else(wrong)?,
                "shadows" => asked.shadows = value.as_bool().ok_or_else(wrong)?,
                "vsync" => vsync = value.as_bool().ok_or_else(wrong)?,
                other => return Err(text::words!("files", "not_graphics", key = other)),
            }
        }
        (self.chosen, self.vsync) = (self.allowed.hold(asked), vsync);
        Ok(())
    }

    fn to_json(&self) -> Value {
        let Graphics { samples, shrink, shadows } = self.chosen;
        json!({ "samples": samples, "shrink": shrink, "shadows": shadows, "vsync": self.vsync })
    }

    /// The menu, in the middle of the window. `open` is set false when it
    /// is closed, and then it is not shown or laid out at all.
    pub fn show(&mut self, ctx: &egui::Context, open: &mut bool) {
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            *open = false;
        }
        let was = (self.chosen, self.vsync);
        let mut asked = self.chosen;
        ui::window(ctx, &text::panel("graphics_title"), [470.0, 380.0], open, |ui| {
            ui.label(ui::small(text::panel("graphics_how")));
            ui.add_space(6.0);
            ui::setting(
                ui,
                (&text::graphics("samples", "name"), "Menus/Graphics"),
                &text::graphics("samples", "help"),
                |ui| {
                    let named = |n: u32| match n {
                        1 => text::graphics("samples", "off"),
                        n => text::words!("panel", "samples", n = n),
                    };
                    egui::ComboBox::from_id_salt("samples")
                        .selected_text(named(asked.samples))
                        .show_ui(ui, |ui| {
                            for &n in &self.allowed.samples {
                                ui.selectable_value(&mut asked.samples, n, named(n));
                            }
                        });
                },
            );
            ui::setting(
                ui,
                (&text::graphics("shrink", "name"), "Menus/Graphics"),
                &text::graphics("shrink", "help"),
                |ui| {
                    let named = |n: u32| match n {
                        1 => text::graphics("shrink", "full"),
                        n => text::words!("panel", "shrink_part", n = n),
                    };
                    egui::ComboBox::from_id_salt("shrink")
                        .selected_text(named(asked.shrink))
                        .show_ui(ui, |ui| {
                            for n in 1..=brickwright_render::graphics::MOST_SHRINK {
                                ui.selectable_value(&mut asked.shrink, n, named(n));
                            }
                        });
                },
            );
            let shadows_help = match self.allowed.shadows {
                true => text::graphics("shadows", "help"),
                false => text::graphics("shadows", "unavailable"),
            };
            ui::setting(
                ui,
                (&text::graphics("shadows", "name"), "Menus/Graphics"),
                &shadows_help,
                |ui| {
                    ui.add_enabled(
                        self.allowed.shadows,
                        egui::Checkbox::without_text(&mut asked.shadows),
                    );
                },
            );
            ui::setting(
                ui,
                (&text::graphics("vsync", "name"), "Menus/Graphics"),
                &text::graphics("vsync", "help"),
                |ui| {
                    ui.checkbox(&mut self.vsync, "");
                },
            );
            ui.add_space(6.0);
            let best = ui.button(text::panel("graphics_best"));
            if ui::Tip::tip(best, text::panel("graphics_best_help")).clicked() {
                (asked, self.vsync) = (self.allowed.best(), true);
            }
        });
        self.chosen = self.allowed.hold(asked);
        if (self.chosen, self.vsync) != was {
            self.changed = true;
            self.keep();
        }
    }

    /// Writes the choice to its file, if it has one.
    fn keep(&self) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(file) = &self.file {
            let text = serde_json::to_string_pretty(&self.to_json()).expect("settings are JSON");
            if let Err(e) = crate::places::write_kept(file, &text) {
                let file = file.display();
                crate::log(
                    "warn",
                    &text::words!("files", "graphics_unwritten", file = file, why = e),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card() -> Allowed {
        Allowed { samples: vec![1, 2, 4], shadows: true, software: false, discrete: false }
    }

    /// A file is read as input from outside: what is known and of its kind
    /// is taken, held to what the card can do; anything else is refused
    /// whole, and what is best stays.
    #[test]
    fn a_kept_choice_is_held_to_the_card_and_a_hostile_file_is_refused() {
        let mut menu = GraphicsMenu::new(card());
        menu.take(r#"{"samples": 8, "shrink": 3, "shadows": false, "vsync": false}"#).unwrap();
        assert_eq!(menu.chosen, Graphics { samples: 4, shrink: 3, shadows: false });
        assert!(!menu.vsync);
        let read = GraphicsMenu::new(card());
        let mut again = read;
        again.take(&menu.to_json().to_string()).unwrap();
        assert_eq!((again.chosen, again.vsync), (menu.chosen, menu.vsync), "reads back as written");
        for hostile in [
            "[]",
            "{\"samples\": \"4; rm -rf\"}",
            "{\"shrink\": -1}",
            "{\"samples\": 99999999999}",
            "{\"path\": \"C:/Windows\"}",
            "{\"shadows\": 1}",
            "not json",
        ] {
            let mut menu = GraphicsMenu::new(card());
            assert!(menu.take(hostile).is_err(), "{hostile}");
            assert_eq!(menu.chosen, card().best(), "{hostile}: what is best stays");
        }
    }

    #[test]
    fn every_graphics_setting_has_its_words() {
        for key in ["samples", "shrink", "shadows", "vsync"] {
            for what in ["name", "help"] {
                assert!(!text::graphics(key, what).starts_with("graphics."), "{key} {what}");
            }
        }
        for (key, what) in [("samples", "off"), ("shrink", "full"), ("shadows", "unavailable")] {
            assert!(!text::graphics(key, what).starts_with("graphics."), "{key} {what}");
        }
    }
}
