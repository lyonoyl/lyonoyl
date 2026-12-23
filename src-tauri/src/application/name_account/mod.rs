//! Giving an account the name it is shown by here and the name the mail written from it is signed
//! with.

use lyonoyl_domain::account::MailAccount;

use crate::application::error::UseCaseError;
use crate::ports::account_repository::AccountRepository;

pub struct NameAccount<R> {
    accounts: R,
}

impl<R: AccountRepository> NameAccount<R> {
    pub fn new(accounts: R) -> Self {
        Self { accounts }
    }

    /// Keeps the two names typed for this account, each without the spaces around it, and answers
    /// with the account as kept: `shown_as`, the name it is shown by here, and `sending_as`, the one
    /// its mail is signed with. Neither is taken for the other.
    ///
    /// Nothing else about it changes, and nothing is asked of its servers: names are this device's
    /// to keep, so an account that signs in through the browser, with no password to ask with, is
    /// named like any other.
    pub fn execute(
        &self,
        account_id: &str,
        shown_as: &str,
        sending_as: &str,
    ) -> Result<MailAccount, UseCaseError> {
        let account = self
            .accounts
            .find(account_id)?
            .ok_or(UseCaseError::UnknownAccount)?
            .named(shown_as.trim())
            .signing_as(sending_as.trim());
        self.accounts.save(&account)?;

        Ok(account)
    }
}

#[cfg(test)]
mod tests;
