//! MCP: the editor driven by an AI model, over HTTP on this computer.
//!
//! The server speaks the Model Context Protocol's JSON-RPC over one POST
//! endpoint, `/mcp`. Its tools are listed in `app/mcp/tools.json`. Every tool
//! that changes the forms makes the same [`Command`]s the panel makes.
//!
//! **Who may call it.** It starts only when asked for, with `--claude`, and
//! listens on 127.0.0.1 only. Any program on this computer could still
//! reach that address, including one run by another person signed in to
//! it, or one in WSL or a container, so every request must carry a secret
//! that only the user and the AI model's client know, sent as
//! `Authorization: Bearer <secret>`. The secret is kept in the system's own
//! store for secrets ([`secret`](mod@secret)), or in [`SECRET_VARIABLE`] where
//! that is set, and the client asks for it with `--mcp-headers`. Where
//! neither can be had the server does not start, unless `--no-secret` says
//! to start it open, which is logged as a warning each time. A web page open in a browser on
//! this computer could also try to post to it, so a request is refused
//! unless it names this computer as its host, comes from no web origin but
//! a local one, and is JSON (which a page cannot send across origins
//! without asking first). Requests are bounded in size and in time, and
//! a refused request's body is never read ([`http`]).
//! https://modelcontextprotocol.io/specification/2025-06-18/basic/transports#security-warning
//!
//! **Threads.** A server thread takes requests and answers the protocol's
//! own messages. A tool call is passed to the editor's thread as a [`Call`]
//! and the server thread waits for its answer, so the editor is only ever
//! touched from its own thread.

use crate::text;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

mod http;
pub mod secret;
pub mod tools;

/// The largest request body read, in bytes.
const MOST_BYTES: usize = 1 << 20;
/// The environment variable that holds the secret every request carries.
pub const SECRET_VARIABLE: &str = "BRICKWRIGHT_MCP_TOKEN";
/// The fewest characters a secret may have: 32 random characters are far
/// past guessing, one request at a time.
const FEWEST: usize = 32;
/// How long the server thread waits for the editor to answer a tool call.
const PATIENCE: Duration = Duration::from_secs(120);

/// A tool call on its way to the editor's thread.
pub struct Call {
    pub tool: String,
    pub arguments: Value,
    pub answer: Sender<Answer>,
    /// Told once the answer has been written and the connection closed.
    written: Receiver<()>,
}

impl Call {
    /// Answers the last call before the program ends, and returns once the
    /// answer has been written and the connection closed, or after
    /// [`http::TIMELY`] at the most; whether it went out. The program can
    /// then end at once, where a fixed wait might end it first.
    pub fn answer_last(self, answer: Answer) -> bool {
        self.answer.send(answer).is_ok() && self.written.recv_timeout(http::TIMELY).is_ok()
    }
}

/// What a tool gives back.
pub enum Answer {
    Text(String),
    /// A PNG's bytes.
    Picture(Vec<u8>),
    /// Why the tool could not do what was asked.
    Refused(String),
}

/// What a tool asks of the editor's host, beyond changing the forms.
pub enum Outcome {
    Done(Answer),
    /// A picture of the editor, with the panel or without.
    Screenshot {
        panel: bool,
    },
    Quit,
}

/// Starts the server on `port` of this computer (0 for any free port),
/// guarded by the secret (see [`secret()`]), or `open` with none. Returns the
/// port it took and where tool calls arrive. `wake` is called from the
/// server thread whenever a call is waiting.
pub fn serve(port: u16, open: bool, wake: impl Fn() + Send + 'static) -> Result<(u16, Receiver<Call>), String> {
    let secret = match open {
        true => {
            crate::log("warn", &text::words!("mcp", "open"));
            None
        },
        false => Some(secret().map_err(|why| text::words!("mcp", "not_started", why = why))?),
    };
    serve_with(port, secret, wake)
}

/// The secret requests must carry: the one kept in the system's store,
/// made there the first time, or where the system has no store,
/// [`SECRET_VARIABLE`]'s. Or why there is none.
///
/// The store comes first so that the editor and the client's helper agree
/// whatever their environments hold: Claude Code takes variables that look
/// like credentials out of a project helper's environment.
pub fn secret() -> Result<String, String> {
    chosen(crate::mcp::secret::kept(), std::env::var(SECRET_VARIABLE).ok())
}

/// The secret from the store's answer, `kept`, or else from the variable's
/// value. Each must be long enough (see [`fit`]): another program running
/// as the user could have put an empty secret in the store, which an empty
/// `Bearer ` would match. A short one in the store is refused, rather than
/// passed over for the variable, so that the user hears of it.
fn chosen(kept: Result<String, String>, variable: Option<String>) -> Result<String, String> {
    match (kept, variable) {
        (Ok(kept), _) => fit(kept).ok_or_else(|| text::words!("mcp", "short_kept", fewest = FEWEST)),
        (Err(_), Some(value)) => {
            fit(value).ok_or_else(|| text::words!("mcp", "short_secret", variable = SECRET_VARIABLE, fewest = FEWEST))
        },
        (Err(why), None) => {
            Err(text::words!("mcp", "no_secret", why = why, variable = SECRET_VARIABLE, fewest = FEWEST))
        },
    }
}

/// The headers an AI model's client sends with every request, as JSON:
/// what `--mcp-headers` prints, for Claude Code's `headersHelper`.
pub fn headers() -> Result<String, String> {
    Ok(json!({ "Authorization": format!("Bearer {}", secret()?) }).to_string())
}

/// `secret` if it can be one: at least [`FEWEST`] characters, none of them
/// a space or a control character, which a header could not carry.
fn fit(secret: String) -> Option<String> {
    (secret.chars().count() >= FEWEST && secret.bytes().all(|b| b.is_ascii_graphic())).then_some(secret)
}

/// Whether `given` is the secret, compared in time that does not depend on
/// where they first differ, so that the time of a refusal does not tell
/// how much of a guess was right.
fn is_secret(given: &[u8], secret: &[u8]) -> bool {
    let differ = given.iter().zip(secret).fold(0, |differ, (a, b)| differ | (a ^ b));
    given.len() == secret.len() && differ == 0
}

/// Starts the server with `secret`, or open with none (see [`serve`]).
fn serve_with(
    port: u16,
    secret: Option<String>,
    wake: impl Fn() + Send + 'static,
) -> Result<(u16, Receiver<Call>), String> {
    let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|e| match e.kind() {
        std::io::ErrorKind::AddrInUse => text::words!("mcp", "port_taken", port = port, why = e),
        _ => text::words!("mcp", "no_port", port = port, why = e),
    })?;
    let port = listener.local_addr().map_or(port, |address| address.port());
    let (calls, arriving) = channel();
    std::thread::spawn(move || {
        // One connection at a time, on this one thread: answers are quick,
        // the server has one client, and a connection that sends nothing
        // holds it for at most `http::TIMELY`. Others wait in the system's
        // queue of connections, which is bounded, so no number of them
        // makes threads or memory grow.
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            // The head and the body go out as two writes, which Nagle's
            // algorithm would hold back until the first is acknowledged.
            let _ = stream.set_nodelay(true);
            let mut timed = http::Timed::new(&stream);
            let (written, told) = channel();
            let (status, body) = match received(&mut timed, port, secret.as_deref()) {
                Err((status, why)) => (status, json!({ "error": why }).to_string()),
                Ok(message) => match reply(&message, &calls, &wake, told) {
                    Some(reply) => (200, reply.to_string()),
                    // A notification has no answer.
                    None => (202, String::new()),
                },
            };
            timed.renew();
            let _ = http::answer(&mut timed, status, &body);
            // The answer is whole: the client is told so by the connection
            // closing, and the call by `written` (see `Call::answer_last`).
            let _ = stream.shutdown(std::net::Shutdown::Write);
            let _ = written.send(());
        }
    });
    Ok((port, arriving))
}

/// A request's JSON, read from `stream`, or the HTTP status and reason it
/// is refused with. Its body is read only once everything else is checked.
fn received(stream: &mut (impl Read + Write), port: u16, secret: Option<&str>) -> Result<Value, (u16, String)> {
    let head = http::head(stream)?;
    // The secret as it was sent: its case matters, so it is not lowered.
    let bearer = head.header("authorization").and_then(|value| value.strip_prefix(b"Bearer "));
    let header =
        |name: &str| head.header(name).and_then(|value| std::str::from_utf8(value).ok()).map(str::to_ascii_lowercase);
    let local = |host: &str| {
        let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
        ["127.0.0.1", "localhost"].contains(&name)
    };
    if head.method != "POST" || head.path != "/mcp" {
        return Err((404, text::words!("mcp", "post")));
    }
    if !header("host").is_some_and(|host| local(&host)) {
        return Err((403, text::words!("mcp", "host", port = port)));
    }
    if header("origin").is_some_and(|origin| !local(origin.trim_start_matches("http://"))) {
        return Err((403, text::words!("mcp", "origin")));
    }
    let carried = |secret: &str| bearer.is_some_and(|given| is_secret(given, secret.as_bytes()));
    if !secret.is_none_or(carried) {
        return Err((401, text::words!("mcp", "unauthorised")));
    }
    if !header("content-type").is_some_and(|kind| kind.starts_with("application/json")) {
        return Err((415, text::words!("mcp", "json_body")));
    }
    let length = head.length().filter(|&length| length <= MOST_BYTES);
    let length = length.ok_or_else(|| (413, text::words!("mcp", "length", most = MOST_BYTES)))?;
    let body = http::body(head, stream, length).map_err(|e| (400, text::words!("mcp", "unread", why = e)))?;
    serde_json::from_slice(&body).map_err(|e| (400, text::words!("mcp", "not_json", why = e)))
}

/// The answer to one JSON-RPC message, or `None` if it is a notification.
fn reply(message: &Value, calls: &Sender<Call>, wake: &impl Fn(), written: Receiver<()>) -> Option<Value> {
    let id = message.get("id")?.clone();
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    let result = match message.get("method").and_then(Value::as_str).unwrap_or("") {
        "initialize" => Ok(json!({
            // The protocol version the client asked for is the one spoken:
            // only its basic messages are used, which every version has.
            "protocolVersion": params.get("protocolVersion").cloned().unwrap_or(json!("2025-06-18")),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "brickwright", "version": env!("CARGO_PKG_VERSION") },
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools::tools() })),
        "tools/call" => {
            let tool = params.get("name").and_then(Value::as_str).unwrap_or("").to_string();
            let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
            let (answer, waiting) = channel();
            let sent = calls.send(Call { tool, arguments, answer, written }).is_ok();
            wake();
            let answer = match waiting.recv_timeout(PATIENCE) {
                Ok(answer) if sent => answer,
                _ => Answer::Refused(text::words!("mcp", "no_answer")),
            };
            Ok(match answer {
                Answer::Text(text) => {
                    json!({ "content": [{ "type": "text", "text": text }], "isError": false })
                },
                Answer::Refused(why) => {
                    json!({ "content": [{ "type": "text", "text": why }], "isError": true })
                },
                Answer::Picture(png) => {
                    use base64::Engine;
                    let data = base64::engine::general_purpose::STANDARD.encode(png);
                    json!({ "content": [{ "type": "image", "data": data, "mimeType": "image/png" }], "isError": false })
                },
            })
        },
        other => Err(json!({ "code": -32601, "message": text::words!("mcp", "no_method", method = other) })),
    };
    Some(match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err(error) => json!({ "jsonrpc": "2.0", "id": id, "error": error }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Editor;
    use std::io::Write;

    /// One HTTP request to the server, written by hand, and its answer.
    fn post(port: u16, headers: &str, body: &str) -> String {
        let length = body.len();
        sent(
            port,
            &format!("POST /mcp HTTP/1.1\r\n{headers}Content-Length: {length}\r\nConnection: close\r\n\r\n{body}"),
        )
    }

    /// `request` sent as it is on a connection of its own, and the answer,
    /// or as much of it as came within 10 seconds.
    fn sent(port: u16, request: &str) -> String {
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut answer = String::new();
        let _ = stream.read_to_string(&mut answer);
        answer
    }

    /// The secret must be set and long enough, and a header can carry it;
    /// only the secret itself, whole and in its own case, is taken.
    #[test]
    fn the_secret_must_be_long_and_whole() {
        assert!(fit("short".into()).is_none());
        assert!(fit(format!("{} ", "a".repeat(40))).is_none(), "a space");
        assert!(fit(format!("{}\r\nX: y", "a".repeat(40))).is_none(), "a line break");
        let good = "0123456789abcdef0123456789ABCDEF";
        assert_eq!(fit(good.into()).unwrap(), good);
        assert!(is_secret(good.as_bytes(), good.as_bytes()));
        for wrong in ["", "0123456789abcdef0123456789abcdef", "0123456789abcdef0123456789ABCDE"] {
            assert!(!is_secret(wrong.as_bytes(), good.as_bytes()), "{wrong}");
        }
        assert!(!is_secret(format!("{good}x").as_bytes(), good.as_bytes()), "longer");
    }

    /// The secret in the system's store is held to the variable's rule: a
    /// short or empty one there refuses to start, whatever the variable
    /// holds (audit finding 11).
    #[test]
    fn a_short_secret_in_the_store_is_refused() {
        let good = "0123456789abcdef0123456789ABCDEF".to_string();
        let store = |kept: &str| Ok(kept.to_string());
        for short in ["", "short", "0123456789abcdef0123456789ABCDE"] {
            assert!(chosen(store(short), None).is_err(), "{short:?}");
            assert!(chosen(store(short), Some(good.clone())).is_err(), "{short:?} with the variable set");
        }
        assert_eq!(chosen(store(&good), Some("other".into())).unwrap(), good, "the store comes first");
        assert_eq!(chosen(Err("no store".into()), Some(good.clone())).unwrap(), good);
        assert!(chosen(Err("no store".into()), Some("short".into())).is_err());
        assert!(chosen(Err("no store".into()), None).is_err());
    }

    /// The last answer before the program ends has been written when
    /// `answer_last` returns, so the program can end at once: the client
    /// has the whole answer, which a fixed wait did not promise.
    #[test]
    fn the_last_answer_has_gone_out_when_it_returns() {
        const SECRET: &str = "0123456789abcdef0123456789abcdef";
        let (port, calls) = serve_with(0, Some(SECRET.into()), || ()).unwrap();
        let closing = text::words!("run", "closing");
        let said = closing.clone();
        // At most as long as the client waits, so that a refused request fails
        // the test and does not hang it.
        let editor = std::thread::spawn(move || {
            calls.recv_timeout(Duration::from_secs(10)).is_ok_and(|call| call.answer_last(Answer::Text(said)))
        });
        let headers =
            format!("Host: 127.0.0.1:{port}\r\nAuthorization: Bearer {SECRET}\r\nContent-Type: application/json\r\n");
        let quit = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "quit"}});
        let answer = post(port, &headers, &quit.to_string());
        assert!(editor.join().unwrap(), "the server said the answer was written");
        assert!(answer.starts_with("HTTP/1.1 200") && answer.contains(&closing), "{answer}");
    }

    #[test]
    fn the_server_answers_local_json_and_refuses_the_rest() {
        const SECRET: &str = "0123456789abcdef0123456789abcdef";
        let (port, calls) = serve_with(0, Some(SECRET.into()), || ()).unwrap();
        // The editor's side: answer each call as the host would.
        std::thread::spawn(move || {
            let mut editor = Editor::default();
            for call in calls {
                if let Outcome::Done(answer) = tools::call(&mut editor, &call.tool, &call.arguments) {
                    let _ = call.answer.send(answer);
                }
            }
        });
        let host = format!("Host: 127.0.0.1:{port}\r\n");
        let bearer = format!("Authorization: Bearer {SECRET}\r\n");
        let good = format!("{host}{bearer}Content-Type: application/json\r\n");
        let asked = |method: &str, params: Value| {
            json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string()
        };

        let started = post(port, &good, &asked("initialize", json!({"protocolVersion": "2025-06-18"})));
        assert!(started.starts_with("HTTP/1.1 200") && started.contains("\"brickwright\""), "{started}");
        assert!(post(port, &good, &asked("tools/list", json!({}))).contains("add_form"));
        let added = post(port, &good, &asked("tools/call", json!({"name": "add_form", "arguments": {"form": "cube"}})));
        let said = text::words!("mcp", "added", id = 0);
        assert!(added.contains(&said) && added.contains("\"isError\":false"), "{added}");
        let refused = post(port, &good, &asked("tools/call", json!({"name": "add_form", "arguments": {"form": "x"}})));
        assert!(refused.contains("\"isError\":true"), "{refused}");
        assert!(post(port, &good, &asked("no/such", json!({}))).contains("-32601"));
        let notified = post(port, &good, &json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string());
        assert!(notified.starts_with("HTTP/1.1 202"), "{notified}");

        let body = asked("tools/list", json!({}));
        let from_a_page = format!("{good}Origin: https://example.com\r\n");
        assert!(post(port, &from_a_page, &body).starts_with("HTTP/1.1 403"));
        let rebound = "Host: evil.example\r\nContent-Type: application/json\r\n";
        assert!(post(port, rebound, &body).starts_with("HTTP/1.1 403"));
        // Without the secret, with another, or with it in another case.
        let json = "Content-Type: application/json\r\n";
        let others = ["Authorization: Bearer nope\r\n", "Authorization: Bearer 0123456789ABCDEF0123456789abcdef\r\n"];
        for wrong in [""].into_iter().chain(others) {
            let headers = format!("{host}{wrong}{json}");
            assert!(post(port, &headers, &body).starts_with("HTTP/1.1 401"), "{wrong}");
        }
        let as_a_form = format!("{host}{bearer}Content-Type: text/plain\r\n");
        assert!(post(port, &as_a_form, &body).starts_with("HTTP/1.1 415"));
        assert!(post(port, &good, "{not json").starts_with("HTTP/1.1 400"));
        // A body too large is refused from its stated length, unread.
        let too_long = format!("{good}Content-Length: {}\r\n", MOST_BYTES + 1);
        assert!(sent(port, &format!("POST /mcp HTTP/1.1\r\n{too_long}\r\n")).starts_with("HTTP/1.1 413"));
        let unsaid = format!("POST /mcp HTTP/1.1\r\n{good}Transfer-Encoding: chunked\r\n\r\n");
        assert!(sent(port, &unsaid).starts_with("HTTP/1.1 413"), "a length the head does not say");
        let twice = format!("POST /mcp HTTP/1.1\r\n{good}Content-Length: 2\r\nContent-Length: 2\r\n\r\n{{}}");
        assert!(sent(port, &twice).starts_with("HTTP/1.1 413"), "two lengths");
    }

    /// Requests made to use up the server's memory or hold it, with no
    /// secret and with it (audit findings 1 and 4). Each is answered at
    /// once or cut off within the time limit, and the server goes on
    /// answering others.
    #[test]
    fn hostile_requests_neither_stop_nor_hold_the_server() {
        const SECRET: &str = "0123456789abcdef0123456789abcdef";
        let (port, _calls) = serve_with(0, Some(SECRET.into()), || ()).unwrap();
        let host = format!("Host: 127.0.0.1:{port}\r\nContent-Type: application/json\r\n");
        let bearer = format!("Authorization: Bearer {SECRET}\r\n");
        let ping = json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}).to_string();
        let alive = || post(port, &format!("{host}{bearer}"), &ping).starts_with("HTTP/1.1 200");

        // A body of 1 TiB declared and never sent: tiny_http allocated it
        // to drain it after the refusal, and the editor aborted.
        for headers in [host.clone(), format!("{host}{bearer}")] {
            let huge = format!("POST /mcp HTTP/1.1\r\n{headers}Content-Length: 1099511627776\r\n\r\n");
            let answer = sent(port, &huge);
            assert!(answer.starts_with("HTTP/1.1 401") || answer.starts_with("HTTP/1.1 413"), "{answer}");
            assert!(alive());
        }

        // A refused request whose body never comes, on a connection left
        // open: answered at once, and nothing waits on it.
        let started = std::time::Instant::now();
        let mut held = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(held, "POST /mcp HTTP/1.1\r\n{host}Content-Length: 5000\r\n\r\n").unwrap();
        held.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut answer = [0u8; 12];
        held.read_exact(&mut answer).unwrap();
        assert_eq!(&answer, b"HTTP/1.1 401");
        assert!(alive());
        assert!(started.elapsed() < http::TIMELY, "{:?}", started.elapsed());

        // With the secret, a body that never comes is waited for only until
        // the time limit, and then the connection is closed.
        let started = std::time::Instant::now();
        let mut slow = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(slow, "POST /mcp HTTP/1.1\r\n{host}{bearer}Content-Length: 100000\r\n\r\n{{\"").unwrap();
        assert!(alive());
        let waited = started.elapsed();
        assert!(waited >= http::TIMELY - Duration::from_millis(100) && waited < 3 * http::TIMELY, "{waited:?}");
        drop((held, slow));

        // A head with no end: refused once it fills the buffer, so that its
        // memory is bounded. Exactly the buffer is sent, so that nothing is
        // left unread when the connection closes.
        let endless = format!("POST /{}", "a".repeat(http::MOST_HEAD - 6));
        assert!(sent(port, &endless).starts_with("HTTP/1.1 431"));
        let many = (0..40).map(|i| format!("X-{i}: y\r\n")).collect::<String>();
        assert!(sent(port, &format!("POST /mcp HTTP/1.1\r\n{host}{many}\r\n")).starts_with("HTTP/1.1 431"));
        // Not HTTP: refused at once. (Not a TLS handshake, which a security
        // program's filter may hold back before it reaches the server.)
        let started = std::time::Instant::now();
        assert!(sent(port, "P\x01ST /mcp HTTP/1.1\r\n\r\n").starts_with("HTTP/1.1 400"));
        assert!(started.elapsed() < http::TIMELY, "{:?}", started.elapsed());
        assert!(alive());
    }

    /// A client that asks to be told to go on before it sends its body, as
    /// curl does for a body over 1 KiB, is told so and answered.
    #[test]
    fn a_client_that_waits_to_go_on_is_told_to() {
        let (port, _calls) = serve_with(0, None, || ()).unwrap();
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}).to_string();
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        let length = body.len();
        let head = "POST /mcp HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\n";
        write!(stream, "{head}Content-Length: {length}\r\nExpect: 100-continue\r\n\r\n").unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut go_on = [0u8; 25];
        stream.read_exact(&mut go_on).unwrap();
        assert_eq!(&go_on, b"HTTP/1.1 100 Continue\r\n\r\n");
        stream.write_all(body.as_bytes()).unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        assert!(answer.starts_with("HTTP/1.1 200") && answer.contains("Connection: close"), "{answer}");
    }

    /// Started open, with --no-secret, the server takes a request with no
    /// secret; everything else it checks still holds.
    #[test]
    fn an_open_server_takes_requests_with_no_secret() {
        let (port, _calls) = serve_with(0, None, || ()).unwrap();
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}).to_string();
        let local = format!("Host: 127.0.0.1:{port}\r\nContent-Type: application/json\r\n");
        assert!(post(port, &local, &body).starts_with("HTTP/1.1 200"));
        let rebound = "Host: evil.example\r\nContent-Type: application/json\r\n";
        assert!(post(port, rebound, &body).starts_with("HTTP/1.1 403"));
    }
}
