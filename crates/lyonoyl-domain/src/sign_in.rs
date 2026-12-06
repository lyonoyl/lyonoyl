//! How an account proves who it is to its servers.
//!
//! Two ways, and the difference is who holds what. A password account holds a password the person
//! typed here. An account signed in through Google holds no password at all: the person signed in
//! on Google's own page, in their browser, and what this application keeps is a token Google
//! issued for it, which Google can take back.

/// How an account signs in to its servers.
///
/// Stored with the account under the names [`SignIn::stored`] gives, which must not change: a
/// password account is `imap`, the name it has had since it was the only kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SignIn {
    /// With a password, or a provider's app password, typed into this application.
    Password,
    /// Through Google, in the person's browser. The servers are Gmail's, and they are sent a token
    /// Google issued rather than a password.
    Google,
}

impl SignIn {
    /// The name stored with the account.
    pub fn stored(self) -> &'static str {
        match self {
            Self::Password => "imap",
            Self::Google => "google",
        }
    }

    /// The way of signing in a stored name stands for.
    ///
    /// A name this build does not know is read as a password account. It can only have been
    /// written by a newer build, and asking for a password is the one way of signing in every
    /// build has: the person is asked for something they can answer, rather than left with an
    /// account nothing can read.
    pub fn from_stored(name: &str) -> Self {
        match name {
            "google" => Self::Google,
            _ => Self::Password,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SignIn;

    #[test]
    fn each_way_of_signing_in_is_read_back_as_it_was_stored() {
        for kind in [SignIn::Password, SignIn::Google] {
            assert_eq!(SignIn::from_stored(kind.stored()), kind);
        }
    }

    #[test]
    fn a_password_account_keeps_the_name_it_was_stored_under_before() {
        // Every account already on a disk says `imap`. Renaming it here would turn each of them
        // into a kind this build does not know.
        assert_eq!(SignIn::Password.stored(), "imap");
        assert_eq!(SignIn::Google.stored(), "google");
    }

    #[test]
    fn a_name_this_build_does_not_know_is_a_password_account() {
        for name in ["", "yahoo", "GOOGLE", " google"] {
            assert_eq!(SignIn::from_stored(name), SignIn::Password, "{name:?}");
        }
    }
}
