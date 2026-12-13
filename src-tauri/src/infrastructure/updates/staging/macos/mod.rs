//! Putting a version that came down in place of a copy on a Mac: the application bundle.
//!
//! **Two locks, and the second is the one a stolen key does not open.** The first is the seal,
//! checked before anything is written. The second is asked here: the bundle that came down must
//! satisfy the same designated requirement as the copy it would replace — the same bundle
//! identifier, signed by the same team, through the same certificate authority. Somebody holding
//! this project's signing key alone gets an archive that is refused at the door; they would need
//! Apple's half as well.
//!
//! **What is replaced is the running application, at the path it is running from.** Not a path from
//! a manifest, not a path from a setting — `current_exe`, walked up to the bundle it sits in. A
//! path that came from outside is a path an attacker chooses.

use std::path::{Path, PathBuf};

use super::{fed_at_most, UNPACKS_TO_AT_MOST};
use crate::infrastructure::updates::providers::Installation;
use crate::infrastructure::updates::what_it_keeps;
use crate::ports::updates::{Staged, UpdateError};

/// A copy on a Mac is the bundle it runs from, where it runs from one: a binary run straight out
/// of `target` is not one an update replaces.
pub(super) fn this_copy() -> Option<Installation> {
    the_bundle_this_is_running_from()
        .ok()
        .map(|_| Installation::Mac)
}

/// Nothing a swap here leaves behind outlives it: the old bundle is gone before the swap answers.
pub(super) fn clear_what_an_update_left() {}

/// Puts a staged version in place of the running one.
///
/// `beside` is where this application keeps its files, which is where the archive is opened unless
/// the running copy is on another volume.
pub(super) fn swap_it_in(beside: &Path, staged: &Staged) -> Result<(), UpdateError> {
    let running = the_bundle_this_is_running_from()?;

    put_in_place_of(&running, beside, staged, on_one_volume, |arrived| {
        // The second lock, asked of the tree nothing else could have written and before a single
        // file moves.
        the_identity_must_match(&running, arrived)?;

        // And that it is the version somebody was offered. The manifest is signed and names both
        // the version and where the archive is, so the two agree unless the release process
        // uploaded the wrong file — which is a mistake rather than an attack, and is exactly the
        // mistake that would otherwise install a version nobody was shown.
        the_version_must_be_the_one_offered(arrived, staged)?;

        // And that this Mac runs it at all. The manifest says which kind of Mac an archive is for
        // and nothing about which system, and a bundle this Mac will not open, put where the
        // application was, is a person left with no mail client.
        it_runs_on_this_mac(arrived)
    })
}

/// The swap, with what the bundle that came down has to pass and whether two folders are on one
/// volume handed in, so the order it keeps can be held by a test that has no certificate to sign
/// with and one disk to write on.
///
/// **The archive is opened where this application keeps its own files**, when that folder is on the
/// volume the running copy is on. That folder is this person's alone, and whatever an archive left
/// in it — refused, or cut short by the application quitting halfway — is cleared on the way out or
/// the next time an archive is opened, and is never in the folder the applications are in. The
/// bundle goes beside the running copy only once it has passed, and only by renaming it there:
/// across volumes that would be a copy, and a copy of an application bundle is a moment where half
/// of it is in place. **A copy on another volume** — a home folder moved to another disk, an
/// application kept on one — **has its archive opened beside it instead**, in a hidden folder
/// cleared the same way, so the bundle that passes is renamed into place there as well.
fn put_in_place_of(
    running: &Path,
    beside: &Path,
    staged: &Staged,
    one_volume: impl FnOnce(&Path, &Path) -> bool,
    admitted: impl FnOnce(&Path) -> Result<(), UpdateError>,
) -> Result<(), UpdateError> {
    let next_to_it = running.parent().ok_or(UpdateError::NotOursToReplace)?;
    let waiting = what_it_keeps::the_folder(beside)?;

    let (unpacked, cannot_write) = match one_volume(&waiting, next_to_it) {
        true => (waiting.join("unpacked"), UpdateError::Unavailable),
        // A folder beside the running copy that cannot be written is a copy this one cannot
        // replace, as the swap below would find.
        false => (
            next_to_it.join(".lyonoyl-unpacked"),
            UpdateError::NotOursToReplace,
        ),
    };
    let _ = std::fs::remove_dir_all(&unpacked);
    std::fs::create_dir_all(&unpacked).map_err(|_| cannot_write)?;
    // Gone on every way out, refused or not.
    let _cleared = ClearedOnLeaving(&unpacked);

    // The archive has done its work once it is unpacked, whatever comes after.
    let opened = unpack(Path::new(staged.at.as_str()), &unpacked, UNPACKS_TO_AT_MOST);
    let _ = std::fs::remove_file(staged.at.as_str());
    opened?;

    let arrived = one_bundle_inside(&unpacked)?;
    admitted(&arrived)?;

    // Beside the running copy now, under a name nobody opens, so the swap below is two renames in
    // one folder.
    let brought = next_to_it.join(format!(".lyonoyl-{}", staged.version));
    let _ = std::fs::remove_dir_all(&brought);
    std::fs::rename(&arrived, &brought).map_err(|why| match why.kind() {
        std::io::ErrorKind::CrossesDevices | std::io::ErrorKind::PermissionDenied => {
            UpdateError::NotOursToReplace
        }
        _ => UpdateError::Unavailable,
    })?;
    // Gone if the swap below does not take it, and nothing to clear once it has.
    let _brought_cleared = ClearedOnLeaving(&brought);

    // The old one is kept until the new one is in place, and only then thrown away. A swap that
    // deletes first is a swap that leaves nothing at all when the second half fails.
    let stepped_aside = next_to_it.join(format!(".lyonoyl-previous-{}", staged.version));
    let _ = std::fs::remove_dir_all(&stepped_aside);
    std::fs::rename(running, &stepped_aside).map_err(|_| UpdateError::NotOursToReplace)?;

    if let Err(why) = std::fs::rename(&brought, running) {
        let _ = std::fs::rename(&stepped_aside, running);
        return Err(match why.kind() {
            std::io::ErrorKind::PermissionDenied => UpdateError::NotOursToReplace,
            _ => UpdateError::Unavailable,
        });
    }

    let _ = std::fs::remove_dir_all(&stepped_aside);

    Ok(())
}

/// A directory removed when this goes out of scope, however that happens.
struct ClearedOnLeaving<'a>(&'a Path);

impl Drop for ClearedOnLeaving<'_> {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0);
    }
}

/// Whether two folders are on one volume, so a rename from one to the other moves a name rather
/// than failing. Not known is not one: the folder beside the running copy is the one a rename into
/// its place always reaches.
fn on_one_volume(one: &Path, other: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;

    match (std::fs::metadata(one), std::fs::metadata(other)) {
        (Ok(one), Ok(other)) => one.dev() == other.dev(),
        _ => false,
    }
}

/// The application bundle the running process is inside: the one an update replaces, and the one
/// a restart opens again.
pub(crate) fn the_bundle_this_is_running_from() -> Result<PathBuf, UpdateError> {
    let running = std::env::current_exe().map_err(|_| UpdateError::NotOursToReplace)?;

    // `…/Lyonoyl Mail.app/Contents/MacOS/lyonoyl`, so the bundle is three levels up. A binary that
    // is not inside one is a development build run straight out of `target`, and there is nothing
    // there to replace.
    let bundle = running
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .ok_or(UpdateError::NotOursToReplace)?;

    match bundle.extension().is_some_and(|what| what == "app") {
        true => Ok(bundle.to_path_buf()),
        false => Err(UpdateError::NotOursToReplace),
    }
}

/// The one bundle an archive unpacked to: the only thing at its top named like one, and a folder.
///
/// A folder and not a link to one. `file_type` does not follow a link, and a link named like a
/// bundle is how an archive would point every check at one place and the swap at another: the
/// checks follow it to whatever it names, and the rename puts the link itself where the
/// application was.
pub(in crate::infrastructure::updates) fn one_bundle_inside(
    unpacked: &Path,
) -> Result<PathBuf, UpdateError> {
    let mut found = std::fs::read_dir(unpacked)
        .map_err(|_| UpdateError::Unavailable)?
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|what| what == "app"));

    let one = found.next().ok_or(UpdateError::NotOurs)?;

    // An archive holding two is an archive nobody here made.
    if found.next().is_some() {
        return Err(UpdateError::NotOurs);
    }

    match one.file_type() {
        Ok(kind) if kind.is_dir() => Ok(one.path()),
        _ => Err(UpdateError::NotOurs),
    }
}

/// Whether the bundle that came down is the version it was offered as.
pub(in crate::infrastructure::updates) fn the_version_must_be_the_one_offered(
    arrived: &Path,
    staged: &Staged,
) -> Result<(), UpdateError> {
    let carried = what_the_bundle_says(arrived, "CFBundleShortVersionString")
        .map_err(|_| UpdateError::NotTheVersionOffered)?
        .unwrap_or_default();

    match carried == staged.version.to_string() {
        true => Ok(()),
        false => Err(UpdateError::NotTheVersionOffered),
    }
}

/// What a bundle's property list says under `key`, or nothing where it says nothing.
///
/// Asked of the system rather than read out of the file by hand: the answer is exact, and a reader
/// of this project's own writing that guessed at the shape of a property list would be one more
/// thing to get right for no gain. Refused only where the system could not be asked at all.
fn what_the_bundle_says(bundle: &Path, key: &str) -> Result<Option<String>, UpdateError> {
    let said = std::process::Command::new("/usr/bin/defaults")
        .arg("read")
        .arg(bundle.join("Contents").join("Info"))
        .arg(key)
        .output()
        .map_err(|_| UpdateError::NotOursToReplace)?;

    Ok(said
        .status
        .success()
        .then(|| String::from_utf8_lossy(&said.stdout).trim().to_owned()))
}

/// The oldest system a bundle runs on, as a copy running as `machine` reads it out of the bundle:
/// what its property list asks for, or what the code for that kind of processor was built for,
/// whichever is newer. Nothing where neither names one.
///
/// Refused where the bundle holds no code for `machine`, or says something about either that
/// cannot be read: a bundle this copy cannot tell runs here is not one it puts in its own place.
/// The release step asks the same of every archive before it is published.
pub(in crate::infrastructure::updates) fn the_system_it_needs(
    arrived: &Path,
    machine: &str,
) -> Result<Option<SystemVersion>, UpdateError> {
    let asks_for = match what_the_bundle_says(arrived, "LSMinimumSystemVersion")? {
        Some(written) => Some(SystemVersion::read(&written).ok_or(UpdateError::NotOursToReplace)?),
        None => None,
    };

    // A name inside the bundle's own folder for code, and nothing that leaves it.
    let executable = what_the_bundle_says(arrived, "CFBundleExecutable")?
        .filter(|name| !name.is_empty() && name != "." && name != ".." && !name.contains('/'))
        .ok_or(UpdateError::NotOursToReplace)?;

    let mut code = std::fs::File::open(arrived.join("Contents").join("MacOS").join(executable))
        .map_err(|_| UpdateError::NotOursToReplace)?;
    let code = the_code_for(&mut code, machine).ok_or(UpdateError::NotOursToReplace)?;

    Ok(asks_for.max(code.built_for))
}

/// Whether the bundle that came down runs on this Mac: a system at least as new as the one it
/// needs, and code for the kind of processor this copy runs as.
///
/// The kind is this copy's own rather than the machine's, because it is the one the manifest was
/// asked for: a copy running translated asks for, and is given, the archive of the kind it runs as.
fn it_runs_on_this_mac(arrived: &Path) -> Result<(), UpdateError> {
    let Some(needs) = the_system_it_needs(arrived, std::env::consts::ARCH)? else {
        return Ok(());
    };

    match this_macs_version().is_some_and(|this_mac| needs <= this_mac) {
        true => Ok(()),
        false => Err(UpdateError::NotOursToReplace),
    }
}

/// The version of macOS this Mac runs, as the system says it.
fn this_macs_version() -> Option<SystemVersion> {
    let said = std::process::Command::new("/usr/bin/sw_vers")
        .arg("-productVersion")
        // Set, it makes the system answer with the version software too old to read a newer one
        // expects, rather than with the one it is.
        .env_remove("SYSTEM_VERSION_COMPAT")
        .output()
        .ok()?;

    match said.status.success() {
        true => SystemVersion::read(&String::from_utf8_lossy(&said.stdout)),
        false => None,
    }
}

/// A version of macOS, as a property list, the system or an executable's header names one. Ordered
/// part by part, so comparing two is comparing the systems.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::infrastructure::updates) struct SystemVersion(u32, u32, u32);

impl SystemVersion {
    /// One to three numbers between dots, the way `LSMinimumSystemVersion` and `sw_vers` write
    /// one: `11`, `10.15`, `15.6.1`. Anything else is not read as a version.
    fn read(written: &str) -> Option<Self> {
        let parts = written
            .trim()
            .split('.')
            .map(
                |part| match !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()) {
                    true => part.parse::<u32>().ok(),
                    false => None,
                },
            )
            .collect::<Option<Vec<u32>>>()?;

        match parts[..] {
            [major] => Some(Self(major, 0, 0)),
            [major, minor] => Some(Self(major, minor, 0)),
            [major, minor, patch] => Some(Self(major, minor, patch)),
            _ => None,
        }
    }

    /// As a Mach-O load command packs one: the major version in the top sixteen bits, then a byte
    /// each for the minor version and the patch.
    fn packed(packed: u32) -> Self {
        Self(packed >> 16, (packed >> 8) & 0xff, packed & 0xff)
    }
}

/// What an executable's header says about the code in it for one kind of processor.
#[derive(Debug, PartialEq, Eq)]
struct Code {
    /// The oldest system it was built for, where its load commands say.
    built_for: Option<SystemVersion>,
}

/// The code in an executable that a copy running as `machine` — `aarch64` or `x86_64`, as
/// `std::env::consts::ARCH` names them — would run, read from the executable's own header.
///
/// Nothing where it holds no such code, or where what is there does not read as a Mach-O header. A
/// thin file holds one kind; a universal one holds a table of slices, one per kind, each with a
/// header of its own. Nothing past the headers is read.
fn the_code_for(
    executable: &mut (impl std::io::Read + std::io::Seek),
    machine: &str,
) -> Option<Code> {
    use mach_o::{be_u32, be_u64, Kind, FAT_MAGIC, FAT_MAGIC_64, MOST_SLICES};
    use std::io::SeekFrom;

    let wanted = Kind::for_machine(machine)?;

    let magic = be_u32(executable)?;
    if magic != FAT_MAGIC && magic != FAT_MAGIC_64 {
        executable.seek(SeekFrom::Start(0)).ok()?;
        return mach_o::the_slice_here(executable, wanted);
    }

    let slices = be_u32(executable)?;
    if slices > MOST_SLICES {
        return None;
    }

    let mut found = None;
    for _ in 0..slices {
        let (cputype, cpusubtype) = (be_u32(executable)?, be_u32(executable)?);
        let offset = match magic == FAT_MAGIC_64 {
            true => be_u64(executable)?,
            false => u64::from(be_u32(executable)?),
        };
        // What is left of the entry: its size and alignment, and on the wide table a reserved word.
        let rest = match magic == FAT_MAGIC_64 {
            true => 16,
            false => 8,
        };
        executable.seek(SeekFrom::Current(rest)).ok()?;

        if found.is_none() && wanted.is(cputype, cpusubtype) {
            found = Some(offset);
        }
    }

    executable.seek(SeekFrom::Start(found?)).ok()?;
    mach_o::the_slice_here(executable, wanted)
}

/// The few numbers a Mach-O header is read by, as `<mach-o/loader.h>`, `<mach-o/fat.h>` and
/// `<mach/machine.h>` name them, and the reading of one slice's header.
mod mach_o {
    use std::io::Read;

    use super::{Code, SystemVersion};

    /// A universal file's table, with 32-bit and with 64-bit offsets. Written big-endian.
    pub(super) const FAT_MAGIC: u32 = 0xcafe_babe;
    pub(super) const FAT_MAGIC_64: u32 = 0xcafe_babf;
    /// A 64-bit slice, written in the order of the processor it is for, which on a Mac is
    /// little-endian.
    const MH_MAGIC_64: u32 = 0xfeed_facf;

    const CPU_TYPE_X86_64: u32 = 0x0100_0007;
    const CPU_TYPE_ARM64: u32 = 0x0100_000c;
    /// The top byte of a subtype holds capabilities rather than a kind.
    const CPU_SUBTYPE_MASK: u32 = 0xff00_0000;
    const CPU_SUBTYPE_X86_64_ALL: u32 = 3;
    const CPU_SUBTYPE_ARM64_ALL: u32 = 0;
    const CPU_SUBTYPE_ARM64_V8: u32 = 1;

    const LC_VERSION_MIN_MACOSX: u32 = 0x24;
    const LC_BUILD_VERSION: u32 = 0x32;
    const PLATFORM_MACOS: u32 = 1;

    /// More slices than any universal file holds, and more load-command bytes than any executable
    /// carries: a header claiming either is not read on.
    pub(super) const MOST_SLICES: u32 = 16;
    const MOST_COMMAND_BYTES: u32 = 4 * 1024 * 1024;

    /// A kind of code a copy can run as.
    #[derive(Debug, Clone, Copy)]
    pub(super) enum Kind {
        Arm64,
        X86_64,
    }

    impl Kind {
        pub(super) fn for_machine(machine: &str) -> Option<Self> {
            match machine {
                "aarch64" => Some(Self::Arm64),
                "x86_64" => Some(Self::X86_64),
                _ => None,
            }
        }

        /// Whether a header's processor type and subtype are this kind. `arm64e` is not `arm64`,
        /// nor `x86_64h` `x86_64`: a release is built as the plain kind, and the release step asks
        /// for it by that name.
        pub(super) fn is(self, cputype: u32, cpusubtype: u32) -> bool {
            let subtype = cpusubtype & !CPU_SUBTYPE_MASK;
            match self {
                Self::Arm64 => {
                    cputype == CPU_TYPE_ARM64
                        && matches!(subtype, CPU_SUBTYPE_ARM64_ALL | CPU_SUBTYPE_ARM64_V8)
                }
                Self::X86_64 => cputype == CPU_TYPE_X86_64 && subtype == CPU_SUBTYPE_X86_64_ALL,
            }
        }
    }

    /// The slice whose header starts where `executable` stands: its own header has to name the
    /// kind wanted, and its load commands say which system it was built for, where they say.
    pub(super) fn the_slice_here(executable: &mut impl Read, wanted: Kind) -> Option<Code> {
        let mut header = [0u8; 32];
        executable.read_exact(&mut header).ok()?;
        let word = |at: usize| le_u32(&header, at);

        if word(0)? != MH_MAGIC_64 || !wanted.is(word(4)?, word(8)?) {
            return None;
        }

        let (commands, size) = (word(16)?, word(20)?);
        if size > MOST_COMMAND_BYTES {
            return None;
        }
        let mut table = vec![0u8; size as usize];
        executable.read_exact(&mut table).ok()?;

        let mut at = 0usize;
        let mut built_for = None;
        for _ in 0..commands {
            // One command, read within its own length and no further.
            let length = le_u32(&table, at + 4)? as usize;
            let command = table.get(at..at + length).filter(|_| length >= 8)?;

            match le_u32(command, 0)? {
                LC_BUILD_VERSION if le_u32(command, 8)? == PLATFORM_MACOS => {
                    built_for = Some(SystemVersion::packed(le_u32(command, 12)?));
                }
                LC_VERSION_MIN_MACOSX => {
                    built_for = Some(SystemVersion::packed(le_u32(command, 8)?));
                }
                _ => {}
            }
            at += length;
        }

        Some(Code { built_for })
    }

    fn le_u32(bytes: &[u8], at: usize) -> Option<u32> {
        Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
    }

    pub(super) fn be_u32(from: &mut impl Read) -> Option<u32> {
        let mut word = [0u8; 4];
        from.read_exact(&mut word).ok()?;
        Some(u32::from_be_bytes(word))
    }

    pub(super) fn be_u64(from: &mut impl Read) -> Option<u64> {
        let mut word = [0u8; 8];
        from.read_exact(&mut word).ok()?;
        Some(u64::from_be_bytes(word))
    }
}

/// Whether what came down is the same application as the one it would replace.
///
/// **Asked of the signature, not of what the signature says about itself.** The running copy's
/// designated requirement — its bundle identifier, its team, and Apple's certificate authority above
/// both — is read off the running copy, and the bundle that came down has to meet it: `codesign`
/// checks every file the arrived bundle's signature seals, and the certificates it was made with,
/// against that requirement. Two requirements compared as text prove nothing, because the text is
/// something a signer writes. A bundle signed ad hoc carries this application's requirement word for
/// word when it is told to, and so does a genuine bundle whose executable was changed after it was
/// signed; both pass a comparison, and both are refused here.
pub(in crate::infrastructure::updates) fn the_identity_must_match(
    running: &Path,
    arrived: &Path,
) -> Result<(), UpdateError> {
    let requirement = the_requirement_of(running)?;

    if !an_update_can_be_held_to(&requirement) {
        return Err(UpdateError::NotOursToReplace);
    }

    it_meets(arrived, &requirement)
}

/// Whether the running copy's requirement is one an update can be held to.
///
/// Apple's certificate authority at its root and, where any developer's certificate would do, one
/// team's in particular. A copy signed ad hoc carries a requirement naming the hash of its own
/// build, which names no authority and which nothing else ever meets. One naming only an identifier,
/// or Apple without a team, is met by somebody else's signature and leaves the seal standing alone.
/// Either way the copy is not one an update replaces. Read off the text as `codesign` prints it,
/// which is enough for what it guards: a release signed by mistake under something weaker.
fn an_update_can_be_held_to(requirement: &str) -> bool {
    let apples = requirement.contains("anchor apple");
    let any_developer = requirement.contains("anchor apple generic");
    let one_team = requirement.contains("certificate leaf[subject.OU]");

    apples && (!any_developer || one_team)
}

/// Whether a bundle's signature holds over every file it seals, and meets `requirement`.
fn it_meets(bundle: &Path, requirement: &str) -> Result<(), UpdateError> {
    // The leading `=` makes the argument the requirement itself rather than a file holding one.
    // `--strict` refuses what a lenient reading lets past — a link inside the bundle that points out
    // of it among them — and `--deep` reaches the code nested inside the bundle.
    let verified = std::process::Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict", "-R"])
        .arg(format!("={requirement}"))
        .arg("--")
        .arg(bundle)
        .output()
        .map_err(|_| UpdateError::NotOursToReplace)?;

    match verified.status.success() {
        true => Ok(()),
        false => Err(UpdateError::NotOurs),
    }
}

/// The designated requirement a bundle's signature carries, as `codesign` prints it.
fn the_requirement_of(bundle: &Path) -> Result<String, UpdateError> {
    let said = std::process::Command::new("/usr/bin/codesign")
        .args(["-d", "-r-", "--"])
        .arg(bundle)
        .output()
        .map_err(|_| UpdateError::NotOursToReplace)?;

    let printed =
        String::from_utf8_lossy(&said.stdout).to_string() + &String::from_utf8_lossy(&said.stderr);

    printed
        .lines()
        .find_map(|line| line.split_once("designated =>"))
        .map(|(_, rule)| rule.trim().to_owned())
        .ok_or(UpdateError::NotOursToReplace)
}

/// Unpacks a gzipped tar into `into`, refusing anything that would write outside it and an archive
/// that unpacks to more than `at_most` bytes.
///
/// The gzip is opened here and `tar` is handed the stream through a pipe this process holds, so
/// what it unpacks is counted as it goes — and an application that quits, or is stopped any other
/// way, takes the pipe with it: the `tar` it started reads the end of the stream and stops, rather
/// than carrying on writing into a folder nobody will look at again.
pub(in crate::infrastructure::updates) fn unpack(
    archive: &Path,
    into: &Path,
    at_most: u64,
) -> Result<(), UpdateError> {
    use std::process::{Command, Stdio};

    let compressed = std::fs::File::open(archive).map_err(|_| UpdateError::Unavailable)?;
    let mut stream = flate2::read::GzDecoder::new(std::io::BufReader::new(compressed));

    // `--strip-components` is deliberately absent: the archive holds one bundle at its top and
    // nothing above it, and stripping would let an archive with a different shape put its contents
    // somewhere this did not mean. `-P` is absent too, so an absolute path inside is refused rather
    // than honoured.
    let mut tar = Command::new("/usr/bin/tar")
        .arg("-xf")
        .arg("-")
        .arg("-C")
        .arg(into)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| UpdateError::Unavailable)?;

    let mut pipe = tar.stdin.take();
    let fed = match pipe.as_mut() {
        Some(pipe) => fed_at_most(&mut stream, pipe, at_most),
        None => Err(UpdateError::Unavailable),
    };
    // A stream refused halfway is not left for `tar` to finish on its own: it is stopped while the
    // pipe is still open, before it can read the end of the stream and close off the file it was
    // writing as though it were whole.
    if fed.is_err() {
        let _ = tar.kill();
    }
    // Closing the pipe is what tells `tar` the stream is over.
    drop(pipe);
    let unpacked = tar.wait().map_err(|_| UpdateError::Unavailable)?;
    fed?;

    // The archive's seal and its digest held before it got here, so one that will not unpack is
    // this machine's trouble — a full disk, a folder it cannot write — and not somebody else's file.
    match unpacked.success() {
        true => Ok(()),
        false => Err(UpdateError::Unavailable),
    }
}

#[cfg(test)]
mod tests;
