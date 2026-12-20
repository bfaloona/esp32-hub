//! Serves an ohs [`App`] on the Mac over tokio. Each connection goes through the same request
//! exchange a board runs, so the Mac shows what a phone gets from the hotspot.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use embedded_io_adapters::tokio_1::FromTokio;
use ohs_core::exchange::{ExchangeError, read_request, write_response, write_status};
use ohs_core::http::{MAX_BODY_BYTES, MAX_HEAD_BYTES};
use ohs_core::{App, PhoneKey};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;

/// The limits for each connection.
#[derive(Clone, Copy, Debug)]
pub struct ServeConfig {
    /// The longest a phone may take to send one request and take the answer.
    pub request_deadline: Duration,
    /// The longest the server waits for a phone to take the end of a response.
    pub flush_deadline: Duration,
    /// The longest request head the server reads.
    pub max_head_bytes: usize,
}

impl Default for ServeConfig {
    /// The board's limits.
    fn default() -> Self {
        ServeConfig {
            request_deadline: Duration::from_secs(10),
            flush_deadline: Duration::from_secs(5),
            max_head_bytes: MAX_HEAD_BYTES,
        }
    }
}

/// How long the server waits before it accepts again after accepting failed. Running out of
/// file handles (one per open connection) is the usual cause, and it passes as connections end.
const ACCEPT_RETRY_DELAY: Duration = Duration::from_millis(100);

/// How long the server reads and discards what a phone still sends after the answer. Closing a
/// socket with unread bytes sends a reset, which can destroy the answer before the phone reads
/// it. The board waits the same 50 ms.
const DRAIN_DEADLINE: Duration = Duration::from_millis(50);

/// Answer one request per connection, each on its own task. A failed accept is logged and
/// tried again, so the server does not return.
pub async fn serve<A: App + Send + 'static>(
    listener: TcpListener,
    app: Arc<Mutex<A>>,
    config: ServeConfig,
) -> std::io::Result<()> {
    loop {
        let (stream, peer) = match listener.accept().await {
            Ok(accepted) => accepted,
            Err(e) => {
                eprintln!("[web   ] accept failed: {e}");
                tokio::time::sleep(ACCEPT_RETRY_DELAY).await;
                continue;
            }
        };
        let app = Arc::clone(&app);
        tokio::spawn(async move { connection(stream, peer, &app, config).await });
    }
}

/// Who sent a request: the IPv4 address, or all zeros for an IPv6 peer.
pub fn phone_key(address: SocketAddr) -> PhoneKey {
    match address {
        SocketAddr::V4(v4) => PhoneKey::Ip(v4.ip().octets()),
        SocketAddr::V6(_) => PhoneKey::Ip([0; 4]),
    }
}

async fn connection<A: App>(
    stream: TcpStream,
    peer: SocketAddr,
    app: &Mutex<A>,
    config: ServeConfig,
) {
    let mut socket = FromTokio::new(stream);
    let mut buf = vec![0u8; config.max_head_bytes + MAX_BODY_BYTES];
    // A deadline for the whole request: a client that sends a byte now and then cannot hold
    // a task.
    let answered = timeout(
        config.request_deadline,
        answer(&mut socket, &mut buf, peer, app, config.max_head_bytes),
    )
    .await;
    match answered {
        Ok(Ok(())) => {
            // tokio's `flush` does nothing on a socket; the shutdown queues a FIN right behind
            // the answer, so the phone sees the answer end before the socket drops.
            let stream = socket.inner_mut();
            let _ = timeout(config.flush_deadline, stream.shutdown()).await;
            let _ = timeout(DRAIN_DEADLINE, drain(stream, &mut buf)).await;
        }
        Ok(Err(ExchangeError::Closed)) => {}
        Ok(Err(ExchangeError::Io(e))) => eprintln!("[web   ] connection error: {e}"),
        Err(_) => eprintln!("[web   ] a request took too long and was dropped"),
    }
}

/// Read and discard until the phone closes its side or the read fails.
async fn drain(stream: &mut TcpStream, buf: &mut [u8]) {
    while let Ok(1..) = stream.read(buf).await {}
}

async fn answer<A: App>(
    socket: &mut FromTokio<TcpStream>,
    buf: &mut [u8],
    peer: SocketAddr,
    app: &Mutex<A>,
    max_head: usize,
) -> Result<(), ExchangeError<std::io::Error>> {
    let response = match read_request(socket, buf, max_head).await? {
        Ok(received) => {
            let request = received.into_request(phone_key(peer));
            // The guard ends with this statement, before any await.
            lock(app).handle(&request)
        }
        Err(status) => {
            return write_status(socket, status)
                .await
                .map_err(ExchangeError::Io);
        }
    };
    write_response(socket, &response)
        .await
        .map_err(ExchangeError::Io)
}

/// A request that panicked inside the app leaves the lock poisoned; the next request still
/// gets an answer.
fn lock<A>(app: &Mutex<A>) -> MutexGuard<'_, A> {
    app.lock().unwrap_or_else(PoisonError::into_inner)
}
