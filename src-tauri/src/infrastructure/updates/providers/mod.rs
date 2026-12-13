//! Where the project's releases are to be had: the one interface the updater fetches through, and
//! the list of places a copy asks.
//!
//! A provider hands over what it is asked for by what it is — the manifest of the shape this build
//! reads, for a kind of copy, with the seal beside it, and a file of a release by its plain name —
//! and never by an address a manifest names. Everything it hands over is held to the seal and
//! the digest before anything is done with it, so a provider is trusted with nothing but being
//! there, and nothing above this module knows which places there are or how they are reached.
//!
//! A place is a network service of its own in `infrastructure/http/`, laid out as every network
//! service is, with a line in [`the_projects_providers`]; it is taken away by removing both.
//! Nothing else changes. The project's own site is `infrastructure/http/update_site/`.

use std::sync::Arc;

use tokio::runtime::Handle;

use lyonoyl_domain::version::Version;

use crate::infrastructure::http::update_site::SiteProvider;
use crate::infrastructure::http::HttpClient;
use crate::infrastructure::net::TransportPolicy;
use crate::ports::updates::{UpdateError, Watching};

/// The most a manifest, or the seal over it, may be: what a provider holds of either before it
/// gives up. The updater's own ceiling, the same one it reads a manifest to.
pub(crate) const LONGEST_MANIFEST: usize = super::the_manifest::LONGEST;

/// Which kind of copy a manifest is for.
///
/// Each kind is put in place its own way and takes a file of its own from a release, so each reads
/// a manifest of its own, in a folder named for it. The names are where every copy of the kind asks
/// for as long as it runs, so they never change once a release has carried them.
///
/// A copy is only ever of its own system's kinds, so the others are built nowhere on that system,
/// and each is allowed to go unbuilt there and only there: named on every system all the same,
/// since the folders are one list, and a blanket allow would hide a kind that really did go dead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Installation {
    /// An application bundle on a Mac, which takes its `.app.tar.gz`.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Mac,
    /// The program Windows's installer laid out, which takes the program gzipped, its `.exe.gz`.
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    Windows,
    /// An AppImage, which takes the next `.AppImage` whole.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    AppImage,
    /// A program a Debian package installed, which takes the next `.deb` for the system to install.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Deb,
}

impl Installation {
    /// The folder its manifest is in, under the manifest's shape.
    pub fn folder(self) -> &'static str {
        match self {
            Self::Mac => "macos",
            Self::Windows => "windows",
            Self::AppImage => "appimage",
            Self::Deb => "deb",
        }
    }
}

/// A manifest as a provider hands it over, with the seal that came beside it, neither of them read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sealed {
    pub manifest: String,
    pub seal: String,
}

/// A place the project publishes its releases to.
pub trait UpdateProvider: Send + Sync {
    /// What a release check calls this place in its report. Never written to the journal.
    ///
    /// Read by the release check alone, which runs as a test of this crate: nothing in a running
    /// copy needs a place's name, and only a build without the tests finds it unread.
    #[cfg_attr(not(test), allow(dead_code))]
    fn name(&self) -> &str;

    /// The manifest of the shape this build reads, for copies of the kind named, and the seal over
    /// it, each whole. Anything short of both is [`UpdateError::CouldNotAsk`].
    fn the_manifest(&self, installation: Installation) -> Result<Sealed, UpdateError>;

    /// One file of the release of `version`, by its plain name, whole and no larger than `at_most`,
    /// told how much has arrived as it arrives.
    ///
    /// Answering `false` to `watching` stops it, and the answer is then [`UpdateError::Stopped`]; a
    /// file that is not there or does not arrive whole is [`UpdateError::CouldNotAsk`].
    fn a_file(
        &self,
        version: Version,
        name: &str,
        at_most: usize,
        watching: Watching<'_>,
    ) -> Result<Vec<u8>, UpdateError>;
}

/// The places the project publishes to, in the order a copy asks them.
///
/// The one list there is: every copy asks these, and the release check asks the same ones the same
/// way before a manifest goes out.
pub fn the_projects_providers(
    policy: Arc<TransportPolicy>,
    runtime: Handle,
) -> Vec<Box<dyn UpdateProvider>> {
    vec![Box::new(SiteProvider::new(
        HttpClient::new(policy),
        runtime,
    ))]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The places every copy asks, in order: the project's site, and nothing else.
    #[test]
    fn a_copy_asks_the_projects_site_alone() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("a runtime");
        let policy = Arc::new(TransportPolicy::new().expect("a policy"));

        let names: Vec<String> = the_projects_providers(policy, runtime.handle().clone())
            .iter()
            .map(|provider| provider.name().to_owned())
            .collect();

        assert_eq!(names, ["lyonoyl.com"]);
    }

    /// The folders a release's manifests are published in and every copy asks: the Mac's where it
    /// always was, and one for each kind of copy beside it.
    #[test]
    fn each_kind_of_copy_reads_the_manifest_in_a_folder_of_its_own() {
        let folders = [
            Installation::Mac,
            Installation::Windows,
            Installation::AppImage,
            Installation::Deb,
        ]
        .map(Installation::folder);

        assert_eq!(folders, ["macos", "windows", "appimage", "deb"]);
    }
}
