//! Printing on macOS: the system's sheet, brought down over the main window.
//!
//! WebKit draws the pages from the window that is never shown, and AppKit asks the person over the
//! one they are looking at. The calls that do it are ones Rust marks `unsafe`, and the function
//! below allows them and nothing else.

use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use objc2::rc::{Retained, Weak};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSPrintInfo, NSPrintOperation, NSWindow};
use objc2_foundation::NSString;
use objc2_web_kit::WKWebView;
use tauri::{AppHandle, Manager, WebviewWindow};

use super::close;
use crate::infrastructure::html::printing::MARGIN_IN_POINTS;

/// Whether an operation is alive: its sheet is down over the window, or its pages are still being
/// drawn. Read from any thread; the operation itself lives on the main one.
static UNDER_WAY: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// The operation under way, held weakly. AppKit holds it for as long as it runs, and lets go of
    /// it once its pages are drawn or its sheet is dismissed: that is the moment its window closes.
    static OPERATION: RefCell<Option<Weak<NSPrintOperation>>> = const { RefCell::new(None) };
}

/// How often the main thread is asked whether the operation is gone.
const ASKED_EVERY: Duration = Duration::from_millis(250);

/// Whether a print is under way.
pub fn under_way() -> bool {
    UNDER_WAY.load(Ordering::Acquire)
}

/// Brings the sheet down over the main window, for the page `window` holds, as a job called `job`.
pub fn print(window: WebviewWindow, job: &str) {
    let app = window.app_handle().clone();
    let label = window.label().to_owned();
    let job = job.to_owned();

    let asked = window.with_webview(move |webview| {
        let sheet_over = app
            .get_webview_window("main")
            .and_then(|main| main.ns_window().ok());
        let begun = MainThreadMarker::new()
            .zip(sheet_over)
            .and_then(|(main_thread, over)| begin(main_thread, webview.inner(), over, &job));

        let Some(operation) = begun else {
            close(&app, &label);
            return;
        };
        OPERATION.with(|slot| *slot.borrow_mut() = Some(Weak::from_retained(&operation)));
        UNDER_WAY.store(true, Ordering::Release);
        drop(operation);
        watch(app, label);
    });

    if asked.is_err() {
        close(window.app_handle(), window.label());
    }
}

/// Starts the operation: `webview` is the WKWebView of the window being printed from, and `over`
/// the main window's NSWindow, both as Tauri hands them over.
#[allow(unsafe_code)]
fn begin(
    _main_thread: MainThreadMarker,
    webview: *mut c_void,
    over: *mut c_void,
    job: &str,
) -> Option<Retained<NSPrintOperation>> {
    // SAFETY: each is a window of this application Tauri holds open, and the pointer it hands over
    // for it: the WKWebView of the one being printed from, the NSWindow of the main one. Both are
    // used here only, on the main thread, which the marker proves, where AppKit and WebKit live.
    let (webview, over) = unsafe {
        (
            webview.cast::<WKWebView>().as_ref()?,
            over.cast::<NSWindow>().as_ref()?,
        )
    };

    // SAFETY: the shared print information, on the main thread, for a web view that has loaded.
    let operation = unsafe { webview.printOperationWithPrintInfo(&settings()) };
    operation.setJobTitle(Some(&NSString::from_str(job)));
    operation.setShowsPrintPanel(true);
    operation.setShowsProgressPanel(true);
    // Drawn on a thread of its own. Drawn on the main thread, WebKit's pages never end: measured, it
    // wrote a file of hundreds of megabytes and was still drawing.
    operation.setCanSpawnSeparateThread(true);

    // SAFETY: a window this application holds open, no delegate, and so no selector and nothing in
    // the context it would be handed.
    unsafe {
        operation.runOperationModalForWindow_delegate_didRunSelector_contextInfo(
            over,
            None,
            None,
            std::ptr::null_mut(),
        );
    }

    Some(operation)
}

/// Asks the main thread, every `ASKED_EVERY`, whether the operation is gone, until it is.
/// The settings a page is printed with: the system's own for a new print, with every margin the
/// page's.
///
/// WebKit places the pages of the dialog's preview by the top and bottom margins of the settings it
/// is handed and the pages it prints by the page's own `@page` rule, so the two are the same number.
/// Settings of their own for every print rather than the application's shared ones: WebKit keeps the
/// margins it is first handed in the settings themselves and goes back to them on every pass, so a
/// print starts from settings nothing has written into.
fn settings() -> Retained<NSPrintInfo> {
    let settings = NSPrintInfo::new();
    settings.setTopMargin(MARGIN_IN_POINTS);
    settings.setBottomMargin(MARGIN_IN_POINTS);
    settings.setLeftMargin(MARGIN_IN_POINTS);
    settings.setRightMargin(MARGIN_IN_POINTS);

    settings
}

fn watch(app: AppHandle, label: String) {
    std::thread::spawn(move || loop {
        std::thread::sleep(ASKED_EVERY);

        let (told, heard) = std::sync::mpsc::channel();
        let asking = app.clone();
        let window = label.clone();
        if app
            .run_on_main_thread(move || {
                let _ = told.send(finished(&asking, &window));
            })
            .is_err()
        {
            return;
        }
        if heard.recv().unwrap_or(true) {
            return;
        }
    });
}

/// Whether the operation is gone. Once it is, its window is closed, and its page with it.
fn finished(app: &AppHandle, label: &str) -> bool {
    let gone = OPERATION.with(|slot| {
        slot.borrow()
            .as_ref()
            .is_none_or(|operation| operation.load().is_none())
    });

    if gone {
        OPERATION.with(|slot| slot.borrow_mut().take());
        UNDER_WAY.store(false, Ordering::Release);
        close(app, label);
    }

    gone
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_print_is_handed_settings_of_its_own_with_the_page_s_margins() {
        let shared = NSPrintInfo::sharedPrintInfo();
        let settings = settings();

        assert_eq!(settings.topMargin(), MARGIN_IN_POINTS);
        assert_eq!(settings.bottomMargin(), MARGIN_IN_POINTS);
        assert_eq!(settings.leftMargin(), MARGIN_IN_POINTS);
        assert_eq!(settings.rightMargin(), MARGIN_IN_POINTS);
        // Neither the application's shared settings nor the last print's: WebKit writes into the
        // settings it is handed.
        assert!(!std::ptr::eq(
            Retained::as_ptr(&settings),
            Retained::as_ptr(&shared)
        ));
        assert!(!std::ptr::eq(
            Retained::as_ptr(&settings),
            Retained::as_ptr(&super::settings())
        ));
    }
}
