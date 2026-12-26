//! What a message is made of.
//!
//! `pieces` says which of its parts are its body, in the order they are read, and `words` takes the
//! words out of them. `files` lists what it carries beside the body and hands it over, `written_in`
//! reads a picture the body holds in itself, and `original` is the whole of a message passed on in its
//! own form.

pub(super) mod files;
pub mod original;
pub(super) mod pieces;
pub(super) mod words;
pub(super) mod written_in;
