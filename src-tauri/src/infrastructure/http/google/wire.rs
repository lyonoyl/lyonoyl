//! Where Google's sign-in answers, and what it writes.
//!
//! OAuth 2.0 for an application installed on a computer, as Google runs it: the page a person signs
//! in on, the endpoint that exchanges what their browser brings back for tokens and renews them,
//! the one that takes a grant back, and Gmail's own answers to whose mailbox a token opens and what
//! name it signs with. What is sent is written here field by field, and what comes back is read
//! here into the shapes Google writes it in; what may be made of either is the service's decision.

use secrecy::zeroize::Zeroize;
use serde::Deserialize;
use url::form_urlencoded::Serializer;

use crate::infrastructure::http::Form;

/// The page a person signs in on.
pub(super) const AUTHORIZATION: &str = "https://accounts.google.com/o/oauth2/v2/auth";

/// Where what the browser brings back is exchanged for tokens, and a refresh token for an access
/// token.
pub(super) const TOKEN: &str = "https://oauth2.googleapis.com/token";

/// Where a grant is taken back.
pub(super) const REVOCATION: &str = "https://oauth2.googleapis.com/revoke";

/// The scope Gmail's servers take a token for, as a grant names it.
pub(super) const MAIL: &str = "https://mail.google.com/";

/// What is asked for: the mail, over IMAP and SMTP, and nothing else. Asked alone it is the whole
/// question on Google's page, granted or refused whole; asked beside who the person is, it becomes a
/// box of its own, and Continue without it grants a sign-in that can read nothing.
pub(super) const SCOPES: &str = MAIL;

/// Where Gmail says whose mailbox a token opens.
pub(super) const PROFILE: &str = "https://gmail.googleapis.com/gmail/v1/users/me/profile";

/// Where Gmail lists the addresses a mailbox sends as, each with the name it signs with.
pub(super) const SENDING_AS: &str =
    "https://gmail.googleapis.com/gmail/v1/users/me/settings/sendAs";

/// What every answer is asked for as.
pub(super) const ACCEPTING: &str = "application/json";

/// Where Gmail's mail is read: IMAP, over TLS from the first byte.
pub(super) const IMAP: (&str, u16) = ("imap.gmail.com", 993);

/// Where Gmail takes mail to send: SMTP, over TLS from the first byte.
pub(super) const SMTP: (&str, u16) = ("smtp.gmail.com", 465);

/// What the page a person signs in on is told.
pub(super) struct PageRequest<'a> {
    pub client_id: &'a str,
    pub redirect_uri: &'a str,
    pub state: &'a str,
    pub code_challenge: &'a str,
    /// The address an account already here is signed in as, so Google offers that one first.
    pub login_hint: Option<&'a str>,
}

impl PageRequest<'_> {
    /// The page's address, with everything it is told in its query.
    ///
    /// `access_type=offline` is what makes the answer carry a refresh token, and `prompt=consent`
    /// is what makes Google issue a new one when somebody signs in again: without it, a person
    /// who signed in once before is handed an access token alone, and their account stops working
    /// an hour later.
    pub(super) fn address(&self) -> String {
        let mut query = Serializer::new(String::new());
        query
            .append_pair("client_id", self.client_id)
            .append_pair("redirect_uri", self.redirect_uri)
            .append_pair("response_type", "code")
            .append_pair("scope", SCOPES)
            .append_pair("code_challenge", self.code_challenge)
            .append_pair("code_challenge_method", "S256")
            .append_pair("state", self.state)
            .append_pair("access_type", "offline")
            .append_pair("prompt", "consent");
        if let Some(hint) = self.login_hint {
            query.append_pair("login_hint", hint);
        }

        format!("{AUTHORIZATION}?{}", query.finish())
    }
}

/// What the token endpoint is sent, in each of the two ways it is asked.
pub(super) enum TokenRequest<'a> {
    /// What the browser brought back, and the secret that proves this application asked for it.
    Code {
        client_id: &'a str,
        client_secret: &'a str,
        code: &'a str,
        code_verifier: &'a str,
        redirect_uri: &'a str,
    },
    /// A refresh token, for a new access token.
    Refresh {
        client_id: &'a str,
        client_secret: &'a str,
        refresh_token: &'a str,
    },
}

impl TokenRequest<'_> {
    pub(super) fn form(&self) -> Form {
        match self {
            Self::Code {
                client_id,
                client_secret,
                code,
                code_verifier,
                redirect_uri,
            } => Form::of(&[
                ("grant_type", "authorization_code"),
                ("client_id", client_id),
                ("client_secret", client_secret),
                ("code", code),
                ("code_verifier", code_verifier),
                ("redirect_uri", redirect_uri),
            ]),
            Self::Refresh {
                client_id,
                client_secret,
                refresh_token,
            } => Form::of(&[
                ("grant_type", "refresh_token"),
                ("client_id", client_id),
                ("client_secret", client_secret),
                ("refresh_token", refresh_token),
            ]),
        }
    }
}

/// What the revocation endpoint is sent: the token whose grant is taken back.
pub(super) struct Revocation<'a> {
    pub token: &'a str,
}

impl Revocation<'_> {
    pub(super) fn form(&self) -> Form {
        Form::of(&[("token", self.token)])
    }
}

/// What the token endpoint answers when it grants.
///
/// No `Debug`, so it cannot be written anywhere by accident, and wiped when it is let go of.
#[derive(Deserialize)]
pub(super) struct TokenAnswer {
    pub access_token: String,
    /// How many seconds the access token lasts from now.
    pub expires_in: u64,
    /// Only in an exchange, and only when Google issued one.
    #[serde(default)]
    pub refresh_token: Option<String>,
    /// The scopes granted, separated by spaces: a person may grant fewer than were asked for.
    #[serde(default)]
    pub scope: String,
}

impl TokenAnswer {
    /// The answer, or nothing when it is not one.
    pub(super) fn read(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice(bytes).ok()
    }

    /// Whether the mail was among what was granted.
    pub(super) fn grants_mail(&self) -> bool {
        self.scope.split(' ').any(|scope| scope == MAIL)
    }
}

impl Drop for TokenAnswer {
    fn drop(&mut self) {
        self.access_token.zeroize();
        self.refresh_token.zeroize();
    }
}

/// What the token endpoint and the revocation endpoint answer when they refuse.
#[derive(Debug, Deserialize)]
pub(super) struct Refusal {
    /// Which refusal: `invalid_grant` is a grant Google no longer accepts, `invalid_token` a token
    /// it does not know.
    pub error: String,
}

impl Refusal {
    pub(super) fn read(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice(bytes).ok()
    }
}

/// What Gmail says of the mailbox a token opens. No `Debug`: it holds somebody's address.
#[derive(Deserialize)]
pub(super) struct Profile {
    /// The mailbox's own address.
    #[serde(rename = "emailAddress", default)]
    pub email_address: String,
}

impl Profile {
    pub(super) fn read(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice(bytes).ok()
    }
}

/// The addresses a mailbox sends as. No `Debug`: they are somebody's addresses and names.
#[derive(Deserialize)]
pub(super) struct SendingAs {
    #[serde(rename = "sendAs", default)]
    addresses: Vec<SendAs>,
}

/// One of them, and the name mail from it is signed with.
#[derive(Deserialize)]
struct SendAs {
    #[serde(rename = "displayName", default)]
    display_name: String,
    /// Whether it is the mailbox's own address rather than one added to it.
    #[serde(rename = "isPrimary", default)]
    is_primary: bool,
}

impl SendingAs {
    pub(super) fn read(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice(bytes).ok()
    }

    /// The name the mailbox's own address signs with, when it has one.
    pub(super) fn own_name(&self) -> Option<&str> {
        self.addresses
            .iter()
            .find(|address| address.is_primary)
            .map(|address| address.display_name.trim())
            .filter(|name| !name.is_empty())
    }
}
