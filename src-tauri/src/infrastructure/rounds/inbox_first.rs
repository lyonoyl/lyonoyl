//! Telling the window of an inbox the moment a pass writes it down, and of the rest when the pass
//! ends.

use std::sync::Mutex;

use crate::infrastructure::rounds::schedule::Announce;
use crate::ports::account_sync::AccountChanged;
use crate::ports::progress::Progress;

/// What a pass has told the window before it ended: its inbox, the moment it was written down.
///
/// The inbox is read first, so the window shows it then rather than after the inbox's older mail,
/// its messages read whole and every other folder. For a read a server's word about new mail
/// started, that is the mail the server spoke of; for a read a person asked for, it is what they
/// are waiting on — the inbox of a mailbox just added, which a pass over a server slow to answer
/// each command writes down long before it ends. The pass's own answer at its end
/// is the rest and no more: each announcement carries only what is new, and the window and the bell
/// hear of one letter once.
pub(crate) struct InboxFirst {
    announce: Announce,
    told: Mutex<AccountChanged>,
}

impl InboxFirst {
    pub(crate) fn telling(announce: Announce) -> Self {
        Self {
            announce,
            told: Mutex::new(AccountChanged::default()),
        }
    }

    /// The whole of what the pass changed, less what the window has heard already.
    ///
    /// The folders as well, once the inbox was told of: they were written down before the inbox was
    /// read, so the window read them when it read the inbox, and told of them again it reads every
    /// list a second time for one letter.
    pub(crate) fn rest_of(&self, whole: AccountChanged) -> AccountChanged {
        let told = *self.told.lock().expect("the lock is never poisoned");
        AccountChanged {
            arrived: whole.arrived.saturating_sub(told.arrived),
            updated: whole.updated.saturating_sub(told.updated),
            removed: whole.removed.saturating_sub(told.removed),
            folders: match told.is_anything() {
                true => 0,
                false => whole.folders,
            },
            bodies_read: whole.bodies_read,
            unseen_in_inbox: whole.unseen_in_inbox.saturating_sub(told.unseen_in_inbox),
            settled: whole.settled,
        }
    }
}

impl Progress for InboxFirst {
    // How far a pass has got is the bar's business: a pass a person is waiting on tells the bar
    // beside this one, and a pass a server's word started tells nobody.
    fn reading(&self, _account_id: &str, _folders: u32) {}
    fn folder_read(&self, _account_id: &str) {}

    fn inbox_read(&self, account_id: &str, changed: AccountChanged) {
        // A quiet inbox is said nothing about: the end of the pass says whatever else there is.
        if !changed.is_anything() {
            return;
        }
        *self.told.lock().expect("the lock is never poisoned") = changed;
        (self.announce)(account_id, changed);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    #[test]
    fn what_a_pass_settled_is_told_with_the_rest_after_its_inbox() {
        // The inbox is told the moment it is written down, and the pass's push comes after the
        // whole of its reading: nothing it settled went out with the inbox.
        let telling = InboxFirst::telling(Arc::new(|_: &str, _: AccountChanged| {}));
        telling.inbox_read(
            "acc-1",
            AccountChanged {
                arrived: 1,
                ..AccountChanged::default()
            },
        );

        let rest = telling.rest_of(AccountChanged {
            arrived: 1,
            settled: 2,
            ..AccountChanged::default()
        });

        assert_eq!(rest.arrived, 0, "the inbox was told twice");
        assert_eq!(
            rest.settled, 2,
            "what the push settled was taken for told with the inbox"
        );
    }
}
