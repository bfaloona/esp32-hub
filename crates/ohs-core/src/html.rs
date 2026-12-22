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

/// Escape text for use in HTML. Text from a phone or any other source needs this before it goes
/// in a page.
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

/// An HTML page with `status`.
pub fn page(status: u16, body: String) -> Response {
    Response {
        status,
        content_type: HTML,
        location: None,
        body,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_makes_text_from_any_source_safe_for_html() {
        assert_eq!(
            escape("5 > 3 & <b>\"it's\"</b>"),
            "5 &gt; 3 &amp; &lt;b&gt;&quot;it&#39;s&quot;&lt;/b&gt;"
        );
    }

    #[test]
    fn see_other_is_a_303_with_no_body() {
        let response = see_other("/messages");
        assert_eq!(response.status, 303);
        assert_eq!(response.content_type, HTML);
        assert_eq!(response.location, Some("/messages"));
        assert!(response.body.is_empty());
    }

    #[test]
    fn page_is_html_with_no_location() {
        let response = page(404, String::from("<p>Not found</p>"));
        assert_eq!(response.status, 404);
        assert_eq!(response.content_type, HTML);
        assert_eq!(response.location, None);
        assert_eq!(response.body, "<p>Not found</p>");
    }
}
