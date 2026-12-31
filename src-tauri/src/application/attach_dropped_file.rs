//! Attaching a file dropped on a message being written.
//!
//! Whichever way it comes: its bytes from the window, which the system hands what is dropped, or
//! read by the core, which takes it from the system itself on Linux. Never a path from the window
//! (invariant 12). What the file dialog does for a file chosen through it is done here: the name is
//! made safe before anything goes by it, nothing heavier than a message may be is taken in, and an
//! alias is not taken for the file it stands for. The dialog follows one to the original; none is
//! followed here.

use std::borrow::Cow;

use thiserror::Error;

use lyonoyl_domain::attachment::{safe_name, stands_for_another};
use lyonoyl_domain::outgoing::HEAVIEST_MESSAGE;

use crate::ports::file_import::ChosenFile;

/// Why a dropped file is not taken in.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum NotTaken {
    /// Heavier than a whole message may be.
    #[error("that file is too large to attach")]
    TooLarge,
    /// An alias or a shortcut. Sent, it would open nothing and say where the original lies on this
    /// machine.
    #[error("that file only stands for another")]
    StandsForAnother,
}

/// The file as the message will carry it, from the name it was dropped under and its bytes.
///
/// Weighed before bytes that are lent are copied, so a file turned away costs the memory it came
/// in and no more.
pub fn take_in<'a>(name: &str, bytes: impl Into<Cow<'a, [u8]>>) -> Result<ChosenFile, NotTaken> {
    let bytes = bytes.into();
    if bytes.len() > HEAVIEST_MESSAGE {
        return Err(NotTaken::TooLarge);
    }
    if stands_for_another(&bytes) {
        return Err(NotTaken::StandsForAnother);
    }

    Ok(ChosenFile {
        name: safe_name(name),
        bytes: bytes.into_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dropped_file_keeps_its_bytes_and_goes_by_a_name_made_safe() {
        // The name goes into a message header and onto the other person's disk: one that reaches
        // out of a folder, breaks the header's line, or is drawn as another kind of file is not
        // passed on as it came.
        for (dropped, carried) in [
            ("notes.txt", "notes.txt"),
            ("../../.ssh/config", "___.ssh_config"),
            (
                "one\r\nBcc: zeta@example.com.txt",
                "oneBcc_ zeta@example.com.txt",
            ),
            ("invoice\u{202e}fdp.exe", "invoicefdp.exe"),
            ("", "attachment"),
        ] {
            let taken = take_in(dropped, b"%PDF-1.4").expect("a small file is taken");
            assert_eq!(
                (taken.name.as_str(), taken.bytes.as_slice()),
                (carried, b"%PDF-1.4".as_slice()),
                "dropped as {dropped:?}"
            );
        }
    }

    #[test]
    fn a_dropped_file_heavier_than_a_message_may_be_is_refused_as_too_large() {
        let mut bytes = vec![0; HEAVIEST_MESSAGE];
        assert_eq!(
            take_in("video.mov", &bytes).map(|taken| taken.bytes.len()),
            Ok(HEAVIEST_MESSAGE),
            "a file that fits exactly was refused"
        );

        bytes.push(0);
        assert_eq!(
            take_in("video.mov", &bytes),
            Err(NotTaken::TooLarge),
            "one byte past what a message may weigh was taken"
        );
    }

    #[test]
    fn a_dropped_alias_is_not_taken_for_the_file_it_stands_for() {
        // It is named as the original is, or nearly, and it is a few hundred bytes of where the
        // original lies: attached in silence, that is what the other person would be sent.
        assert_eq!(
            take_in("report.pdf", b"book\0\0\0\0mark\0\0\0\0and where it lies"),
            Err(NotTaken::StandsForAnother)
        );
    }
}
