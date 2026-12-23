//! Signing an account in through the person's browser: adding one that way, and signing one in
//! again.
//!
//! The person signs in on the provider's own page, in their own browser, and this application never
//! sees their password. What comes back is exchanged for the account's tokens, the mail is reached
//! with them once to prove it can be, and only then is anything kept — the order [`AddAccount`]
//! keeps, for the same reasons.
//!
//! **A grant is never taken back here.** Taking one back at the provider takes back every grant that
//! person gave this application, the one an account already here works with included, so a sign-in
//! that fails leaves its grant to lapse unused, and only removing an account takes one back.
//!
//! [`AddAccount`]: crate::application::accounts::AddAccount

use std::sync::Arc;

use crate::application::accounts::already_here_without_its_secret;
use crate::application::error::UseCaseError;
use crate::ports::account_repository::AccountRepository;
use crate::ports::credential::Credential;
use crate::ports::credential_store::{CredentialPurpose, CredentialRef, CredentialStore};
use crate::ports::mail_provider::ProviderFactory;
use crate::ports::sign_in::{Browser, Grant, SignInService, SignInServices, StopSignIn};
use lyonoyl_domain::account::{MailAccount, MailAccountSummary, ServerSettings, Submission};
use lyonoyl_domain::provider;
use lyonoyl_domain::sign_in::SignIn;

pub struct SignInAccount<R: AccountRepository, C: CredentialStore, F: ProviderFactory> {
    accounts: R,
    credentials: C,
    providers: F,
    /// The ways of signing in this build was made able to use.
    services: SignInServices,
    browser: Arc<dyn Browser>,
}

impl<R: AccountRepository, C: CredentialStore, F: ProviderFactory> SignInAccount<R, C, F> {
    pub fn new(
        accounts: R,
        credentials: C,
        providers: F,
        services: SignInServices,
        browser: Arc<dyn Browser>,
    ) -> Self {
        Self {
            accounts,
            credentials,
            providers,
            services,
            browser,
        }
    }

    /// Adds the account a person signs in to on the page of `kind`, under `new_id` — or under the
    /// identifier it had, when its address is here and has lost what it keeps.
    ///
    /// `words` is what the browser shows once it is back, and `stop` ends the wait.
    pub fn add(
        &self,
        kind: SignIn,
        new_id: String,
        words: &str,
        stop: &StopSignIn,
    ) -> Result<MailAccount, UseCaseError> {
        let service = self
            .services
            .of(kind)
            .ok_or(UseCaseError::SignInNotOffered)?;
        let grant = self.signed_in(&*service, None, words, stop)?;

        let here =
            already_here_without_its_secret(&self.accounts, &self.credentials, &grant.email)?;
        let account = an_account(
            here.clone().unwrap_or(new_id),
            kind,
            &grant,
            service.servers(),
        )?;
        // An address already here keeps the names it was given: the one it is shown by and the one
        // its mail is signed with are its owner's, and a sign-in that only gave back what it keeps
        // changes neither.
        let account = match here {
            Some(id) => match self.accounts.find(&id)? {
                Some(kept) => account
                    .named(kept.summary().display_name())
                    .signing_as(kept.summary().sender_name()),
                None => account,
            },
            None => account,
        };
        self.reaches_the_mail(&account, &grant)?;

        let reference = CredentialRef::new(
            account.summary().id().to_owned(),
            CredentialPurpose::kept_for(kind),
        );
        self.credentials.save(&reference, &grant.refresh_token)?;

        // What it keeps, taken back out when the row will not take the account: a token in the
        // store that belongs to no account is one a person cannot find and cannot remove.
        if let Err(error) = self.accounts.save(&account) {
            let _ = self.credentials.delete(&reference);
            return Err(error.into());
        }

        Ok(account)
    }

    /// Signs an account already here in again, the way it signs in, and keeps what that left in
    /// place of what it kept.
    ///
    /// Only as itself: a person who signs in as somebody else on the page is told so, and the
    /// account keeps what it had.
    pub fn again(
        &self,
        account_id: &str,
        words: &str,
        stop: &StopSignIn,
    ) -> Result<MailAccount, UseCaseError> {
        let account = self
            .accounts
            .find(account_id)?
            .ok_or(UseCaseError::UnknownAccount)?;
        let kind = account.summary().sign_in();
        let service = self
            .services
            .of(kind)
            .ok_or(UseCaseError::SignInNotOffered)?;

        let grant = self.signed_in(&*service, Some(account.summary().email()), words, stop)?;
        if !grant.email.eq_ignore_ascii_case(account.summary().email()) {
            return Err(UseCaseError::SignedInAsAnother);
        }
        self.reaches_the_mail(&account, &grant)?;

        self.credentials.save(
            &CredentialRef::new(account_id.to_owned(), CredentialPurpose::kept_for(kind)),
            &grant.refresh_token,
        )?;

        Ok(account)
    }

    /// The person signed in on the page, and what that was exchanged for.
    fn signed_in(
        &self,
        service: &dyn SignInService,
        hint: Option<&str>,
        words: &str,
        stop: &StopSignIn,
    ) -> Result<Grant, UseCaseError> {
        let authorized =
            self.browser
                .authorize(&|attempt| service.page(attempt, hint), words, stop)?;

        Ok(service.exchange(&authorized)?)
    }

    /// Whether the account's mail opens with what the sign-in brought: a sign-in a provider
    /// completed is not yet a mailbox that answers.
    fn reaches_the_mail(&self, account: &MailAccount, grant: &Grant) -> Result<(), UseCaseError> {
        self.providers
            .discovery(
                account,
                &Credential::AccessToken(grant.access_token.clone()),
            )?
            .list_mailboxes()?;

        Ok(())
    }
}

/// The account a sign-in stands for: the address the provider vouches for, signing its mail with the
/// name the provider signs it with, and the servers it keeps the mail on, signed in to as that
/// address. The name it is shown by here is its owner's to give: until then the window shows the
/// address.
fn an_account(
    id: String,
    kind: SignIn,
    grant: &Grant,
    servers: provider::ServerSettings,
) -> Result<MailAccount, UseCaseError> {
    // Every part of it came from the provider, so one this build refuses is an answer it cannot
    // use rather than anything the person typed.
    let unusable = |_| UseCaseError::SignInFailed;

    let summary = MailAccountSummary::new(id, &grant.email, "", kind.stored())
        .map_err(unusable)?
        .with_sender_name(&grant.name);
    let reading = ServerSettings::new(
        servers.imap_host,
        servers.imap_port,
        servers.imap_encryption,
    )
    .map_err(unusable)?;
    let account = MailAccount::new(summary, reading, &grant.email).map_err(unusable)?;

    Ok(match servers.smtp {
        Some(smtp) => account.sending_through(
            Submission::new(
                ServerSettings::new(smtp.host, smtp.port, smtp.encryption).map_err(unusable)?,
                &grant.email,
            )
            .map_err(unusable)?,
        ),
        None => account,
    })
}

pub mod underway;

#[cfg(test)]
mod tests;
