//! Starts the simulator binary and asks it for pages over a real socket.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::Duration;

use rstest::rstest;

/// A running simulator. It stops when the test ends, pass or fail.
struct Simulator {
    child: Child,
    port: u16,
    // The reader stays open to the end of the test: a closed pipe would stop the
    // simulator at its next line.
    _output: BufReader<ChildStdout>,
}

impl Drop for Simulator {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn start_simulator() -> Simulator {
    // Port 0 asks the system for a free port. The simulator prints the port it got,
    // so no other program can take the port between the choice and the bind.
    let mut child = Command::new(env!("CARGO_BIN_EXE_hub-sim"))
        .args(["--port", "0", "--quiet"])
        .env_remove("HUB_PORT")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("the simulator binary starts");

    // The simulator prints its address after it listens.
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let mut first_line = String::new();
    output.read_line(&mut first_line).unwrap();
    let port: u16 = first_line
        .trim_end()
        .rsplit_once("localhost:")
        .and_then(|(_, rest)| rest.trim_end_matches('/').parse().ok())
        .unwrap_or_else(|| panic!("no port in the simulator's first line: {first_line:?}"));
    Simulator {
        child,
        port,
        _output: output,
    }
}

fn connect(simulator: &Simulator) -> TcpStream {
    let port = simulator.port;
    let stream = TcpStream::connect(("127.0.0.1", port))
        .unwrap_or_else(|error| panic!("the simulator did not listen on port {port}: {error}"));
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    stream
}

fn assert_serves_landing_page(simulator: &Simulator) {
    let mut stream = connect(simulator);
    stream
        .write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    assert!(response.contains("<h1>You're connected to the hub</h1>"));
}

#[test]
fn the_binary_serves_the_landing_page() {
    let simulator = start_simulator();
    assert_serves_landing_page(&simulator);
}

#[rstest]
// Too large to allocate at all: a capacity overflow.
#[case::the_largest_number("18446744073709551615")]
// Small enough to try to allocate, too large for any machine.
#[case::a_petabyte("1000000000000000")]
fn a_request_that_claims_a_huge_body_does_not_stop_the_simulator(#[case] length: &str) {
    let simulator = start_simulator();
    let mut stream = connect(&simulator);
    stream
        .write_all(
            format!("POST /board HTTP/1.1\r\nHost: localhost\r\nContent-Length: {length}\r\n\r\n")
                .as_bytes(),
        )
        .unwrap();
    // The simulator refuses a body over its limit at once, without waiting for the body.
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 413"), "{response}");

    assert_serves_landing_page(&simulator);
}

#[test]
fn a_client_that_never_sends_its_body_does_not_hold_up_other_pages() {
    let simulator = start_simulator();
    let mut slow = connect(&simulator);
    // A length within the body limit, so the simulator waits for the body and does not
    // refuse the request at once.
    slow.write_all(b"POST /board HTTP/1.1\r\nHost: localhost\r\nContent-Length: 500\r\n\r\n")
        .unwrap();

    // The slow client stays connected while another one asks for a page.
    assert_serves_landing_page(&simulator);

    // The slow client has had no answer: the simulator still waits for its body.
    slow.set_read_timeout(Some(Duration::from_millis(300)))
        .unwrap();
    let mut answer = [0u8; 64];
    let read = slow.read(&mut answer);
    assert!(
        read.as_ref().is_err_and(|error| matches!(
            error.kind(),
            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
        )),
        "the slow client got an answer before its body: {read:?} {:?}",
        String::from_utf8_lossy(&answer)
    );
    drop(slow);
}
