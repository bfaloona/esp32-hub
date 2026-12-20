//! The hello app on http://127.0.0.1:8091/, for a look in a browser.

use std::sync::{Arc, Mutex};

use ohs_core::{App, Request, Response};
use ohs_hello::Hello;
use ohs_std::{ServeConfig, serve};
use tokio::net::TcpListener;

/// A browser on the Mac sends `Host: 127.0.0.1:8091`, which the captive rules treat as another
/// host and redirect to the hotspot's address. The Mac has no hotspot, so the host is dropped,
/// as the simulator does.
struct AnyHost(Hello);

impl App for AnyHost {
    fn handle(&mut self, request: &Request) -> Response {
        self.0.handle(&Request {
            host: None,
            ..*request
        })
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> std::io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:8091").await?;
    println!("The hello app is on http://127.0.0.1:8091/");
    let app = Arc::new(Mutex::new(AnyHost(Hello::new())));
    serve(listener, app, ServeConfig::default()).await
}
