//! What xtask says, from its own words file, `xtask/words.json`.
//!
//! xtask's words are kept out of the editor's language file, which is
//! built into the program users download, since no user ever sees them.

use std::fmt::Display;

/// What xtask says, by its key in `xtask/words.json`, with each `{name}` in
/// it put in for its value. A missing key shows as `xtask.<key>`.
pub fn words(key: &str, values: &[(&str, &dyn Display)]) -> String {
    let file: serde_json::Value = serde_json::from_str(include_str!("../words.json")).expect("words.json parses");
    match file[key].as_str() {
        Some(words) => brickwright_core::fill::fill(words, values),
        None => format!("xtask.{key}"),
    }
}

#[cfg(test)]
mod tests {
    use brickwright_core::fill::placeholders;

    /// Every key xtask says is in its words file, with exactly the values it
    /// is given named in it: the calls are found in the text of xtask's own
    /// source files. A value given and not named would be lost, and a name
    /// with no value would show as it is.
    #[test]
    fn every_message_is_there_with_its_values() {
        let file: serde_json::Value = serde_json::from_str(include_str!("../words.json")).unwrap();
        let mut checked = 0;
        for code in crate::tests::sources() {
            let code = code.split("#[cfg(test)]").next().unwrap();
            for (at, _) in code.match_indices("words(\"") {
                let call = &code[at + "words(\"".len()..];
                let key = call.split('"').next().unwrap();
                let words = file[key].as_str().unwrap_or_else(|| panic!("xtask.{key} is missing"));
                // The values are the call's ("name", &value) pairs, up to its end.
                let end = call.find("])").unwrap();
                // A value's name is the string that opens a `("name", value)`
                // pair: a comma follows it, as none follows the string of a
                // `format!("...")` written inside a value.
                let given: std::collections::BTreeSet<&str> = call[..end]
                    .split("(\"")
                    .skip(1)
                    .filter_map(|pair| pair.split_once('"').filter(|(_, rest)| rest.starts_with(',')))
                    .map(|(name, _)| name)
                    .collect();
                assert_eq!(placeholders(words), given, "xtask.{key}");
                checked += 1;
            }
        }
        assert!(checked >= 20, "only {checked} messages were found");
    }
}
