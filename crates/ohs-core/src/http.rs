//! HTTP/1.x for a hotspot's web server: the request head a phone sends, and the response
//! head the server sends back.
//!
//! A board has no HTTP library. The parser reads only what the router needs: the
//! method, the path without its query string, and the body length. The Mac simulator
//! uses `tiny_http` and calls neither.

use alloc::format;
use alloc::string::String;

use crate::Method;

/// The most bytes of a request head the server reads. A longer head is refused.
pub const MAX_HEAD_BYTES: usize = 1024;

/// The most bytes of a request body the server reads.
pub const MAX_BODY_BYTES: usize = 1024;

#[derive(Debug, PartialEq, Eq)]
pub struct Head<'a> {
    pub method: Method,
    /// The path without a query string, for example `/messages`.
    pub path: &'a str,
    /// Where the body starts in the bytes given to [`parse_head`].
    pub body_start: usize,
    /// The `Content-Length` value, 0 when absent.
    pub body_len: usize,
    /// The `Host` value, if the head has one.
    pub host: Option<&'a str>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum HeadError {
    /// The blank line that ends the head has not arrived yet: read more.
    Incomplete,
    /// The head is too long, or the body is longer than [`MAX_BODY_BYTES`]. Answer 413.
    TooLarge,
    /// A method other than GET or POST. Answer 405.
    Method,
    /// Anything else that is not a request the server answers. Answer 400.
    Bad,
}

impl HeadError {
    /// The status to answer with. A head that never ends is too large: the buffer is full.
    pub fn status(&self) -> u16 {
        match self {
            HeadError::Incomplete | HeadError::TooLarge => 413,
            HeadError::Method => 405,
            HeadError::Bad => 400,
        }
    }
}

/// The response head: status line, headers, blank line. Each connection answers one
/// request, then closes. `content_type` is empty for a response with no body.
pub fn response_head(
    status: u16,
    content_type: &str,
    location: Option<&str>,
    body_len: usize,
) -> String {
    let mut head = format!("HTTP/1.1 {status} {}\r\n", reason(status));
    if !content_type.is_empty() {
        head.push_str(&format!("Content-Type: {content_type}\r\n"));
    }
    if let Some(location) = location {
        head.push_str(&format!("Location: {location}\r\n"));
    }
    head.push_str(&format!(
        "Content-Length: {body_len}\r\nConnection: close\r\n\r\n"
    ));
    head
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        302 => "Found",
        303 => "See Other",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Content Too Large",
        429 => "Too Many Requests",
        _ => "Service Unavailable",
    }
}

/// Read the request head from the start of `bytes`, with a head of at most [`MAX_HEAD_BYTES`].
pub fn parse_head(bytes: &[u8]) -> Result<Head<'_>, HeadError> {
    parse_head_within(bytes, MAX_HEAD_BYTES)
}

/// Read the request head from the start of `bytes`, with a head of at most `max_head` bytes.
pub fn parse_head_within(bytes: &[u8], max_head: usize) -> Result<Head<'_>, HeadError> {
    let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") else {
        return Err(if bytes.len() >= max_head {
            HeadError::TooLarge
        } else {
            HeadError::Incomplete
        });
    };
    // The head counts with its blank line, so head and body fit max_head + MAX_BODY_BYTES.
    if end + 4 > max_head {
        return Err(HeadError::TooLarge);
    }
    let head = core::str::from_utf8(&bytes[..end]).map_err(|_| HeadError::Bad)?;
    let mut lines = head.split("\r\n");
    let mut parts = lines.next().unwrap_or("").split(' ');
    let method = match parts.next() {
        Some("GET") => Method::Get,
        Some("POST") => Method::Post,
        Some(_) => return Err(HeadError::Method),
        None => return Err(HeadError::Bad),
    };
    let target = parts.next().ok_or(HeadError::Bad)?;
    if !target.starts_with('/') || !parts.next().is_some_and(|v| v.starts_with("HTTP/1.")) {
        return Err(HeadError::Bad);
    }
    let path = target.split('?').next().unwrap_or("/");

    let mut body_len = 0;
    let mut host = None;
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            return Err(HeadError::Bad);
        };
        if name.trim().eq_ignore_ascii_case("content-length") {
            body_len = value.trim().parse().map_err(|_| HeadError::Bad)?;
        } else if name.trim().eq_ignore_ascii_case("host") {
            host = Some(value.trim());
        }
    }
    if body_len > MAX_BODY_BYTES {
        return Err(HeadError::TooLarge);
    }
    Ok(Head {
        method,
        path,
        body_start: end + 4,
        body_len,
        host,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_with_query_and_headers() {
        let raw = b"GET /messages?x=1 HTTP/1.1\r\nHost: 10.0.0.1\r\n\r\n";
        let head = parse_head(raw).unwrap();
        assert_eq!(head.method, Method::Get);
        assert_eq!(head.path, "/messages");
        assert_eq!(head.body_start, raw.len());
        assert_eq!(head.body_len, 0);
        assert_eq!(head.host, Some("10.0.0.1"));
    }

    #[test]
    fn post_with_body_length() {
        let raw = b"POST /post HTTP/1.1\r\ncontent-length: 7\r\n\r\nname=hi";
        let head = parse_head(raw).unwrap();
        assert_eq!(head.method, Method::Post);
        assert_eq!(&raw[head.body_start..], b"name=hi");
        assert_eq!(head.body_len, 7);
    }

    #[test]
    fn a_response_head() {
        assert_eq!(
            response_head(200, "text/html", None, 5),
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 5\r\nConnection: close\r\n\r\n"
        );
        assert_eq!(
            response_head(303, "", Some("/messages"), 0),
            "HTTP/1.1 303 See Other\r\nLocation: /messages\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        assert_eq!(HeadError::Method.status(), 405);
        assert!(
            response_head(HeadError::TooLarge.status(), "", None, 0)
                .starts_with("HTTP/1.1 413 Content Too Large\r\n")
        );
    }

    #[test]
    fn a_head_and_body_fit_the_firmware_buffer() {
        // The blank line ends 2 bytes past the limit, with the largest body.
        let mut raw = alloc::vec::Vec::from(&b"POST / HTTP/1.1\r\nContent-Length: 1024\r\nX: "[..]);
        raw.resize(MAX_HEAD_BYTES - 2, b'a');
        raw.extend_from_slice(b"\r\n\r\n");
        assert_eq!(parse_head(&raw), Err(HeadError::TooLarge));
        // The longest head accepted, plus its body, fills the buffer exactly.
        raw.truncate(MAX_HEAD_BYTES - 4);
        raw.extend_from_slice(b"\r\n\r\n");
        let head = parse_head(&raw).unwrap();
        assert_eq!(
            head.body_start + head.body_len,
            MAX_HEAD_BYTES + MAX_BODY_BYTES
        );
    }

    #[test]
    fn incomplete_until_blank_line() {
        assert_eq!(
            parse_head(b"GET / HTTP/1.1\r\nHost: a\r\n"),
            Err(HeadError::Incomplete)
        );
    }

    #[test]
    fn refuses_what_the_hub_does_not_answer() {
        assert_eq!(
            parse_head(b"PUT / HTTP/1.1\r\n\r\n"),
            Err(HeadError::Method)
        );
        assert_eq!(
            parse_head(b"GET messages HTTP/1.1\r\n\r\n"),
            Err(HeadError::Bad)
        );
        assert_eq!(parse_head(b"GET / SPDY\r\n\r\n"), Err(HeadError::Bad));
        assert_eq!(
            parse_head(b"POST / HTTP/1.1\r\nContent-Length: x\r\n\r\n"),
            Err(HeadError::Bad)
        );
        assert_eq!(
            parse_head(b"POST / HTTP/1.1\r\nContent-Length: 1025\r\n\r\n"),
            Err(HeadError::TooLarge)
        );
        assert_eq!(
            parse_head(&[b'a'; MAX_HEAD_BYTES]),
            Err(HeadError::TooLarge)
        );
        assert_eq!(
            parse_head(b"GET /\xff HTTP/1.1\r\n\r\n"),
            Err(HeadError::Bad)
        );
    }
}
