//! The hub on the Mac. It runs the same logic crate as the firmware, serves its pages with
//! a normal web server on localhost, and prints the teaching output in the terminal.

mod node;
mod traffic;

use std::io::Read;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use hub_logic::events::Area;
use hub_logic::send_rules::{HUB_NODE_NAME, PhoneKey};
use hub_logic::{Config, Hub, Method, Request};
use tiny_http::{Header, Response, Server};

const DEFAULT_PORT: u16 = 8080;
/// Largest form body the simulator reads. The only form is the /board switch.
const MAX_BODY: usize = 4096;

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

    let server = match Server::http(("127.0.0.1", options.port)) {
        Ok(server) => server,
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
    let hub = Arc::new(Mutex::new(Hub::new(Config {
        simulated: true,
        fake_traffic: !live,
        teaching: !options.quiet,
    })));

    {
        let mut hub = lock(&hub);
        // A fixed fake value. The pages label it as simulated.
        hub.set_battery_percent(Some(87));
        // There is no companion to check or to read a clock from: the Mac's clock stands in.
        hub.set_mesh_ready(true);
        hub.on_companion_clock(mac_unix_time());
    }

    // Port 0 asks the system for a free port, so the port in use comes from the server.
    let port = server
        .server_addr()
        .to_ip()
        .map_or(options.port, |address| address.port());
    print_orientation(port, options.quiet, live);

    let ticker_hub = Arc::clone(&hub);
    let started = Instant::now();
    // Fake traffic beside live packets would put invented messages next to real ones.
    let mut traffic = (!live).then(traffic::Traffic::new);
    if let Some((host, port)) = options.node {
        let hub = Arc::clone(&hub);
        node::spawn(host, port, move |packet| {
            let mut hub = lock(&hub);
            hub.on_packet(packet);
            print_new(&mut hub);
        });
    }
    thread::spawn(move || {
        loop {
            thread::sleep(Duration::from_secs(1));
            let mut hub = lock(&ticker_hub);
            let uptime_s = started.elapsed().as_secs() as u32;
            hub.tick(uptime_s);
            for packet in traffic.iter_mut().flat_map(|traffic| traffic.due(uptime_s)) {
                hub.on_packet(&packet);
            }
            print_new(&mut hub);
            send_posts(&mut hub);
        }
    });

    for request in server.incoming_requests() {
        // One thread per request: a client that is slow to send its body holds up only
        // its own thread.
        let hub = Arc::clone(&hub);
        thread::spawn(move || serve(&hub, request));
    }
}

fn serve(hub: &Mutex<Hub>, mut request: tiny_http::Request) {
    let method = match request.method() {
        tiny_http::Method::Get => Method::Get,
        tiny_http::Method::Post => Method::Post,
        _ => {
            let _ = request.respond(Response::empty(405));
            return;
        }
    };
    if request
        .body_length()
        .is_some_and(|length| length > MAX_BODY)
    {
        // tiny_http reads the unread body when a request is dropped, into one buffer of
        // the claimed length: a claim of a petabyte aborts the process. Forgetting the
        // request leaks its connection, with no answer, and keeps the simulator up.
        std::mem::forget(request);
        return;
    }
    let mut body = String::new();
    let _ = request
        .as_reader()
        .take(MAX_BODY as u64)
        .read_to_string(&mut body);
    let url = request.url().to_string();
    let path = url.split('?').next().unwrap_or("/");

    let mut hub = lock(hub);
    let answer = hub.handle(&Request {
        method,
        path,
        body: &body,
        host: None,
        phone: phone_key(request.remote_addr()),
    });
    print_new(&mut hub);
    drop(hub);

    let mut response = Response::from_string(answer.body).with_status_code(answer.status);
    // A redirect has no body and no content type, as on the board (`http::response_head`).
    if !answer.content_type.is_empty() {
        response = response.with_header(header("Content-Type", answer.content_type));
    }
    if let Some(location) = answer.location {
        response = response.with_header(header("Location", location));
    }
    let _ = request.respond(response);
}

/// The rate limit counts posts per phone, so each browser address is its own phone.
fn phone_key(address: Option<&SocketAddr>) -> PhoneKey {
    // The server listens on an IPv4 address only.
    match address {
        Some(SocketAddr::V4(address)) => PhoneKey::Ip(address.ip().octets()),
        _ => PhoneKey::Ip([0, 0, 0, 0]),
    }
}

fn mac_unix_time() -> u32 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs() as u32)
}

/// Stand in for the companion: show each post as the mesh would see it and report it sent.
fn send_posts(hub: &mut Hub) {
    // The hub has already moved its own clock; on the board this goes to the companion.
    let _ = hub.take_clock_set();
    while let Some(post) = hub.take_outgoing() {
        println!("[mesh  ] would send: {HUB_NODE_NAME}: {}", post.text);
        hub.on_post_result(post.id, true);
        print_new(hub);
    }
}

/// A thread can panic while it holds the lock, for example when stdout is closed and
/// `print_new` fails. The other threads keep serving pages.
fn lock(hub: &Mutex<Hub>) -> MutexGuard<'_, Hub> {
    hub.lock().unwrap_or_else(PoisonError::into_inner)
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

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name, value).expect("header names and values are ASCII")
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
