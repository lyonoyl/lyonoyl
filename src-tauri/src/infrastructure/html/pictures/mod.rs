//! The pictures of a page that live somewhere else, once the page is whole: which are fetched, which
//! wait to be asked for, and which nobody can see, so that nothing ever fetches them.
//!
//! Fetching a picture tells its owner that the message was opened, when, and roughly from where. By
//! this point each of them stands on the page behind a name, whatever draws it, so the question is
//! put once, and about all of them together.

mod unseen;

use std::collections::HashSet;

use super::serving::names_in;
use crate::ports::body::{without_pictures, Pictures, RemotePicture};

/// A page whose pictures from somewhere else are settled.
pub(super) struct Settled {
    /// The page, drawing nothing where a picture is not fetched.
    pub(super) page: String,
    /// The ones to fetch, each drawn by the page under its name.
    pub(super) fetched: Vec<RemotePicture>,
    /// How many are fetched once somebody asks for them.
    pub(super) waiting: u32,
    /// How many nobody can see. They are fetched for nobody, asked for or not.
    pub(super) invisible: u32,
}

/// What becomes of each picture a page was found to point at.
///
/// An address that a picture somebody can see comes from as well is one of theirs: loading that one
/// tells its owner all the other could, so nothing is said to be blocked that was not.
pub(super) fn settled(page: String, pointed_at: Vec<RemotePicture>, remote: Pictures) -> Settled {
    // Only the ones on the page: what the cleaning dropped took some of the names with it.
    let pointed_at: Vec<RemotePicture> = {
        let on_the_page = names_in(&page);
        pointed_at
            .into_iter()
            .filter(|picture| on_the_page.contains(picture.name.as_str()))
            .collect()
    };

    let names = pointed_at
        .iter()
        .map(|picture| picture.name.as_str())
        .collect();
    let unseen = unseen::on_a_page(&page, &names);
    let seen: HashSet<&str> = pointed_at
        .iter()
        .filter(|picture| !unseen.contains(picture.name.as_str()))
        .map(|picture| picture.url.as_str())
        .collect();
    let (others, invisible): (Vec<&RemotePicture>, Vec<&RemotePicture>) = pointed_at
        .iter()
        .partition(|picture| seen.contains(picture.url.as_str()));

    let (fetched, waiting) = match remote {
        Pictures::Shown => (others, Vec::new()),
        Pictures::Blocked => (Vec::new(), others),
    };
    let taken_out = invisible
        .iter()
        .chain(&waiting)
        .map(|picture| picture.name.as_str())
        .collect();

    Settled {
        page: without_pictures(&page, &taken_out),
        waiting: waiting.len() as u32,
        invisible: invisible.len() as u32,
        fetched: fetched.into_iter().cloned().collect(),
    }
}

#[cfg(test)]
mod tests;
