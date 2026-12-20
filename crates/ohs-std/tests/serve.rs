//! The hello app served over real TCP on the Mac, talked to in raw bytes.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ohs_core::PhoneKey;
use ohs_hello::Hello;
use ohs_std::{ServeConfig, phone_key, serve};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;

/// Long enough for any answer on a loaded machine; a hang fails instead of stopping the run.
const ANSWER_WAIT: Duration = Duration::from_secs(5);

async fn start(config: ServeConfig) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(serve(listener, Arc::new(Mutex::new(Hello::new())), config));
    address
}

async fn read_all(stream: &mut TcpStream) -> String {
    let mut bytes = Vec::new();
    timeout(ANSWER_WAIT, stream.read_to_end(&mut bytes))
        .await
        .expect("the server answers")
        .unwrap();
    String::from_utf8(bytes).unwrap()
}

async fn send(address: SocketAddr, raw: &str) -> String {
    let mut stream = TcpStream::connect(address).await.unwrap();
    stream.write_all(raw.as_bytes()).await.unwrap();
    read_all(&mut stream).await
}

fn get(path: &str) -> String {
    format!("GET {path} HTTP/1.1\r\nHost: 192.168.4.1\r\n\r\n")
}

#[tokio::test]
async fn a_get_gets_the_page() {
    let address = start(ServeConfig::default()).await;
    let answer = send(address, &get("/")).await;
    assert!(answer.starts_with("HTTP/1.1 200 "), "{answer}");
    assert!(answer.contains("Hello from ohs"), "{answer}");
}

#[tokio::test]
async fn a_probe_gets_a_302_to_the_start_page() {
    let address = start(ServeConfig::default()).await;
    let answer = send(
        address,
        "GET /generate_204 HTTP/1.1\r\nHost: connectivitycheck.gstatic.com\r\n\r\n",
    )
    .await;
    assert!(answer.starts_with("HTTP/1.1 302 "), "{answer}");
    assert!(
        answer.contains("\r\nLocation: http://192.168.4.1/\r\n"),
        "{answer}"
    );
}

#[tokio::test]
async fn a_posted_note_shows_on_the_page() {
    let address = start(ServeConfig::default()).await;
    let answer = send(
        address,
        "POST /note HTTP/1.1\r\nHost: 192.168.4.1\r\nContent-Length: 13\r\n\r\ntext=hi+there",
    )
    .await;
    assert!(answer.starts_with("HTTP/1.1 303 "), "{answer}");
    let page = send(address, &get("/")).await;
    assert!(page.contains("hi there"), "{page}");
}

#[tokio::test]
async fn a_put_gets_405() {
    let address = start(ServeConfig::default()).await;
    let answer = send(address, "PUT / HTTP/1.1\r\nHost: 192.168.4.1\r\n\r\n").await;
    assert!(answer.starts_with("HTTP/1.1 405 "), "{answer}");
}

#[tokio::test]
async fn a_client_that_stalls_is_dropped_at_the_deadline() {
    let address = start(ServeConfig {
        request_deadline: Duration::from_millis(200),
        ..ServeConfig::default()
    })
    .await;
    let mut stream = TcpStream::connect(address).await.unwrap();
    stream
        .write_all(b"GET / HTTP/1.1\r\nHost: 192.1")
        .await
        .unwrap();
    let sent = Instant::now();
    let mut bytes = Vec::new();
    let read = timeout(Duration::from_secs(1), stream.read_to_end(&mut bytes))
        .await
        .expect("the server closes the connection within 1 s");
    // Not before the deadline: a server that closed at once would pass the line above.
    assert!(
        sent.elapsed() >= Duration::from_millis(150),
        "{:?}",
        sent.elapsed()
    );
    // A close (end of stream) or a reset both drop the phone; neither carries an answer.
    if let Ok(n) = read {
        assert_eq!(n, 0, "{}", String::from_utf8_lossy(&bytes));
    }
}

#[tokio::test]
async fn two_phones_at_once_both_get_pages() {
    let address = start(ServeConfig::default()).await;
    // The first phone sends half a head and waits; the second must not wait behind it.
    let mut first = TcpStream::connect(address).await.unwrap();
    first.write_all(b"GET / HTTP/1.1\r\nHo").await.unwrap();
    let second = send(address, &get("/")).await;
    assert!(second.starts_with("HTTP/1.1 200 "), "{second}");
    first.write_all(b"st: 192.168.4.1\r\n\r\n").await.unwrap();
    let first = read_all(&mut first).await;
    assert!(first.starts_with("HTTP/1.1 200 "), "{first}");
}

#[tokio::test]
async fn a_head_over_the_limit_gets_the_whole_413() {
    let address = start(ServeConfig::default()).await;
    let mut stream = TcpStream::connect(address).await.unwrap();
    // A head with no blank line, sent with far more than the server reads: the server refuses
    // with bytes still unread, so the socket closes with a reset, and the answer must still
    // arrive whole before it.
    let head = format!("GET / HTTP/1.1\r\nX-Long: {}", "a".repeat(64 * 1024));
    // The write may fail once the server closes; the answer is what counts.
    let _ = stream.write_all(head.as_bytes()).await;
    let mut bytes = Vec::new();
    // The read may end in a reset; the bytes before it are what counts.
    let _ = timeout(ANSWER_WAIT, stream.read_to_end(&mut bytes))
        .await
        .expect("the server answers");
    let answer = String::from_utf8_lossy(&bytes);
    assert!(answer.starts_with("HTTP/1.1 413 "), "{answer}");
    assert!(answer.contains("\r\n\r\n"), "{answer}");
}

#[test]
fn phone_key_is_the_ipv4_address_or_zeros_for_ipv6() {
    assert_eq!(
        phone_key("192.168.4.7:50000".parse().unwrap()),
        PhoneKey::Ip([192, 168, 4, 7])
    );
    assert_eq!(
        phone_key("[::1]:50000".parse().unwrap()),
        PhoneKey::Ip([0; 4])
    );
}
