//! What a message may say about how it looks.
//!
//! `styling` decides on a declaration and on an attribute, and `stylesheets` writes a message's own
//! sheet anew out of the rules that can do anything. The pictures either of them draws go the way
//! `styles_that_draw` sends them, and `colours` says whether the message paints itself.

pub(super) mod colours;
pub(super) mod styles_that_draw;
pub(super) mod stylesheets;
pub(super) mod styling;
