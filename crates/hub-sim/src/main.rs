//! The hub on the Mac. It runs the same logic crate as the firmware, serves its pages with
//! a normal web server on localhost, and prints the teaching output in the terminal.

mod traffic;

use std::io::Read;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use hub_logic::events::Area;
use hub_logic::{Config, Hub, Method, Request};
use tiny_http::{Header, Response, Server};

const DEFAULT_PORT: u16 = 8080;
/// Largest form body the simulator reads. The only form is the /board switch.
const MAX_BODY: u64 = 4096;

#[derive(Debug, PartialEq)]
struct Options {
    port: u16,
    quiet: bool,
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

    let hub = Arc::new(Mutex::new(Hub::new(Config {
        simulated: true,
        teaching: !options.quiet,
    })));

    // A fixed fake value. The pages label it as simulated.
    hub.lock().unwrap().set_battery_percent(Some(87));

    print_orientation(&options);

    let ticker_hub = Arc::clone(&hub);
    let started = Instant::now();
    let mut traffic = traffic::Traffic::new();
    thread::spawn(move || {
        loop {
            thread::sleep(Duration::from_secs(1));
            let mut hub = ticker_hub.lock().unwrap();
            let uptime_s = started.elapsed().as_secs() as u32;
            hub.tick(uptime_s);
            for packet in traffic.due(uptime_s) {
                hub.on_packet(&packet);
            }
            print_new(&mut hub);
        }
    });

    for mut request in server.incoming_requests() {
        let method = match request.method() {
            tiny_http::Method::Get => Method::Get,
            tiny_http::Method::Post => Method::Post,
            _ => {
                let _ = request.respond(Response::empty(405));
                continue;
            }
        };
        let mut body = String::new();
        let _ = request.as_reader().take(MAX_BODY).read_to_string(&mut body);
        let url = request.url().to_string();
        let path = url.split('?').next().unwrap_or("/");

        let mut hub = hub.lock().unwrap();
        let answer = hub.handle(&Request {
            method,
            path,
            body: &body,
        });
        print_new(&mut hub);
        drop(hub);

        let mut response = Response::from_string(answer.body)
            .with_status_code(answer.status)
            .with_header(header("Content-Type", answer.content_type));
        if let Some(location) = answer.location {
            response = response.with_header(header("Location", location));
        }
        let _ = request.respond(response);
    }
}

const USAGE: &str = "Usage: scripts/sim.sh [--port N] [--quiet]
  --port N   Listen on port N (default 8080, or the HUB_PORT environment variable)
  --quiet    Turn the teaching output off";

/// `args` is the command line after the program name. `env_port` is HUB_PORT, if set.
fn parse_args(
    mut args: impl Iterator<Item = String>,
    env_port: Option<String>,
) -> Result<Options, String> {
    let mut options = Options {
        port: DEFAULT_PORT,
        quiet: false,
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

fn print_orientation(options: &Options) {
    let url = format!("http://localhost:{}/", options.port);
    if options.quiet {
        println!("Hub simulator running. Open {url}");
        return;
    }
    println!("Hub simulator");
    println!("  Running:    the hub's real page logic, served by this Mac.");
    println!("  Simulated:  the board itself. There is no radio, hotspot or battery here.");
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

    fn parse(args: &[&str], env_port: Option<&str>) -> Result<Options, String> {
        parse_args(
            args.iter().map(|arg| arg.to_string()),
            env_port.map(String::from),
        )
    }

    #[test]
    fn the_command_line_wins_over_the_environment_and_the_default() {
        let options = |port, quiet| Ok(Options { port, quiet });
        assert_eq!(parse(&[], None), options(DEFAULT_PORT, false));
        assert_eq!(parse(&[], Some("8091")), options(8091, false));
        assert_eq!(
            parse(&["--quiet", "--port", "8090"], Some("8091")),
            options(8090, true)
        );
    }

    #[test]
    fn a_bad_option_is_an_error_that_names_it() {
        assert_eq!(
            parse(&["--loud"], None),
            Err("Unknown option: --loud".into())
        );
        assert_eq!(
            parse(&["--port"], None),
            Err("--port needs a number".into())
        );
        assert!(parse(&["--port", "eighty"], None).is_err());
        assert!(parse(&[], Some("99999")).is_err());
    }
}
