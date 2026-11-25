//! The controls: which key does what, and the menu that shows and changes
//! them.
//!
//! Every key the view answers to is a row of [`ROWS`]: the action, its key
//! in the words file and in the saved file, whether it works while held or
//! once per press, and its usual binding. The view asks this table whether
//! an action's key is down, so a key is named in one place and changing it
//! here changes it everywhere. Each row's name and help are in
//! `languages/en.json` under `controls`.
//!
//! Changed bindings are kept in `controls.json` in the program's own folder
//! (see [`crate::places::data`]). That file is read as input from outside:
//! only the rows' keys are accepted, each with a binding that parses, and
//! its size is bounded. A web page keeps the usual bindings: it has no file.

use crate::text;
use egui::{Color32, Key, RichText};

/// What a key can do in the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Forward,
    Back,
    Left,
    Right,
    Up,
    Down,
    Arrows,
    Rings,
    QuarterX,
    QuarterY,
    QuarterZ,
    Undo,
    Redo,
    Remove,
    Fit,
}

/// A key, with or without Ctrl (Command on a Mac) and Shift.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bind {
    pub key: Key,
    pub ctrl: bool,
    pub shift: bool,
}

const fn plain(key: Key) -> Bind {
    Bind { key, ctrl: false, shift: false }
}

const fn ctrl(key: Key) -> Bind {
    Bind { key, ctrl: true, shift: false }
}

struct Row {
    action: Action,
    /// The row's key in the words file and in the saved file.
    key: &'static str,
    /// Whether the action lasts while the key is held. Such a binding is a
    /// key alone, with no Ctrl or Shift.
    held: bool,
    usual: Bind,
}

const fn row(action: Action, key: &'static str, held: bool, usual: Bind) -> Row {
    Row { action, key, held, usual }
}

/// The rows, in the order of the menu.
const ROWS: [Row; 15] = [
    row(Action::Forward, "forward", true, plain(Key::W)),
    row(Action::Back, "back", true, plain(Key::S)),
    row(Action::Left, "left", true, plain(Key::A)),
    row(Action::Right, "right", true, plain(Key::D)),
    row(Action::Up, "up", true, plain(Key::E)),
    row(Action::Down, "down", true, plain(Key::Q)),
    row(Action::Arrows, "arrows", true, plain(Key::M)),
    row(Action::Rings, "rings", true, plain(Key::R)),
    row(Action::QuarterX, "quarter_x", false, plain(Key::X)),
    row(Action::QuarterY, "quarter_y", false, plain(Key::Y)),
    row(Action::QuarterZ, "quarter_z", false, plain(Key::Z)),
    row(Action::Undo, "undo", false, ctrl(Key::Z)),
    row(Action::Redo, "redo", false, ctrl(Key::Y)),
    row(Action::Remove, "remove", false, plain(Key::Delete)),
    row(Action::Fit, "fit", false, plain(Key::F)),
];

/// What the mouse does in the view. It is shown in the menu so that every
/// control is in one list, but it is not changed there.
const MOUSE: [&str; 8] = [
    "fly_fast",
    "click",
    "drag_form",
    "drag_form_shift",
    "drag_dot",
    "turn_camera",
    "slide_camera",
    "wheel",
];

/// The size of the menu's small text, in points.
const SMALL: f32 = 11.5;

/// The largest controls file read, in bytes: far more than the rows need.
#[cfg(not(target_arch = "wasm32"))]
const MOST_BYTES: u64 = 16 << 10;

pub struct Controls {
    binds: [Bind; ROWS.len()],
    /// The row whose next key press is its new binding.
    waiting: Option<usize>,
    /// Where changes are kept. `None` keeps them only while the program
    /// runs: hidden mode, tests and a web page.
    #[cfg(not(target_arch = "wasm32"))]
    file: Option<std::path::PathBuf>,
}

impl Default for Controls {
    /// The usual bindings, kept nowhere.
    fn default() -> Controls {
        Controls {
            binds: ROWS.map(|row| row.usual),
            waiting: None,
            #[cfg(not(target_arch = "wasm32"))]
            file: None,
        }
    }
}

/// Which row an action is.
fn at(action: Action) -> usize {
    ROWS.iter().position(|row| row.action == action).expect("every action has a row")
}

/// A binding as it is shown and saved: `Ctrl+Shift+Z`.
fn written(bind: Bind) -> String {
    let ctrl = if bind.ctrl { "Ctrl+" } else { "" };
    let shift = if bind.shift { "Shift+" } else { "" };
    format!("{ctrl}{shift}{}", bind.key.name())
}

/// A binding from text written by [`written`]. Escape is no binding: it is
/// the key that leaves the menu.
#[cfg(any(not(target_arch = "wasm32"), test))]
fn read(text: &str) -> Option<Bind> {
    let (ctrl, rest) = text.strip_prefix("Ctrl+").map_or((false, text), |rest| (true, rest));
    let (shift, rest) = rest.strip_prefix("Shift+").map_or((false, rest), |rest| (true, rest));
    let key = Key::from_name(rest).filter(|key| *key != Key::Escape)?;
    Some(Bind { key, ctrl, shift })
}

impl Controls {
    /// The binding of an action.
    pub fn bind(&self, action: Action) -> Bind {
        self.binds[at(action)]
    }

    /// An action's key as the menu shows it, for help that names the key.
    pub fn key(&self, action: Action) -> String {
        written(self.bind(action))
    }

    /// Whether an action's key is down.
    pub fn held(&self, input: &egui::InputState, action: Action) -> bool {
        let bind = self.bind(action);
        input.key_down(bind.key) && input.modifiers.command == bind.ctrl
    }

    /// Whether an action's key was pressed this frame, with exactly its
    /// Ctrl and Shift.
    pub fn pressed(&self, input: &egui::InputState, action: Action) -> bool {
        let bind = self.bind(action);
        input.modifiers.command == bind.ctrl
            && input.modifiers.shift == bind.shift
            && input.key_pressed(bind.key)
    }

    /// Gives a row a binding. A row that had that binding takes this row's
    /// old one, so no two rows ever share a key.
    fn set(&mut self, at: usize, mut bind: Bind) {
        if ROWS[at].held {
            (bind.ctrl, bind.shift) = (false, false);
        }
        let old = self.binds[at];
        if let Some(other) = (0..ROWS.len()).find(|&other| other != at && self.binds[other] == bind)
        {
            // A held row takes a key alone, and a key alone is what `old`
            // is whenever the two rows could have clashed.
            self.binds[other] = if ROWS[other].held { plain(old.key) } else { old };
        }
        self.binds[at] = bind;
    }

    /// The bindings as JSON: each row's key with its binding.
    #[cfg(any(not(target_arch = "wasm32"), test))]
    fn to_json(&self) -> serde_json::Value {
        let rows =
            ROWS.iter().zip(self.binds).map(|(row, bind)| (row.key.into(), written(bind).into()));
        serde_json::Value::Object(rows.collect())
    }

    /// Takes bindings from a saved file's text, or says what is wrong with
    /// it and takes none.
    #[cfg(any(not(target_arch = "wasm32"), test))]
    fn take(&mut self, text: &str) -> Result<(), String> {
        let value: serde_json::Value =
            serde_json::from_str(text).map_err(|e| format!("it is not JSON ({e})"))?;
        let known: Vec<&str> = ROWS.iter().map(|row| row.key).collect();
        let object = crate::saves::keys(&value, "the file", &known)?;
        let mut binds = self.binds;
        for (at, row) in ROWS.iter().enumerate() {
            let Some(value) = object.get(row.key) else { continue };
            let bind =
                value.as_str().and_then(read).filter(|bind| !row.held || *bind == plain(bind.key));
            binds[at] = bind.ok_or_else(|| {
                format!("its {} should be a key such as \"{}\"", row.key, written(row.usual))
            })?;
        }
        if (0..ROWS.len()).any(|a| (0..a).any(|b| binds[a] == binds[b])) {
            return Err("it gives one key to two controls".into());
        }
        self.binds = binds;
        Ok(())
    }

    /// The controls menu, in the middle of the window. `open` is set false
    /// when it is closed, and then it is not shown or laid out at all.
    pub fn show(&mut self, ctx: &egui::Context, open: &mut bool) {
        let pressed = ctx.input(|input| {
            input.events.iter().find_map(|event| match event {
                egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } => {
                    Some(Bind { key: *key, ctrl: modifiers.command, shift: modifiers.shift })
                }
                _ => None,
            })
        });
        match (self.waiting, pressed) {
            // Escape leaves a row as it was, and otherwise leaves the menu.
            (Some(_), Some(Bind { key: Key::Escape, .. })) => self.waiting = None,
            (None, Some(Bind { key: Key::Escape, .. })) => *open = false,
            (Some(at), Some(bind)) => {
                self.set(at, bind);
                self.waiting = None;
                self.keep();
            }
            _ => {}
        }

        let small = |words: String| RichText::new(words).size(SMALL).color(Color32::from_gray(190));
        let frame = egui::Frame::new()
            .fill(Color32::from_black_alpha(235))
            .corner_radius(14)
            .inner_margin(16);
        egui::Window::new("controls")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            // Open at once and gone at once: closed, it is not there at all.
            .fade_in(false)
            .fade_out(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .fixed_size([470.0, 460.0])
            .frame(frame)
            .show(ctx, |ui| {
                // A scrollbar that is always there and takes its own room,
                // not one that floats over the keys and shows on hover.
                ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(text::panel("controls_title")).size(20.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let close = ui.button(RichText::new("X").strong());
                        if close.on_hover_text(text::panel("controls_close")).clicked() {
                            *open = false;
                        }
                    });
                });
                ui.label(small(text::panel("controls_how")));
                ui.add_space(6.0);
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .show(ui, |ui| {
                        for (at, row) in ROWS.iter().enumerate() {
                            let key = if self.waiting == Some(at) {
                                text::panel("controls_waiting")
                            } else {
                                written(self.binds[at])
                            };
                            let clicked = line(ui, row.key, |ui| {
                                ui.add(egui::Button::new(key).min_size(egui::vec2(96.0, 24.0)))
                                    .clicked()
                            });
                            if clicked {
                                self.waiting = (self.waiting != Some(at)).then_some(at);
                            }
                        }
                        for key in MOUSE {
                            line(ui, key, |ui| {
                                ui.label(text::control(key, "how"));
                                false
                            });
                        }
                        ui.add_space(6.0);
                        let usual = ui.button(text::panel("controls_usual"));
                        if usual.on_hover_text(text::panel("controls_usual_help")).clicked() {
                            (self.binds, self.waiting) = (ROWS.map(|row| row.usual), None);
                            self.keep();
                        }
                    });
            });
        if !*open {
            self.waiting = None;
        }

        /// One control: its name with its help in small text beneath, and
        /// on the right what `right` draws. Returns what `right` returns.
        fn line(ui: &mut egui::Ui, key: &str, right: impl FnOnce(&mut egui::Ui) -> bool) -> bool {
            let mut said = false;
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width() - 150.0);
                    ui.label(RichText::new(text::control(key, "name")).size(15.0).strong());
                    let help = RichText::new(text::control(key, "help")).size(SMALL);
                    ui.label(help.color(Color32::from_gray(190)));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(14.0);
                    said = right(ui);
                });
            });
            ui.add_space(8.0);
            said
        }
    }

    /// Writes the bindings to their file, if they have one.
    fn keep(&self) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(file) = &self.file {
            let text = serde_json::to_string_pretty(&self.to_json()).expect("bindings are JSON");
            let part = file.with_extension("json.part");
            let written = file
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(&part, text))
                .and_then(|()| std::fs::rename(&part, file));
            if let Err(e) = written {
                crate::log("warn", &format!("the controls file {} could not be written ({e}), so changed controls last only until the program closes. Check that the folder can be written to.", file.display()));
            }
        }
    }

    /// The controls as the user left them: the usual ones, changed by the
    /// controls file if there is one, and kept there from now on.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load() -> Controls {
        let mut controls = Controls::default();
        let Some(file) = crate::places::data().map(|data| data.join("controls.json")) else {
            return controls;
        };
        let small = std::fs::metadata(&file).is_ok_and(|found| found.len() <= MOST_BYTES);
        if file.exists() {
            let text = if small {
                std::fs::read_to_string(&file).map_err(|e| e.to_string())
            } else {
                Err(format!("it is more than {MOST_BYTES} bytes"))
            };
            if let Err(why) = text.and_then(|text| controls.take(&text)) {
                crate::log("warn", &format!("the controls file {} was not used: {why}. The usual controls are in use; change one in the Controls menu to write the file again.", file.display()));
            }
        }
        controls.file = Some(file);
        controls
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rows_share_no_action_and_no_key() {
        for (at, row) in ROWS.iter().enumerate() {
            assert!(ROWS[..at].iter().all(|other| other.action != row.action), "{}", row.key);
            assert!(!row.held || row.usual == plain(row.usual.key), "{}", row.key);
            assert!(ROWS[..at].iter().all(|other| other.usual != row.usual), "{}", row.key);
            assert!(ROWS[..at].iter().all(|other| other.key != row.key), "{}", row.key);
        }
    }

    #[test]
    fn every_control_has_a_name_and_help() {
        for key in ROWS.iter().map(|row| row.key).chain(MOUSE) {
            for what in ["name", "help"] {
                let words = text::control(key, what);
                assert!(!words.starts_with("controls."), "{key} has no {what}");
            }
        }
        for key in MOUSE {
            assert!(!text::control(key, "how").starts_with("controls."), "{key}");
        }
    }

    #[test]
    fn a_binding_reads_back_as_written() {
        for bind in [plain(Key::W), ctrl(Key::Z), Bind { key: Key::F5, ctrl: true, shift: true }] {
            assert_eq!(read(&written(bind)), Some(bind));
        }
        assert_eq!(written(Bind { key: Key::Z, ctrl: true, shift: true }), "Ctrl+Shift+Z");
        for bad in ["", "Ctrl+", "Shift+Ctrl+Z", "Escape", "calc.exe", "W; rm -rf"] {
            assert_eq!(read(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_key_taken_from_another_control_is_swapped_for_the_old_one() {
        let mut controls = Controls::default();
        controls.set(at(Action::Forward), plain(Key::ArrowUp));
        assert_eq!(controls.bind(Action::Forward), plain(Key::ArrowUp));
        // Fit view takes the gyroscope's key: the gyroscope takes Fit's.
        controls.set(at(Action::Fit), plain(Key::R));
        assert_eq!(controls.bind(Action::Fit), plain(Key::R));
        assert_eq!(controls.bind(Action::Rings), plain(Key::F));
        // A held control is a key alone, whatever was held when it was set.
        controls.set(at(Action::Up), Bind { key: Key::Space, ctrl: true, shift: true });
        assert_eq!(controls.bind(Action::Up), plain(Key::Space));
        let binds = controls.binds;
        assert!((0..binds.len()).all(|a| (0..a).all(|b| binds[a] != binds[b])));
    }

    #[test]
    fn bindings_are_saved_and_read_and_a_hostile_file_changes_nothing() {
        let mut changed = Controls::default();
        changed.set(at(Action::Undo), Bind { key: Key::U, ctrl: false, shift: true });
        changed.set(at(Action::Left), plain(Key::ArrowLeft));
        let mut read_back = Controls::default();
        read_back.take(&changed.to_json().to_string()).unwrap();
        assert_eq!(read_back.binds, changed.binds);
        // A file may name only some controls.
        let mut some = Controls::default();
        some.take(r#"{"fit": "Home"}"#).unwrap();
        assert_eq!(some.bind(Action::Fit), plain(Key::Home));
        assert_eq!(some.bind(Action::Forward), plain(Key::W));

        let wrong = [
            "",
            "[]",
            r#"{"run": "calc.exe"}"#,
            r#"{"fit": 7}"#,
            r#"{"fit": "Escape"}"#,
            r#"{"fit": "C:\\Windows"}"#,
            r#"{"forward": "Ctrl+W"}"#,
            r#"{"fit": "W"}"#,
        ];
        for text in wrong {
            let mut controls = Controls::default();
            let said = controls.take(text).expect_err(text);
            assert!(said.len() > 10, "{text}: {said}");
            assert_eq!(controls.binds, Controls::default().binds, "{text}");
        }
    }
}
