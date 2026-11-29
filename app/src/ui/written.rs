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
/// key of the control whose row is `rings` (see [`crate::menus::controls`]), as
/// that key is set now, so words never name a key the user has changed.
///
/// The words are the program's own, from `languages/en.json`. Each is read
/// once from front to back, with no nesting to grow, and egui keeps the
/// laid-out lines from one frame to the next.
/// https://spec.commonmark.org/
pub fn written(ui: &mut egui::Ui, words: &str) {
    ui.set_max_width(TIP_WIDTH);
    write(ui, words, Look::Tip, None, None, &mut |_, _, _| {});
}

/// Words written as [`written`] reads them, in the small grey of a menu
/// row's help (see [`super::setting`]).
pub fn written_small(ui: &mut egui::Ui, words: &str) {
    write(ui, words, Look::Small, None, None, &mut |_, _, _| {});
}

/// Draws a picture of a page: given the words that describe it and the
/// link to its file, as a line `![words](link)` has them.
pub type Picture<'a> = &'a mut dyn FnMut(&mut egui::Ui, &str, &str);

/// A page of the help, as [`written`] reads it with larger headings,
/// scrolled to `heading`, if one is given, as it is drawn. With `focus`,
/// the section under its heading (see [`Focus`]) is lit from behind by as
/// much as asked, from 0 to 1, as the help flashes it. A line that is all `![words](link)`,
/// Markdown's picture, is drawn by `picture`; the help knows which files
/// there are (see [`crate::menus::help::PICTURES`]).
///
/// Gives where the page's last heading was drawn, so that the help can
/// leave room under the page for it to scroll to the top.
pub fn written_at(
    ui: &mut egui::Ui,
    words: &str,
    heading: Option<&str>,
    focus: Option<(&str, f32)>,
    picture: Picture,
) -> Option<f32> {
    write(ui, words, Look::Page, heading, focus, picture)
}

/// Where a line of a page lies against the section it was opened at: the
/// section is its heading and the lines under it, up to the next heading
/// as large or larger. A ⓘ opens the help at the heading of the setting
/// it explains, as a heading of the help's outline does, and the section
/// flashes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Focus<'a> {
    /// No section was asked for: every line is drawn in full.
    Whole,
    /// Before the section, whose heading this is.
    Before(&'a str),
    /// In the section, whose heading is of this level.
    In(usize),
    /// Past the section.
    After,
}

impl<'a> Focus<'a> {
    fn new(heading: Option<&'a str>) -> Focus<'a> {
        heading.map_or(Focus::Whole, Focus::Before)
    }

    /// Steps over `line`, and whether it is drawn in full.
    fn step(&mut self, line: &str) -> bool {
        match (*self, heading(line)) {
            (Focus::Whole, _) => return true,
            (Focus::Before(wanted), Some((level, words))) if words == wanted => *self = Focus::In(level),
            (Focus::In(at), Some((level, _))) if level <= at => *self = Focus::After,
            _ => {},
        }
        matches!(self, Focus::In(_))
    }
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

fn write(
    ui: &mut egui::Ui,
    words: &str,
    look: Look,
    scroll_to: Option<&str>,
    focus: Option<(&str, f32)>,
    picture: Picture,
) -> Option<f32> {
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
    let mut last_heading = None;
    let mut heading = |ui: &mut egui::Ui, words: &str, step: f32| {
        let shown = ui.label(RichText::new(words).strong().size(size(step)));
        if scroll_to == Some(words) {
            shown.scroll_to_me(Some(egui::Align::TOP));
        }
        last_heading = Some(shown.rect.top());
    };
    let lit_by = focus.map(|(_, lit_by)| lit_by);
    let mut focus = Focus::new(focus.map(|(heading, _)| heading));
    // The light behind the section: a shape kept a place before its first
    // line, so that it is drawn under the words, and the section's top and
    // how far down its lines have reached.
    let mut section: Option<(egui::layers::ShapeIdx, f32, f32)> = None;
    let mut in_section = false;
    for (at, block) in paragraphs(words).into_iter().enumerate() {
        reach(ui, &mut section, in_section);
        if at > 0 {
            ui.add_space(gap);
        }
        for line in block {
            reach(ui, &mut section, in_section);
            in_section = lit_by.is_some() && focus.step(line);
            if in_section && section.is_none() {
                let top = ui.cursor().top();
                section = Some((ui.painter().add(egui::Shape::Noop), top, top));
            }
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
                },
                None => {
                    ui.add(egui::Label::new(styled(ui, line, small)).wrap());
                },
            }
        }
    }
    reach(ui, &mut section, in_section);
    if let (Some((place, top, bottom)), Some(lit_by)) = (section, lit_by) {
        let rect = egui::Rect::from_x_y_ranges(ui.max_rect().x_range(), top..=bottom).expand(4.0);
        let light = Color32::from_white_alpha((LIGHT * lit_by.clamp(0.0, 1.0)).round() as u8);
        ui.painter().set(place, egui::Shape::rect_filled(rect, 4.0, light));
    }
    last_heading
}

/// How white the light behind a flashing section is at its brightest, of
/// 255: a soft grey on the help's black, under which the words stay as
/// clear. From black to this grey, the relative luminance changes by about
/// 3%, under the 10% that the Web Content Accessibility Guidelines take as
/// a flash at all, so that it is safe for people with photosensitive
/// epilepsy however it is timed; a test checks it.
/// https://www.w3.org/TR/WCAG22/#dfn-general-flash-and-red-flash-thresholds
const LIGHT: f32 = 48.0;

/// Moves the bottom of the lit section down to what has been drawn, while
/// the lines drawn are the section's.
fn reach(ui: &egui::Ui, section: &mut Option<(egui::layers::ShapeIdx, f32, f32)>, in_section: bool) {
    if let Some((_, _, bottom)) = section.as_mut().filter(|_| in_section) {
        *bottom = ui.min_rect().bottom();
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
            },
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
            true => match crate::menus::controls::named(ui.ctx(), words) {
                Some(key) => RichText::new(format!(" {key} ")).strong().background_color(Color32::from_gray(60)),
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

    /// A page opened at a heading draws in full that heading and the lines
    /// under it, up to the next heading as large or larger, and only those;
    /// a smaller heading inside it is part of it.
    #[test]
    fn the_section_asked_for_is_its_heading_and_the_lines_under_it() {
        let page = ["# Page", "Intro", "## One", "a", "## Two", "b", "### Part", "c", "## Three", "d"];
        let full = |asked| {
            let mut focus = Focus::new(asked);
            page.iter().filter(|line| focus.step(line)).copied().collect::<Vec<_>>()
        };
        assert_eq!(full(Some("Two")), ["## Two", "b", "### Part", "c"]);
        assert_eq!(full(Some("Three")), ["## Three", "d"], "the last section runs to the end");
        assert_eq!(full(Some("Part")), ["### Part", "c"]);
        assert_eq!(full(None), page, "with none asked for, the whole page");
        assert!(full(Some("Missing")).is_empty(), "a heading the page lacks dims it all");
    }

    /// The light behind a flashing section changes the relative luminance
    /// of the help's black by less than 10% at its brightest, which the
    /// Web Content Accessibility Guidelines do not count as a flash.
    /// https://www.w3.org/TR/WCAG22/#dfn-relative-luminance
    #[test]
    fn the_flash_is_under_the_threshold_for_epilepsy() {
        // The help's black, and that black with the light over it.
        let black = crate::ui::window_frame().fill;
        let lit = black.blend(Color32::from_white_alpha(LIGHT as u8));
        let luminance = |c: Color32| {
            let linear = |v: u8| {
                let v = f64::from(v) / 255.0;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b())
        };
        let change = luminance(lit) - luminance(black);
        assert!((0.0..0.1).contains(&change), "a change of {change:.3} in relative luminance");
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
                assert!(crate::menus::controls::named(&ctx, span.words).is_some(), "{path}: {}", span.words);
            }
        }
        crate::text::each_string(|path, words| keys(words, path));
        for (name, words) in crate::menus::help::NOTES {
            keys(words, name);
        }
        let ctx = egui::Context::default();
        assert_eq!(crate::menus::controls::named(&ctx, "rings").as_deref(), Some("R"));
        assert_eq!(crate::menus::controls::named(&ctx, "no such control"), None);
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
