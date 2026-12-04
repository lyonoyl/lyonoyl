//! What is asked of the server about a mailbox before it is changed, and after the server refuses a
//! rename as not there, on the connection opened to change it.
//!
//! Each question opens nothing and changes nothing: `STATUS` and `LIST`. None of the change has
//! been sent while they are asked, or the server has refused it, so a conversation that breaks here
//! is a change not made, and a server that will not answer one is not asked to make the change. A
//! server that says it cannot answer at the moment is one that has not confirmed the change, as
//! when it says so of the change itself, and the person is told to try again in a moment rather
//! than that it could not be reached. The changes themselves go from `actions.rs`, which opens the
//! connection.

use async_imap::imap_proto::{
    MailboxDatum, MailboxListData, Outcome, Response, Status, StatusAttribute,
};

use super::actions::{quoted, LINES_AN_ANSWER_IS_READ_IN, NOT_NOW, NOT_THERE};
use super::answer::opens_with;
use super::selectable;
use crate::ports::mail_actions::MailboxChangeError;
use lyonoyl_domain::message::UidValidity;

/// Asks the server which mailbox answers to `name` now, and refuses the change when it is not the
/// one this device read under `read`. `name` is written as the line carries it.
///
/// A server that answers without saying which mailbox it is is not asked to change it. The
/// connection asks for no news of other mailboxes, so the one `STATUS` it is told is the one it
/// asked for.
pub(super) async fn still_the_one<S>(
    session: &mut async_imap::Session<S>,
    name: &str,
    read: UidValidity,
) -> Result<(), MailboxChangeError>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let asked = session
        .run_command(format!("STATUS {name} (UIDVALIDITY)"))
        .await
        .map_err(|_| MailboxChangeError::NotNow)?;

    let mut now = None;
    for _ in 0..LINES_AN_ANSWER_IS_READ_IN {
        let Some(line) = session
            .read_response()
            .await
            .map_err(|_| MailboxChangeError::NotNow)?
        else {
            return Err(MailboxChangeError::NotNow);
        };

        match line.parsed() {
            Response::MailboxData(MailboxDatum::Status { status, .. }) => {
                now = status
                    .iter()
                    .find_map(|attribute| match attribute {
                        StatusAttribute::UidValidity(value) => Some(*value),
                        _ => None,
                    })
                    .or(now);
            }
            Response::Done {
                tag,
                status,
                outcome: Outcome { information, .. },
            } if tag == &asked => {
                let said = information.as_deref();
                return match status {
                    Status::Ok if now == Some(read.get()) => Ok(()),
                    Status::Ok if now.is_some() => Err(MailboxChangeError::Replaced),
                    Status::No | Status::Bad if opens_with(said, &NOT_THERE) => {
                        Err(MailboxChangeError::NotThere)
                    }
                    Status::No | Status::Bad if opens_with(said, &NOT_NOW) => {
                        Err(MailboxChangeError::NotConfirmed)
                    }
                    Status::Ok | Status::No | Status::Bad => Err(MailboxChangeError::Refused),
                    _ => Err(MailboxChangeError::NotNow),
                };
            }
            Response::Data {
                status: Status::Bye,
                ..
            } => return Err(MailboxChangeError::NotNow),
            _ => {}
        }
    }

    // A server that keeps talking past any honest answer: a conversation that broke before the
    // change was sent.
    Err(MailboxChangeError::NotNow)
}

/// The character the server divides names by under the mailbox `name`, as it lists the mailbox
/// now: what the names of the mailboxes inside it go on with. Nothing for a server that divides no
/// names there, and for a name it does not list. `name` is spelled as the server spells it, and not
/// yet quoted.
pub(super) async fn divider_of<S>(
    session: &mut async_imap::Session<S>,
    name: &str,
) -> Result<Option<String>, MailboxChangeError>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    Ok(listed(session, name, |listed| listed == name)
        .await?
        .into_iter()
        .next()
        .and_then(|one| one.divider))
}

/// What a rename of the mailbox `name` that the server refused as not there means, by what the
/// server lists under `name` now: the mailbox gone where no mailbox answers to it, and where one
/// does, a refusal of the new name, such as one under a mailbox the server will not make. A place
/// that holds nothing, kept over mailboxes inside it, is no mailbox. A question that breaks is
/// answered with what broke it. `name` is spelled as the server spells it, and not yet quoted.
pub(super) async fn gone_or_refused<S>(
    session: &mut async_imap::Session<S>,
    name: &str,
) -> MailboxChangeError
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    match listed(session, name, |listed| listed == name).await {
        Ok(found) if found.iter().any(|one| one.selectable) => MailboxChangeError::Refused,
        Ok(_) => MailboxChangeError::NotThere,
        Err(broken) => broken,
    }
}

/// The places inside the mailbox `name` that hold nothing, the deepest first, which go before it;
/// or a refusal when a mailbox sits inside it, as the server lists them now. `name` is spelled as
/// the server spells it, and not yet quoted.
///
/// Servers part ways over deleting a mailbox with another inside it: one refuses, one deletes it
/// and keeps its name over the others as a place that holds nothing (RFC 9051), and one goes on
/// listing that name as a mailbox, which a pass then records again and fails to open. So none is
/// deleted with a mailbox inside it, on any server, and the person first deletes those or renames
/// them out of it: the sidebar shows every one. A place that holds nothing — `\Noselect`, a name
/// kept over others — is shown nowhere, so it is nothing the person could move or delete first, and
/// it goes before the mailbox: the deepest first, since a server deletes such a place only once
/// nothing is inside it.
///
/// Asked with `LIST`: the mailbox itself, for the character its names are divided by, then one step
/// inside it. Only when that step holds places and nothing else is everything inside it asked for,
/// at any depth.
pub(super) async fn places_inside<S>(
    session: &mut async_imap::Session<S>,
    name: &str,
) -> Result<Vec<String>, MailboxChangeError>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    // A name the server does not list, or one it divides no names of, has nothing inside it to ask
    // about; the deletion itself hears what the server makes of it.
    let Some(divider) = divider_of(session, name).await? else {
        return Ok(Vec::new());
    };
    let inside = format!("{name}{divider}");
    let wanted = |listed: &str| listed.starts_with(&inside);

    let one_step = listed(session, &format!("{inside}%"), wanted).await?;
    if one_step.is_empty() {
        return Ok(Vec::new());
    }
    if one_step.iter().any(|one| one.selectable) {
        return Err(MailboxChangeError::HoldsOthers);
    }

    let mut places = Vec::new();
    for one in listed(session, &format!("{inside}*"), wanted).await? {
        if one.selectable {
            return Err(MailboxChangeError::HoldsOthers);
        }
        places.push(one.name);
    }
    places.sort_by_key(|place| std::cmp::Reverse(place.matches(divider.as_str()).count()));
    Ok(places)
}

/// A name a listing held.
struct Listed {
    name: String,
    /// The character the server divides names by there, where it divides them.
    divider: Option<String>,
    /// Whether it is a mailbox that can be opened, rather than a place that holds nothing.
    selectable: bool,
}

/// Lists the names that answer to `pattern`, and says what the listing holds of those `wanted`
/// takes. `pattern` is spelled as the server spells names, and not yet quoted.
///
/// `%` and `*` in a name are a pattern's wildcards, and the protocol has no way to write them as
/// themselves, so a name holding one answers for names it is not: `wanted` is what tells them apart.
/// The answer is read to its end, so the next line read is the answer to the next question.
async fn listed<S>(
    session: &mut async_imap::Session<S>,
    pattern: &str,
    wanted: impl Fn(&str) -> bool,
) -> Result<Vec<Listed>, MailboxChangeError>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let pattern = quoted(pattern).ok_or(MailboxChangeError::Refused)?;
    let asked = session
        .run_command(format!("LIST \"\" {pattern}"))
        .await
        .map_err(|_| MailboxChangeError::NotNow)?;

    let mut found = Vec::new();
    for _ in 0..LINES_AN_ANSWER_IS_READ_IN {
        let Some(line) = session
            .read_response()
            .await
            .map_err(|_| MailboxChangeError::NotNow)?
        else {
            return Err(MailboxChangeError::NotNow);
        };

        match line.parsed() {
            Response::MailboxData(MailboxDatum::List(MailboxListData {
                name,
                delimiter,
                name_attributes,
            })) if wanted(name.as_ref()) => found.push(Listed {
                name: name.to_string(),
                divider: delimiter.as_deref().map(str::to_owned),
                selectable: selectable(name_attributes),
            }),
            Response::Done {
                tag,
                status,
                outcome: Outcome { information, .. },
            } if tag == &asked => {
                return match status {
                    Status::Ok => Ok(found),
                    Status::No | Status::Bad if opens_with(information.as_deref(), &NOT_NOW) => {
                        Err(MailboxChangeError::NotConfirmed)
                    }
                    Status::No | Status::Bad => Err(MailboxChangeError::Refused),
                    _ => Err(MailboxChangeError::NotNow),
                };
            }
            Response::Data {
                status: Status::Bye,
                ..
            } => return Err(MailboxChangeError::NotNow),
            _ => {}
        }
    }

    // A server that keeps talking past any honest answer: a conversation that broke before the
    // change was sent.
    Err(MailboxChangeError::NotNow)
}
