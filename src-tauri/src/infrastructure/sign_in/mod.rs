//! The half of signing in through a browser that stays on this machine.
//!
//! The other half is the provider's own service, which is a network service like any other and is
//! in `infrastructure/http/`. What is here is what has nothing to ask the network: the person's
//! browser, shown the provider's page and waited for until it comes back, and the account signed in
//! that way, which holds the access token it was last sold until the token runs out.

pub mod browser;
pub mod signed_in_account;

#[cfg(test)]
mod browser_tests;
#[cfg(test)]
mod signed_in_account_tests;
