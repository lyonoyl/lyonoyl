//! The person's browser, asked to show a provider's sign-in page and waited for until it comes
//! back.
//!
//! Each sign-in makes two values of its own before anything is shown. One, the state, has to come
//! back with the answer, so an answer meant for another sign-in, or made up by another program on
//! this machine, is not taken for this one's. The other, the verifier, never leaves this
//! application until the exchange: the page is given only its hash, so a code that somebody else
//! catches on its way back is worth nothing without it (PKCE, RFC 7636).

use std::time::Duration;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use ring::digest::{digest, SHA256};
use ring::rand::{SecureRandom, SystemRandom};
use secrecy::zeroize::Zeroizing;
use secrecy::SecretString;
use url::form_urlencoded;

use crate::infrastructure::http::answering_the_browser::{Listening, NoAnswer};
use crate::infrastructure::journal::journal;
use crate::ports::journal::{Journal, Note, Value, Word};
use crate::ports::sign_in::{Attempt, Authorized, Browser, SignInError, StopSignIn};

/// How long a sign-in is waited for: enough to type a password, find the phone a second step
/// asks for, and come back. A person who gives up sooner stops it.
const LONGEST_WAIT: Duration = Duration::from_secs(15 * 60);

/// The browser this machine opens a web address in.
pub struct SystemBrowser {
    /// Shows a page, answering whether it could.
    opening: Box<dyn Fn(&str) -> bool + Send + Sync>,
}

impl SystemBrowser {
    /// The browser the person chose for their web addresses.
    pub fn the_persons() -> Self {
        Self {
            opening: Box::new(|page| tauri_plugin_opener::open_url(page, None::<&str>).is_ok()),
        }
    }

    /// A browser that is something else, so a test can be the browser.
    #[cfg(test)]
    pub(super) fn opening_with(opening: impl Fn(&str) -> bool + Send + Sync + 'static) -> Self {
        Self {
            opening: Box::new(opening),
        }
    }
}

/// What one sign-in makes for itself before anything is shown.
struct Proof {
    /// Has to come back with the answer.
    state: String,
    /// Kept here until the exchange.
    verifier: SecretString,
    /// The verifier's hash, which is what the page is given.
    challenge: String,
}

impl Proof {
    /// Thirty-two random bytes for the verifier, which written out are the forty-three characters
    /// the standard asks for, and sixteen for the state.
    fn new() -> Option<Self> {
        let random = SystemRandom::new();
        let mut verifier = Zeroizing::new([0u8; 32]);
        let mut state = [0u8; 16];
        random.fill(verifier.as_mut()).ok()?;
        random.fill(&mut state).ok()?;

        // Hashed before it is wrapped, so nothing here unwraps it again.
        let written = URL_SAFE_NO_PAD.encode(verifier.as_ref());
        let challenge = URL_SAFE_NO_PAD.encode(digest(&SHA256, written.as_bytes()));

        Some(Self {
            state: URL_SAFE_NO_PAD.encode(state),
            verifier: SecretString::from(written),
            challenge,
        })
    }
}

/// The value of one field of an answer's query.
fn the_field(query: &str, name: &str) -> Option<Zeroizing<String>> {
    form_urlencoded::parse(query.as_bytes())
        .find(|(field, _)| field == name)
        .map(|(_, value)| Zeroizing::new(value.into_owned()))
}

impl Browser for SystemBrowser {
    fn authorize(
        &self,
        page_for: &dyn Fn(&Attempt) -> String,
        words: &str,
        stop: &StopSignIn,
    ) -> Result<Authorized, SignInError> {
        let listening = Listening::here().map_err(|_| SignInError::NoBrowser)?;
        // A system that cannot hand out randomness cannot make a sign-in that is safe to start.
        let proof = Proof::new().ok_or(SignInError::NoBrowser)?;
        let attempt = Attempt {
            returns_to: listening.address(),
            state: proof.state.clone(),
            challenge: proof.challenge.clone(),
        };

        if !(self.opening)(&page_for(&attempt)) {
            return Err(SignInError::NoBrowser);
        }

        let this_attempts = |query: &str| {
            the_field(query, "state").is_some_and(|state| state.as_str() == proof.state)
        };
        let query = Zeroizing::new(
            listening
                .answer(&this_attempts, words, &|| stop.stopped(), LONGEST_WAIT)
                .map_err(|why| match why {
                    NoAnswer::CannotListen => SignInError::NoBrowser,
                    NoAnswer::GivenUp => SignInError::Stopped,
                })?,
        );

        // The provider's page sends the browser back with an error instead of a code when the
        // person said no, and with another error when it could not do what it was asked.
        if let Some(error) = the_field(&query, "error") {
            let (came_back_with, why) = match error.as_str() {
                "access_denied" => (Word::AccessDenied, SignInError::NotGiven),
                _ => (Word::AnotherError, SignInError::Protocol),
            };
            came_back(came_back_with);
            return Err(why);
        }
        let code = the_field(&query, "code").ok_or(SignInError::Protocol)?;
        came_back(Word::ACode);

        Ok(Authorized {
            code: SecretString::from(code.as_str().to_owned()),
            verifier: proof.verifier,
            returned_to: attempt.returns_to,
        })
    }
}

/// What the page sent the browser back with, written down: a sign-in that did not add an account
/// says afterwards whether the person said no or the page got no further. Only this build's own
/// word, never the page's.
fn came_back(with: Word) {
    journal().write_down(
        Note::Worth,
        "signIn.answered",
        &[("with", Value::Word(with))],
    );
}
