//! Signing in through the browser, put together: the providers this build was made able to sign in
//! to, what makes an account's credential of what it keeps, and the person's browser.

use std::sync::Arc;

use secrecy::SecretString;
use tokio::runtime::Handle;

use crate::application::sign_in::underway::SigningIn;
use crate::infrastructure::http::google::{GoogleClient, GoogleSignIn};
use crate::infrastructure::http::HttpClient;
use crate::infrastructure::imap::as_account_provider::ImapProviderAccount;
use crate::infrastructure::net::TransportPolicy;
use crate::infrastructure::sign_in::browser::SystemBrowser;
use crate::infrastructure::sign_in::signed_in_account::SignedInAccount;
use crate::ports::account_provider::AccountProviders;
use crate::ports::sign_in::{SignInService, SignInServices};

/// The client this build signs in to Google as: its identifier and its secret, from the environment
/// the build was made in, and never from the repository.
///
/// `option_env!` rather than `env!`: a checkout anybody clones has neither and must still build, and
/// a build without them offers no sign-in to Google.
#[cfg(not(feature = "screenshots"))]
const GOOGLE: Option<(&str, &str)> = match (
    option_env!("LYONOYL_GOOGLE_CLIENT_ID"),
    option_env!("LYONOYL_GOOGLE_CLIENT_SECRET"),
) {
    (Some(id), Some(secret)) => Some((id, secret)),
    _ => None,
};

/// None in the build made for screenshots, whatever the machine it is built on holds: its scene's
/// accounts are made up, and it signs in to nothing.
#[cfg(feature = "screenshots")]
const GOOGLE: Option<(&str, &str)> = None;

/// The ways of signing in through the browser this build offers, each through a service of its
/// own. Built once a run: the background rounds buy access tokens through them for as long as it
/// lasts.
pub fn sign_in_services(runtime: Handle) -> SignInServices {
    let mut services: Vec<Arc<dyn SignInService>> = Vec::new();

    // A value set to nothing is a build made without it.
    if let Some((id, secret)) = GOOGLE.filter(|(id, secret)| !id.is_empty() && !secret.is_empty()) {
        // A machine whose trust store cannot be read can reach nothing outside it, and Google is
        // outside it.
        if let Ok(road) = TransportPolicy::new() {
            services.push(Arc::new(GoogleSignIn::new(
                Arc::new(HttpClient::new(Arc::new(road))),
                runtime,
                // Each half copied from where the compiler cannot see what it holds, so the
                // program keeps it whole, where the release looks for it: a short constant copied
                // the plain way is written into the instructions themselves on an Intel Mac, eight
                // bytes at a time, and nothing that searches the program finds it there.
                GoogleClient {
                    id: std::hint::black_box(id).to_owned(),
                    secret: SecretString::from(std::hint::black_box(secret).to_owned()),
                },
            )));
        }
    }

    SignInServices::new(services)
}

/// What makes each account's credential of what it keeps: its password as it is, or an access
/// token bought through the service it signs in with.
pub fn account_providers(services: &SignInServices) -> AccountProviders {
    services.offered().into_iter().fold(
        AccountProviders::of_passwords(Arc::new(ImapProviderAccount)),
        |providers, kind| match services.of(kind) {
            Some(service) => providers.signing_in(kind, Arc::new(SignedInAccount::new(service))),
            None => providers,
        },
    )
}

/// The window's sign-ins, through the browser the person chose for their web addresses.
pub fn signing_in(services: SignInServices) -> SigningIn {
    SigningIn::new(services, Arc::new(SystemBrowser::the_persons()))
}
