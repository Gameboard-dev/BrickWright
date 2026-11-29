//! The help: guide pages written in Markdown, in folders under `app/help`,
//! shown in a window of their own. A ⓘ beside something in the panel or a
//! menu opens the window at the page and heading about it (see
//! [`crate::ui::info`]); short tooltips stay for what one line can say.
//!
//! The window is the program's other windows' black, and can be dragged
//! and resized. Down its left side is an outline, as a notes app has one:
//! the folders, the pages in them, and under the page being read, its
//! headings, which scroll the page there. The page itself scrolls on the
//! right. The pages are the program's own, compiled into it from the table
//! [`NOTES`], and are read with the little of Markdown the tooltips read
//! ([`crate::ui::written`]).

use crate::ui;
use egui::RichText;

/// The pages, each by its path under `app/help` without `.md`, with its
/// words. Each is `include_str!` of its file, so a page listed that is not
/// there stops the build, and the test `every_page_file_is_listed` fails
/// for a file that is there and not listed.
macro_rules! pages {
    ($($path:literal),* $(,)?) => {
        &[$(($path, include_str!(concat!("../help/", $path, ".md")))),*]
    };
}

/// Every page of the help, in the order the outline shows them within a
/// folder.
pub const NOTES: &[(&str, &str)] = pages![
    "Editor/Colour and material",
    "Editor/Grids",
    "Editor/To Brickadia",
    "Forms/Arch",
    "Forms/Bézier Path",
    "Forms/Circle",
    "Forms/Cone",
    "Forms/Cube",
    "Forms/Pyramid",
    "Forms/Revolve",
    "Forms/Sphere",
    "Forms/Spline",
    "Forms/Torus",
    "Menus/Controls",
    "Menus/Graphics",
    "Settings/Cross-Section",
    "Start here",
    "Tools/Box Cut",
    "Tools/Multi-select",
    "Tools/Ruler",
];

/// The words of the page at `path`, as `Forms/Arch`.
pub fn page(path: &str) -> Option<&'static str> {
    NOTES.iter().find(|(name, _)| *name == path).map(|(_, words)| *words)
}

/// The headings of a page, `#`, `##` and `###` alike, in order.
fn headings(words: &str) -> impl Iterator<Item = &str> {
    words.lines().map(str::trim).filter_map(heading)
}

/// A line's heading, where it is one: `#` marks, a space, then the words.
fn heading(line: &str) -> Option<&str> {
    line.trim_start_matches('#').strip_prefix(' ').filter(|_| line.starts_with('#'))
}

/// Whether there is a page at `path`, and on it the heading, if one is
/// asked for: where a ⓘ may point.
pub fn has(path: &str, heading: Option<&str>) -> bool {
    page(path).is_some_and(|words| heading.is_none_or(|h| headings(words).any(|x| x == h)))
}

/// Asks for the help to open at a page, and at one of its headings, from
/// anywhere the editor draws: the window takes the request when it is next
/// shown (see [`Help::show`]).
pub fn ask(ctx: &egui::Context, path: &str, heading: Option<&str>) {
    let asked = (path.to_string(), heading.map(str::to_string));
    ctx.data_mut(|data| data.insert_temp(asked_id(), asked));
}

/// The window's size as it first opens, in points: room for a page of
/// words beside the outline.
const SIZE: egui::Vec2 = egui::vec2(760.0, 520.0);

/// How wide the outline is, in points.
const OUTLINE: f32 = 190.0;

fn asked_id() -> egui::Id {
    egui::Id::unique("help asked")
}

/// The help window: whether it is open, the page shown, and the heading
/// to scroll to once.
#[derive(Default)]
pub struct Help {
    pub open: bool,
    page: String,
    scroll_to: Option<String>,
}

impl Help {
    /// Opens the window at a page, and at one of its headings.
    pub fn open_at(&mut self, path: &str, heading: Option<&str>) {
        (self.open, self.page, self.scroll_to) =
            (true, path.to_string(), heading.map(str::to_string));
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        let asked = ctx.data_mut(|data| data.remove_temp::<(String, Option<String>)>(asked_id()));
        if let Some((path, heading)) = asked {
            self.open_at(&path, heading.as_deref());
        }
        if !self.open {
            return;
        }
        if page(&self.page).is_none() {
            self.page = NOTES.first().map_or(String::new(), |(name, _)| name.to_string());
        }
        let mut open = true;
        let window = egui::Window::new("help")
            .title_bar(false)
            .collapsible(false)
            .resizable(true)
            .fade_in(false)
            .fade_out(false)
            // Opened in the middle of the view; from there, wherever it is
            // dragged.
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .default_size([SIZE.x, SIZE.y])
            .min_size([420.0, 260.0])
            .frame(ui::window_frame());
        window.show(ctx, |ui| {
            ui::on_dark(ui);
            ui::window_title(ui, &crate::text::panel("help_title"), &mut open);
            let height = ui.available_height();
            // The page takes what the outline and the line between leave.
            let page_width = (ui.available_width() - OUTLINE - 24.0).max(200.0);
            ui.horizontal_top(|ui| {
                egui::ScrollArea::vertical()
                    .id_salt("help outline")
                    .max_width(OUTLINE)
                    .max_height(height)
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(OUTLINE);
                            self.outline(ui, "");
                        });
                    });
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("help page")
                    .max_width(page_width)
                    .max_height(height)
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(page_width);
                            let words = page(&self.page).unwrap_or_default();
                            ui::written_at(ui, words, self.scroll_to.take().as_deref());
                        });
                    });
            });
        });
        self.open = open;
    }

    /// The folders and pages under `folder` ("" for all), folders first,
    /// and under the page being read, its headings.
    fn outline(&mut self, ui: &mut egui::Ui, folder: &str) {
        let inside: Vec<&str> =
            NOTES.iter().filter_map(|(name, _)| name.strip_prefix(folder)).collect();
        let mut folders: Vec<&str> =
            inside.iter().filter_map(|rest| rest.split_once('/')).map(|(f, _)| f).collect();
        folders.dedup();
        for sub in folders {
            let path = format!("{folder}{sub}/");
            let reading = self.page.starts_with(&path);
            egui::CollapsingHeader::new(RichText::new(sub).strong())
                .id_salt(&path)
                .default_open(folder.is_empty() || reading)
                .show(ui, |ui| self.outline(ui, &path));
        }
        for name in inside.iter().filter(|rest| !rest.contains('/')) {
            let path = format!("{folder}{name}");
            let reading = self.page == path;
            if ui.selectable_label(reading, *name).clicked() {
                (self.page, self.scroll_to) = (path, None);
            }
            if reading {
                let words = page(&self.page).unwrap_or_default();
                // The page's sections: its `##` headings.
                let marks: Vec<String> = words
                    .lines()
                    .filter_map(|line| line.trim().strip_prefix("## "))
                    .map(str::to_string)
                    .collect();
                for heading in marks {
                    ui.horizontal(|ui| {
                        ui.add_space(14.0);
                        if ui.selectable_label(false, ui::small(&heading)).clicked() {
                            self.scroll_to = Some(heading);
                        }
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every page has a title, its first line a heading; every name can be
    /// found again; and every heading a ⓘ can point to is found.
    #[test]
    fn every_page_has_a_title_and_is_found() {
        assert!(!NOTES.is_empty(), "the help has pages");
        for (name, words) in NOTES {
            assert!(words.trim_start().starts_with("# "), "{name} starts with its title");
            assert!(has(name, None), "{name}");
            for heading in headings(words) {
                assert!(has(name, Some(heading)), "{name}: {heading}");
            }
        }
        assert!(!has("No/Such page", None));
    }

    /// Every page file under `app/help` is in the table, so that none is
    /// written and then never shown.
    #[test]
    fn every_page_file_is_listed() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("help");
        let mut folders = vec![root.clone()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                    continue;
                }
                let name = path.strip_prefix(&root).unwrap().with_extension("");
                let name = name.to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/");
                assert!(NOTES.iter().any(|(listed, _)| *listed == name), "{name} is not in NOTES");
            }
        }
    }
}
