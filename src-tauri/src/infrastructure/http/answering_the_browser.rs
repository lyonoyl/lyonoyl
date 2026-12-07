//! The one request this machine's browser makes back to this application, at the end of a sign-in.
//!
//! A provider's sign-in page ends by sending the browser on to an address on this machine, with the
//! answer in the query of that address: the loopback redirect of RFC 8252, which is how an
//! application installed on a computer signs in. What listens there is here, in the networking
//! module, because it is HTTP — a request read, and one page written back — and HTTP is this
//! module's alone. What the answer has to carry, and what is done with it, is decided by whoever
//! waits.
//!
//! It listens on this machine's own address and nowhere else, on a port the system picks, for as
//! long as one sign-in waits. The one request it is waiting for is answered with a page; every other
//! request, a browser asking for an icon or another program trying its luck, is answered with
//! nothing found, and the wait goes on.

use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::time::{Duration, Instant};

/// The most of a request that is read: its line and its headers. A browser's are a few hundred
/// bytes, and the answer is in the line.
const LONGEST_REQUEST: usize = 16 * 1024;

/// How long one connection may take to say what it wants.
///
/// A browser opens connections ahead of need and may send nothing on them, and they are taken in
/// turn: the one that carries the answer must not wait behind one that never speaks.
const QUIET_CONNECTION: Duration = Duration::from_secs(1);

/// How often a wait with nothing arriving looks at whether it is still wanted.
const LOOKING: Duration = Duration::from_millis(50);

/// What the page is said to be, and what it may do: show its words, styled by itself, and nothing
/// else — no script, no picture, no request to anywhere. Never kept, and never named to the next
/// page as where the browser came from.
const PAGE_HEAD: &str = "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\n\
    Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'\r\n\
    Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n";

const NOT_FOUND: &[u8] =
    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";

/// Why a wait ended without an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoAnswer {
    /// There was nowhere on this machine to listen.
    CannotListen,
    /// The wait was given up: by whoever waited, or because it ran past its time.
    GivenUp,
}

/// A port on this machine, listening for the browser.
pub struct Listening {
    listener: TcpListener,
    port: u16,
}

impl Listening {
    /// Listening on this machine's own address, on a port the system picks.
    pub fn here() -> Result<Self, NoAnswer> {
        let listener = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
            .map_err(|_| NoAnswer::CannotListen)?;
        // Waited on in short turns rather than blocked on, so a wait somebody stops ends at once.
        listener
            .set_nonblocking(true)
            .map_err(|_| NoAnswer::CannotListen)?;
        let port = listener
            .local_addr()
            .map_err(|_| NoAnswer::CannotListen)?
            .port();

        Ok(Self { listener, port })
    }

    /// The address the browser is sent back to.
    ///
    /// Written as the number rather than as `localhost`, which a machine may resolve to another
    /// address, or to IPv6 while this listens on IPv4.
    pub fn address(&self) -> String {
        format!("http://127.0.0.1:{}/", self.port)
    }

    /// Waits for the request whose query `wanted` takes, answers it with a page saying `words`,
    /// and hands back that query.
    ///
    /// `given_up` is asked between connections and while nothing arrives, and `longest` is the
    /// most the wait takes. A request whose query `wanted` refuses is answered with nothing found,
    /// and so is a request for anything but the address handed out.
    pub fn answer(
        &self,
        wanted: &dyn Fn(&str) -> bool,
        words: &str,
        given_up: &dyn Fn() -> bool,
        longest: Duration,
    ) -> Result<String, NoAnswer> {
        // A clock that stops while the machine sleeps is the right one here: a sign-in is somebody
        // at the screen, and the time it is given is time they have.
        let until = Instant::now() + longest;

        loop {
            if given_up() || Instant::now() >= until {
                return Err(NoAnswer::GivenUp);
            }

            match self.listener.accept() {
                // Bound to this machine's own address, so nothing from elsewhere can arrive here;
                // asked all the same, since the answer carries a code.
                Ok((stream, from)) if from.ip().is_loopback() => {
                    if let Some(query) = Self::one(stream, wanted, words) {
                        return Ok(query);
                    }
                }
                Ok(_) => {}
                Err(failed) if failed.kind() == ErrorKind::WouldBlock => {
                    std::thread::sleep(LOOKING);
                }
                // A connection that went away between arriving and being taken, or a system out of
                // something for a moment: the wait goes on.
                Err(_) => std::thread::sleep(LOOKING),
            }
        }
    }

    /// One connection: the query it asks with, if it is the one waited for.
    fn one(mut stream: TcpStream, wanted: &dyn Fn(&str) -> bool, words: &str) -> Option<String> {
        // A connection taken from a listener that does not block may not block either, depending on
        // the system; this one waits, for a while.
        stream.set_nonblocking(false).ok()?;
        stream.set_read_timeout(Some(QUIET_CONNECTION)).ok()?;
        stream.set_write_timeout(Some(QUIET_CONNECTION)).ok()?;

        let head = the_head(&mut stream)?;
        let query = match the_target(&head).and_then(|target| target.split_once('?')) {
            Some(("/", query)) if wanted(query) => query.to_owned(),
            _ => {
                let _ = stream.write_all(NOT_FOUND);
                return None;
            }
        };

        let _ = stream.write_all(&the_page(words));
        let _ = stream.flush();

        Some(query)
    }
}

/// A request's line and headers, up to the blank line that ends them, or nothing when they do not
/// end in time or within [`LONGEST_REQUEST`].
fn the_head(stream: &mut TcpStream) -> Option<String> {
    let mut head = Vec::new();
    let mut piece = [0u8; 1024];

    while !head.windows(4).any(|four| four == b"\r\n\r\n") {
        let read = stream.read(&mut piece).ok()?;
        if read == 0 || head.len() + read > LONGEST_REQUEST {
            return None;
        }
        head.extend_from_slice(&piece[..read]);
    }

    String::from_utf8(head).ok()
}

/// What a request asks for: the target of a `GET`, and nothing for any other method.
fn the_target(head: &str) -> Option<&str> {
    let mut line = head.lines().next()?.split(' ');

    match (line.next(), line.next(), line.next()) {
        (Some("GET"), Some(target), Some(version)) if version.starts_with("HTTP/1.") => {
            Some(target)
        }
        _ => None,
    }
}

/// The page the browser is left on: the words, as text, and the product's name as its title.
fn the_page(words: &str) -> Vec<u8> {
    let body = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>Lyonoyl Mail</title><style>:root{{color-scheme:light dark}}\
         body{{margin:0;min-height:100vh;display:flex;align-items:center;justify-content:center;\
         font:16px/1.5 system-ui,-apple-system,\"Segoe UI\",sans-serif}}\
         p{{max-width:28em;margin:2em;text-align:center}}</style></head>\
         <body><p dir=\"auto\">{}</p></body></html>",
        as_text(words)
    );

    format!("{PAGE_HEAD}Content-Length: {}\r\n\r\n{body}", body.len()).into_bytes()
}

/// Words written so that a browser reads every character of them as text.
fn as_text(words: &str) -> String {
    let mut text = String::with_capacity(words.len());
    for character in words.chars() {
        match character {
            '&' => text.push_str("&amp;"),
            '<' => text.push_str("&lt;"),
            '>' => text.push_str("&gt;"),
            '"' => text.push_str("&quot;"),
            '\'' => text.push_str("&#39;"),
            other => text.push(other),
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::thread::JoinHandle;

    use super::*;

    const WORDS: &str = "You can close this tab";

    /// A browser that comes back with `requests`, one connection each, and keeps what it was told.
    fn a_browser(at: &str, requests: Vec<String>) -> JoinHandle<Vec<String>> {
        let port = at
            .trim_start_matches("http://127.0.0.1:")
            .trim_end_matches('/')
            .to_owned();

        std::thread::spawn(move || {
            requests
                .into_iter()
                .map(|request| {
                    let mut stream =
                        TcpStream::connect(format!("127.0.0.1:{port}")).expect("a connection");
                    stream.write_all(request.as_bytes()).expect("the request");
                    let mut answer = String::new();
                    let _ = stream.read_to_string(&mut answer);
                    answer
                })
                .collect()
        })
    }

    fn get(target: &str) -> String {
        format!("GET {target} HTTP/1.1\r\nHost: 127.0.0.1\r\nAccept: text/html\r\n\r\n")
    }

    fn carries_state_0(query: &str) -> bool {
        query.split('&').any(|pair| pair == "state=state-0")
    }

    fn never() -> bool {
        false
    }

    #[test]
    fn the_request_carrying_the_answer_is_answered_with_the_page_and_handed_back() {
        let listening = Listening::here().expect("somewhere to listen");
        let browser = a_browser(
            &listening.address(),
            vec![get("/?state=state-0&code=code-0")],
        );

        let query = listening.answer(&carries_state_0, WORDS, &never, Duration::from_secs(10));
        let told = browser.join().expect("the browser");

        assert_eq!(query, Ok("state=state-0&code=code-0".to_owned()));
        assert!(told[0].starts_with("HTTP/1.1 200 OK\r\n"), "{}", told[0]);
        assert!(told[0].contains(
            "\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'\r\n"
        ));
        assert!(told[0].contains("\r\nCache-Control: no-store\r\n"));
        assert!(told[0].contains(&format!("<p dir=\"auto\">{WORDS}</p>")));
    }

    #[test]
    fn anything_else_is_answered_with_nothing_found_and_the_wait_goes_on() {
        let listening = Listening::here().expect("somewhere to listen");
        let browser = a_browser(
            &listening.address(),
            vec![
                get("/favicon.ico"),
                // Another attempt's answer, or another program's guess.
                get("/?state=state-1&code=code-1"),
                get("/elsewhere?state=state-0&code=code-0"),
                "POST /?state=state-0&code=code-0 HTTP/1.1\r\nContent-Length: 0\r\n\r\n".to_owned(),
                get("/?state=state-0&code=code-0"),
            ],
        );

        let query = listening.answer(&carries_state_0, WORDS, &never, Duration::from_secs(10));
        let told = browser.join().expect("the browser");

        assert_eq!(query, Ok("state=state-0&code=code-0".to_owned()));
        for refused in &told[..4] {
            assert!(
                refused.starts_with("HTTP/1.1 404 Not Found\r\n"),
                "{refused}"
            );
        }
        assert!(told[4].starts_with("HTTP/1.1 200 OK\r\n"));
    }

    #[test]
    fn the_words_are_shown_as_text_and_never_as_markup() {
        let page =
            String::from_utf8(the_page("<script>alert(1)</script> & \"Zeta's\"")).expect("text");

        assert!(page.contains("&lt;script&gt;alert(1)&lt;/script&gt; &amp; &quot;Zeta&#39;s&quot;"));
        assert!(!page.contains("<script>"));
    }

    #[test]
    fn a_wait_given_up_ends_without_an_answer() {
        let listening = Listening::here().expect("somewhere to listen");

        assert_eq!(
            listening.answer(&carries_state_0, WORDS, &|| true, Duration::from_secs(10)),
            Err(NoAnswer::GivenUp)
        );
        assert_eq!(
            listening.answer(&carries_state_0, WORDS, &never, Duration::from_millis(100)),
            Err(NoAnswer::GivenUp)
        );
    }

    #[test]
    fn it_listens_on_this_machine_alone() {
        let listening = Listening::here().expect("somewhere to listen");

        assert!(listening.address().starts_with("http://127.0.0.1:"));
        assert!(listening
            .listener
            .local_addr()
            .expect("an address")
            .ip()
            .is_loopback());
    }

    #[test]
    fn a_connection_that_says_nothing_does_not_hold_up_the_one_that_does() {
        let listening = Listening::here().expect("somewhere to listen");
        let silent = TcpStream::connect(
            listening
                .address()
                .trim_start_matches("http://")
                .trim_end_matches('/'),
        )
        .expect("a connection that never speaks");
        let browser = a_browser(
            &listening.address(),
            vec![get("/?state=state-0&code=code-0")],
        );

        let started = Instant::now();
        let query = listening.answer(&carries_state_0, WORDS, &never, Duration::from_secs(10));

        assert_eq!(query, Ok("state=state-0&code=code-0".to_owned()));
        assert!(started.elapsed() < Duration::from_secs(5));
        drop(silent);
        browser.join().expect("the browser");
    }

    #[test]
    fn a_request_whose_head_never_ends_is_not_read_for_ever() {
        let listening = Listening::here().expect("somewhere to listen");
        let endless = format!("GET /?{} HTTP/1.1\r\n", "a".repeat(LONGEST_REQUEST));
        let browser = a_browser(
            &listening.address(),
            vec![endless, get("/?state=state-0&code=code-0")],
        );

        let query = listening.answer(&carries_state_0, WORDS, &never, Duration::from_secs(10));

        assert_eq!(query, Ok("state=state-0&code=code-0".to_owned()));
        browser.join().expect("the browser");
    }
}
