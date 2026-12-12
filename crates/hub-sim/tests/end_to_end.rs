//! Starts the simulator binary and asks it for a page over a real socket.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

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
    // Port 0 asks the system for a free port. Dropping the listener frees it for the simulator.
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let _simulator = Simulator(
        Command::new(env!("CARGO_BIN_EXE_hub-sim"))
            .args(["--port", &port.to_string(), "--quiet"])
            .env_remove("HUB_PORT")
            .stdout(Stdio::null())
            .spawn()
            .expect("the simulator binary starts"),
    );

    let give_up = Instant::now() + Duration::from_secs(10);
    let mut stream = loop {
        match TcpStream::connect(("127.0.0.1", port)) {
            Ok(stream) => break stream,
            Err(error) if Instant::now() >= give_up => {
                panic!("the simulator did not listen on port {port}: {error}")
            }
            Err(_) => sleep(Duration::from_millis(50)),
        }
    };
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
