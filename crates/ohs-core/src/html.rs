//! Helpers for the HTML a hotspot serves.

use alloc::string::String;

use crate::Response;

/// What an HTML-special character becomes. `None` for a character that stays as it is.
fn escaped(c: char) -> Option<&'static str> {
    match c {
        '&' => Some("&amp;"),
        '<' => Some("&lt;"),
        '>' => Some("&gt;"),
        '"' => Some("&quot;"),
        '\'' => Some("&#39;"),
        _ => None,
    }
}

/// Escape text for use in HTML. Everything that arrives over the mesh goes through here.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(escaped_len(text));
    escape_into(&mut out, text);
    out
}

/// Escape text onto the end of a page, with no String of its own.
pub fn escape_into(out: &mut String, text: &str) {
    for c in text.chars() {
        match escaped(c) {
            Some(entity) => out.push_str(entity),
            None => out.push(c),
        }
    }
}

/// The length of `text` once escaped, so a page can size its buffer before it writes.
pub fn escaped_len(text: &str) -> usize {
    text.chars()
        .map(|c| escaped(c).map_or(c.len_utf8(), str::len))
        .sum()
}

/// The content type of every page.
pub const HTML: &str = "text/html; charset=utf-8";

/// The answer to a POST: a 303 that sends the phone to `location` with a GET, so a reload
/// does not post again.
pub fn see_other(location: &'static str) -> Response {
    Response {
        status: 303,
        content_type: HTML,
        location: Some(location),
        body: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_makes_mesh_text_safe_for_html() {
        assert_eq!(
            escape("5 > 3 & <b>\"it's\"</b>"),
            "5 &gt; 3 &amp; &lt;b&gt;&quot;it&#39;s&quot;&lt;/b&gt;"
        );
    }

    #[test]
    fn see_other_is_a_303_with_no_body() {
        let response = see_other("/messages");
        assert_eq!(response.status, 303);
        assert_eq!(response.location, Some("/messages"));
        assert!(response.body.is_empty());
    }
}
