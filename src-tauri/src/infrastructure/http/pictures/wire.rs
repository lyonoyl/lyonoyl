//! What a host serves when a message points at a picture, as it serves it.
//!
//! The address comes from the message, so nothing here says where to ask. What is here is what
//! comes back: the kind the host claims, which decides nothing on its own, and bytes that open the
//! way a picture of a kind opens, or do not.

use crate::infrastructure::http::Fetched;

/// A picture as a host served it, before anything is made of it.
pub(super) struct Served {
    /// What the host called it, lowercased and without its parameters.
    pub claimed: String,
    pub bytes: Vec<u8>,
}

impl From<Fetched> for Served {
    fn from(fetched: Fetched) -> Self {
        Self {
            claimed: fetched.content_type,
            bytes: fetched.bytes,
        }
    }
}

impl Served {
    /// Whether these bytes open the way a picture of `kind` opens.
    ///
    /// Only the opening: enough to tell a picture from a page, which is what this is for. Nothing
    /// here decides whether a picture is safe — that is the kind's job, decided before this.
    pub(super) fn opens_as(&self, kind: &str) -> bool {
        let bytes = self.bytes.as_slice();
        let starts_with = |marker: &[u8]| bytes.starts_with(marker);

        match kind {
            "image/jpeg" => starts_with(&[0xFF, 0xD8, 0xFF]),
            "image/png" => starts_with(b"\x89PNG\r\n\x1a\n"),
            "image/gif" => starts_with(b"GIF87a") || starts_with(b"GIF89a"),
            "image/webp" => bytes.len() > 12 && starts_with(b"RIFF") && &bytes[8..12] == b"WEBP",
            "image/bmp" => starts_with(b"BM"),
            // A kind this build serves and has no marker for. Anything at all is better than
            // nothing, and an empty answer is still not a picture.
            _ => !bytes.is_empty(),
        }
    }
}
