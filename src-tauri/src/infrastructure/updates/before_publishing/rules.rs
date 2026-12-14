use super::*;
use crate::ports::updates::Watching;

fn version() -> Version {
    Version::parse("1.2.0").expect("a version")
}

const A: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
const B: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

fn names(listed: &[&str]) -> BTreeSet<String> {
    listed.iter().map(|name| (*name).to_owned()).collect()
}

/// What the manifests offer, each file with the kind of copy it is offered to.
fn offered(listed: &[(Installation, &str)]) -> Vec<(Installation, String)> {
    listed
        .iter()
        .map(|(installation, name)| (*installation, (*name).to_owned()))
        .collect()
}

/// Somewhere of its own for one test, empty.
fn a_place_on_disk(name: &str) -> PathBuf {
    let at = std::env::temp_dir().join(format!(
        "lyonoyl-before-publishing-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&at);
    std::fs::create_dir_all(&at).expect("a place");
    at
}

#[test]
fn the_sums_are_read_as_shasum_writes_them() {
    let named = the_sums(&format!(
        "{A}  notes.json\n{B}  lyonoyl-mail-1.2.0-source.tar.gz\n"
    ))
    .expect("the sums read");

    assert_eq!(named.get("notes.json").map(String::as_str), Some(A));
    assert_eq!(
        named
            .get("lyonoyl-mail-1.2.0-source.tar.gz")
            .map(String::as_str),
        Some(B)
    );
    assert_eq!(named.len(), 2);
}

#[test]
fn sums_written_any_other_way_are_refused() {
    let upper = A.to_ascii_uppercase();
    for refused in [
        String::new(),
        format!("{A} notes.json"),
        format!("{A}  notes.json\n{B}  notes.json"),
        format!("{}  notes.json", &A[..63]),
        format!("{upper}  notes.json"),
        format!("{A}  ../notes.json"),
        format!("{A}  .notes.json"),
        format!("{A}  inner/notes.json"),
        format!("{A}  "),
        "notes.json".to_owned(),
    ] {
        assert!(the_sums(&refused).is_err(), "{refused:?} was read as sums");
    }
}

#[test]
fn the_sums_name_every_file_in_the_folder_and_nothing_else() {
    let named = the_sums(&format!("{A}  a\n{B}  b\n")).expect("the sums read");

    assert!(the_sums_name_every_file(&named, &names(&["a", "b"])).is_ok());
    assert!(
        the_sums_name_every_file(&named, &names(&["a", "b", "c"])).is_err(),
        "a file the sums leave out would be published unchecked"
    );
    assert!(
        the_sums_name_every_file(&named, &names(&["a"])).is_err(),
        "the sums name a file nobody would find"
    );
}

#[test]
fn an_archive_is_named_for_its_kind_of_copy_and_its_processor() {
    use Installation::{AppImage, Deb, Mac, Windows};

    for (installation, name, machine) in [
        (Mac, "lyonoyl-mail-macos-arm64.app.tar.gz", "aarch64"),
        (Mac, "lyonoyl-mail-macos-x64.app.tar.gz", "x86_64"),
        (Mac, "lyonoyl-mail-macos-universal.app.tar.gz", "aarch64"),
        (Mac, "lyonoyl-mail-macos-universal.app.tar.gz", "x86_64"),
        (Windows, "lyonoyl-mail-windows-arm64.exe.gz", "aarch64"),
        (Windows, "lyonoyl-mail-windows-x64.exe.gz", "x86_64"),
        (AppImage, "lyonoyl-mail-linux-arm64.AppImage", "aarch64"),
        (AppImage, "lyonoyl-mail-linux-x64.AppImage", "x86_64"),
        (Deb, "lyonoyl-mail-linux-arm64.deb", "aarch64"),
        (Deb, "lyonoyl-mail-linux-x64.deb", "x86_64"),
    ] {
        assert!(
            an_archive_for(installation, name, machine).is_ok(),
            "{name} for {machine}"
        );
    }

    for (installation, name, machine) in [
        (Mac, "lyonoyl-mail-macos-x64.app.tar.gz", "aarch64"),
        (Mac, "lyonoyl-mail-macos-arm64.app.tar.gz", "x86_64"),
        // The version is the folder's, and a name holding one is not how a release names a file.
        (Mac, "lyonoyl-mail-1.2.0-macos-arm64.app.tar.gz", "aarch64"),
        (Mac, "lyonoyl-mail-linux-arm64.app.tar.gz", "aarch64"),
        (Mac, "Lyonoyl-Mail-arm64.app.tar.gz", "aarch64"),
        (Mac, "lyonoyl-mail-macos-arm64.dmg", "aarch64"),
        (Mac, "lyonoyl-mail-macos-.app.tar.gz", "aarch64"),
        // Rust's own name for it, which a copy asks with and a release's file does not carry.
        (Mac, "lyonoyl-mail-macos-aarch64.app.tar.gz", "aarch64"),
        (Mac, "lyonoyl-mail-macos-x86_64.app.tar.gz", "x86_64"),
        // A processor no release is built for, whatever the file is named.
        (Mac, "lyonoyl-mail-macos-riscv64.app.tar.gz", "riscv64"),
        (Mac, "lyonoyl-mail-macos-universal.app.tar.gz", "riscv64"),
        // Both processors in one is a Mac's alone.
        (Windows, "lyonoyl-mail-windows-universal.exe.gz", "aarch64"),
        (AppImage, "lyonoyl-mail-linux-universal.AppImage", "x86_64"),
        // Windows's installer, which a person runs and a copy never takes, and the program
        // without the gzip it is published in.
        (Windows, "lyonoyl-mail-windows-arm64-setup.exe", "aarch64"),
        (Windows, "lyonoyl-mail-windows-arm64.exe", "aarch64"),
        (Windows, "lyonoyl-mail-windows-arm64.exe.gz", "x86_64"),
        // Another kind's file, offered in this kind's manifest.
        (AppImage, "lyonoyl-mail-linux-arm64.deb", "aarch64"),
        (Deb, "lyonoyl-mail-linux-arm64.AppImage", "aarch64"),
        (Windows, "lyonoyl-mail-macos-arm64.app.tar.gz", "aarch64"),
        (Deb, "lyonoyl-mail-linux-x64.deb", "aarch64"),
    ] {
        assert!(
            an_archive_for(installation, name, machine).is_err(),
            "{name} was taken as the file a copy for {} on {machine} takes",
            installation.folder()
        );
    }
}

#[test]
fn the_folder_holds_the_release_and_nothing_besides() {
    let v = version();
    let archives = offered(&[(Installation::Mac, "lyonoyl-mail-macos-universal.app.tar.gz")]);
    let whole = [
        "lyonoyl-mail-macos-universal.app.tar.gz",
        "lyonoyl-mail-macos-universal.dmg",
    ];

    assert!(the_release_is(&names(&whole), v, &archives).is_ok());

    for left_out in whole {
        let short: Vec<&str> = whole.into_iter().filter(|name| *name != left_out).collect();
        assert!(
            the_release_is(&names(&short), v, &archives).is_err(),
            "a release without {left_out} was taken"
        );
    }

    // An archive and an image from an earlier run of another kind, which the manifest no
    // longer names and the folder would still publish.
    let mut stale = whole.to_vec();
    stale.push("lyonoyl-mail-macos-arm64.app.tar.gz");
    assert!(the_release_is(&names(&stale), v, &archives).is_err());
    let mut stale = whole.to_vec();
    stale.push("lyonoyl-mail-macos-arm64.dmg");
    assert!(the_release_is(&names(&stale), v, &archives).is_err());

    // A source, a notes file, or an image named with its version, which an older layout put
    // there and the release no longer carries.
    for left_behind in [
        "lyonoyl-mail-1.2.0-source.tar.gz",
        "notes.json",
        "lyonoyl-mail-1.2.0-macos-universal.dmg",
    ] {
        let mut stale = whole.to_vec();
        stale.push(left_behind);
        assert!(
            the_release_is(&names(&stale), v, &archives).is_err(),
            "{left_behind}"
        );
    }
}

#[test]
fn every_kind_of_copy_stands_in_the_folder_with_its_installer_beside_it() {
    use Installation::{AppImage, Deb, Mac, Windows};
    let v = version();
    let every = offered(&[
        (Mac, "lyonoyl-mail-macos-arm64.app.tar.gz"),
        (Windows, "lyonoyl-mail-windows-arm64.exe.gz"),
        (Windows, "lyonoyl-mail-windows-x64.exe.gz"),
        (AppImage, "lyonoyl-mail-linux-arm64.AppImage"),
        (Deb, "lyonoyl-mail-linux-arm64.deb"),
    ]);
    let whole = [
        "lyonoyl-mail-macos-arm64.app.tar.gz",
        "lyonoyl-mail-macos-arm64.dmg",
        "lyonoyl-mail-windows-arm64.exe.gz",
        "lyonoyl-mail-windows-arm64-setup.exe",
        "lyonoyl-mail-windows-x64.exe.gz",
        "lyonoyl-mail-windows-x64-setup.exe",
        "lyonoyl-mail-linux-arm64.AppImage",
        "lyonoyl-mail-linux-arm64.deb",
    ];

    assert!(the_release_is(&names(&whole), v, &every).is_ok());

    // An update with no installer beside it, an installer with nothing behind it, or a file a
    // manifest offers and the folder does not hold.
    for left_out in whole {
        let short: Vec<&str> = whole.into_iter().filter(|name| *name != left_out).collect();
        assert!(
            the_release_is(&names(&short), v, &every).is_err(),
            "a release without {left_out} was taken"
        );
    }

    // An installer whose update no manifest offers: the copies of its kind already installed
    // would never be offered this release.
    let a_macs = offered(&[(Mac, "lyonoyl-mail-macos-arm64.app.tar.gz")]);
    for installer in [
        "lyonoyl-mail-windows-arm64-setup.exe",
        "lyonoyl-mail-linux-x64.AppImage",
        "lyonoyl-mail-linux-x64.deb",
    ] {
        let with = names(&[
            "lyonoyl-mail-macos-arm64.app.tar.gz",
            "lyonoyl-mail-macos-arm64.dmg",
            installer,
        ]);
        assert!(
            the_release_is(&with, v, &a_macs).is_err(),
            "{installer} was taken beside no update"
        );
    }

    // Anything else: a name holding the version, a processor no release builds for, a kind of
    // file its system is not given, a system none is made for.
    for stranger in [
        "lyonoyl-mail-1.2.0-windows-x64-setup.exe",
        "lyonoyl-mail-windows-universal-setup.exe",
        "lyonoyl-mail-linux-x86_64.deb",
        "lyonoyl-mail-windows-x64.exe",
        "lyonoyl-mail-linux-x64.rpm",
        "lyonoyl-mail-freebsd-x64.pkg",
    ] {
        let mut with = whole.to_vec();
        with.push(stranger);
        assert!(
            the_release_is(&names(&with), v, &every).is_err(),
            "{stranger} was taken"
        );
    }
}

#[test]
fn each_manifest_is_in_the_folder_of_its_kind_and_nothing_else_is_there() {
    /// The folder a release with a manifest for a Mac and for Windows writes.
    fn written(at: &Path) {
        for kind in ["macos", "windows"] {
            std::fs::create_dir_all(at.join(kind)).expect("a kind's folder");
            for file in ["latest.json", "latest.json.minisig"] {
                std::fs::write(at.join(kind).join(file), "{}").expect("a file");
            }
        }
    }

    let at = a_place_on_disk("manifests");
    written(&at);
    assert_eq!(
        the_manifests_in(&at),
        Ok(vec![
            (Installation::Mac, at.join("macos").join("latest.json")),
            (
                Installation::Windows,
                at.join("windows").join("latest.json")
            ),
        ])
    );

    /// A change to the folder, and what it is called when it is taken.
    type Change = (&'static str, fn(&Path));
    let changes: [Change; 5] = [
        ("a manifest at the top, where no copy asks", |at| {
            std::fs::write(at.join("latest.json"), "{}").expect("a file");
        }),
        ("a folder named for no kind of copy", |at| {
            std::fs::create_dir_all(at.join("linux")).expect("a folder");
        }),
        ("a kind's name on a file", |at| {
            std::fs::write(at.join("deb"), "{}").expect("a file");
        }),
        ("something besides a manifest and its seal", |at| {
            std::fs::write(at.join("windows").join("notes.json"), "{}").expect("a file");
        }),
        ("a manifest without its seal", |at| {
            std::fs::remove_file(at.join("macos").join("latest.json.minisig")).expect("the seal");
        }),
    ];
    for (what, change) in changes {
        let _ = std::fs::remove_dir_all(&at);
        written(&at);
        change(&at);
        assert!(the_manifests_in(&at).is_err(), "{what} was taken");
    }

    let _ = std::fs::remove_dir_all(&at);
    assert!(
        the_manifests_in(&at).is_err(),
        "a release with no folder of manifests was taken"
    );
}

#[test]
fn the_key_is_found_in_a_program_by_its_line_and_never_by_its_comment() {
    let public = "untrusted comment: minisign public key 0123\nRWTzZXRhIHF1b3Jpbg==\n";

    assert!(the_key_is_in(b"before RWTzZXRhIHF1b3Jpbg== after", public));
    assert!(the_key_is_in(
        b"RWTzZXRhIHF1b3Jpbg==",
        "RWTzZXRhIHF1b3Jpbg=="
    ));
    assert!(!the_key_is_in(
        b"untrusted comment: minisign public key 0123",
        public
    ));
    assert!(!the_key_is_in(b"RWTzZXRhIHF1b3Jpbg=", public));
}

#[test]
fn a_debian_package_is_an_ar_archive_that_starts_with_its_format() {
    assert!(a_debian_package(
        b"!<arch>\ndebian-binary   1797178805  1001  1001  100644  4         `\n2.0\n"
    ));
    assert!(a_debian_package(b"!<arch>\ndebian-binary/  0"));

    for not_one in [
        b"!<arch>\ncontrol.tar.gz".as_slice(),
        b"\x7fELF\x02\x01\x01\x00AI\x02",
        b"\x1f\x8b\x08\x00",
        b"",
    ] {
        assert!(!a_debian_package(not_one), "{not_one:?}");
    }
}

/// Files by their names.
type Files<'a> = Vec<(&'a str, &'a [u8])>;

/// A place, as the files of the release of 1.2.0 it holds, and no manifest.
struct Holding(BTreeMap<String, Vec<u8>>);

fn a_place(files: &[(&str, &[u8])]) -> Holding {
    Holding(
        files
            .iter()
            .map(|(name, bytes)| ((*name).to_owned(), bytes.to_vec()))
            .collect(),
    )
}

impl UpdateProvider for Holding {
    fn name(&self) -> &str {
        "a place"
    }

    fn the_manifest(&self, _: Installation) -> Result<Sealed, UpdateError> {
        Err(UpdateError::CouldNotAsk)
    }

    fn a_file(
        &self,
        asked: Version,
        name: &str,
        _at_most: usize,
        _watching: Watching<'_>,
    ) -> Result<Vec<u8>, UpdateError> {
        match asked == version() {
            true => self.0.get(name).cloned().ok_or(UpdateError::CouldNotAsk),
            false => Err(UpdateError::CouldNotAsk),
        }
    }
}

/// A seal holds where it says it does: the seal is not what these tests are about.
fn sealed(_: &[u8], seal: &str) -> bool {
    seal == "holds"
}

fn sums_of(files: &[(&str, &[u8])]) -> Vec<u8> {
    files
        .iter()
        .map(|(name, bytes)| format!("{}  {name}\n", hashed(bytes)))
        .collect::<String>()
        .into_bytes()
}

#[test]
fn a_place_holding_every_file_byte_for_byte_holds_the_release() {
    let sums = sums_of(&[("a", b"first"), ("b", b"second")]);
    let place = a_place(&[
        (SUMS, &sums),
        ("SHA256SUMS.minisig", b"holds"),
        ("a", b"first"),
        ("b", b"second"),
    ]);

    assert_eq!(what_a_place_holds(&place, &sealed, version(), &sums), Ok(2));
    assert!(
        what_a_place_holds(
            &place,
            &sealed,
            Version::parse("1.3.0").expect("a version"),
            &sums
        )
        .is_err(),
        "the release of another version was said to be held"
    );
}

#[test]
fn a_place_missing_anything_or_holding_anything_else_does_not() {
    let sums = sums_of(&[("a", b"first"), ("b", b"second")]);
    let m = "SHA256SUMS.minisig";

    let places: [(&str, Files); 6] = [
        (
            "no sums",
            vec![(m, b"holds"), ("a", b"first"), ("b", b"second")],
        ),
        (
            "other sums",
            vec![
                (SUMS, b"other"),
                (m, b"holds"),
                ("a", b"first"),
                ("b", b"second"),
            ],
        ),
        (
            "no seal",
            vec![(SUMS, &sums), ("a", b"first"), ("b", b"second")],
        ),
        (
            "a seal that does not hold",
            vec![
                (SUMS, &sums),
                (m, b"broken"),
                ("a", b"first"),
                ("b", b"second"),
            ],
        ),
        (
            "a file missing",
            vec![(SUMS, &sums), (m, b"holds"), ("a", b"first")],
        ),
        (
            "a file changed",
            vec![
                (SUMS, &sums),
                (m, b"holds"),
                ("a", b"first"),
                ("b", b"secnod"),
            ],
        ),
    ];

    for (what, files) in places {
        assert!(
            what_a_place_holds(&a_place(&files), &sealed, version(), &sums).is_err(),
            "a place with {what} was said to hold the release"
        );
    }
}

#[test]
fn where_a_place_stands_with_the_manifest() {
    let v = version();
    let ours = r#"{"version":"1.2.0"}"#;
    let handing = |manifest: &str, seal: &str| {
        Ok(Sealed {
            manifest: manifest.to_owned(),
            seal: seal.to_owned(),
        })
    };

    let (said, fine) = where_the_manifest_stands(Err(UpdateError::CouldNotAsk), ours, "seal", v);
    assert!(fine && said.contains("not out yet"), "{said}");

    let (said, fine) =
        where_the_manifest_stands(handing(r#"{"version":"1.1.0"}"#, "old"), ours, "seal", v);
    assert!(fine && said.contains("still offers 1.1.0"), "{said}");

    let (said, fine) = where_the_manifest_stands(handing(ours, "seal"), ours, "seal", v);
    assert!(fine && said.ends_with("is out"), "{said}");

    let (said, fine) = where_the_manifest_stands(handing(ours, "old"), ours, "seal", v);
    assert!(fine && said.contains("not the one made here yet"), "{said}");

    for theirs in [
        r#"{"version":"1.2.0","other":true}"#,
        r#"{"version":"1.3.0"}"#,
        "not a manifest",
    ] {
        let (said, fine) = where_the_manifest_stands(handing(theirs, "seal"), ours, "seal", v);
        assert!(
            !fine,
            "{theirs:?} where this version's manifest goes was taken: {said}"
        );
    }
}
