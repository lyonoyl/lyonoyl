//! A release, asked about before any copy is told of it, by the code every copy that reads it runs.
//!
//! **Ignored in an ordinary run**, because on a machine that has not just made a release there is
//! nothing to ask about. Two questions, each started by the script that needs the answer.
//!
//! [`every_copy_takes_the_release_on_this_disk`] is asked by `scripts/release/update.sh` once it has
//! made the release's files, the manifests and their seals, and before it says what to publish.
//! What it refuses is what every installed copy would refuse — a manifest whose shape or size a copy
//! does not read, a seal that does not hold, an archive that is not the one the manifest names, not
//! of the version it is offered as, or not named for the kind of copy and the processor it is for —
//! and what somebody downloading by hand would find wrong: a file the sums leave out, a sum that
//! does not hold, a seal over other sums, a file that is neither one a manifest offers nor the
//! installer beside one. Found here, once, rather than by every copy at the same moment after it
//! was published.
//!
//! [`every_place_holds_the_release`] is asked by `scripts/release/check-published.sh` once the
//! files are published: every file of the release brought back from each place the project
//! publishes to, through the providers every copy asks with, held to the sums this machine sealed,
//! and whether each place hands over each manifest made here yet. The manifests are what tell
//! copies a release is out, so they go out last, once this says every place holds every file.
//!
//! **What it cannot ask is the copies already out there.** The application inside a Mac's archive
//! is held to the signing requirement of the one it was packed from; a release signed under another
//! identifier or another team passes here, and every Mac installed before it refuses it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lyonoyl_domain::version::Version;

use super::providers::{the_projects_providers, Installation, Sealed, UpdateProvider};
use super::staging;
use super::the_manifest::{self, a_plain_name, LARGEST, LONGEST};
use super::the_seal::{what_the_seal_says, TheKey};
use crate::infrastructure::net::TransportPolicy;
use crate::ports::updates::{Offered, Staged, Token, UpdateError};

/// The file every other file of a release is named in, with what it hashes to.
const SUMS: &str = "SHA256SUMS";

/// What the release script set, or a failure naming what it did not.
fn given(name: &str) -> String {
    std::env::var(name)
        .unwrap_or_else(|_| panic!("{name} is not set: a release script starts this, and sets it"))
}

#[test]
#[ignore = "asks about a release this machine has just made; started by scripts/release/update.sh"]
fn every_copy_takes_the_release_on_this_disk() {
    let public = given("LYONOYL_RELEASE_PUBKEY");
    let key = TheKey::written_as(&public).expect("the update key's public half");
    let manifests = PathBuf::from(given("LYONOYL_RELEASE_MANIFESTS"));
    let files = PathBuf::from(given("LYONOYL_RELEASE_FILES"));

    // The release's files, before anything is unpacked: what somebody downloading by hand checks,
    // and the folder each archive below is read from.
    let sums = std::fs::read_to_string(files.join(SUMS)).expect("the sums");
    let over_the_sums =
        std::fs::read_to_string(sealed_by(&files.join(SUMS))).expect("the seal over the sums");
    what_the_seal_says(&key, sums.as_bytes(), &over_the_sums)
        .expect("the seal over the sums holds");
    let named = the_sums(&sums).unwrap_or_else(|why| panic!("{SUMS}: {why}"));
    let on_disk = the_files_in(&files);
    the_sums_name_every_file(&named, &on_disk).unwrap_or_else(|why| panic!("{why}"));
    for (name, digest) in &named {
        let bytes = std::fs::read(files.join(name)).expect("a file the sums name");
        assert_eq!(
            &hashed(&bytes),
            digest,
            "{name} does not hash to what {SUMS} says"
        );
    }

    // Each manifest in the folder of the kind of copy it is for, and nothing else in the folder:
    // whatever is there is published where copies ask.
    let written = the_manifests_in(&manifests).unwrap_or_else(|why| panic!("{why}"));
    assert!(
        !written.is_empty(),
        "the release has no manifest, so no copy is ever told of it"
    );

    // Asked as a copy of the oldest version there could be: whatever is released is newer.
    let oldest = Version::parse("0.0.0").expect("a version");
    let mut version: Option<Version> = None;
    let mut offers: Vec<(Installation, String, Offered)> = Vec::new();
    for (installation, at) in &written {
        let kind = installation.folder();
        let manifest = std::fs::read_to_string(at).expect("a manifest");
        assert!(
            manifest.len() <= LONGEST,
            "the manifest for {kind} is {} bytes, past the {LONGEST} a copy reads",
            manifest.len()
        );
        let seal = std::fs::read_to_string(sealed_by(at)).expect("the seal over a manifest");
        assert!(
            what_the_seal_says(&key, manifest.as_bytes(), &seal).is_ok(),
            "the seal over the manifest for {kind} does not hold"
        );

        // The version and the processors it names, read as plain JSON: a copy asks for its own
        // processor and never which there are, so the reader below has no way to say.
        let read: serde_json::Value =
            serde_json::from_str(&manifest).expect("the manifest is JSON");
        let says = read["version"]
            .as_str()
            .and_then(|written| Version::parse(written).ok())
            .unwrap_or_else(|| panic!("the manifest for {kind} names no version"));
        let the_release_says = *version.get_or_insert(says);
        assert!(
            says == the_release_says,
            "the manifest for {kind} offers {says}, and another of the release {the_release_says}"
        );
        let machines: Vec<String> = read["archives"]
            .as_object()
            .map(|archives| archives.keys().cloned().collect())
            .unwrap_or_default();
        assert!(
            !machines.is_empty(),
            "the manifest for {kind} offers nothing to any processor"
        );

        for machine in machines {
            let offered = the_manifest::what_it_offers(&manifest, oldest, &machine)
                .unwrap_or_else(|why| panic!("no copy reads the manifest for {kind}: {why:?}"))
                .unwrap_or_else(|| panic!("the manifest for {kind} offers nothing to {machine}"));

            notes_for_every_catalogue(&offered);
            an_archive_for(*installation, offered.file.as_str(), &machine)
                .unwrap_or_else(|why| panic!("{why}"));

            offers.push((*installation, machine, offered));
        }
    }
    let version = version.expect("the release's version");

    // What the folder holds, and nothing besides it: whatever is in it is published.
    let archives: Vec<(Installation, String)> = offers
        .iter()
        .map(|(installation, _, offered)| (*installation, offered.file.as_str().to_owned()))
        .collect();
    the_release_is(&on_disk, version, &archives).unwrap_or_else(|why| panic!("{why}"));

    for (installation, machine, offered) in &offers {
        let name = offered.file.as_str();
        let at = files.join(name);
        let bytes = std::fs::read(&at).expect("the archive");
        the_manifest::the_archive_must_be_the_one_named(offered, &bytes)
            .unwrap_or_else(|why| panic!("{name} is not the archive the manifest names: {why}"));

        match installation {
            Installation::Mac => what_a_copy_finds_inside(&at, offered, machine, &public),
            Installation::Windows => what_a_copy_on_windows_finds(&at, offered, machine, &public),
            // What a copy in an AppImage asks of the next one before it puts it in its own place.
            Installation::AppImage => {
                if let Err(why) = staging::an_appimage_for(&at, machine) {
                    panic!("{name} is not an AppImage a copy on {machine} runs: {why:?}");
                }
            }
            // The processor and the version a package is for are what its build asked of it, and
            // what the record of that build ties to this file: a copy asks `dpkg-deb`, which a Mac
            // does not have.
            Installation::Deb => {
                assert!(a_debian_package(&bytes), "{name} is not a Debian package")
            }
        }
    }
}

#[test]
#[ignore = "asks every place what it holds of a release; started by scripts/release/check-published.sh"]
fn every_place_holds_the_release() {
    let key =
        TheKey::written_as(&given("LYONOYL_RELEASE_PUBKEY")).expect("the update key's public half");
    let version =
        Version::parse(&given("LYONOYL_RELEASE_VERSION")).expect("the version to ask about");
    let files = PathBuf::from(given("LYONOYL_RELEASE_FILES"));
    let manifests = PathBuf::from(given("LYONOYL_RELEASE_MANIFESTS"));
    let report_at = PathBuf::from(given("LYONOYL_RELEASE_REPORT"));

    // The places every copy asks, through the providers every copy asks them with: the same
    // addresses, the same client, the same redirects and limits. A place that answers a browser and
    // refuses a copy is a place that refuses every copy, and only this finds that out.
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .expect("a runtime");
    let policy = Arc::new(TransportPolicy::new().expect("a policy"));
    let places = the_projects_providers(policy, runtime.handle().clone());
    let sealed = |file: &[u8], seal: &str| what_the_seal_says(&key, file, seal).is_ok();

    let sums = std::fs::read(files.join(SUMS)).expect("the sums made here");
    let ours: Vec<(Installation, String, String)> = the_manifests_in(&manifests)
        .unwrap_or_else(|why| panic!("{why}"))
        .iter()
        .map(|(installation, at)| {
            (
                *installation,
                std::fs::read_to_string(at).expect("a manifest made here"),
                std::fs::read_to_string(sealed_by(at)).expect("the seal beside it"),
            )
        })
        .collect();

    let mut report = Vec::new();
    let mut held = true;
    for place in &places {
        let name = place.name();
        match what_a_place_holds(place.as_ref(), &sealed, version, &sums) {
            Ok(count) => report.push(format!(
                "{name}: every file of {version}, {count} of them, byte for byte"
            )),
            Err(why) => {
                held = false;
                report.push(format!("{name}: {why}"));
            }
        }

        for (installation, manifest, seal) in &ours {
            let (said, fine) = where_the_manifest_stands(
                place.the_manifest(*installation),
                manifest,
                seal,
                version,
            );
            held &= fine;
            report.push(format!("{name}, {}: {said}", installation.folder()));
        }
    }

    std::fs::write(&report_at, report.join("\n") + "\n").expect("the report");
    assert!(held, "a place does not hold the release made here");
}

/// Where the seal over a file is: beside it, under its whole name with `.minisig` added.
fn sealed_by(file: &Path) -> PathBuf {
    let mut named = file.as_os_str().to_owned();
    named.push(".minisig");
    PathBuf::from(named)
}

/// What a file hashes to under SHA-256, in lowercase hexadecimal, as the sums and the manifest
/// write it.
fn hashed(bytes: &[u8]) -> String {
    ring::digest::digest(&ring::digest::SHA256, bytes)
        .as_ref()
        .iter()
        .fold(String::with_capacity(64), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

/// What the sums name: each file of the release by its name, with what it hashes to.
///
/// Written the way `shasum` writes and reads them — the digest in lowercase hexadecimal, two
/// spaces, a plain name — so somebody checking by hand uses the tool they already have. Refused
/// where a line is anything else, a name is there twice, or nothing is named at all.
fn the_sums(written: &str) -> Result<BTreeMap<String, String>, String> {
    let mut named = BTreeMap::new();

    for line in written.lines() {
        let Some((digest, name)) = line.split_once("  ") else {
            return Err(format!("{line:?} is not a digest and a name"));
        };
        let a_digest = digest.len() == 64
            && digest
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
        if !a_digest {
            return Err(format!("{line:?} does not start with a digest"));
        }
        if !a_plain_name(name) {
            return Err(format!("{name:?} is not a plain name"));
        }
        if named.insert(name.to_owned(), digest.to_owned()).is_some() {
            return Err(format!("{name} is named twice"));
        }
    }

    match named.is_empty() {
        true => Err("they name no file".to_owned()),
        false => Ok(named),
    }
}

/// Every file in the release's folder by name, but the sums and the seal over them.
fn the_files_in(folder: &Path) -> BTreeSet<String> {
    std::fs::read_dir(folder)
        .expect("the release's folder")
        .map(|entry| entry.expect("a file of the release"))
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name != SUMS && *name != format!("{SUMS}.minisig"))
        .collect()
}

/// Whether the sums name every file in the folder, and no file that is not there.
fn the_sums_name_every_file(
    named: &BTreeMap<String, String>,
    on_disk: &BTreeSet<String>,
) -> Result<(), String> {
    let listed: BTreeSet<String> = named.keys().cloned().collect();
    let left_out: Vec<&String> = on_disk.difference(&listed).collect();
    let not_there: Vec<&String> = listed.difference(on_disk).collect();

    match (left_out.is_empty(), not_there.is_empty()) {
        (true, true) => Ok(()),
        _ => Err(format!(
            "{SUMS} leaves out {left_out:?} and names {not_there:?}, which is not in the folder"
        )),
    }
}

/// Each manifest of the release with the kind of copy it is for: `<kind>/latest.json` in the
/// folder of manifests, with its seal beside it, for a kind the release names files for below.
/// Anything else in the folder is refused, since whatever is there is published where copies ask.
fn the_manifests_in(folder: &Path) -> Result<Vec<(Installation, PathBuf)>, String> {
    let entries = std::fs::read_dir(folder)
        .map_err(|_| format!("there is no folder of manifests at {}", folder.display()))?;

    let mut found = Vec::new();
    let mut strangers = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|why| format!("the folder of manifests: {why}"))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let a_folder = entry.file_type().is_ok_and(|what| what.is_dir());
        let kind = NAMED
            .iter()
            .map(|naming| naming.installation)
            .find(|installation| installation.folder() == name);

        let Some(installation) = kind.filter(|_| a_folder) else {
            strangers.push(name);
            continue;
        };
        let mut held: Vec<String> = std::fs::read_dir(entry.path())
            .map_err(|why| format!("{name}/: {why}"))?
            .filter_map(Result::ok)
            .map(|inside| inside.file_name().to_string_lossy().into_owned())
            .collect();
        held.sort();
        if held != ["latest.json", "latest.json.minisig"] {
            strangers.push(format!("{name}/ holding {held:?}"));
            continue;
        }
        found.push((installation, entry.path().join("latest.json")));
    }

    strangers.sort();
    match strangers.is_empty() {
        true => {
            found.sort_by_key(|(installation, _)| installation.folder());
            Ok(found)
        }
        false => Err(format!(
            "the folder of manifests holds {strangers:?}, which no copy asks for and which would \
             be published where copies ask"
        )),
    }
}

/// How a release names the files of one kind of copy.
struct Naming {
    /// The kind of copy.
    installation: Installation,
    /// What the name of the file the copy takes starts with, before the processor.
    start: &'static str,
    /// What that name ends with, after the processor.
    end: &'static str,
    /// What the installer a person downloads beside it ends with in place of `end`, where that is
    /// another file.
    beside: Option<&'static str>,
}

/// Every kind of copy a release is checked for, and how it names each one's files: the file a copy
/// takes is `<start><processor><end>`, with the processor as a file names it, and a Mac's disk
/// image and Windows's installer stand beside theirs under the same name, with `<beside>` for
/// `<end>`. An AppImage and a Debian package are what a person downloads as well as what a copy
/// takes. No name holds the version, which is the folder's, and what is inside is held to the
/// version it is offered as.
static NAMED: [Naming; 4] = [
    Naming {
        installation: Installation::Mac,
        start: "lyonoyl-mail-macos-",
        end: ".app.tar.gz",
        beside: Some(".dmg"),
    },
    Naming {
        installation: Installation::Windows,
        start: "lyonoyl-mail-windows-",
        end: ".exe.gz",
        beside: Some("-setup.exe"),
    },
    Naming {
        installation: Installation::AppImage,
        start: "lyonoyl-mail-linux-",
        end: ".AppImage",
        beside: None,
    },
    Naming {
        installation: Installation::Deb,
        start: "lyonoyl-mail-linux-",
        end: ".deb",
        beside: None,
    },
];

/// How a release names the files of `installation`.
fn naming(installation: Installation) -> &'static Naming {
    NAMED
        .iter()
        .find(|naming| naming.installation == installation)
        .expect("every kind of copy is named above")
}

/// The processor a file's name says it is for, where it is named the way a release names the file
/// a copy of `installation` takes.
fn the_processor_in(installation: Installation, name: &str) -> Option<&str> {
    let naming = naming(installation);
    name.strip_prefix(naming.start)?.strip_suffix(naming.end)
}

/// The name a release's file gives the processor a copy asks with: Apple's, Microsoft's and Node's,
/// which is how a person knows it, where a copy asks with Rust's. Nothing for a processor no
/// release is built for.
fn named_in_a_file(machine: &str) -> Option<&'static str> {
    match machine {
        "aarch64" => Some("arm64"),
        "x86_64" => Some("x64"),
        _ => None,
    }
}

/// Whether `name` is the file a copy of `installation` on `machine` takes: named for that kind of
/// copy and that processor, or, a Mac's, for both processors in one.
fn an_archive_for(installation: Installation, name: &str, machine: &str) -> Result<(), String> {
    let wanted = named_in_a_file(machine);
    let processor = the_processor_in(installation, name);
    let for_it = wanted.is_some()
        && (processor == wanted
            || (installation == Installation::Mac && processor == Some("universal")));

    match for_it {
        true => Ok(()),
        false => Err(format!(
            "the manifest for {} offers {machine} {name}, which is not named as the file a copy \
             of that kind on that processor takes",
            installation.folder()
        )),
    }
}

/// The installer a person downloads beside the file a copy of `installation` takes, where that is
/// another file: the same name, with the installer's ending in place of the archive's.
fn the_installer_beside(installation: Installation, archive: &str) -> Option<String> {
    let naming = naming(installation);
    let stem = archive.strip_suffix(naming.end)?;
    naming.beside.map(|ending| format!("{stem}{ending}"))
}

/// Whether the folder holds the release of `version` and nothing else: each file a manifest offers,
/// and the installer beside each one that has one. An installer beside no update would be a release
/// that every copy of its kind already installed is never offered.
fn the_release_is(
    on_disk: &BTreeSet<String>,
    version: Version,
    archives: &[(Installation, String)],
) -> Result<(), String> {
    let mut wanted: BTreeSet<String> = BTreeSet::new();
    for (installation, archive) in archives {
        wanted.insert(archive.clone());
        wanted.extend(the_installer_beside(*installation, archive));
    }

    let missing: Vec<&String> = wanted.difference(on_disk).collect();
    let besides: Vec<&String> = on_disk.difference(&wanted).collect();

    match (missing.is_empty(), besides.is_empty()) {
        (true, true) => Ok(()),
        _ => Err(format!(
            "the release of {version} is missing {missing:?} and holds {besides:?} besides, \
             which would be published with it: every file of a release is one a manifest offers, \
             or the installer beside one"
        )),
    }
}

/// What one place holds of the release of `version`: the sums made here, under a seal that holds,
/// and every file they name, hashing to what they say. Answers how many files that is, or
/// everything that is wrong.
fn what_a_place_holds(
    place: &dyn UpdateProvider,
    sealed: &dyn Fn(&[u8], &str) -> bool,
    version: Version,
    sums_here: &[u8],
) -> Result<usize, String> {
    let fetch = |name: &str| place.a_file(version, name, LARGEST, &mut |_, _| true).ok();

    let sums = fetch(SUMS).ok_or_else(|| format!("{SUMS} is not there"))?;
    if sums != sums_here {
        return Err(format!("{SUMS} is not the one made here"));
    }
    let seal = fetch(&format!("{SUMS}.minisig"))
        .and_then(|seal| String::from_utf8(seal).ok())
        .ok_or_else(|| format!("the seal over {SUMS} is not there"))?;
    if !sealed(&sums, &seal) {
        return Err(format!("the seal over {SUMS} does not hold"));
    }

    let named = std::str::from_utf8(&sums)
        .map_err(|_| format!("{SUMS} is not text"))
        .and_then(the_sums)?;

    let wrong: Vec<String> = named
        .iter()
        .filter_map(|(name, digest)| match fetch(name) {
            None => Some(format!("{name} is not there")),
            Some(bytes) if hashed(&bytes) != *digest => {
                Some(format!("{name} is not the file made here"))
            }
            Some(_) => None,
        })
        .collect();

    match wrong.is_empty() {
        true => Ok(named.len()),
        false => Err(wrong.join("; ")),
    }
}

/// Where a place stands with the manifest made here, from what it handed over, said as a line of
/// the report, and whether that is a state a release may be in.
///
/// Nothing handed over, or a manifest of an older version, is a release whose manifest has not gone
/// out yet: the order this happens in. The manifest made here is the release out. A different
/// manifest of this same version is a place telling copies something this machine never checked.
fn where_the_manifest_stands(
    theirs: Result<Sealed, UpdateError>,
    ours: &str,
    our_seal: &str,
    version: Version,
) -> (String, bool) {
    let Ok(theirs) = theirs else {
        return ("the manifest is not out yet".to_owned(), true);
    };

    if theirs.manifest == ours {
        return match theirs.seal == our_seal {
            true => (format!("the manifest of {version} is out"), true),
            false => (
                format!(
                    "the manifest of {version} is out, and the seal beside it is not the one \
                     made here yet"
                ),
                true,
            ),
        };
    }

    let offers = serde_json::from_str::<serde_json::Value>(&theirs.manifest)
        .ok()
        .and_then(|read| {
            read["version"]
                .as_str()
                .and_then(|v| Version::parse(v).ok())
        });
    match offers {
        Some(older) if version.is_newer_than(older) => (
            format!("the manifest is not out yet: it still offers {older}"),
            true,
        ),
        _ => (
            format!("a manifest other than the one made here is out where {version}'s goes"),
            false,
        ),
    }
}

/// A note in every language the window has a catalogue for, and none of them blank.
///
/// The catalogues are read from the tree rather than taken from the script that wrote the notes,
/// so the two are asked separately and a script that dropped one is caught here.
fn notes_for_every_catalogue(offered: &Offered) {
    let catalogues = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/shared/i18n/locales");

    for entry in std::fs::read_dir(&catalogues).expect("the catalogues") {
        let path = entry.expect("a catalogue").path();
        if path.extension().is_none_or(|what| what != "json") {
            continue;
        }
        let language = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .expect("a catalogue's name");

        let written = offered.notes.get(language).map(|note| note.trim());
        assert!(
            written.is_some_and(|note| !note.is_empty()),
            "a person who reads {language} is told nothing about what changed"
        );
    }
}

/// What a copy finds when it unpacks the archive, asked with the code a copy asks with.
fn what_a_copy_finds_inside(archive: &Path, offered: &Offered, machine: &str, public: &str) {
    let unpacked =
        std::env::temp_dir().join(format!("lyonoyl-release-{machine}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&unpacked);
    std::fs::create_dir_all(&unpacked).expect("somewhere to unpack");

    staging::unpack(archive, &unpacked, staging::UNPACKS_TO_AT_MOST).expect("the archive unpacks");
    let arrived = staging::one_bundle_inside(&unpacked).expect("one application inside");

    // The same application as the one the archive was made from, by the check a copy makes before
    // it lets anything replace it.
    let made_from = PathBuf::from(given("LYONOYL_RELEASE_APP"));
    staging::the_identity_must_match(&made_from, &arrived)
        .expect("signed as the application it was made from");

    let staged = Staged {
        version: offered.version,
        at: Token::of(archive.display().to_string()),
    };
    staging::the_version_must_be_the_one_offered(&arrived, &staged)
        .expect("the version it is offered as");

    // The system it needs, read the way a copy of that kind of Mac reads it before it puts the
    // application in its own place: a property list or a header a copy cannot read is a release
    // every copy refuses.
    if let Err(why) = staging::the_system_it_needs(&arrived, machine) {
        panic!("a copy on {machine} cannot tell which system this needs: {why}");
    }

    let information = arrived.join("Contents").join("Info");
    let executable = arrived.join("Contents").join("MacOS").join(said(
        "/usr/bin/defaults",
        &[
            "read".as_ref(),
            information.as_os_str(),
            "CFBundleExecutable".as_ref(),
        ],
    ));

    // Code for the kind of Mac it is offered to, under the name `lipo` gives it.
    let kinds = said(
        "/usr/bin/lipo",
        &["-archs".as_ref(), executable.as_os_str()],
    );
    let wanted = match machine {
        "aarch64" => "arm64",
        "x86_64" => "x86_64",
        other => panic!("{other} is not a kind of Mac a release is built for"),
    };
    assert!(
        kinds.split_whitespace().any(|kind| kind == wanted),
        "{machine} is offered an archive holding code for {kinds} only"
    );

    // And the key, so a copy that takes this update can take the one after it.
    let carried = std::fs::read(&executable).expect("the executable");
    assert!(
        the_key_is_in(&carried, public),
        "the application inside carries no update key, so every copy that takes it is never updated again"
    );

    let _ = std::fs::remove_dir_all(&unpacked);
}

/// What a copy on Windows finds when it unpacks the program, asked with the code that copy asks
/// with.
fn what_a_copy_on_windows_finds(archive: &Path, offered: &Offered, machine: &str, public: &str) {
    let unpacked = std::env::temp_dir().join(format!(
        "lyonoyl-release-windows-{machine}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&unpacked);
    std::fs::create_dir_all(&unpacked).expect("somewhere to unpack");
    let program = unpacked.join("lyonoyl.exe");

    staging::ungzipped(archive, &program, staging::UNPACKS_TO_AT_MOST)
        .unwrap_or_else(|why| panic!("the program for {machine} does not unpack: {why:?}"));

    // A Windows program for the processor it is offered to, at the version it is offered as, by
    // the check a copy makes before it puts the program in its own place.
    if let Err(why) = staging::a_program_for(&program, machine, offered.version) {
        panic!("a copy on Windows for {machine} refuses the program: {why:?}");
    }

    // And the key, so a copy that takes this update can take the one after it.
    let carried = std::fs::read(&program).expect("the program");
    assert!(
        the_key_is_in(&carried, public),
        "the program for {machine} carries no update key, so every copy on Windows that takes it \
         is never updated again"
    );

    let _ = std::fs::remove_dir_all(&unpacked);
}

/// Whether a program carries the update key's public half: the line of it a build compiles in.
fn the_key_is_in(program: &[u8], public: &str) -> bool {
    let line = public
        .lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty() && !line.starts_with("untrusted comment:"))
        .expect("the key's line");

    program
        .windows(line.len())
        .any(|here| here == line.as_bytes())
}

/// Whether a file is a Debian package: an `ar` archive whose first member is `debian-binary`, as
/// `dpkg-deb` writes one and opens it.
fn a_debian_package(bytes: &[u8]) -> bool {
    bytes.starts_with(b"!<arch>\ndebian-binary")
}

/// What a system tool prints, trimmed, or a failure saying which one.
fn said(tool: &str, arguments: &[&std::ffi::OsStr]) -> String {
    let done = std::process::Command::new(tool)
        .args(arguments)
        .output()
        .unwrap_or_else(|_| panic!("{tool} runs"));
    assert!(
        done.status.success(),
        "{tool}: {}",
        String::from_utf8_lossy(&done.stderr)
    );

    String::from_utf8_lossy(&done.stdout).trim().to_owned()
}

/// What the two questions above decide, asked of what is decided rather than of a release: they
/// run only when a release script starts them, and a rule that is wrong would otherwise be found
/// on the day of a release.
#[cfg(test)]
mod rules;
