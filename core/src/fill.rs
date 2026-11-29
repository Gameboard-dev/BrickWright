//! Filling in a template: each `{name}` in it put in for its value. The
//! editor's words, xtask's words and the release's packaging files are all
//! filled in by this one function.

use std::collections::BTreeSet;
use std::fmt::{Display, Write};

/// The template with each `{name}` that `values` names put in for its
/// value. The template is read in one pass, so a value that itself holds
/// braces, as a file's name may, is put in as it is. A `{name}` with no
/// value is left as it is, so that a mistake shows rather than vanishes.
pub fn fill(template: &str, values: &[(&str, &dyn Display)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let named = after.find('}').and_then(|close| {
            let value = values.iter().find(|(name, _)| *name == &after[..close]);
            value.map(|(_, value)| (close, value))
        });
        match named {
            Some((close, value)) => {
                // Writing to a String cannot fail.
                let _ = write!(out, "{value}");
                rest = &after[close + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The `{name}`s a template asks for: each name of letters, digits and
/// `_` between braces. The tests of the editor's and xtask's words check
/// with it that every message names exactly the values it is given.
pub fn placeholders(template: &str) -> BTreeSet<&str> {
    let named = |name: &&str| {
        !name.is_empty() && name.bytes().all(|b| b == b'_' || b.is_ascii_alphanumeric())
    };
    template
        .split('{')
        .skip(1)
        .filter_map(|part| part.split_once('}'))
        .map(|(name, _)| name)
        .filter(named)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A value is put in as it is, even one that looks like a name, and a
    /// name with no value stays as it was.
    #[test]
    fn values_are_put_in_as_they_are() {
        let values: [(&str, &dyn Display); 3] = [("a", &"{b}"), ("b", &2), ("n", &"x}")];
        assert_eq!(fill("{a} and {b}, {c}, {n}{", &values), "{b} and 2, {c}, x}{");
        assert_eq!(fill("", &values), "");
        assert_eq!(fill("no names", &[]), "no names");
        assert_eq!(fill("{a}", &[]), "{a}");
    }

    /// Filled in, each of these templates still names only what had no
    /// value.
    #[test]
    fn filling_leaves_only_the_names_without_values() {
        let templates = ["{a}{b}{c}", "}{a}{", "x{a}y{b}z", "{a b}{_9}", "{}{a}"];
        for template in templates {
            let filled = fill(template, &[("a", &1), ("b", &"text")]);
            let left: BTreeSet<&str> =
                placeholders(template).into_iter().filter(|n| *n != "a" && *n != "b").collect();
            assert_eq!(placeholders(&filled), left, "{template} -> {filled}");
        }
        assert_eq!(placeholders("{a} {b_2} {a} {no space} {}"), BTreeSet::from(["a", "b_2"]));
    }
}
