//! What is dropped on the window, where the core has to take it from the system itself.
//!
//! On macOS and Windows the engine hands the page what is dropped, and the page passes on its name
//! and its bytes. WebKitGTK keeps dropped files from every page, since a page could make a drag up
//! and be handed whatever file it named. So on Linux the core takes them from GTK, beside the
//! engine, and the window is told of each by a name, a size and a token: a path never crosses, in
//! either direction (invariant 12).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::dialog::{read_to_attach, LARGEST_TO_ATTACH};
use crate::ports::file_import::FileImportError;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod promised;
#[cfg(target_os = "linux")]
pub use linux::listen;
#[cfg(target_os = "macos")]
pub use promised::take_away_the_copy;

/// Nothing to take away: the engine that leaves a copy of what is dropped is the one on macOS.
#[cfg(not(target_os = "macos"))]
pub fn take_away_the_copy(_name: &str, _bytes: &[u8]) {}

/// What was last dropped on the window, from the drop until each file of it is asked for.
///
/// Where it lies and nothing more: a film dropped by mistake is gigabytes, and nothing of a file is
/// read before it is attached.
#[derive(Clone, Default)]
pub struct DroppedOnWindow {
    held: Arc<Mutex<Held>>,
}

#[derive(Default)]
struct Held {
    /// Where the last drop lies, until the window asks what was dropped.
    places: Vec<PathBuf>,
    /// Where each thing the window was told of lies, by the token it was told under.
    told: HashMap<String, PathBuf>,
}

/// What the window is told of one thing dropped on it.
#[derive(Debug, PartialEq, Eq)]
pub struct Dropped {
    pub token: String,
    /// As the disk has it. It is made safe once it is attached, and until then a person tells the
    /// file by it among the ones they dropped.
    pub name: String,
    pub bytes: u64,
    pub folder: bool,
}

impl DroppedOnWindow {
    /// Keeps where a drop lies, in place of the one before it.
    #[cfg(any(target_os = "linux", test))]
    pub(crate) fn keep(&self, places: Vec<PathBuf>) {
        self.held().places = places;
    }

    /// What was last dropped, in order, each under a token of its own. Answered once a drop.
    ///
    /// A link is told of as what it leads to, and what the disk no longer answers for as an empty
    /// file: it is refused as it is read.
    pub fn told(&self, mut token: impl FnMut() -> String) -> Vec<Dropped> {
        let places = std::mem::take(&mut self.held().places);

        // Asked of the disk with nothing held: one on a network may take its time.
        let told: Vec<_> = places
            .into_iter()
            .map(|place| {
                let about = std::fs::metadata(&place).ok();
                let dropped = Dropped {
                    token: token(),
                    name: name_of(&place),
                    bytes: about.as_ref().map_or(0, std::fs::Metadata::len),
                    folder: about.is_some_and(|about| about.is_dir()),
                };
                (dropped, place)
            })
            .collect();

        self.held().told = told
            .iter()
            .map(|(dropped, place)| (dropped.token.clone(), place.clone()))
            .collect();
        told.into_iter().map(|(dropped, _)| dropped).collect()
    }

    /// The name and the bytes of a file the window was told of. Each token is good for one reading.
    pub fn read(&self, token: &str) -> Result<(String, Vec<u8>), FileImportError> {
        let place = self
            .held()
            .told
            .remove(token)
            .ok_or(FileImportError::NotRead)?;

        read_to_attach(&place, LARGEST_TO_ATTACH).map(|bytes| (name_of(&place), bytes))
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The last part of a path, which is all of it that leaves the core.
fn name_of(place: &Path) -> String {
    place
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// What another program drags over the window, by what GTK says of it.
///
/// It says that files left the window before it says that they were dropped on it, and of files
/// that only passed over, the first alone. So a drop is of what left last, and of nothing where
/// what left last was no file: a line of text dropped after files passed over drops none of them.
#[cfg(any(target_os = "linux", test))]
#[derive(Default)]
struct Dragged {
    over: Vec<PathBuf>,
    left: Vec<PathBuf>,
}

#[cfg(any(target_os = "linux", test))]
impl Dragged {
    fn over(&mut self, places: Vec<PathBuf>) {
        self.over = places;
    }

    fn left(&mut self) {
        self.left = std::mem::take(&mut self.over);
    }

    fn dropped(&mut self) -> Vec<PathBuf> {
        std::mem::take(&mut self.left)
    }
}

#[cfg(test)]
mod tests;
