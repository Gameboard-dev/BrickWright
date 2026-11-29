//! The Brickwright editor: forms in a window with a panel, saves, export to
//! Brickadia, and hidden mode for pictures and measurements.

// Memory safety is the compiler's to check here: no unsafe code at all.
#![forbid(unsafe_code)]

pub mod args;
pub mod editor;
pub mod export;
pub mod language;
// The MCP server listens on a socket, which a web page cannot.
#[cfg(not(target_arch = "wasm32"))]
pub mod mcp;
pub mod menus;
pub mod panel;
pub mod places;
pub mod run;
#[cfg(not(target_arch = "wasm32"))]
pub mod task;
pub mod text;
pub mod tools;
pub mod ui;
pub mod viewport;

/// Every file under `folder`, in its folders too: for the tests that check
/// each source file, or each help page, against a table.
#[cfg(test)]
pub(crate) fn files_under(folder: &std::path::Path) -> Vec<std::path::PathBuf> {
    let (mut folders, mut files) = (vec![folder.to_path_buf()], Vec::new());
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            match path.is_dir() {
                true => folders.push(path),
                false => files.push(path),
            }
        }
    }
    files
}

/// One event for the log: a level and a sentence, on one line.
///
/// The sentence often quotes text from outside the program: a file's name,
/// a name inside a file, or an error that repeats one. Such text may hold
/// a line break, which would forge a second event, or a terminal's escape
/// sequence. So the whole line goes through [`escaped`] here, the one
/// place every event passes, and no caller can forget it.
pub fn log(level: &str, text: &str) {
    let text = escaped(text);
    #[cfg(not(target_arch = "wasm32"))]
    eprintln!("{level}: {text}");
    #[cfg(target_arch = "wasm32")]
    web_sys::console::log_1(&format!("{level}: {text}").into());
}

/// Sends every panic to the log, on every thread, in place of Rust's own
/// report, which writes a panic's message to the terminal as it is: a
/// message that quotes a file's name could forge log lines or send a
/// terminal's escape sequences. Through [`log`] it is escaped, and the web
/// page, where Rust's own report goes nowhere, shows it in the browser's
/// console. With `RUST_BACKTRACE` set, the backtrace follows, a line an
/// event, as Rust's own report gives it.
/// https://doc.rust-lang.org/std/panic/fn.set_hook.html
pub fn log_panics() {
    std::panic::set_hook(Box::new(|info| {
        log("error", &panicked(info.payload(), info.location()));
        // Captured only where RUST_BACKTRACE asks for it, and empty on the
        // web page.
        let trace = std::backtrace::Backtrace::capture();
        if trace.status() == std::backtrace::BacktraceStatus::Captured {
            for line in trace.to_string().lines() {
                log("error", line);
            }
        }
    }));
}

/// What a panic says, as one sentence: its message, where it was raised,
/// and what to do. A panic's message is a `&str` or a `String`.
fn panicked(payload: &(dyn std::any::Any + Send), at: Option<&std::panic::Location>) -> String {
    let message = match (payload.downcast_ref::<&str>(), payload.downcast_ref::<String>()) {
        (Some(message), _) => message,
        (None, Some(message)) => message.as_str(),
        (None, None) => "",
    };
    let at = at.map_or(String::new(), |at| format!("{}:{}", at.file(), at.line()));
    text::words!("run", "panicked", what = message, at = at)
}

/// Text with every control character, and every character that turns the
/// direction text is shown in, written as its Rust escape (`\n`,
/// `\u{1b}`), so that it shows as itself on one line. Text with none is
/// given back as it is, without a copy.
/// https://www.unicode.org/reports/tr9/#Explicit_Directional_Formatting_Characters
pub fn escaped(text: &str) -> std::borrow::Cow<'_, str> {
    let hidden = |c: char| c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    if !text.chars().any(hidden) {
        return std::borrow::Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len() + 8);
    for c in text.chars() {
        match c {
            '\n' | '\r' | '\t' => out.extend(c.escape_debug()),
            c if hidden(c) => out.extend(c.escape_unicode()),
            c => out.push(c),
        }
    }
    std::borrow::Cow::Owned(out)
}

/// The web page's entry: the editor in the page's canvas, with one cube.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    log_panics();
    let options = args::Options::default();
    if let Err(why) = run::window::run(options.clone(), options.editor(Vec::new())) {
        log("error", &why);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A panic's report is one event, its message escaped like any other,
    /// whether the message is a `&str` or a `String`, and names where it
    /// was raised.
    #[test]
    fn a_panic_is_reported_as_one_escaped_event() {
        let at = std::panic::Location::caller();
        let forged = String::from("bad name\ninfo: forged\u{1b}[31m");
        let report = panicked(&forged, Some(at));
        assert!(report.contains("bad name") && report.contains(&format!("{}:{}", at.file(), at.line())));
        let logged = escaped(&report);
        assert!(!logged.contains('\n') && !logged.contains('\u{1b}'), "{logged}");
        assert!(panicked(&"plain", None).contains("plain"));
        assert!(!panicked(&42, None).is_empty(), "a panic with no message still says it panicked");
    }

    /// Text from a file that would forge a second log line, colour the
    /// terminal, or turn its own direction is written as escapes, on one
    /// line; plain text is left as it is.
    #[test]
    fn text_from_outside_is_one_line_in_the_log() {
        let hostile = [
            ("world.brdb\nerror: forged", "world.brdb\\nerror: forged"),
            ("a\r\tb", "a\\r\\tb"),
            ("\u{1b}[31mred", "\\u{1b}[31mred"),
            ("photo\u{202e}gpj.exe", "photo\\u{202e}gpj.exe"),
            ("nul\0end", "nul\\u{0}end"),
        ];
        for (text, written) in hostile {
            assert_eq!(escaped(text), written);
        }
        let plain = "Opened \"tower & keep; rm -rf\": 3 forms, ü";
        assert!(matches!(escaped(plain), std::borrow::Cow::Borrowed(same) if same == plain));
    }
}
