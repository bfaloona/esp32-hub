//! Starts the simulator binary and asks it for a page over a real socket.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

/// Stops the simulator when the test ends, pass or fail.
struct Simulator(Child);

impl Drop for Simulator {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn the_binary_serves_the_landing_page() {
    // Port 0 asks the system for a free port. The simulator prints the port it got,
    // so no other program can take the port between the choice and the bind.
    let mut simulator = Simulator(
        Command::new(env!("CARGO_BIN_EXE_hub-sim"))
            .args(["--port", "0", "--quiet"])
            .env_remove("HUB_PORT")
            .stdout(Stdio::piped())
            .spawn()
            .expect("the simulator binary starts"),
    );

    // The simulator prints its address after it listens. The reader stays open to the
    // end of the test: a closed pipe would stop the simulator at its next line.
    let mut output = BufReader::new(simulator.0.stdout.take().unwrap());
    let mut first_line = String::new();
    output.read_line(&mut first_line).unwrap();
    let port: u16 = first_line
        .trim_end()
        .rsplit_once("localhost:")
        .and_then(|(_, rest)| rest.trim_end_matches('/').parse().ok())
        .unwrap_or_else(|| panic!("no port in the simulator's first line: {first_line:?}"));

    let mut stream = TcpStream::connect(("127.0.0.1", port))
        .unwrap_or_else(|error| panic!("the simulator did not listen on port {port}: {error}"));
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    stream
        .write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();

    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    assert!(response.contains("<h1>You're connected to the hub</h1>"));
}
