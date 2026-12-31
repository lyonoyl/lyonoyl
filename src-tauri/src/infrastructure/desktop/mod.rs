//! What the application is to the system it runs on: its icon, its menus, its notices, and what it asks
//! the system to do for it.
//!
//! Each file wraps one thing the system offers, says where the three systems differ in it, and decides
//! nothing a person did not: the choices arrive from the use cases, and the words from the window.

pub mod app_icon;
pub mod attention;
pub mod badge;
pub mod dialog;
pub mod dropping;
pub mod mail_links;
pub mod menu_bar;
pub mod notification;
/// Unix only: Windows sets a process no limit of this kind.
#[cfg(unix)]
pub mod open_files;
pub mod opening;
pub mod printing;
pub mod relaunch;
pub mod title_bar;
pub mod words;
