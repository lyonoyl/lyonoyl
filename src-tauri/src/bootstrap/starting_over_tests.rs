//! Starting over empties the folder named for this build and no other, and takes a link of that name
//! away without emptying what it points at.

use super::starting_over::start_over_in;

/// A folder of its own for one test of `start_over_in`, and the path of `name` inside it.
fn a_folder_called(case: &str, name: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let parent =
        std::env::temp_dir().join(format!("lyonoyl-start-over-{}-{case}", std::process::id()));
    std::fs::remove_dir_all(&parent).ok();
    std::fs::create_dir_all(&parent).expect("temp dir is creatable");
    let folder = parent.join(name);
    (parent, folder)
}

#[test]
fn starting_over_empties_the_folder_named_for_this_build_and_makes_it_again() {
    let (parent, folder) = a_folder_called("empties", "Lyonoyl Mail Clean");
    std::fs::create_dir_all(folder.join("accounts")).expect("a folder is makeable");
    std::fs::write(folder.join("profile.sqlite3"), b"a profile").expect("a file is writable");
    std::fs::write(folder.join("accounts").join("1.sqlite3"), b"mail").expect("a file is writable");

    start_over_in(&folder, "Lyonoyl Mail Clean").expect("its own folder is emptied");

    let left: Vec<_> = std::fs::read_dir(&folder)
        .expect("the folder is made again")
        .collect();
    assert!(left.is_empty(), "{} still holds {left:?}", folder.display());
    std::fs::remove_dir_all(&parent).ok();
}

#[test]
fn starting_over_makes_the_folder_when_there_is_none_yet() {
    let (parent, folder) = a_folder_called("makes", "Lyonoyl Mail Clean");

    start_over_in(&folder, "Lyonoyl Mail Clean").expect("a folder not there yet is made");

    assert!(folder.is_dir(), "{} was not made", folder.display());
    std::fs::remove_dir_all(&parent).ok();
}

/// The real profile is the one folder this must never empty: it is the only copy.
#[test]
fn starting_over_refuses_the_real_profile_and_leaves_it_whole() {
    let (parent, folder) = a_folder_called("refuses", "Lyonoyl Mail");
    std::fs::create_dir_all(&folder).expect("a folder is makeable");
    std::fs::write(folder.join("profile.sqlite3"), b"the only copy").expect("a file is writable");

    let refused = start_over_in(&folder, "Lyonoyl Mail Clean");

    assert!(
        refused.is_err(),
        "the real profile was taken for this build's"
    );
    assert_eq!(
        std::fs::read(folder.join("profile.sqlite3")).expect("the profile is still there"),
        b"the only copy"
    );
    std::fs::remove_dir_all(&parent).ok();
}

#[test]
fn starting_over_refuses_a_name_that_only_begins_like_its_own() {
    let (parent, folder) = a_folder_called("begins", "Lyonoyl Mail Clean old");
    std::fs::create_dir_all(&folder).expect("a folder is makeable");
    std::fs::write(folder.join("kept"), b"kept").expect("a file is writable");

    let refused = start_over_in(&folder, "Lyonoyl Mail Clean");

    assert!(refused.is_err(), "a longer name was taken for this build's");
    assert!(folder.join("kept").exists(), "what was there was removed");
    std::fs::remove_dir_all(&parent).ok();
}

/// A link with this build's name is taken away rather than followed: what it points at could be
/// the real profile.
#[cfg(unix)]
#[test]
fn starting_over_takes_a_link_away_without_emptying_what_it_points_at() {
    let (parent, folder) = a_folder_called("link", "Lyonoyl Mail Clean");
    let elsewhere = parent.join("Lyonoyl Mail");
    std::fs::create_dir_all(&elsewhere).expect("a folder is makeable");
    std::fs::write(elsewhere.join("profile.sqlite3"), b"the only copy")
        .expect("a file is writable");
    std::os::unix::fs::symlink(&elsewhere, &folder).expect("a link is makeable");

    start_over_in(&folder, "Lyonoyl Mail Clean").expect("the link is taken away");

    assert!(
        elsewhere.join("profile.sqlite3").exists(),
        "the link was followed, and what it points at emptied"
    );
    assert!(!folder.is_symlink(), "the link is still there");
    assert!(folder.is_dir(), "no folder was made in the link's place");
    std::fs::remove_dir_all(&parent).ok();
}
