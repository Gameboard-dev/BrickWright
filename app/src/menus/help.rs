//! The help: guide pages written in Markdown, in folders under `app/help`,
//! shown in a window of their own. A ⓘ beside something in the panel or a
//! menu opens the window at the page and heading about it (see
//! [`crate::ui::info`]); short tooltips stay for what one line can say.
//!
//! The window is the program's other windows' black, and can be dragged
//! and resized. Down its left side is an outline, as a notes app has one:
//! the folders, the pages in them, and under the page being read, its
//! headings, which scroll the page there. The page itself scrolls on the
//! right, and a page turned to starts at its top. Opened at a heading,
//! from a ⓘ or the outline, the page scrolls there and that heading's
//! section flashes once, faintly. Under each page is room for its last
//! section to scroll to the top. The pages are the program's own, compiled
//! into it from the table [`NOTES`], and are read with the little of
//! Markdown the tooltips read ([`crate::ui::written`]).

use crate::ui;
use egui::RichText;

/// The pages, each by its path under `app/help` without `.md`, with its
/// words. Each is `include_str!` of its file, so a page listed that is not
/// there stops the build, and the test `every_page_file_is_listed` fails
/// for a file that is there and not listed.
///
/// `pages![in "fr": "Start here", ...]` lists another language's pages,
/// from `help/fr/`, for its row of [`crate::language::LANGUAGES`]: a
/// constant beside [`NOTES`] here, since each file is found from this one.
macro_rules! pages {
    (in $code:literal: $($path:literal),* $(,)?) => {
        &[$(($path, include_str!(concat!("../../help/", $code, "/", $path, ".md")))),*]
    };
    ($($path:literal),* $(,)?) => {
        &[$(($path, include_str!(concat!("../../help/", $path, ".md")))),*]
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

/// The pictures, each by its path from the top of the repository, with its
/// bytes. They are the docs' own pictures, so that each is kept once and
/// compressed once (CONTRIBUTING.md says how), and a page links one as it
/// would on GitHub, as `![A cone](../../../docs/images/cone.png)` from
/// `app/help/Forms/Cone.md`.
macro_rules! pictures {
    ($($path:literal),* $(,)?) => {
        &[$(($path, include_bytes!(concat!("../../../", $path)))),*]
    };
}

/// Every picture a page shows. The tests check that each link of a page
/// is here, and that each picture here is shown, so none is carried in the
/// program for nothing. The web page carries them too, inside its one
/// file, which they make about 3 MB larger.
pub const PICTURES: &[(&str, &[u8])] = pictures![
    "docs/images/arch-face.png",
    "docs/images/bezier.png",
    "docs/images/cone.png",
    "docs/images/editor-rulers.png",
    "docs/images/editor.png",
    "docs/images/pyramid-even.png",
    "docs/images/ring-from-above.png",
    "docs/images/sphere.png",
    "docs/images/spline-tube.png",
    "docs/images/spline.png",
    "docs/images/torus.png",
    "docs/images/vase.png",
];

/// Where a link on a page leads, from the top of the repository: the page
/// at `path` is the file `app/help/<path>.md`, and the link is read from
/// its folder, `..` a folder up. A link that leads above the top leads
/// nowhere.
fn linked(path: &str, link: &str) -> Option<String> {
    let mut at: Vec<&str> = ["app", "help"].into_iter().chain(path.split('/')).collect();
    at.pop();
    for step in link.split('/') {
        match step {
            "." => {},
            ".." => {
                at.pop()?;
            },
            step => at.push(step),
        }
    }
    Some(at.join("/"))
}

/// A PNG file's pixels, whatever colours and depth it was saved with:
/// a compressor may save one with fewer channels or a palette, and these
/// are turned back into eight bits of red, green, blue and alpha.
/// https://docs.rs/png/latest/png/struct.Transformations.html
fn pixels(png: &[u8]) -> Option<egui::ColorImage> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut buffer = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buffer).ok()?;
    let bytes = &buffer[..info.buffer_size()];
    let size = [info.width as usize, info.height as usize];
    let gray = |v: u8, a: u8| egui::Color32::from_rgba_unmultiplied(v, v, v, a);
    let colours: Vec<egui::Color32> = match info.color_type {
        png::ColorType::Rgba => {
            return Some(egui::ColorImage::from_rgba_unmultiplied(size, bytes));
        },
        png::ColorType::Rgb => return Some(egui::ColorImage::from_rgb(size, bytes)),
        png::ColorType::GrayscaleAlpha => bytes.as_chunks::<2>().0.iter().map(|&[v, a]| gray(v, a)).collect(),
        png::ColorType::Grayscale => bytes.iter().map(|&v| gray(v, 255)).collect(),
        png::ColorType::Indexed => return None,
    };
    Some(egui::ColorImage::new(size, colours))
}

/// The words of the page at `path`, as `Forms/Arch`, in the language
/// chosen, or in English where it has no such page.
pub fn page(path: &str) -> Option<&'static str> {
    crate::language::chosen().page(path).or_else(|| crate::language::english().page(path))
}

/// The headings of a page at each level, `#`, `##` and `###` alike, in
/// order.
pub(crate) fn headings(words: &str) -> impl Iterator<Item = (usize, &str)> {
    words.lines().map(str::trim).filter_map(crate::ui::heading)
}

/// Whether there is a page at `path`, and on it the heading, if one is
/// asked for: where a ⓘ may point. A ⓘ names a heading as English writes
/// it, whatever language is chosen (see [`shown_heading`]).
pub fn has(path: &str, heading: Option<&str>) -> bool {
    let found = |words| heading.is_none_or(|h| headings(words).any(|(_, x)| x == h));
    crate::language::english().page(path).is_some_and(found)
}

/// The heading of the page at `path` as it is shown, for `heading` as
/// English writes it: the one in the same place, since a translated page
/// keeps English's headings in number, level and order (a test checks).
fn shown_heading(path: &str, heading: &str) -> Option<String> {
    let english = crate::language::english().page(path)?;
    let place = headings(english).position(|(_, words)| words == heading)?;
    headings(page(path)?).nth(place).map(|(_, words)| words.to_string())
}

/// A page's title, its first heading, as the outline shows it, or its
/// file's name for a page with none.
fn title(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    page(path)
        .and_then(|words| headings(words).next())
        .map_or(name.to_string(), |(_, title)| title.to_string())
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
    /// The heading whose section flashes as the page is opened at it (see
    /// [`flash`]), with when it was first drawn so. Scrolling the page or
    /// turning to another ends it at once.
    focus: Option<(String, Option<f64>)>,
    /// Where the page was drawn last frame, to know whether the wheel
    /// scrolls it.
    page_rect: Option<egui::Rect>,
    /// Whether the page is to be shown from its top, as a page newly
    /// turned to is: the page's scroll is the window's, kept from page
    /// to page unless reset.
    to_top: bool,
    /// The pictures shown so far, by their path, each read from its file
    /// once, as it is first shown, and kept on the card from then on.
    textures: std::collections::HashMap<&'static str, egui::TextureHandle>,
    /// Where the window was last drawn, for the tests.
    #[cfg(test)]
    rect: Option<egui::Rect>,
    /// How far down the page was scrolled when last drawn, for the tests.
    #[cfg(test)]
    scrolled: f32,
}

impl Help {
    /// Lets go of the pictures, which were on a card that was lost: each
    /// is read again as it is next shown.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn forget_pictures(&mut self) {
        self.textures.clear();
    }

    /// Opens the window at a page, and at one of its headings.
    pub fn open_at(&mut self, path: &str, heading: Option<&str>) {
        (self.open, self.page, self.to_top) = (true, path.to_string(), true);
        let heading = heading.and_then(|heading| shown_heading(path, heading));
        self.focus = heading.clone().map(|heading| (heading, None));
        self.scroll_to = heading;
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
        // The wheel turned over the page ends the section's standing out.
        let scrolled = ctx.input(|input| {
            let over = input.pointer.hover_pos().zip(self.page_rect).is_some_and(|(at, page)| page.contains(at));
            over && input.raw.events.iter().any(|event| matches!(event, egui::Event::MouseWheel { .. }))
        });
        if scrolled {
            self.focus = None;
        }
        // How brightly the section is lit while it flashes, with a frame
        // asked for each step of it.
        let now = ctx.input(|input| input.time);
        let focus = self.focus.as_mut().and_then(|(heading, since)| {
            flash(now - *since.get_or_insert(now)).map(|lit_by| (heading.clone(), lit_by))
        });
        match focus {
            Some(_) => ctx.request_repaint(),
            None => self.focus = None,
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
        let _shown = window.show(ctx, |ui| {
            ui::on_dark(ui);
            ui::window_title(ui, &crate::text::panel("help_title"), &mut open);
            let height = ui.available_height();
            // The page takes what the outline and the line between leave.
            let page_width = (ui.available_width() - OUTLINE - 24.0).max(200.0);
            ui.horizontal_top(|ui| {
                egui::ScrollArea::vertical().id_salt("help outline").max_width(OUTLINE).max_height(height).show(
                    ui,
                    |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(OUTLINE);
                            self.outline(ui, "");
                        });
                    },
                );
                ui.separator();
                let mut area =
                    egui::ScrollArea::vertical().id_salt("help page").max_width(page_width).max_height(height);
                if std::mem::take(&mut self.to_top) {
                    area = area.vertical_scroll_offset(0.0);
                }
                let shown = area.show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(page_width);
                        let words = page(&self.page).unwrap_or_default();
                        let (path, textures) = (&self.page, &mut self.textures);
                        let mut picture = |ui: &mut egui::Ui, words: &str, link: &str| {
                            show_picture(ui, textures, path, words, link);
                        };
                        let heading = self.scroll_to.take();
                        let focus = focus.as_ref().map(|(heading, lit_by)| (heading.as_str(), *lit_by));
                        let last = ui::written_at(ui, words, heading.as_deref(), focus, &mut picture);
                        // Room under the page for its last section to
                        // scroll up to the top, as any other can.
                        if let Some(last) = last {
                            let below = ui.min_rect().bottom() - last;
                            ui.add_space((height - below).max(0.0));
                        }
                    })
                    .response
                    .rect
                    .top()
                });
                self.page_rect = Some(shown.inner_rect);
                #[cfg(test)]
                {
                    // The page's top, drawn above the area by as much as
                    // it is scrolled.
                    self.scrolled = shown.inner_rect.top() - shown.inner;
                }
            });
        });
        #[cfg(test)]
        if let Some(shown) = _shown {
            self.rect = Some(shown.response.rect);
        }
        self.open = open;
    }

    /// Shows the page at `path` from its top, as its name in the outline
    /// does when clicked.
    fn turn_to(&mut self, path: String) {
        (self.page, self.scroll_to, self.focus, self.to_top) = (path, None, None, true);
    }

    /// Scrolls the page to one of its headings and flashes its section, as
    /// a ⓘ does, as the heading in the outline does when clicked.
    fn go_to(&mut self, heading: String) {
        (self.scroll_to, self.focus) = (Some(heading.clone()), Some((heading, None)));
    }

    /// The folders and pages under `folder` ("" for all), folders first,
    /// and under the page being read, its headings.
    fn outline(&mut self, ui: &mut egui::Ui, folder: &str) {
        let inside: Vec<&str> = NOTES.iter().filter_map(|(name, _)| name.strip_prefix(folder)).collect();
        let mut folders: Vec<&str> = inside.iter().filter_map(|rest| rest.split_once('/')).map(|(f, _)| f).collect();
        folders.dedup();
        for sub in folders {
            let path = format!("{folder}{sub}/");
            let reading = self.page.starts_with(&path);
            egui::CollapsingHeader::new(RichText::new(crate::text::help_folder(sub)).strong())
                .id_salt(&path)
                .default_open(folder.is_empty() || reading)
                .show(ui, |ui| self.outline(ui, &path));
        }
        for name in inside.iter().filter(|rest| !rest.contains('/')) {
            let path = format!("{folder}{name}");
            let reading = self.page == path;
            if ui.add(egui::Button::selectable(reading, title(&path)).wrap()).clicked() {
                self.turn_to(path);
            }
            if reading {
                let words = page(&self.page).unwrap_or_default();
                // The page's sections: its `##` headings.
                let sections = headings(words).filter(|(level, _)| *level == 2);
                let marks: Vec<String> = sections.map(|(_, words)| words.to_string()).collect();
                // Each wraps within the outline: a heading wider than it
                // would widen the window, and the page with it, frame
                // after frame, out to the edge of the editor.
                for heading in marks {
                    ui.horizontal_top(|ui| {
                        ui.add_space(14.0);
                        let mark = egui::Button::selectable(false, ui::small(&heading)).wrap();
                        if ui.add(mark).clicked() {
                            self.go_to(heading);
                        }
                    });
                }
            }
        }
    }
}

/// How long a section waits before it flashes, in seconds: long enough
/// for the page to scroll there.
const HOLD: f64 = 0.35;
/// How long the flash takes, in seconds: one slow rise and fall. A section
/// flashes once, well under the three flashes in any second that the Web
/// Content Accessibility Guidelines allow, and so faintly that it is not
/// counted as one (see `LIGHT` in `ui/written.rs`); twice was found
/// tiresome.
/// https://www.w3.org/TR/WCAG22/#three-flashes-or-below-threshold
const PULSE: f64 = 0.5;

/// How brightly a section is lit `elapsed` seconds after its page was
/// opened at it, from 0 to 1: nothing for [`HOLD`], then one smooth rise
/// and fall over [`PULSE`], and `None` once it is done.
fn flash(elapsed: f64) -> Option<f32> {
    match elapsed - HOLD {
        t if t >= PULSE => None,
        t if t < 0.0 => Some(0.0),
        t => Some((std::f64::consts::PI * t / PULSE).sin().powi(2) as f32),
    }
}

/// Draws the picture a page at `path` links, as wide as the page at the
/// most, with the words that describe it for a screen reader. A link to no
/// picture of [`PICTURES`] draws its words instead, though the tests see
/// that none does.
fn show_picture(
    ui: &mut egui::Ui,
    textures: &mut std::collections::HashMap<&'static str, egui::TextureHandle>,
    path: &str,
    words: &str,
    link: &str,
) {
    let found =
        linked(path, link)
            .and_then(|file| PICTURES.iter().find(|(name, _)| *name == file))
            .and_then(|&(name, png)| match textures.get(name) {
                Some(texture) => Some(texture.clone()),
                None => {
                    let texture = ui.ctx().load_texture(name, pixels(png)?, Default::default());
                    textures.insert(name, texture.clone());
                    Some(texture)
                },
            });
    match found {
        Some(texture) => {
            let picture = egui::Image::new(&texture)
                .fit_to_original_size(1.0)
                .max_width(ui.available_width())
                .corner_radius(4.0)
                .alt_text(words);
            ui.add(picture);
        },
        None => {
            ui.label(ui::small(words).italics());
        },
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
            for (_, heading) in headings(words) {
                assert!(has(name, Some(heading)), "{name}: {heading}");
            }
        }
        assert!(!has("No/Such page", None));
    }

    /// Every picture a page links is one of [`PICTURES`], and every one of
    /// them is linked by a page and reads as a picture.
    #[test]
    fn every_picture_is_found_shown_and_read() {
        let mut shown = std::collections::HashSet::new();
        for (name, words) in NOTES {
            for line in words.lines().map(str::trim).filter(|line| line.starts_with("![")) {
                let link = line.rsplit_once("](").unwrap().1.trim_end_matches(')');
                let file = linked(name, link).unwrap();
                assert!(PICTURES.iter().any(|(p, _)| *p == file), "{name}: {link} is not in PICTURES");
                shown.insert(file);
            }
        }
        for (file, png) in PICTURES {
            assert!(shown.contains(*file), "{file} is shown on no page");
            let picture = pixels(png).unwrap_or_else(|| panic!("{file} does not read"));
            assert!(picture.size[0] > 0 && picture.size[1] > 0, "{file}");
        }
        assert_eq!(linked("Forms/Cone", "../../../docs/images/cone.png").unwrap(), "docs/images/cone.png");
        assert_eq!(linked("Start here", "../../docs/x.png").unwrap(), "docs/x.png");
        assert_eq!(linked("Start here", "../../../x.png"), None);
    }

    /// The window keeps the width it opened at whichever page is read: no
    /// page pushes it out to the edge of the editor's window.
    #[test]
    fn every_page_keeps_the_window_its_width() {
        let ctx = egui::Context::default();
        let view = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0));
        let mut help = Help::default();
        let width = |help: &mut Help| {
            for _ in 0..4 {
                let input = egui::RawInput { screen_rect: Some(view), ..Default::default() };
                let mut output = ctx.run_ui(input, |ui| help.show(ui.ctx()));
                // Nothing is drawn, so the fonts' textures are not sent.
                output.textures_delta.clear();
            }
            help.rect.unwrap().width()
        };
        help.open_at("Start here", None);
        let first = width(&mut help);
        for (name, _) in NOTES {
            help.open_at(name, None);
            let now = width(&mut help);
            assert!((now - first).abs() < 1.0, "{name}: {first} wide, then {now}");
        }
    }

    /// A page turned to in the outline is shown from its top, wherever the
    /// page before was scrolled, with nothing dimmed; a heading in the
    /// outline, or a ⓘ, shows the page scrolled to that heading, even the
    /// last, with its section standing out.
    #[test]
    fn a_page_opens_at_its_top_and_a_heading_at_the_heading() {
        let ctx = egui::Context::default();
        let view = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0));
        let mut help = Help::default();
        // egui scrolls to a heading over a moment: each frame is a second
        // after the last, so that the scroll ends within the four.
        let mut time = 0.0;
        let mut scrolled = |help: &mut Help| {
            for _ in 0..4 {
                time += 1.0;
                let input = egui::RawInput { screen_rect: Some(view), time: Some(time), ..Default::default() };
                let mut output = ctx.run_ui(input, |ui| help.show(ui.ctx()));
                output.textures_delta.clear();
            }
            help.scrolled
        };
        // A ⓘ at the last section of a long page.
        help.open_at("Editor/Grids", Some("New forms go on"));
        let last = scrolled(&mut help);
        assert!(last > 100.0, "the ⓘ scrolls to its heading: {last}");
        help.turn_to("Forms/Circle".into());
        assert_eq!(scrolled(&mut help), 0.0, "another page starts at its top");
        let heading = headings(page("Forms/Circle").unwrap()).filter(|(level, _)| *level == 2).last().unwrap().1;
        help.go_to(heading.into());
        assert_eq!(help.focus, Some((heading.to_string(), None)), "its section flashes, as a ⓘ's does");
        assert!(scrolled(&mut help) > 100.0, "a heading of the outline scrolls to it");
        assert_eq!(help.focus, None, "and is done flashing within the four seconds");
        help.go_to(heading.into());
        help.turn_to("Editor/Grids".into());
        assert_eq!(help.focus, None, "a page turned to flashes nothing");
        assert_eq!(scrolled(&mut help), 0.0, "and starts at its top");
    }

    /// A section waits for the page to scroll to it, then flashes once,
    /// smoothly from dark to lit and back, and is done.
    #[test]
    fn a_section_flashes_once_slowly_and_is_done() {
        assert_eq!(flash(0.0), Some(0.0), "dark while the page scrolls there");
        let step = 0.005;
        let lit: Vec<f32> = (0..1000).map_while(|i| flash(f64::from(i) * step)).collect();
        let peaks: Vec<usize> = (1..lit.len() - 1)
            .filter(|&i| lit[i] > lit[i - 1] && lit[i] >= lit[i + 1] && lit[i] > 0.9)
            .collect();
        assert_eq!(peaks.len(), 1, "{lit:?}");
        assert!(lit.windows(2).all(|pair| (pair[1] - pair[0]).abs() < 0.1), "smooth: {lit:?}");
        assert_eq!(flash(HOLD + PULSE), None, "and done");
    }

    /// Every list, in the help's pages, in the repository's docs and in the
    /// code's doc comments (`///` and `//!`, which are Markdown too), has a
    /// blank line before each of its items: a loose list, which GitHub, the
    /// help window and rustdoc all space. Lines in fenced code are not
    /// lists.
    #[test]
    fn every_list_is_spaced() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let pages = ["README.md", "CONTRIBUTING.md", "SECURITY.md", "ACCESSIBILITY.md", "AGENTS.md"];
        let mut files: Vec<(String, String)> = pages
            .iter()
            .map(|name| (name.to_string(), std::fs::read_to_string(root.join(name)).unwrap()))
            .collect();
        for entry in std::fs::read_dir(root.join("docs")).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "md") {
                files.push((path.display().to_string(), std::fs::read_to_string(&path).unwrap()));
            }
        }
        files.extend(NOTES.iter().map(|(name, words)| (name.to_string(), words.to_string())));
        // Each source file as its doc comments' words, line for line, with
        // every other line blank, so that line numbers stay true.
        for folder in ["app", "core", "render", "xtask"] {
            for path in crate::files_under(&root.join(folder)) {
                if path.extension().is_some_and(|e| e == "rs") {
                    let source = std::fs::read_to_string(&path).unwrap();
                    let words: Vec<&str> = source
                        .lines()
                        .map(|line| {
                            let line = line.trim_start();
                            let words = line.strip_prefix("///").or(line.strip_prefix("//!"));
                            let words = words.unwrap_or("");
                            words.strip_prefix(' ').unwrap_or(words)
                        })
                        .collect();
                    files.push((path.display().to_string(), words.join("\n")));
                }
            }
        }
        let item = |line: &str| {
            let line = line.trim_start();
            let numbered =
                line.split_once(". ").is_some_and(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
            line.starts_with("- ") || line.starts_with("* ") || numbered
        };
        for (name, words) in &files {
            let (mut fenced, mut before) = (false, "");
            for (at, line) in words.lines().enumerate() {
                if line.trim_start().starts_with("```") {
                    fenced = !fenced;
                } else if !fenced && item(line) {
                    assert!(before.trim().is_empty(), "{name}, line {}: {line}", at + 1);
                }
                before = line;
            }
        }
    }

    /// Every page file under `app/help` is in the table, so that none is
    /// written and then never shown.
    #[test]
    fn every_page_file_is_listed() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("help");
        for path in crate::files_under(&root) {
            let name = path.strip_prefix(&root).unwrap().with_extension("");
            let name = name.to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/");
            // A page under `help/<code>/` is that language's; any other,
            // English's.
            let others = crate::language::LANGUAGES.iter().skip(1);
            let (language, page) = others
                .filter_map(|language| Some((language, name.strip_prefix(&format!("{}/", language.code))?)))
                .next()
                .unwrap_or((crate::language::english(), name.as_str()));
            assert!(language.page(page).is_some(), "{name} is not listed in {}'s pages", language.code);
        }
    }
}
