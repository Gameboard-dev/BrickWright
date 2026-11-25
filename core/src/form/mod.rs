//! The forms: each a set of plain parameters and the slabs they describe.
//!
//! A form is a pure function of its parameters. It reads no settings from
//! anywhere else, and it makes no bricks itself: it describes its solid
//! exactly, as slabs, and [`crate::solid::build`] does the rest. One file
//! per form.

pub mod circle;
pub mod cube;

pub use circle::Circle;
pub use cube::Cube;

use crate::solid::{build, Slab};
use crate::Brick;

/// The colour of a brick nobody has painted: a warm white.
pub const UNPAINTED: [u8; 4] = [214, 208, 196, 255];

/// Any form.
#[derive(Clone, Debug, PartialEq)]
pub enum Form {
    Cube(Cube),
    Circle(Circle),
}

impl Form {
    /// The form's solid, standing on the ground (z = 0) round the origin.
    pub fn slabs(&self, colour: [u8; 4]) -> Vec<Slab> {
        match self {
            Form::Cube(cube) => cube.slabs(colour),
            Form::Circle(circle) => circle.slabs(colour),
        }
    }

    pub fn bricks(&self, colour: [u8; 4]) -> Vec<Brick> {
        build(&self.slabs(colour))
    }
}
