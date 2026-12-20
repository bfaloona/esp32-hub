//! A small hotspot app for trying a runtime: one page that shows the last note, and a form
//! that posts a new one. It has no hardware of its own, so a board and the Mac serve it alike.

#![no_std]

extern crate alloc;

use alloc::format;
use alloc::string::String;

use ohs_core::captive::{self, DEFAULT_ADDRESS, DEFAULT_START_PAGE};
use ohs_core::html;
use ohs_core::{App, Method, Request, Response, form};

/// The longest note kept, in characters.
const NOTE_CHARS: usize = 80;

/// The hello app: the last note a phone posted.
#[derive(Default)]
pub struct Hello {
    /// Already HTML-escaped, so the page puts it in as it is.
    note: String,
}

impl Hello {
    pub fn new() -> Self {
        Self::default()
    }

    fn page(&self) -> Response {
        let note = if self.note.is_empty() {
            "No note yet."
        } else {
            &self.note
        };
        let body = format!(
            "<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\">\
             <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
             <title>Hello from ohs</title></head><body>\
             <h1>Hello from ohs</h1>\
             <p>{note}</p>\
             <form method=\"post\" action=\"/note\">\
             <input name=\"text\" maxlength=\"{NOTE_CHARS}\" aria-label=\"Note\">\
             <button>Post</button></form></body></html>\n"
        );
        html::page(200, body)
    }
}

impl App for Hello {
    fn handle(&mut self, request: &Request) -> Response {
        if captive::classify(request, DEFAULT_ADDRESS).is_some() {
            return captive::redirect(DEFAULT_START_PAGE);
        }
        match (request.method, request.path) {
            (Method::Get, "/") => self.page(),
            (Method::Post, "/note") => {
                // A form with no `text` field, or one that does not decode, keeps the old note.
                if let Ok(Some(text)) = form::field(request.body, "text") {
                    // Cut before the escape, so an escape is never cut in half.
                    let cut: String = text.chars().take(NOTE_CHARS).collect();
                    self.note = html::escape(&cut);
                }
                html::see_other("/")
            }
            _ => html::page(404, String::from("<p>Not found</p>\n")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn post_note(hello: &mut Hello, body: &str) -> u16 {
        let request = Request {
            method: Method::Post,
            body,
            ..Request::get("/note")
        };
        hello.handle(&request).status
    }

    #[test]
    fn a_note_is_cut_then_escaped() {
        let mut hello = Hello::new();
        // 100 characters with `<` at place 79: a cut after the escape would split `&lt;`.
        let text = format!("{}%3C{}", "a".repeat(79), "b".repeat(20));
        post_note(&mut hello, &format!("text={text}"));
        let page = hello.handle(&Request::get("/")).body;
        assert!(page.contains(&format!("{}&lt;", "a".repeat(79))), "{page}");
        // The 20 characters after place 79 are gone.
        assert!(!page.contains("&lt;b"), "{page}");
    }

    #[test]
    fn a_note_post_answers_303_to_the_start_page() {
        let mut hello = Hello::new();
        let request = Request {
            method: Method::Post,
            body: "text=hi",
            ..Request::get("/note")
        };
        let response = hello.handle(&request);
        assert_eq!(response.status, 303);
        assert_eq!(response.location, Some("/"));
    }

    #[test]
    fn a_post_with_no_text_keeps_the_old_note() {
        let mut hello = Hello::new();
        post_note(&mut hello, "text=first");
        assert_eq!(post_note(&mut hello, "other=x"), 303);
        let page = hello.handle(&Request::get("/")).body;
        assert!(page.contains("<p>first</p>"), "{page}");
    }

    #[test]
    fn an_unknown_path_gets_404() {
        let mut hello = Hello::new();
        assert_eq!(hello.handle(&Request::get("/nowhere")).status, 404);
    }

    #[test]
    fn a_probe_redirects_to_the_hotspot_address() {
        let mut hello = Hello::new();
        let response = hello.handle(&Request::get("/generate_204"));
        assert_eq!(response.status, 302);
        assert_eq!(response.location, Some(DEFAULT_START_PAGE));
    }
}
