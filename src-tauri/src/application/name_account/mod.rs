//! Giving an account the name it is shown by and signs the mail written from it with.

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

    /// Keeps the name typed for this account, without the spaces around it, and answers with the
    /// account as kept.
    ///
    /// Nothing else about it changes, and nothing is asked of its servers: a name is this device's
    /// to keep, so an account that signs in through the browser, with no password to ask with, is
    /// named like any other.
    pub fn execute(&self, account_id: &str, typed: &str) -> Result<MailAccount, UseCaseError> {
        let account = self
            .accounts
            .find(account_id)?
            .ok_or(UseCaseError::UnknownAccount)?
            .named(typed.trim());
        self.accounts.save(&account)?;

        Ok(account)
    }
}

#[cfg(test)]
mod tests;
