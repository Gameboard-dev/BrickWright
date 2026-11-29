//! Notices: the short messages the editor gives, shown over the foot of the
//! view, newest at the bottom. Every message goes through here: what was
//! done, why something was refused, and what the program had to give up,
//! as drawing without a graphics card. One place shows them all alike.
//!
//! A notice of what was done goes after a few seconds and one of why
//! something was refused after a few more. A warning stays until its X is
//! pressed: it says something that stays true while the program runs. The
//! same words twice in a row are one notice, shown afresh. At most
//! [`MOST`] are shown; the oldest goes first.

use egui::{Color32, RichText};

/// How many notices are shown at once.
const MOST: usize = 4;

/// How long a notice of what was done is shown, and one of why something
/// was refused, in seconds: long enough to read a line or two.
const DONE_FOR: f64 = 4.0;
const REFUSED_FOR: f64 = 8.0;

/// What kind of notice it is, which says how long it stays and its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Done,
    Refused,
    Warning,
}

#[derive(Clone, Debug, PartialEq)]
struct Notice {
    kind: Kind,
    words: String,
    /// When it was given, in egui's seconds; none until it is first shown.
    since: Option<f64>,
}

#[derive(Default)]
pub struct Notices {
    shown: Vec<Notice>,
}

impl Notices {
    /// Something was done.
    pub fn done(&mut self, words: impl Into<String>) {
        self.give(Kind::Done, words.into());
    }

    /// Something could not be done, and why.
    pub fn refused(&mut self, words: impl Into<String>) {
        self.give(Kind::Refused, words.into());
    }

    /// Something the program had to give up, which stays so.
    pub fn warning(&mut self, words: impl Into<String>) {
        self.give(Kind::Warning, words.into());
    }

    /// What `result` says: the words of what was done, or why it was not.
    pub fn result(&mut self, result: Result<String, String>) {
        match result {
            Ok(words) => self.done(words),
            Err(why) => self.refused(why),
        }
    }

    fn give(&mut self, kind: Kind, words: String) {
        if words.is_empty() {
            return;
        }
        self.shown.retain(|notice| notice.words != words);
        self.shown.push(Notice { kind, words, since: None });
        if self.shown.len() > MOST {
            self.shown.remove(0);
        }
    }

    /// The words of the notices shown, oldest first: for tests and MCP.
    pub fn words(&self) -> Vec<&str> {
        self.shown.iter().map(|notice| notice.words.as_str()).collect()
    }

    /// Shows the notices over the foot of `view`, and takes away those
    /// whose time is up or whose X was pressed.
    pub fn show(&mut self, ctx: &egui::Context, view: egui::Rect) {
        let now = ctx.input(|input| input.time);
        let lasts = |kind: Kind| match kind {
            Kind::Done => Some(DONE_FOR),
            Kind::Refused => Some(REFUSED_FOR),
            Kind::Warning => None,
        };
        self.shown.retain(|notice| {
            let since = notice.since.unwrap_or(now);
            lasts(notice.kind).is_none_or(|lasts| now - since < lasts)
        });
        let mut closed = None;
        let mut bottom = view.center_bottom() - egui::vec2(0.0, 16.0);
        for (at, notice) in self.shown.iter_mut().enumerate().rev() {
            let since = *notice.since.get_or_insert(now);
            let colour = match notice.kind {
                Kind::Done => Color32::from_rgb(120, 200, 140),
                Kind::Refused => Color32::from_rgb(240, 170, 80),
                Kind::Warning => Color32::from_rgb(240, 110, 100),
            };
            let area = egui::Area::new(egui::Id::unique(("notice", at)))
                .order(egui::Order::Tooltip)
                .fade_in(false)
                .pivot(egui::Align2::CENTER_BOTTOM)
                .fixed_pos(bottom);
            let shown = area.show(ctx, |ui| {
                let frame =
                    egui::Frame::new().fill(Color32::from_black_alpha(235)).corner_radius(6);
                let framed = frame.inner_margin(egui::Margin::symmetric(10, 7)).show(ui, |ui| {
                    ui.set_max_width(560.0);
                    crate::ui::on_dark(ui);
                    ui.horizontal(|ui| {
                        // A bar of the notice's colour, as tall as a line.
                        let (bar, _) =
                            ui.allocate_exact_size(egui::vec2(4.0, 16.0), egui::Sense::hover());
                        ui.painter().rect_filled(bar, 2.0, colour);
                        // Words that cannot be selected, so that a click is the
                        // notice's own and puts it away.
                        ui.add(
                            egui::Label::new(RichText::new(&notice.words)).wrap().selectable(false),
                        );
                        if notice.kind == Kind::Warning && ui.small_button("X").clicked() {
                            closed = Some(at);
                        }
                    });
                });
                // A click anywhere on a notice puts it away.
                let click = framed.response.interact(egui::Sense::click());
                if click.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    closed = Some(at);
                }
            });
            bottom.y = shown.response.rect.top() - 6.0;
            // A notice that goes on its own is drawn again when it goes.
            if let Some(lasts) = lasts(notice.kind) {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                    lasts - (now - since),
                ));
            }
        }
        if let Some(at) = closed {
            self.shown.remove(at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_words_are_one_notice_and_only_the_newest_few_are_kept() {
        let mut notices = Notices::default();
        notices.done("Saved.");
        notices.refused("No room.");
        notices.done("Saved.");
        assert_eq!(notices.words(), ["No room.", "Saved."]);
        (0..6).for_each(|n| notices.done(format!("{n}")));
        assert_eq!(notices.words(), ["2", "3", "4", "5"]);
        notices.result(Err("Not done.".into()));
        notices.done("");
        assert_eq!(notices.words().last(), Some(&"Not done."));
    }

    /// A notice of what was done goes after its time; a warning stays.
    #[test]
    fn a_done_notice_goes_and_a_warning_stays() {
        let ctx = egui::Context::default();
        let mut notices = Notices::default();
        notices.done("Saved.");
        notices.warning("Drawing in software.");
        let view = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        for time in [0.0, 1.0, DONE_FOR + 1.0] {
            let input = egui::RawInput { time: Some(time), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| notices.show(ui.ctx(), view));
            output.textures_delta.clear();
        }
        assert_eq!(notices.words(), ["Drawing in software."]);
    }

    /// A click on a notice puts it away, whatever its kind.
    #[test]
    fn a_click_on_a_notice_puts_it_away() {
        let ctx = egui::Context::default();
        let mut notices = Notices::default();
        notices.warning("Drawing in software.");
        let view = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        // Just above the bottom middle of the view, where the notice stands,
        // and away from its X.
        let on = egui::pos2(330.0, 574.0);
        let button = |pressed| egui::Event::PointerButton {
            pos: on,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let frames =
            [vec![], vec![egui::Event::PointerMoved(on)], vec![button(true)], vec![button(false)]];
        for (n, events) in frames.into_iter().enumerate() {
            let time = Some(n as f64 * 0.1);
            let input =
                egui::RawInput { time, screen_rect: Some(view), events, ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| notices.show(ui.ctx(), view));
            output.textures_delta.clear();
        }
        assert!(notices.words().is_empty(), "{:?}", notices.words());
    }
}
