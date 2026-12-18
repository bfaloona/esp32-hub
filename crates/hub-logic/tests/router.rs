//! Asks the router for every page and checks the status code and a known heading.

use hub_logic::clock::EARLIEST_UNIX;
use hub_logic::message_log::SavedMessage;
use hub_logic::send_rules::PhoneKey;
use hub_logic::{Config, Hub, Method, Request, Response};
use rstest::rstest;

const PHONE_A: PhoneKey = PhoneKey::Mac([2, 0, 0, 0, 0, 1]);

fn hub(simulated: bool) -> Hub {
    Hub::new(Config {
        simulated,
        fake_traffic: simulated,
        teaching: true,
    })
}

fn post_board(hub: &mut Hub, body: &str) -> Response {
    hub.handle(&Request {
        method: Method::Post,
        path: "/board",
        body,
        host: None,
        phone: PHONE_A,
    })
}

/// A hub whose companion has checked its radio and given its clock.
fn ready_hub() -> Hub {
    let mut hub = hub(false);
    hub.set_mesh_ready(true);
    hub.on_companion_clock(EARLIEST_UNIX);
    hub
}

fn post(hub: &mut Hub, body: &str, phone: PhoneKey, uptime_s: u32) -> Response {
    hub.tick(uptime_s);
    hub.handle(&Request {
        method: Method::Post,
        path: "/post",
        body,
        host: None,
        phone,
    })
}

// A new page gets a row here. The case name shows in the test report.
#[rstest]
#[case::landing("/", 200, "<h1>You're connected to the hub</h1>")]
#[case::messages("/messages", 200, "<h1>Messages</h1>")]
#[case::post("/post", 200, "<h1>Post to the mesh</h1>")]
#[case::info("/info", 200, "<h1>Survival info</h1>")]
#[case::info_water("/info/water", 200, "<h1>Water</h1>")]
#[case::info_shelter("/info/shelter", 200, "<h1>Shelter and warmth</h1>")]
#[case::info_meeting_points("/info/meeting-points", 200, "<h1>Meeting points</h1>")]
#[case::info_unknown("/info/no-such-page", 404, "<h1>Page not found</h1>")]
#[case::status("/status", 200, "<h1>Status</h1>")]
#[case::board("/board", 200, "<h1>Board</h1>")]
#[case::debug("/debug", 200, "<h1>Debug</h1>")]
#[case::unknown("/no-such-page", 404, "<h1>Page not found</h1>")]
fn every_page_answers_with_its_heading(
    #[case] path: &str,
    #[case] status: u16,
    #[case] heading: &str,
) {
    let response = hub(true).handle(&Request::get(path));
    assert_eq!(response.status, status);
    assert!(response.body.contains(heading), "{path} lacks {heading}");
    assert!(response.content_type.starts_with("text/html"));
}

#[test]
fn the_stylesheet_is_served_as_css() {
    let style = hub(true).handle(&Request::get("/style.css"));
    assert_eq!(style.status, 200);
    assert!(style.content_type.starts_with("text/css"));
}

#[test]
fn a_board_switch_redirects_to_the_board_page() {
    let response = post_board(&mut hub(true), "part=hotspot&state=off");
    assert_eq!((response.status, response.location), (303, Some("/board")));
}

#[test]
fn the_landing_page_says_when_the_hotspot_is_down() {
    let mut hub = hub(true);
    post_board(&mut hub, "part=hotspot&state=off");
    let landing = hub.handle(&Request::get("/"));
    assert!(landing.body.contains("The hotspot is down."));
}

#[test]
fn the_screen_switch_blanks_the_small_screen() {
    let mut hub = hub(true);
    post_board(&mut hub, "part=screen&state=off");
    assert!(hub.screen_lines().is_empty());
}

#[test]
fn a_switch_for_an_unknown_part_is_a_bad_request() {
    assert_eq!(
        post_board(&mut hub(true), "part=toaster&state=on").status,
        400
    );
}

// The board panel is a simulator tool. The firmware does not serve it.
#[test]
fn the_firmware_does_not_serve_the_board_page() {
    assert_eq!(hub(false).handle(&Request::get("/board")).status, 404);
}

#[test]
fn text_from_the_network_cannot_forge_log_lines() {
    let mut hub = hub(true);
    hub.handle(&Request::get("/x\n[power ] forged\x1b[2J"));
    let events = hub.take_new_events();
    assert!(events.iter().all(|e| !e.text.contains(['\n', '\x1b'])));
}

#[test]
fn a_post_is_queued_with_the_typed_name() {
    let mut hub = ready_hub();
    let r = post(&mut hub, "name=Robin&text=water+at+the+gate", PHONE_A, 100);
    assert_eq!((r.status, r.location), (303, Some("/messages")));
    let out = hub.take_outgoing().unwrap();
    assert_eq!(out.text, "Robin: water at the gate");
    assert_eq!(out.sent_unix, EARLIEST_UNIX + 100);
}

#[test]
fn the_same_phone_is_refused_for_30_seconds() {
    let mut hub = ready_hub();
    post(&mut hub, "name=Robin&text=one", PHONE_A, 100);
    let r = post(&mut hub, "name=Robin&text=two", PHONE_A, 129);
    assert_eq!(r.status, 429);
    assert!(r.body.contains("You can post again in 1 s."));
    assert!(r.body.contains("value=\"two\"") || r.body.contains(">two</textarea>"));
}

#[test]
fn a_malformed_post_is_a_400() {
    let mut hub = ready_hub();
    assert_eq!(
        post(&mut hub, "name=Robin&text=%E", PHONE_A, 100).status,
        400
    );
    assert_eq!(post(&mut hub, "name=Robin", PHONE_A, 100).status, 400);
    assert!(hub.take_outgoing().is_none());
}

#[test]
fn posting_waits_for_the_mesh() {
    let mut hub = hub(false);
    assert_eq!(
        post(&mut hub, "name=Robin&text=hi", PHONE_A, 100).status,
        503
    );
}

#[test]
fn a_repeated_copy_of_our_own_post_is_skipped() {
    let mut hub = ready_hub();
    post(&mut hub, "name=Robin&text=hi", PHONE_A, 100);
    let out = hub.take_outgoing().unwrap();
    hub.on_post_result(out.id, true);
    hub.on_channel_message(1, out.sent_unix, b"Hub: Robin: hi");
    let page = hub.handle(&Request::get("/messages")).body;
    assert_eq!(page.matches("Robin: hi").count(), 1);
}

#[test]
fn the_first_phone_time_sets_the_clock() {
    let mut hub = ready_hub();
    let t = EARLIEST_UNIX + 86_400;
    post(&mut hub, &format!("name=Robin&text=hi&t={t}"), PHONE_A, 100);
    assert_eq!(hub.take_outgoing().unwrap().sent_unix, t);
}

fn saved(sender: &str, text: &str, sent_unix: u32) -> SavedMessage {
    SavedMessage {
        sender: sender.into(),
        text: text.into(),
        sent_unix,
        hops: 2,
    }
}

fn event_texts(hub: &mut Hub) -> Vec<String> {
    hub.take_new_events().into_iter().map(|e| e.text).collect()
}

#[test]
fn restore_logs_one_line_and_queues_nothing() {
    let mut hub = ready_hub();
    event_texts(&mut hub);
    hub.restore_messages(vec![
        saved("Robin", "first", EARLIEST_UNIX),
        saved("TrailHub", "second", EARLIEST_UNIX + 1),
    ]);
    let events = event_texts(&mut hub);
    let store_lines: Vec<_> = events.iter().filter(|e| e.contains("message")).collect();
    assert_eq!(store_lines, ["restored 2 messages from flash"]);
    assert!(hub.take_unsaved().is_empty());
}

#[test]
fn a_kept_message_is_queued_once() {
    let mut hub = ready_hub();
    hub.on_channel_message(1, EARLIEST_UNIX, b"Robin: hello");
    hub.on_channel_message(3, EARLIEST_UNIX, b"Robin: hello");
    assert_eq!(
        hub.take_unsaved(),
        [SavedMessage {
            sender: "Robin".into(),
            text: "hello".into(),
            sent_unix: EARLIEST_UNIX,
            hops: 1,
        }]
    );
    assert!(hub.take_unsaved().is_empty());
}

#[test]
fn an_own_post_is_queued() {
    let mut hub = ready_hub();
    post(&mut hub, "name=Robin&text=hi", PHONE_A, 100);
    let out = hub.take_outgoing().unwrap();
    hub.on_post_result(out.id, true);
    let unsaved = hub.take_unsaved();
    assert_eq!(unsaved.len(), 1);
    assert_eq!(
        (unsaved[0].sender.as_str(), unsaved[0].text.as_str()),
        ("Hub", "Robin: hi")
    );
}

#[test]
fn a_copy_of_a_restored_message_is_not_kept_again() {
    let mut hub = ready_hub();
    hub.restore_messages(vec![saved("Robin", "hello", EARLIEST_UNIX)]);
    hub.on_channel_message(2, EARLIEST_UNIX, b"Robin: hello");
    assert!(hub.take_unsaved().is_empty());
    let page = hub.handle(&Request::get("/messages")).body;
    assert_eq!(page.matches("hello").count(), 1);
}

#[test]
fn a_restored_message_shows_heard_before_the_restart() {
    let mut hub = ready_hub();
    hub.tick(600);
    hub.restore_messages(vec![saved("Robin", "hello", EARLIEST_UNIX)]);
    let page = hub.handle(&Request::get("/messages")).body;
    assert!(page.contains("heard before the restart"), "{page}");
    assert!(!page.contains(" ago"), "{page}");
}
