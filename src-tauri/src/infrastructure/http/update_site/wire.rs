//! Where the project's site answers for updates, and what it serves there.
//!
//! The paths are the site's half of what every copy asks by, and a copy that shipped asks by them
//! for as long as it runs. What the site serves is carried as it came: the manifest is the
//! project's own document, under its seal, and it is read by the updater once the seal over these
//! very bytes is checked — never here.

use lyonoyl_domain::version::Version;

use crate::infrastructure::updates::providers::Installation;

/// The project's own site.
///
/// The product's own address, which names the product and nobody else. A literal rather than
/// something read from the environment: a build that had to be told where to look is a build whose
/// check is dead in every copy nobody configured.
pub(super) const SITE: &str = "https://lyonoyl.com/";

/// What a small document — the manifest, a seal — is asked for as.
pub(super) const A_DOCUMENT: &str = "application/json, text/plain";

/// What a file of a release is asked for as.
pub(super) const A_FILE: &str = "application/octet-stream";

/// Where the manifest for a kind of copy is, under `root`: the shape of manifest it reads, then
/// the folder of that kind. A manifest of another shape, or for another kind, is a file beside this
/// one rather than a change to it.
pub(super) fn the_manifest_at(root: &str, installation: Installation) -> String {
    format!("{root}updates/v1/{}/latest.json", installation.folder())
}

/// Where a release keeps its files, under `root`: under its version.
pub(super) fn the_folder_of(root: &str, version: Version) -> String {
    format!("{root}releases/{version}/")
}

/// Where the seal over a file is: beside it, under its whole name with `.minisig` added, as the
/// format names a seal.
pub(super) fn the_seal_over(file: &str) -> String {
    format!("{file}.minisig")
}

/// A small document as the site served it: its text, whole, and nothing in it read.
pub(super) struct Document(pub String);

impl Document {
    /// The document, or nothing when what came is not text.
    pub(super) fn read(bytes: Vec<u8>) -> Option<Self> {
        String::from_utf8(bytes).ok().map(Self)
    }
}
