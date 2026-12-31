//! The copy WebKit leaves of a file another program only promised.
//!
//! A photograph dragged out of Photos, or an attachment out of Mail, is no file on the disk yet: the
//! program it comes from writes one once it is dropped. WebKit has it written into a folder of its
//! own in the system's temporary one, hands the page that copy, and leaves it there, for anything
//! running as the person to read long after the message has gone. So the core takes it away as soon
//! as it has the bytes.

use std::fs;
use std::path::{Component, Path};

/// How WebKit's name for that folder begins; the rest is random.
const FOLDER: &str = "WebKitDropDestination-";

/// Takes away the copy WebKit had made of a dropped file, known by the name and the bytes it came
/// with. A file that was on the disk already has none: the page is handed that one where it lies.
pub fn take_away_the_copy(name: &str, bytes: &[u8]) {
    take_away_in(&std::env::temp_dir(), name, bytes);
}

/// The newest copy alone: an older one of the same file was made for another program's window, which
/// may not have read it yet.
fn take_away_in(temporary: &Path, name: &str, bytes: &[u8]) {
    // The name is the window's word, so it is one name and never a way out of the folder.
    let mut parts = Path::new(name).components();
    let (Some(Component::Normal(name)), None) = (parts.next(), parts.next()) else {
        return;
    };
    let Ok(all) = fs::read_dir(temporary) else {
        return;
    };

    let newest = all
        .flatten()
        .filter(|one| one.file_name().to_string_lossy().starts_with(FOLDER))
        // Asked without following a link, here and of the copy: what one leads to is no copy.
        .filter(|one| one.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter(|one| holds(&one.path().join(name), bytes))
        .max_by_key(|one| one.metadata().and_then(|about| about.created()).ok());

    if let Some(folder) = newest.map(|one| one.path()) {
        fs::remove_file(folder.join(name)).ok();
        // Refused while another file of the same drop is still in it: that one takes it along.
        fs::remove_dir(&folder).ok();
    }
}

/// Whether this is a file of just these bytes. Weighed first, so nothing larger is read.
fn holds(copy: &Path, bytes: &[u8]) -> bool {
    fs::symlink_metadata(copy)
        .is_ok_and(|about| about.is_file() && about.len() == bytes.len() as u64)
        && fs::read(copy).is_ok_and(|read| read == bytes)
}

#[cfg(test)]
mod tests {
    use super::super::tests::Folder;
    use super::*;
    use std::os::unix::fs::symlink;
    use std::path::PathBuf;

    /// Writes a file into a folder of this name, as WebKit has a promised one written.
    fn written(temporary: &Folder, folder: &str, name: &str, bytes: &[u8]) -> PathBuf {
        let folder = temporary.path().join(folder);
        fs::create_dir_all(&folder).expect("a folder");
        let place = folder.join(name);
        fs::write(&place, bytes).expect("a file");
        place
    }

    #[test]
    fn the_copy_made_of_a_promised_file_goes_and_its_folder_with_the_last_of_the_drop() {
        let temporary = Folder::of("promised");
        let ours = "WebKitDropDestination-7fG6RGGR";
        let photo = written(&temporary, ours, "Ζήτα 1.jpg", b"photo");
        let other = written(&temporary, ours, "two.jpg", b"other");

        take_away_in(temporary.path(), "Ζήτα 1.jpg", b"photo");
        assert!(!photo.exists(), "the copy is still there");
        assert!(other.exists(), "a file nobody has read yet went as well");

        take_away_in(temporary.path(), "two.jpg", b"other");
        assert!(
            !temporary.path().join(ours).exists(),
            "an empty folder stays"
        );
    }

    #[test]
    fn of_two_copies_of_one_file_the_newest_goes_and_the_other_stays() {
        // The same photograph dropped on another program's window a moment before.
        let temporary = Folder::of("twice");
        // Named so that neither the order of the names nor the dates of the files gives it away.
        let before = written(&temporary, "WebKitDropDestination-b", "one.jpg", b"photo");
        let last = written(&temporary, "WebKitDropDestination-a", "one.jpg", b"photo");
        fs::File::options()
            .write(true)
            .open(&last)
            .and_then(|file| file.set_modified(std::time::UNIX_EPOCH))
            .expect("the day it was taken");

        take_away_in(temporary.path(), "one.jpg", b"photo");

        assert!(!last.exists(), "the copy just made is still there");
        assert!(before.exists(), "another program's copy was taken away");
    }

    #[test]
    fn nothing_but_that_copy_is_ever_taken_away() {
        let temporary = Folder::of("others");
        let ours = "WebKitDropDestination-7fG6RGGR";
        let original = written(&temporary, "Pictures", "one.jpg", b"photo");
        let beside = written(&temporary, ".", "one.jpg", b"photo");
        let changed = written(&temporary, ours, "one.jpg", b"PHOTO");
        let longer = written(&temporary, ours, "two.jpg", b"photo and more");
        symlink(&original, temporary.path().join(ours).join("link.jpg")).expect("a link");
        symlink(
            temporary.path().join("Pictures"),
            temporary.path().join("WebKitDropDestination-link"),
        )
        .expect("a link");

        for name in [
            "one.jpg",
            "two.jpg",
            "link.jpg",
            "../one.jpg",
            "../Pictures/one.jpg",
            "..",
            "",
        ] {
            take_away_in(temporary.path(), name, b"photo");
        }
        take_away_in(temporary.path(), &original.to_string_lossy(), b"photo");

        for kept in [original, beside, changed, longer] {
            assert!(kept.exists(), "taken away: {}", kept.display());
        }
        assert!(
            fs::symlink_metadata(temporary.path().join(ours).join("link.jpg")).is_ok(),
            "a link was taken for a copy"
        );
    }
}
