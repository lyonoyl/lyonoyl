//! Whether a newer version is out, bringing it down, and putting it in place.
//!
//! Nothing here names a protocol, an address or a path. What is offered carries a token this side
//! of the port cannot read and does not need to: how a version is fetched is the adapter's
//! business, and a port that handed a URL upward would be a port that had to be rewritten the day
//! the answer came from somewhere else.
//!
//! **An updater is the most dangerous thing in a desktop application**: it brings down code and
//! runs it as the person. Two rules follow and neither is negotiable.
//!
//! The first is that nothing is ever executed on the strength of having arrived. What comes down is
//! verified against a key compiled into this build before it is unpacked or installed. On a Mac,
//! what is unpacked is verified again against the identity of the copy it would replace, so an
//! attacker holding one of those two keys strands an update rather than installing their own code;
//! a Windows or Linux build carries no identity to hold it to, and there the key compiled in is the
//! lock.
//!
//! The second is that a failure is silence rather than a dialog. This runs on its own, on a timer,
//! for somebody who did not ask — so a machine that is offline, a manifest that will not parse and a
//! host that refuses all end the same way: nothing on screen, and the question asked again later.
//! Only what a person started says anything when it fails.

use std::collections::BTreeMap;

use thiserror::Error;

use lyonoyl_domain::version::Version;

/// What changed, in each language the release wrote it in, under the name of the window's catalogue
/// for that language — `en`, `ru`.
///
/// Every word a person reads is in the language they chose, and a release note is read. Which one is
/// shown is the window's decision, because the window is what knows the language; this side carries
/// them all and chooses none.
pub type Notes = BTreeMap<String, String>;

/// A version that is out, and larger than the one running.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered {
    pub version: Version,
    /// How large the download is, as the manifest states it. What a person is shown before agreeing.
    pub bytes: u64,
    /// What changed, as the release said it in each of its languages. Travels with the manifest
    /// and is signed with it, so there is one document to verify rather than two ways for a release
    /// to go out half-signed.
    pub notes: Notes,
    /// The archive's file in the release of this version, by name. Opaque above this port, and
    /// deliberately: a use case that could read it would be a use case that could be asked to fetch
    /// something else.
    pub file: Token,
    /// What the archive hashes to, as the signed manifest names it. Opaque here like the token:
    /// the adapter that brings the archive down compares it, and nothing above that reads it.
    pub digest: Token,
}

/// Something only the adapter that made it reads: which file the offered version is, or what it
/// hashes to. Meaningless to everything above the adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token(String);

impl Token {
    pub fn of(carried: String) -> Self {
        Self(carried)
    }

    /// Read only by the adapter that made it.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A version that has come down, been verified, and is waiting to be put in place.
///
/// Holding one does not mean anything is installed. It means the bytes are on this machine, and
/// their seal and digest were this build's. What they hold is asked about as it goes in: whether it
/// is what the running copy is, for its processor, at the version offered, and on a Mac whether it
/// carries the identity the running copy carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Staged {
    pub version: Version,
    /// Where it waits. Opaque for the same reason the token is.
    pub at: Token,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum UpdateError {
    /// The question could not be asked, for any reason at all: no network, a host that refused, a
    /// manifest that would not parse. Collapsed on purpose — a person waiting for their mail has
    /// nothing to do differently about any of them, and the difference belongs in the log.
    #[error("the project could not be asked")]
    CouldNotAsk,
    /// What came down was not sealed by the key this build carries, is not signed as the copy it
    /// would replace is, or is not the kind of file that copy is.
    ///
    /// Never quiet. Every other failure is a bad afternoon; this one is somebody serving this
    /// application a file that is not this application's.
    #[error("that download is not this application's")]
    NotOurs,
    /// What came down is sealed, and is not the version that was offered: read out of the bundle on
    /// a Mac, the program on Windows, and the package on Linux. An AppImage carries its version only
    /// inside what it mounts, so there what came down is held to being an AppImage for this
    /// processor instead.
    #[error("that download is not the version it was offered as")]
    NotTheVersionOffered,
    /// The copy running is not one this can replace: it is somewhere this cannot write, it is
    /// running from a disk image or another volume than the one this application keeps its files
    /// on, the version that came down does not run on this computer, or the system would not
    /// install it.
    #[error("this copy is not one this build can replace")]
    NotOursToReplace,
    /// Somebody said stop: while it came down, or by dismissing the system's question for their
    /// password.
    #[error("the update was stopped")]
    Stopped,
    /// The disk, the permissions, or somewhere to put it.
    #[error("there is nowhere to put it")]
    Unavailable,
}

/// Told how far a download has got, and whether to carry on.
///
/// `so_far` and `whole` are bytes. Answering `false` stops it, which is what a person pressing the
/// button looks like from here.
pub type Watching<'a> = &'a mut dyn FnMut(u64, Option<u64>) -> bool;

pub trait Updates: Send + Sync {
    /// Whether a version later than the one running is out.
    ///
    /// `None` is the ordinary answer and means nothing is newer. An error means the question could
    /// not be asked, which is a different thing and is not shown to anybody.
    fn look(&self) -> Result<Option<Offered>, UpdateError>;

    /// Brings the offered version down and verifies it, saying how far it has got as it goes.
    ///
    /// Answers only when what is on disk is this build's and is the version that was offered.
    fn bring_it_down(
        &self,
        offered: &Offered,
        watching: Watching<'_>,
    ) -> Result<Staged, UpdateError>;

    /// Puts a staged version in place of the running one.
    ///
    /// Answers when it is in place and the application must be restarted to use it. Refuses before
    /// touching anything if what came down is not what the running copy is: its kind of file, its
    /// processor, the version offered, and on a Mac the identity of the copy it would replace — the
    /// second lock, and the one a stolen signing key does not open.
    fn put_it_in_place(&self, staged: &Staged) -> Result<(), UpdateError>;

    /// Keeps what changed until somebody has read it.
    ///
    /// Written when the version goes in rather than fetched afterwards: by the time the application
    /// has restarted, what the project says is out may already be something newer again, and a
    /// screen asking then would show the notes for a version nobody has.
    fn remember_what_changed(&self, version: &str, notes: &Notes) -> Result<(), UpdateError>;

    /// What changed in the version now running, where it has not been read yet.
    fn what_changed(&self) -> Option<(String, Notes)>;

    /// Forgotten, because somebody read it.
    fn forget_what_changed(&self);

    /// When this copy last asked the project anything, in seconds. `None` before it ever has.
    fn when_it_last_looked(&self) -> Option<u64>;

    /// Written down that it asked, whatever the answer was.
    fn remember_it_looked(&self, now: u64);
}

/// Which newer version a notice outside the window has said is out.
///
/// Kept beside the updater's other marks and between runs, so a version is told of once however
/// often the copy starts and asks.
pub trait UpdatesTold: Send + Sync {
    /// The latest version a notice has said is out, or nothing before any has.
    fn last_told(&self) -> Option<Version>;

    /// Written down once a notice has said a version is out.
    fn remember_told(&self, version: Version);
}

impl<T: UpdatesTold + ?Sized> UpdatesTold for &T {
    fn last_told(&self) -> Option<Version> {
        (**self).last_told()
    }

    fn remember_told(&self, version: Version) {
        (**self).remember_told(version)
    }
}

impl<T: Updates + ?Sized> Updates for &T {
    fn look(&self) -> Result<Option<Offered>, UpdateError> {
        (**self).look()
    }

    fn bring_it_down(
        &self,
        offered: &Offered,
        watching: Watching<'_>,
    ) -> Result<Staged, UpdateError> {
        (**self).bring_it_down(offered, watching)
    }

    fn put_it_in_place(&self, staged: &Staged) -> Result<(), UpdateError> {
        (**self).put_it_in_place(staged)
    }

    fn remember_what_changed(&self, version: &str, notes: &Notes) -> Result<(), UpdateError> {
        (**self).remember_what_changed(version, notes)
    }

    fn what_changed(&self) -> Option<(String, Notes)> {
        (**self).what_changed()
    }

    fn forget_what_changed(&self) {
        (**self).forget_what_changed()
    }

    fn when_it_last_looked(&self) -> Option<u64> {
        (**self).when_it_last_looked()
    }

    fn remember_it_looked(&self, now: u64) {
        (**self).remember_it_looked(now)
    }
}
