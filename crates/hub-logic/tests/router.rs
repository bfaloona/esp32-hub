//! Asks the router for every page and checks the status code and a known heading.

use hub_logic::{Config, Hub, Method, Request};

fn hub(simulated: bool) -> Hub {
    Hub::new(Config {
        simulated,
        teaching: true,
    })
}

#[test]
fn every_page_answers_with_its_heading() {
    let mut hub = hub(true);
    let pages = [
        ("/", 200, "<h1>You're connected to the hub</h1>"),
        ("/messages", 200, "<h1>Messages</h1>"),
        ("/info", 200, "<h1>Survival info</h1>"),
        ("/info/water", 200, "<h1>Water</h1>"),
        ("/info/shelter", 200, "<h1>Shelter and warmth</h1>"),
        ("/info/meeting-points", 200, "<h1>Meeting points</h1>"),
        ("/info/no-such-page", 404, "<h1>Page not found</h1>"),
        ("/status", 200, "<h1>Status</h1>"),
        ("/board", 200, "<h1>Board</h1>"),
        ("/debug", 200, "<h1>Debug</h1>"),
        ("/no-such-page", 404, "<h1>Page not found</h1>"),
    ];
    for (path, status, heading) in pages {
        let response = hub.handle(&Request::get(path));
        assert_eq!(response.status, status, "status of {path}");
        assert!(response.body.contains(heading), "{path} lacks {heading}");
        assert!(response.content_type.starts_with("text/html"), "{path}");
    }

    let style = hub.handle(&Request::get("/style.css"));
    assert_eq!(style.status, 200);
    assert!(style.content_type.starts_with("text/css"));
}

#[test]
fn board_switch_redirects_and_changes_the_hub() {
    let mut hub = hub(true);
    let post = |hub: &mut Hub, body: &str| {
        hub.handle(&Request {
            method: Method::Post,
            path: "/board",
            body,
        })
    };

    let response = post(&mut hub, "part=hotspot&state=off");
    assert_eq!((response.status, response.location), (303, Some("/board")));
    let landing = hub.handle(&Request::get("/"));
    assert!(landing.body.contains("The hotspot is down."));

    post(&mut hub, "part=screen&state=off");
    assert!(hub.screen_lines().is_empty());

    assert_eq!(post(&mut hub, "part=toaster&state=on").status, 400);

    // The board panel is a simulator tool. The firmware does not serve it.
    assert_eq!(self::hub(false).handle(&Request::get("/board")).status, 404);
}

#[test]
fn text_from_the_network_cannot_forge_log_lines() {
    let mut hub = hub(true);
    hub.handle(&Request::get("/x\n[power ] forged\x1b[2J"));
    let events = hub.take_new_events();
    assert!(events.iter().all(|e| !e.text.contains(['\n', '\x1b'])));
}
