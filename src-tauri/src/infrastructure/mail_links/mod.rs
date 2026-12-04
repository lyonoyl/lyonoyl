//! Which application the system opens `mailto:` links with, and asking it to open them here.
//!
//! Each system keeps the choice its own way, and each is asked the way its own settings ask it:
//! macOS through Launch Services, Windows through its registry and its own page of default apps,
//! Linux through `xdg-mime`, which the settings of every desktop write to.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::SystemMailLinks;
#[cfg(target_os = "macos")]
pub use macos::SystemMailLinks;
#[cfg(target_os = "windows")]
pub use windows::SystemMailLinks;

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
pub use elsewhere::SystemMailLinks;

/// Any other system keeps the choice where this build cannot read or write it.
#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
mod elsewhere {
    use crate::ports::mail_links::{MadeDefault, MailLinks, MailLinksError, MailLinksHandler};

    pub struct SystemMailLinks;

    impl MailLinks for SystemMailLinks {
        fn handler(&self) -> Result<MailLinksHandler, MailLinksError> {
            Err(MailLinksError::Unknown)
        }

        fn make_default(&self) -> Result<MadeDefault, MailLinksError> {
            Err(MailLinksError::Refused)
        }
    }
}

/// An address the way a new message is addressed to it: its domain in the letters the domain name
/// system reads.
///
/// A domain written in another script can be drawn to look like one in Latin letters—a Cyrillic
/// `а` for a Latin `a`—and an address a stranger's link puts in the To field has to read as what it
/// is. Its ASCII form, `xn--` and the rest, is what the message is delivered by in any case. Read
/// as the name of a host, letters, digits and hyphens: an address whose domain has no such form is
/// no address, and is left out.
pub fn ascii_address(address: &str) -> Option<String> {
    let (name, domain) = address.rsplit_once('@')?;

    if domain.is_ascii() {
        return Some(address.to_owned());
    }

    let ascii = idna::domain_to_ascii_strict(domain)
        .ok()
        .filter(|ascii| !ascii.is_empty())?;

    Some(format!("{name}@{ascii}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_at_a_domain_in_latin_letters_is_kept_as_written() {
        assert_eq!(
            ascii_address("Zeta.Quorin@Example.com").as_deref(),
            Some("Zeta.Quorin@Example.com")
        );
        assert_eq!(
            ascii_address("zeta@xn--e1afmkfd.example").as_deref(),
            Some("zeta@xn--e1afmkfd.example")
        );
    }

    #[test]
    fn a_domain_in_another_script_is_written_in_its_ascii_form() {
        assert_eq!(
            ascii_address("zeta@пример.example").as_deref(),
            Some("zeta@xn--e1afmkfd.example")
        );
        // A Cyrillic `а` among Latin letters: drawn as `example`, written as what it is.
        assert_eq!(
            ascii_address("zeta@exаmple.com").as_deref(),
            Some("zeta@xn--exmple-4nf.com")
        );
    }

    #[test]
    fn only_the_domain_is_rewritten() {
        assert_eq!(
            ascii_address("зета@пример.example").as_deref(),
            Some("зета@xn--e1afmkfd.example")
        );
    }

    #[test]
    fn what_has_no_ascii_form_is_no_address() {
        assert_eq!(ascii_address("zeta"), None);
        assert_eq!(ascii_address("zeta@приме|р.example"), None);
    }
}
