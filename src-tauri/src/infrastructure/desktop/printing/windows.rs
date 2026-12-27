//! Printing on Windows: the system's dialog, which WebView2 opens for the page it holds.
//!
//! WebView2 says nothing once the dialog is closed or the job is sent, so the window is asked
//! whether its dialog is still up, and stays until the next print, or the main window closing,
//! closes it. The calls that open the dialog are ones Rust marks `unsafe`, and the function below
//! allows them and nothing else.

use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager, WebviewWindow};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2Controller, ICoreWebView2_16, COREWEBVIEW2_PRINT_DIALOG_KIND_SYSTEM,
};
use windows_core::Interface;

use super::watched::{Dialog, Watched};
use super::{close, TURN};

/// How often the window is asked whether its dialog is up: sooner than a person can close one that
/// has only now opened.
const ASKED_EVERY: Duration = Duration::from_millis(100);

/// Opens the system's dialog for the page `window` holds.
pub fn print(window: WebviewWindow) {
    let app = window.app_handle().clone();
    let label = window.label().to_owned();

    let asked = window.with_webview(move |webview| {
        if show(&webview.controller()).is_err() {
            close(&app, &label);
        } else {
            watch(app, label);
        }
    });

    if asked.is_err() {
        close(window.app_handle(), window.label());
    }
}

/// The system's dialog, rather than the browser's own preview, which would be drawn inside a window
/// nobody sees.
#[allow(unsafe_code)]
fn show(controller: &ICoreWebView2Controller) -> windows_core::Result<()> {
    // SAFETY: calls on the controller WebView2 made for this window, on the thread it was made on,
    // which is where Tauri hands it over.
    let webview = unsafe { controller.CoreWebView2() }?.cast::<ICoreWebView2_16>()?;
    // SAFETY: the same web view, on the same thread, which has loaded the page it prints.
    unsafe { webview.ShowPrintUI(COREWEBVIEW2_PRINT_DIALOG_KIND_SYSTEM) }
}

/// Ends the turn of the print from `label` once its dialog is gone. The window stays: its pages are
/// drawn from it after that.
fn watch(app: AppHandle, label: String) {
    std::thread::spawn(move || {
        let mut watched = Watched::since(Instant::now());

        loop {
            std::thread::sleep(ASKED_EVERY);

            // A window that is gone has ended its turn itself.
            let Some(Ok(enabled)) = app
                .get_webview_window(&label)
                .map(|window| window.is_enabled())
            else {
                return;
            };
            if watched.told(!enabled, Instant::now()) == Dialog::Gone {
                TURN.over(&label);
                return;
            }
        }
    });
}
