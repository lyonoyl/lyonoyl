//! The sign-ins the window asks for, one at a time.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::ports::sign_in::{Browser, SignInServices, StopSignIn};
use lyonoyl_domain::sign_in::SignIn;

/// What the window's sign-ins go through: the ways of signing in this build was made with, the
/// person's browser, and the sign-in underway.
///
/// One at a time. A person who starts another has left the first — its page is somewhere in the
/// browser, its tab perhaps closed — so starting one stops the one underway, which then ends at
/// once rather than waiting a quarter of an hour for a browser that is not coming back.
pub struct SigningIn {
    services: SignInServices,
    browser: Arc<dyn Browser>,
    underway: Mutex<Option<StopSignIn>>,
}

impl SigningIn {
    pub fn new(services: SignInServices, browser: Arc<dyn Browser>) -> Self {
        Self {
            services,
            browser,
            underway: Mutex::new(None),
        }
    }

    /// The ways of signing in through the browser this build offers.
    pub fn offered(&self) -> Vec<SignIn> {
        self.services.offered()
    }

    /// The ways of signing in, for a sign-in to go through.
    pub fn services(&self) -> SignInServices {
        self.services.clone()
    }

    /// The person's browser, for a sign-in to go through.
    pub fn browser(&self) -> Arc<dyn Browser> {
        Arc::clone(&self.browser)
    }

    /// Starts a sign-in, stopping the one underway, and answers what stops this one.
    pub fn begin(&self) -> StopSignIn {
        let stop = StopSignIn::default();
        if let Some(left) = self.underway().replace(stop.clone()) {
            left.stop();
        }
        stop
    }

    /// Stops the sign-in underway, when there is one.
    pub fn stop(&self) {
        if let Some(underway) = self.underway().take() {
            underway.stop();
        }
    }

    fn underway(&self) -> MutexGuard<'_, Option<StopSignIn>> {
        self.underway.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::sign_in::{Attempt, Authorized, SignInError};

    struct NoBrowser;

    impl Browser for NoBrowser {
        fn authorize(
            &self,
            _page_for: &dyn Fn(&Attempt) -> String,
            _words: &str,
            _stop: &StopSignIn,
        ) -> Result<Authorized, SignInError> {
            Err(SignInError::NoBrowser)
        }
    }

    fn signing_in() -> SigningIn {
        SigningIn::new(SignInServices::default(), Arc::new(NoBrowser))
    }

    #[test]
    fn a_sign_in_begun_stops_the_one_underway() {
        let signing_in = signing_in();

        let first = signing_in.begin();
        let second = signing_in.begin();

        assert!(first.stopped());
        assert!(!second.stopped());
    }

    #[test]
    fn stopping_stops_the_one_underway_and_then_there_is_none() {
        let signing_in = signing_in();
        let underway = signing_in.begin();

        signing_in.stop();
        signing_in.stop();

        assert!(underway.stopped());
        assert!(!signing_in.begin().stopped());
    }
}
