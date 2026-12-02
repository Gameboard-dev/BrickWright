//! The panel's files: opening a prefab or a world, saving a world, and on
//! the web page handing a world or a prefab to the browser, with the long
//! work done on a thread of its own and a bar (see [`crate::task`]).

use super::Panel;
use crate::editor::Editor;
use crate::{text, ui};

/// What a task of the panel's comes to: a file opened, by its name, or a
/// sentence for the status line.
#[cfg(not(target_arch = "wasm32"))]
pub(super) enum Worked {
    Opened(String, Result<crate::export::open::Opened, String>),
    Said(String),
}

impl Panel {
    /// Opens a prefab or a world, on a thread of its own with a bar to
    /// show how far it is. One at a time.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open(&mut self, path: &std::path::Path) {
        let (path, name) = (path.to_owned(), path.file_name().unwrap_or_default().to_string_lossy().into_owned());
        self.start(text::words!("panel", "opening", name = name), move |progress| {
            Worked::Opened(name, crate::export::open::file(&path, progress))
        });
    }

    /// Starts a task, unless one is under way.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn start(&mut self, what: String, work: impl FnOnce(&crate::task::Progress) -> Worked + Send + 'static) {
        match self.task {
            Some(_) => self.notices.refused(text::panel("working")),
            None => self.task = Some(crate::task::Task::start(what, work)),
        }
    }

    /// What a finished task leaves: a file's forms are added if
    /// Brickwright wrote it, and otherwise its bricks, as bricks that
    /// stand with the forms. What was left out is kept to be shown (see
    /// [`Panel::commands`]).
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn finish(&mut self, editor: &mut Editor, worked: Worked) {
        let (name, opened) = match worked {
            Worked::Said(said) => return self.notices.done(said),
            Worked::Opened(_, Err(why)) => return self.notices.refused(why),
            Worked::Opened(name, Ok(opened)) => (name, opened),
        };
        let said = match opened.document {
            Some(document) => {
                let forms = document.forms().len();
                self.apply(editor, crate::editor::Command::Insert(document), true);
                self.built = opened.built;
                text::words!("panel", "opened_forms", name = name, forms = forms)
            },
            None => {
                let bricks = opened.bricks.len();
                editor.backdrop.extend(opened.bricks);
                text::words!("panel", "opened_bricks", name = name, bricks = bricks)
            },
        };
        self.notices.done(said);
        if !opened.left_out.is_empty() || opened.apart > 0 {
            self.left_out = Some((opened.left_out, opened.apart));
        }
    }

    /// Save as World, and on the web page Save Prefab.
    pub(super) fn files(&mut self, ui: &mut egui::Ui, editor: &mut Editor) {
        ui.horizontal(|ui| {
            ui.strong(text::panel("to_brickadia_name"));
            ui::info(ui, "Editor/To Brickadia", None);
        });
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.world_name)
                    .hint_text(text::panel("world_name_hint"))
                    .desired_width(120.0),
            );
            // The browser's own save dialog asks before writing over a file.
            #[cfg(not(target_arch = "wasm32"))]
            ui.checkbox(&mut self.replace, text::panel("replace_name"));
        });
        #[cfg(not(target_arch = "wasm32"))]
        if ui.button(text::panel("save_world_name")).clicked() {
            use crate::export;
            let said = |done: Result<String, String>| done.unwrap_or_else(|why| why);
            let (build, name, replace) = (editor.build(), self.world_name.clone(), self.replace);
            self.start(text::words!("panel", "saving", name = name), move |progress| {
                let folder = export::save::folder();
                Worked::Said(said(
                    folder.and_then(|folder| export::save::save(&build, &folder, &name, replace, progress)),
                ))
            });
        }
        #[cfg(target_arch = "wasm32")]
        ui.horizontal(|ui| {
            use crate::export::web;
            if ui.button(text::panel("save_world_name")).clicked() {
                let build = editor.build();
                let made = web::world(&build, &self.world_name);
                self.offer(ui.ctx(), made, |file| text::words!("export", "saved", bricks = build.len(), name = file));
            }
            if ui.button(text::panel("save_prefab_name")).clicked() {
                let build = editor.build();
                let made = web::prefab(&build);
                self.offer(ui.ctx(), made, |file| {
                    text::words!("export", "saved_prefab", bricks = build.len(), file = file)
                });
            }
        });
    }

    /// Hands a file the web page made to the browser to save, with what to
    /// say once it is saved; one that could not be made is refused.
    #[cfg(target_arch = "wasm32")]
    fn offer(
        &mut self,
        ctx: &egui::Context,
        made: Result<(String, Vec<u8>), String>,
        done: impl FnOnce(&str) -> String,
    ) {
        match made {
            Ok((file, bytes)) => {
                let done = done(&file);
                crate::export::web::offer(ctx, file, bytes, done);
            },
            Err(why) => self.notices.refused(why),
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::editor::{Build, Command};
    use crate::export::{prefab_bytes, read_back};
    use brickwright_core::document::{in_cells, Document};

    /// A prefab pasted with Ctrl+V: the clipboard gives the file's path,
    /// [`Panel::open`] reads it on a task (`crate::export::open::file`),
    /// and [`Panel::finish`] gives the editor what was read. The task's
    /// work is done here in place; the rest is the editor's own path.
    fn pasted(bytes: &[u8], editor: &mut Editor, test: &str) {
        let folder = std::env::temp_dir().join(format!("brickwright-paste-{test}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join(crate::export::PREFAB_FILE);
        std::fs::write(&path, bytes).unwrap();
        let opened = crate::export::open::file(&path, &crate::task::Progress::default());
        Panel::default().finish(editor, Worked::Opened(test.into(), opened));
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A prefab copied in the game, with bricks on odd and even cells
    /// mixed along every axis, pasted into the editor stands with every
    /// brick where the game had it: written out again, each brick is at
    /// the same place in the game's units.
    #[test]
    fn a_prefab_from_the_game_pasted_keeps_every_brick_where_it_was() {
        let shapes = crate::editor::scene::shapes().into_iter().map(in_cells).collect();
        let mut world = crate::export::prefab(&Build::of(shapes)).unwrap();
        for (n, brick) in world.bricks.iter_mut().enumerate() {
            let n = n as i32;
            brick.position += brdb::Position::new(n % 2 - 9, n / 2 % 2, 3 * (n / 4 % 2));
        }
        let bytes = world.to_brz_vec().unwrap();
        let mut editor = Editor::new(Document::default(), Vec::new());
        pasted(&bytes, &mut editor, "game");
        assert_eq!(editor.backdrop.len(), world.bricks.len(), "nothing left out");
        let places = read_back(&bytes, 1);
        assert!(
            (0..3).all(|a| places.iter().any(|(at, _)| at[a] % 2 == 0) && places.iter().any(|(at, _)| at[a] % 2 != 0))
        );
        assert_eq!(read_back(&prefab_bytes(&editor.build()).unwrap(), 1), places);
    }

    /// Forms at whole and half places, copied with Ctrl+C, are written to
    /// the prefab each brick at its place in the game's units: its middle
    /// on its form, in cells, plus the form's place. Pasted back with
    /// Ctrl+V, they come back as they were, and written out again every
    /// brick is where it was.
    #[test]
    fn forms_at_half_places_are_copied_and_pasted_where_they_stand() {
        let mut editor = Editor::default();
        // Each on a level grid of its own at the origin, so that none is
        // in another's way.
        let places = [[0, 0, 0], [161, 0, 1], [-140, 141, 0], [1, -137, 3]];
        for (form, at) in ["arch", "sphere", "pyramid", "circle"].into_iter().zip(places) {
            let id = editor.apply(Command::Add { form: form.into(), grid: None, at: None }).unwrap().unwrap();
            editor.apply(Command::Move { id, at }).unwrap();
        }
        let ids = editor.document.forms().iter().map(|placed| placed.id).collect();
        editor.apply(Command::Choose { ids, toggle: false }).unwrap();
        // What Ctrl+C writes: the selected forms, as `clipboard::copy`
        // writes them.
        let copied = prefab_bytes(&editor.build_chosen()).unwrap();
        let mut wanted = Vec::new();
        for placed in editor.document.forms() {
            assert_eq!(editor.document.grid(placed.grid).unwrap().at, [0.0; 3]);
            for brick in placed.bricks() {
                let turn = brickwright_core::brick::shape::shape(brick.shape).unwrap().orientation;
                let at: [i32; 3] = std::array::from_fn(|a| brick.min[a] + placed.at[a] + i32::from(brick.ext[a]) / 2);
                wanted.push((at, turn));
            }
        }
        wanted.sort();
        assert_eq!(read_back(&copied, 1), wanted, "written at the place its form's cells put it");
        assert!(wanted.iter().any(|(at, _)| at[0] % 2 == 0) && wanted.iter().any(|(at, _)| at[0] % 2 != 0));
        // Pasted into an empty editor, by its record.
        let mut into = Editor::default();
        pasted(&copied, &mut into, "copied");
        let places = |editor: &Editor| editor.document.forms().iter().map(|placed| placed.at).collect::<Vec<_>>();
        assert_eq!(places(&into), places(&editor));
        assert_eq!(read_back(&prefab_bytes(&into.build()).unwrap(), 1), wanted);
    }
}
