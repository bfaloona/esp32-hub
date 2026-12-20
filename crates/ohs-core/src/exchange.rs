//! One request and its response over a connection, on any async socket that implements the
//! `embedded-io-async` traits. A board and the Mac run the same code.

use embedded_io_async::{Read, Write};

use crate::http::{HeadError, MAX_BODY_BYTES, MAX_HEAD_BYTES, parse_head_within, response_head};
use crate::{Method, PhoneKey, Request, Response};

/// A buffer that holds the longest head [`crate::http::parse_head`] accepts and the longest body.
pub const BUFFER_BYTES: usize = MAX_HEAD_BYTES + MAX_BODY_BYTES;

/// A request as read from the connection, before the caller knows which phone sent it.
#[derive(Debug, PartialEq, Eq)]
pub struct Received<'a> {
    pub method: Method,
    /// The path without a query string, for example `/messages`.
    pub path: &'a str,
    /// The form body; empty when it is not UTF-8.
    pub body: &'a str,
    /// The `Host` value, if the head has one.
    pub host: Option<&'a str>,
}

impl<'a> Received<'a> {
    pub fn into_request(self, phone: PhoneKey) -> Request<'a> {
        Request {
            method: self.method,
            path: self.path,
            body: self.body,
            host: self.host,
            phone,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ExchangeError<E> {
    /// The phone closed the connection before the request was in. Nothing to log.
    Closed,
    Io(E),
}

/// One read that must bring bytes; zero bytes means the peer closed. Callers pass a non-empty
/// slice, because a read into an empty one also returns 0.
async fn read_more<S: Read>(
    socket: &mut S,
    buf: &mut [u8],
) -> Result<usize, ExchangeError<S::Error>> {
    match socket.read(buf).await.map_err(ExchangeError::Io)? {
        0 => Err(ExchangeError::Closed),
        n => Ok(n),
    }
}

/// Read one request into `buf`: the head, then the body its `Content-Length` gives.
///
/// `Ok(Err(status))` is a request the server refuses; answer it with [`write_status`].
/// Size `buf` as `max_head + MAX_BODY_BYTES`.
pub async fn read_request<'b, S: Read>(
    socket: &mut S,
    buf: &'b mut [u8],
    max_head: usize,
) -> Result<Result<Received<'b>, u16>, ExchangeError<S::Error>> {
    // Read until the head ends, then until the body is in.
    let mut len = 0;
    let total = loop {
        // A read into an empty slice returns 0, which would look like a close.
        if len == buf.len() {
            return Ok(Err(413));
        }
        len += read_more(socket, &mut buf[len..]).await?;
        match parse_head_within(&buf[..len], max_head) {
            Ok(head) => break head.body_start + head.body_len,
            Err(HeadError::Incomplete) => {}
            Err(error) => return Ok(Err(error.status())),
        }
    };
    // A buffer smaller than max_head + MAX_BODY_BYTES may not hold the body.
    if total > buf.len() {
        return Ok(Err(413));
    }
    while len < total {
        len += read_more(socket, &mut buf[len..total]).await?;
    }
    // The head parsed above; this parse borrows the whole buffer for the path and the body.
    let buf: &'b [u8] = buf;
    // The same bytes parsed above, so this cannot fail; if it did, end as a close does.
    let Ok(head) = parse_head_within(&buf[..len], max_head) else {
        return Err(ExchangeError::Closed);
    };
    let body = core::str::from_utf8(&buf[head.body_start..total]).unwrap_or("");
    Ok(Ok(Received {
        method: head.method,
        path: head.path,
        body,
        host: head.host,
    }))
}

/// Write the response head, then the body.
pub async fn write_response<S: Write>(socket: &mut S, response: &Response) -> Result<(), S::Error> {
    let head = response_head(
        response.status,
        response.content_type,
        response.location,
        response.body.len(),
    );
    socket.write_all(head.as_bytes()).await?;
    socket.write_all(response.body.as_bytes()).await
}

/// Write a response with a status and no body.
pub async fn write_status<S: Write>(socket: &mut S, status: u16) -> Result<(), S::Error> {
    socket
        .write_all(response_head(status, "", None, 0).as_bytes())
        .await
}

#[cfg(test)]
mod tests {
    use alloc::collections::VecDeque;
    use alloc::vec;
    use alloc::vec::Vec;
    use core::convert::Infallible;

    use embassy_futures::block_on;
    use embedded_io_async::{ErrorKind, ErrorType, Read, Write};

    use super::*;

    /// A connection that gives one chunk per read and records what is written to it.
    struct TestSocket {
        chunks: VecDeque<Vec<u8>>,
        written: Vec<u8>,
    }

    impl TestSocket {
        fn new(chunks: &[&[u8]]) -> Self {
            TestSocket {
                chunks: chunks.iter().map(|c| c.to_vec()).collect(),
                written: Vec::new(),
            }
        }
    }

    impl ErrorType for TestSocket {
        type Error = Infallible;
    }

    impl Read for TestSocket {
        async fn read(&mut self, buf: &mut [u8]) -> Result<usize, Infallible> {
            // A read into an empty slice returns 0, which the exchange would take for a close.
            assert!(!buf.is_empty(), "read into an empty slice");
            // No chunks left: the phone closed the connection.
            let Some(chunk) = self.chunks.front_mut() else {
                return Ok(0);
            };
            let n = chunk.len().min(buf.len());
            buf[..n].copy_from_slice(&chunk[..n]);
            chunk.drain(..n);
            if chunk.is_empty() {
                self.chunks.pop_front();
            }
            Ok(n)
        }
    }

    impl Write for TestSocket {
        async fn write(&mut self, buf: &[u8]) -> Result<usize, Infallible> {
            self.written.extend_from_slice(buf);
            Ok(buf.len())
        }

        async fn flush(&mut self) -> Result<(), Infallible> {
            Ok(())
        }
    }

    type Got<'b> = Result<Result<Received<'b>, u16>, ExchangeError<Infallible>>;

    fn read<'b>(chunks: &[&[u8]], buf: &'b mut [u8], max_head: usize) -> Got<'b> {
        block_on(read_request(&mut TestSocket::new(chunks), buf, max_head))
    }

    #[test]
    fn a_head_split_over_three_reads_is_read_whole() {
        let mut buf = [0u8; BUFFER_BYTES];
        let got = read(
            &[
                b"GET /mess",
                b"ages HTTP/1.1\r\nHost: 192.1",
                b"68.4.1\r\n\r\n",
            ],
            &mut buf,
            MAX_HEAD_BYTES,
        );
        assert_eq!(
            got,
            Ok(Ok(Received {
                method: Method::Get,
                path: "/messages",
                body: "",
                host: Some("192.168.4.1"),
            }))
        );
    }

    #[test]
    fn a_post_body_in_two_chunks_is_read_whole() {
        let mut buf = [0u8; BUFFER_BYTES];
        let got = read(
            &[
                b"POST /post HTTP/1.1\r\nContent-Length: 11\r\n\r\nname=a",
                b"&x=bc",
            ],
            &mut buf,
            MAX_HEAD_BYTES,
        );
        assert_eq!(
            got,
            Ok(Ok(Received {
                method: Method::Post,
                path: "/post",
                body: "name=a&x=bc",
                host: None,
            }))
        );
    }

    #[test]
    fn a_body_cut_short_is_closed() {
        let mut buf = [0u8; BUFFER_BYTES];
        let got = read(
            &[b"POST /post HTTP/1.1\r\nContent-Length: 11\r\n\r\nname"],
            &mut buf,
            MAX_HEAD_BYTES,
        );
        assert_eq!(got, Err(ExchangeError::Closed));
    }

    #[test]
    fn a_close_before_any_byte_is_closed() {
        let mut buf = [0u8; BUFFER_BYTES];
        assert_eq!(
            read(&[], &mut buf, MAX_HEAD_BYTES),
            Err(ExchangeError::Closed)
        );
    }

    #[test]
    fn a_put_gets_405() {
        let mut buf = [0u8; BUFFER_BYTES];
        let got = read(&[b"PUT / HTTP/1.1\r\n\r\n"], &mut buf, MAX_HEAD_BYTES);
        assert_eq!(got, Ok(Err(405)));
    }

    #[test]
    fn a_head_longer_than_the_limit_gets_413() {
        let mut buf = [0u8; BUFFER_BYTES];
        let mut head = Vec::from(&b"GET / HTTP/1.1\r\nX: "[..]);
        head.resize(1100, b'a');
        assert_eq!(read(&[&head], &mut buf, MAX_HEAD_BYTES), Ok(Err(413)));
    }

    #[test]
    fn a_buffer_that_fills_gets_413() {
        let mut buf = [0u8; 64];
        let mut head = Vec::from(&b"GET / HTTP/1.1\r\nX: "[..]);
        head.resize(96, b'a');
        head.extend_from_slice(b"\r\n\r\n");
        assert_eq!(head.len(), 100);
        assert_eq!(read(&[&head], &mut buf, MAX_HEAD_BYTES), Ok(Err(413)));
    }

    #[test]
    fn a_long_head_within_the_set_limit_parses() {
        let mut buf = vec![0u8; 8192 + MAX_BODY_BYTES];
        let mut head = Vec::from(&b"GET /long HTTP/1.1\r\nX: "[..]);
        head.resize(2996, b'a');
        head.extend_from_slice(b"\r\n\r\n");
        assert_eq!(head.len(), 3000);
        let got = read(&[&head], &mut buf, 8192);
        assert_eq!(
            got,
            Ok(Ok(Received {
                method: Method::Get,
                path: "/long",
                body: "",
                host: None,
            }))
        );
    }

    #[test]
    fn a_body_larger_than_a_small_buffer_gets_413() {
        let mut buf = [0u8; 64];
        let got = read(
            &[b"POST /post HTTP/1.1\r\nContent-Length: 100\r\n\r\nname=a"],
            &mut buf,
            MAX_HEAD_BYTES,
        );
        assert_eq!(got, Ok(Err(413)));
    }

    #[test]
    fn a_body_that_is_not_utf8_reads_as_empty() {
        let mut buf = [0u8; BUFFER_BYTES];
        let got = read(
            &[b"POST /post HTTP/1.1\r\nContent-Length: 2\r\n\r\n\xff\xfe"],
            &mut buf,
            MAX_HEAD_BYTES,
        );
        assert_eq!(
            got,
            Ok(Ok(Received {
                method: Method::Post,
                path: "/post",
                body: "",
                host: None,
            }))
        );
    }

    #[test]
    fn bytes_after_the_body_are_left_out() {
        let mut buf = [0u8; BUFFER_BYTES];
        let got = read(
            &[b"POST /post HTTP/1.1\r\nContent-Length: 3\r\n\r\nabcGET / HTTP/1.1\r\n\r\n"],
            &mut buf,
            MAX_HEAD_BYTES,
        );
        assert_eq!(
            got,
            Ok(Ok(Received {
                method: Method::Post,
                path: "/post",
                body: "abc",
                host: None,
            }))
        );
    }

    /// A connection whose every read fails.
    struct BrokenSocket;

    impl ErrorType for BrokenSocket {
        type Error = ErrorKind;
    }

    impl Read for BrokenSocket {
        async fn read(&mut self, _buf: &mut [u8]) -> Result<usize, ErrorKind> {
            Err(ErrorKind::ConnectionReset)
        }
    }

    #[test]
    fn a_socket_error_is_io_not_closed() {
        let mut buf = [0u8; BUFFER_BYTES];
        let got = block_on(read_request(&mut BrokenSocket, &mut buf, MAX_HEAD_BYTES));
        assert_eq!(got, Err(ExchangeError::Io(ErrorKind::ConnectionReset)));
    }

    #[test]
    fn write_response_writes_head_then_body() {
        let mut socket = TestSocket::new(&[]);
        let response = Response {
            status: 200,
            content_type: "text/html",
            location: None,
            body: "<p>hi</p>".into(),
        };
        block_on(write_response(&mut socket, &response)).unwrap();
        let written = core::str::from_utf8(&socket.written).unwrap();
        let (head, body) = written.split_once("\r\n\r\n").unwrap();
        assert!(head.starts_with("HTTP/1.1 200"), "{head}");
        assert!(head.contains("\r\nContent-Length: 9\r\n"), "{head}");
        assert_eq!(body, "<p>hi</p>");
    }

    #[test]
    fn write_status_writes_a_head_with_no_body() {
        let mut socket = TestSocket::new(&[]);
        block_on(write_status(&mut socket, 413)).unwrap();
        let written = core::str::from_utf8(&socket.written).unwrap();
        assert!(written.starts_with("HTTP/1.1 413 "), "{written}");
        assert!(written.ends_with("Content-Length: 0\r\nConnection: close\r\n\r\n"));
    }
}
