//! The game's materials as a form is given them: each by its place in the
//! list, with the game's own name for it and what its intensity is called.
//!
//! This is plain data, so the web page offers the Material list too. Saving
//! the game's files names the materials through `brdb` (`crate::export`),
//! and a test there checks that its list and this one agree.

use brickwright_core::brick::MATERIALS as COUNT;

/// Each material's name in the game's files, and the key of its slider's
/// words in `languages/en.json` under `materials`; plastic has no
/// intensity. A brick's material is its place here, so plastic is first:
/// what a brick is unless told otherwise.
pub const MATERIALS: [(&str, Option<&str>); COUNT] = [
    ("BMC_Plastic", None),
    ("BMC_Glass", Some("transparency")),
    ("BMC_TranslucentPlastic", Some("transparency")),
    ("BMC_Glow", Some("glow")),
    ("BMC_Metallic", Some("reflectivity")),
    ("BMC_Hologram", Some("opaqueness")),
];

/// The intensity the game gives a material that is told none, and a form
/// whose material is first given one.
pub const USUAL: u8 = 5;

/// A material's name as the panel shows it, from the game's own name for
/// it: `BMC_TranslucentPlastic` is "Translucent Plastic". Empty for a
/// material the list doesn't have.
pub fn name(material: u8) -> String {
    let Some((game, _)) = MATERIALS.get(material as usize) else { return String::new() };
    let mut words = String::new();
    for letter in game.trim_start_matches("BMC_").chars() {
        if letter.is_uppercase() && !words.is_empty() {
            words.push(' ');
        }
        words.push(letter);
    }
    words
}

/// What a material's intensity is called, if it has one.
pub fn slider(material: u8) -> Option<&'static str> {
    MATERIALS.get(material as usize).and_then(|material| material.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_material_has_its_name_and_its_slider() {
        let names: Vec<String> = (0..COUNT as u8).map(name).collect();
        assert_eq!(names, ["Plastic", "Glass", "Translucent Plastic", "Glow", "Metallic", "Hologram"]);
        assert!(slider(0).is_none() && (1..COUNT as u8).all(|m| slider(m).is_some()));
        assert_eq!((name(COUNT as u8), slider(COUNT as u8)), (String::new(), None), "no such material");
        // Every slider has its words.
        for key in MATERIALS.iter().filter_map(|material| material.1) {
            assert!(!crate::text::material(key, "label").starts_with("materials."), "{key}");
        }
    }
}
