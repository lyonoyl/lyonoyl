//! Acting on several messages with one press: archiving, moving, throwing away, calling junk or not,
//! flagging or marking read every message selected together, and taking a press back.
//!
//! A press is one decision, so it is written down as one: every message's instruction is folded
//! into what is already waiting about it, as one message's is, read and written inside one
//! transaction, so the whole press goes into the queue or none of it does, and nothing told in the
//! meantime is folded over. Everything a press can be refused for is looked up before anything is
//! written, so a refusal leaves every message as it was. A message already where the press would put
//! it is not filed there again, and is not among the messages the press answers it filed: the
//! window plays out exactly those. Throwing away for good is done only to what is in its account's
//! trash.
//!
//! What a person takes back is the press. Each message is put back as one would be on its own, each
//! its own write, and the answer says which are coming back; a message whose account has gone has
//! nothing that can be done for it, and the rest come back without it.

use std::collections::{HashMap, HashSet};

use crate::application::act_on_mail::folded;
use crate::application::error::UseCaseError;
use crate::application::take_back::{TakeBack, TakenBack};
use crate::ports::op_log::{Asking, OperationLog};
use crate::ports::placement::Placements;
use lyonoyl_domain::folder::{archive_among, FolderRole, ARCHIVE_ROLES};
use lyonoyl_domain::message::{Flags, FolderId};
use lyonoyl_domain::operation::{
    may_receive, DeleteIntent, MailOperation, OperationKind, OperationTarget,
};

/// The account a message is in: what the queue keeps it under, and the number the index knows it
/// by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owner {
    pub id: String,
    pub number: i64,
}

/// A message of a press, with the account it is in, or nothing when no account on this device
/// holds it any more.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chosen {
    pub target: OperationTarget,
    pub owner: Option<Owner>,
}

/// What a press asks for every message in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    /// Into the folder each message's account keeps finished mail in.
    Archive,
    /// Into what can be got back, or for good.
    Delete(DeleteIntent),
    /// Into one folder, of the one account every message is in.
    MoveTo(FolderId),
    /// Junk, into the folder each message's account's server marks for it; or not junk, out of that
    /// folder and into the account's inbox, which is asked of nothing outside it.
    Junk(bool),
    /// Read, or unread.
    MarkRead(bool),
    /// Flagged, or not.
    Flag(bool),
}

/// What a press wrote down.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Pressed {
    /// The messages whose instructions were written, in the order they were asked about: none of
    /// a message already where the press would put it.
    pub filed: Vec<OperationTarget>,
    /// Every account the press wrote to, once each, which is who has to hear of it.
    pub accounts: Vec<String>,
    /// Where the press stands among everything asked for on this device, as one write does; nought
    /// when nothing was written.
    pub stand: u64,
}

/// What taking a press back did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct TakenBackTogether {
    /// The messages a way back is coming for.
    pub back: Vec<OperationTarget>,
    /// Every account whose queue changed, once each.
    pub accounts: Vec<String>,
}

pub struct ActOnSeveral<L: OperationLog, P: Placements> {
    operations: L,
    /// Each account's own placements, by the number the index knows it by: handed over for every
    /// account a press is about, and asked of no other.
    places: HashMap<i64, P>,
}

impl<L: OperationLog + Clone, P: Placements> ActOnSeveral<L, P> {
    pub fn new(operations: L, places: HashMap<i64, P>) -> Self {
        Self { operations, places }
    }

    /// Writes one press down, refused whole where any of its messages would be.
    ///
    /// Refused when a message is in no account here; for an archive, when an account of the press
    /// marks neither an archive nor All Mail; for junk, when one marks no folder for it; for a move,
    /// when the folder is not one of the account's own or is one that means something else; for
    /// throwing away for good, when a message is not in its account's trash. A message sent twice is
    /// asked about once.
    pub fn press(&self, chosen: &[Chosen], press: Press) -> Result<Pressed, UseCaseError> {
        let mut asked = Vec::new();
        let mut seen = HashSet::new();
        // Each account's answers looked up once, for every message of it.
        let mut archives: HashMap<i64, FolderId> = HashMap::new();
        let mut trashes: HashMap<i64, Option<FolderId>> = HashMap::new();
        // By the folder a message is in: where the press files it from there, or nothing where it
        // stays.
        let mut away_from: HashMap<(i64, FolderId), Option<FolderId>> = HashMap::new();
        let mut destinations: HashSet<i64> = HashSet::new();
        let mut in_the_trash: HashSet<(i64, FolderId)> = HashSet::new();

        for one in chosen {
            if !seen.insert(one.target) {
                continue;
            }
            let owner = one.owner.as_ref().ok_or(UseCaseError::NotOnThisDevice)?;
            let places = self.places_of(owner.number)?;

            let kind = match press {
                Press::MarkRead(read) => Some(marking(Flags::SEEN, read)),
                Press::Flag(flagged) => Some(marking(Flags::FLAGGED, flagged)),
                Press::Delete(DeleteIntent::Permanently) => {
                    // From the trash only, the one place a way back is given up on purpose: a
                    // window that took mail anywhere else for mail in the trash would throw it
                    // away with nothing to bring it back.
                    let folder = (owner.number, one.target.folder);
                    if !in_the_trash.contains(&folder) {
                        if places.role_of(owner.number, one.target.folder)?
                            != Some(FolderRole::Trash)
                        {
                            return Err(UseCaseError::NotInTheTrash);
                        }
                        in_the_trash.insert(folder);
                    }
                    Some(OperationKind::Delete {
                        intent: DeleteIntent::Permanently,
                    })
                }
                Press::Delete(DeleteIntent::ToTrash) => {
                    let trash = match trashes.get(&owner.number) {
                        Some(&trash) => trash,
                        None => {
                            let trash = places.folder_for(owner.number, FolderRole::Trash)?;
                            trashes.insert(owner.number, trash);
                            trash
                        }
                    };
                    // Already where it would be thrown: nothing to throw.
                    (trash != Some(one.target.folder)).then_some(OperationKind::Delete {
                        intent: DeleteIntent::ToTrash,
                    })
                }
                Press::Archive => {
                    let archive = match archives.get(&owner.number) {
                        Some(&archive) => archive,
                        None => {
                            let marked = ARCHIVE_ROLES
                                .into_iter()
                                .map(|role| {
                                    Ok(places
                                        .folder_for(owner.number, role)?
                                        .map(|folder| (folder, role)))
                                })
                                .collect::<Result<Vec<_>, UseCaseError>>()?;
                            let archive = archive_among(marked.into_iter().flatten())
                                .ok_or(UseCaseError::NoArchive)?;
                            archives.insert(owner.number, archive);
                            archive
                        }
                    };
                    (archive != one.target.folder)
                        .then_some(OperationKind::MoveTo { folder: archive })
                }
                Press::MoveTo(folder) => {
                    // Resolved inside each message's own account: a folder of another account is
                    // not one this account has, whatever it is called.
                    if !destinations.contains(&owner.number) {
                        let role = places
                            .role_of(owner.number, folder)?
                            .ok_or(UseCaseError::NotOnThisDevice)?;
                        if !may_receive(role) {
                            return Err(UseCaseError::FolderCannotReceive);
                        }
                        destinations.insert(owner.number);
                    }
                    Some(OperationKind::MoveTo { folder })
                }
                Press::Junk(junk) => {
                    let from = (owner.number, one.target.folder);
                    let to = match away_from.get(&from) {
                        Some(&to) => to,
                        None => {
                            let is_junk = places.role_of(owner.number, one.target.folder)?
                                == Some(FolderRole::Junk);
                            let to = match (junk, is_junk) {
                                (true, false) => Some(
                                    places
                                        .folder_for(owner.number, FolderRole::Junk)?
                                        .ok_or(UseCaseError::NoJunk)?,
                                ),
                                (false, true) => Some(
                                    places
                                        .folder_for(owner.number, FolderRole::Inbox)?
                                        .ok_or(UseCaseError::NotOnThisDevice)?,
                                ),
                                // Already what the press says it is.
                                (true, true) | (false, false) => None,
                            };
                            away_from.insert(from, to);
                            to
                        }
                    };
                    to.map(|folder| OperationKind::MoveTo { folder })
                }
            };

            if let Some(kind) = kind {
                asked.push((one.target, owner, kind));
            }
        }

        // An instruction that says nothing — a move into the folder it is in — is not one.
        let (owners, asking): (Vec<&Owner>, Vec<Asking>) = asked
            .iter()
            .filter_map(|&(target, owner, kind)| {
                MailOperation::asked(target, kind).map(|operation| {
                    (
                        owner,
                        Asking {
                            account_id: owner.id.clone(),
                            operation,
                        },
                    )
                })
            })
            .unzip();
        if asking.is_empty() {
            return Ok(Pressed::default());
        }

        let written = self.operations.record_folded(&asking, &folded)?;

        let mut pressed = Pressed {
            stand: written.stand,
            ..Pressed::default()
        };
        for ((one, owner), wrote) in asking.iter().zip(owners).zip(written.wrote) {
            if !wrote {
                continue;
            }
            pressed.filed.push(one.operation.target);
            if !pressed.accounts.contains(&owner.id) {
                pressed.accounts.push(owner.id.clone());
            }
        }

        Ok(pressed)
    }

    /// Takes back the last filing of every message of a press, each as one message's is.
    ///
    /// A message whose account has gone has nothing that can be done for it, and neither has one
    /// `TakeBack` answers so; the rest come back. A failure stops it where it happens: refused, when
    /// nothing came back before it, and otherwise answered with what did, which is the way back
    /// the person gets, the rest being what could not be put back.
    pub fn take_back(&self, chosen: &[Chosen]) -> Result<TakenBackTogether, UseCaseError> {
        let mut together = TakenBackTogether::default();
        let mut seen = HashSet::new();

        for one in chosen {
            if !seen.insert(one.target) {
                continue;
            }
            let Some(owner) = &one.owner else {
                continue;
            };

            let outcome = self.places_of(owner.number).and_then(|places| {
                TakeBack::new(self.operations.clone(), places).execute(
                    &owner.id,
                    owner.number,
                    one.target,
                )
            });

            match outcome {
                Ok(TakenBack::NotPossible) => {}
                Ok(TakenBack::Removed | TakenBack::AskedFor) => {
                    together.back.push(one.target);
                    if !together.accounts.contains(&owner.id) {
                        together.accounts.push(owner.id.clone());
                    }
                }
                Err(error) if together.back.is_empty() => return Err(error),
                Err(_) => break,
            }
        }

        Ok(together)
    }

    fn places_of(&self, number: i64) -> Result<&P, UseCaseError> {
        self.places
            .get(&number)
            .ok_or(UseCaseError::StorageUnavailable)
    }
}

/// Putting a mark on a message, or taking it off.
fn marking(mark: Flags, on: bool) -> OperationKind {
    let (add, remove) = match on {
        true => (mark, Flags::NONE),
        false => (Flags::NONE, mark),
    };
    OperationKind::SetFlags { add, remove }
}

#[cfg(test)]
mod tests;
