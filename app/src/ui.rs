//! The pieces every part of the editor's interface is made of.
//!
//! The panel, the controls menu and the console all draw with these, so
//! the look is decided once: a window's frame, its title and its close
//! button, the console's frame, and bold and small text.

use egui::{Color32, RichText};

/// The size of small text, in points.
const SMALL: f32 = 11.5;

/// Small, quiet text: help beneath a name, a line of explanation.
pub fn small(words: impl Into<String>) -> RichText {
    RichText::new(words).size(SMALL).color(Color32::from_gray(190))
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

/// A tiny button that is the arrow of a list that folds: pointing down
/// while the list is `open`, and aside while it is folded.
pub fn fold(ui: &mut egui::Ui, open: bool) -> egui::Response {
    let side = ui.spacing().icon_width;
    let (_, response) = ui.allocate_exact_size(egui::Vec2::splat(side), egui::Sense::click());
    egui::collapsing_header::paint_default_icon(ui, open as u8 as f32, &response);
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
    let fill = if on { Color32::from_rgb(160, 205, 255) } else { Color32::WHITE };
    let word = RichText::new(word).color(Color32::from_gray(20));
    ui.add_sized(TOOL, egui::Button::new(word).fill(fill).corner_radius(8))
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
    egui::Area::new(egui::Id::unique(("hint", pivot)))
        .order(egui::Order::Tooltip)
        .fade_in(false)
        .pivot(pivot)
        .fixed_pos(corner)
        .interactable(false)
        .show(ctx, |ui| {
            let frame = egui::Frame::new().fill(Color32::from_black_alpha(235)).corner_radius(6);
            frame.inner_margin(8).show(ui, |ui| {
                ui.set_max_width(520.0);
                ui.label(words)
            });
        });
}

/// A window in the middle of the view, of a size: translucent black with
/// rounded corners, its title at the top left and an X at the top right. `open` is set false
/// when the X is pressed; whoever shows the window stops showing it then,
/// so a closed window is not laid out at all.
pub fn window(
    ctx: &egui::Context,
    title: &str,
    size: [f32; 2],
    open: &mut bool,
    body: impl FnOnce(&mut egui::Ui),
) {
    let frame =
        egui::Frame::new().fill(Color32::from_black_alpha(235)).corner_radius(14).inner_margin(16);
    let window = egui::Window::new(title)
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        // Open at once and gone at once.
        .fade_in(false)
        .fade_out(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .fixed_size(size)
        .frame(frame);
    window.show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).size(20.0).strong());
            // Room between the title and the X, however short the title.
            ui.add_space(24.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let close = ui.button(RichText::new("X").strong());
                if close.on_hover_text(crate::text::panel("close")).clicked() {
                    *open = false;
                }
            });
        });
        body(ui);
    });
}
