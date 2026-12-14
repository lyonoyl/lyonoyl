//! A copy on Windows: the program Windows's installer laid out, the one file of it that changes from
//! one version to the next.
//!
//! **What is replaced is the running program, where it runs from**: `current_exe`, and only where
//! the installer's `uninstall.exe` is beside it, which tells a program the installer laid out from a
//! build run out of `target` or a copy put somewhere by hand. A release carries the program gzipped
//! beside the installer. It is written out beside the running one, held to being a program for the
//! kind of processor this copy runs as, at the version it was offered as, and swapped in by two
//! renames in `one_file`. Windows lets a running program's file be renamed and not removed, so the
//! old one is cleared away as the new one starts.
//!
//! **Windows's list of installed programs follows the program.** It shows the version the installer
//! wrote under the program's entry, and a swap writes the new one there, where the installer wrote
//! one.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use lyonoyl_domain::version::Version;

use super::{fed_at_most, one_file, UNPACKS_TO_AT_MOST};
use crate::infrastructure::updates::providers::Installation;
use crate::ports::updates::{Staged, UpdateError};

/// Where the installer writes the program down for Windows's list of installed programs: under the
/// product's name, which `tauri.conf.json` gives it, in the current user's part of the registry,
/// since it installs for the person running it.
const ITS_ENTRY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Lyonoyl Mail";

/// How many times the start asks to clear away the old program, and how long apart: the copy that
/// started this one has quit by the second time, whatever it was still doing at the first.
const TRIES_TO_CLEAR: u32 = 5;
const BETWEEN_TRIES: std::time::Duration = std::time::Duration::from_secs(2);

pub(super) fn this_copy() -> Option<Installation> {
    the_running_program().map(|_| Installation::Windows)
}

/// The program this runs as, where the installer laid it out, found once a run.
fn the_running_program() -> Option<&'static Path> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();

    FOUND
        .get_or_init(|| {
            std::env::current_exe()
                .ok()
                .filter(|program| laid_out_by_the_installer(program))
        })
        .as_deref()
}

/// Whether `program` is one Windows's installer laid out: a program, with the installer's
/// `uninstall.exe` beside it.
fn laid_out_by_the_installer(program: &Path) -> bool {
    program
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
        && program
            .parent()
            .is_some_and(|folder| folder.join("uninstall.exe").is_file())
}

pub(super) fn swap_it_in(_beside: &Path, staged: &Staged) -> Result<(), UpdateError> {
    let download = Path::new(staged.at.as_str());

    let swapped = match the_running_program() {
        Some(running) => one_file::put_in_place_of(
            running,
            staged.version,
            |brought| ungzipped(download, brought, UNPACKS_TO_AT_MOST),
            |arrived| a_program_for(arrived, std::env::consts::ARCH, staged.version),
        ),
        None => Err(UpdateError::NotOursToReplace),
    };

    // The download has done its work, whatever came of it.
    let _ = std::fs::remove_file(download);
    swapped?;

    the_list_of_programs_says(staged.version);

    Ok(())
}

/// Clears away the program an update left beside this one, which Windows would not let go while
/// the copy that put it there ran. Off the start's own thread, and asked again for a few seconds,
/// since that copy may still be on its way out as this one starts.
pub(super) fn clear_what_an_update_left() {
    let Some(running) = the_running_program() else {
        return;
    };

    std::thread::spawn(move || {
        for _ in 0..TRIES_TO_CLEAR {
            if one_file::clear_beside(running) {
                return;
            }
            std::thread::sleep(BETWEEN_TRIES);
        }
    });
}

/// Writes out the program a gzip holds, refusing one that holds more than `at_most` bytes.
pub(in crate::infrastructure::updates) fn ungzipped(
    download: &Path,
    into: &Path,
    at_most: u64,
) -> Result<(), UpdateError> {
    let compressed = std::fs::File::open(download).map_err(|_| UpdateError::Unavailable)?;
    let mut stream = flate2::read::GzDecoder::new(std::io::BufReader::new(compressed));
    let mut program = std::fs::File::create_new(into).map_err(one_file::written_beside)?;

    fed_at_most(&mut stream, &mut program, at_most)?;

    program.sync_all().map_err(|_| UpdateError::Unavailable)
}

/// Whether what came down is a program this copy runs, at the version it was offered as: a
/// Windows program, for the kind of processor this copy runs as, which is the kind the manifest
/// was asked for.
pub(in crate::infrastructure::updates) fn a_program_for(
    arrived: &Path,
    machine: &str,
    offered: Version,
) -> Result<(), UpdateError> {
    let program = std::fs::read(arrived).map_err(|_| UpdateError::Unavailable)?;

    match a_programs_processor(&program) {
        None => return Err(UpdateError::NotOurs),
        Some(held) if held != machine => return Err(UpdateError::NotOursToReplace),
        Some(_) => {}
    }

    match the_version_it_says(&program) == Some(offered.to_string()) {
        true => Ok(()),
        false => Err(UpdateError::NotTheVersionOffered),
    }
}

/// The processor a Windows program holds code for, as `std::env::consts::ARCH` names it, read from
/// its header; nothing where it is not a program for one of the two this application is built for.
fn a_programs_processor(program: &[u8]) -> Option<&'static str> {
    if program.get(..2)? != b"MZ" {
        return None;
    }
    // Where the program's own header is, which the old one written first says.
    let at = u32::from_le_bytes(program.get(0x3c..0x40)?.try_into().ok()?) as usize;
    if program.get(at..at.checked_add(4)?)? != b"PE\0\0" {
        return None;
    }
    let machine = u16::from_le_bytes(program.get(at + 4..at + 6)?.try_into().ok()?);

    match machine {
        0xaa64 => Some("aarch64"),
        0x8664 => Some("x86_64"),
        _ => None,
    }
}

/// The product version a Windows program's version resource names, or nothing.
///
/// The resource writes its keys and values in UTF-16, each key ended by a null and padded with
/// nulls to a four-byte boundary before its value, so the value is read after the key and whatever
/// nulls follow it. The first value that reads as a version is the one; the release reads its
/// programs the same way.
fn the_version_it_says(program: &[u8]) -> Option<String> {
    let key: Vec<u8> = "ProductVersion\0"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    let two_nulls = |at: usize| program.get(at..at + 2) == Some([0u8, 0].as_slice());

    let mut from = 0;
    while let Some(found) = program
        .get(from..)?
        .windows(key.len())
        .position(|here| here == key.as_slice())
    {
        let mut start = from + found + key.len();
        while two_nulls(start) {
            start += 2;
        }
        let mut end = start;
        while end + 1 < program.len() && !two_nulls(end) {
            end += 2;
        }

        let value: Vec<u16> = program[start..end]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        if let Ok(value) = String::from_utf16(&value) {
            if reads_as_a_version(&value) {
                return Some(value);
            }
        }

        from += found + 2;
    }

    None
}

/// Two to four numbers between dots, as a program's version is written.
fn reads_as_a_version(written: &str) -> bool {
    let parts: Vec<&str> = written.split('.').collect();

    (2..=4).contains(&parts.len())
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
}

/// Writes the new version into the program's entry in Windows's list of installed programs, where
/// the installer made one: added anywhere else, it would list a program nobody installed. As much
/// as the system allows, and nothing said when it does not: the program is in place either way.
fn the_list_of_programs_says(version: Version) {
    let registry = the_systems_folder().join("reg.exe");

    let listed =
        quietly(Command::new(&registry).args(["query", ITS_ENTRY, "/v", "DisplayVersion"]))
            .status()
            .is_ok_and(|status| status.success());

    if listed {
        let _ = quietly(
            Command::new(&registry)
                .args([
                    "add",
                    ITS_ENTRY,
                    "/v",
                    "DisplayVersion",
                    "/t",
                    "REG_SZ",
                    "/d",
                ])
                .arg(version.to_string())
                .arg("/f"),
        )
        .status();
    }
}

/// Where Windows keeps its own programs, never found through `PATH`.
fn the_systems_folder() -> PathBuf {
    std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("System32")
}

/// One of the system's programs, started with nothing to read or write and without the console
/// window Windows opens for a program started from one that has none.
fn quietly(command: &mut Command) -> &mut Command {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;

        /// `CREATE_NO_WINDOW`, as `<winbase.h>` names it.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }

    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
}

#[cfg(test)]
mod tests;
