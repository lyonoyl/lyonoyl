//! Asking an IMAP server to upgrade a connection: what it is asked, what each answer leads to, and
//! that the handshake, and nothing else, follows its yes.

use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_test::io::Builder;

use super::starttls::{ready_for_tls, MOST_SAID};
use super::{Encryption, Endpoint, TransportError, TransportPolicy, CONNECT_TIMEOUT};

/// What a server that upgrades says first, what it is asked, and its yes.
const GREETING: &[u8] = b"* OK [CAPABILITY IMAP4rev1 STARTTLS LOGINDISABLED] Dovecot ready.\r\n";
const ASKED: &[u8] = b"T1 STARTTLS\r\n";
const AGREED: &[u8] = b"T1 OK Begin TLS negotiation now.\r\n";

/// Far longer than the exchange may take, so what ends a wait is the exchange's own bound.
const FOR_EVER: Duration = Duration::from_secs(600);

/// How the exchange over `script` ended, without the stream it hands back.
async fn exchanged(mut script: Builder) -> Result<(), TransportError> {
    ready_for_tls(script.build()).await.map(|_| ())
}

#[tokio::test]
async fn a_server_that_agrees_is_asked_once_and_nothing_else() {
    let mut script = Builder::new();
    script.read(GREETING).write(ASKED).read(AGREED);

    assert_eq!(exchanged(script).await, Ok(()));
}

#[tokio::test]
async fn what_a_server_says_in_passing_before_its_yes_is_passed_over() {
    let mut script = Builder::new();
    script
        .read(GREETING)
        .write(ASKED)
        .read(b"* CAPABILITY IMAP4rev1 STARTTLS LOGINDISABLED\r\n")
        .read(AGREED);

    assert_eq!(exchanged(script).await, Ok(()));
}

#[tokio::test]
async fn a_status_is_read_in_any_case_and_a_line_may_end_without_its_return() {
    let mut script = Builder::new();
    script
        .read(b"* ok ready\n")
        .write(ASKED)
        .read(b"T1 Ok go ahead\n");

    assert_eq!(exchanged(script).await, Ok(()));
}

#[tokio::test]
async fn a_greeting_that_arrives_in_pieces_is_read_whole() {
    let mut script = Builder::new();
    script
        .read(b"* O")
        .read(b"K ready")
        .read(b"\r\n")
        .write(ASKED)
        .read(b"T1 OK")
        .read(b"\r\n");

    assert_eq!(exchanged(script).await, Ok(()));
}

#[tokio::test]
async fn a_server_that_will_not_upgrade_is_left_before_anything_else_is_said() {
    // Its own refusals, and lines that answer nothing this client asked. Each script ends where
    // the server's line does, so a word written after it fails the test as a write nobody expected.
    for refusal in [
        &b"T1 BAD TLS support isn't enabled.\r\n"[..],
        b"T1 NO [PRIVACYREQUIRED] Not here\r\n",
        b"T1 BAD Unknown command\r\n",
        b"+ go ahead\r\n",
        b"T2 OK Begin TLS negotiation now.\r\n",
        b"T1OK\r\n",
        b"\r\n",
    ] {
        let mut script = Builder::new();
        script.read(GREETING).write(ASKED).read(refusal);

        assert_eq!(
            exchanged(script).await,
            Err(TransportError::NotUpgraded),
            "{}",
            String::from_utf8_lossy(refusal)
        );
    }
}

#[tokio::test]
async fn a_connection_the_server_takes_as_signed_in_already_is_asked_nothing() {
    // `PREAUTH` may not be upgraded, and what would follow it is the whole conversation in the
    // clear: the sign-in, and the mail.
    let mut script = Builder::new();
    script.read(b"* PREAUTH IMAP4rev1 server logged in as somebody\r\n");

    assert_eq!(exchanged(script).await, Err(TransportError::NotUpgraded));
}

#[tokio::test]
async fn a_server_that_says_goodbye_is_left_with_its_goodbye() {
    let mut at_the_greeting = Builder::new();
    at_the_greeting.read(b"* BYE Too many simultaneous connections\r\n");
    assert_eq!(
        exchanged(at_the_greeting).await,
        Err(TransportError::SaidGoodbye)
    );

    let mut asked = Builder::new();
    asked
        .read(GREETING)
        .write(ASKED)
        .read(b"* BYE Server shutting down\r\n");
    assert_eq!(exchanged(asked).await, Err(TransportError::SaidGoodbye));
}

#[tokio::test]
async fn what_is_not_an_imap_greeting_is_asked_nothing() {
    for greeting in [
        &b"220 smtp.example.com ESMTP ready\r\n"[..],
        b"HTTP/1.1 400 Bad Request\r\n",
        b"* NO go away\r\n",
        b"*OK ready\r\n",
        b"\r\n",
    ] {
        let mut script = Builder::new();
        script.read(greeting);

        assert_eq!(
            exchanged(script).await,
            Err(TransportError::NotUpgraded),
            "{}",
            String::from_utf8_lossy(greeting)
        );
    }
}

#[tokio::test]
async fn anything_that_arrives_with_the_yes_is_refused_rather_than_read_after_the_handshake() {
    // A server that agreed says nothing more until the handshake begins, so what follows its yes
    // was written by somebody on the way, and read after the handshake it would pass for the
    // server's own encrypted words.
    for after in [
        &b"* OK [CAPABILITY IMAP4rev1 AUTH=PLAIN] ready\r\n"[..],
        b"A",
    ] {
        let mut script = Builder::new();
        script
            .read(GREETING)
            .write(ASKED)
            .read(&[AGREED, after].concat());

        assert_eq!(
            exchanged(script).await,
            Err(TransportError::NotUpgraded),
            "{}",
            String::from_utf8_lossy(after)
        );
    }
}

#[tokio::test]
async fn a_server_that_goes_on_past_the_bound_is_refused_with_no_more_read() {
    // One line that never ends, and many that do: the bound is on everything said before the
    // handshake. Each script holds exactly the bound, so a read past it fails the test as the
    // server's silence, `CutOff`, rather than the refusal.
    let mut one_line = Builder::new();
    one_line.read(&vec![b'*'; MOST_SAID]);
    assert_eq!(exchanged(one_line).await, Err(TransportError::NotUpgraded));

    let asides = b"* OK still here\r\n"
        .iter()
        .copied()
        .cycle()
        .take(MOST_SAID - GREETING.len())
        .collect::<Vec<u8>>();
    let mut many_lines = Builder::new();
    many_lines.read(GREETING).write(ASKED).read(&asides);
    assert_eq!(
        exchanged(many_lines).await,
        Err(TransportError::NotUpgraded)
    );
}

#[tokio::test]
async fn a_connection_that_closes_before_the_server_answers_was_cut_off() {
    let before_the_greeting = Builder::new();
    assert_eq!(
        exchanged(before_the_greeting).await,
        Err(TransportError::CutOff)
    );

    let mut before_the_answer = Builder::new();
    before_the_answer.read(GREETING).write(ASKED);
    assert_eq!(
        exchanged(before_the_answer).await,
        Err(TransportError::CutOff)
    );
}

#[tokio::test(start_paused = true)]
async fn a_server_that_says_nothing_is_given_up_on() {
    let mut silent = Builder::new();
    silent.wait(FOR_EVER);
    assert_eq!(exchanged(silent).await, Err(TransportError::Timeout));

    let mut silent_once_asked = Builder::new();
    silent_once_asked.read(GREETING).write(ASKED).wait(FOR_EVER);
    assert_eq!(
        exchanged(silent_once_asked).await,
        Err(TransportError::Timeout)
    );
}

#[tokio::test(start_paused = true)]
async fn a_server_that_says_a_little_at_a_time_is_given_up_on_all_the_same() {
    // Never silent for long, and the exchange ends all the same: it is bounded as a whole.
    let pause = CONNECT_TIMEOUT / 4;
    let mut dribbling = Builder::new();
    dribbling
        .read(b"*")
        .wait(pause)
        .read(b" ")
        .wait(pause)
        .read(b"O")
        .wait(pause)
        .read(b"K")
        .wait(FOR_EVER);

    let began = tokio::time::Instant::now();
    assert_eq!(exchanged(dribbling).await, Err(TransportError::Timeout));
    assert!(
        began.elapsed() <= CONNECT_TIMEOUT,
        "waited {:?}: the bound is counted from the last byte rather than from the start",
        began.elapsed()
    );
}

/// A server on this machine that greets, takes one command and answers it with `answer`, then hears
/// what the client says after that, and closes the connection. It hands back the command and what
/// followed.
async fn a_server_answering(
    answer: &'static [u8],
) -> (u16, tokio::task::JoinHandle<(Vec<u8>, Vec<u8>)>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a port");
    let port = listener.local_addr().expect("an address").port();

    let serving = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("a connection");
        stream.write_all(GREETING).await.expect("the greeting");

        let mut asked = vec![0u8; ASKED.len()];
        stream.read_exact(&mut asked).await.expect("the command");
        stream.write_all(answer).await.expect("the answer");

        let after = heard_after(&mut stream).await;
        (asked, after)
    });

    (port, serving)
}

/// What the client says after the answer: its first record, where it begins a handshake, and
/// otherwise everything until it closes the connection, given up on after a few seconds either way.
async fn heard_after(stream: &mut tokio::net::TcpStream) -> Vec<u8> {
    let mut heard = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(5), async {
        let mut arrived = [0u8; 1024];
        while !holds_a_whole_record(&heard) {
            match stream.read(&mut arrived).await {
                Ok(0) | Err(_) => break,
                Ok(count) => heard.extend_from_slice(&arrived[..count]),
            }
        }
    })
    .await;
    heard
}

/// Whether `heard` begins with a whole TLS handshake record: its type, its version, its length,
/// and that many bytes.
fn holds_a_whole_record(heard: &[u8]) -> bool {
    match heard {
        [22, 3, _, high, low, rest @ ..] => {
            rest.len() >= usize::from(u16::from_be_bytes([*high, *low]))
        }
        _ => false,
    }
}

fn on_this_machine(port: u16) -> Endpoint {
    Endpoint {
        host: "localhost".to_owned(),
        port,
        encryption: Encryption::StartTls,
    }
}

#[tokio::test]
async fn a_handshake_for_the_host_follows_the_yes_and_nothing_else_crosses_in_the_clear() {
    // What the server hears in the clear is the command alone, and then the first record of a
    // handshake: a ClientHello, naming the host whose certificate it will be checked against. A
    // server that closes there leaves the connection unsecured, and no stream is handed over.
    const RECORD_HEADER: usize = 5;
    let (port, serving) = a_server_answering(AGREED).await;

    let opened = TransportPolicy::new()
        .expect("policy builds")
        .connect(&on_this_machine(port))
        .await;
    let (asked, after) = serving.await.expect("the server ran");

    assert_eq!(asked, ASKED);
    assert!(
        after.len() > RECORD_HEADER,
        "nothing followed the yes: {after:?}"
    );
    assert_eq!(
        (after[0], after[1], after[RECORD_HEADER]),
        (22, 3, 1),
        "what followed the yes is not the first record of a handshake, a ClientHello"
    );
    assert!(
        after
            .windows(b"localhost".len())
            .any(|at| at == b"localhost"),
        "the handshake does not name the host the account names"
    );
    assert_eq!(opened.err(), Some(TransportError::CutOff));
}

#[tokio::test]
async fn a_server_that_will_not_upgrade_hears_nothing_after_the_command() {
    let (port, serving) = a_server_answering(b"T1 BAD TLS support isn't enabled.\r\n").await;

    let opened = TransportPolicy::new()
        .expect("policy builds")
        .connect(&on_this_machine(port))
        .await;
    let (asked, after) = serving.await.expect("the server ran");

    assert_eq!(asked, ASKED);
    assert!(
        after.is_empty(),
        "the client went on after the refusal: {}",
        String::from_utf8_lossy(&after)
    );
    assert_eq!(opened.err(), Some(TransportError::NotUpgraded));
}
