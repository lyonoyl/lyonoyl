use super::*;

/// A folder of its own for one test, gone with it.
pub(super) struct Folder(PathBuf);

impl Folder {
    pub(super) fn of(test: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("lyonoyl-dropped-{test}-{}", std::process::id()));
        std::fs::remove_dir_all(&path).ok();
        std::fs::create_dir_all(&path).expect("a folder");
        Self(path)
    }

    pub(super) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

/// Tokens a test can name: `t1`, `t2` and so on.
fn counted() -> impl FnMut() -> String {
    let mut so_far = 0;
    move || {
        so_far += 1;
        format!("t{so_far}")
    }
}

fn dropped(token: &str, name: &str, bytes: u64, folder: bool) -> Dropped {
    Dropped {
        token: token.to_owned(),
        name: name.to_owned(),
        bytes,
        folder,
    }
}

#[test]
fn the_window_is_told_of_each_thing_dropped_by_its_name_and_never_where_it_lies() {
    let folder = Folder::of("told");
    let notes = folder.path().join("notes.txt");
    let photos = folder.path().join("Photos");
    let gone = folder.path().join("gone.txt");
    std::fs::write(&notes, b"five!").expect("a file");
    std::fs::create_dir(&photos).expect("a folder");
    let held = DroppedOnWindow::default();

    held.keep(vec![notes, photos.clone(), gone]);
    let told = held.told(counted());

    assert_eq!(
        told.iter()
            .map(|one| (one.token.as_str(), one.name.as_str(), one.folder))
            .collect::<Vec<_>>(),
        vec![
            ("t1", "notes.txt", false),
            ("t2", "Photos", true),
            // Told of all the same: what cannot go is said by its name, and it is the reading that
            // finds it gone.
            ("t3", "gone.txt", false),
        ]
    );
    assert_eq!((told[0].bytes, told[2].bytes), (5, 0));
}

#[cfg(unix)]
#[test]
fn a_link_is_told_of_as_what_it_leads_to_and_read_as_it() {
    use std::os::unix::fs::symlink;

    let folder = Folder::of("links");
    let inside = |name: &str| folder.path().join(name);
    std::fs::write(inside("notes.txt"), b"five!").expect("a file");
    std::fs::create_dir(inside("Photos")).expect("a folder");
    symlink(inside("notes.txt"), inside("to a file")).expect("a link");
    symlink(inside("Photos"), inside("to a folder")).expect("a link");
    let held = DroppedOnWindow::default();

    held.keep(vec![inside("to a file"), inside("to a folder")]);
    let told = held.told(counted());

    assert_eq!(told[0], dropped("t1", "to a file", 5, false));
    assert!(told[1].folder, "a link to a folder was told of as a file");
    assert_eq!(
        held.read("t1"),
        Ok(("to a file".to_owned(), b"five!".to_vec()))
    );
}

#[test]
fn a_drop_is_told_of_once_and_the_next_one_takes_its_place() {
    // Told of again, a drop that was attached would be attached to the next message as well.
    let folder = Folder::of("once");
    let first = folder.path().join("first.txt");
    let second = folder.path().join("second.txt");
    std::fs::write(&first, b"first").expect("a file");
    std::fs::write(&second, b"second").expect("a file");
    let held = DroppedOnWindow::default();
    let mut token = counted();

    held.keep(vec![first.clone()]);
    held.keep(vec![second.clone()]);
    assert_eq!(
        held.told(&mut token),
        vec![dropped("t1", "second.txt", 6, false)]
    );
    held.keep(vec![first]);
    assert_eq!(
        held.told(&mut token),
        vec![dropped("t2", "first.txt", 5, false)]
    );
    assert_eq!(
        held.read("t1"),
        Err(FileImportError::NotRead),
        "a file of the drop before was read"
    );
    assert_eq!(held.told(&mut token), vec![]);
}

#[test]
fn a_token_is_good_for_one_reading_and_any_other_for_none() {
    let folder = Folder::of("token");
    let notes = folder.path().join("notes.txt");
    std::fs::write(&notes, b"five!").expect("a file");
    let held = DroppedOnWindow::default();
    held.keep(vec![notes]);
    held.told(counted());

    assert_eq!(held.read("t2"), Err(FileImportError::NotRead));
    assert_eq!(
        held.read("t1"),
        Ok(("notes.txt".to_owned(), b"five!".to_vec()))
    );
    assert_eq!(held.read("t1"), Err(FileImportError::NotRead));
}

#[test]
fn what_is_dropped_is_read_within_the_bounds_a_chosen_file_is() {
    // A folder and a device are no files, and a film is refused before a byte of it is read: read
    // whole, either would take this machine's memory with it.
    let folder = Folder::of("bounds");
    let film = folder.path().join("film.mov");
    std::fs::File::create(&film)
        .and_then(|file| file.set_len(LARGEST_TO_ATTACH + 1))
        .expect("a file");
    let held = DroppedOnWindow::default();

    held.keep(vec![
        film,
        folder.path().to_owned(),
        PathBuf::from("/dev/zero"),
    ]);
    held.told(counted());

    assert_eq!(held.read("t1"), Err(FileImportError::TooLarge));
    assert_eq!(held.read("t2"), Err(FileImportError::NotRead));
    assert_eq!(held.read("t3"), Err(FileImportError::NotRead));
}

#[test]
fn a_drop_is_of_what_left_the_window_last_and_of_nothing_that_passed_over_it_before() {
    let files = |name: &str| vec![PathBuf::from(name)];
    let none: Vec<PathBuf> = Vec::new();
    let mut dragged = Dragged::default();

    // Dropped as GTK tells it: over, away, dropped.
    dragged.over(files("one"));
    dragged.left();
    assert_eq!(dragged.dropped(), files("one"));
    assert_eq!(dragged.dropped(), none, "the same files, dropped once");

    // Carried over the window and away, and then a line of text dropped, which names no file.
    dragged.over(files("one"));
    dragged.left();
    dragged.left();
    assert_eq!(dragged.dropped(), none, "a file that only passed over");
}
