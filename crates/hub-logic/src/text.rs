//! One filter for text that comes from the network: mesh names, mesh messages and log lines.

use alloc::string::String;

/// Where the text goes. Only message text may keep line breaks and tabs.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Message text: tab, line feed and carriage return stay.
    Message,
    /// A name or a log line: one line, so every line break goes.
    Line,
}

/// Replace each character that can forge a line or change how the text around it displays
/// with U+FFFD. Replacing, not deleting, shows the reader that something was there (UTS #36).
pub fn neutralize(text: &str, kind: Kind) -> String {
    text.chars()
        .map(|c| {
            if is_unsafe(c, kind) {
                char::REPLACEMENT_CHARACTER
            } else {
                c
            }
        })
        .collect()
}

/// True for a character that can forge a line or change how the text around it displays.
pub(crate) fn is_unsafe(c: char, kind: Kind) -> bool {
    let code = u32::from(c);
    match c {
        '\t' | '\n' | '\r' => kind == Kind::Line,
        // Line and paragraph separators break a log line as a line feed does.
        '\u{2028}' | '\u{2029}' => kind == Kind::Line,
        // Bidirectional embeddings, overrides and isolates (UAX #9). An override reverses
        // the text after it; a stray isolate end breaks the page's `bdi` around a name.
        '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => true,
        // Noncharacters: never meant for interchange.
        '\u{fdd0}'..='\u{fdef}' => true,
        _ if code & 0xfffe == 0xfffe => true,
        // C0 controls, DEL and C1 controls.
        _ => c.is_control(),
    }
}
