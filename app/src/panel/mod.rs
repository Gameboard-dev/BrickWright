//! The panel: the grids and their forms, the selected form's settings, its
//! grid, and the buttons for the controls menu and export.
//!
//! The settings are drawn from the form's table, so the panel has no code
//! for any one form. Their words come from `languages/en.json`. Every change is a
//! [`Command`] handed to the editor.

pub mod notices;
pub mod previews;
pub mod thumbs;

use crate::editor::{Command, Editor};
use crate::menus::console::{Console, Done};
use crate::menus::controls::Controls;
use crate::ui::Tip;
use crate::{text, ui};
use brickwright_core::document::{Grid, Placed};
use brickwright_core::form::{Form, Kind, Revolve, BLOCKS};

/// How high a grid's list of forms is before it scrolls, in points: about
/// eight rows.
const LIST: f32 = 180.0;

/// How many rows of the list of forms to add can be shown at once, by
/// dragging its corner down. It starts with one, and scrolls to the rest.
const ROWS: f32 = 4.0;

/// What a task of the panel's comes to: a file opened, by its name, or a
/// sentence for the status line.
#[cfg(not(target_arch = "wasm32"))]
enum Worked {
    Opened(String, Result<crate::export::open::Opened, String>),
    Said(String),
}

/// What the panel remembers between frames.
pub struct Panel {
    /// The name in the world box.
    world_name: String,
    /// The bricks the last file opened had that were left out, by the
    /// game's name for them with how many of each, and how many stood on
    /// grids of their own: shown until dismissed.
    left_out: Option<(Vec<(String, usize)>, usize)>,
    /// The long work under way, if any: a file being opened or a world
    /// being saved.
    #[cfg(not(target_arch = "wasm32"))]
    task: Option<crate::task::Task<Worked>>,
    /// The forms of a file just opened as they were built to count their
    /// bricks, for whoever draws the panel to hand to the stage (see
    /// [`crate::editor::stage::Stage::take_built`]).
    #[cfg(not(target_arch = "wasm32"))]
    pub built: Vec<crate::editor::stage::Built>,
    #[cfg(not(target_arch = "wasm32"))]
    replace: bool,
    /// Whether the selected form's sizes are drawn beside it.
    pub rulers: bool,
    /// The language the editor speaks, chosen at the panel's foot.
    pub language: crate::language::Choice,
    /// Whether the next click in the view takes a form's colour.
    pub picking: bool,
    /// Set when Fit view is pressed; the frame puts the camera back.
    pub fit: bool,
    /// Whether the controls menu is open.
    pub controls: bool,
    /// Whether the graphics menu is open.
    pub graphics: bool,
    /// The forms' pictures, in the order of [`Form::KEYS`]: none until a
    /// form's place in the list is first seen.
    pub thumbs: Vec<Option<egui::TextureId>>,
    /// The forms seen in this frame that have no picture, by their place
    /// in [`Form::KEYS`]: whoever draws the panel takes these and makes
    /// the pictures for the next frame.
    pub wanted: Vec<usize>,
    /// What is typed in the box over the list of forms: only the forms
    /// with it in their names are listed.
    search: String,
    /// The form being dragged from the list, and whether it was let go in
    /// this frame. The view shows it where it would stand, and adds it
    /// there.
    pub carried: Option<(&'static str, bool)>,
    /// Whether a new form goes on a new grid of its own. Otherwise it
    /// goes on the selected form's grid.
    pub new_grid: bool,
    /// Whether whole grids are worked on in the view, and not the forms
    /// within one.
    pub whole: bool,
    /// Whether the tool that selects several forms is on: the next drag in
    /// the view draws a rectangle, and a click adds a form or lets it go.
    pub selecting: bool,
    /// The grid a form was last selected on, for a new form to go on
    /// when none is selected (see [`Panel::onto`]).
    last_grid: Option<u32>,
    /// Whether the slice tool is on (see [`crate::tools::cut`]): the view turns
    /// it off when it is done.
    pub slicing: bool,
    /// Whether grids are looked into: the grid of the form pointed at is
    /// shown in the view.
    pub debug: bool,
    /// The line commands are typed on.
    pub console: Console,
    /// The size of the cells of the grid drawn on the ground, in
    /// microbricks, and whether it is shown.
    pub grid: (u32, bool),
    /// The messages shown over the foot of the view: what was done, why
    /// something could not be, and what the program had to give up.
    pub notices: crate::panel::notices::Notices,
    /// Whether the window rests in the background (see [`crate::run::rest`]):
    /// on unless `--no-rest` said otherwise, and switched by `/rest`.
    pub rest: bool,
    /// Whether the place the selected form's picture is taken from is
    /// being chosen on its box (see [`crate::panel::previews`]).
    #[cfg(feature = "dev")]
    pub previewing: bool,
}

impl Default for Panel {
    fn default() -> Panel {
        Panel {
            left_out: None,
            #[cfg(not(target_arch = "wasm32"))]
            task: None,
            #[cfg(not(target_arch = "wasm32"))]
            built: Vec::new(),
            world_name: String::new(),
            #[cfg(not(target_arch = "wasm32"))]
            replace: false,
            rulers: false,
            language: Default::default(),
            picking: false,
            fit: false,
            notices: Default::default(),
            controls: false,
            graphics: false,
            thumbs: vec![None; Form::KEYS.len()],
            wanted: Vec::new(),
            search: String::new(),
            carried: None,
            new_grid: false,
            whole: false,
            debug: false,
            rest: true,
            selecting: false,
            slicing: false,
            last_grid: None,
            #[cfg(feature = "dev")]
            previewing: false,
            console: Console::default(),
            // The ground's grid: a cell to a microbrick, shown from the start.
            grid: (1, true),
        }
    }
}

impl Panel {
    /// Whether a window of the panel's is open and has the keys.
    pub fn busy(&self) -> bool {
        self.controls || self.graphics || self.console.is_open() || self.left_out.is_some()
    }

    /// The grid a new form goes on, as the panel's choice says: none for a
    /// new grid of its own; for the same grid, the selected form's, or
    /// with none selected the grid a form was last selected on, or failing
    /// that the first there is. A document with no grid has only a new one.
    pub fn onto(&self, editor: &Editor) -> Option<u32> {
        if self.new_grid {
            return None;
        }
        let exists = |grid: &u32| editor.document.grid(*grid).is_some();
        let selected = editor.selected().map(|placed| placed.grid);
        let first = editor.document.grids().first().map(|grid| grid.id);
        selected.or(self.last_grid.filter(exists)).or(first)
    }

    /// Adds a form where [`Panel::onto`] says, at a place: the form's on
    /// its grid, or a new grid's in the world. With no place given, the
    /// editor sets a form down clear of the others on its grid, and a new
    /// grid stands beside the forms already there, so that it is seen.
    pub fn add(&mut self, editor: &mut Editor, form: &str, at: Option<[i32; 3]>) {
        let grid = self.onto(editor);
        let beside = [editor.document.forms().len() as i32 * 30, 0, 0];
        let at = at.or(grid.is_none().then_some(beside));
        self.apply(editor, Command::Add { form: form.to_string(), grid, at }, true);
    }

    /// The picture of a form in the list, if it is drawn yet.
    pub fn thumb(&self, form: &str) -> Option<egui::TextureId> {
        self.thumbs[Form::KEYS.iter().position(|key| *key == form)?]
    }

    /// The list of forms to add: a box to search it by, and each form's
    /// picture with its name. A click adds the form, and a drag carries it
    /// into the view.
    fn forms(&mut self, ui: &mut egui::Ui, editor: &mut Editor) {
        ui.horizontal(|ui| {
            ui.label(text::panel("add_name")).tip(text::panel("add"));
            let search = egui::TextEdit::singleline(&mut self.search).hint_text(text::panel("search_hint"));
            ui.add(search.desired_width(f32::INFINITY)).tip(text::panel("search"));
        });
        let wanted = self.search.trim().to_lowercase();
        let listed: Vec<(usize, &'static str, String)> = Form::KEYS
            .iter()
            .enumerate()
            .map(|(index, key)| (index, *key, text::form_name(key)))
            .filter(|(_, _, name)| name.to_lowercase().contains(&wanted))
            .collect();
        let frame = egui::Frame::new().fill(ui.visuals().extreme_bg_color).corner_radius(6);
        frame.inner_margin(6).show(ui, |ui| {
            // One row high, and as many more as its corner is dragged down
            // by. It is as wide as the panel, whatever is in it.
            let (wide, row) = (ui.available_width(), ui::THUMB_HIGH);
            let sized = egui::Resize::default().id_salt("forms").with_stroke(false);
            let sized = sized.default_size([wide, row]).min_size([wide, row]);
            sized.max_size([wide, ROWS * row]).show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    if listed.is_empty() {
                        ui.label(ui::small(text::panel("no_forms")));
                    }
                    ui.horizontal_wrapped(|ui| {
                        for (index, key, name) in listed {
                            let picture = self.thumbs[index];
                            // The form's help, then how to add it, as a
                            // paragraph of its own.
                            let (form, add) = (text::form_help(key), text::panel("add"));
                            let help = format!("{form}\n\n{add}");
                            let thumb = ui::thumb(ui, picture, &name).tip(help);
                            if picture.is_none() && ui.is_rect_visible(thumb.rect) {
                                self.wanted.push(index);
                                ui.ctx().request_repaint();
                            }
                            if thumb.clicked() {
                                self.add(editor, key, None);
                            }
                            if thumb.drag_started() {
                                self.carried = Some((key, false));
                            }
                            if let Some(carried) = self.carried.as_mut().filter(|c| c.0 == key) {
                                carried.1 = thumb.drag_stopped();
                            }
                        }
                    });
                });
            });
        });
    }

    /// The console, at the top left of the view, and what its commands ask
    /// of the panel.
    pub fn commands(&mut self, ctx: &egui::Context, view: egui::Rect, editor: &mut Editor, controls: &Controls) {
        // While grids are looked into, how to, at the foot of the view.
        if self.debug {
            let words = egui::RichText::new(text::console("debug_hint")).color(egui::Color32::WHITE);
            let corner = view.left_bottom() + egui::vec2(14.0, -14.0);
            ui::hint(ctx, egui::Align2::LEFT_BOTTOM, corner, words);
        }
        // A file the web page handed to the browser: whether it was saved.
        #[cfg(target_arch = "wasm32")]
        if let Some(said) = crate::export::web::said(ctx) {
            self.notices.result(said.map_err(|why| text::words!("panel", "not_done", why = why)));
        }
        // A task under way shows its bar; one that is done leaves its result,
        // and one that failed says why.
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(task) = &self.task {
            match task.finished() {
                Some(Ok(worked)) => {
                    self.task = None;
                    self.finish(editor, worked);
                },
                Some(Err(why)) => {
                    self.task = None;
                    self.notices.refused(why);
                },
                None => task.show(ctx, view),
            }
        }
        // The view's own tools, at its top right.
        ui::tools(ctx, view, |ui| {
            let ruler = ui::tool_noted(ui, (&text::panel("rulers_name"), "Tools/Ruler"), self.rulers)
                .tip(text::panel("rulers"));
            self.rulers ^= ruler.clicked();
            let fit = ui::tool(ui, &text::panel("fit_name"), false).tip(text::panel("fit"));
            self.fit |= fit.clicked();
            let multi = ui::tool_noted(ui, (&text::panel("multi_select_name"), "Tools/Multi-select"), self.selecting)
                .tip(text::panel("multi_select"));
            self.selecting ^= multi.clicked();
            // The slice tool cuts the selected form, which must have room
            // for another cut. On, it can always be turned off.
            let room = editor.selected().is_some_and(|placed| placed.form.cuts() < BLOCKS);
            let slice = ui.add_enabled_ui(room || self.slicing, |ui| {
                ui::tool_noted(ui, (&text::panel("slice_name"), "Tools/Box Cut"), self.slicing)
            });
            self.slicing ^= slice.inner.tip(text::panel("slice")).clicked();
        });
        // What a file opened had that the editor could not take.
        if let Some((kinds, apart)) = &self.left_out {
            let mut open = true;
            ui::window(ctx, &text::panel("left_out_title"), [460.0, 320.0], &mut open, |ui| {
                let count: usize = kinds.iter().map(|kind| kind.1).sum();
                if count > 0 {
                    ui.label(text::words!("panel", "left_out", count = count));
                    egui::ScrollArea::vertical().max_height(200.0).show(ui, |ui| {
                        for (name, bricks) in kinds {
                            ui.monospace(format!("{bricks:>8}  {name}"));
                        }
                    });
                }
                if *apart > 0 {
                    ui.label(text::words!("panel", "left_apart", count = apart));
                }
            });
            if !open {
                self.left_out = None;
            }
        }
        match self.console.show(ctx, view, editor, controls) {
            Some(Done::Said(line)) => self.notices.done(line),
            #[cfg(feature = "dev")]
            Some(Done::Preview) => self.previewing = true,
            // With a size, shown at that size. With none, shown if it was
            // hidden and hidden if it was shown, at the size it had.
            Some(Done::Grid(Some(size))) => self.grid = (size, true),
            Some(Done::Grid(None)) => self.grid = (self.grid.0.max(1), !self.grid.1),
            Some(Done::Debug) => self.debug = !self.debug,
            // Switched if asked, and said either way.
            Some(Done::Rest(on)) => {
                self.rest = on.unwrap_or(self.rest);
                self.console.say(match self.rest {
                    true => crate::text::console("rest_on"),
                    false => crate::text::console("rest_off"),
                });
            },
            None => {},
        }
        self.notices.show(ctx, view);
    }

    /// Whether a click on a form adds it to the selection, or takes it
    /// out, given whether Shift is held: with Shift, or with the
    /// Multi-select tool on. The view and the Grids list both ask this.
    pub(crate) fn adds(&self, shift: bool) -> bool {
        self.selecting || shift
    }

    /// Hands a command to the editor, as a step of undo or as more of the
    /// last one, and shows why if it was refused.
    fn apply(&mut self, editor: &mut Editor, command: Command, step: bool) {
        let done = if step { editor.apply(command) } else { editor.apply_more(command) };
        if let Err(why) = done {
            self.notices.refused(why);
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, editor: &mut Editor, counts: (usize, usize), frame_ms: f64) {
        if let Some(placed) = editor.selected() {
            self.last_grid = Some(placed.grid);
        }
        // The two menus' buttons share the panel's width, half each.
        ui.columns(2, |halves| {
            if ui::bold_button(&mut halves[0], &text::panel("controls_title"))
                .tip(text::panel("controls"))
                .clicked()
            {
                (self.controls, self.graphics) = (!self.controls, false);
            }
            if ui::bold_button(&mut halves[1], &text::panel("graphics_title"))
                .tip(text::panel("graphics"))
                .clicked()
            {
                (self.graphics, self.controls) = (!self.graphics, false);
            }
        });
        ui.heading("Brickwright");
        let ms = format!("{frame_ms:.1}");
        let (bricks, faces) = counts;
        ui.label(text::words!("panel", "count_line", bricks = bricks, faces = faces, ms = ms))
            .tip(text::panel("counts"));
        ui.separator();

        self.forms(ui, editor);
        ui.horizontal(|ui| {
            ui.label(text::panel("add_where_name")).tip(text::panel("add_where"));
            ui::info(ui, "Editor/Grids", Some("New forms go on"));
            let words = |new_grid: bool| text::panel(if new_grid { "new_grid_name" } else { "this_grid_name" });
            egui::ComboBox::from_id_salt("new forms go on")
                .selected_text(words(self.new_grid))
                .show_ui(ui, |ui| {
                    for (new_grid, tip) in [(false, "this_grid"), (true, "new_grid")] {
                        ui.selectable_value(&mut self.new_grid, new_grid, words(new_grid)).tip(text::panel(tip));
                    }
                })
                .response
                .tip(text::panel("add_where"));
        });
        ui.horizontal(|ui| {
            ui.label(text::panel("work_on_name")).tip(text::panel("work_on"));
            ui::info(ui, "Editor/Grids", Some("Work on"));
            let words = |whole: bool| text::panel(if whole { "work_whole_name" } else { "work_within_name" });
            egui::ComboBox::from_id_salt("work on")
                .selected_text(words(self.whole))
                .show_ui(ui, |ui| {
                    for (whole, tip) in [(false, "work_within"), (true, "work_whole")] {
                        ui.selectable_value(&mut self.whole, whole, words(whole)).tip(text::panel(tip));
                    }
                })
                .response
                .tip(text::panel("work_on"));
        });
        ui.separator();

        // Each grid's forms, by name and then by number.
        let mut forms: Vec<(u32, String, u32)> = editor
            .document
            .forms()
            .iter()
            .map(|placed| (placed.grid, text::form_name(placed.form.called()), placed.id))
            .collect();
        forms.sort();
        let grids: Vec<(u32, bool)> = editor.document.grids().iter().map(|grid| (grid.id, grid.is_level())).collect();
        // The button at the right folds every grid's list away: for the one
        // frame it is pressed, every list is told so.
        let all = ui
            .horizontal(|ui| {
                ui.label(text::panel("grids_name")).tip(text::panel("grid"));
                ui::info(ui, "Editor/Grids", None);
                let right = egui::Layout::right_to_left(egui::Align::Center);
                let pressed = ui.with_layout(right, |ui| ui::collapse(ui).tip(text::panel("fold")).clicked()).inner;
                pressed.then_some(false)
            })
            .inner;
        for (grid, level) in grids {
            let heading = if level { "grid_level_heading" } else { "grid_turned_heading" };
            let name = text::words!("panel", heading, grid = grid);
            egui::CollapsingHeader::new(name)
                .id_salt(("grid", grid))
                .default_open(true)
                .open(all)
                .show(ui, |ui| {
                    // A long list scrolls within its own height.
                    egui::ScrollArea::vertical().id_salt(grid).max_height(LIST).show(ui, |ui| {
                        self.forms_of(ui, editor, forms.iter().filter(|form| form.0 == grid));
                    });
                })
                .header_response
                .tip(text::panel("grid"));
        }
        ui.separator();

        if let Some(placed) = editor.selected().copied() {
            // A form's own settings are shown while forms are worked on.
            // For whole grids, only the grid's.
            if !self.whole {
                self.tabs(ui, editor, placed.id);
                self.settings(ui, editor, placed.id, placed.form);
                self.place_and_colour(ui, editor, placed.id, placed.at, placed.colour);
                if let Some(form) = placed.form.unstretched() {
                    if ui.button(text::panel("unstretch_name")).tip(text::panel("unstretch")).clicked() {
                        self.apply(editor, Command::Shape { id: placed.id, form }, true);
                    }
                }
                ui.separator();
            }
            self.grid(ui, editor, placed);
            ui.separator();
        }

        self.files(ui, editor);
        ui.separator();
        self.language(ui);
    }

    /// The language the editor speaks, as a list of every language the
    /// program has, each by its own name.
    fn language(&mut self, ui: &mut egui::Ui) {
        use crate::language::{chosen, LANGUAGES};
        ui.horizontal(|ui| {
            ui.strong(text::language("title")).tip(text::language("help"));
            ui::info(ui, "Start here", Some("Language"));
        });
        let now = chosen();
        egui::ComboBox::from_id_salt("language").selected_text(now.name).show_ui(ui, |ui| {
            for (at, language) in LANGUAGES.iter().enumerate() {
                if ui.selectable_label(std::ptr::eq(language, now), language.name).clicked() {
                    self.language.choose(at);
                }
            }
        });
    }

    /// The rows of one grid's forms, each of `(grid, name, id)`.
    fn forms_of<'a>(
        &mut self,
        ui: &mut egui::Ui,
        editor: &mut Editor,
        forms: impl Iterator<Item = &'a (u32, String, u32)>,
    ) {
        for (_, name, id) in forms {
            let id = *id;
            ui.horizontal(|ui| {
                let name = format!("{name} {id}");
                let row = ui.selectable_label(editor.chosen().contains(&id), name);
                if row.tip(text::panel("select")).clicked() {
                    // The same Shift the view reads, by the same rule.
                    let more = self.adds(ui.input(|input| input.modifiers.shift));
                    editor.click(Some(id), more, self.whole);
                    // A form selected alone is the one worked on: the
                    // camera goes where it takes it in, as Reset Camera
                    // puts it. Adding to a selection leaves the camera.
                    self.fit |= !more;
                }
                if ui.small_button(text::panel("remove_name")).tip(text::panel("remove")).clicked() {
                    self.apply(editor, Command::Remove { id }, true);
                }
            });
        }
    }

    /// The selected form's grid: whether it is level, where it stands, and
    /// the buttons that split it off and level it.
    fn grid(&mut self, ui: &mut egui::Ui, editor: &mut Editor, placed: Placed) {
        let Some(grid) = editor.document.grid(placed.grid).copied() else { return };
        let shared = editor.document.on_grid(grid.id).count() > 1;
        let level = grid.is_level();
        ui.strong(text::words!("panel", "grid_title", grid = grid.id)).tip(text::panel("grid"));
        ui.small(text::panel(if level { "grid_level" } else { "grid_turned" }));
        // Its place and its turn, where whole grids are worked on: to any
        // place and any turn, typed or dragged. Within a grid, its forms
        // are moved and not it, and a form can be given a grid of its own.
        if self.whole {
            self.grid_place(ui, editor, &grid);
            self.grid_turn(ui, editor, &grid);
        }
        ui.horizontal(|ui| {
            if !self.whole {
                let own = ui.add_enabled(shared, egui::Button::new(text::panel("own_grid_name")));
                let tip = text::panel("own_grid");
                if own.tip(&tip).clicked() {
                    self.apply(editor, Command::OwnGrid { id: placed.id }, true);
                }
            }
            let levelled = ui.add_enabled(!level, egui::Button::new(text::panel("level_name")));
            let tip = text::panel("level");
            if levelled.tip(&tip).clicked() {
                self.apply(editor, Command::LevelGrid { grid: grid.id }, true);
            }
        });
    }

    /// A grid's place, as numbers. An unturned grid's place is its origin's,
    /// wherever that is. A turned grid's origin is wherever the turning
    /// left it, which says
    /// little, so its place is given as the middle of what is on it, and
    /// for z as its lowest point: 0 is then resting on the ground. Either
    /// goes exactly where the numbers say, to a hundredth of a microbrick:
    /// a grid off the world's lattice goes to the game as a grid of its own.
    fn grid_place(&mut self, ui: &mut egui::Ui, editor: &mut Editor, grid: &Grid) {
        ui.horizontal(|ui| {
            ui.label(text::panel("place_name")).tip(text::panel("grid_place"));
            let turned = grid.turn != brickwright_core::document::UPRIGHT;
            let rests = editor.document.grid_bounds(grid.id).filter(|_| turned).map(|(low, high)| {
                let middle: [f32; 3] = std::array::from_fn(|a| (low[a] + high[a]) as f32 / 2.0);
                let [x, y, _] = grid.in_world(middle);
                [x, y, editor.document.grid_foot(grid).unwrap_or(grid.at[2])]
            });
            let shown = rests.unwrap_or(grid.at);
            let mut moved = shown;
            let (mut changed, mut dragging) = (false, false);
            for (axis, value) in ["x ", "y ", "z "].into_iter().zip(&mut moved) {
                let drag = ui::number(value).prefix(axis).max_decimals(2).speed(0.25);
                let response = ui.add(drag).tip(text::panel("grid_place"));
                changed |= response.changed();
                dragging |= response.dragged() && !response.drag_started();
            }
            if changed {
                let at = std::array::from_fn(|a| grid.at[a] + moved[a] - shown[a]);
                self.apply(editor, Command::MoveGrid { grid: grid.id, at }, !dragging);
            }
        });
    }

    /// A grid's turn, as angles in degrees about x, y and z, each from -180
    /// to 180: the turn about x first, then about y, then about z, each
    /// about the world's axes. Changed, the grid turns about the middle of
    /// what is on it, as its rings turn it, so that the middle stays.
    /// https://en.wikipedia.org/wiki/Euler_angles
    fn grid_turn(&mut self, ui: &mut egui::Ui, editor: &mut Editor, grid: &Grid) {
        use brickwright_render::glam::{EulerRot, Quat, Vec3};
        ui.horizontal(|ui| {
            ui.label(text::panel("grid_turn_name")).tip(text::panel("grid_turn"));
            let turn = Quat::from_array(grid.turn);
            let (x, y, z) = turn.to_euler(EulerRot::ZYX);
            let shown = [z, y, x].map(|angle| angle.to_degrees());
            let mut turned = shown;
            let (mut changed, mut dragging) = (false, false);
            for (axis, value) in ["x ", "y ", "z "].into_iter().zip(&mut turned) {
                let drag = ui::number(value).prefix(axis).suffix("°").range(-180.0..=180.0);
                let response = ui.add(drag.max_decimals(2).speed(0.5)).tip(text::panel("grid_turn"));
                changed |= response.changed();
                dragging |= response.dragged() && !response.drag_started();
            }
            if !changed {
                return;
            }
            let [x, y, z] = turned.map(f32::to_radians);
            let now = Quat::from_euler(EulerRot::ZYX, z, y, x).normalize();
            let middle = editor.document.grid_bounds(grid.id).map_or(Vec3::ZERO, |(low, high)| {
                (Vec3::from(low.map(|v| v as f32)) + Vec3::from(high.map(|v| v as f32))) / 2.0
            });
            let centre = Vec3::from(grid.in_world(middle.to_array()));
            let at = (centre - now * middle).to_array();
            self.apply(editor, Command::TurnGrid { grid: grid.id, turn: now.to_array() }, !dragging);
            self.apply(editor, Command::MoveGrid { grid: grid.id, at }, false);
        });
    }

    /// A tab for each form selected, while more than one is: the one whose
    /// settings are shown is lit, and a click on another shows its. A tab
    /// is there while its form is selected.
    fn tabs(&mut self, ui: &mut egui::Ui, editor: &mut Editor, shown: u32) {
        let chosen = editor.chosen();
        if chosen.len() < 2 {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for id in chosen {
                let Some(placed) = editor.document.get(id) else { continue };
                let name = format!("{} {id}", text::form_name(placed.form.called()));
                let tab = ui.selectable_label(id == shown, name).tip(text::panel("tab"));
                if tab.clicked() && id != shown {
                    self.apply(editor, Command::Choose { ids: vec![id], toggle: false }, true);
                }
            }
        });
        ui.separator();
    }

    /// One row for each setting of the form's table.
    fn settings(&mut self, ui: &mut egui::Ui, editor: &mut Editor, id: u32, form: Form) {
        ui.horizontal(|ui| {
            ui.strong(text::form_name(form.called()));
            ui::info(ui, &form_page(form.key()), None);
        });
        // A revolve's outlines to start from: choosing one sets its
        // control points and its wall's thickness, which are then changed
        // as before.
        if let Form::Revolve(revolve) = form {
            ui.horizontal(|ui| {
                ui.label(text::panel("preset_name")).tip(text::panel("preset"));
                egui::ComboBox::from_id_salt((id, "preset")).selected_text(text::panel("preset_choose")).show_ui(
                    ui,
                    |ui| {
                        for (preset, points, thickness) in brickwright_core::form::revolve::PRESETS {
                            if ui.selectable_label(false, text::panel(&format!("preset_{preset}"))).clicked() {
                                let shaped = Revolve { thickness, ..revolve.preset(points) };
                                let form = Form::Revolve(shaped);
                                self.apply(editor, Command::Shape { id, form }, true);
                            }
                        }
                    },
                );
            });
        }
        // Settings of one section, which come together in the table, are
        // folded away under its name.
        let settings = form.settings();
        let mut next = 0;
        while let Some(setting) = settings.get(next) {
            let alike = |other: &&brickwright_core::form::Setting| other.section == setting.section;
            let rows = next..next + settings[next..].iter().take_while(alike).count();
            next = rows.end;
            match setting.section {
                // The blocks cut out of the form are made by the Box Cut
                // tool and are not shown. Where there are any, a button
                // takes them all away, named as the other rows are.
                Some("cut") if form.cuts() > 0 => {
                    let clicked = ui.horizontal(|ui| {
                        ui.label(text::panel("cuts_name")).tip(text::panel("uncut"));
                        ui.button(text::panel("uncut_name")).tip(text::panel("uncut")).clicked()
                    });
                    if clicked.inner {
                        self.apply(editor, Command::Shape { id, form: form.uncut() }, true);
                    }
                },
                Some("cut") => {},
                Some(section) => {
                    let name = text::panel(&format!("section_{section}"));
                    egui::CollapsingHeader::new(name)
                        .id_salt((id, section))
                        .show(ui, |ui| rows.for_each(|i| self.row(ui, editor, id, form, i)));
                },
                None => {
                    // A row that is shown added to another is shown just
                    // after it: a circle's X and Y in its radius's place.
                    let plus = |i: &usize| matches!(settings[*i].kind, Kind::Plus { .. });
                    let after = |of: usize| {
                        let to = move |i: &usize| matches!(settings[*i].kind, Kind::Plus { of: o, .. } if o == of);
                        rows.clone().filter(to)
                    };
                    let order: Vec<usize> =
                        rows.clone().filter(|i| !plus(i)).flat_map(|i| std::iter::once(i).chain(after(i))).collect();
                    order.into_iter().for_each(|i| self.row(ui, editor, id, form, i))
                },
            }
        }
    }

    /// The row of one setting of the form's table: its name, and its
    /// control.
    fn row(&mut self, ui: &mut egui::Ui, editor: &mut Editor, id: u32, form: Form, i: usize) {
        let setting = form.settings()[i];
        // Set by a dot on the form, or of no use as the others are
        // set: not shown here.
        if matches!(setting.kind, Kind::Unseen { .. }) || !form.uses(i) {
            return;
        }
        ui.horizontal(|ui| {
            let words = |what: &str| text::setting(form.key(), setting.key, what);
            let label = words("label");
            ui.label(&label).tip(words("help"));
            // Its form's page, at its heading; or, for a setting several
            // forms have, its own page.
            match crate::menus::help::has(&form_page(form.key()), Some(&label)) {
                true => ui::info(ui, &form_page(form.key()), Some(&label)),
                false => ui::info(ui, &format!("Settings/{label}"), None),
            }
            self.control(ui, editor, id, form, i);
        });
    }

    /// The control of one setting of the form's table.
    fn control(&mut self, ui: &mut egui::Ui, editor: &mut Editor, id: u32, form: Form, i: usize) {
        let (key, setting) = (form.key(), form.settings()[i]);
        let words = |what: &str| text::setting(key, setting.key, what);
        let mut value = form.get(i);
        {
            let (changed, dragging) = match setting.kind {
                Kind::Whole { min, max } => {
                    let unit = format!(" {}", words("unit"));
                    // A number being typed is taken when it is entered, not a
                    // digit at a time: on the way to 10, a 1 could be less
                    // than the form can build, and be put right too soon.
                    let drag = ui::number(&mut value).range(min..=max).suffix(unit);
                    let response = ui.add(drag).tip(words("help"));
                    (response.changed(), response.dragged() && !response.drag_started())
                },
                Kind::Choice(choices) => {
                    let before = value;
                    let named = |choice: &str| text::choice(key, setting.key, choice);
                    egui::ComboBox::from_id_salt((id, setting.key))
                        .selected_text(named(choices[value as usize]))
                        .show_ui(ui, |ui| {
                            for (at, choice) in choices.iter().enumerate() {
                                ui.selectable_value(&mut value, at as i64, named(choice));
                            }
                        });
                    (value != before, false)
                },
                // Shown as itself and its other setting, and set by what is
                // typed less that one.
                Kind::Plus { of, min, max } => {
                    let base = form.get(of);
                    let mut shown = value + base;
                    let unit = format!(" {}", words("unit"));
                    let drag = ui::number(&mut shown).range(min + base..=max + base).suffix(unit);
                    let response = ui.add(drag).tip(words("help"));
                    value = shown - base;
                    (response.changed(), response.dragged() && !response.drag_started())
                },
                Kind::Unseen { .. } => return,
                Kind::Flag => {
                    let mut on = value != 0;
                    let changed = ui.checkbox(&mut on, "").tip(words("help")).changed();
                    value = on as i64;
                    (changed, false)
                },
            };
            if changed {
                let command = Command::Set { id, key: setting.key.to_string(), value };
                // A drag still going is part of the step it began.
                self.apply(editor, command, !dragging);
            }
        }
    }

    fn place_and_colour(&mut self, ui: &mut egui::Ui, editor: &mut Editor, id: u32, at: [i32; 3], colour: [u8; 4]) {
        ui.horizontal(|ui| {
            ui.label(text::panel("place_name")).tip(text::panel("place"));
            let mut moved = at;
            let (mut changed, mut dragging) = (false, false);
            for (axis, value) in ["x ", "y ", "z "].into_iter().zip(&mut moved) {
                let drag = ui::number(value).prefix(axis);
                let response = ui.add(drag).tip(text::panel("place"));
                changed |= response.changed();
                dragging |= response.dragged() && !response.drag_started();
            }
            if changed {
                self.apply(editor, Command::Move { id, at: moved }, !dragging);
            }
        });
        ui.horizontal(|ui| {
            ui.label(text::panel("colour_name")).tip(text::panel("colour"));
            ui::info(ui, "Editor/Colour and material", Some("Colour"));
            // Red, green and blue alone: how far a form is seen through is
            // its material's, as in the game.
            let [r, g, b, alpha] = colour;
            let mut picked = [r, g, b];
            let response = ui.color_edit_button_srgb(&mut picked).tip(text::panel("colour"));
            if picked != [r, g, b] {
                // The colour window stays open while it is used: its changes
                // are one step from when it opened.
                let colour = [picked[0], picked[1], picked[2], alpha];
                self.apply(editor, Command::Paint { id, colour }, response.clicked());
            }
            ui.toggle_value(&mut self.picking, text::panel("pick_name")).tip(text::panel("pick"));
        });
        self.material(ui, editor, id, colour);
    }

    /// The form's material, from the game's own list, and how far it is
    /// seen through where the material is one that is.
    fn material(&mut self, ui: &mut egui::Ui, editor: &mut Editor, id: u32, colour: [u8; 4]) {
        use crate::editor::materials::{name, slider, MATERIALS, USUAL};
        use brickwright_core::brick::{alpha, intensity, MOST_INTENSE};
        let Some(was) = editor.document.get(id).map(|placed| placed.material) else { return };
        ui.horizontal(|ui| {
            ui.label(text::panel("material_name")).tip(text::panel("material"));
            ui::info(ui, "Editor/Colour and material", Some("Material"));
            let mut material = was;
            egui::ComboBox::from_id_salt((id, "material"))
                .selected_text(name(was))
                .show_ui(ui, |ui| {
                    for choice in 0..MATERIALS.len() as u8 {
                        ui.selectable_value(&mut material, choice, name(choice));
                    }
                })
                .response
                .tip(text::panel("material"));
            if material != was {
                self.apply(editor, Command::Material { id, material }, true);
                // A form first given a material with an intensity has the
                // game's usual one, as part of the same step.
                if slider(was).is_none() && slider(material).is_some() {
                    let colour = [colour[0], colour[1], colour[2], alpha(USUAL)];
                    self.apply(editor, Command::Paint { id, colour }, false);
                }
            }
        });
        // The material's intensity, by the name it has for that material.
        if let Some(key) = slider(was) {
            ui.horizontal(|ui| {
                let help = text::material(key, "help");
                ui.label(text::material(key, "label")).tip(&help);
                let mut level = intensity(colour[3]);
                let slider = egui::Slider::new(&mut level, 0..=MOST_INTENSE);
                let response = ui.add(slider).tip(&help);
                if response.changed() {
                    let colour = [colour[0], colour[1], colour[2], alpha(level)];
                    let dragging = response.dragged() && !response.drag_started();
                    self.apply(editor, Command::Paint { id, colour }, !dragging);
                }
            });
        }
    }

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
    fn start(&mut self, what: String, work: impl FnOnce(&crate::task::Progress) -> Worked + Send + 'static) {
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
    fn finish(&mut self, editor: &mut Editor, worked: Worked) {
        let (name, opened) = match worked {
            Worked::Said(said) => return self.notices.done(said),
            Worked::Opened(_, Err(why)) => return self.notices.refused(text::words!("panel", "not_done", why = why)),
            Worked::Opened(name, Ok(opened)) => (name, opened),
        };
        let said = match opened.document {
            Some(document) => {
                let forms = document.forms().len();
                self.apply(editor, Command::Insert(document), true);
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
    fn files(&mut self, ui: &mut egui::Ui, editor: &mut Editor) {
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

/// The help's page about a form, as `Forms/Arch`.
fn form_page(key: &str) -> String {
    format!("Forms/{}", text::form_name(key))
}

#[cfg(test)]
mod tests {
    use super::*;
    use brickwright_core::document::Document;

    /// A panel and an editor with three cubes on one grid, drawn with no
    /// window; the mouse is driven by `click`.
    struct Rig {
        context: egui::Context,
        panel: Panel,
        editor: Editor,
        /// What the last frame drew.
        shapes: Vec<egui::epaint::ClippedShape>,
    }

    impl Rig {
        fn new() -> Rig {
            let mut editor = Editor::new(Document::of(Form::new("cube").unwrap()), Vec::new());
            for _ in 0..2 {
                let add = Command::Add { form: "cube".into(), grid: Some(0), at: None };
                editor.apply(add).unwrap();
            }
            let (context, panel) = (egui::Context::default(), Panel::default());
            let mut rig = Rig { context, panel, editor, shapes: Vec::new() };
            rig.frame(Vec::new(), false);
            rig
        }

        /// One frame of the panel with these events, and Shift held or not.
        fn frame(&mut self, mut events: Vec<egui::Event>, shift: bool) {
            let modifiers = egui::Modifiers { shift, ..Default::default() };
            events.insert(0, egui::Event::ModifiersChanged(modifiers));
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 4000.0));
            let input = egui::RawInput { screen_rect: Some(rect), events, ..Default::default() };
            let Rig { context, panel, editor, .. } = self;
            let mut output = context.run_ui(input, |ui| panel.show(ui, editor, (0, 0), 0.0));
            // No card here: the panel's textures are not made.
            output.textures_delta.clear();
            self.shapes = output.shapes;
        }

        /// Where the row of form `id` in the Grids list was drawn.
        fn row(&self, id: u32) -> egui::Pos2 {
            let placed = self.editor.document.get(id).expect("the form is there");
            let name = format!("{} {id}", text::form_name(placed.form.called()));
            fn find(shape: &egui::Shape, name: &str) -> Option<egui::Pos2> {
                match shape {
                    egui::Shape::Vec(shapes) => shapes.iter().find_map(|s| find(s, name)),
                    egui::Shape::Text(text) if text.galley.text() == name => {
                        Some(shape.visual_bounding_rect().center())
                    },
                    _ => None,
                }
            }
            self.shapes.iter().find_map(|clipped| find(&clipped.shape, &name)).expect("its row")
        }

        /// A click on form `id`'s row, with Shift held or not.
        fn click(&mut self, id: u32, shift: bool) {
            let at = self.row(id);
            let modifiers = egui::Modifiers { shift, ..Default::default() };
            let button = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers,
            };
            self.frame(vec![egui::Event::PointerMoved(at)], shift);
            self.frame(vec![button(true)], shift);
            self.frame(vec![button(false)], shift);
        }

        fn chosen(&self) -> Vec<u32> {
            self.editor.chosen().into_iter().collect()
        }
    }

    /// A Shift-click on a row of the Grids list adds its form to the
    /// selection, and another takes it out, as a Shift-click does in the
    /// view.
    #[test]
    fn shift_click_in_the_grids_list_adds_a_form_and_takes_it_out() {
        let mut rig = Rig::new();
        rig.click(0, false);
        assert_eq!(rig.chosen(), [0]);
        rig.click(2, true);
        assert_eq!(rig.chosen(), [0, 2], "added");
        assert_eq!(rig.editor.selected, Some(2), "the one added is shown");
        rig.click(1, true);
        assert_eq!(rig.chosen(), [0, 1, 2], "added");
        rig.click(2, true);
        assert_eq!(rig.chosen(), [0, 1], "taken out");
        rig.click(1, false);
        assert_eq!(rig.chosen(), [1], "a plain click selects it alone");
    }

    /// A plain click on a row selects its form alone and asks for the
    /// camera to be put where it takes the form in, as Reset Camera does;
    /// a Shift-click changes the selection and leaves the camera.
    #[test]
    fn a_plain_click_in_the_grids_list_fits_the_camera_and_a_shift_click_does_not() {
        let mut rig = Rig::new();
        rig.click(1, false);
        assert_eq!((rig.chosen(), rig.panel.fit), (vec![1], true));
        rig.panel.fit = false;
        rig.click(2, true);
        assert_eq!((rig.chosen(), rig.panel.fit), (vec![1, 2], false));
        rig.click(1, true);
        assert_eq!((rig.chosen(), rig.panel.fit), (vec![2], false), "even down to one");
    }

    /// Where whole grids are worked on, a click on a row selects every
    /// form on its grid, as a click in the view does.
    #[test]
    fn where_whole_grids_are_worked_on_a_row_selects_its_whole_grid() {
        let mut rig = Rig::new();
        rig.panel.whole = true;
        rig.click(1, false);
        assert_eq!(rig.chosen(), [0, 1, 2]);
    }

    /// Work that panics, as opening a hostile file can, leaves the panel
    /// free: the failure is said, and the next Open or Save as World is
    /// taken. Before, the panel kept the task for good and refused every
    /// later one.
    #[test]
    fn a_task_that_panics_leaves_the_panel_free() {
        let mut rig = Rig::new();
        rig.panel.start("failing".into(), |_| panic!("capacity overflow"));
        let (controls, began) = (Controls::default(), std::time::Instant::now());
        while rig.panel.task.is_some() {
            assert!(began.elapsed().as_secs() < 10, "the task never ended");
            let Rig { context, panel, editor, .. } = &mut rig;
            let mut output = context
                .run_ui(egui::RawInput::default(), |ui| panel.commands(ui.ctx(), ui.max_rect(), editor, &controls));
            // No card here: the panel's textures are not made.
            output.textures_delta.clear();
        }
        let said = crate::text::words!("panel", "task_failed", why = "capacity overflow");
        assert!(rig.panel.notices.words().contains(&said.as_str()), "{:?}", rig.panel.notices.words());
        rig.panel.start("next".into(), |_| Worked::Said("done".into()));
        assert!(rig.panel.task.is_some(), "the next task is taken");
    }
}
