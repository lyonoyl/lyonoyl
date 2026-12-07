//! Signing in through Google, with a host on this machine standing in for Google and for Gmail.

use std::sync::mpsc::Receiver;

use super::*;
use crate::infrastructure::http::testing::{host_answering, nobody_there};
use crate::infrastructure::net::TransportPolicy;

const CLIENT: &str = "client-0";
const CLIENT_SECRET: &str = "client-secret-0";

/// What a person grants on Google's page: the mail, the one thing asked.
const THE_MAIL: &str = "https://mail.google.com/";

/// A grant holding something, and not the mail.
const NOT_THE_MAIL: &str = "https://www.googleapis.com/auth/userinfo.email";

/// Gmail saying whose mailbox the token opens.
const ZETAS_MAILBOX: &str =
    r#"{"emailAddress":"zeta@example.com","messagesTotal":0,"threadsTotal":0,"historyId":"0"}"#;

/// Gmail saying which addresses that mailbox sends as: one added to it first, then its own.
const ZETA_SENDS_AS: &str = r#"{"sendAs":[{"sendAsEmail":"kappa@example.net","displayName":"Kappa Vandel","isPrimary":false},{"sendAsEmail":"zeta@example.com","displayName":"Zeta Quorin","isPrimary":true,"isDefault":true}]}"#;

fn a_runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .expect("a runtime")
}

fn identity() -> GoogleClient {
    GoogleClient {
        id: CLIENT.to_owned(),
        secret: SecretString::from(CLIENT_SECRET.to_owned()),
    }
}

/// The service asking under `root`.
fn google_at(root: &str, runtime: &tokio::runtime::Runtime) -> GoogleSignIn {
    let road = Arc::new(TransportPolicy::new().expect("a policy"));

    GoogleSignIn::at(
        root,
        Arc::new(HttpClient::reaching_anywhere(road)),
        runtime.handle().clone(),
        identity(),
    )
}

/// One answer, whole.
fn answer(status: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
}

/// Google answering one request with `status` and `body`.
fn google_answering(status: &str, body: &str) -> (String, Receiver<String>) {
    host_answering(vec![answer(status, body)])
}

/// What the token endpoint answers an exchange with.
fn a_grant(scope: &str) -> String {
    format!(
        r#"{{"access_token":"access-0","expires_in":3599,"refresh_token":"refresh-0","scope":"{scope}","token_type":"Bearer"}}"#
    )
}

/// What the token endpoint answers a refresh with.
fn a_renewal(scope: &str) -> String {
    format!(
        r#"{{"access_token":"access-1","expires_in":3599,"scope":"{scope}","token_type":"Bearer"}}"#
    )
}

fn authorized() -> Authorized {
    Authorized {
        code: SecretString::from("code-0".to_owned()),
        verifier: SecretString::from("verifier-0".to_owned()),
        returned_to: "http://127.0.0.1:49152/".to_owned(),
    }
}

/// An exchange answered by the token endpoint alone, and what became of it.
fn exchanged_with(status: &str, body: &str) -> Result<Grant, SignInError> {
    let runtime = a_runtime();
    let (root, _asked) = google_answering(status, body);

    google_at(&root, &runtime).exchange(&authorized())
}

/// An exchange answered by the token endpoint, then by Gmail's profile, then by the addresses the
/// mailbox sends as, in turn; what became of it, and every request made.
fn exchanged_through(answers: [(&str, &str); 3]) -> (Result<Grant, SignInError>, Receiver<String>) {
    let runtime = a_runtime();
    let (root, asked) = host_answering(
        answers
            .iter()
            .map(|(status, body)| answer(status, body))
            .collect(),
    );

    (google_at(&root, &runtime).exchange(&authorized()), asked)
}

/// A request's form, field by field.
fn the_form(request: &str) -> Vec<(String, String)> {
    let (_head, body) = request.split_once("\r\n\r\n").expect("a head and a body");

    url::form_urlencoded::parse(body.as_bytes())
        .into_owned()
        .collect()
}

fn field<'a>(form: &'a [(String, String)], name: &str) -> Option<&'a str> {
    form.iter()
        .find(|(named, _)| named == name)
        .map(|(_, value)| value.as_str())
}

#[test]
fn what_the_browser_brought_back_is_exchanged_for_the_mailbox_and_its_tokens() {
    let (grant, asked) = exchanged_through([
        ("200 OK", &a_grant(THE_MAIL)),
        ("200 OK", ZETAS_MAILBOX),
        ("200 OK", ZETA_SENDS_AS),
    ]);
    let grant = grant.expect("Google granted");
    let request = asked.recv().expect("Google was asked");
    let profile = asked.recv().expect("Gmail was asked whose mailbox it is");
    let sending_as = asked.recv().expect("Gmail was asked what it signs with");
    let form = the_form(&request);

    assert_eq!(grant.email, "zeta@example.com");
    // The name of the mailbox's own address, not of one added to it.
    assert_eq!(grant.name, "Zeta Quorin");
    assert_eq!(grant.refresh_token.expose_secret(), "refresh-0");
    assert_eq!(grant.access_token.expose_secret(), "access-0");
    assert_eq!(grant.lasts, Duration::from_secs(3599));

    assert!(request.starts_with("POST /token HTTP/1.1\r\n"), "{request}");
    assert_eq!(field(&form, "grant_type"), Some("authorization_code"));
    assert_eq!(field(&form, "client_id"), Some(CLIENT));
    assert_eq!(field(&form, "client_secret"), Some(CLIENT_SECRET));
    assert_eq!(field(&form, "code"), Some("code-0"));
    assert_eq!(field(&form, "code_verifier"), Some("verifier-0"));
    // Named again exactly as the page was told it, or Google refuses the exchange.
    assert_eq!(
        field(&form, "redirect_uri"),
        Some("http://127.0.0.1:49152/")
    );

    // Gmail is asked with the token just granted, and with nothing else.
    for (asked_for, request) in [("/profile", &profile), ("/sendAs", &sending_as)] {
        assert!(
            request.starts_with(&format!("GET {asked_for} HTTP/1.1\r\n")),
            "{request}"
        );
        assert!(
            request.contains("\r\nAuthorization: Bearer access-0\r\n"),
            "{request}"
        );
    }
}

#[test]
fn a_sign_in_granted_without_the_mail_is_a_no() {
    // A sign-in that can read nothing would add an account that never syncs, and Gmail is not
    // asked whose mailbox it is.
    for scope in [NOT_THE_MAIL, ""] {
        let (outcome, asked) = exchanged_through([
            ("200 OK", &a_grant(scope)),
            ("200 OK", ZETAS_MAILBOX),
            ("200 OK", ZETA_SENDS_AS),
        ]);

        assert_eq!(outcome.map(|_| ()), Err(SignInError::NotGiven), "{scope:?}");
        asked.recv().expect("Google was asked");
        assert!(
            asked.recv_timeout(Duration::from_millis(300)).is_err(),
            "Gmail was asked after {scope:?}"
        );
    }
}

#[test]
fn a_mailbox_gmail_will_not_name_is_not_added() {
    for (profile, refused, why) in [
        (
            (
                "403 Forbidden",
                r#"{"error":{"code":403,"status":"PERMISSION_DENIED"}}"#,
            ),
            SignInError::Protocol,
            "a project with Gmail's API turned off",
        ),
        (
            ("401 Unauthorized", "{}"),
            SignInError::Protocol,
            "a token Gmail would not take",
        ),
        (
            ("200 OK", r#"{"messagesTotal":0}"#),
            SignInError::Protocol,
            "no address",
        ),
        (
            ("200 OK", r#"{"emailAddress":" "}"#),
            SignInError::Protocol,
            "a blank address",
        ),
        (
            ("200 OK", "not a document"),
            SignInError::Protocol,
            "no document",
        ),
        (
            ("503 Service Unavailable", "{}"),
            SignInError::Offline,
            "Gmail busy for a moment",
        ),
    ] {
        let (outcome, _asked) = exchanged_through([
            ("200 OK", &a_grant(THE_MAIL)),
            profile,
            ("200 OK", ZETA_SENDS_AS),
        ]);

        assert_eq!(outcome.map(|_| ()), Err(refused), "{why}");
    }
}

#[test]
fn a_mailbox_that_will_not_say_its_name_is_added_without_one() {
    let no_own_address = r#"{"sendAs":[{"sendAsEmail":"kappa@example.net","displayName":"Kappa Vandel","isPrimary":false}]}"#;
    let a_blank_name =
        r#"{"sendAs":[{"sendAsEmail":"zeta@example.com","displayName":"  ","isPrimary":true}]}"#;

    for (sending_as, why) in [
        (("403 Forbidden", "{}"), "a refusal"),
        (("200 OK", no_own_address), "no address of its own"),
        (("200 OK", a_blank_name), "a blank name"),
        (("200 OK", "{}"), "no addresses at all"),
        (("200 OK", "not a document"), "no document"),
    ] {
        let (outcome, _asked) = exchanged_through([
            ("200 OK", &a_grant(THE_MAIL)),
            ("200 OK", ZETAS_MAILBOX),
            sending_as,
        ]);
        let grant = outcome.unwrap_or_else(|failed| panic!("{why}: {failed:?}"));

        assert_eq!(grant.email, "zeta@example.com", "{why}");
        assert_eq!(grant.name, "", "{why}");
    }
}

#[test]
fn a_code_google_no_longer_accepts_is_a_refusal() {
    assert_eq!(
        exchanged_with(
            "400 Bad Request",
            r#"{"error":"invalid_grant","error_description":"Bad Request"}"#
        )
        .map(|_| ()),
        Err(SignInError::Refused)
    );
}

#[test]
fn google_busy_or_out_of_reach_is_offline_and_never_a_refusal() {
    // A refusal tells a person to sign in again, which would be the wrong thing to ask of
    // somebody whose network dropped.
    assert_eq!(
        exchanged_with("503 Service Unavailable", "{}").map(|_| ()),
        Err(SignInError::Offline)
    );
    assert_eq!(
        exchanged_with("429 Too Many Requests", "{}").map(|_| ()),
        Err(SignInError::Offline)
    );

    let runtime = a_runtime();
    assert_eq!(
        google_at(&nobody_there(), &runtime)
            .exchange(&authorized())
            .map(|_| ()),
        Err(SignInError::Offline)
    );
}

#[test]
fn an_answer_this_build_cannot_use_is_said_to_be_one() {
    assert_eq!(
        exchanged_with("200 OK", "not a document").map(|_| ()),
        Err(SignInError::Protocol)
    );
    assert_eq!(
        exchanged_with("400 Bad Request", r#"{"error":"invalid_client"}"#).map(|_| ()),
        Err(SignInError::Protocol)
    );
    // A grant with no refresh token is an account that stops working within the hour.
    let without_a_refresh_token = a_grant(THE_MAIL).replace(r#""refresh_token":"refresh-0","#, "");
    assert_eq!(
        exchanged_with("200 OK", &without_a_refresh_token).map(|_| ()),
        Err(SignInError::Protocol)
    );
}

#[test]
fn an_access_token_is_renewed_with_the_refresh_token_alone() {
    let runtime = a_runtime();
    let (root, asked) = google_answering("200 OK", &a_renewal(THE_MAIL));

    let renewed = google_at(&root, &runtime)
        .refresh(&SecretString::from("refresh-0".to_owned()))
        .expect("Google renewed it");
    let form = the_form(&asked.recv().expect("Google was asked"));

    assert_eq!(renewed.token.expose_secret(), "access-1");
    assert_eq!(renewed.lasts, Duration::from_secs(3599));
    assert_eq!(field(&form, "grant_type"), Some("refresh_token"));
    assert_eq!(field(&form, "refresh_token"), Some("refresh-0"));
    assert_eq!(field(&form, "client_id"), Some(CLIENT));
    assert_eq!(field(&form, "client_secret"), Some(CLIENT_SECRET));
    assert_eq!(field(&form, "code"), None);
}

#[test]
fn a_grant_taken_back_or_stripped_of_the_mail_renews_into_nothing() {
    let runtime = a_runtime();
    let refresh_token = SecretString::from("refresh-0".to_owned());

    let (root, _a) = google_answering("400 Bad Request", r#"{"error":"invalid_grant"}"#);
    assert_eq!(
        google_at(&root, &runtime)
            .refresh(&refresh_token)
            .map(|_| ()),
        Err(SignInError::Refused)
    );

    let (root, _b) = google_answering("200 OK", &a_renewal(NOT_THE_MAIL));
    assert_eq!(
        google_at(&root, &runtime)
            .refresh(&refresh_token)
            .map(|_| ()),
        Err(SignInError::NotGiven)
    );
}

#[test]
fn taking_a_grant_back_sends_its_token_and_a_token_already_gone_is_gone() {
    let runtime = a_runtime();
    let token = SecretString::from("refresh-0".to_owned());

    let (root, asked) = google_answering("200 OK", "{}");
    assert_eq!(google_at(&root, &runtime).revoke(&token), Ok(()));
    let request = asked.recv().expect("Google was asked");
    assert!(
        request.starts_with("POST /revoke HTTP/1.1\r\n"),
        "{request}"
    );
    assert_eq!(
        the_form(&request),
        [("token".to_owned(), "refresh-0".to_owned())]
    );

    let (root, _b) = google_answering("400 Bad Request", r#"{"error":"invalid_token"}"#);
    assert_eq!(google_at(&root, &runtime).revoke(&token), Ok(()));

    let (root, _c) = google_answering("503 Service Unavailable", "{}");
    assert_eq!(
        google_at(&root, &runtime).revoke(&token),
        Err(SignInError::Offline)
    );
}

#[test]
fn the_page_asks_for_the_mail_and_a_refresh_token_for_this_attempt_alone() {
    let runtime = a_runtime();
    let google = google_at(&nobody_there(), &runtime);
    let attempt = Attempt {
        returns_to: "http://127.0.0.1:49152/".to_owned(),
        state: "state-0".to_owned(),
        challenge: "challenge-0".to_owned(),
    };

    let page = google.page(&attempt, None);
    let (address, query) = page.split_once('?').expect("a query");
    let asked: Vec<(String, String)> = url::form_urlencoded::parse(query.as_bytes())
        .into_owned()
        .collect();

    assert_eq!(address, "https://accounts.google.com/o/oauth2/v2/auth");
    assert_eq!(field(&asked, "client_id"), Some(CLIENT));
    assert_eq!(
        field(&asked, "redirect_uri"),
        Some("http://127.0.0.1:49152/")
    );
    assert_eq!(field(&asked, "response_type"), Some("code"));
    assert_eq!(field(&asked, "state"), Some("state-0"));
    assert_eq!(field(&asked, "code_challenge"), Some("challenge-0"));
    assert_eq!(field(&asked, "code_challenge_method"), Some("S256"));
    assert_eq!(field(&asked, "access_type"), Some("offline"));
    assert_eq!(field(&asked, "prompt"), Some("consent"));
    // The mail alone: beside anything else it would be a box of its own on Google's page, which
    // a person can leave empty and still continue.
    assert_eq!(field(&asked, "scope"), Some("https://mail.google.com/"));
    assert_eq!(field(&asked, "login_hint"), None);
    // The page is opened in a browser, which keeps it in its history.
    assert!(!page.contains(CLIENT_SECRET));

    let again = google.page(&attempt, Some("zeta@example.com"));
    let (_, query) = again.split_once('?').expect("a query");
    let asked: Vec<(String, String)> = url::form_urlencoded::parse(query.as_bytes())
        .into_owned()
        .collect();
    assert_eq!(field(&asked, "login_hint"), Some("zeta@example.com"));
}

#[test]
fn the_service_every_build_makes_asks_google_itself() {
    // Written out here rather than built the way the code builds it.
    let runtime = a_runtime();
    let road = Arc::new(TransportPolicy::new().expect("a policy"));
    let google = GoogleSignIn::new(
        Arc::new(HttpClient::new(road)),
        runtime.handle().clone(),
        identity(),
    );

    assert_eq!(google.token_at, "https://oauth2.googleapis.com/token");
    assert_eq!(google.revocation_at, "https://oauth2.googleapis.com/revoke");
    assert_eq!(
        google.profile_at,
        "https://gmail.googleapis.com/gmail/v1/users/me/profile"
    );
    assert_eq!(
        google.sending_as_at,
        "https://gmail.googleapis.com/gmail/v1/users/me/settings/sendAs"
    );
    assert_eq!(google.signs_in(), SignIn::Google);
}

#[test]
fn gmail_is_read_and_sent_over_encryption_from_the_first_byte() {
    let runtime = a_runtime();
    let servers = google_at(&nobody_there(), &runtime).servers();

    assert_eq!(
        (
            servers.imap_host.as_str(),
            servers.imap_port,
            servers.imap_encryption
        ),
        ("imap.gmail.com", 993, Encryption::Tls)
    );
    let smtp = servers.smtp.expect("Gmail sends");
    assert_eq!(
        (smtp.host.as_str(), smtp.port, smtp.encryption),
        ("smtp.gmail.com", 465, Encryption::Tls)
    );
}

#[test]
fn neither_a_grant_nor_the_client_says_what_it_holds() {
    let (grant, _asked) = exchanged_through([
        ("200 OK", &a_grant(THE_MAIL)),
        ("200 OK", ZETAS_MAILBOX),
        ("200 OK", ZETA_SENDS_AS),
    ]);
    let grant = grant.expect("Google granted");
    let shown = format!("{grant:?} {:?}", identity());

    for secret in [
        "access-0",
        "refresh-0",
        "zeta@example.com",
        "Zeta",
        CLIENT_SECRET,
    ] {
        assert!(!shown.contains(secret), "{secret} is shown: {shown}");
    }
}
