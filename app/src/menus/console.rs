//! The console: a line to type a command on, with what was typed and
//! answered above it, at the top left of the view.
//!
//! It is for things done now and then, which would otherwise each need a
//! button: `/flip x` flips the selected form along x, `/grid 2` draws a
//! grid on the ground. What has a key or a button of its own is not a
//! command too, except `/flip`, which holding the flip key also does. The words are the rows of [`COMMANDS`];
//! what each does is in `languages/en.json` under `console`, which `/help`
//! lists.

use crate::editor::{Command, Editor};
use crate::menus::controls::{Action, Controls};
use crate::{text, ui};
use brickwright_core::brick::shape::ORIENTATIONS;
use brickwright_core::document::Placed;

/// What follows a command's word.
#[derive(Clone, Copy, PartialEq)]
enum Takes {
    Nothing,
    /// One of x, y and z.
    Axis,
    /// A size in microbricks, or nothing.
    Size,
    /// This word.
    Word(&'static str),
    /// On or off, or nothing.
    Switch,
}

/// The commands: each word, and what follows it. `/set_preview`, which
/// writes into the source folder, is in a build for development alone.
const COMMANDS: &[(&str, Takes)] = &[
    ("flip", Takes::Axis),
    ("grid", Takes::Size),
    ("brickcount", Takes::Nothing),
    ("gridcount", Takes::Nothing),
    ("debug", Takes::Word("grids")),
    ("clear", Takes::Nothing),
    ("rest", Takes::Switch),
    #[cfg(feature = "dev")]
    ("set_preview", Takes::Nothing),
    ("help", Takes::Nothing),
];

/// The commands there are.
fn commands() -> impl Iterator<Item = &'static (&'static str, Takes)> {
    COMMANDS.iter()
}

/// The largest cell the ground's grid may have, in microbricks.
const LARGEST_CELL: u32 = 1000;

/// What a line asks for.
#[expect(
    clippy::large_enum_variant,
    reason = "made once for each thing the user does and never kept in bulk, so a form held in place costs nothing, where a Box would cost an allocation each time"
)]
#[derive(Debug, PartialEq)]
pub enum Asked {
    /// A change to the forms.
    Change(Command),
    /// The ground's grid: shown with cells of this size, or with no size,
    /// shown if it was hidden and hidden if it was shown.
    Grid(Option<u32>),
    /// How many bricks the build is, or with `true` how many grids.
    Count(bool),
    /// Grids are looked into, or no longer: the grid of the form pointed
    /// at is shown.
    Debug,
    /// What was typed and answered is wiped away.
    Clear,
    /// The list of commands.
    Help,
    /// Whether the window rests in the background (see [`crate::run::rest`]):
    /// switched on or off, or with nothing, only said.
    Rest(Option<bool>),
    /// The selected form's box is shown, for the place its kind's picture
    /// is taken from to be chosen (see [`crate::panel::previews`]).
    #[cfg(feature = "dev")]
    SetPreview,
}

/// What a line of the console asks for, or why it asks for nothing, in
/// words that say what to type. `selected` is the form it would act on.
pub fn parse(line: &str, selected: Option<&Placed>) -> Result<Asked, String> {
    // A command begins with a slash, so that what is typed is plainly a
    // command and nothing else.
    let Some(command) = line.trim().strip_prefix('/') else {
        return Err(text::console("slash"));
    };
    let mut words = command.split_whitespace();
    let word = words.next().unwrap_or("").to_ascii_lowercase();
    let known = commands().find(|(name, _)| *name == word);
    let Some(&(name, takes)) = known else {
        return Err(text::words!("console", "unknown", word = word));
    };
    let wrong = |key: &str| Err(text::words!("console", key, word = name));
    let (after, more) = (words.next().map(str::to_ascii_lowercase), words.next().is_some());
    let axis = match (takes, after.as_deref()) {
        _ if more && takes != Takes::Nothing => {
            return wrong(match takes {
                Takes::Axis => "axis",
                Takes::Word(_) => "word",
                Takes::Switch => "switch",
                _ => "size",
            })
        },
        (Takes::Nothing, None) => 0,
        (Takes::Word(word), Some(typed)) if typed == word => 0,
        (Takes::Word(_), _) => return wrong("word"),
        (Takes::Nothing, Some(_)) => return wrong("alone"),
        (Takes::Axis, Some("x")) => 0,
        (Takes::Axis, Some("y")) => 1,
        (Takes::Axis, Some("z")) => 2,
        (Takes::Axis, _) => return wrong("axis"),
        (Takes::Switch, None) => return Ok(Asked::Rest(None)),
        (Takes::Switch, Some("on")) => return Ok(Asked::Rest(Some(true))),
        (Takes::Switch, Some("off")) => return Ok(Asked::Rest(Some(false))),
        (Takes::Switch, Some(_)) => return wrong("switch"),
        (Takes::Size, None) => return Ok(Asked::Grid(None)),
        (Takes::Size, Some(size)) => {
            return match size.parse::<u32>() {
                Ok(size) if (1..=LARGEST_CELL).contains(&size) => Ok(Asked::Grid(Some(size))),
                _ => wrong("size"),
            }
        },
    };
    match name {
        "help" => return Ok(Asked::Help),
        "debug" => return Ok(Asked::Debug),
        "clear" => return Ok(Asked::Clear),
        #[cfg(feature = "dev")]
        "set_preview" => {
            selected.ok_or_else(|| text::words!("console", "no_form", word = name))?;
            return Ok(Asked::SetPreview);
        },
        "brickcount" | "gridcount" => return Ok(Asked::Count(name == "gridcount")),
        _ => {},
    }
    let placed = selected.ok_or_else(|| text::words!("console", "no_form", word = name))?;
    Ok(Asked::Change(flipped(placed, axis)))
}

/// What flips a form along `axis` of its grid: it becomes its mirror image
/// about the middle of its box, and flipped again it is as it was. For
/// `/flip` and the flip key held (see `crate::viewport`). A form keeps which of its own axes it
/// is flipped along, so that turning it afterwards turns the whole of it:
/// the grid's axis is the form's own axis that runs along it as the form
/// is turned.
pub fn flipped(placed: &Placed, axis: usize) -> Command {
    let own = ORIENTATIONS[placed.quarter as usize % 24].axis[axis] as usize;
    Command::Fold { id: placed.id, flip: placed.flip ^ 1 << own }
}

/// What a command carried out leaves for whoever shows the console.
pub enum Done {
    /// A sentence for the panel's status line.
    Said(String),
    /// The ground's grid is to be shown or hidden (see [`Asked::Grid`]).
    Grid(Option<u32>),
    /// Grids are to be looked into, or no longer (see [`Asked::Debug`]).
    Debug,
    /// Resting is to be switched, or only said (see [`Asked::Rest`]).
    Rest(Option<bool>),
    /// The place a picture is taken from is to be chosen on the selected
    /// form's box (see [`Asked::SetPreview`]).
    #[cfg(feature = "dev")]
    Preview,
}

/// How many lines of what was typed and answered the console keeps.
const KEPT: usize = 40;

#[derive(Default)]
pub struct Console {
    open: bool,
    line: String,
    /// What was typed and what was answered, the latest last.
    log: Vec<String>,
    /// The commands entered, the latest last, and how many back from the
    /// end the line now shows: none while a new one is being typed.
    entered: Vec<String>,
    back: usize,
    /// Whether the line is still to be given the keyboard.
    unfocused: bool,
}

impl Console {
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens the console, its line empty. What was typed and answered
    /// before is still there.
    pub fn open(&mut self) {
        if self.log.is_empty() {
            self.log.push(text::console("hint"));
        }
        (self.open, self.line, self.unfocused) = (true, String::new(), true);
    }

    /// Writes an answer under the last line entered, for a command whose
    /// answer is known only to whoever carries it out (see [`Done`]).
    pub fn say(&mut self, said: String) {
        self.log.push(said);
        let over = self.log.len().saturating_sub(KEPT);
        self.log.drain(..over);
    }

    /// The console, at the top left of `view`. Enter carries the line out
    /// and the answer is written above it; the console stays open for the
    /// next. The key that opened it closes it, and so does Escape.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        view: egui::Rect,
        editor: &mut Editor,
        controls: &Controls,
    ) -> Option<Done> {
        if !self.open {
            return None;
        }
        // Not on the frame it opened in: that frame still has the press
        // that opened it.
        let again = !self.unfocused && ctx.input(|input| controls.pressed(input, Action::Console));
        if again || ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.open = false;
            return None;
        }
        let mut entered = false;
        let shown = egui::Area::new(egui::Id::unique("console"))
            .order(egui::Order::Foreground)
            // There at once: it is typed into the moment it opens.
            .fade_in(false)
            .fixed_pos(view.left_top() + egui::vec2(12.0, 12.0))
            .show(ctx, |ui| {
                ui::console_frame().show(ui, |ui| {
                    ui.set_width(SIZE[0].min(view.width() - 44.0));
                    // egui's own caret is as tall as the whole line and
                    // close up against the letter before it; it is not
                    // drawn, and the console draws its own (see `caret`).
                    ui.visuals_mut().text_cursor.stroke = egui::Stroke::NONE;
                    egui::ScrollArea::vertical()
                        .max_height(SIZE[1])
                        .min_scrolled_height(SIZE[1])
                        .auto_shrink(false)
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            // Room between one message and the next, so
                            // that a message of several lines reads as one.
                            ui.spacing_mut().item_spacing.y = 9.0;
                            for said in &self.log {
                                // Brighter than small text elsewhere: the
                                // view shows through behind it.
                                ui.label(ui::small(said).color(egui::Color32::from_gray(235)));
                            }
                        });
                    ui.separator();
                    let line = egui::TextEdit::singleline(&mut self.line)
                        .desired_width(f32::INFINITY)
                        .frame(egui::Frame::NONE)
                        .text_color(egui::Color32::WHITE)
                        .font(egui::TextStyle::Monospace);
                    let shown = line.show(ui);
                    caret(ui, &shown);
                    let line = shown.response.response;
                    // The caret goes to the end of what is there.
                    let to_end = |ui: &egui::Ui, words: &str| {
                        if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), line.id) {
                            let end = egui::text::CCursor::new(words.chars().count());
                            state.cursor.set_char_range(Some(egui::text::CCursorRange::one(end)));
                            state.store(ui.ctx(), line.id);
                        }
                    };
                    if std::mem::take(&mut self.unfocused) {
                        line.request_focus();
                        to_end(ui, &self.line);
                    }
                    // Up is the command before, down the one after: past
                    // the latest is the bare slash again.
                    let pressed = |key| line.has_focus() && ui.input(|i| i.key_pressed(key));
                    let back = match (pressed(egui::Key::ArrowUp), pressed(egui::Key::ArrowDown)) {
                        (true, _) => (self.back + 1).min(self.entered.len()),
                        (_, true) => self.back.saturating_sub(1),
                        _ => self.back,
                    };
                    if back != self.back {
                        self.back = back;
                        let earlier = self.entered.len().checked_sub(back).filter(|_| back > 0);
                        self.line = earlier.map_or_else(String::new, |at| self.entered[at].clone());
                        to_end(ui, &self.line);
                    }
                    entered = line.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                });
            });
        // A press anywhere outside it closes it, as Escape does.
        let outside = |input: &egui::InputState| {
            let at = input.pointer.press_origin().filter(|_| input.pointer.any_pressed());
            at.is_some_and(|at| !shown.response.rect.contains(at))
        };
        if !entered && ctx.input(outside) {
            self.open = false;
        }
        if !entered {
            return None;
        }
        let done = match parse(&self.line, editor.selected()) {
            Ok(Asked::Change(command)) => editor.apply(command).map(|_| Done::Said(self.line.clone())),
            Ok(Asked::Grid(size)) => Ok(Done::Grid(size)),
            Ok(Asked::Debug) => Ok(Done::Debug),
            Ok(Asked::Rest(on)) => Ok(Done::Rest(on)),
            Ok(Asked::Clear) => {
                self.log.clear();
                Ok(Done::Said(self.line.clone()))
            },
            Ok(Asked::Help) => Err(help()),
            // The box is clicked on in the view, so the console makes way.
            #[cfg(feature = "dev")]
            Ok(Asked::SetPreview) => {
                self.open = false;
                Ok(Done::Preview)
            },
            // The build as it goes to the game: the world's own grid, if
            // anything is on it, and each turned grid.
            Ok(Asked::Count(grids)) => {
                let build = editor.build();
                let turned = build.turned.iter().map(|grid| grid.bricks.len()).sum::<usize>();
                let (count, key) = match grids {
                    true => (build.turned.len() + !build.bricks.is_empty() as usize, "grids"),
                    false => (build.bricks.len() + turned, "bricks"),
                };
                Err(text::words!("console", key, count = count))
            },
            Err(why) => Err(why),
        };
        // What was typed, and why it was not done or the list asked for.
        // A line carried out needs no more said: its effect is in the view.
        let cleared = self.log.is_empty();
        self.log.extend((!cleared).then(|| format!("> {}", self.line)));
        // Kept for the up key, but not twice running.
        if self.entered.last() != Some(&self.line) {
            self.entered.push(self.line.clone());
        }
        let over = self.entered.len().saturating_sub(KEPT);
        self.entered.drain(..over);
        self.back = 0;
        // Each line of an answer is a message of its own, with room
        // before the next: the list of commands is one line a command.
        self.log.extend(done.as_ref().err().into_iter().flat_map(|said| said.lines()).map(String::from));
        let over = self.log.len().saturating_sub(KEPT);
        self.log.drain(..over);
        // The line is ready for the next command, with the keyboard.
        (self.line, self.unfocused) = (String::new(), true);
        done.ok()
    }
}

/// Of the height of the line typed on, how much is above the letters and
/// how much below them: the caret is as tall as the letters, measured on
/// the slash a command begins with.
const CARET_ROOM: [f32; 2] = [0.17, 0.08];
/// How far the caret stands clear of the letter before it, and how wide
/// it is, in points.
const CARET: [f32; 2] = [2.5, 1.5];
/// How long the caret is shown and then hidden as it blinks, in seconds.
const BLINK: f64 = 0.5;

/// The console's caret: a bright upright line where the next letter goes,
/// clear of the letter before it and as tall as the letters, which blinks
/// while the line has the keyboard.
fn caret(ui: &egui::Ui, shown: &egui::text_edit::TextEditOutput) {
    let Some(at) = shown.cursor_range.filter(|_| shown.response.has_focus()) else { return };
    let row = shown.galley.pos_from_cursor(at.primary).translate(shown.galley_pos.to_vec2());
    let time = ui.input(|input| input.time);
    ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(BLINK - time % BLINK));
    if (time / BLINK) as u64 % 2 == 1 {
        return;
    }
    let [above, below] = CARET_ROOM.map(|share| share * row.height());
    let x = row.left() + CARET[0];
    let stroke = egui::Stroke::new(CARET[1], egui::Color32::WHITE);
    ui.painter()
        .line_segment([egui::pos2(x, row.top() + above), egui::pos2(x, row.bottom() - below)], stroke);
}

/// How wide the console is, and how high its lines of answers, in points.
const SIZE: [f32; 2] = [560.0, 170.0];

/// Every command with what it does, a line each.
fn help() -> String {
    let line = |(name, takes): &(&str, Takes)| {
        // The axes and the switch are typed as they are written here; the
        // size is any number, named in the language.
        let after = match takes {
            Takes::Nothing => String::new(),
            Takes::Axis => " x|y|z".into(),
            Takes::Size => format!(" {}", text::console("takes_size")),
            Takes::Switch => " [on|off]".into(),
            Takes::Word(word) => return format!("/{name} {word}: {}", text::console(name)),
        };
        format!("/{name}{after}: {}", text::console(name))
    };
    commands().map(line).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use brickwright_core::document::Document;
    use brickwright_core::form::Form;

    fn arch() -> Editor {
        Editor::new(Document::of(Form::new("arch").unwrap()), Vec::new())
    }

    #[test]
    fn every_command_has_its_help_and_is_understood() {
        let editor = arch();
        for (name, takes) in COMMANDS {
            assert!(!text::console(name).starts_with("console."), "{name} has no help");
            let line = match takes {
                Takes::Axis => format!("/{name} y"),
                Takes::Word(word) => format!("/{name} {word}"),
                _ => format!("/{name}"),
            };
            assert!(parse(&line, editor.selected()).is_ok(), "{line}");
        }
        assert!(help().lines().count() == COMMANDS.len() && help().contains("/flip x|y|z"));
    }

    #[test]
    fn flip_is_along_the_grids_axes_and_typed_again_flips_back() {
        let mut editor = arch();
        let run = |editor: &mut Editor, line: &str| match parse(line, editor.selected()) {
            Ok(Asked::Change(command)) => editor.apply(command).map(|_| ()),
            other => panic!("{line}: {other:?}"),
        };
        // A command begins with its slash; without it, it is no command.
        assert_eq!(parse("flip x", editor.selected()), Err(text::console("slash")));
        run(&mut editor, " /flip X ").unwrap();
        assert_eq!(editor.selected().unwrap().flip, 0b001);
        run(&mut editor, "/flip x").unwrap();
        assert_eq!(editor.selected().unwrap().flip, 0, "typed again, it flips back");
        // Turned a quarter about z, the grid's x is the form's own y.
        let id = editor.selected().unwrap().id;
        editor.apply(Command::Turn { id, by: brickwright_core::brick::shape::quarter(2) }).unwrap();
        run(&mut editor, "/flip x").unwrap();
        assert_eq!(editor.selected().unwrap().flip, 0b010);
        editor.apply(Command::Undo).unwrap();
        assert_eq!(editor.selected().unwrap().flip, 0, "one line is one step of undo");
    }

    #[test]
    fn a_line_that_cannot_be_carried_out_says_what_to_type() {
        let editor = arch();
        let wrong = ["/flip", "/flip w", "/flip x y", "/help x", "/mirror z", "", "/", "/calc.exe; rm"];
        for line in wrong {
            let said = parse(line, editor.selected()).expect_err(line);
            assert!(said.len() > 20 && !said.contains('{'), "{line}: {said}");
        }
        let said = parse("/flip x", None).unwrap_err();
        assert!(said.contains("Select"), "{said}");
        // The grid: shown or hidden, or shown with cells of a size.
        assert_eq!(parse("/brickcount", None), Ok(Asked::Count(false)));
        assert_eq!(parse("/gridcount", None), Ok(Asked::Count(true)));
        assert_eq!(parse("/rest", None), Ok(Asked::Rest(None)));
        assert_eq!(parse("/rest ON", None), Ok(Asked::Rest(Some(true))));
        assert_eq!(parse("/rest off", None), Ok(Asked::Rest(Some(false))));
        for line in ["/rest maybe", "/rest on off", "/rest 1"] {
            assert!(parse(line, None).unwrap_err().contains("on or off"), "{line}");
        }
        assert_eq!(parse("/grid", None), Ok(Asked::Grid(None)));
        assert_eq!(parse("/grid 2", None), Ok(Asked::Grid(Some(2))));
        for line in ["/grid 0", "/grid -3", "/grid two", "/grid 2 2", "/grid 99999"] {
            let said = parse(line, None).expect_err(line);
            assert!(said.contains("1 to 1000"), "{line}: {said}");
        }
    }
}
