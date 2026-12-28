//! What a link in a message opens, whichever way it came: from markup, from the text of a message,
//! or from one sent from here. What the page holds is a name, and the address stays on this side.

mod tracking;

use url::Url;

use crate::ports::body::Link;

pub use tracking::without_tags;

/// The schemes a link may be offered in.
///
/// What this build is willing to hand to the system when a person says yes. Anything else — a
/// `file:` that would open something on this machine, a scheme some other application registered —
/// is not something a message gets to offer.
const OPENABLE: [&str; 3] = ["http", "https", "mailto"];

/// The address a link is offered and opened as, or nothing when it is not one this build opens.
///
/// Read by the URL standard's parser and written back out by it, and that writing is the address
/// from then on: the host the person is asked about, the address shown under it, and what is
/// handed to the system are one string. As written in a message, an address is two addresses
/// wherever two parsers disagree about it. `https://good.example\@evil.example/` is a path on
/// `good.example` to the standard, which takes a backslash for a slash, and a sign-in at
/// `evil.example` to the parser macOS opens links with — a panel naming the one host, and the
/// other opening. Written out, the backslash is a slash, and there is nothing left for the second
/// reader to read differently. An address the standard cannot read at all is not offered.
pub fn openable(written: &str) -> Option<Url> {
    let parsed = Url::parse(written).ok()?;

    OPENABLE.contains(&parsed.scheme()).then_some(parsed)
}

/// A link as it is offered under `name`: what it opens, without the tags that only track.
pub(super) fn offered(name: String, opens: Url) -> Link {
    let (opens, tags) = without_tags(opens);

    Link {
        name,
        url: opens.into(),
        tags,
    }
}
