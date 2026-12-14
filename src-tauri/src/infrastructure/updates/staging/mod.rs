//! Putting a version that came down where the running one is.
//!
//! The irreversible half. Everything before it can be abandoned by deleting a file; this replaces
//! the application somebody is using, and a mistake here is a person left with no mail client and
//! no obvious way back.
//!
//! **What is replaced is the running copy, where it runs from**, found from `current_exe` and never
//! from a path in a manifest or a setting: a path that came from outside is a path an attacker
//! chooses. Each kind of copy is replaced its own way, in a folder of its own here:
//!
//! - `macos` — the application bundle, swapped by two renames once the bundle that came down is
//!   held to the running copy's own signature;
//! - `windows` — the program file Windows's installer laid out, and `linux` — an AppImage — each
//!   one file, swapped by two renames in `one_file`;
//! - `linux` — a program a Debian package installed, which the system's own installer replaces,
//!   asking for the password.
//!
//! **Two locks on a Mac, one elsewhere.** What comes down is held to the seal and the digest before
//! anything is written, on every system. On a Mac it is held to the running copy's designated
//! requirement as well, the lock a stolen key does not open. A Windows or Linux build carries no
//! signature an update could be held to until its builds are signed, so there the seal and the
//! digest are the whole of it — said here rather than left for *two locks* to quietly become one.

use std::path::Path;

use super::providers::Installation;
use super::what_it_keeps;
use crate::ports::updates::{Offered, Staged, Token, UpdateError};

// Each system's half is compiled where it runs. Windows's and Linux's are compiled on a Mac as well
// for their tests, which hold everything in them but the calls to the system on a machine with
// neither, and are left unread there outside the tests.
#[cfg(any(target_os = "linux", all(test, target_os = "macos")))]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(
    target_os = "linux",
    target_os = "windows",
    all(test, target_os = "macos")
))]
#[cfg_attr(target_os = "macos", allow(dead_code))]
mod one_file;
#[cfg(any(target_os = "windows", all(test, target_os = "macos")))]
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
mod windows;

#[cfg(target_os = "linux")]
use linux as this_system;
#[cfg(target_os = "macos")]
use macos as this_system;
#[cfg(target_os = "windows")]
use windows as this_system;

#[cfg(target_os = "macos")]
pub(crate) use macos::the_bundle_this_is_running_from;
/// What the release check asks of an archive, as a copy on a Mac asks it.
#[cfg(all(test, target_os = "macos"))]
pub(super) use macos::{
    one_bundle_inside, the_identity_must_match, the_system_it_needs,
    the_version_must_be_the_one_offered, unpack,
};
/// What the release check asks of Windows's program and of an AppImage, as a copy there asks it.
#[cfg(all(test, target_os = "macos"))]
pub(super) use {
    linux::an_appimage_for,
    windows::{a_program_for, ungzipped},
};

/// Writes what came down where it can wait, and answers a handle to it.
///
/// Called only after the seal has been checked. The bytes are already known to be this build's;
/// what this adds is somewhere for them that is not shared with everybody on the machine. Named for
/// the version and the file, so nothing it writes can take the name of what else the folder keeps.
pub(super) fn put_it_somewhere(
    beside: &Path,
    offered: &Offered,
    bytes: &[u8],
) -> Result<Staged, UpdateError> {
    let waiting = what_it_keeps::the_folder(beside)?;
    let at = waiting.join(format!("{}-{}", offered.version, offered.file.as_str()));

    std::fs::write(&at, bytes).map_err(|_| UpdateError::Unavailable)?;

    Ok(Staged {
        version: offered.version,
        at: Token::of(at.to_string_lossy().into_owned()),
    })
}

/// Puts a staged version in place of the running one, the way this kind of copy is replaced.
///
/// `beside` is where this application keeps its files.
pub(super) fn swap_it_in(beside: &Path, staged: &Staged) -> Result<(), UpdateError> {
    this_system::swap_it_in(beside, staged)
}

/// What kind of copy this is, as an update would replace it, or nothing where it is not one an
/// update replaces: a build run straight out of `target`, or a copy put somewhere by hand. Such a
/// copy is never told of a version it could not put in place.
pub(super) fn this_copy() -> Option<Installation> {
    this_system::this_copy()
}

/// Clears away what an update left beside the running copy, where the system would not let it go
/// while the copy that put it there ran. Called as the application starts, and returns at once.
pub(crate) fn clear_what_an_update_left() {
    this_system::clear_what_an_update_left()
}

/// The most an archive may unpack to: the bytes of a Mac's tar stream inside its gzip, or of
/// Windows's program.
///
/// The application is tens of megabytes and an archive is held to `LARGEST` before it comes down;
/// this is room for one several times larger, and a stop for a stream that has decided to expand
/// for ever. The release step unpacks every archive under the same ceiling before it is published,
/// so a release that passed there is one that fits here.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(super) const UNPACKS_TO_AT_MOST: u64 = 1024 * 1024 * 1024;

/// Copies the stream to where it goes — the pipe `tar` reads on a Mac, the program's file on
/// Windows — and refuses it once it runs past `at_most` bytes.
///
/// Running past the ceiling is the archive's doing rather than this machine's: no release the
/// release step let through does it, so the stream is said to be not this application's.
#[cfg(any(target_os = "macos", target_os = "windows"))]
fn fed_at_most(
    stream: &mut impl std::io::Read,
    into: &mut impl std::io::Write,
    at_most: u64,
) -> Result<(), UpdateError> {
    let mut buffer = vec![0u8; 64 * 1024];
    let mut so_far = 0u64;

    loop {
        let read = match stream.read(&mut buffer) {
            Ok(0) => return Ok(()),
            Ok(read) => read,
            Err(why) if why.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return Err(UpdateError::Unavailable),
        };

        so_far += read as u64;
        if so_far > at_most {
            return Err(UpdateError::NotOurs);
        }

        match into.write_all(&buffer[..read]) {
            Ok(()) => {}
            // `tar` stopped reading: at the end of the archive, or over a failure of its own. Which
            // of the two it was is its answer to give, and it gives it as it exits. A file never
            // answers so.
            Err(why) if why.kind() == std::io::ErrorKind::BrokenPipe => return Ok(()),
            Err(_) => return Err(UpdateError::Unavailable),
        }
    }
}
