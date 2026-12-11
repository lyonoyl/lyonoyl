//! Starting over. The build made for screenshots and the application at its first start empty the
//! folder they keep their profile in before anything opens a file there, so each begins from nothing
//! every time: the first writes its scene into it again, and the second meets it as a person starting
//! the application for the first time does.

use std::path::Path;

/// Empties the folder this build keeps its profile in, before anything opens a file there: the build
/// made for screenshots and the one that shows the first start begin from nothing every time.
#[cfg(any(feature = "screenshots", feature = "clean"))]
pub fn start_over(data: &Path) -> Result<(), String> {
    start_over_in(data, super::DATA_DIRECTORY)
}

/// [`start_over`], for a folder that has to be called `named`.
///
/// That folder and no other: its name is one no other build uses, and it is checked here rather
/// than trusted, because what follows removes everything in it. A link of that name is taken away
/// without being followed, so what it points at stays whole.
pub(super) fn start_over_in(data: &Path, named: &str) -> Result<(), String> {
    if data.file_name() != Some(std::ffi::OsStr::new(named)) {
        return Err(format!(
            "{} is not the folder this build keeps its profile in",
            data.display()
        ));
    }

    match std::fs::remove_dir_all(data) {
        Ok(()) => {}
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => {}
        Err(why) => return Err(format!("{}: {why}", data.display())),
    }

    std::fs::create_dir_all(data).map_err(|why| format!("{}: {why}", data.display()))
}
