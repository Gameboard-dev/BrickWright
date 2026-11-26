//! The console: a line to type a command on, over the foot of the view.
//!
//! It is for things done now and then, which would otherwise each need a
//! button: `/mirror x` makes the selected form its own mirror image along
//! x, `/flip z` stands it on its head. A command is a word and, for most,
//! an axis. The words are the rows of [`COMMANDS`]; what each does is in
//! `languages/en.json` under `console`, which `/help` lists.

use crate::editor::{Command, Editor};
use crate::{text, ui};
use brickwright_core::document::Placed;
use brickwright_core::shape::ORIENTATIONS;

/// The commands: each word, and whether an axis follows it.
const COMMANDS: [(&str, bool); 8] = [
    ("mirror", true),
    ("flip", true),
    ("turn", true),
    ("undo", false),
    ("redo", false),
    ("remove", false),
    ("fit", false),
    ("help", false),
];

/// What a line asks for.
#[derive(Debug, PartialEq)]
pub enum Asked {
    /// A change to the forms.
    Change(Command),
    /// The camera put back where it takes in every form.
    Fit,
    /// The list of commands.
    Help,
}

/// What a line of the console asks for, or why it asks for nothing, in
/// words that say what to type. `selected` is the form it would act on.
pub fn parse(line: &str, selected: Option<&Placed>) -> Result<Asked, String> {
    let mut words = line.trim().trim_start_matches('/').split_whitespace();
    let word = words.next().unwrap_or("").to_ascii_lowercase();
    let known = COMMANDS.iter().find(|(name, _)| *name == word);
    let Some(&(name, takes_axis)) = known else {
        return Err(text::console("unknown").replace("{word}", &word));
    };
    let axis = match (takes_axis, words.next().map(str::to_ascii_lowercase).as_deref()) {
        (false, None) => 0,
        (true, Some("x")) => 0,
        (true, Some("y")) => 1,
        (true, Some("z")) => 2,
        (true, _) => return Err(text::console("axis").replace("{word}", name)),
        (false, Some(_)) => return Err(text::console("alone").replace("{word}", name)),
    };
    if words.next().is_some() {
        return Err(text::console("axis").replace("{word}", name));
    }
    let form = || selected.ok_or_else(|| text::console("no_form").replace("{word}", name));
    Ok(match name {
        "undo" => Asked::Change(Command::Undo),
        "redo" => Asked::Change(Command::Redo),
        "fit" => Asked::Fit,
        "help" => Asked::Help,
        "remove" => Asked::Change(Command::Remove { id: form()?.id }),
        "turn" => Asked::Change(Command::Turn {
            id: form()?.id,
            by: brickwright_core::shape::quarter(axis),
        }),
        _ => {
            // The axis typed is the grid's. The form keeps which of its
            // own axes it is flipped and mirrored along, so that turning
            // it afterwards turns the whole of it.
            let placed = form()?;
            let own = 1 << ORIENTATIONS[placed.quarter as usize % 24].axis[axis];
            let (flip, mirror) = match name {
                "flip" => (placed.flip ^ own, placed.mirror),
                _ => (placed.flip, placed.mirror ^ own),
            };
            Asked::Change(Command::Fold { id: placed.id, flip, mirror })
        }
    })
}

/// What a command carried out leaves for whoever shows the console.
pub enum Done {
    /// A sentence for the panel's status line.
    Said(String),
    /// The camera is to be fitted.
    Fit,
}

#[derive(Default)]
pub struct Console {
    open: bool,
    line: String,
    /// Why the last line was not carried out, or the list of commands.
    said: String,
    /// Whether the line is still to be given the keyboard.
    unfocused: bool,
}

impl Console {
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens the console with the slash every command begins with.
    pub fn open(&mut self) {
        *self =
            Console { open: true, line: "/".into(), said: text::console("hint"), unfocused: true };
    }

    /// The console, over the foot of `view`. Enter carries the line out
    /// and closes it; a line that cannot be carried out stays, with why.
    /// Escape closes it.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        view: egui::Rect,
        editor: &mut Editor,
    ) -> Option<Done> {
        if !self.open {
            return None;
        }
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.open = false;
            return None;
        }
        let mut entered = false;
        let at = view.center_bottom() - egui::vec2(0.0, 24.0);
        egui::Area::new(egui::Id::unique("console"))
            .order(egui::Order::Foreground)
            // There at once: it is typed into the moment it opens.
            .fade_in(false)
            .pivot(egui::Align2::CENTER_BOTTOM)
            .fixed_pos(at)
            .show(ctx, |ui| {
                ui::console_frame().show(ui, |ui| {
                    let line = egui::TextEdit::singleline(&mut self.line)
                        .desired_width(440.0)
                        .frame(egui::Frame::NONE)
                        .text_color(egui::Color32::WHITE)
                        .font(egui::TextStyle::Monospace);
                    let line = ui.add(line);
                    if std::mem::take(&mut self.unfocused) {
                        line.request_focus();
                    }
                    entered = line.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if !self.said.is_empty() {
                        ui.set_max_width(440.0);
                        // Brighter than small text elsewhere: the view shows
                        // through behind it.
                        ui.label(ui::small(&self.said).color(egui::Color32::from_gray(235)));
                    }
                });
            });
        if !entered {
            return None;
        }
        let done = match parse(&self.line, editor.selected()) {
            Ok(Asked::Change(command)) => {
                editor.apply(command).map(|_| Done::Said(self.line.clone()))
            }
            Ok(Asked::Fit) => Ok(Done::Fit),
            Ok(Asked::Help) => Err(help()),
            Err(why) => Err(why),
        };
        match done {
            Ok(done) => {
                self.open = false;
                Some(done)
            }
            Err(why) => {
                // The line stays to be put right, with the keyboard.
                (self.said, self.unfocused) = (why, true);
                None
            }
        }
    }
}

/// Every command with what it does, a line each.
fn help() -> String {
    let line = |(name, takes_axis): &(&str, bool)| {
        let axis = if *takes_axis { " x|y|z" } else { "" };
        format!("/{name}{axis}: {}", text::console(name))
    };
    COMMANDS.iter().map(line).collect::<Vec<_>>().join("\n")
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
        for (name, takes_axis) in COMMANDS {
            assert!(!text::console(name).starts_with("console."), "{name} has no help");
            let line = if takes_axis { format!("/{name} y") } else { format!("/{name}") };
            assert!(parse(&line, editor.selected()).is_ok(), "{line}");
        }
        assert!(help().lines().count() == COMMANDS.len() && help().contains("/mirror x|y|z"));
    }

    #[test]
    fn flip_and_mirror_are_toggled_along_the_grids_axes() {
        let mut editor = arch();
        let run = |editor: &mut Editor, line: &str| match parse(line, editor.selected()) {
            Ok(Asked::Change(command)) => editor.apply(command).map(|_| ()),
            other => panic!("{line}: {other:?}"),
        };
        run(&mut editor, "/flip z").unwrap();
        run(&mut editor, " mirror X ").unwrap();
        let placed = *editor.selected().unwrap();
        assert_eq!((placed.flip, placed.mirror), (0b100, 0b001));
        run(&mut editor, "/flip z").unwrap();
        assert_eq!(editor.selected().unwrap().flip, 0, "typed again, it is taken back");
        // Turned a quarter about z, the grid's x is the form's own y.
        run(&mut editor, "/turn z").unwrap();
        run(&mut editor, "/flip x").unwrap();
        assert_eq!(editor.selected().unwrap().flip, 0b010);
        editor.apply(Command::Undo).unwrap();
        assert_eq!(editor.selected().unwrap().flip, 0, "one line is one step of undo");
    }

    #[test]
    fn a_line_that_cannot_be_carried_out_says_what_to_type() {
        let editor = arch();
        let wrong =
            ["/mirror", "/mirror w", "/flip x y", "/undo x", "/dance", "", "/", "/calc.exe; rm"];
        for line in wrong {
            let said = parse(line, editor.selected()).expect_err(line);
            assert!(said.len() > 20 && !said.contains('{'), "{line}: {said}");
        }
        let said = parse("/flip x", None).unwrap_err();
        assert!(said.contains("Select"), "{said}");
        assert_eq!(parse("/fit", None), Ok(Asked::Fit));
    }
}
