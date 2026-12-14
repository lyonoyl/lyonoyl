//! The project's own site, `lyonoyl.com`, over HTTPS: where a copy asks whether a newer version is
//! out, and brings it down.
//!
//! It is asked for the manifest and its seal under `updates/`, and for a release's files under
//! `releases/<version>/` — the paths are in `wire.rs`. The site answers with each file or sends a
//! copy on to wherever it keeps it, which is its own business, and a copy follows it for a chain of
//! [`CHAIN`] addresses.
//!
//! One service over the client beside it, on the same road as pictures and server discovery: one
//! address policy, one set of deadlines, and an attempt towards every address a name answers with.
//! Every request names the product alone — not its version, which the question a person answers
//! before the first look does not mention. It is the updater's one place, an `UpdateProvider` in the
//! list every copy asks.

use tokio::runtime::Handle;

use lyonoyl_domain::version::Version;

use crate::infrastructure::http::HttpClient;
use crate::infrastructure::updates::providers::{
    Installation, Sealed, UpdateProvider, LONGEST_MANIFEST,
};
use crate::ports::updates::{UpdateError, Watching};
use wire::{Document, SITE};

/// How many addresses a chain of redirects may ask, the first one included.
///
/// The site chooses where each file is served from, and may send a copy on rather than answer
/// itself — to a release host whose address for its latest release is three requests on its own,
/// measured, and four with the site in front. What a copy takes is decided by the seal and the
/// digest and never by where a file came from, so a longer chain costs a copy nothing but time, and
/// the limit is what ends a loop.
pub(super) const CHAIN: usize = 10;

pub struct SiteProvider {
    client: HttpClient,
    runtime: Handle,
    /// Where the paths start: [`SITE`], or a host on this machine standing in for it in a test.
    root: String,
}

impl SiteProvider {
    pub fn new(client: HttpClient, runtime: Handle) -> Self {
        Self::at(SITE, client, runtime)
    }

    /// The same provider asking `root` instead of the site, so a test can be the site.
    pub(super) fn at(root: &str, client: HttpClient, runtime: Handle) -> Self {
        Self {
            client: client.following_at_most(CHAIN),
            runtime,
            root: root.to_owned(),
        }
    }

    /// One small document, whole, as the text it came as.
    fn small(&self, from: &str) -> Result<String, UpdateError> {
        let got = self
            .runtime
            .block_on(self.client.get(from, wire::A_DOCUMENT, LONGEST_MANIFEST))
            .map_err(|_| UpdateError::CouldNotAsk)?;

        Document::read(got.bytes)
            .map(|document| document.0)
            .ok_or(UpdateError::CouldNotAsk)
    }
}

impl UpdateProvider for SiteProvider {
    fn name(&self) -> &str {
        "lyonoyl.com"
    }

    fn the_manifest(&self, installation: Installation) -> Result<Sealed, UpdateError> {
        let at = wire::the_manifest_at(&self.root, installation);

        Ok(Sealed {
            manifest: self.small(&at)?,
            seal: self.small(&wire::the_seal_over(&at))?,
        })
    }

    fn a_file(
        &self,
        version: Version,
        name: &str,
        at_most: usize,
        watching: Watching<'_>,
    ) -> Result<Vec<u8>, UpdateError> {
        // Whether the person said stop. The client answers a read its caller refused the way it
        // answers a connection that ended early, and only the first is the person's own doing.
        let stopped = std::cell::Cell::new(false);
        let fetched = self.runtime.block_on(self.client.get_watching(
            &format!("{}{name}", wire::the_folder_of(&self.root, version)),
            wire::A_FILE,
            at_most,
            &mut |so_far, whole| {
                let going_on = watching(so_far as u64, whole.map(|whole| whole as u64));
                if !going_on {
                    stopped.set(true);
                }
                going_on
            },
        ));

        match fetched {
            Ok(file) => Ok(file.bytes),
            Err(_) if stopped.get() => Err(UpdateError::Stopped),
            Err(_) => Err(UpdateError::CouldNotAsk),
        }
    }
}

mod wire;

#[cfg(test)]
mod tests;
