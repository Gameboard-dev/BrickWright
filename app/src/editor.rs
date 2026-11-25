//! The editor's state, and the one way it changes.
//!
//! Everything that changes the document is a [`Command`]. The panel, the
//! mouse in the view and the MCP tools all make commands and hand them to
//! [`Editor::apply`], so each behaviour (settling a form, notes, undo) is
//! written once and is the same from every direction.

use brickwright_core::document::{Document, Placed, Turn};
use brickwright_core::form::{Form, Note, UNPAINTED};
use brickwright_core::Brick;
use std::collections::BTreeMap;

/// The most documents kept for undo. A document is small, but an undo
/// history must not grow for ever.
const MOST_UNDO: usize = 200;

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// A new form with its usual settings, by key, at a place.
    Add {
        form: String,
        at: [i32; 3],
    },
    Remove {
        id: u32,
    },
    /// One setting of a form, by key.
    Set {
        id: u32,
        key: String,
        value: i64,
    },
    Move {
        id: u32,
        at: [i32; 3],
    },
    Paint {
        id: u32,
        colour: [u8; 4],
    },
    /// How a form is turned about its origin.
    Turn {
        id: u32,
        turn: Turn,
    },
    Select(Option<u32>),
    Undo,
    Redo,
    /// Another document in place of this one: a save opened.
    Open(Document),
}

/// A build ready to leave the editor: bricks on the world's grid, and
/// turned forms, each to stand on a grid of its own.
#[derive(Clone, Debug, Default)]
pub struct Build {
    pub bricks: Vec<Brick>,
    pub turned: Vec<Turned>,
}

/// A turned form in a [`Build`]: its bricks about its own origin, and how
/// that origin is placed and turned.
#[derive(Clone, Debug)]
pub struct Turned {
    pub at: [i32; 3],
    pub turn: Turn,
    /// The lowest point of its box in the world, in microbricks.
    pub foot: f32,
    pub bricks: Vec<Brick>,
}

impl Build {
    /// A build of bricks on the world's grid alone.
    pub fn of(bricks: Vec<Brick>) -> Build {
        Build { bricks, turned: Vec::new() }
    }

    /// How many bricks it has in all.
    pub fn len(&self) -> usize {
        self.bricks.len() + self.turned.iter().map(|turned| turned.bricks.len()).sum::<usize>()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[derive(Default)]
pub struct Editor {
    pub document: Document,
    pub selected: Option<u32>,
    /// What each form could not build as asked, since its last change.
    pub notes: BTreeMap<u32, Vec<Note>>,
    /// Bricks shown with the document but not part of it: a raw brick file
    /// or a test scene from the launch arguments.
    pub backdrop: Vec<Brick>,
    undo: Vec<Document>,
    redo: Vec<Document>,
}

impl Editor {
    /// An editor that starts with a document and a backdrop, and nothing
    /// to undo.
    pub fn new(document: Document, backdrop: Vec<Brick>) -> Editor {
        // The first form starts selected, so its settings are there to see.
        let selected = document.forms().first().map(|placed| placed.id);
        Editor { document, backdrop, selected, ..Default::default() }
    }

    pub fn selected(&self) -> Option<&Placed> {
        self.selected.and_then(|id| self.document.get(id))
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// What is exported: the backdrop's bricks and the upright forms' on
    /// the world's grid, and each turned form on its own.
    pub fn build(&self) -> Build {
        let mut bricks = self.backdrop.clone();
        bricks.extend(self.document.bricks());
        let turned = self.document.forms().iter().filter(|placed| placed.is_turned());
        let turned = turned
            .map(|placed| Turned {
                at: placed.at,
                turn: placed.turn,
                foot: placed.foot(),
                bricks: placed.bricks(),
            })
            .collect();
        Build { bricks, turned }
    }

    /// Carries out a command as one step of undo. Returns the id of a form
    /// added, or says in words why the command could not be done.
    pub fn apply(&mut self, command: Command) -> Result<Option<u32>, String> {
        self.change(command, true)
    }

    /// Carries out a command as part of the step before it: the next value
    /// of a slider still being dragged. One undo then takes back the whole
    /// drag.
    pub fn apply_more(&mut self, command: Command) -> Result<Option<u32>, String> {
        self.change(command, false)
    }

    /// Does `work`, and if it fails puts everything back as it was: the
    /// forms, the selection, the notes and the history. For a request made
    /// of several commands, which must do all it was asked or nothing.
    pub fn all_or_nothing<T>(
        &mut self,
        work: impl FnOnce(&mut Editor) -> Result<T, String>,
    ) -> Result<T, String> {
        let kept = (
            self.document.clone(),
            self.selected,
            self.notes.clone(),
            self.undo.clone(),
            self.redo.clone(),
        );
        let done = work(self);
        if done.is_err() {
            (self.document, self.selected, self.notes, self.undo, self.redo) = kept;
        }
        done
    }

    fn change(&mut self, command: Command, step: bool) -> Result<Option<u32>, String> {
        let before = self.document.clone();
        let missing = |id: u32| format!("there is no form {id}. Use an id from the list of forms.");
        let mut added = None;
        match command {
            Command::Select(id) => {
                self.selected = id.filter(|id| self.document.get(*id).is_some());
                return Ok(None);
            }
            Command::Undo | Command::Redo => {
                let (from, to) = if command == Command::Undo {
                    (&mut self.undo, &mut self.redo)
                } else {
                    (&mut self.redo, &mut self.undo)
                };
                let Some(document) = from.pop() else { return Ok(None) };
                to.push(std::mem::replace(&mut self.document, document));
                self.notes.clear();
                self.selected = self.selected.filter(|id| self.document.get(*id).is_some());
                return Ok(None);
            }
            Command::Open(document) => {
                self.document = document;
                self.selected = None;
                self.notes.clear();
            }
            Command::Add { form, at } => {
                let made = Form::new(&form).ok_or_else(|| {
                    format!("{form} is not a form. The forms are: {}.", Form::KEYS.join(", "))
                })?;
                let (id, notes) = self
                    .document
                    .add(made, at, UNPAINTED)
                    .ok_or("the document is full. Remove a form before adding another.")?;
                self.notes.insert(id, notes);
                self.selected = Some(id);
                added = Some(id);
            }
            Command::Remove { id } => {
                if !self.document.remove(id) {
                    return Err(missing(id));
                }
                self.notes.remove(&id);
                self.selected = self.selected.filter(|selected| *selected != id);
            }
            Command::Set { id, key, value } => {
                let form = self.document.get(id).ok_or_else(|| missing(id))?.form;
                let index = form.index(&key).ok_or_else(|| {
                    let keys: Vec<&str> = form.settings().iter().map(|s| s.key).collect();
                    format!(
                        "a {} has no setting {key}. Its settings are: {}.",
                        form.key(),
                        keys.join(", ")
                    )
                })?;
                let notes = self.document.change(id, |placed| placed.form.set(index, value));
                self.notes.insert(id, notes.unwrap_or_default());
            }
            Command::Move { id, at } => {
                self.document.change(id, |placed| placed.at = at).ok_or_else(|| missing(id))?;
            }
            Command::Turn { id, turn } => {
                self.document.change(id, |placed| placed.turn = turn).ok_or_else(|| missing(id))?;
            }
            Command::Paint { id, colour } => {
                self.document
                    .change(id, |placed| placed.colour = colour)
                    .ok_or_else(|| missing(id))?;
            }
        }
        if step && self.document != before {
            self.undo.push(before);
            if self.undo.len() > MOST_UNDO {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
        Ok(added)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add(editor: &mut Editor, form: &str) -> u32 {
        editor.apply(Command::Add { form: form.into(), at: [0; 3] }).unwrap().unwrap()
    }

    fn set(id: u32, key: &str, value: i64) -> Command {
        Command::Set { id, key: key.into(), value }
    }

    #[test]
    fn undo_and_redo_walk_the_documents_history() {
        let mut editor = Editor::default();
        let cube = add(&mut editor, "cube");
        editor.apply(set(cube, "width", 40)).unwrap();
        editor.apply(Command::Move { id: cube, at: [5, 6, 7] }).unwrap();
        let end = editor.document.clone();

        editor.apply(Command::Undo).unwrap();
        assert_eq!(editor.document.get(cube).unwrap().at, [0; 3]);
        editor.apply(Command::Undo).unwrap();
        assert_eq!(editor.document.get(cube).unwrap().form.get(0), 17);
        editor.apply(Command::Undo).unwrap();
        assert!(editor.document.forms().is_empty() && !editor.can_undo());
        assert_eq!(editor.selected, None, "a form that is gone is not selected");
        for _ in 0..3 {
            editor.apply(Command::Redo).unwrap();
        }
        assert_eq!(editor.document, end);
        // A new change after an undo drops what could have been redone.
        editor.apply(Command::Undo).unwrap();
        editor.apply(set(cube, "depth", 3)).unwrap();
        assert!(!editor.can_redo());
    }

    #[test]
    fn a_drag_is_one_step_of_undo() {
        let mut editor = Editor::default();
        let cube = add(&mut editor, "cube");
        editor.apply(set(cube, "width", 18)).unwrap();
        for width in 19..60 {
            editor.apply_more(set(cube, "width", width)).unwrap();
        }
        assert_eq!(editor.document.get(cube).unwrap().form.get(0), 59);
        editor.apply(Command::Undo).unwrap();
        assert_eq!(editor.document.get(cube).unwrap().form.get(0), 17);
    }

    #[test]
    fn a_change_that_changes_nothing_is_no_step() {
        let mut editor = Editor::default();
        let cube = add(&mut editor, "cube");
        editor.apply(set(cube, "width", 17)).unwrap();
        editor.apply(Command::Select(Some(cube))).unwrap();
        editor.apply(Command::Undo).unwrap();
        assert!(editor.document.forms().is_empty(), "the one step was adding the cube");
    }

    #[test]
    fn what_cannot_be_built_is_set_right_and_noted_until_it_can() {
        let mut editor = Editor::default();
        let cube = add(&mut editor, "cube");
        for (key, value) in [("width", 4), ("depth", 3), ("wall", 2)] {
            editor.apply(set(cube, key, value)).unwrap();
        }
        assert_eq!(
            editor.document.get(cube).unwrap().form.get(3),
            0,
            "the setting shows what was built"
        );
        assert_eq!(editor.notes[&cube].len(), 1);
        editor.apply(set(cube, "wall", 1)).unwrap();
        assert!(editor.notes[&cube].is_empty(), "the note goes when the setting can be built");
    }

    #[test]
    fn wrong_commands_are_refused_in_words_and_change_nothing() {
        let mut editor = Editor::default();
        let cube = add(&mut editor, "cube");
        let before = editor.document.clone();
        let wrong = [
            Command::Add { form: "dodecahedron".into(), at: [0; 3] },
            Command::Remove { id: 99 },
            set(99, "width", 3),
            set(cube, "radius", 3),
            Command::Move { id: 99, at: [0; 3] },
            Command::Paint { id: 99, colour: [0; 4] },
        ];
        for command in wrong {
            let said = editor.apply(command.clone()).expect_err("refused");
            assert!(said.len() > 20, "{command:?}: {said}");
        }
        assert_eq!(editor.document, before);
        // Hostile values are held to the setting's range, not refused.
        editor.apply(set(cube, "width", i64::MAX)).unwrap();
        assert_eq!(editor.document.get(cube).unwrap().form.get(0), 4000);
    }
}
