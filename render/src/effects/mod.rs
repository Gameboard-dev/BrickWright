//! Passes over the picture once the scene is drawn: the light from round
//! the build darkened where it is hemmed in (`occlusion`), what metal
//! mirrors (`reflection`), and the faces seen through, blended in any
//! order (`transparency`).

pub(crate) mod occlusion;
pub(crate) mod reflection;
pub(crate) mod transparency;
