//! Printing on Linux: GTK's dialog, over the main window.
//!
//! WebKitGTK says when a job is finished, or failed, and the dialog says when it was closed without
//! printing: either way the window is closed, and its page with it.

use std::cell::RefCell;

use tauri::{Manager, WebviewWindow};
use webkit2gtk::{PrintOperation, PrintOperationExt, PrintOperationResponse};

use super::close;

thread_local! {
    /// The job being printed, held until it is finished: the dialog returns once it is sent, and the
    /// job is drawn after that.
    static PRINTING: RefCell<Option<PrintOperation>> = const { RefCell::new(None) };
}

/// Opens GTK's dialog over the main window, for the page `window` holds.
pub fn print(window: WebviewWindow) {
    let app = window.app_handle().clone();
    let label = window.label().to_owned();

    let asked = window.with_webview(move |webview| {
        let over = app
            .get_webview_window("main")
            .and_then(|main| main.gtk_window().ok());
        let operation = PrintOperation::new(&webview.inner());

        let (finished_app, finished_label) = (app.clone(), label.clone());
        operation.connect_finished(move |_| {
            PRINTING.with(|slot| slot.borrow_mut().take());
            close(&finished_app, &finished_label);
        });
        let (failed_app, failed_label) = (app.clone(), label.clone());
        operation.connect_failed(move |_, _| {
            PRINTING.with(|slot| slot.borrow_mut().take());
            close(&failed_app, &failed_label);
        });

        // Returns once the dialog is closed: with the job on its way, or with nothing to print.
        if operation.run_dialog(over.as_ref()) == PrintOperationResponse::Print {
            PRINTING.with(|slot| *slot.borrow_mut() = Some(operation));
        } else {
            close(&app, &label);
        }
    });

    if asked.is_err() {
        close(window.app_handle(), window.label());
    }
}
