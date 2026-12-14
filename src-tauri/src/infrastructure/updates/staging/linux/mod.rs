//! A copy on Linux: an AppImage, replaced by the next AppImage whole, or a program a Debian package
//! installed, which the system's own installer replaces.
//!
//! **An AppImage** is the one file a person downloaded and runs. While it runs, what is inside it is
//! mounted and the program runs from there, and the AppImage names its file in `APPIMAGE` and where
//! it is mounted in `APPDIR`. What is replaced is that file, by two renames in `one_file`, and the
//! restart starts it again by the same `APPIMAGE`, which is how Tauri restarts an AppImage. Whatever
//! an AppImage starts inherits both, so a program started from inside some other AppImage has them
//! too, naming that one: the file is this copy's only while this program runs from inside the
//! folder `APPDIR` names, and only where the file is an AppImage. An AppImage says its version only
//! inside what is mounted, so the one that came down is held to being an AppImage for the kind of
//! processor this copy runs as, and the release reads the version of every one it lays out.
//!
//! **A Debian package** belongs to the system: its files are root's, and dpkg keeps the record of
//! them. The copy is one where dpkg says the running program is the package's. The package that came
//! down is held to being that package, for the same architecture, at the version it was offered as,
//! and the system's installer, `apt-get`, puts it in place as root, run by `pkexec`, which asks for
//! the password the system's own way. A person who dismisses that question has stopped the update.
//! The system's programs are named by where a Debian system keeps them, never found through `PATH`.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use lyonoyl_domain::version::Version;

use super::one_file;
use crate::infrastructure::updates::providers::Installation;
use crate::ports::updates::{Staged, UpdateError};

/// What this copy is on Linux, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Running {
    /// The AppImage file this runs from.
    AppImage(PathBuf),
    /// The Debian package the running program belongs to.
    Package(Package),
}

/// A Debian package as dpkg has it installed.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Package {
    name: String,
    architecture: String,
}

/// The system's programs a package is asked about and installed with.
struct Tools {
    /// `dpkg-query`, which says which package a file belongs to and what it was installed as.
    query: PathBuf,
    /// `dpkg-deb`, which reads what a package file says it is.
    deb: PathBuf,
    /// `pkexec`, which runs a program as root once the person has given the password.
    as_root: PathBuf,
    /// `apt-get`, which installs a package file with what it depends on.
    installer: PathBuf,
}

impl Tools {
    /// Where a Debian system keeps them.
    fn the_systems() -> Self {
        Self {
            query: PathBuf::from("/usr/bin/dpkg-query"),
            deb: PathBuf::from("/usr/bin/dpkg-deb"),
            as_root: PathBuf::from("/usr/bin/pkexec"),
            installer: PathBuf::from("/usr/bin/apt-get"),
        }
    }
}

/// How much of a file its header is read from: an ELF file's is its first sixty-four bytes, and an
/// AppImage says what it is inside them.
const A_HEADER: u64 = 64;

pub(super) fn this_copy() -> Option<Installation> {
    the_running_copy().map(|running| match running {
        Running::AppImage(_) => Installation::AppImage,
        Running::Package(_) => Installation::Deb,
    })
}

/// What this copy is, found once a run: a copy does not change what it is while it runs, and once
/// the system has replaced a package's program underneath it, the running one reads as a file that
/// was deleted rather than as the package's.
fn the_running_copy() -> Option<&'static Running> {
    static FOUND: OnceLock<Option<Running>> = OnceLock::new();

    FOUND
        .get_or_init(|| {
            let program = std::env::current_exe().ok()?;
            the_appimage(
                std::env::var_os("APPIMAGE"),
                std::env::var_os("APPDIR"),
                &program,
            )
            .map(Running::AppImage)
            .or_else(|| the_package_of(&program, &Tools::the_systems()).map(Running::Package))
        })
        .as_ref()
}

pub(super) fn swap_it_in(_beside: &Path, staged: &Staged) -> Result<(), UpdateError> {
    let download = Path::new(staged.at.as_str());

    let swapped = match the_running_copy() {
        Some(Running::AppImage(file)) => one_file::put_in_place_of(
            file,
            staged.version,
            |brought| moved_beside(download, brought, file),
            |arrived| an_appimage_for(arrived, std::env::consts::ARCH),
        ),
        Some(Running::Package(package)) => {
            installed(package, download, staged.version, &Tools::the_systems())
        }
        None => Err(UpdateError::NotOursToReplace),
    };

    // The download has done its work, whatever came of it.
    let _ = std::fs::remove_file(download);

    swapped
}

/// Clears away what an interrupted swap left beside an AppImage. Off the start's own thread: finding
/// what this copy is asks dpkg about a package's program, and the folder an AppImage is kept in can
/// be a large one. A package leaves nothing, since the system's installer clears up after itself.
pub(super) fn clear_what_an_update_left() {
    std::thread::spawn(|| {
        if let Some(Running::AppImage(file)) = the_running_copy() {
            one_file::clear_beside(file);
        }
    });
}

/// The AppImage this program runs from: the file `appimage` names, where this program runs from
/// inside the folder `appdir` names, and where that file is an AppImage and not a link to one.
fn the_appimage(
    appimage: Option<OsString>,
    appdir: Option<OsString>,
    program: &Path,
) -> Option<PathBuf> {
    let file = PathBuf::from(appimage?);
    let mounted = Path::new(&appdir?).canonicalize().ok()?;

    if !file.is_absolute() || !program.starts_with(&mounted) {
        return None;
    }
    if !std::fs::symlink_metadata(&file).ok()?.is_file() {
        return None;
    }

    an_appimage(&the_start_of(&file).ok()?).then_some(file)
}

/// The first bytes of a file, as many as a header is read from.
fn the_start_of(file: &Path) -> Result<Vec<u8>, UpdateError> {
    use std::io::Read;

    let mut header = Vec::new();
    std::fs::File::open(file)
        .and_then(|opened| opened.take(A_HEADER).read_to_end(&mut header))
        .map_err(|_| UpdateError::Unavailable)?;

    Ok(header)
}

/// The processor an ELF file holds code for, as `std::env::consts::ARCH` names it, read from its
/// header; nothing where it is not an ELF file for one of the two this application is built for.
fn an_elf_processor(header: &[u8]) -> Option<&'static str> {
    if header.get(..4)? != b"\x7fELF" {
        return None;
    }
    let machine: [u8; 2] = header.get(18..20)?.try_into().ok()?;
    // Written in the order the file says it is written in.
    let machine = match header.get(5)? {
        2 => u16::from_be_bytes(machine),
        _ => u16::from_le_bytes(machine),
    };

    match machine {
        0xb7 => Some("aarch64"),
        0x3e => Some("x86_64"),
        _ => None,
    }
}

/// Whether a file is an AppImage of the second type, which every current tool makes: an ELF file
/// with `AI` and a 2 after the ELF magic.
fn an_appimage(header: &[u8]) -> bool {
    an_elf_processor(header).is_some() && header.get(8..11) == Some(b"AI\x02".as_slice())
}

/// Whether what came down is an AppImage this copy runs: an AppImage, and one for the kind of
/// processor it runs as, which is the kind the manifest was asked for.
pub(in crate::infrastructure::updates) fn an_appimage_for(
    arrived: &Path,
    machine: &str,
) -> Result<(), UpdateError> {
    let header = the_start_of(arrived)?;

    if !an_appimage(&header) {
        return Err(UpdateError::NotOurs);
    }
    match an_elf_processor(&header) == Some(machine) {
        true => Ok(()),
        false => Err(UpdateError::NotOursToReplace),
    }
}

/// Puts the AppImage that came down at `brought`, beside the running one and with its permissions:
/// moved there where the two folders are on one volume, and copied where they are not.
fn moved_beside(download: &Path, brought: &Path, running: &Path) -> Result<(), UpdateError> {
    let permissions = std::fs::metadata(running)
        .map_err(|_| UpdateError::NotOursToReplace)?
        .permissions();

    if std::fs::rename(download, brought).is_err() {
        std::fs::copy(download, brought).map_err(one_file::written_beside)?;
    }

    std::fs::set_permissions(brought, permissions).map_err(one_file::written_beside)
}

/// The package dpkg says `program` belongs to, as dpkg has it installed, where the system has the
/// programs to replace it with as well; nothing for a program no package installed.
fn the_package_of(program: &Path, tools: &Tools) -> Option<Package> {
    // A package puts its program under `/usr`. One anywhere else was put there by hand, and dpkg is
    // not asked about it.
    if !program.starts_with("/usr") {
        return None;
    }

    let holding = said(Command::new(&tools.query).arg("--search").arg(program))?;
    let name = the_package_named(&holding, program)?;
    let architecture = said(
        Command::new(&tools.query)
            .arg("--show")
            .arg("--showformat=${Architecture}")
            .arg(&name),
    )?;
    let architecture = architecture.trim().to_owned();

    let replaceable =
        !architecture.is_empty() && tools.as_root.is_file() && tools.installer.is_file();

    replaceable.then_some(Package { name, architecture })
}

/// The one package `dpkg-query --search` names as holding `program`.
///
/// It prints a line `package: path` for each path, with every package holding a path named before
/// it, comma-separated, a package dpkg keeps one of for each architecture named with its
/// architecture after a colon, and a line opening `diversion by` where another package moved the
/// path aside. Nothing where no package holds it, or more than one.
fn the_package_named(printed: &str, program: &Path) -> Option<String> {
    let program = program.to_str()?;
    let mut holding = printed
        .lines()
        .filter(|line| !line.starts_with("diversion by "))
        .filter_map(|line| line.split_once(": "))
        .filter(|(_, path)| *path == program)
        .map(|(packages, _)| packages.trim());

    let packages = holding.next()?;
    if holding.next().is_some() || packages.contains(',') {
        return None;
    }

    let name = packages.split(':').next()?;
    (!name.is_empty()).then(|| name.to_owned())
}

/// The fields of a package as `dpkg-deb --field` prints more than one: `Name: value`, a line each.
fn the_fields(printed: &str) -> BTreeMap<&str, &str> {
    printed
        .lines()
        .filter_map(|line| line.split_once(": "))
        .map(|(name, value)| (name.trim(), value.trim()))
        .collect()
}

/// Whether the package file that came down is `package`, for its architecture, at the version
/// offered, as the file itself says.
fn the_file_is(
    package: &Package,
    file: &Path,
    offered: Version,
    tools: &Tools,
) -> Result<(), UpdateError> {
    let read = Command::new(&tools.deb)
        .arg("--field")
        .arg(file)
        .args(["Package", "Architecture", "Version"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|_| UpdateError::NotOursToReplace)?;
    // A file dpkg cannot read as a package is not the one a release lays out.
    if !read.status.success() {
        return Err(UpdateError::NotOurs);
    }
    let printed = String::from_utf8_lossy(&read.stdout);
    let fields = the_fields(&printed);

    if fields.get("Package") != Some(&package.name.as_str()) {
        return Err(UpdateError::NotOurs);
    }
    if fields.get("Architecture") != Some(&package.architecture.as_str()) {
        return Err(UpdateError::NotOursToReplace);
    }
    match fields.get("Version") == Some(&offered.to_string().as_str()) {
        true => Ok(()),
        false => Err(UpdateError::NotTheVersionOffered),
    }
}

/// Has the system install the package file that came down in place of `package`, once the file is
/// held to being it.
///
/// `apt-get` rather than dpkg itself: it waits its turn while the system's own updates hold the
/// package database, rather than refusing at once, and fetches anything the new version depends on
/// that the old one did not. Told to remove nothing: a package the new version cannot stand beside
/// is a reason to stop, never one to take away something else the person installed.
fn installed(
    package: &Package,
    file: &Path,
    offered: Version,
    tools: &Tools,
) -> Result<(), UpdateError> {
    the_file_is(package, file, offered, tools)?;

    let answered = Command::new(&tools.as_root)
        .arg(&tools.installer)
        .args([
            "install",
            "--yes",
            "--no-install-recommends",
            "--no-remove",
            "-o",
            "DPkg::Lock::Timeout=300",
        ])
        .arg(file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|_| UpdateError::NotOursToReplace)?;

    match answered.code() {
        Some(0) => Ok(()),
        // What `pkexec` answers when the person dismissed its question.
        Some(126) => Err(UpdateError::Stopped),
        // Not allowed, no way to ask, or the installer refused.
        _ => Err(UpdateError::NotOursToReplace),
    }
}

/// What a program printed, where it ran and answered that it succeeded.
fn said(command: &mut Command) -> Option<String> {
    let output = command
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;

    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests;
