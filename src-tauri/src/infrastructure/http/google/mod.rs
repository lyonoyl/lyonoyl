//! Signing in through Google, over the client beside it.
//!
//! One service for everything this application says to Google: the page a person signs in on, the
//! exchange of what their browser brings back for tokens, whose mailbox they open, a new access
//! token when one runs out, and taking a grant back when an account is removed. Where Google
//! answers, and what it writes, is in `wire.rs`; what this service hands on is the application's
//! own [`Grant`], [`Renewed`] and [`SignInError`], and nothing above it knows what an OAuth field
//! is called.
//!
//! **Only the mail is asked for, and Gmail itself says whose it is.** Asked beside who the person
//! is, the mail gets a box of its own on Google's page, and Continue without it grants a sign-in
//! that can read nothing; asked alone, it is granted or refused whole. The address the account is
//! called by then comes from Gmail's profile of the very mailbox the token opens, the one IMAP and
//! SMTP sign in to with it, over a connection to Google's own address whose certificate this client
//! checked. The name comes from the address Gmail signs that mailbox's mail with, and a mailbox that
//! will not say it is added without one.

use std::sync::Arc;
use std::time::Duration;

use secrecy::{ExposeSecret, SecretString};
use tokio::runtime::Handle;

use crate::infrastructure::http::{Bearer, Form, HttpClient, HttpError, Reply};
use crate::infrastructure::journal::journal;
use crate::ports::journal::{Journal, Note, Value};
use crate::ports::sign_in::{Attempt, Authorized, Grant, Renewed, SignInError, SignInService};
use lyonoyl_domain::account::Encryption;
use lyonoyl_domain::provider::{ServerSettings, Submission};
use lyonoyl_domain::sign_in::SignIn;
use wire::{PageRequest, Profile, Refusal, Revocation, SendingAs, TokenAnswer, TokenRequest};

/// The largest answer this build will read from Google.
///
/// A token answer and a profile are a few hundred bytes. The addresses a mailbox sends as carry a
/// signature each, which may be a page of markup, and a mailbox with many of them is given room.
const LARGEST: usize = 256 * 1024;

/// This build's client at Google: who Google is told is asking.
///
/// Compiled into a build from the environment it is built in, and never written into the
/// repository. An application installed on a computer cannot keep a secret from the person who has
/// it, and Google knows that: the secret identifies the client, and what keeps a grant safe is the
/// proof each sign-in carries, which only that sign-in holds.
pub struct GoogleClient {
    pub id: String,
    pub secret: SecretString,
}

/// Never the secret.
impl std::fmt::Debug for GoogleClient {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("GoogleClient").finish_non_exhaustive()
    }
}

pub struct GoogleSignIn {
    client: Arc<HttpClient>,
    /// The one runtime, borrowed rather than made — the same reason as everywhere else here.
    runtime: Handle,
    identity: GoogleClient,
    /// Where the token endpoint is: Google's, or a host on this machine standing in for it in a
    /// test.
    token_at: String,
    /// The same, for taking a grant back.
    revocation_at: String,
    /// The same, for whose mailbox a token opens.
    profile_at: String,
    /// The same, for the names a mailbox signs with.
    sending_as_at: String,
}

impl GoogleSignIn {
    pub fn new(client: Arc<HttpClient>, runtime: Handle, identity: GoogleClient) -> Self {
        Self {
            client,
            runtime,
            identity,
            token_at: wire::TOKEN.to_owned(),
            revocation_at: wire::REVOCATION.to_owned(),
            profile_at: wire::PROFILE.to_owned(),
            sending_as_at: wire::SENDING_AS.to_owned(),
        }
    }

    /// The same service asking under `root` instead of Google, so a test can be Google.
    #[cfg(test)]
    fn at(root: &str, client: Arc<HttpClient>, runtime: Handle, identity: GoogleClient) -> Self {
        Self {
            token_at: format!("{root}token"),
            revocation_at: format!("{root}revoke"),
            profile_at: format!("{root}profile"),
            sending_as_at: format!("{root}sendAs"),
            ..Self::new(client, runtime, identity)
        }
    }

    /// A form sent, and Google's reply, whatever it says.
    fn send(&self, to: &str, form: &Form) -> Result<Reply, SignInError> {
        self.runtime
            .block_on(self.client.send_form(to, form, wire::ACCEPTING, LARGEST))
            .map_err(|failed| match failed {
                HttpError::Offline => SignInError::Offline,
                // Google's own address, refused or answered beyond reason: nothing a person can
                // put right by trying again.
                HttpError::Address | HttpError::Refused | HttpError::TooLarge => {
                    SignInError::Protocol
                }
            })
    }

    /// What the token endpoint granted, or why it did not.
    fn granted(&self, form: &Form) -> Result<TokenAnswer, SignInError> {
        let reply = self.send(&self.token_at, form)?;
        if reply.status != 200 {
            return Err(refused(&reply));
        }

        TokenAnswer::read(&reply.bytes).ok_or(SignInError::Protocol)
    }

    /// Gmail asked with a token, and its reply, whatever it says.
    fn asked_with(&self, at: &str, token: &Bearer) -> Result<Reply, SignInError> {
        self.runtime
            .block_on(
                self.client
                    .get_with_token(at, token, wire::ACCEPTING, LARGEST),
            )
            .map_err(|failed| match failed {
                HttpError::Offline => SignInError::Offline,
                _ => SignInError::Protocol,
            })
    }

    /// Whose mailbox a token opens, and the name its own address signs with, or nothing.
    ///
    /// The address is what the account is called and what IMAP and SMTP sign in as, so without it
    /// there is no account. The name is a start the person can change, so a mailbox that will not
    /// say it is added without one.
    fn whose(&self, token: &SecretString) -> Result<(String, String), SignInError> {
        // A token Google wrote that a header cannot carry is an answer this build cannot use.
        let token = Bearer::of(token.expose_secret()).ok_or(SignInError::Protocol)?;
        let reply = self.asked_with(&self.profile_at, &token)?;
        if reply.status != 200 {
            // By its number, which tells a project with Gmail's API turned off (403) from a token
            // Gmail would not take (401).
            journal().write_down(
                Note::Worth,
                "signIn.mailbox",
                &[("status", Value::Count(u64::from(reply.status)))],
            );
            return Err(match reply.status {
                429 | 500..=599 => SignInError::Offline,
                _ => SignInError::Protocol,
            });
        }
        let address = Profile::read(&reply.bytes)
            .map(|profile| profile.email_address)
            .filter(|address| !address.trim().is_empty())
            .ok_or(SignInError::Protocol)?;

        let name = self
            .asked_with(&self.sending_as_at, &token)
            .ok()
            .filter(|reply| reply.status == 200)
            .and_then(|reply| SendingAs::read(&reply.bytes))
            .and_then(|sending| sending.own_name().map(str::to_owned))
            .unwrap_or_default();

        Ok((address, name))
    }
}

/// Why Google said no, as the next step a person has.
fn refused(reply: &Reply) -> SignInError {
    match reply.status {
        // Asked too often, or Google is not answering for a moment: the same request will do
        // later.
        429 | 500..=599 => SignInError::Offline,
        400 | 401 => match Refusal::read(&reply.bytes) {
            // A grant Google no longer accepts: taken back by the person, lapsed, or a code that
            // was already used. Only signing in again gives a new one.
            Some(refusal) if refusal.error == "invalid_grant" => SignInError::Refused,
            _ => SignInError::Protocol,
        },
        _ => SignInError::Protocol,
    }
}

impl SignInService for GoogleSignIn {
    fn signs_in(&self) -> SignIn {
        SignIn::Google
    }

    fn page(&self, attempt: &Attempt, hint: Option<&str>) -> String {
        PageRequest {
            client_id: &self.identity.id,
            redirect_uri: &attempt.returns_to,
            state: &attempt.state,
            code_challenge: &attempt.challenge,
            login_hint: hint,
        }
        .address()
    }

    fn exchange(&self, authorized: &Authorized) -> Result<Grant, SignInError> {
        let mut answer = self.granted(
            &TokenRequest::Code {
                client_id: &self.identity.id,
                client_secret: self.identity.secret.expose_secret(),
                code: authorized.code.expose_secret(),
                code_verifier: authorized.verifier.expose_secret(),
                redirect_uri: &authorized.returned_to,
            }
            .form(),
        )?;

        // The mail is all that is asked for, so a grant without it is a no to the one thing asked.
        // Written down either way, since on screen it is the same no as the person's own.
        let mail = answer.grants_mail();
        journal().write_down(Note::Worth, "signIn.granted", &[("mail", Value::Yes(mail))]);
        if !mail {
            return Err(SignInError::NotGiven);
        }
        let refresh_token = answer.refresh_token.take().ok_or(SignInError::Protocol)?;
        let access_token = SecretString::from(std::mem::take(&mut answer.access_token));
        let (email, name) = self.whose(&access_token)?;

        Ok(Grant {
            email,
            name,
            refresh_token: SecretString::from(refresh_token),
            access_token,
            lasts: Duration::from_secs(answer.expires_in),
        })
    }

    fn refresh(&self, refresh_token: &SecretString) -> Result<Renewed, SignInError> {
        let mut answer = self.granted(
            &TokenRequest::Refresh {
                client_id: &self.identity.id,
                client_secret: self.identity.secret.expose_secret(),
                refresh_token: refresh_token.expose_secret(),
            }
            .form(),
        )?;

        // A grant whose permission to read mail was taken away renews into a token Gmail refuses.
        if !answer.grants_mail() {
            return Err(SignInError::NotGiven);
        }

        Ok(Renewed {
            token: SecretString::from(std::mem::take(&mut answer.access_token)),
            lasts: Duration::from_secs(answer.expires_in),
        })
    }

    fn revoke(&self, token: &SecretString) -> Result<(), SignInError> {
        let reply = self.send(
            &self.revocation_at,
            &Revocation {
                token: token.expose_secret(),
            }
            .form(),
        )?;

        match reply.status {
            200 => Ok(()),
            // A token Google does not know is a grant already gone, which is what was asked for.
            400 if Refusal::read(&reply.bytes)
                .is_some_and(|refusal| refusal.error == "invalid_token") =>
            {
                Ok(())
            }
            _ => Err(refused(&reply)),
        }
    }

    fn servers(&self) -> ServerSettings {
        ServerSettings {
            imap_host: wire::IMAP.0.to_owned(),
            imap_port: wire::IMAP.1,
            imap_encryption: Encryption::Tls,
            smtp: Some(Submission {
                host: wire::SMTP.0.to_owned(),
                port: wire::SMTP.1,
                encryption: Encryption::Tls,
            }),
        }
    }
}

mod wire;

#[cfg(test)]
mod tests;
