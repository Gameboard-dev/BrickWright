//! The forms: each a table of settings and the slabs they describe.
//!
//! A form is a pure function of its settings. It reads nothing else, and it
//! makes no bricks itself: it describes its solid exactly, as slabs, and
//! [`crate::solid::build`] does the rest. One file per form.
//!
//! **A setting is written once**, as a row of its form's table (see
//! [`form!`]). The row gives its key, its kind and range, and its usual
//! value. The panel, saves, the MCP tools and the docs are all made from the
//! table, so a new setting appears in all four by adding one row. Its words
//! (label and help) are in the app's `text.json`, under the same key.
//!
//! **To add a form:** write its file with a `form!` table and a `slabs`
//! function, and add its name to the `forms!` list below.

pub mod circle;
pub mod cube;

pub use circle::Circle;
pub use cube::Cube;

use crate::solid::{build, Slab};
use crate::Brick;

/// The colour of a brick nobody has painted: a warm white.
pub const UNPAINTED: [u8; 4] = [214, 208, 196, 255];

/// What kind of value a setting has. Every value is kept as a whole number:
/// a choice is the place of the chosen word, a flag is 0 or 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A whole number of microbricks, from `min` to `max`.
    Whole { min: i64, max: i64 },
    /// One of a list of words.
    Choice(&'static [&'static str]),
    /// On or off.
    Flag,
}

impl Kind {
    /// The nearest value this kind allows.
    pub fn clamp(self, value: i64) -> i64 {
        match self {
            Kind::Whole { min, max } => value.clamp(min, max),
            Kind::Choice(words) => value.clamp(0, words.len() as i64 - 1),
            Kind::Flag => (value != 0) as i64,
        }
    }
}

/// One row of a form's table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setting {
    /// Its name in saves, MCP and `text.json`.
    pub key: &'static str,
    pub kind: Kind,
    /// Its usual value.
    pub usual: i64,
}

/// Something a form could not build as asked. The form has already been set
/// to what it did build; this says why, for the panel to show. The words
/// are in `text.json` under `key`, with `values` filled in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub key: &'static str,
    pub values: Vec<(&'static str, i64)>,
}

/// Declares a form: its struct, with one whole-number field per setting, and
/// its table. Each row is `field: kind = usual value`.
macro_rules! form {
    (
        $(#[$doc:meta])*
        $name:ident, $key:literal {
            $( $(#[$field_doc:meta])* $field:ident: $kind:expr => $usual:expr ),* $(,)?
        }
    ) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct $name {
            $( $(#[$field_doc])* pub $field: i64 ),*
        }

        impl $name {
            /// The form's name in saves, MCP and `text.json`.
            pub const KEY: &'static str = $key;
            pub const SETTINGS: &'static [$crate::form::Setting] = &[
                $( $crate::form::Setting { key: stringify!($field), kind: $kind, usual: $usual } ),*
            ];

            /// The value of setting `i` of the table.
            pub fn get(&self, i: usize) -> i64 {
                [ $( self.$field ),* ][i]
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

            /// Sets the form to what it can build, and says what it changed.
            pub fn settle(&mut self) -> Vec<Note> {
                match self { $( Form::$name(form) => form.settle() ),* }
            }

            /// The form's solid, standing on the ground (z = 0) round the
            /// origin.
            pub fn slabs(&self, colour: [u8; 4]) -> Vec<Slab> {
                match self { $( Form::$name(form) => form.slabs(colour) ),* }
            }
        }
    };
}

forms!(Cube, Circle);

impl Form {
    pub fn bricks(&self, colour: [u8; 4]) -> Vec<Brick> {
        build(&self.slabs(colour))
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
        }
        assert!(Form::new("no such form").is_none());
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
            let _ = form.slabs(UNPAINTED);
        }
    }
}
