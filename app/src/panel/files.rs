//! The panel's files: opening a prefab or a world, saving a world, and on
//! the web page handing a world or a prefab to the browser, with the long
//! work done on a thread of its own and a bar (see [`crate::task`]).

use super::Panel;
use crate::editor::Editor;
use crate::ui::Tip;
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
            Worked::Opened(_, Err(why)) => return self.notices.refused(text::words!("panel", "not_done", why = why)),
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
            ui.strong(text::panel("to_brickadia_name")).tip(text::panel("to_brickadia"));
            ui::info(ui, "Editor/To Brickadia", None);
        });
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.world_name)
                    .hint_text(text::panel("world_name_hint"))
                    .desired_width(120.0),
            )
            .tip(text::panel("world_name"));
            // The browser's own save dialog asks before writing over a file.
            #[cfg(not(target_arch = "wasm32"))]
            ui.checkbox(&mut self.replace, text::panel("replace_name")).tip(text::panel("replace"));
        });
        #[cfg(not(target_arch = "wasm32"))]
        if ui.button(text::panel("save_world_name")).tip(text::panel("world")).clicked() {
            use crate::export;
            let said =
                |done: Result<String, String>| done.unwrap_or_else(|why| text::words!("panel", "not_done", why = why));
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
            if ui.button(text::panel("save_world_name")).tip(text::panel("world_web")).clicked() {
                let build = editor.build();
                let made = web::world(&build, &self.world_name);
                self.offer(ui.ctx(), made, |file, bytes| {
                    text::words!("export", "saved", bricks = build.len(), file = file, bytes = bytes)
                });
            }
            if ui.button(text::panel("save_prefab_name")).tip(text::panel("prefab_web")).clicked() {
                let build = editor.build();
                let made = web::prefab(&build);
                self.offer(ui.ctx(), made, |file, bytes| {
                    text::words!("export", "saved_prefab", bricks = build.len(), file = file, bytes = bytes)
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
        done: impl FnOnce(&str, usize) -> String,
    ) {
        match made {
            Ok((file, bytes)) => {
                let done = done(&file, bytes.len());
                crate::export::web::offer(ctx, file, bytes, done);
            },
            Err(why) => self.notices.refused(text::words!("panel", "not_done", why = why)),
        }
    }
}
