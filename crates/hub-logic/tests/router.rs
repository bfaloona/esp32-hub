//! Asks the router for every page and checks the status code and a known heading.

use hub_logic::{Config, Hub, Method, Request, Response};
use rstest::rstest;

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
    })
}

// A new page gets a row here. The case name shows in the test report.
#[rstest]
#[case::landing("/", 200, "<h1>You're connected to the hub</h1>")]
#[case::messages("/messages", 200, "<h1>Messages</h1>")]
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
