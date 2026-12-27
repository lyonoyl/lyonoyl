//! The picture the application shows itself as while it runs, chosen in the settings.
//!
//! Worn where a running application can change it, which is the Dock on macOS, and offered there
//! alone. Windows draws a program's taskbar button from the program's own picture, whatever its
//! window wears — Tauri's `set_icon` reaches only the small one in the window's corner — and a Linux
//! desktop shows the picture of an application's desktop entry wherever it finds one, rather than
//! its window's. What macOS shows of the application itself — in Finder, on a notification — stays
//! the picture it was built with, whichever is chosen.

#[cfg(target_os = "macos")]
mod dock;

#[cfg(target_os = "macos")]
use lyonoyl_domain::preferences::AppIcon;
use lyonoyl_domain::preferences::Preferences;
use tauri::AppHandle;

/// Whether this system lets the running application change the picture it shows itself as.
pub const WEARABLE: bool = cfg!(target_os = "macos");

/// Puts the chosen picture on: the same picture whether the window is light or dark.
pub fn wear(app: &AppHandle, preferences: &Preferences) {
    #[cfg(target_os = "macos")]
    dock::wear(app, picture(preferences.app_icon()));
    #[cfg(not(target_os = "macos"))]
    let _ = (app, preferences);
}

/// The picture for one choice, as this build carries it: square on Apple's grid, for the Dock.
#[cfg(target_os = "macos")]
fn picture(icon: AppIcon) -> &'static [u8] {
    match icon {
        AppIcon::Ink => include_bytes!("../../../../icons/choice/macos/ink.png"),
        AppIcon::Indigo => include_bytes!("../../../../icons/choice/macos/indigo.png"),
        AppIcon::Dusk => include_bytes!("../../../../icons/choice/macos/dusk.png"),
        AppIcon::Plum => include_bytes!("../../../../icons/choice/macos/plum.png"),
        AppIcon::Graphite => include_bytes!("../../../../icons/choice/macos/graphite.png"),
        AppIcon::Sky => include_bytes!("../../../../icons/choice/macos/sky.png"),
        AppIcon::Paper => include_bytes!("../../../../icons/choice/macos/paper.png"),
        AppIcon::Ember => include_bytes!("../../../../icons/choice/macos/ember.png"),
        AppIcon::Rust => include_bytes!("../../../../icons/choice/macos/rust.png"),
    }
}

#[cfg(test)]
mod tests;
