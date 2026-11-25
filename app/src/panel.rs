//! The panel: the list of forms, the selected form's settings, and the
//! buttons for undo, saves and export.
//!
//! The settings are drawn from the form's table, so the panel has no code
//! for any one form. Their words come from `languages/en.json`. Every change is a
//! [`Command`] handed to the editor.

use crate::editor::{Command, Editor};
use crate::text;
use brickwright_core::form::{Form, Kind};

/// What the panel remembers between frames.
#[derive(Default)]
pub struct Panel {
    /// The name in the save box, and in the world box. A web page has
    /// neither: it writes no files.
    #[cfg(not(target_arch = "wasm32"))]
    save_name: String,
    #[cfg(not(target_arch = "wasm32"))]
    world_name: String,
    #[cfg(not(target_arch = "wasm32"))]
    replace: bool,
    /// Whether the selected form's sizes are drawn beside it.
    pub rulers: bool,
    /// Whether the next click in the view takes a form's colour.
    pub picking: bool,
    /// Set when Fit view is pressed; the frame puts the camera back.
    pub fit: bool,
    /// The last thing done, or why it could not be done.
    pub status: String,
}

impl Panel {
    /// Hands a command to the editor, as a step of undo or as more of the
    /// last one, and shows why if it was refused.
    fn apply(&mut self, editor: &mut Editor, command: Command, step: bool) {
        let done = if step { editor.apply(command) } else { editor.apply_more(command) };
        if let Err(why) = done {
            self.status = why;
        }
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        editor: &mut Editor,
        counts: (usize, usize),
        frame_ms: f64,
    ) {
        ui.heading("Brickwright");
        ui.label(format!("{} bricks, {} faces, {frame_ms:.1} ms a frame", counts.0, counts.1))
            .on_hover_text(text::panel("counts"));
        ui.separator();

        ui.horizontal(|ui| {
            ui.label("Add").on_hover_text(text::panel("add"));
            for key in Form::KEYS {
                if ui.button(text::form_name(key)).on_hover_text(text::form_help(key)).clicked() {
                    // Beside the forms already there, so that it is seen.
                    let at = [editor.document.forms().len() as i32 * 30, 0, 0];
                    self.apply(editor, Command::Add { form: key.to_string(), at }, true);
                }
            }
        });
        ui.horizontal(|ui| {
            let tip = |key: &str| text::panel(key);
            let undo = ui.add_enabled(editor.can_undo(), egui::Button::new("Undo"));
            if undo.on_hover_text(tip("undo")).on_disabled_hover_text(tip("undo")).clicked() {
                self.apply(editor, Command::Undo, true);
            }
            let redo = ui.add_enabled(editor.can_redo(), egui::Button::new("Redo"));
            if redo.on_hover_text(tip("redo")).on_disabled_hover_text(tip("redo")).clicked() {
                self.apply(editor, Command::Redo, true);
            }
            ui.checkbox(&mut self.rulers, "Rulers").on_hover_text(text::panel("rulers"));
            self.fit |= ui.button("Fit view").on_hover_text(text::panel("fit")).clicked();
        });
        ui.separator();

        let forms: Vec<(u32, &'static str)> =
            editor.document.forms().iter().map(|placed| (placed.id, placed.form.key())).collect();
        for (id, key) in forms {
            ui.horizontal(|ui| {
                let name = format!("{} {id}", text::form_name(key));
                let row = ui.selectable_label(editor.selected == Some(id), name);
                if row.on_hover_text(text::panel("select")).clicked() {
                    self.apply(editor, Command::Select(Some(id)), true);
                }
                if ui.small_button("Remove").on_hover_text(text::panel("remove")).clicked() {
                    self.apply(editor, Command::Remove { id }, true);
                }
            });
        }
        ui.separator();

        ui.small(text::panel("keys"));
        ui.separator();
        if let Some(placed) = editor.selected().copied() {
            self.settings(ui, editor, placed.id, placed.form);
            self.place_and_colour(ui, editor, placed.id, placed.at, placed.colour);
            ui.horizontal(|ui| {
                ui.label("Turn").on_hover_text(text::panel("turn"));
                let upright =
                    ui.add_enabled(placed.is_turned(), egui::Button::new("Stand upright"));
                let tip = text::panel("upright");
                if upright.on_hover_text(&tip).on_disabled_hover_text(&tip).clicked() {
                    let turn = brickwright_core::document::UPRIGHT;
                    self.apply(editor, Command::Turn { id: placed.id, turn }, true);
                }
            });
            for note in editor.notes.get(&placed.id).into_iter().flatten() {
                ui.colored_label(egui::Color32::from_rgb(230, 180, 60), text::note(note));
            }
            ui.separator();
        }

        #[cfg(not(target_arch = "wasm32"))]
        self.files(ui, editor);
        if !self.status.is_empty() {
            ui.separator();
            ui.label(&self.status);
        }
    }

    /// One row for each setting of the form's table.
    fn settings(&mut self, ui: &mut egui::Ui, editor: &mut Editor, id: u32, form: Form) {
        let key = form.key();
        ui.strong(text::form_name(key));
        for (i, setting) in form.settings().iter().enumerate() {
            let words = |what: &str| text::setting(key, setting.key, what);
            let mut value = form.get(i);
            ui.horizontal(|ui| {
                ui.label(words("label")).on_hover_text(words("help"));
                let (changed, dragging) = match setting.kind {
                    Kind::Whole { min, max } => {
                        let unit = format!(" {}", words("unit"));
                        let drag = egui::DragValue::new(&mut value).range(min..=max).suffix(unit);
                        let response = ui.add(drag).on_hover_text(words("help"));
                        (response.changed(), response.dragged() && !response.drag_started())
                    }
                    Kind::Choice(choices) => {
                        let before = value;
                        egui::ComboBox::from_id_salt((id, setting.key))
                            .selected_text(choices[value as usize])
                            .show_ui(ui, |ui| {
                                for (at, choice) in choices.iter().enumerate() {
                                    ui.selectable_value(&mut value, at as i64, *choice);
                                }
                            });
                        (value != before, false)
                    }
                    Kind::Flag => {
                        let mut on = value != 0;
                        let changed =
                            ui.checkbox(&mut on, "").on_hover_text(words("help")).changed();
                        value = on as i64;
                        (changed, false)
                    }
                };
                if changed {
                    let command = Command::Set { id, key: setting.key.to_string(), value };
                    // A drag still going is part of the step it began.
                    self.apply(editor, command, !dragging);
                }
            });
        }
    }

    fn place_and_colour(
        &mut self,
        ui: &mut egui::Ui,
        editor: &mut Editor,
        id: u32,
        at: [i32; 3],
        colour: [u8; 4],
    ) {
        ui.horizontal(|ui| {
            ui.label("Place").on_hover_text(text::panel("place"));
            let mut moved = at;
            let (mut changed, mut dragging) = (false, false);
            for (axis, value) in ["x ", "y ", "z "].into_iter().zip(&mut moved) {
                let drag = egui::DragValue::new(value).prefix(axis);
                let response = ui.add(drag).on_hover_text(text::panel("place"));
                changed |= response.changed();
                dragging |= response.dragged() && !response.drag_started();
            }
            if changed {
                self.apply(editor, Command::Move { id, at: moved }, !dragging);
            }
        });
        ui.horizontal(|ui| {
            ui.label("Colour").on_hover_text(text::panel("colour"));
            let mut picked = colour;
            let response = ui
                .color_edit_button_srgba_unmultiplied(&mut picked)
                .on_hover_text(text::panel("colour"));
            if picked != colour {
                // The colour window stays open while it is used: its changes
                // are one step from when it opened.
                self.apply(editor, Command::Paint { id, colour: picked }, response.clicked());
            }
            ui.toggle_value(&mut self.picking, "Pick").on_hover_text(text::panel("pick"));
        });
    }

    /// Saves, Copy and Save as World.
    #[cfg(not(target_arch = "wasm32"))]
    fn files(&mut self, ui: &mut egui::Ui, editor: &mut Editor) {
        use crate::{export, saves};
        let said =
            |done: Result<String, String>| done.unwrap_or_else(|why| format!("Not done: {why}"));
        ui.strong("Save").on_hover_text(text::panel("save"));
        match saves::folder() {
            Err(why) => {
                ui.label(why);
            }
            Ok(folder) => {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.save_name)
                            .hint_text("name")
                            .desired_width(120.0),
                    )
                    .on_hover_text(text::panel("save_name"));
                    if ui.button("Save").on_hover_text(text::panel("save")).clicked() {
                        self.status = said(saves::save(&editor.document, &folder, &self.save_name));
                    }
                    if ui.button("Open").on_hover_text(text::panel("open")).clicked() {
                        match saves::open(&folder, &self.save_name) {
                            Ok(document) => {
                                self.apply(editor, Command::Open(document), true);
                                self.status = format!("Opened {}.", self.save_name);
                            }
                            Err(why) => self.status = format!("Not done: {why}"),
                        }
                    }
                });
                for name in saves::list(&folder) {
                    if ui.small_button(&name).on_hover_text(text::panel("saved")).clicked() {
                        self.save_name = name;
                    }
                }
                ui.small(folder.display().to_string()).on_hover_text(text::panel("save_folder"));
            }
        }
        ui.separator();
        ui.strong("To Brickadia").on_hover_text(text::panel("to_brickadia"));
        if ui.button("Copy to clipboard").on_hover_text(text::panel("copy")).clicked() {
            self.status = said(export::clipboard::copy(&editor.build()));
        }
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.world_name)
                    .hint_text("world name")
                    .desired_width(120.0),
            )
            .on_hover_text(text::panel("world_name"));
            ui.checkbox(&mut self.replace, "Replace").on_hover_text(text::panel("replace"));
        });
        if ui.button("Save as World").on_hover_text(text::panel("world")).clicked() {
            let saved = export::save::folder().and_then(|folder| {
                export::save::save(&editor.build(), &folder, &self.world_name, self.replace)
            });
            self.status = said(saved);
        }
    }
}
