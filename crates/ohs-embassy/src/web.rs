//! The web tasks' accept loop: one request per connection over the shared request exchange.

use embassy_net::tcp::TcpSocket;
use embassy_net::{IpAddress, IpListenEndpoint, Stack};
use embassy_time::{Duration, Timer, with_timeout};
use log::warn;
use ohs_core::exchange::{BUFFER_BYTES, ExchangeError, read_request, write_response, write_status};
use ohs_core::http::MAX_HEAD_BYTES;
use ohs_core::{App, PhoneKey};

use crate::SharedApp;
use crate::dhcp::LEASES;

/// The longest a phone may take to send one request.
const REQUEST_DEADLINE: Duration = Duration::from_secs(10);
/// The longest the board waits for a phone to take the end of a response.
const FLUSH_DEADLINE: Duration = Duration::from_secs(5);

/// Answer one request per connection, then close it.
///
/// Spawn exactly [`WEB_TASKS`](crate::WEB_TASKS) tasks that run this: the socket set has room
/// for `WEB_TASKS + 2` (the other two are DHCP and DNS), and one more panics at start
/// ('adding a socket to a full SocketSet').
pub async fn serve<A: App>(stack: Stack<'static>, app: &'static SharedApp<A>) -> ! {
    // `answer` copies a request out at once, so the receive ring can be small.
    let mut rx = [0u8; 512];
    let mut tx = [0u8; 1536];
    let mut request = [0u8; BUFFER_BYTES];
    loop {
        let mut socket = TcpSocket::new(stack, &mut rx, &mut tx);
        socket.set_timeout(Some(Duration::from_secs(10)));
        if socket
            .accept(IpListenEndpoint {
                addr: None,
                port: 80,
            })
            .await
            .is_err()
        {
            continue;
        }
        // A deadline for the whole request: a client that sends a byte now and then cannot
        // hold a task.
        match with_timeout(REQUEST_DEADLINE, answer(&mut socket, &mut request, app)).await {
            Ok(Ok(())) => {
                // A client that stops reading would hold the task in `flush` for good.
                let _ = with_timeout(FLUSH_DEADLINE, socket.flush()).await;
                socket.close();
                Timer::after(Duration::from_millis(50)).await;
            }
            // The phone closed before its request was in: nothing to answer or log.
            Ok(Err(ExchangeError::Closed)) => {}
            Ok(Err(ExchangeError::Io(e))) => warn!("[web   ] connection error: {e:?}"),
            Err(_) => warn!("[web   ] a request took too long and was dropped"),
        }
        socket.abort();
    }
}

async fn answer<A: App>(
    socket: &mut TcpSocket<'_>,
    buf: &mut [u8],
    app: &SharedApp<A>,
) -> Result<(), ExchangeError<embassy_net::tcp::Error>> {
    let received = match read_request(socket, buf, MAX_HEAD_BYTES).await? {
        Ok(received) => received,
        Err(status) => {
            return write_status(socket, status)
                .await
                .map_err(ExchangeError::Io);
        }
    };
    // The rate limit's key for this phone: its Wi-Fi address, or its address on the hotspot
    // when it has no lease (a phone set to a fixed address).
    let phone = match socket.remote_endpoint().map(|end| end.addr) {
        Some(IpAddress::Ipv4(addr)) => LEASES.lock(|leases| leases.borrow().phone_key(addr)),
        _ => PhoneKey::Ip([0, 0, 0, 0]),
    };
    let request = received.into_request(phone);
    let response = app.lock().await.as_mut().map(|app| app.handle(&request));
    match response {
        Some(response) => write_response(socket, &response).await,
        None => write_status(socket, 503).await,
    }
    .map_err(ExchangeError::Io)
}
