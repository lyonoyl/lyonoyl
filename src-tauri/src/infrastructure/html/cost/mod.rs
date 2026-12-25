//! What a message costs to read and to draw, and the bounds it is held to.
//!
//! `guards` bounds the reading: how many messages are read at one moment, for how long, and on what
//! stack. `nesting` bounds the markup as a tree, before anything is drawn from it and once more when
//! it is cleaned. `look` adds up what that tree has the engine do, in steps of the engine's own, with
//! what its tables, its faces, its letters, and its lines come to, each in a file of its own.

mod faces;
pub(super) mod guards;
pub(super) mod letters;
mod lines;
pub(super) mod look;
pub(crate) mod nesting;
mod tables;
