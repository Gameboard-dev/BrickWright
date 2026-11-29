//! Words written with the little of Markdown the program's own words use:
//! tooltips, the help under a menu's rows, and the pages of the help.

use super::{quiet, SMALL};
use egui::{Color32, RichText};

/// How wide a tooltip is at the most, in points.
const TIP_WIDTH: f32 = 380.0;

/// Room between one paragraph of a tooltip and the next, in points.
const TIP_GAP: f32 = 7.0;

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
/// row's help (see [`super::setting`]).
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
            // `#` is the largest, `###` the smallest drawn larger than the
            // words; past that a line is words.
            let step = match self::heading(line) {
                Some((1, words)) => Some((words, 2.0)),
                Some((2, words)) => Some((words, 1.0)),
                Some((3, words)) => Some((words, 0.5)),
                _ => None,
            };
            if let Some((words, step)) = step {
                heading(ui, words, step);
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

/// A line's heading, where it is one, and its level: one `#` mark or more
/// for the level, a space, then the words.
pub fn heading(line: &str) -> Option<(usize, &str)> {
    let words = line.trim_start_matches('#');
    let level = line.len() - words.len();
    words.strip_prefix(' ').filter(|_| level > 0).map(|words| (level, words))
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
/// and grey as [`super::small`] is, if asked.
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
            part = quiet(part);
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
        crate::text::each_string(|path, words| keys(words, path));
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
        crate::text::each_string(|path, words| {
            for line in words.lines() {
                let strong = line.matches("**").count();
                let slanted = line.replace("**", "").matches('*').count();
                assert!(strong % 2 == 0 && slanted % 2 == 0, "{path}: {line}");
            }
        });
    }
}
