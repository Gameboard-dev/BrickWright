//! Passes over the picture once the scene is drawn: the light from round
//! the build darkened where it is hemmed in (`occlusion`), what metal
//! mirrors (`ssr`), the faces seen through blended in any order
//! (`through`), and one picture copied into another (`post`).

pub(crate) mod occlusion;
pub(crate) mod post;
pub(crate) mod ssr;
pub(crate) mod through;
