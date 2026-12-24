//! The system's own dialog for printing, over a page held for it.
//!
//! A page is printed from a window of its own that is never shown and runs no JavaScript: what the
//! person sees is the system's dialog, and on macOS the sheet the system brings down over the main
//! window, as every Mac application's comes down. That window is given the page and nothing else.
//! Every other address is refused it, and it holds no capability, so nothing in it can ask this
//! application for anything. Once the system is done with it, it is closed, and its page goes with
//! it.
//!
//! When a system is done is said differently on each, so each has a file of its own: macOS lets go
//! of the operation once its pages are drawn, and Linux tells when the job is finished or the dialog
//! is closed. Windows says nothing, so its window stands until the next print, or the main window
//! closing, closes it.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

use crate::infrastructure::html::serving::{self, BodyBeingRead};
use crate::ports::printing::{PrintError, Printer};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

/// What every window a page is printed from is called, with a number of its own after it: a window
/// closing frees its name only once it is gone, and the next print may come before that.
const PRINTED_FROM: &str = "print-";

/// The number the next of those windows is given.
static NEXT: AtomicU64 = AtomicU64::new(1);

/// How long a page has to arrive before its print is given up. It is served from memory, so a page
/// that has not arrived by then never will, and its window would stand for nothing.
const ARRIVES_WITHIN: Duration = Duration::from_secs(30);

pub struct SystemPrinter {
    app: AppHandle,
    bodies: BodyBeingRead,
}

impl SystemPrinter {
    pub fn new(app: AppHandle, bodies: BodyBeingRead) -> Self {
        Self { app, bodies }
    }
}

impl Printer for SystemPrinter {
    fn print(&self, page: &str, job: &str) -> Result<(), PrintError> {
        // One at a time. On macOS, the one under way has its sheet over the window, or is drawing
        // its pages on a thread of its own from the window being closed here: it is left to finish.
        // Elsewhere a new print takes the place of the one before.
        #[cfg(target_os = "macos")]
        if macos::under_way() {
            return Err(PrintError::Busy);
        }
        put_away(&self.app);

        let url = tauri::Url::parse(&serving::url_for(page)).map_err(|_| PrintError::NotStarted)?;
        let label = format!("{PRINTED_FROM}{}", NEXT.fetch_add(1, Ordering::Relaxed));
        let started = Arc::new(AtomicBool::new(false));

        let only = url.clone();
        let starting = Arc::clone(&started);
        let named = job.to_owned();
        let builder = WebviewWindowBuilder::new(&self.app, &label, WebviewUrl::CustomProtocol(url))
            .title(job)
            .visible(false)
            .focused(false)
            .skip_taskbar(true)
            .disable_javascript()
            // The page and nothing else. It offers no link, and nothing in it runs to go anywhere.
            .on_navigation(move |asked| *asked == only)
            .on_page_load(move |window, loaded| {
                if loaded.event() == PageLoadEvent::Finished
                    && !starting.swap(true, Ordering::AcqRel)
                {
                    start(window, &named);
                }
            });
        // Where the main window is, so that a dialog the system centers on the window it belongs to
        // comes up over the one the person is looking at.
        let builder = match self.app.get_webview_window("main").map(|main| {
            (
                main.outer_position()
                    .map(|at| at.to_logical::<f64>(main.scale_factor().unwrap_or(1.0))),
                main.inner_size()
                    .map(|size| size.to_logical::<f64>(main.scale_factor().unwrap_or(1.0))),
            )
        }) {
            Some((Ok(at), Ok(size))) => builder
                .position(at.x, at.y)
                .inner_size(size.width, size.height),
            _ => builder,
        };
        let window = builder.build().map_err(|_| PrintError::NotStarted)?;

        // The page goes with its window, whatever closes it.
        let bodies = self.bodies.clone();
        let printed = page.to_owned();
        window.on_window_event(move |event| {
            if matches!(event, WindowEvent::Destroyed) {
                bodies.forget(&printed);
            }
        });

        let app = self.app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(ARRIVES_WITHIN);
            if !started.load(Ordering::Acquire) {
                close(&app, &label);
            }
        });

        Ok(())
    }
}

/// Closes every window a page is printed from, which lets go of its page: before the next print,
/// and as the main window closes. One left standing would keep the application running after its
/// last window has gone, with nothing on the screen to quit it from.
///
/// But for one macOS is still drawing pages from, which is left to finish and closes itself.
pub fn put_away(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    if macos::under_way() {
        return;
    }

    for (label, window) in app.webview_windows() {
        if label.starts_with(PRINTED_FROM) {
            let _ = window.destroy();
        }
    }
}

/// Opens the system's dialog over the page `window` holds, which has arrived.
fn start(window: WebviewWindow, job: &str) {
    #[cfg(target_os = "macos")]
    macos::print(window, job);
    #[cfg(windows)]
    {
        let _ = job;
        windows::print(window);
    }
    #[cfg(target_os = "linux")]
    {
        let _ = job;
        linux::print(window);
    }
}

/// Closes the window a page is printed from, by its name, if it is still there.
fn close(app: &AppHandle, label: &str) {
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.destroy();
    }
}
