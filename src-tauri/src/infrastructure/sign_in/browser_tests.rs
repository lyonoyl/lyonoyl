//! The browser, played by a thread that reads the page it is shown and comes back as a browser
//! would.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::mpsc;
use std::sync::Arc;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use ring::digest::{digest, SHA256};
use secrecy::ExposeSecret;
use url::form_urlencoded;

use super::browser::SystemBrowser;
use crate::ports::sign_in::{Attempt, Browser, SignInError, StopSignIn};

/// The page, as a test's provider writes it: where to come back to, and the state to come back
/// with.
fn page_for(attempt: &Attempt) -> String {
    let query = form_urlencoded::Serializer::new(String::new())
        .append_pair("redirect_uri", &attempt.returns_to)
        .append_pair("state", &attempt.state)
        .append_pair("code_challenge", &attempt.challenge)
        .finish();

    format!("https://provider.example/auth?{query}")
}

/// What a page told the browser.
fn told(page: &str) -> (String, String, String) {
    let (_, query) = page.split_once('?').expect("a query");
    let field = |name: &str| {
        form_urlencoded::parse(query.as_bytes())
            .find(|(field, _)| field == name)
            .map(|(_, value)| value.into_owned())
            .expect("the field")
    };

    (
        field("redirect_uri"),
        field("state"),
        field("code_challenge"),
    )
}

/// One request, as a browser makes it, and what it was answered with.
fn come_back(returns_to: &str, query: &str) -> String {
    let at = returns_to
        .trim_start_matches("http://")
        .trim_end_matches('/');
    let mut stream = TcpStream::connect(at).expect("a connection");
    write!(stream, "GET /?{query} HTTP/1.1\r\nHost: {at}\r\n\r\n").expect("the request");
    let mut answer = String::new();
    let _ = stream.read_to_string(&mut answer);
    answer
}

/// A browser that, shown a page, comes back with whatever `answering` makes of what the page told
/// it, and hands what it was answered with to the test.
fn a_browser(
    answering: impl Fn(&str) -> Vec<String> + Send + Sync + 'static,
) -> (SystemBrowser, mpsc::Receiver<(String, Vec<String>)>) {
    let (shown, seen) = mpsc::channel();
    let answering = Arc::new(answering);

    let browser = SystemBrowser::opening_with(move |page| {
        let page = page.to_owned();
        let shown = shown.clone();
        let answering = Arc::clone(&answering);
        std::thread::spawn(move || {
            let (returns_to, _, _) = told(&page);
            let answers = answering(&page)
                .iter()
                .map(|query| come_back(&returns_to, query))
                .collect();
            let _ = shown.send((page, answers));
        });
        true
    });

    (browser, seen)
}

const WORDS: &str = "You can close this tab";

#[test]
fn the_browser_comes_back_with_a_code_for_this_sign_in_and_its_proof_is_its_own() {
    let (browser, seen) = a_browser(|page| {
        let (_, state, _) = told(page);
        vec![format!("state={state}&code=code-0&scope=email")]
    });

    let authorized = browser
        .authorize(&page_for, WORDS, &StopSignIn::default())
        .expect("the browser came back");
    let (page, answers) = seen.recv().expect("the page was shown");
    let (returns_to, _, challenge) = told(&page);

    assert_eq!(authorized.code.expose_secret(), "code-0");
    assert_eq!(authorized.returned_to, returns_to);
    assert!(returns_to.starts_with("http://127.0.0.1:"));
    // The page was given the hash of the verifier, and nothing else of it.
    assert_eq!(
        challenge,
        URL_SAFE_NO_PAD.encode(digest(
            &SHA256,
            authorized.verifier.expose_secret().as_bytes()
        ))
    );
    assert_eq!(authorized.verifier.expose_secret().len(), 43);
    assert!(!page.contains(authorized.verifier.expose_secret()));
    assert!(answers[0].contains(WORDS));
}

#[test]
fn an_answer_for_another_sign_in_is_not_taken_for_this_one() {
    let (browser, seen) = a_browser(|page| {
        let (_, state, _) = told(page);
        vec![
            "state=somebody-elses&code=code-1".to_owned(),
            "code=code-2".to_owned(),
            format!("state={state}&code=code-0"),
        ]
    });

    let authorized = browser
        .authorize(&page_for, WORDS, &StopSignIn::default())
        .expect("the browser came back");
    let (_, answers) = seen.recv().expect("the page was shown");

    assert_eq!(authorized.code.expose_secret(), "code-0");
    assert!(answers[0].starts_with("HTTP/1.1 404"));
    assert!(answers[1].starts_with("HTTP/1.1 404"));
}

#[test]
fn every_sign_in_makes_its_own_state_and_its_own_verifier() {
    let (browser, seen) = a_browser(|page| {
        let (_, state, _) = told(page);
        vec![format!("state={state}&code=code-0")]
    });

    let first = browser
        .authorize(&page_for, WORDS, &StopSignIn::default())
        .expect("the first");
    let (first_page, _) = seen.recv().expect("the first page");
    let second = browser
        .authorize(&page_for, WORDS, &StopSignIn::default())
        .expect("the second");
    let (second_page, _) = seen.recv().expect("the second page");

    assert_ne!(told(&first_page).1, told(&second_page).1);
    assert_ne!(
        first.verifier.expose_secret(),
        second.verifier.expose_secret()
    );
}

#[test]
fn a_person_who_said_no_on_the_page_is_a_no() {
    let (browser, _seen) = a_browser(|page| {
        let (_, state, _) = told(page);
        vec![format!("error=access_denied&state={state}")]
    });

    assert_eq!(
        browser
            .authorize(&page_for, WORDS, &StopSignIn::default())
            .map(|_| ()),
        Err(SignInError::NotGiven)
    );
}

#[test]
fn a_page_that_could_not_do_what_it_was_asked_is_not_a_no() {
    let (browser, _seen) = a_browser(|page| {
        let (_, state, _) = told(page);
        vec![format!("error=invalid_request&state={state}")]
    });

    assert_eq!(
        browser
            .authorize(&page_for, WORDS, &StopSignIn::default())
            .map(|_| ()),
        Err(SignInError::Protocol)
    );
}

#[test]
fn a_sign_in_somebody_stops_ends_without_waiting_for_the_browser() {
    let browser = SystemBrowser::opening_with(|_| true);
    let stop = StopSignIn::default();
    let stopping = stop.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(100));
        stopping.stop();
    });

    let started = std::time::Instant::now();
    let stopped = browser.authorize(&page_for, WORDS, &stop).map(|_| ());

    assert_eq!(stopped, Err(SignInError::Stopped));
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
}

#[test]
fn a_browser_that_cannot_be_opened_is_said_to_be_so() {
    let browser = SystemBrowser::opening_with(|_| false);

    assert_eq!(
        browser
            .authorize(&page_for, WORDS, &StopSignIn::default())
            .map(|_| ()),
        Err(SignInError::NoBrowser)
    );
}
