//! macOS: Launch Services, asked through the workspace.

use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2::AllocAnyThread;
use objc2_app_kit::{NSImage, NSWorkspace};
use objc2_foundation::{NSBundle, NSError, NSFileManager, NSString, NSURL};

use crate::ports::mail_links::{
    HandlerIcon, MadeDefault, MailLinks, MailLinksError, MailLinksHandler,
};

/// The narrowest drawing of an icon taken, in pixels: the settings show it at half that, and most
/// Macs draw two pixels to a point.
const NARROWEST_ICON: isize = 64;
/// The most an icon may weigh as the window is handed it. One drawing of an application's icon
/// is a few tens of kilobytes; anything near this is not one.
const HEAVIEST_ICON: usize = 1024 * 1024;
/// How long the system is given to record the choice. It may ask the person first.
const LONGEST_WAIT: Duration = Duration::from_secs(60);

/// The workspace's answer, asked again every time: the choice is the person's, and any
/// application's settings can change it while this one runs.
pub struct SystemMailLinks;

impl MailLinks for SystemMailLinks {
    fn handler(&self) -> Result<MailLinksHandler, MailLinksError> {
        let probe =
            NSURL::URLWithString(&NSString::from_str("mailto:")).ok_or(MailLinksError::Unknown)?;
        let workspace = NSWorkspace::sharedWorkspace();
        let Some(application) = workspace.URLForApplicationToOpenURL(&probe) else {
            return Ok(MailLinksHandler::Nobody);
        };

        // Told apart by the bundle's identifier rather than by where it lies: a second copy of
        // this application, in Downloads, is still this application.
        let ours = NSBundle::mainBundle()
            .bundleIdentifier()
            .map(|id| id.to_string());
        let theirs = NSBundle::bundleWithURL(&application)
            .and_then(|bundle| bundle.bundleIdentifier())
            .map(|id| id.to_string());
        if ours.is_some() && ours == theirs {
            return Ok(MailLinksHandler::Here);
        }

        let path = application.path();
        Ok(MailLinksHandler::Elsewhere {
            // The name Finder shows, in the language the person reads Finder in.
            name: path.as_deref().map(|path| {
                NSFileManager::defaultManager()
                    .displayNameAtPath(path)
                    .to_string()
            }),
            icon: path.as_deref().and_then(|path| icon_of(&workspace, path)),
        })
    }

    fn make_default(&self) -> Result<MadeDefault, MailLinksError> {
        let (answer, answered) = mpsc::channel();
        let recorded = RcBlock::new(move |error: *mut NSError| {
            let _ = answer.send(error.is_null());
        });

        NSWorkspace::sharedWorkspace()
            .setDefaultApplicationAtURL_toOpenURLsWithScheme_completionHandler(
                &NSBundle::mainBundle().bundleURL(),
                &NSString::from_str("mailto"),
                Some(&*recorded),
            );

        match answered.recv_timeout(LONGEST_WAIT) {
            Ok(true) => Ok(MadeDefault::Done),
            _ => Err(MailLinksError::Refused),
        }
    }
}

/// An application's icon, drawn once at the narrowest size that is still sharp in the settings.
///
/// An icon holds a drawing for every size from 16 pixels to 1024, and written out whole it weighs
/// megabytes. One drawing, the narrowest at least as wide as [`NARROWEST_ICON`]—or the widest when
/// none is—is put in an image of its own and written out alone. TIFF, because it is what an image
/// writes itself as without being told how; the engine the window runs on reads it.
fn icon_of(workspace: &NSWorkspace, path: &NSString) -> Option<HandlerIcon> {
    let drawings = workspace.iconForFile(path).representations().to_vec();
    let chosen = drawings
        .iter()
        .filter(|drawing| drawing.pixelsWide() >= NARROWEST_ICON)
        .min_by_key(|drawing| drawing.pixelsWide())
        .or_else(|| drawings.iter().max_by_key(|drawing| drawing.pixelsWide()))?;

    let alone = NSImage::initWithSize(NSImage::alloc(), chosen.size());
    alone.addRepresentation(chosen);
    let bytes = alone.TIFFRepresentation()?.to_vec();

    (!bytes.is_empty() && bytes.len() <= HEAVIEST_ICON).then_some(HandlerIcon {
        media_type: "image/tiff",
        bytes,
    })
}
