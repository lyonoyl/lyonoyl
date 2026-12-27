//! The words of the menu bar: every menu and every item in it, the settings item, the File menu's
//! Print, the Edit menu's own Undo, the View menu's Only Unread Messages and the Message menu among
//! them.
//!
//! The window hands its words over when it starts and whenever the language changes, and the menu
//! bar is made again in them: the core writes no words for a person, so until the window has spoken
//! the menu bar is the one the framework starts with, in its own English, with no settings item at
//! all. Windows and Linux have no menu bar, and the window's own keys do there what its items do.

use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use ts_rs::TS;

use crate::commands::error::{CommandError, ErrorCode};
use crate::infrastructure::desktop::menu_bar::{MenuWords, MessageOffered, Place};

pub use crate::infrastructure::desktop::menu_bar::{
    ABOUT, ARCHIVE, DELETE_FOR_GOOD, FLAG, MARK_READ, MARK_UNREAD, MOVE_INTO, MOVE_TO_JUNK,
    MOVE_TO_TRASH, NEXT_UNREAD, NOT_JUNK, ONLY_UNREAD, PREVIOUS_UNREAD, PRINT, SETTINGS, UNDO,
    UNFLAG,
};

/// The event the window hears when the settings item is chosen.
pub const OPEN_SETTINGS: &str = "settings:open";
/// The event the window hears when the item saying what the application is is chosen.
pub const OPEN_ABOUT: &str = "about:open";

/// The event the window hears when Undo is chosen: with the pointer, or by the key wherever the
/// window has left the key to the menu.
pub const UNDO_ASKED: &str = "undo:asked";

/// The event the window hears when Print is chosen.
pub const PRINT_ASKED: &str = "print:asked";

/// The event the window hears when an item of the Message menu is chosen, with which one.
pub const MESSAGE_ASKED: &str = "message:asked";

/// The event the window hears when Only Unread Messages is chosen: show the other of all mail and
/// unread mail alone.
pub const ONLY_UNREAD_ASKED: &str = "only-unread:asked";

/// Which item of the Message menu was chosen, in the window's own words for what it does: a folder
/// of Move To with the folder it moves into, as the window named it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "item", rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub enum MessageAskedDto {
    Archive,
    MoveTo { folder: String },
    MoveToJunk,
    NotJunk,
    MoveToTrash,
    DeleteForGood,
    MarkRead,
    MarkUnread,
    Flag,
    Unflag,
    NextUnread,
    PreviousUnread,
}

/// What an item of the Message menu asks for, or nothing for an item of another menu.
pub fn message_asked(id: &str) -> Option<MessageAskedDto> {
    // A folder this build put there, from the ones the window handed over: a folder's number, or
    // no item of Move To.
    if let Some(folder) = id.strip_prefix(MOVE_INTO) {
        return folder
            .parse::<u64>()
            .ok()
            .filter(|number| *number != 0 && number.to_string() == folder)
            .map(|number| MessageAskedDto::MoveTo {
                folder: number.to_string(),
            });
    }

    match id {
        ARCHIVE => Some(MessageAskedDto::Archive),
        MOVE_TO_JUNK => Some(MessageAskedDto::MoveToJunk),
        NOT_JUNK => Some(MessageAskedDto::NotJunk),
        MOVE_TO_TRASH => Some(MessageAskedDto::MoveToTrash),
        DELETE_FOR_GOOD => Some(MessageAskedDto::DeleteForGood),
        MARK_READ => Some(MessageAskedDto::MarkRead),
        MARK_UNREAD => Some(MessageAskedDto::MarkUnread),
        FLAG => Some(MessageAskedDto::Flag),
        UNFLAG => Some(MessageAskedDto::Unflag),
        NEXT_UNREAD => Some(MessageAskedDto::NextUnread),
        PREVIOUS_UNREAD => Some(MessageAskedDto::PreviousUnread),
        _ => None,
    }
}

/// The longest word the item may carry. A menu item is a word or two; anything past this is a
/// translation gone wrong, or not a translation.
const AT_MOST: usize = 40;

/// Every word of the menu bar, as the window's catalogue says it.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub struct MenuWordsDto {
    pub settings: String,
    pub about: String,
    pub services: String,
    pub hide: String,
    pub hide_others: String,
    pub quit: String,
    pub file: String,
    /// Print in the File menu.
    pub print: String,
    /// Close Window in the File menu.
    pub file_close: String,
    pub edit: String,
    pub undo: String,
    pub redo: String,
    pub cut: String,
    pub copy: String,
    pub paste: String,
    pub select_all: String,
    pub view: String,
    /// Only Unread Messages in the View menu.
    pub only_unread: String,
    pub window: String,
    pub minimize: String,
    pub zoom: String,
    /// Close Window in the Window menu.
    pub window_close: String,
    pub help: String,
    /// The Message menu, and its items.
    pub message: String,
    pub archive: String,
    pub move_to: String,
    pub move_to_junk: String,
    pub not_junk: String,
    pub move_to_trash: String,
    pub delete_for_good: String,
    pub mark_read: String,
    pub mark_unread: String,
    pub flag: String,
    pub unflag: String,
    pub next_unread: String,
    pub previous_unread: String,
}

/// Hands over the words of the menu bar, which is made again in them.
///
/// Made in one turn of the event loop, where the menu lives. Changed from here, each look and each
/// change would be a trip of its own, and two calls at once — the window starting twice over, or a
/// language chosen while the first words are still on their way — would each change a menu the
/// other was changing.
#[tauri::command]
pub async fn set_menu_words(app: AppHandle, words: MenuWordsDto) -> Result<(), CommandError> {
    let words = checked(words)?;

    #[cfg(target_os = "macos")]
    {
        use crate::infrastructure::desktop::menu_bar;

        let (answer, changed) = tokio::sync::oneshot::channel();
        let menu = app.clone();
        app.run_on_main_thread(move || {
            let _ = answer.send(menu_bar::name_the_menu_bar(&menu, &words));
        })
        .map_err(|_| unchanged())?;
        changed
            .await
            .map_err(|_| unchanged())?
            .map_err(|_| unchanged())?;
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, words);

    Ok(())
}

/// Every word checked, and the menu bar's words only if each of them is one: a menu half in one
/// language and half refused is not one to make.
fn checked(words: MenuWordsDto) -> Result<MenuWords, CommandError> {
    let word = |said: &str| a_label(said).map(str::to_owned);
    Ok(MenuWords {
        settings: word(&words.settings)?,
        about: word(&words.about)?,
        services: word(&words.services)?,
        hide: word(&words.hide)?,
        hide_others: word(&words.hide_others)?,
        quit: word(&words.quit)?,
        file: word(&words.file)?,
        print: word(&words.print)?,
        file_close: word(&words.file_close)?,
        edit: word(&words.edit)?,
        undo: word(&words.undo)?,
        redo: word(&words.redo)?,
        cut: word(&words.cut)?,
        copy: word(&words.copy)?,
        paste: word(&words.paste)?,
        select_all: word(&words.select_all)?,
        view: word(&words.view)?,
        only_unread: word(&words.only_unread)?,
        window: word(&words.window)?,
        minimize: word(&words.minimize)?,
        zoom: word(&words.zoom)?,
        window_close: word(&words.window_close)?,
        help: word(&words.help)?,
        message: word(&words.message)?,
        archive: word(&words.archive)?,
        move_to: word(&words.move_to)?,
        move_to_junk: word(&words.move_to_junk)?,
        not_junk: word(&words.not_junk)?,
        move_to_trash: word(&words.move_to_trash)?,
        delete_for_good: word(&words.delete_for_good)?,
        mark_read: word(&words.mark_read)?,
        mark_unread: word(&words.mark_unread)?,
        flag: word(&words.flag)?,
        unflag: word(&words.unflag)?,
        next_unread: word(&words.next_unread)?,
        previous_unread: word(&words.previous_unread)?,
    })
}

/// Which items of the Message menu would do anything now, as the window sees it, and the folders
/// Move To would take what it acts on into.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub struct MessageOfferedDto {
    pub archive: bool,
    pub move_to_junk: bool,
    pub not_junk: bool,
    pub move_to_trash: bool,
    pub delete_for_good: bool,
    pub mark_read: bool,
    pub mark_unread: bool,
    pub flag: bool,
    pub unflag: bool,
    pub next_unread: bool,
    pub previous_unread: bool,
    /// In the order the window lists them, each named as it names it; none greys Move To out.
    pub places: Vec<PlaceDto>,
}

/// A folder Move To offers: the folder, and its name as the window shows it.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub struct PlaceDto {
    pub folder_id: String,
    pub name: String,
}

/// The most folders Move To lists. Past this it is not a list of somebody's folders.
const AT_MOST_PLACES: usize = 10_000;

/// The longest folder name Move To shows: the name is the server's, and longer than a menu word.
const AT_MOST_IN_A_NAME: usize = 255;

/// What the window said of each item, as the menu bar holds it.
fn as_offered(offered: MessageOfferedDto) -> Result<MessageOffered, CommandError> {
    Ok(MessageOffered {
        archive: offered.archive,
        move_to_junk: offered.move_to_junk,
        not_junk: offered.not_junk,
        move_to_trash: offered.move_to_trash,
        delete_for_good: offered.delete_for_good,
        mark_read: offered.mark_read,
        mark_unread: offered.mark_unread,
        flag: offered.flag,
        unflag: offered.unflag,
        next_unread: offered.next_unread,
        previous_unread: offered.previous_unread,
        places: placed(offered.places)?,
    })
}

/// The folders Move To lists, checked rather than trusted.
///
/// A folder the window could not have named — not a folder's number — refuses the whole of it, as a
/// word refused refuses the menu bar. A name is the server's own, and one that is no line of text is
/// left out of the menu rather than shown broken: the folder is still in the row's menu and the
/// pane's, where the window draws it.
fn placed(places: Vec<PlaceDto>) -> Result<Vec<Place>, CommandError> {
    if places.len() > AT_MOST_PLACES {
        return Err(CommandError::new(
            ErrorCode::InvalidRequest,
            "That is more folders than a menu lists.",
        ));
    }

    let mut kept = Vec::with_capacity(places.len());
    for place in places {
        let folder = place
            .folder_id
            .parse::<u64>()
            .ok()
            .filter(|number| *number != 0 && number.to_string() == place.folder_id)
            .ok_or_else(|| {
                CommandError::new(ErrorCode::InvalidRequest, "Folder identifier is invalid.")
            })?;
        let name = place.name.trim();
        if name.is_empty()
            || name.chars().count() > AT_MOST_IN_A_NAME
            || name.chars().any(char::is_control)
        {
            continue;
        }
        kept.push(Place {
            folder: folder.to_string(),
            name: name.to_owned(),
        });
    }

    Ok(kept)
}

/// Says which items of the Message menu choosing would do anything now, so that the rest are greyed
/// out, as the system greys an item with nothing to act on.
#[tauri::command]
pub async fn set_menu_message_offered(
    app: AppHandle,
    offered: MessageOfferedDto,
) -> Result<(), CommandError> {
    let offered = as_offered(offered)?;

    #[cfg(target_os = "macos")]
    {
        use crate::infrastructure::desktop::menu_bar;

        let (answer, changed) = tokio::sync::oneshot::channel();
        let menu = app.clone();
        app.run_on_main_thread(move || {
            let _ = answer.send(menu_bar::offer_message(&menu, offered));
        })
        .map_err(|_| unchanged())?;
        changed
            .await
            .map_err(|_| unchanged())?
            .map_err(|_| unchanged())?;
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, offered);

    Ok(())
}

/// Says whether the list shows only unread mail, which Only Unread Messages is checked by, and
/// whether choosing it does anything now: not while the list is covered or not drawn at all.
#[tauri::command]
pub async fn set_menu_only_unread(
    app: AppHandle,
    on: bool,
    offered: bool,
) -> Result<(), CommandError> {
    #[cfg(target_os = "macos")]
    {
        use crate::infrastructure::desktop::menu_bar;

        let (answer, changed) = tokio::sync::oneshot::channel();
        let menu = app.clone();
        app.run_on_main_thread(move || {
            let _ = answer.send(menu_bar::check_only_unread(&menu, Some(on), Some(offered)));
        })
        .map_err(|_| unchanged())?;
        changed
            .await
            .map_err(|_| unchanged())?
            .map_err(|_| unchanged())?;
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, on, offered);

    Ok(())
}

/// Says whether choosing Print does anything now, so that it is greyed out when it would not: with
/// no message being read, or under a panel.
#[tauri::command]
pub async fn set_menu_print_offered(app: AppHandle, offered: bool) -> Result<(), CommandError> {
    #[cfg(target_os = "macos")]
    {
        use crate::infrastructure::desktop::menu_bar;

        let (answer, changed) = tokio::sync::oneshot::channel();
        let menu = app.clone();
        app.run_on_main_thread(move || {
            let _ = answer.send(menu_bar::offer_print(&menu, offered));
        })
        .map_err(|_| unchanged())?;
        changed
            .await
            .map_err(|_| unchanged())?
            .map_err(|_| unchanged())?;
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, offered);

    Ok(())
}

/// Says whether choosing the menu's Undo does anything now, so that it is greyed out when it would
/// not, as the system's is with nothing to undo.
#[tauri::command]
pub async fn set_menu_undo_offered(app: AppHandle, offered: bool) -> Result<(), CommandError> {
    #[cfg(target_os = "macos")]
    {
        use crate::infrastructure::desktop::menu_bar;

        let (answer, changed) = tokio::sync::oneshot::channel();
        let menu = app.clone();
        app.run_on_main_thread(move || {
            let _ = answer.send(menu_bar::offer_undo(&menu, offered));
        })
        .map_err(|_| unchanged())?;
        changed
            .await
            .map_err(|_| unchanged())?
            .map_err(|_| unchanged())?;
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, offered);

    Ok(())
}

#[cfg(target_os = "macos")]
fn unchanged() -> CommandError {
    CommandError::new(ErrorCode::Internal, "The menu could not be changed.")
}

/// The word, checked rather than trusted: short, one line, and nothing the system's own menu
/// renders would read as anything but text.
fn a_label(words: &str) -> Result<&str, CommandError> {
    let label = words.trim();

    if label.is_empty() || label.chars().count() > AT_MOST || label.chars().any(char::is_control) {
        return Err(CommandError::new(
            ErrorCode::InvalidRequest,
            "That is not a word a menu item can carry.",
        ));
    }

    Ok(label)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every word of a menu bar, each saying which it is.
    fn every_word() -> MenuWordsDto {
        MenuWordsDto {
            settings: "Settings…".into(),
            about: "About Lyonoyl Mail".into(),
            services: "Services".into(),
            hide: "Hide Lyonoyl Mail".into(),
            hide_others: "Hide Others".into(),
            quit: "Quit Lyonoyl Mail".into(),
            file: "File".into(),
            print: "Print…".into(),
            file_close: "Close Window (File)".into(),
            edit: "Edit".into(),
            undo: "Undo".into(),
            redo: "Redo".into(),
            cut: "Cut".into(),
            copy: "Copy".into(),
            paste: "Paste".into(),
            select_all: "Select All".into(),
            view: "View".into(),
            window: "Window".into(),
            minimize: "Minimize".into(),
            zoom: "Zoom".into(),
            window_close: "Close Window (Window)".into(),
            help: "Help".into(),
            message: "Message".into(),
            archive: "Archive".into(),
            move_to: "Move to".into(),
            move_to_junk: "Move to Junk".into(),
            not_junk: "Not Junk".into(),
            move_to_trash: "Move to Trash".into(),
            delete_for_good: "Delete for Good…".into(),
            mark_read: "Mark as Read".into(),
            mark_unread: "Mark as Unread".into(),
            flag: "Flag".into(),
            unflag: "Unflag".into(),
            next_unread: "Next Unread Message".into(),
            previous_unread: "Previous Unread Message".into(),
            only_unread: "Only Unread Messages".into(),
        }
    }

    #[test]
    fn every_word_reaches_its_own_place_in_the_menu_bar() {
        let words = checked(MenuWordsDto {
            settings: "  Settings…  ".into(),
            ..every_word()
        })
        .expect("every word is one");

        assert_eq!(
            words,
            MenuWords {
                settings: "Settings…".into(),
                about: "About Lyonoyl Mail".into(),
                services: "Services".into(),
                hide: "Hide Lyonoyl Mail".into(),
                hide_others: "Hide Others".into(),
                quit: "Quit Lyonoyl Mail".into(),
                file: "File".into(),
                print: "Print…".into(),
                file_close: "Close Window (File)".into(),
                edit: "Edit".into(),
                undo: "Undo".into(),
                redo: "Redo".into(),
                cut: "Cut".into(),
                copy: "Copy".into(),
                paste: "Paste".into(),
                select_all: "Select All".into(),
                view: "View".into(),
                window: "Window".into(),
                minimize: "Minimize".into(),
                zoom: "Zoom".into(),
                window_close: "Close Window (Window)".into(),
                help: "Help".into(),
                message: "Message".into(),
                archive: "Archive".into(),
                move_to: "Move to".into(),
                move_to_junk: "Move to Junk".into(),
                not_junk: "Not Junk".into(),
                move_to_trash: "Move to Trash".into(),
                delete_for_good: "Delete for Good…".into(),
                mark_read: "Mark as Read".into(),
                mark_unread: "Mark as Unread".into(),
                flag: "Flag".into(),
                unflag: "Unflag".into(),
                next_unread: "Next Unread Message".into(),
                previous_unread: "Previous Unread Message".into(),
                only_unread: "Only Unread Messages".into(),
            }
        );
    }

    #[test]
    fn each_item_of_the_message_menu_asks_for_what_it_says_and_no_other_item_asks_for_any() {
        assert_eq!(message_asked(ARCHIVE), Some(MessageAskedDto::Archive));
        assert_eq!(
            message_asked(MOVE_TO_TRASH),
            Some(MessageAskedDto::MoveToTrash)
        );
        assert_eq!(
            message_asked(DELETE_FOR_GOOD),
            Some(MessageAskedDto::DeleteForGood)
        );
        assert_eq!(message_asked(MARK_READ), Some(MessageAskedDto::MarkRead));
        assert_eq!(
            message_asked(MARK_UNREAD),
            Some(MessageAskedDto::MarkUnread)
        );
        assert_eq!(
            message_asked(MOVE_TO_JUNK),
            Some(MessageAskedDto::MoveToJunk)
        );
        assert_eq!(message_asked(NOT_JUNK), Some(MessageAskedDto::NotJunk));
        assert_eq!(message_asked(FLAG), Some(MessageAskedDto::Flag));
        assert_eq!(message_asked(UNFLAG), Some(MessageAskedDto::Unflag));
        assert_eq!(
            message_asked(NEXT_UNREAD),
            Some(MessageAskedDto::NextUnread)
        );
        assert_eq!(
            message_asked(PREVIOUS_UNREAD),
            Some(MessageAskedDto::PreviousUnread)
        );
        for other in [UNDO, PRINT, SETTINGS, "", "message-move-to"] {
            assert_eq!(message_asked(other), None, "{other:?}");
        }
    }

    #[test]
    fn what_the_window_offers_reaches_the_item_it_was_said_of_and_no_other() {
        let nothing = || MessageOfferedDto {
            archive: false,
            move_to_junk: false,
            not_junk: false,
            move_to_trash: false,
            delete_for_good: false,
            mark_read: false,
            mark_unread: false,
            flag: false,
            unflag: false,
            next_unread: false,
            previous_unread: false,
            places: Vec::new(),
        };
        let one_at_a_time = [
            (
                ARCHIVE,
                MessageOfferedDto {
                    archive: true,
                    ..nothing()
                },
            ),
            (
                MOVE_TO_JUNK,
                MessageOfferedDto {
                    move_to_junk: true,
                    ..nothing()
                },
            ),
            (
                NOT_JUNK,
                MessageOfferedDto {
                    not_junk: true,
                    ..nothing()
                },
            ),
            (
                MOVE_TO_TRASH,
                MessageOfferedDto {
                    move_to_trash: true,
                    ..nothing()
                },
            ),
            (
                DELETE_FOR_GOOD,
                MessageOfferedDto {
                    delete_for_good: true,
                    ..nothing()
                },
            ),
            (
                MARK_READ,
                MessageOfferedDto {
                    mark_read: true,
                    ..nothing()
                },
            ),
            (
                MARK_UNREAD,
                MessageOfferedDto {
                    mark_unread: true,
                    ..nothing()
                },
            ),
            (
                FLAG,
                MessageOfferedDto {
                    flag: true,
                    ..nothing()
                },
            ),
            (
                UNFLAG,
                MessageOfferedDto {
                    unflag: true,
                    ..nothing()
                },
            ),
            (
                NEXT_UNREAD,
                MessageOfferedDto {
                    next_unread: true,
                    ..nothing()
                },
            ),
            (
                PREVIOUS_UNREAD,
                MessageOfferedDto {
                    previous_unread: true,
                    ..nothing()
                },
            ),
        ];
        let every_item = one_at_a_time.each_ref().map(|(item, _)| *item);

        for (said_of, offered) in one_at_a_time {
            let offered = as_offered(offered).expect("an offer the menu can hold");
            for item in every_item {
                assert_eq!(
                    offered.of(item),
                    Some(item == said_of),
                    "{item} once {said_of} is offered"
                );
            }
        }
    }

    #[test]
    fn a_folder_of_move_to_asks_to_move_into_that_folder_and_nothing_else_is_one() {
        assert_eq!(
            message_asked("message-move-into:14"),
            Some(MessageAskedDto::MoveTo {
                folder: "14".into()
            })
        );
        for not_one in [
            "message-move-into:",
            "message-move-into:0",
            "message-move-into:+14",
            "message-move-into:014",
            "message-move-into:14 ",
            "message-move-into:-14",
            "message-move-into:18446744073709551616",
            "message-move-into:fourteen",
        ] {
            assert_eq!(message_asked(not_one), None, "{not_one:?}");
        }
    }

    #[test]
    fn the_window_hears_which_item_was_chosen_in_its_own_words() {
        assert_eq!(
            serde_json::to_value([
                MessageAskedDto::Archive,
                MessageAskedDto::MoveTo {
                    folder: "14".into(),
                },
                MessageAskedDto::MoveToJunk,
                MessageAskedDto::NotJunk,
                MessageAskedDto::MoveToTrash,
                MessageAskedDto::DeleteForGood,
                MessageAskedDto::MarkRead,
                MessageAskedDto::MarkUnread,
                MessageAskedDto::Flag,
                MessageAskedDto::Unflag,
                MessageAskedDto::NextUnread,
                MessageAskedDto::PreviousUnread,
            ])
            .expect("written"),
            serde_json::json!([
                { "item": "archive" },
                { "item": "moveTo", "folder": "14" },
                { "item": "moveToJunk" },
                { "item": "notJunk" },
                { "item": "moveToTrash" },
                { "item": "deleteForGood" },
                { "item": "markRead" },
                { "item": "markUnread" },
                { "item": "flag" },
                { "item": "unflag" },
                { "item": "nextUnread" },
                { "item": "previousUnread" },
            ])
        );
    }

    fn place(folder_id: &str, name: &str) -> PlaceDto {
        PlaceDto {
            folder_id: folder_id.into(),
            name: name.into(),
        }
    }

    #[test]
    fn move_to_lists_the_folders_it_was_handed_in_their_order_and_names() {
        assert_eq!(
            placed(vec![
                place("14", "Projects"),
                place("9", "  Récépissés & reçus  "),
                place("27", "受信箱"),
            ])
            .expect("every one a folder"),
            vec![
                Place {
                    folder: "14".into(),
                    name: "Projects".into()
                },
                Place {
                    folder: "9".into(),
                    name: "Récépissés & reçus".into()
                },
                Place {
                    folder: "27".into(),
                    name: "受信箱".into()
                },
            ]
        );
        assert_eq!(placed(Vec::new()).expect("none is a list"), Vec::new());
    }

    #[test]
    fn a_name_that_is_no_line_of_text_leaves_its_folder_out_and_the_rest_in() {
        let kept = placed(vec![
            place("1", ""),
            place("2", "   "),
            place("3", "Two\nlines"),
            place("4", "Bell\u{7}"),
            place("5", &"n".repeat(AT_MOST_IN_A_NAME + 1)),
            place("6", &"n".repeat(AT_MOST_IN_A_NAME)),
            place("7", "Kept"),
        ])
        .expect("every one a folder");

        assert_eq!(
            kept.iter()
                .map(|place| place.folder.as_str())
                .collect::<Vec<_>>(),
            ["6", "7"]
        );
    }

    #[test]
    fn a_folder_the_window_could_not_have_named_refuses_the_whole_list() {
        for folder in ["", "0", "x", "+3", "03", "-3", "3.0"] {
            assert_eq!(
                placed(vec![place("7", "Kept"), place(folder, "Projects")])
                    .expect_err("refused")
                    .code,
                ErrorCode::InvalidRequest,
                "{folder:?}"
            );
        }
        assert_eq!(
            placed(vec![place("7", "Kept"); AT_MOST_PLACES + 1])
                .expect_err("refused")
                .code,
            ErrorCode::InvalidRequest
        );
        assert!(placed(vec![place("7", "Kept"); AT_MOST_PLACES]).is_ok());
    }

    #[test]
    fn one_word_refused_refuses_the_whole_menu_bar() {
        for refused in [
            MenuWordsDto {
                only_unread: "Only\nUnread".into(),
                ..every_word()
            },
            MenuWordsDto {
                help: String::new(),
                ..every_word()
            },
            MenuWordsDto {
                quit: "Quit\nLyonoyl Mail".into(),
                ..every_word()
            },
            MenuWordsDto {
                zoom: "z".repeat(AT_MOST + 1),
                ..every_word()
            },
            MenuWordsDto {
                mark_unread: "Mark as\nUnread".into(),
                ..every_word()
            },
            MenuWordsDto {
                unflag: String::new(),
                ..every_word()
            },
        ] {
            assert_eq!(
                checked(refused).expect_err("refused").code,
                ErrorCode::InvalidRequest
            );
        }
    }

    #[test]
    fn a_word_in_any_script_is_carried_as_it_was_written() {
        for word in ["Settings…", "Einstellungen …", "設定…", "الإعدادات…"] {
            assert_eq!(a_label(word).expect("a word"), word);
        }
        assert_eq!(a_label("  Settings…  ").expect("trimmed"), "Settings…");
    }

    #[test]
    fn nothing_is_not_a_word() {
        for nothing in ["", "   "] {
            assert_eq!(
                a_label(nothing).expect_err("refused").code,
                ErrorCode::InvalidRequest
            );
        }
    }

    #[test]
    fn a_second_line_is_refused() {
        // What the system's renderer does with a line break or a control character is not this
        // application's to reason about.
        for broken in ["Settings\n…", "Settings\u{7}", "Set\ttings"] {
            assert_eq!(
                a_label(broken).expect_err("refused").code,
                ErrorCode::InvalidRequest,
                "{broken:?}"
            );
        }
    }

    #[test]
    fn a_word_is_as_long_as_a_menu_item_holds_and_no_longer() {
        assert!(a_label(&"a".repeat(AT_MOST)).is_ok());
        assert_eq!(
            a_label(&"a".repeat(AT_MOST + 1)).expect_err("refused").code,
            ErrorCode::InvalidRequest
        );
        // Counted in characters, so a script that takes more bytes is held to the same length.
        assert!(a_label(&"設".repeat(AT_MOST)).is_ok());
    }
}
