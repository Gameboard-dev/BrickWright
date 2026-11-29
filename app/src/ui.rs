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

/// How wide a tooltip is at the most, in points.
const TIP_WIDTH: f32 = 380.0;

/// Room between one paragraph of a tooltip and the next, in points.
const TIP_GAP: f32 = 7.0;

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

/// Words written with the little of Markdown a tooltip needs. A blank line
/// begins a new paragraph; a line that begins `# ` is a heading, one that
/// begins `## ` a smaller heading over the lines after it, and one that
/// begins `- ` a point of a list; and within a line,
/// `**words**` are strong and `*words*` slanted. Nothing else is read as
/// Markdown: there are no links or markup, so the words can ask for
/// nothing but how they look. Only a page of the help has pictures (see
/// [`written_at`]).
///
/// `{key:rings}` is not Markdown but the program's own: it is drawn as the
/// key of the control whose row is `rings` (see [`crate::controls`]), as
/// that key is set now, so words never name a key the user has changed.
///
/// The words are the program's own, from `languages/en.json`. Each is read
/// once from front to back, with no nesting to grow, and egui keeps the
/// laid-out lines from one frame to the next.
/// https://spec.commonmark.org/
pub fn written(ui: &mut egui::Ui, words: &str) {
    ui.set_max_width(TIP_WIDTH);
    write(ui, words, Look::Tip, None, &mut |_, _, _| {});
}

/// Words written as [`written`] reads them, in the small grey of a menu
/// row's help (see [`setting`]).
pub fn written_small(ui: &mut egui::Ui, words: &str) {
    write(ui, words, Look::Small, None, &mut |_, _, _| {});
}

/// Draws a picture of a page: given the words that describe it and the
/// link to its file, as a line `![words](link)` has them.
pub type Picture<'a> = &'a mut dyn FnMut(&mut egui::Ui, &str, &str);

/// A page of the help, as [`written`] reads it with larger headings,
/// scrolled to `heading`, if one is given, as it is drawn. A line that is
/// all `![words](link)`, Markdown's picture, is drawn by `picture`; the
/// help knows which files there are (see [`crate::help::PICTURES`]).
pub fn written_at(ui: &mut egui::Ui, words: &str, heading: Option<&str>, picture: Picture) {
    write(ui, words, Look::Page, heading, picture);
}

/// A line's picture, where the line is one: the words that describe it,
/// and the link to its file.
fn picture_line(line: &str) -> Option<(&str, &str)> {
    let (words, link) = line.strip_prefix("![")?.strip_suffix(')')?.split_once("](")?;
    Some((words, link))
}

/// How large words are written: in a tooltip, under a menu row, or on a
/// page of the help.
#[derive(Clone, Copy, PartialEq)]
enum Look {
    Tip,
    Small,
    Page,
}

fn write(ui: &mut egui::Ui, words: &str, look: Look, scroll_to: Option<&str>, picture: Picture) {
    let small = look == Look::Small;
    ui.spacing_mut().item_spacing.y = 2.0;
    let gap = match look {
        Look::Small => TIP_GAP / 2.0,
        Look::Tip => TIP_GAP,
        Look::Page => TIP_GAP * 1.5,
    };
    // Headings a step and two steps larger than the words under them.
    let size = |step: f32| match look {
        Look::Small => SMALL + step,
        Look::Tip => 12.0 + 1.5 * step,
        Look::Page => 13.0 + 3.5 * step,
    };
    let heading = |ui: &mut egui::Ui, words: &str, step: f32| {
        let shown = ui.label(RichText::new(words).strong().size(size(step)));
        if scroll_to == Some(words) {
            shown.scroll_to_me(Some(egui::Align::TOP));
        }
    };
    for (at, block) in paragraphs(words).into_iter().enumerate() {
        if at > 0 {
            ui.add_space(gap);
        }
        for line in block {
            if let Some(words) = line.strip_prefix("### ") {
                heading(ui, words, 0.5);
                continue;
            }
            if let Some(words) = line.strip_prefix("## ") {
                heading(ui, words, 1.0);
                continue;
            }
            if let Some(words) = line.strip_prefix("# ") {
                heading(ui, words, 2.0);
                continue;
            }
            if let Some((words, link)) = picture_line(line).filter(|_| look == Look::Page) {
                picture(ui, words, link);
                continue;
            }
            match line.strip_prefix("- ") {
                Some(point) => {
                    ui.horizontal_top(|ui| {
                        ui.label(styled(ui, "•", small));
                        ui.add(egui::Label::new(styled(ui, point, small)).wrap());
                    });
                }
                None => {
                    ui.add(egui::Label::new(styled(ui, line, small)).wrap());
                }
            }
        }
    }
}

/// The paragraphs of some words: the runs of lines between blank lines,
/// each line trimmed. `lines` takes off a `\r` as well as the `\n`, so a
/// page checked out with Windows' line endings reads as one with Unix's.
fn paragraphs(words: &str) -> Vec<Vec<&str>> {
    let mut out: Vec<Vec<&str>> = Vec::new();
    let mut open = false;
    for line in words.lines().map(str::trim) {
        match (line.is_empty(), open) {
            (true, _) => open = false,
            (false, false) => {
                out.push(vec![line]);
                open = true;
            }
            (false, true) => out.last_mut().expect("a paragraph is open").push(line),
        }
    }
    out
}

/// A line's words, strong between `**` and slanted between `*`, and small
/// and grey as [`small`] is, if asked.
fn styled(ui: &egui::Ui, line: &str, small: bool) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    for Span { words, strong, slanted, key } in spans(line) {
        let mut part = match key {
            // A key is drawn as a key cap: strong, on a grey of its own,
            // with a space each side inside it.
            true => match crate::controls::named(ui.ctx(), words) {
                Some(key) => RichText::new(format!(" {key} "))
                    .strong()
                    .background_color(Color32::from_gray(60)),
                None => RichText::new(words),
            },
            false => RichText::new(words),
        };
        if small {
            part = part.size(SMALL).color(Color32::from_gray(190));
        }
        if strong {
            part = part.strong();
        }
        if slanted {
            part = part.italics();
        }
        part.append_to(&mut job, ui.style(), egui::FontSelection::Default, egui::Align::LEFT);
    }
    job
}

/// A piece of a line: its words, whether they are strong and whether
/// slanted, and whether they name a control's key, as `{key:rings}` does.
#[derive(Debug, PartialEq)]
struct Span<'a> {
    words: &'a str,
    strong: bool,
    slanted: bool,
    key: bool,
}

/// What `{key:` begins and `}` ends: a control's key (see [`written`]).
const KEY: &str = "{key:";

/// A line cut where `**`, `*` and `{key:...}` are.
fn spans(line: &str) -> Vec<Span<'_>> {
    let (mut spans, mut strong, mut slanted, mut rest) = (Vec::new(), false, false, line);
    while !rest.is_empty() {
        let plain = rest.find(['*', '{']).unwrap_or(rest.len());
        if plain > 0 {
            spans.push(Span { words: &rest[..plain], strong, slanted, key: false });
        }
        rest = &rest[plain..];
        if let Some(after) = rest.strip_prefix("**") {
            (strong, rest) = (!strong, after);
        } else if let Some(after) = rest.strip_prefix('*') {
            (slanted, rest) = (!slanted, after);
        } else if let Some((row, after)) = rest.strip_prefix(KEY).and_then(|r| r.split_once('}')) {
            spans.push(Span { words: row, strong, slanted, key: true });
            rest = after;
        } else if !rest.is_empty() {
            // A `{` that begins no key is a `{`.
            spans.push(Span { words: &rest[..1], strong, slanted, key: false });
            rest = &rest[1..];
        }
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Paragraphs are split at blank lines whatever the line endings, so a
    /// help page checked out on Windows reads as it was written.
    #[test]
    fn paragraphs_split_at_blank_lines_with_either_line_ending() {
        let unix = "# Title\n\nOne\ntwo\n\n\n- a point\n";
        let windows = unix.replace('\n', "\r\n");
        let wanted = vec![vec!["# Title"], vec!["One", "two"], vec!["- a point"]];
        assert_eq!(paragraphs(unix), wanted);
        assert_eq!(paragraphs(&windows), wanted);
        assert_eq!(paragraphs("\n\n  \n"), Vec::<Vec<&str>>::new());
    }

    /// A picture is a whole line of `![words](link)`, and nothing less.
    #[test]
    fn a_picture_is_a_whole_line() {
        assert_eq!(picture_line("![A cone](../cone.png)"), Some(("A cone", "../cone.png")));
        for line in ["A ![cone](cone.png)", "![A cone](cone.png) here", "[A cone](cone.png)"] {
            assert_eq!(picture_line(line), None, "{line}");
        }
    }

    /// Strong and slanted words and keys are found, and nothing else is
    /// read.
    #[test]
    fn a_line_is_cut_where_its_marks_are() {
        let line = "**Pull.** Turn it *away* with {key:rings}, [not a link](x) {not} <b>nor</b>";
        let span = |words, strong, slanted, key| Span { words, strong, slanted, key };
        assert_eq!(
            spans(line),
            [
                span("Pull.", true, false, false),
                span(" Turn it ", false, false, false),
                span("away", false, true, false),
                span(" with ", false, false, false),
                span("rings", false, false, true),
                span(", [not a link](x) ", false, false, false),
                span("{", false, false, false),
                span("not} <b>nor</b>", false, false, false),
            ]
        );
    }

    /// Every `{key:...}` in the words and on the help's pages names a
    /// control, and is drawn as its usual key until the controls say
    /// otherwise.
    #[test]
    fn every_key_named_is_a_control() {
        fn keys(words: &str, path: &str) {
            for span in words.lines().flat_map(spans).filter(|span| span.key) {
                let ctx = egui::Context::default();
                assert!(
                    crate::controls::named(&ctx, span.words).is_some(),
                    "{path}: {}",
                    span.words
                );
            }
        }
        fn walk(value: &serde_json::Value, path: &str) {
            match value {
                serde_json::Value::Object(map) => {
                    map.iter().for_each(|(key, value)| walk(value, &format!("{path}.{key}")))
                }
                serde_json::Value::String(words) => keys(words, path),
                _ => {}
            }
        }
        let words: serde_json::Value =
            serde_json::from_str(include_str!("../languages/en.json")).unwrap();
        walk(&words, "en");
        for (name, words) in crate::help::NOTES {
            keys(words, name);
        }
        let ctx = egui::Context::default();
        assert_eq!(crate::controls::named(&ctx, "rings").as_deref(), Some("R"));
        assert_eq!(crate::controls::named(&ctx, "no such control"), None);
    }

    /// Every text the program shows has its marks in pairs: no line is
    /// left strong or slanted to its end.
    #[test]
    fn every_text_has_its_marks_in_pairs() {
        fn walk(value: &serde_json::Value, path: &str) {
            match value {
                serde_json::Value::Object(map) => {
                    map.iter().for_each(|(key, value)| walk(value, &format!("{path}.{key}")))
                }
                serde_json::Value::String(words) => {
                    for line in words.lines() {
                        let strong = line.matches("**").count();
                        let slanted = line.replace("**", "").matches('*').count();
                        assert!(strong % 2 == 0 && slanted % 2 == 0, "{path}: {line}");
                    }
                }
                _ => {}
            }
        }
        let words: serde_json::Value =
            serde_json::from_str(include_str!("../languages/en.json")).unwrap();
        walk(&words, "en");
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
    ui.painter()
        .line_segment([middle - egui::vec2(bar, 0.0), middle + egui::vec2(bar, 0.0)], stroke);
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
/// `Tools/<word>`, where there is one. Returns the button's response.
pub fn tool_noted(ui: &mut egui::Ui, word: &str, on: bool) -> egui::Response {
    ui.horizontal(|ui| {
        let button = tool(ui, word, on);
        info(ui, &format!("Tools/{word}"), None);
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
fn button(
    ui: &mut egui::Ui,
    word: &str,
    (fill, ink): (Color32, Color32),
    size: [f32; 2],
    round: u8,
) -> egui::Response {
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
fn hinted(
    ctx: &egui::Context,
    pivot: egui::Align2,
    corner: egui::Pos2,
    body: impl FnOnce(&mut egui::Ui),
) {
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
            let frame = egui::Frame::new().fill(Color32::from_black_alpha(235)).corner_radius(6);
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
pub fn window(
    ctx: &egui::Context,
    title: &str,
    size: [f32; 2],
    open: &mut bool,
    body: impl FnOnce(&mut egui::Ui),
) {
    window_at(ctx, title, size, (egui::Align2::CENTER_CENTER, egui::Vec2::ZERO), open, body)
}

/// A window as [`window`] makes it, beside the column of tools at the top
/// right of the view, `down` points below its top: for a tool's own
/// window, which leaves the form in the middle of the view in sight.
pub fn tool_window(
    ctx: &egui::Context,
    title: &str,
    size: [f32; 2],
    down: f32,
    open: &mut bool,
    body: impl FnOnce(&mut egui::Ui),
) {
    let beside = egui::vec2(-(TOOL[0] + 24.0), 12.0 + down);
    window_at(ctx, title, size, (egui::Align2::RIGHT_TOP, beside), open, |ui| {
        on_dark(ui);
        body(ui)
    })
}

/// Light grey words, with headings and strong words in white, for words
/// on a dark ground.
pub fn on_dark(ui: &mut egui::Ui) {
    let widgets = &mut ui.visuals_mut().widgets;
    widgets.noninteractive.fg_stroke.color = Color32::from_gray(205);
    widgets.active.fg_stroke.color = Color32::WHITE;
}

fn window_at(
    ctx: &egui::Context,
    title: &str,
    size: [f32; 2],
    anchor: (egui::Align2, egui::Vec2),
    open: &mut bool,
    body: impl FnOnce(&mut egui::Ui),
) {
    let window = egui::Window::new(title)
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        // Open at once and gone at once.
        .fade_in(false)
        .fade_out(false)
        .anchor(anchor.0, anchor.1)
        .fixed_size(size)
        .frame(window_frame());
    window.show(ctx, |ui| {
        window_title(ui, title, open);
        body(ui);
    });
}

/// The ground of the program's windows: black the view shows a little
/// through, with round corners.
pub fn window_frame() -> egui::Frame {
    egui::Frame::new().fill(Color32::from_black_alpha(235)).corner_radius(14).inner_margin(16)
}

/// A window's title, large, with an X at the right that sets `open` false.
pub fn window_title(ui: &mut egui::Ui, title: &str, open: &mut bool) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(20.0).strong());
        // Room between the title and the X, however short the title.
        ui.add_space(24.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let close = ui.button(RichText::new("X").strong());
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
    if !crate::help::has(page, heading) {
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
        crate::help::ask(ui.ctx(), page, heading);
    }
}
