//! Upgrading a plain connection to TLS before anything else is said on it: IMAP's `STARTTLS`.
//!
//! IMAP is the one protocol this module upgrades: mail is the only thing it connects to that is ever
//! protected so, and sending's `STARTTLS` is the submission library's own. The exchange is the
//! server's greeting, the command, and the server's yes, and nothing else crosses the connection
//! before the handshake: no capability is asked for, and nothing the server said is kept, since
//! anybody on the way can have written any of it.
//!
//! A server that will not upgrade is left there. Signing in over the plain connection is what a
//! person who chose STARTTLS chose against, and somebody on the way who answers the command with a
//! refusal, or greets with `PREAUTH` — a connection already signed in, which may not be upgraded —
//! is asking for exactly that.

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use super::{TransportError, CONNECT_TIMEOUT};

/// The tag of the one command sent before the handshake. Any tag would do: nothing else is asked on
/// the connection until the handshake is over.
const TAG: &[u8] = b"T1";

/// The most the server may say before the handshake, its greeting included. A greeting that lists
/// the server's capabilities is a few hundred bytes; a server that goes on past this is refused
/// rather than kept in memory.
pub(super) const MOST_SAID: usize = 16 * 1024;

/// The stream, once the server behind it has agreed to upgrade it and before the handshake,
/// with nothing of what the server said left unread.
///
/// Bounded as a whole by [`CONNECT_TIMEOUT`], as a handshake is, rather than by silence: a server
/// sending a byte every few seconds is never silent, and this exchange is three lines long.
pub(super) async fn ready_for_tls<S>(stream: S) -> Result<S, TransportError>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    tokio::time::timeout(CONNECT_TIMEOUT, agreed(stream))
        .await
        .map_err(|_| TransportError::Timeout)?
}

async fn agreed<S>(mut stream: S) -> Result<S, TransportError>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut heard = Heard::default();

    match greeting(&heard.line(&mut stream).await?) {
        Greeting::Ready => {}
        Greeting::Goodbye => return Err(TransportError::SaidGoodbye),
        // `PREAUTH` says the connection is signed in already, and a connection signed in may not
        // be upgraded: what would follow is the whole conversation in the clear.
        Greeting::SignedIn | Greeting::Unknown => return Err(TransportError::NotUpgraded),
    }

    let command = [TAG, b" STARTTLS\r\n"].concat();
    stream
        .write_all(&command)
        .await
        .map_err(|_| TransportError::CutOff)?;
    stream.flush().await.map_err(|_| TransportError::CutOff)?;

    loop {
        match answer(&heard.line(&mut stream).await?) {
            Answer::Aside => {}
            Answer::Goodbye => return Err(TransportError::SaidGoodbye),
            // A server that agreed says nothing more until the handshake begins. Bytes already here
            // were sent in the clear by somebody, and read after the handshake they would pass for
            // the server's own encrypted words.
            Answer::Yes if heard.nothing_more() => return Ok(stream),
            Answer::Yes | Answer::No => return Err(TransportError::NotUpgraded),
        }
    }
}

/// What a greeting says about the connection.
#[derive(Debug, PartialEq, Eq)]
enum Greeting {
    /// `* OK`: ready for a command.
    Ready,
    /// `* BYE`: the server will not serve this connection.
    Goodbye,
    /// `* PREAUTH`: the server takes the connection as signed in already.
    SignedIn,
    /// Anything else: not an IMAP server's greeting.
    Unknown,
}

fn greeting(line: &[u8]) -> Greeting {
    match status(line, b"*") {
        Some(word) if word.eq_ignore_ascii_case(b"OK") => Greeting::Ready,
        Some(word) if word.eq_ignore_ascii_case(b"BYE") => Greeting::Goodbye,
        Some(word) if word.eq_ignore_ascii_case(b"PREAUTH") => Greeting::SignedIn,
        _ => Greeting::Unknown,
    }
}

/// What one line said after the command was sent.
#[derive(Debug, PartialEq, Eq)]
enum Answer {
    /// Something the server says in passing, its capabilities or a note, before it answers.
    Aside,
    /// `* BYE`: the server is closing the connection.
    Goodbye,
    /// The command's own answer, `OK`.
    Yes,
    /// Its answer, `NO` or `BAD`, or a line that answers no command this client sent.
    No,
}

fn answer(line: &[u8]) -> Answer {
    if let Some(word) = status(line, b"*") {
        return match word.eq_ignore_ascii_case(b"BYE") {
            true => Answer::Goodbye,
            false => Answer::Aside,
        };
    }
    match status(line, TAG) {
        Some(word) if word.eq_ignore_ascii_case(b"OK") => Answer::Yes,
        _ => Answer::No,
    }
}

/// The word after `first` and one space at the start of `line`, which is a response's status where
/// `first` is its tag or `*`, up to the next space or the end of the line.
fn status<'a>(line: &'a [u8], first: &[u8]) -> Option<&'a [u8]> {
    let rest = line.strip_prefix(first)?.strip_prefix(b" ")?;
    let word = rest.split(|byte| *byte == b' ').next()?;
    (!word.is_empty()).then_some(word)
}

/// What the server has said so far, read a line at a time.
#[derive(Default)]
struct Heard {
    /// What was read and is not a line handed out yet.
    unread: Vec<u8>,
    /// How much was read in all, held to [`MOST_SAID`].
    read: usize,
}

impl Heard {
    /// The next line, without its end, reading from `stream` only as far as it needs.
    async fn line<S>(&mut self, stream: &mut S) -> Result<Vec<u8>, TransportError>
    where
        S: AsyncRead + Unpin,
    {
        loop {
            if let Some(end) = self.unread.iter().position(|byte| *byte == b'\n') {
                let mut line: Vec<u8> = self.unread.drain(..=end).collect();
                line.pop();
                if line.last() == Some(&b'\r') {
                    line.pop();
                }
                return Ok(line);
            }

            let room = MOST_SAID - self.read;
            if room == 0 {
                return Err(TransportError::NotUpgraded);
            }
            let mut arrived = [0u8; 1024];
            let at_most = room.min(arrived.len());
            let count = stream
                .read(&mut arrived[..at_most])
                .await
                .map_err(|_| TransportError::CutOff)?;
            // The connection closed before the server said what it would do.
            if count == 0 {
                return Err(TransportError::CutOff);
            }
            self.read += count;
            self.unread.extend_from_slice(&arrived[..count]);
        }
    }

    /// Whether everything that arrived has been handed out as a line.
    fn nothing_more(&self) -> bool {
        self.unread.is_empty()
    }
}
