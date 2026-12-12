//! Asks the router for every page and checks the status code and a known heading.

use hub_logic::{Config, Hub, Request};

fn hub() -> Hub {
    Hub::new(Config {
        simulated: true,
        teaching: true,
    })
}

#[test]
fn every_page_answers_with_its_heading() {
    let mut hub = hub();
    let pages = [
        ("/", 200, "<h1>You're connected to the hub</h1>"),
        ("/messages", 200, "<h1>Messages</h1>"),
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
