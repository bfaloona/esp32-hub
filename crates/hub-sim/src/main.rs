//! The hub on the Mac. It runs the same logic crate as the firmware, serves its pages on
//! localhost through the same request exchange as the board, and prints the teaching output
//! in the terminal.

mod node;
mod traffic;

use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use hub_logic::events::Area;
use hub_logic::send_rules::HUB_NODE_NAME;
use hub_logic::{Config, Hub, Request, Response};
use ohs_core::App;
use ohs_std::{ServeConfig, serve};

const DEFAULT_PORT: u16 = 8080;

#[derive(Debug, PartialEq)]
struct Options {
    port: u16,
    quiet: bool,
    /// The host and port of a stock MeshCore node. When set, its packets replace the fake traffic.
    node: Option<(String, u16)>,
}

fn main() {
    let options = match parse_args(std::env::args().skip(1), std::env::var("HUB_PORT").ok()) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}\n\n{USAGE}");
            std::process::exit(2);
        }
    };

    let listener = match std::net::TcpListener::bind(("127.0.0.1", options.port)) {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!(
                "Could not listen on port {}: {error}\nPick another port: scripts/sim.sh --port 8090",
                options.port
            );
            std::process::exit(1);
        }
    };

    // Live packets come from a MeshCore node; without a node the traffic is generated.
    let live = options.node.is_some();
    let app = Arc::new(Mutex::new(SimApp(Hub::new(Config {
        simulated: true,
        fake_traffic: !live,
        teaching: !options.quiet,
    }))));

    {
        let hub = &mut lock(&app).0;
        // A fixed fake value. The pages label it as simulated.
        hub.set_battery_percent(Some(87));
        // There is no companion to check or to read a clock from: the Mac's clock stands in.
        hub.set_mesh_ready(true);
        hub.on_companion_clock(mac_unix_time());
    }

    // Port 0 asks the system for a free port, so the port in use comes from the listener.
    let port = listener
        .local_addr()
        .map_or(options.port, |address| address.port());
    print_orientation(port, options.quiet, live);

    let ticker_app = Arc::clone(&app);
    let started = Instant::now();
    // Fake traffic beside live packets would put invented messages next to real ones.
    let mut traffic = (!live).then(traffic::Traffic::new);
    if let Some((host, port)) = options.node {
        let app = Arc::clone(&app);
        node::spawn(host, port, move |packet| {
            let hub = &mut lock(&app).0;
            hub.on_packet(packet);
            print_new(hub);
        });
    }
    thread::spawn(move || {
        loop {
            thread::sleep(Duration::from_secs(1));
            let hub = &mut lock(&ticker_app).0;
            let uptime_s = started.elapsed().as_secs() as u32;
            hub.tick(uptime_s);
            for packet in traffic.iter_mut().flat_map(|traffic| traffic.due(uptime_s)) {
                hub.on_packet(&packet);
            }
            print_new(hub);
            send_posts(hub);
        }
    });

    let served = thread::spawn(move || serve_pages(listener, app)).join();
    match served {
        Ok(Ok(())) => {}
        Ok(Err(error)) => {
            eprintln!("The web server stopped: {error}");
            std::process::exit(1);
        }
        Err(_) => std::process::exit(1),
    }
}

/// A desktop browser sends the cookies of every local dev server to 127.0.0.1, so the head
/// limit is larger than the board's.
const SIM_MAX_HEAD_BYTES: usize = 8192;

fn serve_pages(listener: std::net::TcpListener, app: Arc<Mutex<SimApp>>) -> io::Result<()> {
    // tokio takes over a listener only in non-blocking mode.
    listener.set_nonblocking(true)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()?;
    runtime.block_on(async move {
        let listener = tokio::net::TcpListener::from_std(listener)?;
        let config = ServeConfig {
            max_head_bytes: SIM_MAX_HEAD_BYTES,
            ..ServeConfig::default()
        };
        serve(listener, app, config).await
    })
}

/// The hub as the web server sees it on the Mac.
struct SimApp(Hub);

impl App for SimApp {
    fn handle(&mut self, request: &Request) -> Response {
        // A browser on the Mac sends `Host: 127.0.0.1:PORT`, which the captive rules treat
        // as another host and redirect, in a loop. The Mac has no hotspot to send it to.
        let response = self.0.handle(&Request {
            host: None,
            ..*request
        });
        print_new(&mut self.0);
        response
    }
}

pub(crate) fn mac_unix_time() -> u32 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs() as u32)
}

/// Stand in for the companion: show each post as the mesh would see it and report it sent.
fn send_posts(hub: &mut Hub) {
    while let Some(post) = hub.take_outgoing() {
        println!("[mesh  ] would send: {HUB_NODE_NAME}: {}", post.text);
        hub.on_post_result(post.id, true);
        print_new(hub);
    }
}

/// A thread can panic while it holds the lock, for example when stdout is closed and
/// `print_new` fails. The other threads keep serving pages.
fn lock(app: &Mutex<SimApp>) -> MutexGuard<'_, SimApp> {
    app.lock().unwrap_or_else(PoisonError::into_inner)
}

const USAGE: &str = "Usage: scripts/sim.sh [--port N] [--quiet] [--node HOST[:PORT]]
  --port N   Listen on port N (default 8080, or the HUB_PORT environment variable).
             Port 0 picks a free port.
  --quiet    Turn the teaching output off
  --node HOST[:PORT]
             Take live packets from a stock MeshCore Wi-Fi companion node (default port
             5000) in place of the fake traffic. The node serves one client: a phone
             app that is connected to it loses the node.";

/// `args` is the command line after the program name. `env_port` is HUB_PORT, if set.
fn parse_args(
    mut args: impl Iterator<Item = String>,
    env_port: Option<String>,
) -> Result<Options, String> {
    let mut options = Options {
        port: DEFAULT_PORT,
        quiet: false,
        node: None,
    };
    if let Some(port) = env_port {
        options.port = port
            .parse()
            .map_err(|_| format!("HUB_PORT is not a port number: {port}"))?;
    }
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--quiet" => options.quiet = true,
            "--port" => {
                let value = args.next().ok_or("--port needs a number")?;
                options.port = value
                    .parse()
                    .map_err(|_| format!("--port is not a port number: {value}"))?;
            }
            "--node" => {
                let value = args
                    .next()
                    .ok_or("--node needs a host name or an address")?;
                options.node = Some(node::parse_address(&value)?);
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            other => return Err(format!("Unknown option: {other}")),
        }
    }
    Ok(options)
}

fn print_orientation(port: u16, quiet: bool, live_traffic: bool) {
    let url = format!("http://localhost:{port}/");
    if quiet {
        println!("Hub simulator running. Open {url}");
        return;
    }
    println!("Hub simulator");
    println!("  Running:    the hub's real page logic, served by this Mac.");
    if live_traffic {
        println!("  Simulated:  the board itself. There is no hotspot or battery here.");
        println!("  Live:       the radio traffic, from the MeshCore node.");
    } else {
        println!("  Simulated:  the board itself. There is no radio, hotspot or battery here.");
    }
    println!("  Open:       {url}");
    println!("  Look next:  {url}debug explains what you see below.");
    println!("  Stop:       Ctrl-C. Run with --quiet to turn these teaching lines off.");
    println!();
    println!("Each line below starts with the area it comes from:");
    for area in Area::ALL {
        println!("  {:<7} {}", area.label(), area.explain());
    }
    println!();
}

/// Print the event lines the hub has added since the last call.
fn print_new(hub: &mut Hub) {
    for event in hub.take_new_events() {
        println!("[{:<6}] {}", event.area.label(), event.text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    fn parse(args: &[&str], env_port: Option<&str>) -> Result<Options, String> {
        parse_args(
            args.iter().map(|arg| arg.to_string()),
            env_port.map(String::from),
        )
    }

    #[test]
    fn a_request_with_a_localhost_host_gets_the_page() {
        let mut app = SimApp(Hub::new(Config {
            simulated: true,
            fake_traffic: false,
            teaching: false,
        }));

        let response = app.handle(&Request {
            host: Some("127.0.0.1:8090"),
            ..Request::get("/messages")
        });

        assert_eq!(response.status, 200);
    }

    #[rstest]
    #[case::the_default(&[], None, DEFAULT_PORT, false)]
    #[case::the_environment_wins_over_the_default(&[], Some("8091"), 8091, false)]
    #[case::the_command_line_wins_over_the_environment(
        &["--quiet", "--port", "8090"],
        Some("8091"),
        8090,
        true
    )]
    fn the_port_comes_from_the_command_line_then_the_environment_then_the_default(
        #[case] args: &[&str],
        #[case] env_port: Option<&str>,
        #[case] port: u16,
        #[case] quiet: bool,
    ) {
        assert_eq!(
            parse(args, env_port),
            Ok(Options {
                port,
                quiet,
                node: None
            })
        );
    }

    #[test]
    fn the_node_option_gives_a_host_and_the_default_node_port() {
        let options = parse(&["--node", "hub-node.local"], None);

        assert_eq!(
            options.map(|options| options.node),
            Ok(Some((
                "hub-node.local".to_string(),
                node::DEFAULT_NODE_PORT
            )))
        );
    }

    #[rstest]
    #[case::an_unknown_option(&["--loud"], "Unknown option: --loud")]
    #[case::a_port_with_no_value(&["--port"], "--port needs a number")]
    fn a_bad_option_is_an_error_that_names_it(#[case] args: &[&str], #[case] message: &str) {
        assert_eq!(parse(args, None), Err(message.into()));
    }

    #[rstest]
    #[case::a_word_on_the_command_line(&["--port", "eighty"], None)]
    #[case::a_number_too_large_in_the_environment(&[], Some("99999"))]
    fn a_port_that_is_not_a_port_number_is_an_error(
        #[case] args: &[&str],
        #[case] env_port: Option<&str>,
    ) {
        assert!(parse(args, env_port).is_err());
    }
}
