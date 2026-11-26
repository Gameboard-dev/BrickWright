//! The pieces every part of the editor's interface is made of.
//!
//! The panel, the controls menu and the prompts all draw with these, so
//! the look is decided once: a window's frame, its title and its close
//! button, bold and small text, and the two weights of a choice's buttons.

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

/// One button of a choice. The usual answer is a filled button; another
/// answer is a paler one, so that it is plainly not the one to press
/// without thinking.
pub fn choice(ui: &mut egui::Ui, word: &str, usual: bool) -> egui::Response {
    let (fill, ink) = if usual {
        (ui.visuals().selection.bg_fill, Color32::WHITE)
    } else {
        (Color32::from_white_alpha(18), Color32::from_gray(170))
    };
    let button = egui::Button::new(RichText::new(word).size(14.0).color(ink)).fill(fill);
    ui.add(button.min_size(egui::vec2(104.0, 28.0)))
}

/// The frame of the console: black that the view shows through, so that
/// what a command does is seen behind the line it was typed on.
pub fn console_frame() -> egui::Frame {
    // 30% black.
    egui::Frame::new().fill(Color32::from_black_alpha(77)).corner_radius(8).inner_margin(10)
}

/// Where a window stands.
pub enum Place {
    /// In the middle of the view, of this size, and held there.
    Held([f32; 2]),
    /// In the middle of the view to begin with, as small as what is in it,
    /// and dragged wherever it is wanted.
    Loose,
}

/// A window over the view: translucent black with rounded corners, its
/// title at the top left and an X at the top right. `open` is set false
/// when the X is pressed; whoever shows the window stops showing it then,
/// so a closed window is not laid out at all.
pub fn window(
    ctx: &egui::Context,
    title: &str,
    place: Place,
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
        .frame(frame);
    let window = match place {
        Place::Held(size) => {
            window.anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO).fixed_size(size)
        }
        Place::Loose => {
            window.pivot(egui::Align2::CENTER_CENTER).default_pos(ctx.viewport_rect().center())
        }
    };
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
