use std::os::unix::fs::PermissionsExt;

use super::*;
use crate::ports::updates::Token;

/// A folder of its own for one test.
struct AFolder(PathBuf);

impl AFolder {
    fn new(name: &str) -> Self {
        let at = std::env::temp_dir().join(format!("lyonoyl-linux-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&at);
        std::fs::create_dir_all(&at).expect("a folder");
        Self(at)
    }

    fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// A stand-in for one of the system's programs: it writes down what it was handed, one
    /// argument a line, prints `printed`, and ends with `code`.
    fn a_program(&self, name: &str, printed: &str, code: i32) -> PathBuf {
        let at = self.join(name);
        std::fs::write(
            &at,
            format!(
                "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{handed}'\nprintf '%s' '{printed}'\nexit {code}\n",
                handed = self.join(&format!("{name}.handed")).display(),
            ),
        )
        .expect("a stand-in");
        std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).expect("it runs");
        at
    }

    /// What a stand-in was handed, or nothing where it never ran.
    fn handed_to(&self, name: &str) -> Option<Vec<String>> {
        std::fs::read_to_string(self.join(&format!("{name}.handed")))
            .ok()
            .map(|handed| handed.lines().map(str::to_owned).collect())
    }
}

impl Drop for AFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The first bytes of an ELF file holding code for `machine`, written little-endian, with what an
/// AppImage of `appimage`'s type puts after the magic.
fn an_elf(machine: u16, appimage: Option<u8>) -> Vec<u8> {
    let mut header = vec![0u8; 64];
    header[..4].copy_from_slice(b"\x7fELF");
    header[4] = 2;
    header[5] = 1;
    if let Some(kind) = appimage {
        header[8..11].copy_from_slice(&[b'A', b'I', kind]);
    }
    header[18..20].copy_from_slice(&machine.to_le_bytes());
    header
}

#[test]
fn a_header_is_the_start_of_a_file_and_no_more() {
    let folder = AFolder::new("header");
    let long = folder.join("long");
    std::fs::write(&long, vec![7u8; 10_000]).expect("a long file");
    let short = folder.join("short");
    std::fs::write(&short, b"short").expect("a short file");

    assert_eq!(the_start_of(&long).expect("read").len() as u64, A_HEADER);
    assert_eq!(the_start_of(&short).expect("read"), b"short");
    assert_eq!(
        the_start_of(&folder.join("nothing")),
        Err(UpdateError::Unavailable)
    );
}

/// The tests run as a program out of `target`, which is neither an AppImage nor a package's: such a
/// copy replaces nothing, and the download does not stay behind.
#[test]
fn a_copy_that_is_neither_replaces_nothing_and_keeps_no_download() {
    let folder = AFolder::new("neither-copy");
    let download = folder.join("1.2.0-lyonoyl-mail-linux-arm64.AppImage");
    std::fs::write(&download, an_elf(0xb7, Some(2))).expect("came down");
    let staged = Staged {
        version: version("1.2.0"),
        at: Token::of(download.to_string_lossy().into_owned()),
    };

    assert_eq!(
        swap_it_in(&folder.0, &staged),
        Err(UpdateError::NotOursToReplace)
    );
    assert!(!download.exists());
}

#[test]
fn an_elf_files_processor_is_read_from_its_header() {
    let mut big_endian = an_elf(0, None);
    big_endian[5] = 2;
    big_endian[18..20].copy_from_slice(&0xb7u16.to_be_bytes());

    assert_eq!(an_elf_processor(&an_elf(0xb7, None)), Some("aarch64"));
    assert_eq!(an_elf_processor(&an_elf(0x3e, None)), Some("x86_64"));
    assert_eq!(an_elf_processor(&big_endian), Some("aarch64"));
    // A processor this application is not built for, a script, a header cut short, nothing.
    assert_eq!(an_elf_processor(&an_elf(0x28, None)), None);
    assert_eq!(an_elf_processor(b"#!/bin/sh\necho hello\n"), None);
    assert_eq!(an_elf_processor(&an_elf(0xb7, None)[..19]), None);
    assert_eq!(an_elf_processor(&[]), None);
}

#[test]
fn an_appimage_is_an_elf_file_of_the_second_type() {
    assert!(an_appimage(&an_elf(0xb7, Some(2))));
    assert!(!an_appimage(&an_elf(0xb7, Some(1))));
    assert!(!an_appimage(&an_elf(0xb7, None)));
    assert!(!an_appimage(b"AI\x02"));
}

#[test]
fn what_came_down_is_held_to_being_an_appimage_this_copy_runs() {
    let folder = AFolder::new("arrived");
    let at = |name: &str, header: Vec<u8>| {
        let file = folder.join(name);
        std::fs::write(&file, header).expect("a file");
        file
    };

    let ours = at("ours", an_elf(0xb7, Some(2)));
    let other_processor = at("other", an_elf(0x3e, Some(2)));
    let not_an_appimage = at("plain", an_elf(0xb7, None));

    assert_eq!(an_appimage_for(&ours, "aarch64"), Ok(()));
    assert_eq!(
        an_appimage_for(&other_processor, "aarch64"),
        Err(UpdateError::NotOursToReplace)
    );
    assert_eq!(
        an_appimage_for(&not_an_appimage, "aarch64"),
        Err(UpdateError::NotOurs)
    );
}

/// An AppImage laid out the way the system mounts one: the file, and the folder its program runs
/// from inside.
struct Mounted {
    folder: AFolder,
    file: PathBuf,
    mounted: PathBuf,
    program: PathBuf,
}

impl Mounted {
    fn new(name: &str) -> Self {
        let folder = AFolder::new(name);
        let file = folder.join("Lyonoyl.AppImage");
        std::fs::write(&file, an_elf(0xb7, Some(2))).expect("the AppImage");
        let mounted = folder.join(".mount_Lyonoy");
        std::fs::create_dir_all(mounted.join("usr/bin")).expect("mounted");
        let mounted = mounted.canonicalize().expect("where it is");
        let program = mounted.join("usr/bin/lyonoyl");

        Self {
            folder,
            file,
            mounted,
            program,
        }
    }

    fn found(&self, appimage: &Path, appdir: &Path, program: &Path) -> Option<PathBuf> {
        the_appimage(
            Some(appimage.as_os_str().to_owned()),
            Some(appdir.as_os_str().to_owned()),
            program,
        )
    }
}

#[test]
fn a_program_running_inside_its_appimage_is_that_appimage() {
    let it = Mounted::new("inside");

    assert_eq!(
        it.found(&it.file, &it.mounted, &it.program),
        Some(it.file.clone())
    );
}

/// Started from inside another AppImage, a program inherits that one's variables: they name a
/// file, and a folder this program does not run from.
#[test]
fn a_program_that_inherited_another_appimages_variables_is_not_that_appimage() {
    let it = Mounted::new("inherited");

    assert_eq!(
        it.found(&it.file, &it.mounted, Path::new("/usr/bin/lyonoyl")),
        None
    );
}

#[test]
fn only_an_appimage_named_whole_and_not_through_a_link_is_one() {
    let it = Mounted::new("named");
    let link = it.folder.join("link.AppImage");
    std::os::unix::fs::symlink(&it.file, &link).expect("a link");
    let plain = it.folder.join("plain");
    std::fs::write(&plain, an_elf(0xb7, None)).expect("an ELF file");

    assert_eq!(it.found(&link, &it.mounted, &it.program), None);
    assert_eq!(it.found(&plain, &it.mounted, &it.program), None);
    assert_eq!(
        it.found(Path::new("Lyonoyl.AppImage"), &it.mounted, &it.program),
        None,
        "a file named relative to wherever this was started"
    );
    assert_eq!(
        it.found(&it.folder.join("gone.AppImage"), &it.mounted, &it.program),
        None
    );
}

#[test]
fn a_program_with_neither_variable_is_no_appimage() {
    let it = Mounted::new("neither");

    assert_eq!(
        the_appimage(None, Some(it.mounted.as_os_str().to_owned()), &it.program),
        None
    );
    assert_eq!(
        the_appimage(Some(it.file.as_os_str().to_owned()), None, &it.program),
        None
    );
}

/// The AppImage that came down goes beside the running one with the running one's permissions,
/// and the download is no longer where it was.
#[test]
fn the_appimage_that_came_down_is_put_beside_the_running_one_with_its_permissions() {
    let folder = AFolder::new("beside");
    let running = folder.join("Lyonoyl.AppImage");
    std::fs::write(&running, "running").expect("running");
    std::fs::set_permissions(&running, std::fs::Permissions::from_mode(0o750)).expect("set");
    let download = folder.join("download");
    std::fs::write(&download, "arrived").expect("came down");
    std::fs::set_permissions(&download, std::fs::Permissions::from_mode(0o600)).expect("set");
    let brought = folder.join(".Lyonoyl.AppImage-1.2.0");

    assert_eq!(moved_beside(&download, &brought, &running), Ok(()));

    assert_eq!(
        std::fs::read_to_string(&brought).expect("brought"),
        "arrived"
    );
    assert_eq!(
        std::fs::metadata(&brought)
            .expect("brought")
            .permissions()
            .mode()
            & 0o777,
        0o750
    );
    assert!(!download.exists());
}

#[test]
fn the_package_holding_a_program_is_read_from_what_dpkg_prints() {
    let program = Path::new("/usr/bin/lyonoyl");

    assert_eq!(
        the_package_named("lyonoyl-mail: /usr/bin/lyonoyl\n", program),
        Some("lyonoyl-mail".to_owned())
    );
    // One kept for each architecture is named with its architecture.
    assert_eq!(
        the_package_named("lyonoyl-mail:arm64: /usr/bin/lyonoyl\n", program),
        Some("lyonoyl-mail".to_owned())
    );
    // Moved aside by another package: the line saying so is not a package holding it.
    assert_eq!(
        the_package_named(
            "diversion by other from: /usr/bin/lyonoyl\ndiversion by other to: /usr/bin/lyonoyl.real\nlyonoyl-mail: /usr/bin/lyonoyl\n",
            program
        ),
        Some("lyonoyl-mail".to_owned())
    );
}

#[test]
fn a_program_held_by_no_package_or_by_several_is_no_packages() {
    let program = Path::new("/usr/bin/lyonoyl");

    assert_eq!(the_package_named("", program), None);
    assert_eq!(
        the_package_named("lyonoyl-mail: /usr/bin/other\n", program),
        None
    );
    assert_eq!(
        the_package_named("one, two: /usr/bin/lyonoyl\n", program),
        None
    );
    assert_eq!(
        the_package_named("one: /usr/bin/lyonoyl\ntwo: /usr/bin/lyonoyl\n", program),
        None
    );
}

#[test]
fn a_packages_fields_are_read_as_dpkg_deb_prints_them() {
    let fields = the_fields("Package: lyonoyl-mail\nArchitecture: arm64\nVersion: 1.2.0\n");

    assert_eq!(
        fields,
        BTreeMap::from([
            ("Architecture", "arm64"),
            ("Package", "lyonoyl-mail"),
            ("Version", "1.2.0")
        ])
    );
    assert!(the_fields("").is_empty());
}

/// The system's programs, stood in for: `dpkg-query` answering for the program and its package,
/// and `pkexec` and `apt-get` there to be run.
fn tools_in(folder: &AFolder, holding: &str, architecture: &str, pkexec_ends: i32) -> Tools {
    // One stand-in answering both questions dpkg-query is asked: by the first argument.
    let query = folder.join("dpkg-query");
    std::fs::write(
        &query,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" >> '{handed}'\ncase \"$1\" in --search) printf '%s' '{holding}' ;; --show) printf '%s' '{architecture}' ;; esac\n",
            handed = folder.join("dpkg-query.handed").display(),
        ),
    )
    .expect("a stand-in");
    std::fs::set_permissions(&query, std::fs::Permissions::from_mode(0o755)).expect("it runs");

    Tools {
        query,
        deb: folder.a_program(
            "dpkg-deb",
            "Package: lyonoyl-mail\nArchitecture: arm64\nVersion: 1.2.0\n",
            0,
        ),
        as_root: folder.a_program("pkexec", "", pkexec_ends),
        installer: folder.a_program("apt-get", "", 0),
    }
}

#[test]
fn a_program_a_package_installed_is_that_package_as_dpkg_has_it() {
    let folder = AFolder::new("package");
    let tools = tools_in(&folder, "lyonoyl-mail: /usr/bin/lyonoyl\n", "arm64\n", 0);

    assert_eq!(
        the_package_of(Path::new("/usr/bin/lyonoyl"), &tools),
        Some(Package {
            name: "lyonoyl-mail".to_owned(),
            architecture: "arm64".to_owned()
        })
    );
    assert_eq!(
        folder.handed_to("dpkg-query"),
        Some(
            [
                "--search",
                "/usr/bin/lyonoyl",
                "--show",
                "--showformat=${Architecture}",
                "lyonoyl-mail"
            ]
            .map(str::to_owned)
            .to_vec()
        )
    );
}

#[test]
fn a_program_outside_usr_is_not_asked_about() {
    let folder = AFolder::new("by-hand");
    let tools = tools_in(&folder, "lyonoyl-mail: /opt/lyonoyl\n", "arm64\n", 0);

    assert_eq!(the_package_of(Path::new("/opt/lyonoyl"), &tools), None);
    assert_eq!(folder.handed_to("dpkg-query"), None);
}

/// A package's program the system has no way to replace is not one an update replaces: nothing
/// could install the next version.
#[test]
fn a_package_with_nothing_to_install_it_with_is_not_one_to_replace() {
    let folder = AFolder::new("no-pkexec");
    let mut tools = tools_in(&folder, "lyonoyl-mail: /usr/bin/lyonoyl\n", "arm64\n", 0);
    tools.as_root = folder.join("missing");

    assert_eq!(the_package_of(Path::new("/usr/bin/lyonoyl"), &tools), None);
}

/// The system's programs are named by where a Debian system keeps them, never looked for on the
/// path, which whoever starts this program decides.
#[test]
fn the_systems_programs_are_named_where_debian_keeps_them() {
    let tools = Tools::the_systems();

    assert_eq!(
        [tools.query, tools.deb, tools.as_root, tools.installer],
        [
            "/usr/bin/dpkg-query",
            "/usr/bin/dpkg-deb",
            "/usr/bin/pkexec",
            "/usr/bin/apt-get"
        ]
        .map(PathBuf::from)
    );
}

fn the_package() -> Package {
    Package {
        name: "lyonoyl-mail".to_owned(),
        architecture: "arm64".to_owned(),
    }
}

fn version(written: &str) -> Version {
    Version::parse(written).expect("a version")
}

#[test]
fn the_package_that_came_down_is_installed_by_the_system_as_root() {
    let folder = AFolder::new("installs");
    let tools = tools_in(&folder, "", "", 0);
    let file = folder.join("1.2.0-lyonoyl-mail-linux-arm64.deb");

    assert_eq!(
        installed(&the_package(), &file, version("1.2.0"), &tools),
        Ok(())
    );
    assert_eq!(
        folder.handed_to("pkexec"),
        Some(
            [
                tools.installer.to_str().expect("a path"),
                "install",
                "--yes",
                "--no-install-recommends",
                "--no-remove",
                "-o",
                "DPkg::Lock::Timeout=300",
                file.to_str().expect("a path"),
            ]
            .map(str::to_owned)
            .to_vec()
        )
    );
    assert_eq!(
        folder.handed_to("dpkg-deb"),
        Some(
            [
                "--field",
                file.to_str().expect("a path"),
                "Package",
                "Architecture",
                "Version"
            ]
            .map(str::to_owned)
            .to_vec()
        )
    );
}

#[test]
fn a_person_who_dismisses_the_password_question_has_stopped_the_update() {
    let folder = AFolder::new("dismissed");
    let tools = tools_in(&folder, "", "", 126);

    assert_eq!(
        installed(
            &the_package(),
            &folder.join("p.deb"),
            version("1.2.0"),
            &tools
        ),
        Err(UpdateError::Stopped)
    );
}

#[test]
fn an_install_the_system_did_not_allow_or_finish_is_a_copy_it_could_not_replace() {
    for code in [1, 100, 127] {
        let folder = AFolder::new(&format!("refused-{code}"));
        let tools = tools_in(&folder, "", "", code);

        assert_eq!(
            installed(
                &the_package(),
                &folder.join("p.deb"),
                version("1.2.0"),
                &tools
            ),
            Err(UpdateError::NotOursToReplace),
            "pkexec ending with {code}"
        );
    }
}

/// Nothing runs as root for a file that is not the package, for its architecture, at the version
/// offered.
#[test]
fn a_package_file_that_is_not_the_one_offered_is_never_installed() {
    for (fields, refused) in [
        (
            "Package: other\nArchitecture: arm64\nVersion: 1.2.0\n",
            UpdateError::NotOurs,
        ),
        (
            "Package: lyonoyl-mail\nArchitecture: amd64\nVersion: 1.2.0\n",
            UpdateError::NotOursToReplace,
        ),
        (
            "Package: lyonoyl-mail\nArchitecture: arm64\nVersion: 1.1.9\n",
            UpdateError::NotTheVersionOffered,
        ),
        ("", UpdateError::NotOurs),
    ] {
        let folder = AFolder::new("not-offered");
        let mut tools = tools_in(&folder, "", "", 0);
        tools.deb = folder.a_program("dpkg-deb", fields, 0);

        assert_eq!(
            installed(
                &the_package(),
                &folder.join("p.deb"),
                version("1.2.0"),
                &tools
            ),
            Err(refused),
            "{fields:?}"
        );
        assert_eq!(folder.handed_to("pkexec"), None, "{fields:?} ran as root");
    }
}

#[test]
fn a_file_dpkg_cannot_read_as_a_package_is_never_installed() {
    let folder = AFolder::new("unreadable");
    let mut tools = tools_in(&folder, "", "", 0);
    tools.deb = folder.a_program("dpkg-deb", "", 2);

    assert_eq!(
        installed(
            &the_package(),
            &folder.join("p.deb"),
            version("1.2.0"),
            &tools
        ),
        Err(UpdateError::NotOurs)
    );
    assert_eq!(folder.handed_to("pkexec"), None);
}
