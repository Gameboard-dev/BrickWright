//! The pieces every part of the editor's interface is made of.
//!
//! The panel, the controls menu and the console all draw with these, so
//! the look is decided once: a window's frame, its title and its close
//! button, the console's frame, and bold and small text.

use egui::{Color32, RichText};

mod written;

pub use written::{heading, written, written_at, written_small, Picture};

/// The size of small text, in points.
const SMALL: f32 = 11.5;

/// The ground of the program's windows and notes: black the view shows a
/// little through.
pub const DARK: Color32 = Color32::from_black_alpha(235);

/// A PNG file's pixels as red, green, blue and alpha, eight bits each and
/// not premultiplied, with its width and height, whatever colours and
/// depth it was saved with: a compressor may save one with fewer channels
/// or a palette, and these are turned back into the four.
/// https://docs.rs/png/latest/png/struct.Transformations.html
pub fn rgba(png: &[u8]) -> Option<([usize; 2], Vec<u8>)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut buffer = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buffer).ok()?;
    let bytes = &buffer[..info.buffer_size()];
    let size = [info.width as usize, info.height as usize];
    let rgba = match info.color_type {
        png::ColorType::Rgba => bytes.to_vec(),
        png::ColorType::Rgb => bytes.as_chunks::<3>().0.iter().flat_map(|&[r, g, b]| [r, g, b, 255]).collect(),
        png::ColorType::GrayscaleAlpha => bytes.as_chunks::<2>().0.iter().flat_map(|&[v, a]| [v, v, v, a]).collect(),
        png::ColorType::Grayscale => bytes.iter().flat_map(|&v| [v, v, v, 255]).collect(),
        // Normalising turns a palette into colours, so none is left.
        png::ColorType::Indexed => return None,
    };
    Some((size, rgba))
}

/// A PNG file's pixels as egui draws them (see [`rgba`]).
pub fn pixels(png: &[u8]) -> Option<egui::ColorImage> {
    let (size, rgba) = rgba(png)?;
    Some(egui::ColorImage::from_rgba_unmultiplied(size, &rgba))
}

/// Small, quiet text: help beneath a name, a line of explanation.
pub fn small(words: impl Into<String>) -> RichText {
    quiet(RichText::new(words))
}

/// Words made small and quiet, as [`small`] makes them.
fn quiet(words: RichText) -> RichText {
    words.size(SMALL).color(Color32::from_gray(190))
}

/// A tooltip: words that show while the pointer is over a widget, whether
/// it can be used or not, written as [`written`] reads them.
pub trait Tip {
    fn tip(self, words: impl AsRef<str>) -> Self;
}

impl Tip for egui::Response {
    fn tip(self, words: impl AsRef<str>) -> egui::Response {
        let words = words.as_ref();
        self.on_hover_ui(|ui| written(ui, words)).on_disabled_hover_ui(|ui| written(ui, words))
    }
}

/// A button as wide as the room it is in, with its word in bold. The fonts
/// egui ships have no bold face, so the word is drawn twice, half a point
/// apart, which thickens every stroke of it.
pub fn bold_button(ui: &mut egui::Ui, word: &str) -> egui::Response {
    let font = egui::FontId::proportional(15.0);
    let response = ui.add_sized([ui.available_width(), 28.0], egui::Button::new(""));
    let colour = ui.visuals().strong_text_color();
    for nudge in [0.0, 0.5] {
        let at = response.rect.center() + egui::vec2(nudge, 0.0);
        ui.painter().text(at, egui::Align2::CENTER_CENTER, word, font.clone(), colour);
    }
    response
}

/// A box for a number, dragged or typed into. What is typed is taken when
/// the box is left or Enter is pressed, not at each key: taken at each
/// key, a number that is changed as it is set, as a grid's place or a
/// setting held to what can be built, would be put back into the box
/// while it is still being typed, and the next key typed into that.
pub fn number<'a, Num: egui::emath::Numeric>(value: &'a mut Num) -> egui::DragValue<'a> {
    egui::DragValue::new(value).update_while_editing(false)
}

/// A tiny button that folds lists away, as an editor's Collapse All does:
/// a square with a short bar across its middle, brighter under the
/// pointer.
pub fn collapse(ui: &mut egui::Ui) -> egui::Response {
    let side = ui.spacing().icon_width + 2.0;
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(side), egui::Sense::click());
    let colour = ui.style().interact(&response).fg_stroke.color;
    let stroke = egui::Stroke::new(1.2, colour);
    let square = rect.shrink(2.0);
    ui.painter().rect_stroke(square, 2.0, stroke, egui::StrokeKind::Inside);
    let bar = square.width() * 0.25;
    let middle = square.center();
    ui.painter().line_segment([middle - egui::vec2(bar, 0.0), middle + egui::vec2(bar, 0.0)], stroke);
    response
}

/// How wide and how high a form's picture is in the list of forms, in
/// points.
pub const THUMB: f32 = 80.0;

/// A picture with rounded corners, in `rect`.
fn picture(painter: &egui::Painter, picture: egui::TextureId, rect: egui::Rect, tint: Color32) {
    let whole = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
    let image = egui::epaint::RectShape::filled(rect, 6, tint).with_texture(picture, whole);
    painter.add(image);
}

/// How high one of the list of forms is, in points: its picture and the
/// line of its name.
pub const THUMB_HIGH: f32 = THUMB + 18.0;

/// One of the list of forms: its picture, if that is drawn yet, with its
/// name beneath. It can be clicked, and dragged away.
pub fn thumb(ui: &mut egui::Ui, form: Option<egui::TextureId>, name: &str) -> egui::Response {
    let size = egui::vec2(THUMB, THUMB_HIGH);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
    let square = egui::Rect::from_min_size(rect.min, egui::Vec2::splat(THUMB));
    if let Some(form) = form {
        picture(ui.painter(), form, square, Color32::WHITE);
    }
    if response.hovered() {
        let stroke = egui::Stroke::new(1.5, Color32::WHITE);
        ui.painter().rect_stroke(square, 6, stroke, egui::StrokeKind::Inside);
    }
    let (font, colour) = (egui::FontId::proportional(SMALL), ui.visuals().text_color());
    ui.painter().text(rect.center_bottom(), egui::Align2::CENTER_BOTTOM, name, font, colour);
    response
}

/// A form's picture under the pointer, seen through: what is being dragged
/// from the list of forms.
pub fn carried(ctx: &egui::Context, form: egui::TextureId) {
    let Some(at) = ctx.pointer_latest_pos() else { return };
    let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("carried"));
    let rect = egui::Rect::from_center_size(at, egui::Vec2::splat(THUMB));
    picture(&ctx.layer_painter(layer), form, rect, Color32::from_white_alpha(170));
}

/// How wide a tool's button is, and how high, in points: wide enough for
/// the longest word on one, so that a column of them lines up.
const TOOL: [f32; 2] = [118.0, 28.0];

/// A column of tools over the top right corner of the view: `body` adds
/// each with [`tool`].
pub fn tools(ctx: &egui::Context, view: egui::Rect, body: impl FnOnce(&mut egui::Ui)) {
    egui::Area::new(egui::Id::unique("tools"))
        .order(egui::Order::Foreground)
        .pivot(egui::Align2::RIGHT_TOP)
        .fixed_pos(view.right_top() + egui::vec2(-12.0, 12.0))
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            body(ui)
        });
}

/// A tool's button: white with rounded corners and dark words, every one
/// the same size. A tool that is `on` is tinted.
pub fn tool(ui: &mut egui::Ui, word: &str, on: bool) -> egui::Response {
    tool_sized(ui, word, on, TOOL)
}

/// A tool's button with a ⓘ beside it, to the help's page about the tool,
/// as `Tools/Ruler`, where there is one. The page is named apart from the
/// word on the button, which is the language's. Returns the button's
/// response.
pub fn tool_noted(ui: &mut egui::Ui, (word, page): (&str, &str), on: bool) -> egui::Response {
    ui.horizontal(|ui| {
        let button = tool(ui, word, on);
        info(ui, page, None);
        button
    })
    .inner
}

/// A button as a tool's is, white or lit blue while `on`, a third as wide:
/// for one of three choices in a row, as the axes are.
pub fn choice(ui: &mut egui::Ui, word: &str, on: bool) -> egui::Response {
    tool_sized(ui, word, on, [TOOL[0] / 1.5, TOOL[1]])
}

fn tool_sized(ui: &mut egui::Ui, word: &str, on: bool, size: [f32; 2]) -> egui::Response {
    let fill = if on { Color32::from_rgb(160, 205, 255) } else { Color32::WHITE };
    button(ui, word, (fill, Color32::from_gray(20)), size, 8)
}

/// A button of the view's own, filled with the first colour and its word
/// in the second, of a size and with corners of a radius: the tools' white
/// ones, and the grey squares of the axes.
fn button(ui: &mut egui::Ui, word: &str, (fill, ink): (Color32, Color32), size: [f32; 2], round: u8) -> egui::Response {
    let word = RichText::new(word).color(ink);
    ui.add_sized(size, egui::Button::new(word).fill(fill).corner_radius(round))
}

/// The frame of the console: black that the view shows through, so that
/// what a command does is seen behind the line it was typed on.
pub fn console_frame() -> egui::Frame {
    // Black that lets a tenth of the view's brightness through as the eye
    // sees it, so white text reads on it over sky, ground and pale bricks.
    // Colours are mixed by light, not by how bright they look, and a
    // tenth as bright to the eye is far less than a tenth of the light.
    egui::Frame::new().fill(Color32::from_black_alpha(250)).corner_radius(8).inner_margin(10)
}

/// Words over a corner of the view, on a dark rounded ground: `pivot` is
/// which corner of the words' own box is put at `corner`. They take no
/// clicks.
pub fn hint(ctx: &egui::Context, pivot: egui::Align2, corner: egui::Pos2, words: RichText) {
    hinted(ctx, pivot, corner, |ui| {
        ui.label(words);
    });
}

/// Words over a corner of the view, as [`hint`] puts them, written in
/// white as [`written`] reads them: for a tool's steps, with a heading and
/// a list.
pub fn note(ctx: &egui::Context, pivot: egui::Align2, corner: egui::Pos2, words: &str) {
    hinted(ctx, pivot, corner, |ui| {
        on_dark(ui);
        written(ui, words);
    });
}

/// What [`hint`] and [`note`] put over a corner of the view.
fn hinted(ctx: &egui::Context, pivot: egui::Align2, corner: egui::Pos2, body: impl FnOnce(&mut egui::Ui)) {
    dark(ctx, egui::Id::unique(("hint", pivot)), pivot, corner, false, body);
}

/// The three axes as buttons, X, Y and Z, under a white `title`, on the
/// dark rounded ground the hints have, its middle at `at`: a choice of
/// axis, made while a key is held. Returns the axis clicked, if one was,
/// and the axis the pointer is over, if any, for letting go of the key
/// over a button to choose it.
pub fn axes(ctx: &egui::Context, at: egui::Pos2, title: &str) -> (Option<usize>, Option<usize>) {
    let (mut clicked, mut over) = (None, None);
    dark(ctx, egui::Id::unique("axes"), egui::Align2::CENTER_CENTER, at, true, |ui| {
        // As wide as the row of three, so that the title stands centred
        // over it.
        ui.set_width(3.0 * TOOL[1] + 2.0 * ui.spacing().item_spacing.x);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(title).strong().color(Color32::WHITE));
        });
        ui.horizontal(|ui| {
            for (axis, name) in ["X", "Y", "Z"].into_iter().enumerate() {
                let grey = Color32::from_gray(80);
                let pressed = button(ui, name, (grey, Color32::WHITE), [TOOL[1], TOOL[1]], 4);
                if pressed.clicked() {
                    clicked = Some(axis);
                }
                if pressed.hovered() {
                    over = Some(axis);
                }
            }
        });
    });
    (clicked, over)
}

/// Black that the view shows a little through, with rounded corners, over
/// the view: `pivot` is which point of its own box is put at `corner`.
/// Hints take no clicks; a prompt's buttons do.
fn dark(
    ctx: &egui::Context,
    id: egui::Id,
    pivot: egui::Align2,
    corner: egui::Pos2,
    clicks: bool,
    body: impl FnOnce(&mut egui::Ui),
) {
    egui::Area::new(id)
        .order(egui::Order::Tooltip)
        .fade_in(false)
        .pivot(pivot)
        .fixed_pos(corner)
        .interactable(clicks)
        .show(ctx, |ui| {
            let frame = egui::Frame::new().fill(DARK).corner_radius(6);
            frame.inner_margin(8).show(ui, |ui| {
                ui.set_max_width(520.0);
                body(ui)
            });
        });
}

/// One row of a settings menu, as the Controls and Graphics menus have
/// them: the setting's name, its help in small text beneath, and on the
/// right what `right` draws. Returns what `right` returns.
pub fn setting<T>(
    ui: &mut egui::Ui,
    (name, page): (&str, &str),
    help: &str,
    right: impl FnOnce(&mut egui::Ui) -> T,
) -> T {
    let mut said = None;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_width(ui.available_width() - 150.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(name).size(15.0).strong());
                info(ui, page, Some(name));
            });
            written_small(ui, help);
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(14.0);
            said = Some(right(ui));
        });
    });
    ui.add_space(8.0);
    said.expect("the row's right side was drawn")
}

/// A window in the middle of the view, of a size: translucent black with
/// rounded corners, its title at the top left and an X at the top right. `open` is set false
/// when the X is pressed; whoever shows the window stops showing it then,
/// so a closed window is not laid out at all.
pub fn window(ctx: &egui::Context, title: &str, size: [f32; 2], open: &mut bool, body: impl FnOnce(&mut egui::Ui)) {
    let window = egui::Window::new(title)
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        // Open at once and gone at once.
        .fade_in(false)
        .fade_out(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .fixed_size(size)
        .frame(window_frame());
    window.show(ctx, |ui| {
        window_title(ui, title, open);
        body(ui);
    });
}

/// Light grey words, with headings and strong words in white, for words
/// on a dark ground.
pub fn on_dark(ui: &mut egui::Ui) {
    let widgets = &mut ui.visuals_mut().widgets;
    widgets.noninteractive.fg_stroke.color = Color32::from_gray(205);
    widgets.active.fg_stroke.color = Color32::WHITE;
}

/// The ground of the program's windows: [`DARK`], with round corners.
pub fn window_frame() -> egui::Frame {
    egui::Frame::new().fill(DARK).corner_radius(14).inner_margin(16)
}

/// A window's title, large, with an X at the right that sets `open` false.
pub fn window_title(ui: &mut egui::Ui, title: &str, open: &mut bool) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(20.0).strong());
        // Room between the title and the X, however short the title.
        ui.add_space(24.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let close = ui.button(RichText::new(crate::text::panel("close_mark")).strong());
            if close.tip(crate::text::panel("close")).clicked() {
                *open = false;
            }
        });
    });
}

/// A ⓘ that opens the help at a page, and at a heading of it, where the
/// help has one: nothing is drawn where it has none, so a ⓘ never leads to
/// an empty page. A circle with an i in it, drawn here, as fonts differ in
/// whether they have the sign.
pub fn info(ui: &mut egui::Ui, page: &str, heading: Option<&str>) {
    if !crate::menus::help::has(page, heading) {
        return;
    }
    let side = ui.text_style_height(&egui::TextStyle::Body);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::click());
    let colour = match response.hovered() {
        true => Color32::WHITE,
        false => Color32::from_gray(170),
    };
    let painter = ui.painter();
    painter.circle_stroke(rect.center(), side * 0.42, egui::Stroke::new(1.3, colour));
    let font = egui::FontId::proportional(side * 0.7);
    painter.text(rect.center(), egui::Align2::CENTER_CENTER, "i", font, colour);
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if response.tip(crate::text::panel("help_open")).clicked() {
        crate::menus::help::ask(ui.ctx(), page, heading);
    }
}
