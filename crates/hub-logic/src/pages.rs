//! The page router and the HTML for each page. A request goes in, a response comes out.
//! Pages are plain HTML with one stylesheet and no JavaScript.

use alloc::format;
use alloc::string::{String, ToString};
use core::fmt::Write;

use crate::Hub;
use crate::events::Area;

const STYLE: &str = include_str!("style.css");
const HTML: &str = "text/html; charset=utf-8";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
}

pub struct Request<'a> {
    pub method: Method,
    /// The path without a query string, for example `/messages`.
    pub path: &'a str,
    /// The form body of a POST (`name=value&name=value`). Empty for a GET.
    pub body: &'a str,
}

impl<'a> Request<'a> {
    pub fn get(path: &'a str) -> Self {
        Request {
            method: Method::Get,
            path,
            body: "",
        }
    }
}

pub struct Response {
    pub status: u16,
    pub content_type: &'static str,
    /// Set for a redirect.
    pub location: Option<&'static str>,
    pub body: String,
}

pub(crate) fn route(hub: &mut Hub, request: &Request) -> Response {
    let response = match (request.method, request.path) {
        (Method::Get, "/style.css") => {
            return Response {
                status: 200,
                content_type: "text/css; charset=utf-8",
                location: None,
                body: STYLE.to_string(),
            };
        }
        (Method::Get, "/") => html(200, landing(hub)),
        (Method::Get, "/messages") => html(200, messages(hub)),
        _ => html(404, not_found(hub)),
    };
    log_request(hub, request, response.status);
    response
}

/// One line per page view. A page that reloads itself does not repeat its line.
fn log_request(hub: &mut Hub, request: &Request, status: u16) {
    let repeat =
        request.method == Method::Get && status == 200 && hub.last_logged_path == request.path;
    if repeat {
        return;
    }
    hub.last_logged_path = request.path.to_string();
    let method = match request.method {
        Method::Get => "GET",
        Method::Post => "POST",
    };
    // The path comes from the network, so keep the line short.
    let path: String = request.path.chars().take(40).collect();
    hub.log(Area::Web, format!("{method} {path} -> {status}"));
}

fn html(status: u16, body: String) -> Response {
    Response {
        status,
        content_type: HTML,
        location: None,
        body,
    }
}

/// Escape text for use in HTML. Everything that arrives over the mesh goes through here.
pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

const NAV: [(&str, &str); 2] = [("/", "Home"), ("/messages", "Messages")];

/// The frame around every page: head, navigation, footer.
fn layout(hub: &Hub, path: &str, title: &str, content: &str) -> String {
    layout_with(hub, path, title, false, content)
}

/// `reload` makes the browser fetch the page again every few seconds, without JavaScript.
fn layout_with(hub: &Hub, path: &str, title: &str, reload: bool, content: &str) -> String {
    let mut out = String::with_capacity(content.len() + 1024);
    let title = escape(title);
    let _ = write!(
        out,
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>{title} · Hub</title>\n<link rel=\"stylesheet\" href=\"/style.css\">\n"
    );
    if reload {
        out.push_str("<meta http-equiv=\"refresh\" content=\"5\">\n");
    }
    out.push_str("</head>\n<body>\n<nav>");
    for (href, label) in NAV {
        let current = if href == path {
            " aria-current=\"page\""
        } else {
            ""
        };
        let _ = write!(out, "<a href=\"{href}\"{current}>{label}</a>");
    }
    out.push_str("</nav>\n<main>\n");
    out.push_str(content);
    out.push_str("</main>\n");
    if hub.config.simulated {
        out.push_str(
            "<footer><span class=\"tag\">Simulator</span> This Mac is standing in for the hub. \
             The radio traffic and the battery are fake.</footer>\n",
        );
    }
    out.push_str("</body>\n</html>\n");
    out
}

fn landing(hub: &Hub) -> String {
    layout(
        hub,
        "/",
        "Welcome",
        "<h1>You're connected to the hub</h1>\n\
         <p>Everything here is stored on the hub itself, so it works with no internet and no app.</p>\n\
         <ul class=\"cards\">\n\
         <li><a href=\"/messages\">Messages<span>What people nearby are saying on the mesh radio</span></a></li>\n\
         </ul>\n",
    )
}

/// How long ago something happened, from two uptime values.
fn ago(now_s: u32, then_s: u32) -> String {
    let seconds = now_s.saturating_sub(then_s);
    match seconds {
        0..=59 => "just now".to_string(),
        60..=3599 => format!("{} min ago", seconds / 60),
        3600..=86_399 => format!("{} h ago", seconds / 3600),
        _ => format!("{} d ago", seconds / 86_400),
    }
}

fn messages(hub: &mut Hub) -> String {
    hub.store.mark_read();
    let mut content = String::from(
        "<h1>Messages</h1>\n\
         <p class=\"muted\">The public channel of the MeshCore radio network, newest first. \
         You can read here but not post yet. A name is whatever the sender typed; nobody checks it.</p>\n",
    );
    if hub.store.message_count() == 0 {
        content.push_str(
            "<p>Nothing heard yet. Messages show up here as the radio picks them up.</p>\n",
        );
    } else {
        content.push_str("<ul class=\"cards\">\n");
        for message in hub.store.messages() {
            let sender = if message.sender.is_empty() {
                "(no name)".to_string()
            } else {
                escape(&message.sender)
            };
            let hops = match message.hops {
                0 => "heard directly".to_string(),
                1 => "1 hop".to_string(),
                n => format!("{n} hops"),
            };
            let _ = writeln!(
                content,
                "<li class=\"item msg\"><b>{sender}</b><p>{}</p><span>{} · {hops}</span></li>",
                escape(&message.text),
                ago(hub.uptime_s, message.heard_uptime_s),
            );
        }
        content.push_str("</ul>\n");
    }
    layout_with(hub, "/messages", "Messages", true, &content)
}

fn not_found(hub: &Hub) -> String {
    layout(
        hub,
        "",
        "Not found",
        "<h1>Page not found</h1>\n<p>The hub has no page at that address. <a href=\"/\">Go to the start page</a>.</p>\n",
    )
}
