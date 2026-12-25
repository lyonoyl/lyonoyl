//! The menu bar, in the words the window hands over: every menu and every item in it, the settings
//! item, the Edit menu's own Undo, the View menu's Only Unread Messages and the Message menu among
//! them.
//!
//! On macOS the menu bar starts as the one the framework builds, in its own English, and is made
//! again in the window's words the moment the window names them, and again at every language the
//! person chooses. What the system titles itself stays the system's: the full-screen item, which
//! AppKit retitles as it is shown, and what it adds on its own. Windows and Linux have no menu bar,
//! and nothing here does anything there.
//!
//! Every function here runs on the event loop's thread, where the menu lives: called from there, the
//! framework changes the menu at once rather than queueing each change behind whatever else is
//! waiting, so a run of changes is one change to anybody else.

use tauri::{AppHandle, Runtime};

/// What the settings item is known by when it is chosen.
pub const SETTINGS: &str = "settings";

/// What the item saying what the application is is known by when it is chosen.
pub const ABOUT: &str = "about";

/// What the application's own Undo is known by when it is chosen.
pub const UNDO: &str = "undo";

/// Print in the File menu, which prints the message being read.
pub const PRINT: &str = "print";

/// What the View menu's Only Unread Messages is known by when it is chosen.
pub const ONLY_UNREAD: &str = "view-only-unread";

/// What the Message menu's items are known by when they are chosen.
pub const ARCHIVE: &str = "message-archive";
pub const MOVE_TO_JUNK: &str = "message-move-to-junk";
pub const NOT_JUNK: &str = "message-not-junk";
pub const MOVE_TO_TRASH: &str = "message-move-to-trash";
pub const DELETE_FOR_GOOD: &str = "message-delete-for-good";
pub const MARK_READ: &str = "message-mark-read";
pub const MARK_UNREAD: &str = "message-mark-unread";
pub const FLAG: &str = "message-flag";
pub const UNFLAG: &str = "message-unflag";
pub const NEXT_UNREAD: &str = "message-next-unread";
pub const PREVIOUS_UNREAD: &str = "message-previous-unread";
/// What the Move To submenu is known by. Only a menu bar has one.
#[cfg(any(target_os = "macos", test))]
pub const MOVE_TO: &str = "message-move-to";
/// What an item of the Move To submenu is known by: this, then the folder it moves into.
pub const MOVE_INTO: &str = "message-move-into:";

/// A folder the Move To submenu offers: what it is known by, and its name as the window words it.
///
/// Read on macOS alone, which is the one system with a menu bar to draw it in; the window hands it
/// over on every system, and elsewhere it is checked and dropped.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub struct Place {
    pub folder: String,
    pub name: String,
}

/// Which of the Message menu's items choosing would do anything now, as the window last said, and
/// where Move To would take what it acts on.
///
/// Each greyed out when it would not, as the system greys an item with nothing to act on: with no
/// message read and none selected, or under a panel, or with a screen over the list. The two that go
/// to another message act on the list, and are greyed only where there is none with mail in it.
/// Nothing is offered until the window says, since until then nothing is being read.
///
/// Read on macOS alone, as [`Place`] is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub struct MessageOffered {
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
    /// The folders Move To lists; none greys it out.
    pub places: Vec<Place>,
}

impl MessageOffered {
    /// Whether the item known by `id` is offered, or nothing for an item not of the Message menu.
    #[cfg(any(target_os = "macos", test))]
    pub fn of(&self, id: &str) -> Option<bool> {
        match id {
            ARCHIVE => Some(self.archive),
            MOVE_TO_JUNK => Some(self.move_to_junk),
            NOT_JUNK => Some(self.not_junk),
            MOVE_TO => Some(!self.places.is_empty()),
            MOVE_TO_TRASH => Some(self.move_to_trash),
            DELETE_FOR_GOOD => Some(self.delete_for_good),
            MARK_READ => Some(self.mark_read),
            MARK_UNREAD => Some(self.mark_unread),
            FLAG => Some(self.flag),
            UNFLAG => Some(self.unflag),
            NEXT_UNREAD => Some(self.next_unread),
            PREVIOUS_UNREAD => Some(self.previous_unread),
            _ => None,
        }
    }
}

/// What the Message menu offers now, kept for the reason `OFFERED` is: the menu is made again, and
/// each time with this.
#[cfg(target_os = "macos")]
static MESSAGE_OFFERED: std::sync::Mutex<MessageOffered> = std::sync::Mutex::new(MessageOffered {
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
});

#[cfg(target_os = "macos")]
fn message_offered() -> MessageOffered {
    MESSAGE_OFFERED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

/// What an item of the Move To submenu says for a folder: its own name, shown as it is.
///
/// The menu takes a lone `&` for the mark of a letter to underline and drops it, so an `&` of the
/// folder's own name is written twice to be shown once.
#[cfg(any(target_os = "macos", test))]
fn shown_as_it_is(name: &str) -> String {
    name.replace('&', "&&")
}

/// The items of the Move To submenu, one a folder.
#[cfg(target_os = "macos")]
fn places_of<R: Runtime>(
    app: &AppHandle<R>,
    offered: &MessageOffered,
) -> tauri::Result<Vec<tauri::menu::MenuItem<R>>> {
    offered
        .places
        .iter()
        .map(|place| {
            tauri::menu::MenuItemBuilder::with_id(
                format!("{MOVE_INTO}{}", place.folder),
                shown_as_it_is(&place.name),
            )
            .build(app)
        })
        .collect()
}

/// Whether choosing the application's own Undo does anything now, as the window last said: greyed
/// out when it would do nothing, as the system's is with nothing to undo. Kept here rather than
/// on the item alone, because the item is made again — the first time the window names it, and
/// after each of the system's panels — and each time it is made with this. Offered until the window
/// says otherwise, so a window that never says leaves it working.
#[cfg(target_os = "macos")]
static OFFERED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Whether choosing Print does anything now, as the window last said: while a message is being
/// read and nothing covers it. Kept for the reason `OFFERED` is, and greyed until the window says
/// otherwise, since until then nothing is being read.
#[cfg(target_os = "macos")]
static PRINT_OFFERED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the list shows only unread mail, as the window last said: what Only Unread Messages is
/// checked by, kept for the reason `OFFERED` is. The window starts showing all of it.
#[cfg(target_os = "macos")]
static ONLY_UNREAD_SHOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether choosing Only Unread Messages does anything now, as the window last said: while the
/// list is drawn and nothing covers it. Kept for the reason `OFFERED` is, and greyed until the
/// window says otherwise, since with no list drawn nothing would hear it chosen.
#[cfg(target_os = "macos")]
static ONLY_UNREAD_OFFERED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// The words of the menu bar, every one as the window hands it over.
///
/// Read on macOS alone, as [`Place`] is: the words are checked on every system, so a window that
/// hands over something that is not a word is refused the same way everywhere.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub struct MenuWords {
    pub settings: String,
    pub about: String,
    pub services: String,
    pub hide: String,
    pub hide_others: String,
    pub quit: String,
    pub file: String,
    pub print: String,
    pub file_close: String,
    pub edit: String,
    pub undo: String,
    pub redo: String,
    pub cut: String,
    pub copy: String,
    pub paste: String,
    pub select_all: String,
    pub view: String,
    pub only_unread: String,
    pub window: String,
    pub minimize: String,
    pub zoom: String,
    pub window_close: String,
    pub help: String,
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

/// Makes the menu bar again in these words: the menus and items the framework starts with, in the
/// same places, with the settings item after the one saying what the application is, where every
/// application on this system keeps its settings, and the application's own Undo where the
/// system's would be.
///
/// Made whole rather than renamed item by item: the framework's items are known by nothing but
/// their words, which are the very thing being changed. The Window and Help menus keep the names the
/// framework gives them, by which it hands them to the system as the menus it fills on its own.
#[cfg(target_os = "macos")]
pub fn name_the_menu_bar<R: Runtime>(app: &AppHandle<R>, words: &MenuWords) -> tauri::Result<()> {
    use tauri::menu::{
        CheckMenuItemBuilder, Menu, MenuItemBuilder, PredefinedMenuItem, Submenu, HELP_SUBMENU_ID,
        WINDOW_SUBMENU_ID,
    };

    let package = app.package_info();

    // The application's own rather than the system's panel, which shows a name, a version and a
    // line of copyright and nothing a person can press: the window's panel adds whether a newer
    // version is out and the project's pages, and it is the one the settings open on every system.
    let about = MenuItemBuilder::with_id(ABOUT, &words.about).build(app)?;
    let settings = MenuItemBuilder::with_id(SETTINGS, &words.settings)
        .accelerator("CmdOrCtrl+,")
        .build(app)?;
    // The application's own: the system's sends its undo to the window's text and nowhere else.
    // Chosen with nobody typing, it undid what was last typed into a field that had lost the focus,
    // the search box behind the list, and brought back no message. This one asks the window, which
    // gives a field its own undo and takes back the last message put away where nobody types; the
    // same key, so the key reaches it wherever the window leaves the key to the menu.
    let undo = MenuItemBuilder::with_id(UNDO, &words.undo)
        .accelerator("CmdOrCtrl+Z")
        .enabled(OFFERED.load(std::sync::atomic::Ordering::Relaxed))
        .build(app)?;

    let application = Submenu::with_items(
        app,
        package.name.clone(),
        true,
        &[
            &about,
            &PredefinedMenuItem::separator(app)?,
            &settings,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::services(app, Some(&words.services))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, Some(&words.hide))?,
            &PredefinedMenuItem::hide_others(app, Some(&words.hide_others))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::quit(app, Some(&words.quit))?,
        ],
    )?;
    // Print, where every application on this system keeps it, with the key every one gives it. The
    // window takes the key itself wherever it reads a message, so this is the pointer's way; the
    // system's dialog comes from what the window asks.
    let print = MenuItemBuilder::with_id(PRINT, &words.print)
        .accelerator("CmdOrCtrl+P")
        .enabled(PRINT_OFFERED.load(std::sync::atomic::Ordering::Relaxed))
        .build(app)?;
    let file = Submenu::with_items(
        app,
        &words.file,
        true,
        &[
            &print,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::close_window(app, Some(&words.file_close))?,
        ],
    )?;
    let edit = Submenu::with_items(
        app,
        &words.edit,
        true,
        &[
            &undo,
            &PredefinedMenuItem::redo(app, Some(&words.redo))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, Some(&words.cut))?,
            &PredefinedMenuItem::copy(app, Some(&words.copy))?,
            &PredefinedMenuItem::paste(app, Some(&words.paste))?,
            &PredefinedMenuItem::select_all(app, Some(&words.select_all))?,
        ],
    )?;
    // Only Unread Messages is checked while the list shows only unread mail, and chosen it asks the
    // window for the other: the control at the foot of the list, from the menu. No key of its own,
    // as the control has none, and greyed where the list is not there to change. The full-screen
    // item is titled by the system, which calls it Enter or Exit Full Screen as it shows the menu,
    // over any word given it.
    let only_unread = CheckMenuItemBuilder::with_id(ONLY_UNREAD, &words.only_unread)
        .checked(ONLY_UNREAD_SHOWN.load(std::sync::atomic::Ordering::Relaxed))
        .enabled(ONLY_UNREAD_OFFERED.load(std::sync::atomic::Ordering::Relaxed))
        .build(app)?;
    let view = Submenu::with_items(
        app,
        &words.view,
        true,
        &[
            &only_unread,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::fullscreen(app, None)?,
        ],
    )?;
    // Done to the message being read, or to every message selected in the list: what the reader's
    // buttons, the row's menu and the window's keys do; and at the end the two that go through the
    // list to another message, as the window's letters do. No key of its own: the window's keys do it
    // already where nobody types, and where somebody types the keys are the field's. A key shared by
    // two items is never the second's either: the system gives it to the first that carries it,
    // greyed out or not, so Unflag would be offered beside a key that does nothing.
    let offered = message_offered();
    let about_a_message = |id: &str, label: &str, enabled: bool| {
        MenuItemBuilder::with_id(id, label)
            .enabled(enabled)
            .build(app)
    };
    let places = places_of(app, &offered)?;
    let into: Vec<&dyn tauri::menu::IsMenuItem<R>> = places
        .iter()
        .map(|place| place as &dyn tauri::menu::IsMenuItem<R>)
        .collect();
    let move_to =
        Submenu::with_id_and_items(app, MOVE_TO, &words.move_to, !places.is_empty(), &into)?;
    let message = Submenu::with_items(
        app,
        &words.message,
        true,
        &[
            &about_a_message(ARCHIVE, &words.archive, offered.archive)?,
            &move_to,
            &about_a_message(MOVE_TO_JUNK, &words.move_to_junk, offered.move_to_junk)?,
            &about_a_message(NOT_JUNK, &words.not_junk, offered.not_junk)?,
            &about_a_message(MOVE_TO_TRASH, &words.move_to_trash, offered.move_to_trash)?,
            &about_a_message(
                DELETE_FOR_GOOD,
                &words.delete_for_good,
                offered.delete_for_good,
            )?,
            &PredefinedMenuItem::separator(app)?,
            &about_a_message(MARK_READ, &words.mark_read, offered.mark_read)?,
            &about_a_message(MARK_UNREAD, &words.mark_unread, offered.mark_unread)?,
            &about_a_message(FLAG, &words.flag, offered.flag)?,
            &about_a_message(UNFLAG, &words.unflag, offered.unflag)?,
            &PredefinedMenuItem::separator(app)?,
            &about_a_message(NEXT_UNREAD, &words.next_unread, offered.next_unread)?,
            &about_a_message(
                PREVIOUS_UNREAD,
                &words.previous_unread,
                offered.previous_unread,
            )?,
        ],
    )?;
    let window = Submenu::with_id_and_items(
        app,
        WINDOW_SUBMENU_ID,
        &words.window,
        true,
        &[
            &PredefinedMenuItem::minimize(app, Some(&words.minimize))?,
            &PredefinedMenuItem::maximize(app, Some(&words.zoom))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::close_window(app, Some(&words.window_close))?,
        ],
    )?;
    let help = Submenu::with_id_and_items(app, HELP_SUBMENU_ID, &words.help, true, &[])?;

    app.set_menu(Menu::with_items(
        app,
        &[&application, &file, &edit, &view, &message, &window, &help],
    )?)?;
    Ok(())
}

/// The application's own Undo, with the window's word, where the system's stands.
#[cfg(target_os = "macos")]
fn in_place_of<R: Runtime>(
    app: &AppHandle<R>,
    submenu: &tauri::menu::Submenu<R>,
    at: usize,
    system: &tauri::menu::PredefinedMenuItem<R>,
    label: &str,
) -> tauri::Result<()> {
    let own = tauri::menu::MenuItemBuilder::with_id(UNDO, label)
        .accelerator("CmdOrCtrl+Z")
        .enabled(OFFERED.load(std::sync::atomic::Ordering::Relaxed))
        .build(app)?;
    submenu.insert(&own, at)?;
    submenu.remove(system)
}

/// Greys the application's own Undo out, or offers it again, as the window says choosing it would
/// or would not do anything.
#[cfg(target_os = "macos")]
pub fn offer_undo<R: Runtime>(app: &AppHandle<R>, offered: bool) -> tauri::Result<()> {
    use tauri::menu::MenuItemKind;

    OFFERED.store(offered, std::sync::atomic::Ordering::Relaxed);

    let Some(menu) = app.menu() else {
        return Ok(());
    };

    for submenu in menu.items()? {
        let MenuItemKind::Submenu(submenu) = submenu else {
            continue;
        };

        for item in submenu.items()? {
            if let MenuItemKind::MenuItem(own) = item {
                if own.id() == UNDO {
                    return own.set_enabled(offered);
                }
            }
        }
    }

    // Not in the menu: not named yet, or a system panel is up. It is made with this when it is.
    Ok(())
}

/// Greys Print out, or offers it again, as the window says choosing it would or would not do
/// anything.
#[cfg(target_os = "macos")]
pub fn offer_print<R: Runtime>(app: &AppHandle<R>, offered: bool) -> tauri::Result<()> {
    use tauri::menu::MenuItemKind;

    PRINT_OFFERED.store(offered, std::sync::atomic::Ordering::Relaxed);

    let Some(menu) = app.menu() else {
        return Ok(());
    };

    for submenu in menu.items()? {
        let MenuItemKind::Submenu(submenu) = submenu else {
            continue;
        };

        for item in submenu.items()? {
            if let MenuItemKind::MenuItem(own) = item {
                if own.id() == PRINT {
                    return own.set_enabled(offered);
                }
            }
        }
    }

    // Not in the menu: not named yet. It is made with this when it is.
    Ok(())
}

/// Checks Only Unread Messages, or takes the mark off, as the window says the list shows only
/// unread mail or all of it; and greys it, or not, as the window says whether choosing it does
/// anything now.
///
/// Also what puts the mark back when the item is chosen: the system moves it on the click, before
/// the window has changed what it shows, and the window says what it shows once it has.
#[cfg(target_os = "macos")]
pub fn check_only_unread<R: Runtime>(
    app: &AppHandle<R>,
    shown: Option<bool>,
    offered: Option<bool>,
) -> tauri::Result<()> {
    use std::sync::atomic::Ordering;
    use tauri::menu::MenuItemKind;

    if let Some(shown) = shown {
        ONLY_UNREAD_SHOWN.store(shown, Ordering::Relaxed);
    }
    if let Some(offered) = offered {
        ONLY_UNREAD_OFFERED.store(offered, Ordering::Relaxed);
    }
    let shown = ONLY_UNREAD_SHOWN.load(Ordering::Relaxed);
    let offered = ONLY_UNREAD_OFFERED.load(Ordering::Relaxed);

    let Some(menu) = app.menu() else {
        return Ok(());
    };

    for submenu in menu.items()? {
        let MenuItemKind::Submenu(submenu) = submenu else {
            continue;
        };

        for item in submenu.items()? {
            if let MenuItemKind::Check(own) = item {
                if own.id() == ONLY_UNREAD {
                    own.set_checked(shown)?;
                    return own.set_enabled(offered);
                }
            }
        }
    }

    // Not in the menu: not named yet, or a system panel is up. It is made with this when it is.
    Ok(())
}

/// Greys the Message menu's items out, or offers them again, as the window says choosing each
/// would or would not do anything.
#[cfg(target_os = "macos")]
pub fn offer_message<R: Runtime>(app: &AppHandle<R>, offered: MessageOffered) -> tauri::Result<()> {
    use tauri::menu::MenuItemKind;

    let before = std::mem::replace(
        &mut *MESSAGE_OFFERED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
        offered.clone(),
    );
    // Made again only when the folders change, which is when the selection moves to another
    // folder: not at every message selected, each of which says the same folders again.
    let moved = before.places != offered.places;

    let Some(menu) = app.menu() else {
        return Ok(());
    };

    for submenu in menu.items()? {
        let MenuItemKind::Submenu(submenu) = submenu else {
            continue;
        };

        for item in submenu.items()? {
            match item {
                MenuItemKind::MenuItem(own) => {
                    if let Some(enabled) = offered.of(own.id().as_ref()) {
                        own.set_enabled(enabled)?;
                    }
                }
                // Move To holds the folders of what it acts on now, made again for each.
                MenuItemKind::Submenu(move_to) if move_to.id() == MOVE_TO => {
                    if moved {
                        for place in move_to.items()? {
                            if let MenuItemKind::MenuItem(place) = place {
                                move_to.remove(&place)?;
                            }
                        }
                        for place in places_of(app, &offered)? {
                            move_to.append(&place)?;
                        }
                    }
                    move_to.set_enabled(!offered.places.is_empty())?;
                }
                _ => {}
            }
        }
    }

    // Not in the menu: not named yet. It is made with this when it is.
    Ok(())
}

/// Raises one of the system's panels — the one a file is saved from, or chosen in — with the
/// system's Undo in the Edit menu for as long as it is up, and the application's own back after it,
/// with the word it had.
///
/// The panel is not the window. Its name field gets its undo the way every field outside the window
/// does, from the system's item, which sends it to whatever has the focus; the application's own
/// item only ever asks the window, so with it in the menu the key undid nothing in the panel.
#[cfg(target_os = "macos")]
pub fn with_system_undo<R: Runtime, T>(app: &AppHandle<R>, panel: impl FnOnce() -> T) -> T {
    let aside = stand_aside(app).ok().flatten();
    let answer = panel();
    if let Some((stand_in, label)) = aside {
        // Nothing to say if it fails: the menu keeps the system's Undo, in the window's word, and
        // the window's own key still takes back what was put away.
        let _ = come_back(app, &stand_in, &label);
    }
    answer
}

/// The same, where there is no menu bar to change.
#[cfg(not(target_os = "macos"))]
pub fn with_system_undo<R: Runtime, T>(_app: &AppHandle<R>, panel: impl FnOnce() -> T) -> T {
    panel()
}

/// Puts the system's Undo where the application's own is, in the word the window gave the
/// application's — the core writes no word of its own for a person — and answers with what the
/// stand-in is known by and that word: nothing when the application's own is not in the menu, the
/// window not having named it yet.
#[cfg(target_os = "macos")]
fn stand_aside<R: Runtime>(
    app: &AppHandle<R>,
) -> tauri::Result<Option<(tauri::menu::MenuId, String)>> {
    use tauri::menu::{MenuItemKind, PredefinedMenuItem};

    let Some(menu) = app.menu() else {
        return Ok(None);
    };

    for submenu in menu.items()? {
        let MenuItemKind::Submenu(submenu) = submenu else {
            continue;
        };

        for (at, item) in submenu.items()?.into_iter().enumerate() {
            if let MenuItemKind::MenuItem(own) = item {
                if own.id() == UNDO {
                    let label = own.text()?;
                    let stand_in = PredefinedMenuItem::undo(app, Some(&label))?;
                    submenu.insert(&stand_in, at)?;
                    submenu.remove(&own)?;
                    return Ok(Some((stand_in.id().clone(), label)));
                }
            }
        }
    }

    Ok(None)
}

/// Puts the application's own Undo back where the stand-in is, found by what it is known by.
#[cfg(target_os = "macos")]
fn come_back<R: Runtime>(
    app: &AppHandle<R>,
    stand_in: &tauri::menu::MenuId,
    label: &str,
) -> tauri::Result<()> {
    use tauri::menu::MenuItemKind;

    let Some(menu) = app.menu() else {
        return Ok(());
    };

    for submenu in menu.items()? {
        let MenuItemKind::Submenu(submenu) = submenu else {
            continue;
        };

        for (at, item) in submenu.items()?.into_iter().enumerate() {
            if let MenuItemKind::Predefined(system) = item {
                if system.id() == stand_in {
                    return in_place_of(app, &submenu, at, &system, label);
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_item_of_the_message_menu_is_offered_as_the_window_said_and_no_other_item_is_its() {
        let offered = MessageOffered {
            archive: true,
            move_to_junk: false,
            not_junk: true,
            move_to_trash: false,
            delete_for_good: true,
            mark_read: true,
            mark_unread: false,
            flag: false,
            unflag: true,
            next_unread: true,
            previous_unread: false,
            places: vec![Place {
                folder: "14".into(),
                name: "Projects".into(),
            }],
        };

        assert_eq!(offered.of(ARCHIVE), Some(true));
        assert_eq!(offered.of(MOVE_TO), Some(true));
        assert_eq!(offered.of(MOVE_TO_JUNK), Some(false));
        assert_eq!(offered.of(NOT_JUNK), Some(true));
        assert_eq!(offered.of(MOVE_TO_TRASH), Some(false));
        assert_eq!(offered.of(DELETE_FOR_GOOD), Some(true));
        assert_eq!(offered.of(MARK_READ), Some(true));
        assert_eq!(offered.of(MARK_UNREAD), Some(false));
        assert_eq!(offered.of(FLAG), Some(false));
        assert_eq!(offered.of(UNFLAG), Some(true));
        assert_eq!(offered.of(NEXT_UNREAD), Some(true));
        assert_eq!(offered.of(PREVIOUS_UNREAD), Some(false));
        for other in [UNDO, SETTINGS, "", "message", "message-move-into:14"] {
            assert_eq!(offered.of(other), None, "{other:?}");
        }
    }

    #[test]
    fn a_folder_name_is_shown_with_every_ampersand_it_has() {
        // What the menu does with a lone ampersand: drops it as the mark of a letter to underline.
        fn as_the_menu_shows(label: &str) -> String {
            label
                .replace("&&", "\u{0}")
                .replace('&', "")
                .replace('\u{0}', "&")
        }

        for name in ["Bills & receipts", "&", "R&&D", "Projects", ""] {
            assert_eq!(as_the_menu_shows(&shown_as_it_is(name)), name, "{name:?}");
        }
    }

    #[test]
    fn the_message_menu_offers_nothing_until_the_window_says() {
        assert_eq!(MessageOffered::default().of(ARCHIVE), Some(false));
        assert_eq!(MessageOffered::default().of(MOVE_TO), Some(false));
        assert_eq!(MessageOffered::default().of(MARK_UNREAD), Some(false));
        assert_eq!(MessageOffered::default().of(MOVE_TO_JUNK), Some(false));
        assert_eq!(MessageOffered::default().of(NOT_JUNK), Some(false));
        assert_eq!(MessageOffered::default().of(FLAG), Some(false));
        assert_eq!(MessageOffered::default().of(UNFLAG), Some(false));
        assert_eq!(MessageOffered::default().of(NEXT_UNREAD), Some(false));
        assert_eq!(MessageOffered::default().of(PREVIOUS_UNREAD), Some(false));
    }

    // Nothing here tells the item anything, so this is how the menu bar is first made: with no
    // list drawn yet, choosing the item would be heard by nobody.
    #[cfg(target_os = "macos")]
    #[test]
    fn only_unread_messages_is_greyed_and_unchecked_until_the_window_says() {
        use std::sync::atomic::Ordering;

        assert!(!ONLY_UNREAD_OFFERED.load(Ordering::Relaxed));
        assert!(!ONLY_UNREAD_SHOWN.load(Ordering::Relaxed));
    }
}
