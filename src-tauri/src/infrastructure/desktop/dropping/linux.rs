//! Hearing what is dropped on the window from GTK, beside the engine.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use gtk::prelude::{DragContextExtManual, WidgetExt};
use tauri::WebviewWindow;
use webkit2gtk::glib;

use super::{Dragged, DroppedOnWindow};

/// What programs call a list of files they hand to one another.
const FILES: &str = "text/uri-list";

/// Keeps what is dropped on the window, each time something is.
///
/// The engine asks the other program for what it drags, and hears every signal here after this
/// does. None is answered, so what the page is told of a drag is the engine's to say still.
pub fn listen(window: &WebviewWindow, dropped: DroppedOnWindow) -> tauri::Result<()> {
    window.with_webview(move |webview| {
        let view = webview.inner();
        let dragged = Rc::new(RefCell::new(Dragged::default()));

        let over = Rc::clone(&dragged);
        view.connect_drag_data_received(move |_, drag, _, _, given, _, _| {
            if given.target().name() == FILES {
                // A drag that began in this window is a link or a picture out of a message, and
                // the address of either is whatever its sender wrote, a file of this machine's
                // included.
                let from_here = drag.drag_get_source_widget().is_some();
                over.borrow_mut().over(if from_here {
                    Vec::new()
                } else {
                    given.uris().iter().filter_map(|one| place(one)).collect()
                });
            }
        });

        let left = Rc::clone(&dragged);
        view.connect_drag_leave(move |_, _, _| left.borrow_mut().left());

        view.connect_drag_drop(move |_, _, _, _, _| {
            dropped.keep(dragged.borrow_mut().dropped());
            false
        });
    })
}

/// Where a file lies, by the address a program gave of it. Nothing for an address that is no
/// file's: the engine asks the same of it before it tells the page that files are dragged.
fn place(address: &str) -> Option<PathBuf> {
    glib::filename_from_uri(address)
        .ok()
        .map(|(place, _)| place)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_found_by_its_address_in_any_alphabet_and_a_page_is_no_file() {
        assert_eq!(
            place("file:///tmp/%CE%96%CE%AE%CF%84%CE%B1%201%262%3D3%2B4%25.pdf"),
            Some(PathBuf::from("/tmp/Ζήτα 1&2=3+4%.pdf"))
        );
        assert_eq!(place("https://example.com/report.pdf"), None);
        assert_eq!(place("report.pdf"), None);
    }
}
