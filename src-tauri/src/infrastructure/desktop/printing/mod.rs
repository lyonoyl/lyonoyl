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
//! is closed. Windows says nothing, so its window is asked whether the dialog is still up, and
//! stands until the next print, or the main window closing, closes it.
//!
//! One message is printed at a time, and the one under way is left to finish: another print would
//! take its window from under its dialog, or from under the pages being drawn.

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
#[cfg(any(not(target_os = "macos"), test))]
mod turn;
#[cfg(any(windows, test))]
mod watched;
#[cfg(windows)]
mod windows;

/// Whose turn it is to print. macOS asks the operation itself instead.
#[cfg(not(target_os = "macos"))]
static TURN: turn::Turn = turn::Turn::free();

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
    fn print(&self, body: &str, page: &str, job: &str) -> Result<(), PrintError> {
        let url = tauri::Url::parse(&serving::url_for(page)).map_err(|_| PrintError::NotStarted)?;
        let label = format!("{PRINTED_FROM}{}", NEXT.fetch_add(1, Ordering::Relaxed));

        #[cfg(target_os = "macos")]
        {
            let _ = body;
            if macos::under_way() {
                return Err(PrintError::Busy);
            }
        }
        #[cfg(not(target_os = "macos"))]
        match TURN.take(&label, body) {
            Ok(()) => {}
            // Its dialog is on its way or up, and nothing is printed from this page.
            Err(turn::OutOfTurn::AskedAlready) => {
                self.bodies.forget(page);
                return Ok(());
            }
            Err(turn::OutOfTurn::Another) => return Err(PrintError::Busy),
        }
        put_away(&self.app);

        self.open(page, job, url, &label)
            .inspect_err(|_| close(&self.app, &label))
            .map_err(|_| PrintError::NotStarted)
    }
}

impl SystemPrinter {
    /// Opens the window called `label` over the page held under `page`, which `url` fetches, and has
    /// the system asked for its dialog once the page has arrived.
    fn open(&self, page: &str, job: &str, url: tauri::Url, label: &str) -> tauri::Result<()> {
        let started = Arc::new(AtomicBool::new(false));

        let only = url.clone();
        let starting = Arc::clone(&started);
        let named = job.to_owned();
        let builder = WebviewWindowBuilder::new(&self.app, label, WebviewUrl::CustomProtocol(url))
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
        let main = self.app.get_webview_window("main");
        // It belongs to the main window, so the dialog that belongs to it stays over the one the
        // person is looking at. Belonging to nothing, it lets a press on the main window leave the
        // dialog behind it, where nobody finds it.
        #[cfg(windows)]
        let builder = match &main {
            Some(main) => builder.owner(main)?,
            None => builder,
        };
        // Where the main window is, so that a dialog the system centers on the window it belongs to
        // comes up over the one the person is looking at.
        let builder = match main.map(|main| {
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
        let window = builder.build()?;

        // The page goes with its window, whatever closes it, and so does its turn.
        let bodies = self.bodies.clone();
        let printed = page.to_owned();
        #[cfg(not(target_os = "macos"))]
        let printed_from = label.to_owned();
        window.on_window_event(move |event| {
            if matches!(event, WindowEvent::Destroyed) {
                bodies.forget(&printed);
                #[cfg(not(target_os = "macos"))]
                TURN.over(&printed_from);
            }
        });

        let app = self.app.clone();
        let label = label.to_owned();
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

    for label in app.webview_windows().into_keys() {
        if label.starts_with(PRINTED_FROM) {
            close(app, &label);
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

/// Closes the window a page is printed from, by its name, if it is still there, and ends its turn.
fn close(app: &AppHandle, label: &str) {
    #[cfg(not(target_os = "macos"))]
    TURN.over(label);
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.destroy();
    }
}
