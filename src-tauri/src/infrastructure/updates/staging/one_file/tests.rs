use super::*;

/// A folder of its own for one test, holding the running file and nothing else.
struct AFolder {
    at: PathBuf,
    running: PathBuf,
}

impl AFolder {
    fn holding_a_running_file(name: &str) -> Self {
        let at =
            std::env::temp_dir().join(format!("lyonoyl-one-file-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&at);
        std::fs::create_dir_all(&at).expect("a folder");
        let running = at.join("lyonoyl.exe");
        std::fs::write(&running, "running").expect("the running file");

        Self { at, running }
    }

    /// What is where the running file is.
    fn running_now(&self) -> String {
        std::fs::read_to_string(&self.running).expect("a file where the running one was")
    }

    /// What is in the folder, by name.
    fn in_it(&self) -> Vec<String> {
        let mut named: Vec<String> = std::fs::read_dir(&self.at)
            .expect("the folder")
            .map(|entry| {
                entry
                    .expect("an entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        named.sort();
        named
    }
}

impl Drop for AFolder {
    fn drop(&mut self) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&self.at, std::fs::Permissions::from_mode(0o755));
        }
        let _ = std::fs::remove_dir_all(&self.at);
    }
}

fn version() -> Version {
    Version::parse("1.2.0").expect("a version")
}

/// What a release would bring: the next version's file, written where it is asked to be.
fn arriving(brought: &Path) -> Result<(), UpdateError> {
    std::fs::write(brought, "arrived").map_err(written_beside)
}

#[test]
fn a_file_that_passes_takes_the_running_files_place_and_leaves_nothing_beside_it() {
    let folder = AFolder::holding_a_running_file("passes");

    let swapped = put_in_place_of(&folder.running, version(), arriving, |_| Ok(()));

    assert_eq!(swapped, Ok(()));
    assert_eq!(folder.running_now(), "arrived");
    assert_eq!(folder.in_it(), ["lyonoyl.exe"]);
}

/// It is held to what it must be where it was written, beside the running file under a name
/// nobody opens, and before anything is renamed.
#[test]
fn what_came_down_is_asked_about_beside_the_running_file_before_it_moves() {
    let folder = AFolder::holding_a_running_file("asked");
    let mut asked_of = None;

    let swapped = put_in_place_of(&folder.running, version(), arriving, |arrived| {
        asked_of = Some((
            arrived.to_path_buf(),
            std::fs::read_to_string(arrived).expect("what came down"),
            std::fs::read_to_string(&folder.running).expect("the running file"),
        ));
        Ok(())
    });

    assert_eq!(swapped, Ok(()));
    assert_eq!(
        asked_of,
        Some((
            folder.at.join(".lyonoyl.exe-1.2.0"),
            "arrived".to_owned(),
            "running".to_owned()
        ))
    );
}

#[test]
fn a_file_that_is_refused_leaves_the_running_one_in_place_and_nothing_beside_it() {
    let folder = AFolder::holding_a_running_file("refused");

    let refused = put_in_place_of(&folder.running, version(), arriving, |_| {
        Err(UpdateError::NotOurs)
    });

    assert_eq!(refused, Err(UpdateError::NotOurs));
    assert_eq!(folder.running_now(), "running");
    assert_eq!(folder.in_it(), ["lyonoyl.exe"]);
}

/// A file cut short on its way — a full disk, a ceiling — is never asked about, and nothing of
/// it stays.
#[test]
fn a_file_that_could_not_be_written_is_never_asked_about_and_leaves_nothing() {
    let folder = AFolder::holding_a_running_file("unwritten");
    let mut asked = false;

    let failed = put_in_place_of(
        &folder.running,
        version(),
        |brought| {
            std::fs::write(brought, "half").expect("a start");
            Err(UpdateError::Unavailable)
        },
        |_| {
            asked = true;
            Ok(())
        },
    );

    assert_eq!(failed, Err(UpdateError::Unavailable));
    assert!(!asked, "a file that never arrived whole was asked about");
    assert_eq!(folder.running_now(), "running");
    assert_eq!(folder.in_it(), ["lyonoyl.exe"]);
}

/// The second rename failing puts the running file back where it was: the one way a swap could
/// otherwise leave nothing at all in its place.
#[test]
fn a_second_rename_that_fails_puts_the_running_file_back() {
    let folder = AFolder::holding_a_running_file("undone");

    // What came down vanishes once it has been asked about, so only the second rename fails.
    let failed = put_in_place_of(&folder.running, version(), arriving, |arrived| {
        std::fs::remove_file(arrived).expect("gone");
        Ok(())
    });

    assert_eq!(failed, Err(UpdateError::Unavailable));
    assert_eq!(folder.running_now(), "running");
    assert_eq!(folder.in_it(), ["lyonoyl.exe"]);
}

/// What an earlier swap left — one cut short, and an old program Windows had not let go of — is
/// cleared before this one writes anything, and nothing else in the folder is touched.
#[test]
fn what_an_earlier_swap_left_is_cleared_and_nothing_else() {
    let folder = AFolder::holding_a_running_file("earlier");
    for (name, what) in [
        (".lyonoyl.exe-1.1.0", "cut short"),
        (".lyonoyl.exe-previous-1.0.0", "an old program"),
        ("uninstall.exe", "the installer's"),
        (".lyonoyl-1.1.0", "another name"),
        ("lyonoyl.exe-notes", "no dot"),
    ] {
        std::fs::write(folder.at.join(name), what).expect("left");
    }
    std::fs::create_dir(folder.at.join(".lyonoyl.exe-a-folder")).expect("a folder");

    assert_eq!(
        put_in_place_of(&folder.running, version(), arriving, |_| Ok(())),
        Ok(())
    );

    assert_eq!(folder.running_now(), "arrived");
    assert_eq!(
        folder.in_it(),
        [
            ".lyonoyl-1.1.0",
            ".lyonoyl.exe-a-folder",
            "lyonoyl.exe",
            "lyonoyl.exe-notes",
            "uninstall.exe"
        ]
    );
}

#[test]
fn clearing_answers_whether_anything_is_left() {
    let folder = AFolder::holding_a_running_file("clearing");
    std::fs::write(folder.at.join(".lyonoyl.exe-previous-1.1.0"), "old").expect("left");

    assert!(clear_beside(&folder.running));
    assert_eq!(folder.in_it(), ["lyonoyl.exe"]);
    assert!(
        clear_beside(&folder.running),
        "nothing to clear is all cleared"
    );
}

/// A file that will not go is reported, so the start can ask again once the program holding it
/// has ended. A folder nobody may change stands in for a program Windows holds.
#[cfg(unix)]
#[test]
fn a_file_that_will_not_go_is_reported_as_left() {
    use std::os::unix::fs::PermissionsExt;

    let folder = AFolder::holding_a_running_file("held");
    std::fs::write(folder.at.join(".lyonoyl.exe-previous-1.1.0"), "old").expect("left");
    std::fs::set_permissions(&folder.at, std::fs::Permissions::from_mode(0o555)).expect("held");
    if std::fs::write(folder.at.join("probe"), "").is_ok() {
        // Running as somebody every folder lets write, which no test of this can be.
        return;
    }

    assert!(!clear_beside(&folder.running));
}

/// A folder the copy may not write is a copy it cannot replace, and that is what is said.
#[cfg(unix)]
#[test]
fn a_running_file_in_a_folder_nobody_may_write_is_not_one_to_replace() {
    use std::os::unix::fs::PermissionsExt;

    let folder = AFolder::holding_a_running_file("locked");
    std::fs::set_permissions(&folder.at, std::fs::Permissions::from_mode(0o555)).expect("locked");
    if std::fs::write(folder.at.join("probe"), "").is_ok() {
        return;
    }

    assert_eq!(
        put_in_place_of(&folder.running, version(), arriving, |_| Ok(())),
        Err(UpdateError::NotOursToReplace)
    );
    assert_eq!(folder.running_now(), "running");
}

/// A version put in place twice without a restart between: on Windows the program still running
/// keeps the name the first swap stepped it aside to, so the second steps aside elsewhere. A folder
/// stands in for that program, since nothing clears one either.
#[test]
fn a_name_an_earlier_swap_still_holds_is_passed_over() {
    let folder = AFolder::holding_a_running_file("held-name");
    std::fs::create_dir(folder.at.join(".lyonoyl.exe-previous-1.2.0-1")).expect("held");

    assert_eq!(
        put_in_place_of(&folder.running, version(), arriving, |_| Ok(())),
        Ok(())
    );

    assert_eq!(folder.running_now(), "arrived");
    assert_eq!(
        folder.in_it(),
        [".lyonoyl.exe-previous-1.2.0-1", "lyonoyl.exe"]
    );
}
