//! A copy that is one file — Windows's program, an AppImage — put in place of the running one.
//!
//! **Two renames in one folder.** What came down is written beside the running file under a name
//! nobody opens, held to what it must be there, and only then swapped in: the running file is
//! renamed aside, the new one renamed into its place, and the first rename undone if the second
//! fails. A swap that removed first would leave nothing at all when the second half failed.
//!
//! **The old file goes as soon as the system lets it.** Linux lets a running program's file be
//! removed, and the program goes on from what it already has open. Windows lets it be renamed and
//! not removed, so there it waits beside the new one until the next start clears it away.
//!
//! **What a swap leaves is found by its name.** Everything a swap writes beside the running file is
//! named after that file behind a dot — `.lyonoyl.exe-1.2.0` coming in,
//! `.lyonoyl.exe-previous-1.2.0-1` going — so one look at the folder finds what an interrupted
//! swap, or a program that was still running, left there, and nothing else.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use lyonoyl_domain::version::Version;

use crate::ports::updates::UpdateError;

/// How many names a swap tries for the running file to step aside to.
const NAMES_TO_STEP_ASIDE_TO: u32 = 16;

/// Puts the version that came down in place of the file `running`: `bring` writes it beside the
/// running file, `admitted` is asked of it there, and only then is it swapped in.
///
/// Whatever is left of it on any way out but the swap is removed, and so is whatever an earlier
/// swap left, before this one writes anything.
pub(super) fn put_in_place_of(
    running: &Path,
    version: Version,
    bring: impl FnOnce(&Path) -> Result<(), UpdateError>,
    admitted: impl FnOnce(&Path) -> Result<(), UpdateError>,
) -> Result<(), UpdateError> {
    let brought = beside(running, &version.to_string())?;

    clear_beside(running);
    let stepped_aside = a_name_to_step_aside_to(running, version)?;

    // Gone if the swap below does not take it, and nothing to remove once it has.
    let _brought_cleared = RemovedOnLeaving(&brought);
    bring(&brought)?;
    admitted(&brought)?;

    renamed(running, &stepped_aside).map_err(|_| UpdateError::NotOursToReplace)?;

    if let Err(why) = renamed(&brought, running) {
        let _ = renamed(&stepped_aside, running);
        return Err(match why.kind() {
            std::io::ErrorKind::PermissionDenied => UpdateError::NotOursToReplace,
            _ => UpdateError::Unavailable,
        });
    }

    // Removed where the system lets it go, and left for the next start where it does not.
    let _ = std::fs::remove_file(&stepped_aside);

    Ok(())
}

/// A name beside the running file, under the running file's own name behind a dot, then `what`.
fn beside(running: &Path, what: &str) -> Result<PathBuf, UpdateError> {
    let folder = running.parent().ok_or(UpdateError::NotOursToReplace)?;
    let name = running.file_name().ok_or(UpdateError::NotOursToReplace)?;

    let mut named = OsString::from(".");
    named.push(name);
    named.push("-");
    named.push(what);

    Ok(folder.join(named))
}

/// A name beside the running file for it to step aside to, and one nothing holds.
///
/// On Windows the program running keeps the name a swap stepped it aside to until it ends, and no
/// clearing frees that name before then: a version put in place twice without a restart between
/// would otherwise step the second program aside onto the first.
fn a_name_to_step_aside_to(running: &Path, version: Version) -> Result<PathBuf, UpdateError> {
    for n in 1..=NAMES_TO_STEP_ASIDE_TO {
        let name = beside(running, &format!("previous-{version}-{n}"))?;
        if std::fs::symlink_metadata(&name).is_err() {
            return Ok(name);
        }
    }

    Err(UpdateError::Unavailable)
}

/// Removes every file a swap could have left beside `running`, and answers whether none is left:
/// one that would not go is a program Windows has not finished closing.
pub(super) fn clear_beside(running: &Path) -> bool {
    let (Some(folder), Some(name)) = (running.parent(), running.file_name()) else {
        return true;
    };
    let ours = format!(".{}-", name.to_string_lossy());
    let Ok(listed) = std::fs::read_dir(folder) else {
        return true;
    };

    let mut all_gone = true;
    for entry in listed.filter_map(Result::ok) {
        let left = entry.file_name().to_string_lossy().starts_with(&ours)
            && entry.file_type().is_ok_and(|kind| !kind.is_dir());
        if left && std::fs::remove_file(entry.path()).is_err() {
            all_gone = false;
        }
    }

    all_gone
}

/// What writing beside the running file failed with, as the update reports it: a folder this copy
/// may not write is a copy it cannot replace, and anything else is this machine's trouble.
pub(super) fn written_beside(why: std::io::Error) -> UpdateError {
    match why.kind() {
        std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem => {
            UpdateError::NotOursToReplace
        }
        _ => UpdateError::Unavailable,
    }
}

/// A rename, asked again for a few seconds where Windows answers that something else has the file
/// open: a virus scanner reading a program that has just been written holds it for a moment, and so
/// does the search indexer. Elsewhere nothing holds a file so, and a rename is asked once.
fn renamed(from: &Path, to: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    const TRIES: u32 = 30;
    #[cfg(not(target_os = "windows"))]
    const TRIES: u32 = 1;

    let mut tried = 1;
    loop {
        match std::fs::rename(from, to) {
            Err(why) if tried < TRIES && held_open(&why) => {
                tried += 1;
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            answered => return answered,
        }
    }
}

/// Whether a failure is Windows saying another program has the file open: access denied, or a
/// sharing violation, `ERROR_SHARING_VIOLATION`, which `std` reports by its number alone.
fn held_open(why: &std::io::Error) -> bool {
    why.kind() == std::io::ErrorKind::PermissionDenied || why.raw_os_error() == Some(32)
}

/// A file removed when this goes out of scope, however that happens.
struct RemovedOnLeaving<'a>(&'a Path);

impl Drop for RemovedOnLeaving<'_> {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.0);
    }
}

#[cfg(test)]
mod tests;
