//! The MCP server's HTTP/1.1: one request on each connection, read within
//! limits of size and time, then one answer, after which the connection is
//! closed.
//!
//! **Why our own loop.** The server takes one client, the user's AI model,
//! and one kind of request, a JSON post. What it must not do is let any
//! other program on the computer stop it or use up its memory, and a
//! general server crate gets in the way of that: tiny_http, used before,
//! drained an unread body with an allocation of whatever size the request
//! declared, read header lines with no limit, had no timeouts, and gave
//! each connection a thread. So the request head is parsed by `httparse`, a
//! small parser that allocates nothing, into a buffer of fixed size, and
//! everything around it is here, where its limits can be seen.
//! https://docs.rs/httparse
//! https://www.rfc-editor.org/rfc/rfc9112
//!
//! **Limits.** The head must fit in [`MOST_HEAD`] bytes and
//! [`MOST_HEADERS`] headers. A body must say its length, which the caller
//! checks before any of it is read, and is read through `.take()`. A body
//! the server refuses is never read: the connection is closed instead,
//! which is why every answer says `Connection: close`. A connection has
//! [`TIMELY`] to send its request, and again to take its answer.

use crate::text;
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

/// The largest request head (the request line and the headers), in bytes.
/// An AI model's client sends well under 1 KiB; 16 KiB is what common
/// servers allow, and is small enough to sit on the server thread's stack.
pub(super) const MOST_HEAD: usize = 16 * 1024;
/// The most headers a request may have. A client sends about ten.
const MOST_HEADERS: usize = 32;
/// How long a connection has to send its whole request, and again to take
/// the whole answer. On this computer either takes a few milliseconds, so
/// this is far past what a client needs, and bounds how long a connection
/// that sends nothing holds the server, which takes one at a time.
pub(super) const TIMELY: Duration = Duration::from_secs(3);

/// A request's line and headers: what is checked before any body is read.
pub(super) struct Head {
    pub method: String,
    pub path: String,
    headers: Vec<(String, Vec<u8>)>,
    /// What came after the head in the same reads: the body's start.
    early: Vec<u8>,
}

impl Head {
    /// The first header called `name`, whatever its case, as sent.
    pub fn header(&self, name: &str) -> Option<&[u8]> {
        self.headers
            .iter()
            .find(|(field, _)| field.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_slice())
    }

    /// The body's length as `Content-Length` says it: one header of digits
    /// only, and no `Transfer-Encoding`, whose chunks would make the length
    /// unknown until the end. Or `None`.
    pub fn length(&self) -> Option<usize> {
        let mut lengths = self.headers.iter().filter(|(field, _)| field.eq_ignore_ascii_case("content-length"));
        let length = lengths.next()?;
        let digits = std::str::from_utf8(&length.1)
            .ok()
            .filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()));
        match lengths.next().is_none() && self.header("transfer-encoding").is_none() {
            true => digits?.parse().ok(),
            false => None,
        }
    }
}

/// Reads a request's head, or the HTTP status and reason it is refused
/// with. Nothing past the head is asked for, apart from what arrives with it.
pub(super) fn head(stream: &mut impl Read) -> Result<Head, (u16, String)> {
    let mut buffer = [0u8; MOST_HEAD];
    let mut filled = 0;
    loop {
        let read = stream.read(&mut buffer[filled..]).map_err(|e| (400, text::words!("mcp", "unread", why = e)))?;
        if read == 0 {
            return Err((400, text::words!("mcp", "cut_off")));
        }
        filled += read;
        // Parsed again from the start after each read: the head is at most
        // 16 KiB, and the time limit bounds how many reads there are.
        let mut headers = [httparse::EMPTY_HEADER; MOST_HEADERS];
        let mut request = httparse::Request::new(&mut headers);
        let too_large = || (431, text::words!("mcp", "head", most = MOST_HEAD, headers = MOST_HEADERS));
        match request.parse(&buffer[..filled]) {
            Ok(httparse::Status::Complete(end)) => {
                return Ok(Head {
                    method: request.method.unwrap_or_default().to_string(),
                    path: request.path.unwrap_or_default().to_string(),
                    headers: request.headers.iter().map(|h| (h.name.to_string(), h.value.to_vec())).collect(),
                    early: buffer[end..filled].to_vec(),
                });
            },
            Ok(httparse::Status::Partial) if filled < MOST_HEAD => {},
            Ok(httparse::Status::Partial) | Err(httparse::Error::TooManyHeaders) => return Err(too_large()),
            Err(e) => return Err((400, text::words!("mcp", "not_http", why = e))),
        }
    }
}

/// Reads a body of `length` bytes, which the caller has checked against its
/// limit, after the head it follows. A client that waits to be told to go
/// on (`Expect: 100-continue`, as curl does) is told so first.
pub(super) fn body(head: Head, stream: &mut (impl Read + Write), length: usize) -> io::Result<Vec<u8>> {
    let waits = head.header("expect").is_some_and(|v| v.eq_ignore_ascii_case(b"100-continue"));
    let mut body = head.early;
    body.truncate(length);
    if body.len() < length && waits {
        stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?;
    }
    let rest = length - body.len();
    stream.take(rest as u64).read_to_end(&mut body)?;
    match body.len() == length {
        true => Ok(body),
        false => Err(io::ErrorKind::UnexpectedEof.into()),
    }
}

/// Writes the answer: JSON with `status`, and the connection then closes.
pub(super) fn answer(stream: &mut impl Write, status: u16, body: &str) -> io::Result<()> {
    let head = format!(
        "HTTP/1.1 {status} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        reason(status),
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body.as_bytes())?;
    stream.flush()
}

/// The reason phrase HTTP gives each status this server answers with.
/// https://www.rfc-editor.org/rfc/rfc9110#name-status-codes
fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        202 => "Accepted",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        413 => "Content Too Large",
        415 => "Unsupported Media Type",
        431 => "Request Header Fields Too Large",
        _ => "",
    }
}

/// A connection with a deadline: each read or write may wait only for the
/// time left before it. A socket's own timeout counts each read on its own,
/// so a client sending a byte at a time could hold the server forever.
pub(super) struct Timed<'a> {
    stream: &'a TcpStream,
    until: Instant,
}

impl<'a> Timed<'a> {
    /// `stream`, with [`TIMELY`] from now.
    pub fn new(stream: &'a TcpStream) -> Self {
        Timed { stream, until: Instant::now() + TIMELY }
    }

    /// Gives the connection [`TIMELY`] again from now, for the answer: the
    /// editor's own time on a tool call is not the client's.
    pub fn renew(&mut self) {
        self.until = Instant::now() + TIMELY;
    }

    fn left(&self) -> io::Result<Duration> {
        let left = self.until.saturating_duration_since(Instant::now());
        // A timeout of zero is refused by the socket, and means none left.
        match left.is_zero() {
            true => Err(io::ErrorKind::TimedOut.into()),
            false => Ok(left),
        }
    }
}

impl Read for Timed<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.stream.set_read_timeout(Some(self.left()?))?;
        (&mut &*self.stream).read(buffer)
    }
}

impl Write for Timed<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.stream.set_write_timeout(Some(self.left()?))?;
        (&mut &*self.stream).write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        (&mut &*self.stream).flush()
    }
}
