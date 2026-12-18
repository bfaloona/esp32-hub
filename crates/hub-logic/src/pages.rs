//! The page router and the HTML for each page. A request goes in, a response comes out.
//! Pages are plain HTML with one stylesheet. Only `/post` has a script: one line that copies
//! the phone's clock into the form, and the form still works without it.

use alloc::format;
use alloc::string::{String, ToString};
use core::fmt::Write;
use core::net::Ipv4Addr;

use crate::board::{self, BATTERY_MAH, Part};
use crate::events::Area;
use crate::meshcore::us_radio_settings;
use crate::send_rules::{
    HUB_NODE_NAME, MAX_TYPED_NAME_BYTES, MIN_TEXT_BUDGET, PhoneKey, PostError, Refusal, check_post,
    normalize_text,
};
use crate::{Hub, QueueRefusal, form, http};

const STYLE: &str = include_str!("style.css");
const HTML: &str = "text/html; charset=utf-8";

/// Survival info pages, built into the binary: the name in the address, then the file.
/// File format: title, one-line summary, then paragraphs separated by blank lines.
const INFO_PAGES: [(&str, &str); 3] = [
    ("water", include_str!("../content/water.txt")),
    ("shelter", include_str!("../content/shelter.txt")),
    (
        "meeting-points",
        include_str!("../content/meeting-points.txt"),
    ),
];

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
    /// The `Host` header. `None` when the request has none, and in the simulator, which
    /// serves every host name.
    pub host: Option<&'a str>,
    /// Who sent the request, for the rate limit on posts.
    pub phone: PhoneKey,
}

impl<'a> Request<'a> {
    pub fn get(path: &'a str) -> Self {
        Request {
            method: Method::Get,
            path,
            body: "",
            host: None,
            phone: PhoneKey::Ip([0, 0, 0, 0]),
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

/// The paths phones fetch to check for a captive network. On the board, DNS sends every name
/// to the hub, so these requests arrive here. Android treats any status from 200 to 399 except
/// 204 as a captive network (AOSP NetworkStack, `CaptivePortalProbeResult.isPortalCode`). The
/// Apple and Windows paths are in the list, but their reaction to the redirect is not tested.
const PROBE_PATHS: [&str; 7] = [
    // Apple
    "/hotspot-detect.html",
    "/library/test/success.html",
    // Android
    "/generate_204",
    "/gen_204",
    // Windows: the probe file, and the page Windows opens in the browser for sign-in
    "/connecttest.txt",
    "/ncsi.txt",
    "/redirect",
];

/// The board's address on its own hotspot. The firmware's web, DHCP and DNS servers use it.
pub const HOTSPOT_ADDRESS: Ipv4Addr = Ipv4Addr::new(192, 168, 4, 1);

/// Where the board sends a probe: the start page at [`HOTSPOT_ADDRESS`]. Android opens the
/// `Location` as the sign-in page only when it is a full URL (AOSP `NetworkMonitor`,
/// `makeURL`), and the address keeps the phone off the probe's host name. The simulator is not
/// at that address, so it sends a probe to its own start page.
const HOTSPOT_START_PAGE: &str = "http://192.168.4.1/";

/// True for a request a phone sends to check for a captive network.
fn is_probe(request: &Request) -> bool {
    request.method == Method::Get && PROBE_PATHS.contains(&request.path)
}

/// True for a request to a name other than the hub's address. On the board, DNS sends every
/// name to the hub, so the apps on a joined phone reach it with their own hosts and paths.
fn is_for_another_host(request: &Request) -> bool {
    request.host.is_some_and(|host| {
        let name = host.split(':').next().unwrap_or(host);
        name.parse::<Ipv4Addr>() != Ok(HOTSPOT_ADDRESS)
    })
}

/// A redirect to the start page, with no body.
fn to_start_page(simulated: bool) -> Response {
    Response {
        status: 302,
        content_type: "",
        location: Some(if simulated { "/" } else { HOTSPOT_START_PAGE }),
        body: String::new(),
    }
}

pub(crate) fn route(hub: &mut Hub, request: &Request) -> Response {
    let simulated = hub.config.simulated;
    if is_probe(request) {
        hub.log(Area::Web, format!("probe {} redirected", request.path));
        return to_start_page(simulated);
    }
    // Not logged, and no page is built: a phone's apps can send many of these.
    if is_for_another_host(request) {
        return to_start_page(simulated);
    }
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
        (Method::Get, "/post") => post_page(hub, 200, None, "", ""),
        (Method::Post, "/post") => post_message(hub, request),
        (Method::Get, "/info") => html(200, info_index(hub)),
        (Method::Get, "/status") => html(200, status(hub)),
        (Method::Get, "/debug") => html(200, debug(hub)),
        (Method::Get, "/board") if simulated => html(200, board_page(hub)),
        (Method::Post, "/board") if simulated => switch_part(hub, request.body),
        (Method::Get, path) => match path.strip_prefix("/info/").and_then(info_page_file) {
            Some(file) => html(200, info_page(hub, path, file)),
            None => html(404, not_found(hub)),
        },
        _ => html(404, not_found(hub)),
    };
    log_request(hub, request, response.status);
    response
}

/// One line per page view. A page that reloads itself does not repeat its line.
fn log_request(hub: &mut Hub, request: &Request, status: u16) {
    // Browsers ask for this on their own. It is not a page view.
    if request.path == "/favicon.ico" {
        return;
    }
    // The path comes from the network, so keep only the start of it.
    let path: String = request.path.chars().take(40).collect();
    let repeat = request.method == Method::Get && status == 200 && hub.last_logged_path == path;
    if repeat {
        return;
    }
    hub.last_logged_path = path.clone();
    let method = match request.method {
        Method::Get => "GET",
        Method::Post => "POST",
    };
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

/// The largest page body the hub builds, in bytes. The figure is a placeholder: the share
/// of the firmware heap that is left after the Wi-Fi stack is not known yet.
pub const MAX_PAGE_BYTES: usize = 24 * 1024;
/// The pages that show text from the mesh. Tests and the fuzz target check their size.
pub const MESH_TEXT_PAGES: [&str; 3] = ["/messages", "/status", "/debug"];
/// Room for the head, navigation and banner of a page.
const FRAME_BYTES: usize = 2048;
/// Room for the end of a page: closing tags, a note and the footer.
const PAGE_END_BYTES: usize = 512;
/// The markup around one message or node, with the longest time and hop count text.
const ITEM_MARKUP_BYTES: usize = 128;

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
pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(escaped_len(text));
    escape_into(&mut out, text);
    out
}

/// Escape text onto the end of a page, with no String of its own.
fn escape_into(out: &mut String, text: &str) {
    for c in text.chars() {
        match escaped(c) {
            Some(entity) => out.push_str(entity),
            None => out.push(c),
        }
    }
}

/// The length of `text` once escaped, so a page can size its buffer before it writes.
fn escaped_len(text: &str) -> usize {
    text.chars()
        .map(|c| escaped(c).map_or(c.len_utf8(), str::len))
        .sum()
}

/// A sender or node name as a page shows it.
fn display_name(name: &str) -> &str {
    if name.is_empty() { "(no name)" } else { name }
}

/// How long ago something happened, from two uptime values.
fn ago(now_s: u32, then_s: u32) -> String {
    let seconds = now_s.saturating_sub(then_s);
    if seconds < 60 {
        "just now".to_string()
    } else {
        format!("{} ago", duration(seconds))
    }
}

/// How long ago a message was heard. A message restored from flash has no honest age:
/// uptime restarted, and the sender's clock is not verified.
fn heard_ago(now_s: u32, heard_s: Option<u32>) -> String {
    match heard_s {
        Some(then_s) => ago(now_s, then_s),
        None => "heard before the restart".to_string(),
    }
}

fn duration(seconds: u32) -> String {
    match seconds {
        0..=59 => format!("{seconds} s"),
        60..=3599 => format!("{} min", seconds / 60),
        3600..=86_399 => format!("{} h {} min", seconds / 3600, seconds % 3600 / 60),
        _ => format!("{} d {} h", seconds / 86_400, seconds % 86_400 / 3600),
    }
}

pub(crate) fn hops(count: u8) -> String {
    match count {
        0 => "heard directly".to_string(),
        1 => "1 hop".to_string(),
        n => format!("{n} hops"),
    }
}

/// Microamps as milliamps with one decimal place.
fn milliamps(ua: u32) -> String {
    format!("{}.{} mA", ua / 1000, ua % 1000 / 100)
}

/// A run time in hours, with days beside it when that reads better.
fn run_time(hours: u32) -> String {
    if hours >= 48 {
        format!(
            "{hours} hours ({}.{} days)",
            hours / 24,
            hours % 24 * 10 / 24
        )
    } else {
        format!("{hours} hours")
    }
}

/// A page with fixed content in the frame: head, navigation, footer.
fn layout(hub: &Hub, path: &str, title: &str, content: &str) -> String {
    let mut out = open_page(
        hub,
        path,
        title,
        false,
        FRAME_BYTES + content.len() + PAGE_END_BYTES,
    );
    out.push_str(content);
    close_page(hub, out)
}

/// The start of a page, up to `<main>`. A page with mesh text writes its content straight
/// after this, so the page is never held twice. `reload` makes the browser fetch the page
/// again every few seconds, without JavaScript.
fn open_page(hub: &Hub, path: &str, title: &str, reload: bool, capacity: usize) -> String {
    let mut out = String::with_capacity(capacity);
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
    let nav = [
        ("/", "Home", true),
        ("/messages", "Messages", true),
        ("/info", "Info", true),
        ("/status", "Status", true),
        ("/board", "Board", hub.config.simulated),
        ("/debug", "Debug", hub.config.teaching),
    ];
    for (href, label, shown) in nav {
        if !shown {
            continue;
        }
        // An info page keeps "Info" marked.
        let current = href == path || (href != "/" && path.starts_with(href));
        let current = if current {
            " aria-current=\"page\""
        } else {
            ""
        };
        let _ = write!(out, "<a href=\"{href}\"{current}>{label}</a>");
    }
    out.push_str("</nav>\n");
    if hub.config.simulated && !hub.board.hotspot_up() {
        out.push_str(
            "<p class=\"banner\"><b>The hotspot is down.</b> On the real hub, phones could not \
             reach these pages right now. The simulator keeps serving them so you can \
             <a href=\"/board\">switch it back on</a>.</p>\n",
        );
    }
    out.push_str("<main>\n");
    out
}

/// The end of a page, from `</main>`.
fn close_page(hub: &Hub, mut out: String) -> String {
    out.push_str("</main>\n");
    if hub.config.simulated {
        out.push_str(
            "<footer><span class=\"tag\">Simulator</span> This Mac is standing in for the hub. ",
        );
        out.push_str(if hub.config.fake_traffic {
            "The radio traffic and the battery are fake.</footer>\n"
        } else {
            "Radio traffic comes only from a MeshCore node, when one is connected. \
             The battery is fake.</footer>\n"
        });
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
         <li><a href=\"/info\">Survival info<span>Short pages to read when you need them</span></a></li>\n\
         <li><a href=\"/status\">Status<span>Battery, radios heard, how long the hub has been up</span></a></li>\n\
         </ul>\n",
    )
}

fn not_found(hub: &Hub) -> String {
    layout(
        hub,
        "",
        "Not found",
        "<h1>Page not found</h1>\n<p>The hub has no page at that address. <a href=\"/\">Go to the start page</a>.</p>\n",
    )
}

fn messages(hub: &mut Hub) -> String {
    hub.store.mark_read();
    const INTRO: &str = "<h1>Messages</h1>\n\
         <p class=\"muted\">The public channel of the MeshCore radio network, newest first. \
         <a href=\"/post\">Post a message</a>. A name is whatever the sender typed; nobody checks it.</p>\n";

    // Measure first, newest first, so the page gets one buffer of the size it needs and
    // stays within the limit.
    let list_limit = MAX_PAGE_BYTES - FRAME_BYTES - INTRO.len() - PAGE_END_BYTES;
    let mut list_bytes = 0;
    let mut shown = 0;
    for message in hub.store.messages() {
        let item = escaped_len(display_name(&message.sender))
            + escaped_len(&message.text)
            + ITEM_MARKUP_BYTES;
        if list_bytes + item > list_limit {
            break;
        }
        list_bytes += item;
        shown += 1;
    }
    let left_out = hub.store.message_count() - shown;

    let hub: &Hub = hub;
    let capacity = FRAME_BYTES + INTRO.len() + list_bytes + PAGE_END_BYTES;
    let mut out = open_page(hub, "/messages", "Messages", true, capacity);
    out.push_str(INTRO);
    if hub.store.message_count() == 0 {
        out.push_str(
            "<p>Nothing heard yet. Messages show up here as the radio picks them up.</p>\n",
        );
    } else {
        out.push_str("<ul class=\"cards\">\n");
        for message in hub.store.messages().take(shown) {
            out.push_str("<li class=\"item msg\"><b>");
            escape_into(&mut out, display_name(&message.sender));
            out.push_str("</b><p>");
            escape_into(&mut out, &message.text);
            let _ = writeln!(
                out,
                "</p><span>{} · {}</span></li>",
                heard_ago(hub.uptime_s, message.heard_uptime_s),
                hops(message.hops),
            );
        }
        out.push_str("</ul>\n");
        if left_out > 0 {
            let _ = writeln!(
                out,
                "<p class=\"muted\">Older messages are not shown: {left_out} more did not fit \
                 on the page.</p>"
            );
        }
    }
    close_page(hub, out)
}

/// The fixed part of the post page: intro, notice markup, form and script.
const POST_FIXED_BYTES: usize = 1024;

/// The post page, with the form filled with what the phone sent and `notice` above it.
fn post_page(hub: &Hub, status: u16, notice: Option<&str>, name: &str, text: &str) -> Response {
    // The simulator takes bodies larger than the board does. A refill clipped to the board's
    // body limit keeps the escaped page within MAX_PAGE_BYTES.
    let name = clip_bytes(name, http::MAX_BODY_BYTES);
    let text = clip_bytes(text, http::MAX_BODY_BYTES);
    let capacity = FRAME_BYTES
        + POST_FIXED_BYTES
        + notice.map_or(0, str::len)
        + escaped_len(name)
        + escaped_len(text)
        + PAGE_END_BYTES;
    let mut out = open_page(hub, "/post", "Post to the mesh", false, capacity);
    let _ = writeln!(
        out,
        "<h1>Post to the mesh</h1>\n\
         <p class=\"muted\">Your post goes out on the Public channel as \
         \"{HUB_NODE_NAME}: your name: your message\". Anyone in radio range can read it.</p>"
    );
    if let Some(notice) = notice {
        let _ = writeln!(out, "<p class=\"banner\">{notice}</p>");
    }
    let _ = write!(
        out,
        "<form method=\"post\" action=\"/post\">\n\
         <p><label for=\"name\">Your name</label><br>\n\
         <input id=\"name\" name=\"name\" maxlength=\"{MAX_TYPED_NAME_BYTES}\" \
         aria-describedby=\"name-hint\" required value=\""
    );
    escape_into(&mut out, name);
    let _ = write!(
        out,
        "\"></p>\n\
         <p class=\"muted\" id=\"name-hint\">A nickname is safer than your real name.</p>\n\
         <p><label for=\"text\">Message</label><br>\n\
         <textarea id=\"text\" name=\"text\" rows=\"4\" maxlength=\"{MIN_TEXT_BUDGET}\" \
         required>"
    );
    escape_into(&mut out, text);
    out.push_str(
        "</textarea></p>\n\
         <input type=\"hidden\" id=\"t\" name=\"t\">\n\
         <button>Post</button>\n</form>\n\
         <script>document.getElementById('t').value=Math.floor(Date.now()/1000)</script>\n",
    );
    html(status, close_page(hub, out))
}

/// The start of `text`, at most `max` bytes, cut at a character boundary.
fn clip_bytes(text: &str, max: usize) -> &str {
    let mut end = max.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

const BAD_FORM: &str = "The form did not arrive whole. Try again.";
const NOT_READY: &str = "The radio is not ready to send yet. Try again in a minute.";

/// Handle the /post form: `name=Robin&text=hi&t=1796083200`. `t`, the phone's clock, is
/// optional.
fn post_message(hub: &mut Hub, request: &Request) -> Response {
    let name = form::field(request.body, "name");
    let text = form::field(request.body, "text");
    let (Ok(Some(name)), Ok(Some(text))) = (&name, &text) else {
        let refill = |field: &Result<Option<String>, form::FormError>| {
            field.clone().ok().flatten().unwrap_or_default()
        };
        return post_page(hub, 400, Some(BAD_FORM), &refill(&name), &refill(&text));
    };
    let post = match check_post(HUB_NODE_NAME, name, text) {
        Ok(post) => post,
        Err(error) => {
            let notice = post_error_text(error, text);
            return post_page(hub, 400, Some(&notice), name, text);
        }
    };
    // A missing or unreadable time is not an error: the post goes out with the hub's clock.
    let phone_time = form::field(request.body, "t")
        .ok()
        .flatten()
        .and_then(|t| t.parse::<u32>().ok());
    match hub.queue_post(post, request.phone, phone_time) {
        Ok(()) => {}
        Err(QueueRefusal::NotReady) => return post_page(hub, 503, Some(NOT_READY), name, text),
        Err(QueueRefusal::Limited(refusal)) => {
            let notice = match refusal {
                Refusal::PhoneTooSoon { wait_s } => format!("You can post again in {wait_s} s."),
                Refusal::HubBusy { wait_s } => format!(
                    "The hub has sent 10 posts in the last 10 minutes. Try again in {} min.",
                    wait_s.div_ceil(60)
                ),
            };
            return post_page(hub, 429, Some(&notice), name, text);
        }
    }
    Response {
        status: 303,
        content_type: HTML,
        location: Some("/messages"),
        body: String::new(),
    }
}

/// What the post page says about a post that breaks a rule.
fn post_error_text(error: PostError, text: &str) -> String {
    match error {
        PostError::NameEmpty => "Type a name.".to_string(),
        PostError::NameTooLong => {
            format!("That name is too long; the limit is {MAX_TYPED_NAME_BYTES} bytes.")
        }
        PostError::NameReserved(c) => format!("A name cannot contain {}.", escape(&c.to_string())),
        PostError::TextEmpty => "Type a message.".to_string(),
        PostError::TextTooLong { max_bytes } => {
            let n = normalize_text(text).len();
            format!("That message is {n} bytes; the limit is {max_bytes} with your name.")
        }
        PostError::ControlCharacter => {
            "The name or message has a hidden control character. Remove it and try again."
                .to_string()
        }
    }
}

fn info_page_file(name: &str) -> Option<&'static str> {
    INFO_PAGES
        .iter()
        .find(|(page, _)| *page == name)
        .map(|(_, file)| *file)
}

const PLACEHOLDER_NOTE: &str = "<p class=\"banner\"><b>Placeholder.</b> These pages show where survival info will go. \
     They hold no real advice yet.</p>\n";

fn info_index(hub: &Hub) -> String {
    let mut content = String::from("<h1>Survival info</h1>\n");
    content.push_str(PLACEHOLDER_NOTE);
    content.push_str("<ul class=\"cards\">\n");
    for (name, file) in INFO_PAGES {
        let mut lines = file.lines();
        let title = escape(lines.next().unwrap_or(name));
        let summary = escape(lines.next().unwrap_or(""));
        let _ = writeln!(
            content,
            "<li><a href=\"/info/{name}\">{title}<span>{summary}</span></a></li>"
        );
    }
    content.push_str("</ul>\n");
    layout(hub, "/info", "Survival info", &content)
}

fn info_page(hub: &Hub, path: &str, file: &str) -> String {
    let mut lines = file.lines();
    let title = lines.next().unwrap_or("");
    let mut content = format!("<h1>{}</h1>\n", escape(title));
    content.push_str(PLACEHOLDER_NOTE);
    // The second line is the summary for the index. Paragraphs follow.
    for paragraph in lines.skip(1).filter(|line| !line.trim().is_empty()) {
        let _ = writeln!(content, "<p>{}</p>", escape(paragraph));
    }
    content.push_str("<p><a href=\"/info\">All survival info</a></p>\n");
    layout(hub, path, title, &content)
}

const SIMULATED_TAG: &str = " <span class=\"tag\">simulated</span>";

/// The label for a value that is fake when `fake` is true.
fn simulated_tag(fake: bool) -> &'static str {
    if fake { SIMULATED_TAG } else { "" }
}

fn battery_text(hub: &Hub) -> String {
    match hub.battery_percent {
        Some(percent) => format!("{percent}%{}", simulated_tag(hub.config.simulated)),
        None => "not measured yet".to_string(),
    }
}

fn last_message_text(hub: &Hub) -> String {
    match hub.store.messages().next() {
        Some(message) => heard_ago(hub.uptime_s, message.heard_uptime_s),
        None => "none yet".to_string(),
    }
}

fn status(hub: &Hub) -> String {
    let node_bytes: usize = hub
        .store
        .nodes()
        .iter()
        .map(|node| escaped_len(display_name(&node.name)) + ITEM_MARKUP_BYTES)
        .sum();
    // The summary list and the heading of the node list fit in 1 KB.
    let capacity = FRAME_BYTES + 1024 + node_bytes + PAGE_END_BYTES;
    let mut content = open_page(hub, "/status", "Status", true, capacity);
    content.push_str("<h1>Status</h1>\n<dl>\n");
    let _ = write!(
        content,
        "<dt>Battery</dt><dd>{}</dd>\n\
         <dt>Nodes heard</dt><dd>{}{sim}</dd>\n\
         <dt>Last message</dt><dd>{}{sim}</dd>\n\
         <dt>Up for</dt><dd>{}</dd>\n\
         <dt>Mode</dt><dd>{}</dd>\n</dl>\n",
        battery_text(hub),
        hub.store.nodes().len(),
        last_message_text(hub),
        duration(hub.uptime_s),
        hub.board.mode().name(),
        sim = simulated_tag(hub.config.fake_traffic),
    );
    if !hub.store.nodes().is_empty() {
        content.push_str(
            "<h2>Nodes heard</h2>\n\
             <p class=\"muted\">Other radios that have announced themselves. \
             The names are not checked.</p>\n<ul class=\"cards\">\n",
        );
        let mut nodes: alloc::vec::Vec<_> = hub.store.nodes().iter().collect();
        nodes.sort_by_key(|node| core::cmp::Reverse(node.heard_uptime_s));
        for node in nodes {
            content.push_str("<li class=\"item\"><b>");
            escape_into(&mut content, display_name(&node.name));
            let _ = writeln!(
                content,
                "</b><span>{} · {}</span></li>",
                node.kind.label(),
                ago(hub.uptime_s, node.heard_uptime_s),
            );
        }
        content.push_str("</ul>\n");
    }
    close_page(hub, content)
}

const GLOSSARY: [(&str, &str); 7] = [
    (
        "Core board",
        "The small always-on board (Elecrow ThinkNode M2): processor, LoRa radio, small screen.",
    ),
    (
        "Display board",
        "The 7 inch touchscreen board. It is off most of the time.",
    ),
    (
        "Core mode",
        "Only the core board runs, with its hotspot up.",
    ),
    (
        "Expanded mode",
        "Both boards run. The display board adds the touchscreen.",
    ),
    (
        "Standby",
        "Core mode with the hotspot off. The radio still listens and stores messages.",
    ),
    (
        "MeshCore",
        "A radio network of small LoRa devices that pass text messages along, with no internet.",
    ),
    (
        "Public channel",
        "The MeshCore channel that every node can read, because its key is published.",
    ),
];

/// How many recent events the debug page lists.
const DEBUG_EVENTS: usize = 20;
/// The debug page without its event lines: state, screen, areas, radio settings, glossary.
const DEBUG_FIXED_BYTES: usize = 4 * 1024;

fn debug(hub: &Hub) -> String {
    if !hub.config.teaching {
        return layout(
            hub,
            "/debug",
            "Debug",
            "<h1>Debug</h1>\n<p>The teaching output is off. Start the simulator without \
             <code>--quiet</code> to see it.</p>\n",
        );
    }
    let event_bytes: usize = hub
        .events
        .recent()
        .take(DEBUG_EVENTS)
        .map(|event| escaped_len(&event.text) + ITEM_MARKUP_BYTES)
        .sum();
    let capacity = FRAME_BYTES + DEBUG_FIXED_BYTES + event_bytes + PAGE_END_BYTES;
    let mut content = open_page(hub, "/debug", "Debug", true, capacity);
    content.push_str(
        "<h1>Debug</h1>\n\
         <p class=\"muted\">What the hub is doing and why. The same event lines print in the terminal.</p>\n\
         <h2>State now</h2>\n<dl>\n",
    );
    let _ = write!(
        content,
        "<dt>Mode</dt><dd>{}</dd>\n\
         <dt>Up for</dt><dd>{}</dd>\n\
         <dt>Messages stored</dt><dd>{} ({} unread)</dd>\n\
         <dt>Nodes heard</dt><dd>{}</dd>\n\
         <dt>Battery</dt><dd>{}</dd>\n",
        hub.board.mode().name(),
        duration(hub.uptime_s),
        hub.store.message_count(),
        hub.store.unread(),
        hub.store.nodes().len(),
        battery_text(hub),
    );
    for part in Part::ALL {
        let _ = writeln!(
            content,
            "<dt>{}</dt><dd>{}</dd>",
            part.name(),
            part.state_label(hub.board.is_on(part)).to_lowercase(),
        );
    }
    content.push_str("</dl>\n");

    content.push_str(
        "<h2>Small screen</h2>\n<p class=\"muted\">The text the core board's OLED shows.</p>\n<pre>",
    );
    let lines = hub.screen_lines();
    if lines.is_empty() {
        content.push_str("(screen off)");
    }
    for line in &lines {
        content.push_str(&escape(line));
        content.push('\n');
    }
    content.push_str("</pre>\n");

    content.push_str("<h2>Areas</h2>\n<dl>\n");
    for area in Area::ALL {
        let _ = writeln!(
            content,
            "<dt><code>{}</code></dt><dd>{}</dd>",
            area.label(),
            area.explain()
        );
    }
    content.push_str("</dl>\n");

    content.push_str(
        "<h2>Recent events</h2>\n<table>\n<tr><th>At</th><th>Area</th><th>Event</th></tr>\n",
    );
    for event in hub.events.recent().take(DEBUG_EVENTS) {
        let _ = writeln!(
            content,
            "<tr><td>{}</td><td><code>{}</code></td><td>{}</td></tr>",
            duration(event.uptime_s),
            event.area.label(),
            escape(&event.text),
        );
    }
    content.push_str("</table>\n");

    content.push_str(
        "<h2>Radio settings</h2>\n\
         <p class=\"muted\">What MeshCore uses in the US. The simulator has no radio; \
         the real board will be set to these.</p>\n\
         <table>\n<tr><th>Setting</th><th>Value</th><th>Source</th></tr>\n",
    );
    for setting in us_radio_settings() {
        let _ = writeln!(
            content,
            "<tr><td>{}</td><td>{}</td><td>{}</td></tr>",
            setting.name,
            setting.value,
            escape(setting.source),
        );
    }
    content.push_str("</table>\n<h2>Glossary</h2>\n<dl>\n");
    for (term, meaning) in GLOSSARY {
        let _ = writeln!(content, "<dt>{term}</dt><dd>{meaning}</dd>");
    }
    content.push_str("</dl>\n");
    close_page(hub, content)
}

fn board_page(hub: &Hub) -> String {
    let board = &hub.board;
    let total = board.total_ua();
    let mut content = String::from(
        "<h1>Board</h1>\n\
         <p class=\"muted\">Switch parts of the core board on and off to see what each one costs. \
         Every figure is an estimate from a datasheet until the real board is measured.</p>\n",
    );
    let _ = write!(
        content,
        "<p>Now in <b>{}</b>.</p>\n\
         <p class=\"total\">{} <span class=\"tag\">estimate</span></p>\n\
         <p>About <b>{}</b> on a 10,000 mAh battery.</p>\n",
        board.mode().name(),
        milliamps(total),
        run_time(board::run_time_hours(BATTERY_MAH, total)),
    );
    content.push_str("<p class=\"muted\">Left out of the total, because no figure has a source: ");
    for name in board.unknown_parts().map(Part::name) {
        content.push_str(&name.to_lowercase());
        content.push_str(", ");
    }
    content.push_str(
        "the rest of the board (regulator, charger, lights). The real total is higher.</p>\n",
    );

    content.push_str("<ul class=\"cards\">\n");
    for part in Part::ALL {
        let on = board.is_on(part);
        let figure = match board.part_ua(part) {
            Some(ua) => format!("{} <span class=\"tag\">estimate</span>", milliamps(ua)),
            None => "unknown".to_string(),
        };
        let blocked = part == Part::Hotspot && on && !board.hotspot_up();
        let _ = write!(
            content,
            "<li class=\"item\"><div class=\"part\"><div><h2>{name}</h2>{about}</div>\n\
             <form method=\"post\" action=\"/board\">\
             <input type=\"hidden\" name=\"part\" value=\"{slug}\">\
             <input type=\"hidden\" name=\"state\" value=\"{next}\">\
             <button{class} aria-label=\"{name}: {label}. Switch to {next_label}\">{label}</button></form></div>\n\
             <p>Drawing now: <b>{figure}</b>{blocked}</p>\n\
             <p class=\"src\">{source}</p></li>\n",
            name = part.name(),
            about = part.about(),
            slug = part.slug(),
            next = if on { "off" } else { "on" },
            class = if on { "" } else { " class=\"is-off\"" },
            label = part.state_label(on),
            next_label = part.state_label(!on).to_lowercase(),
            blocked = if blocked {
                " (down while the processor sleeps)"
            } else {
                ""
            },
            source = part.source(),
        );
    }
    content.push_str("</ul>\n");

    let _ = write!(
        content,
        "<h2>Cross-check</h2>\n\
         <p>Elecrow gives one figure for the whole board: <b>{}</b> with the screen off, which is \
         about <b>{}</b> on the same battery. It is not added to the total above, because it \
         already contains those parts.</p>\n\
         <p class=\"src\">{}</p>\n\
         <p class=\"src\">The chip figures above are at 3.3 V and Elecrow's are at the battery. \
         The regulator between them is one more reason these are estimates.</p>\n\
         <h2>Modes</h2>\n<dl>\n\
         <dt>Core mode</dt><dd>Only the core board runs, with its hotspot up.</dd>\n\
         <dt>Expanded mode</dt><dd>The display board is on too.</dd>\n\
         <dt>Standby</dt><dd>The hotspot is off. The radio still listens and stores messages.</dd>\n\
         </dl>\n",
        milliamps(board::ELECROW_SCREEN_OFF_UA),
        run_time(board::run_time_hours(
            BATTERY_MAH,
            board::ELECROW_SCREEN_OFF_UA
        )),
        board::ELECROW_SOURCE,
    );
    layout(hub, "/board", "Board", &content)
}

/// Handle the /board form: `part=hotspot&state=off`.
fn switch_part(hub: &mut Hub, body: &str) -> Response {
    let field = |name: &str| {
        body.split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value)
    };
    let part = field("part").and_then(Part::from_slug);
    let on = match field("state") {
        Some("on") => Some(true),
        Some("off") => Some(false),
        _ => None,
    };
    let (Some(part), Some(on)) = (part, on) else {
        return html(
            400,
            layout(
                hub,
                "/board",
                "Bad request",
                "<h1>That switch does not exist</h1>\n<p><a href=\"/board\">Back to the board</a></p>\n",
            ),
        );
    };
    hub.switch_part(part, on);
    Response {
        status: 303,
        content_type: HTML,
        location: Some("/board"),
        body: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::heard::{Heard, MAX_NAME_BYTES, MAX_TEXT_BYTES, MessageHeard};
    use crate::meshcore::{PUBLIC_CHANNEL_KEY, encode_advert, encode_group_text};
    use crate::store::{MAX_MESSAGES, MAX_NODES};
    use crate::test_board_hub;
    use crate::test_hub as hub;
    use alloc::vec::Vec;
    use rstest::rstest;

    #[test]
    fn the_start_page_names_the_hotspot_address() {
        assert_eq!(HOTSPOT_START_PAGE, format!("http://{HOTSPOT_ADDRESS}/"));
    }

    // The paths are written out, not read from PROBE_PATHS, so a path dropped from the list
    // fails here.
    #[rstest]
    fn a_probe_is_redirected_to_the_start_page(
        #[values(
            "/hotspot-detect.html",
            "/library/test/success.html",
            "/generate_204",
            "/gen_204",
            "/connecttest.txt",
            "/ncsi.txt",
            "/redirect"
        )]
        path: &str,
    ) {
        let response = test_board_hub().handle(&Request::get(path));
        assert_eq!(response.status, 302);
        assert_eq!(response.location, Some(HOTSPOT_START_PAGE));
        assert!(response.body.is_empty());

        let response = hub().handle(&Request::get(path));
        assert_eq!((response.status, response.location), (302, Some("/")));
    }

    #[rstest]
    #[case::another_name(Some("example.com"), 302)]
    #[case::another_address_with_a_port(Some("10.0.0.1:8080"), 302)]
    #[case::the_hub(Some("192.168.4.1"), 200)]
    #[case::the_hub_with_a_port(Some("192.168.4.1:80"), 200)]
    #[case::no_host(None, 200)]
    fn a_request_for_another_host_goes_to_the_start_page(
        #[case] host: Option<&str>,
        #[case] status: u16,
    ) {
        let mut hub = test_board_hub();
        hub.handle(&Request::get("/"));
        hub.take_new_events();
        let response = hub.handle(&Request {
            host,
            ..Request::get("/messages")
        });
        assert_eq!(response.status, status);
        if status == 302 {
            assert_eq!(response.location, Some(HOTSPOT_START_PAGE));
            assert!(response.body.is_empty());
            assert!(hub.take_new_events().is_empty(), "a redirect is not logged");
        }
    }

    #[test]
    fn a_probe_leaves_one_log_line() {
        let mut hub = test_board_hub();
        hub.handle(&Request::get("/"));
        // The first request also logs the screen's first lines; start after them.
        hub.take_new_events();
        hub.handle(&Request::get("/generate_204"));
        let events = hub.take_new_events();
        let lines: Vec<&str> = events.iter().map(|e| e.text.as_str()).collect();
        assert_eq!(lines, ["probe /generate_204 redirected"]);
    }

    #[rstest]
    #[case::a_normal_page(Request::get("/messages"), 200)]
    #[case::an_unknown_path(Request::get("/generate_205"), 404)]
    #[case::a_post_to_a_probe_path(
        Request { method: Method::Post, ..Request::get("/generate_204") },
        404
    )]
    fn other_requests_are_not_redirected(#[case] request: Request, #[case] status: u16) {
        let response = test_board_hub().handle(&request);
        assert_eq!((response.status, response.location), (status, None));
    }

    #[test]
    fn escape_makes_mesh_text_safe_for_html() {
        assert_eq!(
            escape("5 > 3 & <b>\"it's\"</b>"),
            "5 &gt; 3 &amp; &lt;b&gt;&quot;it&#39;s&quot;&lt;/b&gt;"
        );
    }

    /// A hub whose store a stranger has filled through the radio: every message, sender and
    /// node name at its longest, all of `"`, the character that grows most when escaped.
    fn hostile_hub() -> Hub {
        let mut hub = hub();
        let name = "\"".repeat(MAX_NAME_BYTES);
        for n in 0..MAX_MESSAGES as u32 {
            let text = "\"".repeat(MAX_TEXT_BYTES - 4) + &format!("{n:04}");
            // Past what fits in one MeshCore packet, so the store is fed directly.
            let plain = format!("{name}: {text}");
            let message = MessageHeard::from_plain(n, plain.as_bytes());
            hub.on_heard(plain.len(), 0, Heard::Message(message));
        }
        for n in 0..MAX_NODES as u8 {
            hub.on_packet(&encode_advert(&[n; 32], 1, 1, &name));
        }
        hub
    }

    #[test]
    fn a_full_hostile_store_keeps_each_page_within_its_size_limit() {
        let mut hub = hostile_hub();
        for path in MESH_TEXT_PAGES {
            let body = hub.handle(&Request::get(path)).body;
            assert!(body.len() <= MAX_PAGE_BYTES, "{path}: {} bytes", body.len());
            assert!(
                body.capacity() <= MAX_PAGE_BYTES,
                "{path}: {} capacity",
                body.capacity()
            );
        }
    }

    #[test]
    fn a_hostile_post_keeps_the_refilled_page_within_its_size_limit() {
        let quotes = "%22".repeat(4096);
        let body = format!("name={quotes}&text={quotes}");
        let response = hub().handle(&Request {
            method: Method::Post,
            body: &body,
            ..Request::get("/post")
        });
        assert_eq!(response.status, 400);
        assert!(response.body.len() <= MAX_PAGE_BYTES);
        assert!(response.body.capacity() <= MAX_PAGE_BYTES);
    }

    #[test]
    fn markup_from_the_mesh_is_shown_as_text() {
        let mut hub = hub();
        let markup = "<script>x</script>";
        hub.on_packet(&encode_group_text(
            &PUBLIC_CHANNEL_KEY,
            1,
            markup,
            markup,
            &[],
        ));
        hub.on_packet(&encode_advert(&[1; 32], 1, 1, markup));
        for path in MESH_TEXT_PAGES {
            let body = hub.handle(&Request::get(path)).body;
            assert!(!body.contains("<script"), "{path} has raw markup");
            assert!(
                body.contains("&lt;script&gt;"),
                "{path} does not show the markup"
            );
        }
    }

    #[test]
    fn a_simulator_with_live_traffic_labels_only_the_battery_as_fake() {
        let mut live = Hub::new(crate::Config {
            simulated: true,
            fake_traffic: false,
            teaching: true,
        });
        live.set_battery_percent(Some(87));
        let body = live.handle(&Request::get("/status")).body;
        assert!(body.contains("Radio traffic comes only from a MeshCore node"));
        assert_eq!(body.matches(SIMULATED_TAG).count(), 1);

        let mut fake = hub();
        fake.set_battery_percent(Some(87));
        let body = fake.handle(&Request::get("/status")).body;
        assert!(body.contains("The radio traffic and the battery are fake"));
        assert_eq!(body.matches(SIMULATED_TAG).count(), 3);
    }

    #[test]
    fn the_message_page_says_when_it_leaves_older_messages_out() {
        let body = hostile_hub().handle(&Request::get("/messages")).body;
        assert!(body.contains("Older messages are not shown"));
    }

    #[test]
    fn the_message_page_shows_every_stored_message_of_ordinary_length() {
        let mut hub = hub();
        for n in 0..MAX_MESSAGES as u32 {
            let text = format!("{n:03} Water at the north gate, bring a bottle and a filter.");
            hub.on_packet(&encode_group_text(
                &PUBLIC_CHANNEL_KEY,
                n,
                "Wren",
                &text,
                &[],
            ));
        }
        let body = hub.handle(&Request::get("/messages")).body;
        assert_eq!(body.matches("class=\"item msg\"").count(), MAX_MESSAGES);
        assert!(!body.contains("Older messages are not shown"));
    }

    #[rstest]
    #[case::seconds(59, "59 s")]
    #[case::one_minute(60, "1 min")]
    #[case::minutes(3599, "59 min")]
    #[case::one_hour(3600, "1 h 0 min")]
    #[case::days(90_000, "1 d 1 h")]
    fn duration_picks_the_unit_that_fits(#[case] seconds: u32, #[case] text: &str) {
        assert_eq!(duration(seconds), text);
    }

    #[rstest]
    #[case::first_minute(100, 50, "just now")]
    #[case::minutes(200, 80, "2 min ago")]
    // An event stamped later than now must not underflow.
    #[case::stamped_later_than_now(5, 10, "just now")]
    fn ago_says_just_now_for_the_first_minute(
        #[case] now: u32,
        #[case] then: u32,
        #[case] text: &str,
    ) {
        assert_eq!(ago(now, then), text);
    }

    #[rstest]
    #[case::tenths(92_600, "92.6 mA")]
    #[case::rounds_down(4_650, "4.6 mA")]
    #[case::zero(0, "0.0 mA")]
    fn milliamps_keeps_one_decimal_place(#[case] microamps: u32, #[case] text: &str) {
        assert_eq!(milliamps(microamps), text);
    }

    #[rstest]
    #[case::under_two_days(47, "47 hours")]
    #[case::over_two_days(108, "108 hours (4.5 days)")]
    fn run_time_adds_days_from_two_days_up(#[case] hours: u32, #[case] text: &str) {
        assert_eq!(run_time(hours), text);
    }
}
