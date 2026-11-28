//! The forms: each a table of settings and the slabs they describe.
//!
//! A form is a pure function of its settings. It reads nothing else. It
//! describes its solid exactly, as slabs, and [`crate::solid::build`] makes
//! the bricks; a form the game has the very bricks for gives those. One
//! file per form.
//!
//! **A setting is written once**, as a row of its form's table (see
//! [`form!`]). The row gives its key, its kind and range, and its usual
//! value. The panel, saves, the MCP tools and the docs are all made from the
//! table, so a new setting appears in all four by adding one row. Its words
//! (label and help) are in the app's `languages/en.json`, under the same key.
//!
//! **To add a form:** write its file with a `form!` table and a `solid`
//! function, and add its name to the `forms!` list below.

pub mod arch;
pub mod bezier;
pub mod circle;
pub mod cone;
pub mod cube;
pub mod profile;
pub mod pyramid;
pub mod revolve;
pub mod sphere;
pub mod spline;

pub use arch::Arch;
pub use bezier::Bezier;
pub use circle::{Circle, Ellipse, Torus};
pub use cone::Cone;
pub use cube::Cube;
pub use pyramid::Pyramid;
pub use revolve::Revolve;
pub use sphere::Sphere;
pub use spline::Spline;

use crate::solid::{build, Solid};
use crate::Brick;
use std::cell::RefCell;

/// How many blocks can be cut out of a form.
pub const BLOCKS: usize = 8;

/// How many parts a form's size is shared into, for where a block cut out
/// of it begins and ends: a power of two, so that a half, a quarter and an
/// eighth are whole numbers of parts, and so many that a plane put at a
/// whole microbrick comes back to it for any form under 65536 across.
pub const PARTS: i64 = 1 << 16;

/// A share of a form's size, in [`PARTS`], at which a block cut out of it
/// begins or ends. The editor's slice tool sets them; the panel does not
/// show them.
pub(crate) const SHARE: Kind = Kind::Unseen { min: 0, max: PARTS };

/// The colour of a brick nobody has painted: a warm white.
pub const UNPAINTED: [u8; 4] = [214, 208, 196, 255];

/// What kind of value a setting has. Every value is kept as a whole number:
/// a choice is the place of the chosen word, a flag is 0 or 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A whole number of microbricks, from `min` to `max`.
    Whole { min: i64, max: i64 },
    /// A whole number that the panel does not show: it is set by dragging
    /// a dot on the form, and kept in saves like any other.
    Unseen { min: i64, max: i64 },
    /// A whole number the panel shows added to setting `of` of the same
    /// table, and sets by what is typed less that one: a circle's stretch
    /// along x is shown as how far it reaches along x, its radius and the
    /// stretch. It is kept, and given to MCP, as itself.
    Plus { of: usize, min: i64, max: i64 },
    /// One of a list of words.
    Choice(&'static [&'static str]),
    /// On or off.
    Flag,
}

impl Kind {
    /// The nearest value this kind allows.
    pub fn clamp(self, value: i64) -> i64 {
        match self {
            Kind::Whole { min, max } | Kind::Unseen { min, max } | Kind::Plus { min, max, .. } => {
                value.clamp(min, max)
            }
            Kind::Choice(words) => value.clamp(0, words.len() as i64 - 1),
            Kind::Flag => (value != 0) as i64,
        }
    }
}

/// One row of a form's table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setting {
    /// Its name in saves, MCP and `languages/en.json`.
    pub key: &'static str,
    pub kind: Kind,
    /// Its usual value.
    pub usual: i64,
    /// The section of the panel it is folded away in with others, if it
    /// is: a name in `languages/en.json`.
    pub section: Option<&'static str>,
}

/// A dot on a form that is dragged to change one setting: the middle of one
/// side of the form's box, moved along the axis through that side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handle {
    /// The setting it changes, as a place in the form's table.
    pub setting: usize,
    /// The axis it moves along, and whether it is on the high side.
    pub axis: usize,
    pub high: bool,
    /// How much the setting changes for each microbrick the side moves.
    pub gain: i64,
    /// Whether the opposite side stays where it is as this one moves, so
    /// that a wall laid against it stays against it. Otherwise the form
    /// stays where it stands and grows about its origin.
    pub anchored: bool,
    /// What the dot changes while Shift is held, in place of its own
    /// setting: each of these settings, by its own gain. They are the
    /// settings that together resize the form evenly, with no stretch. A
    /// dot whose own setting is not among them stretches the form, and
    /// with Shift the form's stretch is taken away as well.
    /// Where the dot is `anchored`, the form's middle is then kept where
    /// it is, so a gain of 2 moves every side as far as the dot.
    pub even: &'static [(usize, i64)],
    /// The settings that Shift first makes the same as the dot's own: a
    /// pyramid's base is made square before it grows.
    pub alike: &'static [usize],
    /// Where on its side the dot stands, if not at the middle: towards an
    /// end of the side along another axis, the high end or the low, and
    /// this many half microbricks in from it. An arch has a dot under
    /// the middle of each leg.
    pub aside: Option<(usize, bool, i64)>,
    /// How far in from its side the dot stands, along its own axis, in
    /// microbricks: a revolve's control point is on its surface, which is
    /// as far out as the box only where the revolve is widest.
    pub inset: i64,
    /// A second setting the dot changes, by moving along another axis:
    /// the setting, the axis, and whether moving towards the high end
    /// of that axis makes it more. A revolve's control point moves out
    /// and in for its distance from the axis, and up and down for its
    /// height.
    pub also: Option<(usize, usize, bool)>,
    /// The side of the box the dot stands on and clear of, if not the
    /// side it moves: an axis, and whether its high end. A spline's
    /// control point moves along x and y, and its dot stands on the
    /// band's top.
    pub stands: Option<(usize, bool)>,
    /// The setting of another dot of the form that a thin line joins this
    /// one to: a spline's control point to the one before it, and a
    /// path's handle to its anchor.
    pub tied: Option<usize>,
    /// Whether the dot is shown only while the dot it is tied to is the
    /// one chosen, or it is itself: a path's handles are shown for one
    /// anchor at a time, the one being worked on.
    pub folded: bool,
    /// Whether Shift changes the `even` settings in proportion, and not
    /// each by its gain: each is made as many times what it was as the
    /// dot's own setting is, or where that is nothing, its second
    /// setting, or with no second the first of the `even` settings. A revolve's control points all move out from the axis and
    /// up from the ground together so, and it keeps its outline.
    pub scaled: bool,
    /// A setting the wheel changes while the dot is the one chosen, and
    /// by how much for each notch: a spline's control point draws the
    /// curve towards itself by its pull.
    pub wheel: Option<(usize, i64)>,
    /// Whether the dot sets a size of the whole form, where the form's
    /// other dots are control points: it is drawn in another colour, to
    /// be told from them.
    pub sizing: bool,
}

impl Handle {
    /// A dot at the middle of a side, for one setting.
    pub const fn new(setting: usize, axis: usize, high: bool) -> Handle {
        Handle {
            setting,
            axis,
            high,
            gain: 1,
            anchored: true,
            even: &[],
            alike: &[],
            aside: None,
            inset: 0,
            also: None,
            stands: None,
            wheel: None,
            tied: None,
            folded: false,
            scaled: false,
            sizing: false,
        }
    }
}

impl Handle {
    /// A dot at a place of a flat form's plane, at the height of the
    /// form's top, that moves both ways: along x by `setting`, and along
    /// y by the setting after it. `low` and `high` are the corners of the
    /// form's box, which a dot's place is told from.
    pub fn over(setting: usize, at: [i64; 2], low: [i32; 3], high: [i32; 3]) -> Handle {
        Handle {
            anchored: false,
            inset: high[0] as i64 - at[0],
            aside: Some((1, false, 2 * (at[1] - low[1] as i64))),
            also: Some((setting + 1, 1, true)),
            stands: Some((2, true)),
            ..Handle::new(setting, 0, true)
        }
    }
}

impl Form {
    /// Whether the form can be built as it is set, where settling it
    /// cannot tell: a spline that comes back close beside itself cannot.
    /// A change that leaves a form so is passed over.
    pub fn builds(&self) -> bool {
        match self {
            Form::Spline(spline) => spline.builds(),
            Form::Bezier(path) => path.builds(),
            _ => true,
        }
    }
}

/// Declares a form: its struct, with one whole-number field per setting, and
/// its table. Each row is `field: kind => usual value`. A setting that
/// does something only as the others are set adds `; if` and when that
/// is, from the form: `thickness: SIZE => 4; if |form| form.hollow != 0`.
/// A setting the panel folds away with others adds `; in` and the name
/// of their section: `cut_1_x_from: SHARE => 0; in "cut"`. With `cut`
/// after the form's key, the table ends with the blocks that are cut out
/// of it, and with `cut flat 2` the form says its depth runs along z.
macro_rules! form {
    // When a setting is used: always, unless its row says when.
    (@used) => { |_| true };
    (@used $used:expr) => { $used };
    // The axis a form's depth runs along: none, unless the form says.
    (@depth) => { None };
    (@depth $depth:literal) => { Some($depth) };
    // The section a setting is folded away in: none, unless its row says.
    (@section) => { None };
    (@section $section:literal) => { Some($section) };
    // A form that can be cut: its table ends with the blocks that are cut
    // out of it (see `crate::solid::Block`), each a share of its size to
    // begin at and one to end at, along x, y and z. The panel lists them
    // under Cut.
    (
        $(#[$doc:meta])*
        $name:ident, $key:literal, cut $(flat $depth:literal)? { $($rows:tt)* }
    ) => {
        $crate::form::form! {
            $(#[$doc])*
            $name, $key {
                $($rows)*
                cut_1_x_from: $crate::form::SHARE => 0; in "cut",
                cut_1_x_to: $crate::form::SHARE => 0; in "cut",
                cut_1_y_from: $crate::form::SHARE => 0; in "cut",
                cut_1_y_to: $crate::form::SHARE => 0; in "cut",
                cut_1_z_from: $crate::form::SHARE => 0; in "cut",
                cut_1_z_to: $crate::form::SHARE => 0; in "cut",
                cut_2_x_from: $crate::form::SHARE => 0; in "cut",
                cut_2_x_to: $crate::form::SHARE => 0; in "cut",
                cut_2_y_from: $crate::form::SHARE => 0; in "cut",
                cut_2_y_to: $crate::form::SHARE => 0; in "cut",
                cut_2_z_from: $crate::form::SHARE => 0; in "cut",
                cut_2_z_to: $crate::form::SHARE => 0; in "cut",
                cut_3_x_from: $crate::form::SHARE => 0; in "cut",
                cut_3_x_to: $crate::form::SHARE => 0; in "cut",
                cut_3_y_from: $crate::form::SHARE => 0; in "cut",
                cut_3_y_to: $crate::form::SHARE => 0; in "cut",
                cut_3_z_from: $crate::form::SHARE => 0; in "cut",
                cut_3_z_to: $crate::form::SHARE => 0; in "cut",
                cut_4_x_from: $crate::form::SHARE => 0; in "cut",
                cut_4_x_to: $crate::form::SHARE => 0; in "cut",
                cut_4_y_from: $crate::form::SHARE => 0; in "cut",
                cut_4_y_to: $crate::form::SHARE => 0; in "cut",
                cut_4_z_from: $crate::form::SHARE => 0; in "cut",
                cut_4_z_to: $crate::form::SHARE => 0; in "cut",
                cut_5_x_from: $crate::form::SHARE => 0; in "cut",
                cut_5_x_to: $crate::form::SHARE => 0; in "cut",
                cut_5_y_from: $crate::form::SHARE => 0; in "cut",
                cut_5_y_to: $crate::form::SHARE => 0; in "cut",
                cut_5_z_from: $crate::form::SHARE => 0; in "cut",
                cut_5_z_to: $crate::form::SHARE => 0; in "cut",
                cut_6_x_from: $crate::form::SHARE => 0; in "cut",
                cut_6_x_to: $crate::form::SHARE => 0; in "cut",
                cut_6_y_from: $crate::form::SHARE => 0; in "cut",
                cut_6_y_to: $crate::form::SHARE => 0; in "cut",
                cut_6_z_from: $crate::form::SHARE => 0; in "cut",
                cut_6_z_to: $crate::form::SHARE => 0; in "cut",
                cut_7_x_from: $crate::form::SHARE => 0; in "cut",
                cut_7_x_to: $crate::form::SHARE => 0; in "cut",
                cut_7_y_from: $crate::form::SHARE => 0; in "cut",
                cut_7_y_to: $crate::form::SHARE => 0; in "cut",
                cut_7_z_from: $crate::form::SHARE => 0; in "cut",
                cut_7_z_to: $crate::form::SHARE => 0; in "cut",
                cut_8_x_from: $crate::form::SHARE => 0; in "cut",
                cut_8_x_to: $crate::form::SHARE => 0; in "cut",
                cut_8_y_from: $crate::form::SHARE => 0; in "cut",
                cut_8_y_to: $crate::form::SHARE => 0; in "cut",
                cut_8_z_from: $crate::form::SHARE => 0; in "cut",
                cut_8_z_to: $crate::form::SHARE => 0; in "cut",
            }
        }

        impl $name {
            /// The axis its depth runs along, if it is a flat outline
            /// with a depth: a block is not set along that axis, since
            /// the depth is a setting of its own.
            pub const DEPTH: Option<usize> = $crate::form::form!(@depth $($depth)?);

            /// The place of the first block's first share in the table.
            const CUTS: usize = Self::SETTINGS.len() - 6 * $crate::form::BLOCKS;

            /// The blocks cut out of it.
            fn blocks(&self) -> [$crate::solid::Block; $crate::form::BLOCKS] {
                std::array::from_fn(|block| {
                    let at = Self::CUTS + 6 * block;
                    std::array::from_fn(|axis| [0, 1].map(|end| self.get(at + 2 * axis + end)))
                })
            }

            /// Holds each block to ending no sooner than it begins. A block
            /// that is the whole form would leave nothing: it is taken
            /// away, as one that cuts nothing.
            fn hold_cuts(&mut self) {
                for at in (Self::CUTS..Self::SETTINGS.len()).step_by(2) {
                    self.set(at + 1, self.get(at + 1).max(self.get(at)));
                }
                for at in (Self::CUTS..Self::SETTINGS.len()).step_by(6) {
                    let whole = (0..3).all(|a| {
                        [self.get(at + 2 * a), self.get(at + 2 * a + 1)] == [0, $crate::form::PARTS]
                    });
                    (at..at + 6).filter(|_| whole).for_each(|row| self.set(row, 0));
                }
            }
        }
    };
    (
        $(#[$doc:meta])*
        $name:ident, $key:literal {
            $(
                $(#[$field_doc:meta])*
                $field:ident: $kind:expr => $usual:expr $(; if $used:expr)? $(; in $section:literal)?
            ),* $(,)?
        }
    ) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct $name {
            $( $(#[$field_doc])* pub $field: i64 ),*
        }

        impl $name {
            /// The form's name in saves, MCP and `languages/en.json`.
            pub const KEY: &'static str = $key;
            pub const SETTINGS: &'static [$crate::form::Setting] = &[
                $( $crate::form::Setting {
                    key: stringify!($field),
                    kind: $kind,
                    usual: $usual,
                    section: $crate::form::form!(@section $($section)?),
                } ),*
            ];

            /// The value of setting `i` of the table.
            pub fn get(&self, i: usize) -> i64 {
                [ $( self.$field ),* ][i]
            }

            /// Whether setting `i` does anything as the others are set.
            /// The panel leaves out one that does not.
            pub fn uses(&self, i: usize) -> bool {
                let uses: &[fn(&Self) -> bool] =
                    &[ $( $crate::form::form!(@used $($used)?) ),* ];
                uses[i](self)
            }

            /// Sets setting `i`, to the nearest value its kind allows.
            pub fn set(&mut self, i: usize, value: i64) {
                let fields = [ $( &mut self.$field ),* ];
                *fields[i] = Self::SETTINGS[i].kind.clamp(value);
            }
        }

        impl Default for $name {
            fn default() -> $name {
                $name { $( $field: $usual ),* }
            }
        }
    };
}
pub(crate) use form;

/// Declares the list of forms: the `Form` enum and everything that is the
/// same for each of them.
macro_rules! forms {
    ($($name:ident),* $(,)?) => {
        /// Any form.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Form {
            $( $name($name) ),*
        }

        impl Form {
            /// The key of every form, in the order the panel lists them.
            pub const KEYS: &'static [&'static str] = &[ $( $name::KEY ),* ];

            /// A form with its usual settings, by key.
            pub fn new(key: &str) -> Option<Form> {
                match key {
                    $( $name::KEY => Some(Form::$name($name::default())), )*
                    _ => None,
                }
            }

            pub fn key(&self) -> &'static str {
                match self { $( Form::$name(_) => $name::KEY ),* }
            }

            pub fn settings(&self) -> &'static [Setting] {
                match self { $( Form::$name(_) => $name::SETTINGS ),* }
            }

            pub fn get(&self, i: usize) -> i64 {
                match self { $( Form::$name(form) => form.get(i) ),* }
            }

            pub fn set(&mut self, i: usize, value: i64) {
                match self { $( Form::$name(form) => form.set(i, value) ),* }
            }

            /// Whether setting `i` does anything as the others are set.
            pub fn uses(&self, i: usize) -> bool {
                match self { $( Form::$name(form) => form.uses(i) ),* }
            }

            /// The axis the form's depth runs along, if it is a flat
            /// outline with a depth.
            pub fn depth(&self) -> Option<usize> {
                match self { $( Form::$name(_) => $name::DEPTH ),* }
            }

            /// Sets the form to what it can build: settings it cannot
            /// build as asked are moved to the nearest it can, and the
            /// controls show those. Nothing is said: as a side is
            /// dragged, such settings are passed over.
            pub fn settle(&mut self) {
                match self { $( Form::$name(form) => form.settle() ),* }
            }

            /// The form with its stretch taken away, if it has any: what a
            /// button in the panel makes of it.
            pub fn unstretched(&self) -> Option<Form> {
                match self { $( Form::$name(form) => form.unstretched().map(Form::$name) ),* }
            }

            /// The dots that resize the form.
            pub fn handles(&self) -> Vec<Handle> {
                match self { $( Form::$name(form) => form.handles() ),* }
            }

            /// The form's solid, standing on the ground (z = 0) round the
            /// origin.
            pub fn solid(&self, colour: [u8; 4]) -> Solid {
                match self { $( Form::$name(form) => form.solid(colour) ),* }
            }
        }
    };
}

forms!(Cube, Circle, Ellipse, Torus, Arch, Spline, Bezier, Pyramid, Cone, Sphere, Revolve);

/// How many forms' boxes are kept (see [`Form::bounds`]).
const KEEP: usize = 8;

impl Form {
    pub fn bricks(&self, colour: [u8; 4]) -> Vec<Brick> {
        build(&self.solid(colour))
    }

    /// The box round the form's solid, about its own origin: its low
    /// corner and its high one, in microbricks.
    ///
    /// The window asks this of the selected form many times a frame, for
    /// its dots and its rulers, and the answer comes from building the
    /// solid, which for a large sphere is tens of thousands of bricks.
    /// So the boxes of the last few forms asked about are kept, by thread.
    pub fn bounds(&self) -> ([i32; 3], [i32; 3]) {
        type Bounds = ([i32; 3], [i32; 3]);
        thread_local! {
            static KEPT: RefCell<Vec<(Form, Bounds)>> = const { RefCell::new(Vec::new()) };
        }
        let known = |kept: &Vec<(Form, Bounds)>| {
            kept.iter().find(|(form, _)| form == self).map(|(_, bounds)| *bounds)
        };
        KEPT.with_borrow(known).unwrap_or_else(|| {
            let bounds = self.solid(UNPAINTED).bounds();
            KEPT.with_borrow_mut(|kept| {
                kept.truncate(KEEP - 1);
                kept.insert(0, (*self, bounds));
            });
            bounds
        })
    }

    /// What the form is now, by the key of the form that starts as it: a
    /// circle stretched into an oval is an ellipse, whichever it started
    /// as. The editor names it by this; saves keep its own key.
    pub fn called(&self) -> &'static str {
        match self {
            Form::Circle(circle) | Form::Ellipse(Ellipse(circle)) | Form::Torus(Torus(circle)) => {
                circle.called()
            }
            form => form.key(),
        }
    }

    /// The rows of the form's table that are the blocks cut out of it, six
    /// to a block (see [`crate::solid::Block`]).
    fn cut_rows(&self) -> std::ops::Range<usize> {
        let settings = self.settings();
        let cut = |setting: &Setting| setting.section == Some("cut");
        settings.iter().position(cut).unwrap_or(settings.len())..settings.len()
    }

    /// How many blocks are cut out of the form.
    pub fn cuts(&self) -> usize {
        let rows = self.cut_rows();
        rows.clone().step_by(6).filter(|at| (*at..at + 6).any(|row| self.get(row) != 0)).count()
    }

    /// The form with one more block cut out of it, if it has room for one.
    pub fn with_cut(&self, block: crate::solid::Block) -> Option<Form> {
        let rows = self.cut_rows();
        let free = rows.step_by(6).find(|at| (*at..at + 6).all(|row| self.get(row) == 0))?;
        let mut form = *self;
        for (a, ends) in block.iter().enumerate() {
            (0..2).for_each(|end| form.set(free + 2 * a + end, ends[end]));
        }
        Some(form)
    }

    /// The form with nothing cut out of it.
    pub fn uncut(&self) -> Form {
        let mut form = *self;
        self.cut_rows().for_each(|row| form.set(row, 0));
        form
    }

    /// The place of a setting in the table, by key.
    pub fn index(&self, key: &str) -> Option<usize> {
        self.settings().iter().position(|setting| setting.key == key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_form_is_made_by_its_key_with_its_usual_settings() {
        for key in Form::KEYS {
            let form = Form::new(key).expect("a listed key makes a form");
            assert_eq!(form.key(), *key);
            for (i, setting) in form.settings().iter().enumerate() {
                assert_eq!(form.get(i), setting.usual, "{key}.{}", setting.key);
                assert_eq!(
                    setting.kind.clamp(setting.usual),
                    setting.usual,
                    "{key}.{}",
                    setting.key
                );
                assert_eq!(form.index(setting.key), Some(i));
            }
            assert!(!form.bricks(UNPAINTED).is_empty(), "{key} builds something as it starts");
            // The box round the form is the box round its bricks.
            let bricks = form.bricks(UNPAINTED);
            let low: [i32; 3] =
                std::array::from_fn(|a| bricks.iter().map(|b| b.min[a]).min().unwrap());
            let high: [i32; 3] =
                std::array::from_fn(|a| bricks.iter().map(|b| b.max()[a]).max().unwrap());
            assert_eq!(form.bounds(), (low, high), "{key}");
            // Dragging a handle a cell moves its side of the box that far.
            // A handle in from its side is on a part of the form that is
            // not its widest, and moves that part alone. A dot that
            // sizes a band along a curve moves the box's side only where
            // the curve runs along it, which the form's own tests see to.
            let sides = |handle: &Handle| handle.inset == 0 && !handle.sizing;
            for handle in form.handles().into_iter().filter(sides) {
                let mut grown = form;
                grown.set(handle.setting, form.get(handle.setting) + handle.gain);
                let (was, now) = (form.bounds(), grown.bounds());
                let side = |b: ([i32; 3], [i32; 3])| {
                    if handle.high {
                        b.1[handle.axis]
                    } else {
                        -b.0[handle.axis]
                    }
                };
                let other = |b: ([i32; 3], [i32; 3])| {
                    if handle.high {
                        -b.0[handle.axis]
                    } else {
                        b.1[handle.axis]
                    }
                };
                let moved = (side(now) - side(was))
                    + if handle.anchored { other(now) - other(was) } else { 0 };
                assert_eq!(
                    moved,
                    1,
                    "{key}: the handle of {}",
                    form.settings()[handle.setting].key
                );
            }
        }
        assert!(Form::new("no such form").is_none());
    }

    /// A block is cut out of the box of the form as it is with nothing cut
    /// out of it: the half past the middle of any axis leaves no brick
    /// whose middle is past it, and some on the near side. A form has
    /// room for [`BLOCKS`] of them, and they can all be taken away again.
    #[test]
    fn a_block_is_cut_at_its_share_of_the_forms_box() {
        for key in Form::KEYS {
            let form = Form::new(key).unwrap();
            let (low, high) = form.bounds();
            for axis in 0..3 {
                let mut block = [[0, PARTS]; 3];
                block[axis] = [PARTS / 2, PARTS];
                let mut cut = form.with_cut(block).expect("room for a cut");
                cut.settle();
                assert_eq!(cut.cuts(), 1, "{key}");
                let plane = low[axis] + (high[axis] - low[axis] + 1).div_euclid(2);
                let bricks = cut.bricks(UNPAINTED);
                let middle = |b: &Brick| b.min[axis] + b.max()[axis];
                assert!(bricks.iter().all(|b| middle(b) <= 2 * plane + 1), "{key} along {axis}");
                assert!(!bricks.is_empty(), "{key} along {axis}");
                assert_eq!(cut.uncut().bricks(UNPAINTED), form.bricks(UNPAINTED), "{key}");
            }
            let mut full = form;
            for _ in 0..BLOCKS {
                full = full.with_cut([[0, 1], [0, 1], [0, 1]]).expect("room");
            }
            assert_eq!(full.cuts(), BLOCKS);
            assert!(full.with_cut([[0, 1]; 3]).is_none(), "{key}: no room for more");
        }
    }

    #[test]
    fn a_setting_is_held_to_its_kind() {
        for key in Form::KEYS {
            let mut form = Form::new(key).unwrap();
            for (i, setting) in form.settings().iter().enumerate() {
                for hostile in [i64::MIN, -1, 0, 1, i64::MAX] {
                    form.set(i, hostile);
                    assert_eq!(
                        setting.kind.clamp(form.get(i)),
                        form.get(i),
                        "{key}.{}",
                        setting.key
                    );
                }
            }
            // Whatever the settings were set to, the form settles to
            // something it can build.
            form.settle();
            let _ = form.solid(UNPAINTED);
        }
    }
}
