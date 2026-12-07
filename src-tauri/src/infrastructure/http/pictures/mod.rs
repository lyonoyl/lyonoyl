//! Fetching the pictures a message points at, on the reader's word.
//!
//! One service over the client beside it. What it adds is the part that is about pictures rather
//! than about HTTP: how many to fetch at once, how large one may be, and which of what hosts serve
//! is a picture this build shows. What a host serves, and how a picture opens, is in `wire.rs`.
//! The client knows none of that, and nothing above this service knows there is an HTTP client at
//! all.

use std::sync::Arc;

use futures::stream::StreamExt;
use tokio::runtime::Handle;

use crate::infrastructure::html::picture_served_as;
use crate::infrastructure::http::HttpClient;
use crate::infrastructure::journal::journal;
use crate::ports::journal::{Journal, Note, Value, Word};
use crate::ports::pictures::{FetchedPicture, PictureOutcome, PictureSource};
use wire::Served;

/// How many are fetched at once.
///
/// A newsletter points at a dozen and a reader waits for all of them, so one at a time is a
/// visible wait. All at once is a dozen connections opened in the same instant by every account
/// that has such a message open.
const AT_ONCE: usize = 6;

/// The largest one this build will hold.
const LARGEST: usize = 8 * 1024 * 1024;

/// How many pictures of one message are fetched at all.
///
/// A message chooses how many it points at, and two megabytes of HTML has room for tens of
/// thousands of them. Past this the rest are simply not fetched, and the reader is told how many
/// pictures are not on screen.
const MOST: usize = 64;

/// How much all the pictures of one message may take together.
///
/// A hundred pictures of eight megabytes is the same memory as one of eight hundred, and only a
/// budget over the whole message notices that.
const LARGEST_TOGETHER: usize = 24 * 1024 * 1024;

pub struct RemotePictures {
    client: Arc<HttpClient>,
    /// The one runtime, borrowed rather than made: a hundred accounts must not become a hundred
    /// runtimes.
    runtime: Handle,
}

impl RemotePictures {
    pub fn new(client: Arc<HttpClient>, runtime: Handle) -> Self {
        Self { client, runtime }
    }

    /// What became of one address.
    async fn one(client: &HttpClient, url: &str) -> PictureOutcome {
        let served = match client.get(url, "image/*", LARGEST).await {
            Ok(fetched) => Served::from(fetched),
            // Every way of not arriving is the same to a reader: the picture is not there. Which
            // of them it was belongs in a log, not in front of anyone.
            Err(why) => {
                // The reason as this build's own word, never the error's text: what a transport puts
                // in a message includes the address it was dialling.
                let word = match why {
                    crate::infrastructure::http::HttpError::Refused => Word::HostRefused,
                    crate::infrastructure::http::HttpError::TooLarge => Word::TooLarge,
                    crate::infrastructure::http::HttpError::Address => Word::NotFetchable,
                    _ => Word::HostUnreachable,
                };
                said_why(word, None, 0);
                return PictureOutcome::CouldNotBeHad;
            }
        };

        // What the host called it decides nothing: the bytes are served as the type the allowlist
        // names, never as the type the host claimed. This one did arrive, and saying it could not
        // be had would send a reader back to try again at something that cannot succeed.
        let Some(content_type) = picture_served_as(&served.claimed) else {
            // A picture of a kind this build does not show, or not a picture at all. The two are
            // different sentences: the first is this build's limit and asking again will not move
            // it, the second is a host that answered with a page, a redirect or a tracking
            // endpoint and may answer with the picture next time.
            said_why(Word::NotAKindShownHere, None, served.bytes.len());

            return match served.claimed.starts_with("image/") {
                true => PictureOutcome::NotAKindShownHere,
                false => PictureOutcome::CouldNotBeHad,
            };
        };

        // And what it called itself decides nothing either. A tracking pixel host that answers a
        // blocked request with an empty 200, a redirect page served as an image, a body that
        // arrived compressed — each is an answer, and counting an answer as a picture is how the
        // notice disappeared while the message still had no pictures in it. What is looked at is
        // the bytes: every format this build shows says what it is in its first few.
        if !served.opens_as(content_type) {
            said_why(Word::NotThePictureClaimed, None, served.bytes.len());

            return PictureOutcome::CouldNotBeHad;
        }

        said_why(Word::Elsewhere, Some(true), served.bytes.len());

        PictureOutcome::Shown(FetchedPicture {
            content_type: content_type.to_owned(),
            bytes: served.bytes,
        })
    }
}

/// Why one picture is not on screen, written down.
///
/// Every way of not arriving is the same sentence to a reader, and it has to be: "the host said no"
/// and "the answer was not a picture" are not a person's problem. They are the whole of the problem
/// to somebody asked why a message renders with holes, and this is the one place that knows.
///
/// **No address, no host, and no text from the error.** A picture's address is written by whoever
/// sent the message and says who they are and who is reading; section 6 of the contract forbids it
/// in a log, and a transport error carries the address it was dialling in its own text, so the
/// error is turned into one of this build's own words before it gets anywhere near here. The size
/// is rounded to an order of magnitude by the journal for the same reason.
fn said_why(why: Word, arrived: Option<bool>, bytes: usize) {
    let journal = journal();
    if !journal.keeps(Note::Detail) {
        return;
    }

    let event = match arrived {
        Some(true) => "picture.arrived",
        _ => "picture.lost",
    };

    journal.write_down(
        Note::Detail,
        event,
        &[
            ("where", Value::Word(Word::InAnImage)),
            ("why", Value::Word(why)),
            ("bytes", Value::Bytes(bytes as u64)),
        ],
    );
}

impl PictureSource for RemotePictures {
    fn fetch(&self, urls: &[String]) -> Vec<PictureOutcome> {
        let client = Arc::clone(&self.client);
        let asked: Vec<String> = urls.iter().take(MOST).cloned().collect();
        let wanted = urls.len();

        self.runtime.block_on(async move {
            let mut stream = futures::stream::iter(asked)
                .map(|url| {
                    let client = Arc::clone(&client);
                    async move { Self::one(&client, &url).await }
                })
                // In order and a few at a time: what comes back lines up with what went in, which
                // is what lets the caller put each picture where the body expects it.
                .buffered(AT_ONCE);

            let mut fetched: Vec<PictureOutcome> = Vec::with_capacity(wanted);
            let mut held = 0usize;

            while let Some(one) = stream.next().await {
                // A budget over the whole message, not only over each picture: a hundred pictures
                // of eight megabytes each is the same memory as one of eight hundred, and a message
                // chooses how many it points at.
                match one {
                    PictureOutcome::Shown(picture)
                        if held + picture.bytes.len() <= LARGEST_TOGETHER =>
                    {
                        held += picture.bytes.len();
                        fetched.push(PictureOutcome::Shown(picture));
                    }
                    PictureOutcome::Shown(_) => fetched.push(PictureOutcome::CouldNotBeHad),
                    other => fetched.push(other),
                }
            }

            // The ones past the cap were never asked for. They line up as not had, so the reader is
            // told how many pictures are not on screen rather than left wondering.
            fetched.resize_with(wanted, || PictureOutcome::CouldNotBeHad);

            fetched
        })
    }
}

mod wire;

#[cfg(test)]
mod tests;
