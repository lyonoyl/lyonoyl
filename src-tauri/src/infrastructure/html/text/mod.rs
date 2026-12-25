//! Text: what somebody typed, shown as a document and sent as one.
//!
//! `document` shows it, with its addresses found by `links_in_text`, the places its columns matter by
//! `columns`, and somewhere to break its longest words by `long_words`. `typed` writes it as markup
//! for whoever it is sent to, and `text_instead` takes it out of markup this build will not draw.

mod columns;
pub(super) mod document;
pub(super) mod links_in_text;
pub(super) mod long_words;
pub(super) mod text_instead;
pub mod typed;
