//! The conversation a person's instructions are told in, and how long it lasts.
//!
//! A round of the queue opens a conversation the first time it has something to tell the server,
//! and on its own signs out of it at the end. A push's rounds follow each other a moment apart, and
//! for them the conversation is kept instead: what one round leaves whole, the next round for the
//! same account takes up again, and the push ends it once its rounds stop following each other. A
//! connection, its encryption and a sign-in are several exchanges with the server before the first
//! instruction, a sign-out is one more after the last, and a large selection is many rounds.
//!
//! A kept conversation is taken up again only once it has answered a command that changes nothing:
//! a server may have closed it in the moment between rounds, and an instruction sent down a closed
//! conversation is put off rather than carried out. Nor is it taken up by a round that would open
//! one to another server or under another name, which is a round after the account's settings
//! changed.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use tokio::runtime::Handle;

use super::actions::{carry_out_on, holds_on, opened_to_act, Line};
use super::ImapAccount;
use crate::infrastructure::net::{Endpoint, TransportPolicy};
use crate::ports::mail_actions::{Acting, MailActionError, MailActions, ServerAction};

/// Acts on one account's mailboxes: a conversation for each round of instructions, or one kept from
/// each round to the next.
pub struct ImapMailActions {
    pub(super) account: ImapAccount,
    pub(super) policy: TransportPolicy,
    pub(super) runtime: Handle,
    /// Where the conversation is kept once its round is over, and the account it is kept for.
    /// Nothing, for one signed out of at the end of its round.
    kept: Option<(Arc<KeptConversations>, String)>,
}

impl ImapMailActions {
    pub fn new(account: ImapAccount, runtime: Handle) -> Result<Self, MailActionError> {
        Ok(Self {
            account,
            policy: TransportPolicy::new().map_err(|_| MailActionError::NotNow)?,
            runtime,
            kept: None,
        })
    }

    /// The same, its conversation kept in `kept` for `account_id` once its round is over, for the
    /// next round to take up again while it still answers.
    pub fn kept_in(self, kept: &Arc<KeptConversations>, account_id: &str) -> Self {
        Self {
            kept: Some((Arc::clone(kept), account_id.to_owned())),
            ..self
        }
    }

    /// The conversation kept from the round before, once it has answered. One opened to another
    /// server or under another name is closed where it stands, and so is one that does not answer.
    fn taken_up(&self) -> Option<async_imap::Session<Line>> {
        let (kept, account_id) = self.kept.as_ref()?;
        let Kept {
            endpoint,
            username,
            session,
        } = kept.taken(account_id)?;

        if endpoint != self.account.endpoint || username != self.account.username {
            self.runtime.block_on(async move { drop(session) });
            return None;
        }
        self.runtime.block_on(still_answering(session))
    }
}

impl MailActions for ImapMailActions {
    fn reach(&self) -> Result<Box<dyn Acting + '_>, MailActionError> {
        let session = match self.taken_up() {
            Some(session) => session,
            None => self
                .runtime
                .block_on(opened_to_act(&self.policy, &self.account))?,
        };

        Ok(Box::new(ImapActing {
            actions: self,
            session: Some(session),
        }))
    }
}

/// One acting conversation, and the adapter it was reached through.
struct ImapActing<'a> {
    actions: &'a ImapMailActions,
    session: Option<async_imap::Session<Line>>,
}

impl Acting for ImapActing<'_> {
    fn carry_out(&mut self, action: ServerAction<'_>) -> Result<(), MailActionError> {
        let Some(session) = self.session.as_mut() else {
            return Err(MailActionError::NotNow);
        };

        let outcome = self.actions.runtime.block_on(carry_out_on(session, action));
        self.closed_if_broken(&outcome);
        outcome
    }

    fn holds(&mut self, mailbox: &str, named: &str) -> Result<bool, MailActionError> {
        let Some(session) = self.session.as_mut() else {
            return Err(MailActionError::NotNow);
        };

        let outcome = self
            .actions
            .runtime
            .block_on(holds_on(session, mailbox, named));
        self.closed_if_broken(&outcome);
        outcome
    }
}

impl ImapActing<'_> {
    /// Closes a conversation that failed without an answer — dropped, or gone silent: it carries
    /// nothing further, since whatever is sent down it next is sent into nothing, and it is not
    /// kept for the next round. Closed where it is, inside the runtime its connection belongs to.
    fn closed_if_broken<T>(&mut self, outcome: &Result<T, MailActionError>) {
        if matches!(outcome, Err(MailActionError::NotNow)) {
            if let Some(broken) = self.session.take() {
                self.actions.runtime.block_on(async move { drop(broken) });
            }
        }
    }
}

impl Drop for ImapActing<'_> {
    fn drop(&mut self) {
        let Some(mut session) = self.session.take() else {
            return;
        };

        match &self.actions.kept {
            // Whole at the end of its round, and kept for the next.
            Some((kept, account_id)) => kept.keep(
                account_id,
                Kept {
                    endpoint: self.actions.account.endpoint.clone(),
                    username: self.actions.account.username.clone(),
                    session,
                },
            ),
            // Ended with LOGOUT rather than CLOSE: on a mailbox opened for writing, CLOSE expunges
            // whatever is marked deleted, and nothing here removes a message it did not name.
            None => self.actions.runtime.block_on(async move {
                let _ = session.logout().await;
            }),
        }
    }
}

/// The conversations a push keeps open from one of its rounds to the next, at most one for each
/// account.
pub struct KeptConversations {
    runtime: Handle,
    open: Mutex<HashMap<String, Kept>>,
}

/// A conversation kept open, with the server it was opened to and the name it signed in as.
struct Kept {
    endpoint: Endpoint,
    username: String,
    session: async_imap::Session<Line>,
}

impl KeptConversations {
    pub fn new(runtime: Handle) -> Arc<Self> {
        Arc::new(Self {
            runtime,
            open: Mutex::default(),
        })
    }

    /// Ends the conversation kept for `account_id`, if there is one, the way a round on its own
    /// ends its own: the push's rounds have stopped following each other.
    pub fn hang_up(&self, account_id: &str) {
        if let Some(Kept { mut session, .. }) = self.taken(account_id) {
            self.runtime.block_on(async move {
                let _ = session.logout().await;
            });
        }
    }

    fn taken(&self, account_id: &str) -> Option<Kept> {
        self.open
            .lock()
            .expect("the lock is never poisoned")
            .remove(account_id)
    }

    /// Keeps a conversation for `account_id`. A round reaches the kept one before it opens its own,
    /// so there is none to put aside; one that were would be closed where it stands.
    fn keep(&self, account_id: &str, kept: Kept) {
        let put_aside = self
            .open
            .lock()
            .expect("the lock is never poisoned")
            .insert(account_id.to_owned(), kept);
        if let Some(Kept { session, .. }) = put_aside {
            self.runtime.block_on(async move { drop(session) });
        }
    }

    /// Whether a conversation is kept for `account_id`.
    #[cfg(test)]
    pub fn holds(&self, account_id: &str) -> bool {
        self.open
            .lock()
            .expect("the lock is never poisoned")
            .contains_key(account_id)
    }
}

/// A kept conversation, if it answers a command that changes nothing.
///
/// Asked with `NOOP`, and the tagged answer to it read and checked. The library's own `noop` reads
/// a connection that closed before the answer came as answered, so it would take a conversation
/// the server ended in the moment between rounds for one still open. What the server says unasked
/// in the meantime — a message gone from the mailbox opened, another arrived — is read past.
///
/// One that does not answer is closed where it stands, rather than signed out of: a sign-out
/// written into a conversation that broke is a wait for an answer that is not coming.
pub(crate) async fn still_answering<S>(
    mut session: async_imap::Session<S>,
) -> Option<async_imap::Session<S>>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    session
        .run_command_and_check_ok("NOOP")
        .await
        .is_ok()
        .then_some(session)
}
