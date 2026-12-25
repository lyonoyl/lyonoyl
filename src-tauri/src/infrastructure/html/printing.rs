//! The page a message is printed as: the lines the reader shows above it, then its body, on white
//! paper.
//!
//! Printed as the whole page of a webview of its own, because a frame prints only the part of it
//! that shows on screen, and nothing in the frame may be asked to print itself: it runs no script.
//! The body is the one the frame was given, made safe once when the message was opened; the page is
//! served under the same policy, so it reaches nothing and runs nothing.
//!
//! **The message cannot touch the heading.** A message keeps its own stylesheet, and that stylesheet
//! could hide the lines above it, cover them, write others in their place, or move the message over
//! them. Everything that draws the heading is said once, `!important`, in a cascade layer declared
//! first on the page under a name drawn at random for this page alone. An important declaration in
//! the first layer outweighs every other one a page can make: one in no layer, and one in any layer
//! declared after it, whatever its selector. The one way past it is to write into that layer, and
//! for that the message would have to know its name. The page itself is locked the same way, so
//! that the message can move neither it nor the heading, and the message is drawn in a box that
//! clips whatever it holds, so nothing in it reaches above its own top.

use std::collections::HashSet;

use crate::infrastructure::html::serving::{BodyBeingRead, LINKS, STYLE};
use crate::infrastructure::html::text::document::escape_into;
use crate::ports::printing::{Direction, Heading, PrintPages};

/// The margin on every side of a printed page, in points.
///
/// The page says it in its own `@page` rule, and macOS is handed the same number in the settings it
/// prints with: WebKit places the pages of the print dialog's preview by the top and bottom margins
/// of those settings, and the pages it prints by the page's own. Handed the system's, the preview
/// draws every page 54 points too high and cuts the subject off the top of the first.
pub const MARGIN_IN_POINTS: f64 = 36.0;

impl PrintPages for BodyBeingRead {
    fn hold(&self, body: &str, heading: &Heading, job: &str) -> Option<String> {
        let layer = format!("p{}", super::serving::random_name()?);

        self.hold_printed(body, |kept| page(kept, heading, job, &layer))
    }

    fn let_go(&self, page: &str) {
        self.forget(page);
    }
}

/// The page a body is printed as, headed by `heading` and called `job`, its own rules said in the
/// layer named `layer`.
pub fn page(body: &str, heading: &Heading, job: &str, layer: &str) -> String {
    let mut page = String::with_capacity(body.len() + 8 * 1024);

    page.push_str(
        "<!doctype html>\n<html><head><meta charset=\"utf-8\">\
         <meta name=\"referrer\" content=\"no-referrer\"><title>",
    );
    escape_into(&mut page, job);
    page.push_str("</title><style>@layer ");
    page.push_str(layer);
    page.push_str(";@layer ");
    page.push_str(layer);
    page.push('{');
    page.push_str(LOCKED);
    page.push('}');
    page.push_str(STYLE);
    page.push_str("</style></head><body>");

    page.push_str("<div class=\"lyonoyl-heading\" dir=\"");
    page.push_str(match heading.direction {
        Direction::LeftToRight => "ltr",
        Direction::RightToLeft => "rtl",
    });
    page.push_str("\" lang=\"");
    // A tag the use case checked: letters, digits and hyphens.
    escape_into(&mut page, &heading.language);
    page.push_str("\"><div class=\"lyonoyl-title\" dir=\"auto\">");
    escape_into(&mut page, &heading.title);
    page.push_str("</div>");
    for row in &heading.rows {
        page.push_str("<div class=\"lyonoyl-row\"><span class=\"lyonoyl-label\">");
        escape_into(&mut page, &row.label);
        page.push_str("</span><span class=\"lyonoyl-value\" dir=\"auto\">");
        escape_into(&mut page, &row.value);
        page.push_str("</span></div>");
    }
    page.push_str("</div>");

    page.push_str("<div class=\"lyonoyl-message\">");
    page.push_str(body);
    page.push_str("</div>");

    // Last, and outside every layer: of the engines measured, the one that prints from macOS reads
    // the margins of a page from the last rule that names them, and pays no attention to a layer
    // there. A message saying `margin:0` would otherwise print to the edge of the paper.
    page.push_str(&format!(
        "<style>@page{{margin:{MARGIN_IN_POINTS}pt!important}}</style></body></html>"
    ));

    page
}

/// A body without the addresses of the links it offers, where they are the names this store gave
/// them.
///
/// A printed page is not followed, and an address left in it would be a name of this store written
/// into a file somebody keeps, pointing at nothing. The link's words stay where they were. Only the
/// form the sanitizer writes is taken out, and only for a name this render minted, so text in the
/// message that merely looks like one is left as it was written.
pub fn without_links(body: &str, names: &HashSet<&str>) -> String {
    let opens = format!(" href=\"/{LINKS}/");
    let mut kept = String::with_capacity(body.len());
    let mut rest = body;

    while let Some(at) = rest.find(&opens) {
        let after = &rest[at + opens.len()..];
        match after.find('"') {
            Some(end) if names.contains(&after[..end]) => {
                kept.push_str(&rest[..at]);
                rest = &after[end + 1..];
            }
            _ => {
                kept.push_str(&rest[..at + opens.len()]);
                rest = after;
            }
        }
    }
    kept.push_str(rest);

    kept
}

/// A body whose pictures are each decoded before the page around them is drawn, where they are the
/// ones this store holds for it.
///
/// A page that is never shown has every picture off screen, and WebKit decodes a large picture off
/// screen while it goes on drawing the page without it, so the print dialog's preview can show a
/// message without a picture the pages it prints hold. `decoding="sync"` has the engine decode a
/// picture before drawing past it, whatever it draws for. Written after the form
/// the sanitizer writes a picture's address in, which keeps no `decoding` of a message's own, and
/// only for a name this render minted, so text in the message that merely looks like one is left as
/// it was written.
pub fn pictures_decoded_at_once(body: &str, names: &HashSet<&str>) -> String {
    let opens = " src=\"/";
    let mut kept = String::with_capacity(body.len());
    let mut rest = body;

    while let Some(at) = rest.find(opens) {
        let after = &rest[at + opens.len()..];
        match after.find('"') {
            Some(end) if names.contains(&after[..end]) => {
                kept.push_str(&rest[..at + opens.len() + end + 1]);
                kept.push_str(" decoding=\"sync\"");
                rest = &after[end + 1..];
            }
            _ => {
                kept.push_str(&rest[..at + opens.len()]);
                rest = after;
            }
        }
    }
    kept.push_str(rest);

    kept
}

/// What the message does not get to change, said in the first layer.
///
/// `all` takes back everything but the direction of the text, which is locked by itself, and the
/// properties an engine leaves out of `all` are named one by one: the zoom, and the ones that paint
/// the letters rather than lay them out. The labels run the way the window's language does; the
/// subject and each line the way their own letters do, as the reader draws them, which `:dir()`
/// reads. Those two rules come last: an engine that does not know `:dir()` drops them and nothing
/// else, and draws those lines the way their attribute says, without the lock.
///
/// The first rule has every engine print the colors the reader draws. Each leaves backgrounds off
/// a printed page unless told, so a message's swatches, panels, and buttons go, and light text
/// written on them stands on white.
const LOCKED: &str = "\
*,*::before,*::after{-webkit-print-color-adjust:exact!important;print-color-adjust:exact!important}\
html,body{display:block!important;position:static!important;inset:auto!important;\
float:none!important;margin:0!important;padding:0!important;border:0!important;\
transform:none!important;translate:none!important;rotate:none!important;scale:none!important;\
opacity:1!important;visibility:visible!important;filter:none!important;\
backdrop-filter:none!important;mix-blend-mode:normal!important;clip-path:none!important;\
mask:none!important;zoom:1!important;writing-mode:horizontal-tb!important;contain:none!important;\
content-visibility:visible!important;overflow:visible!important;columns:auto!important;\
width:auto!important;min-width:0!important;max-width:none!important;height:auto!important;\
min-height:0!important;max-height:none!important}\
html::before,html::after,body::before,body::after{content:none!important;display:none!important}\
.lyonoyl-heading{all:initial!important}\
.lyonoyl-heading *{all:unset!important}\
.lyonoyl-heading,.lyonoyl-heading *{zoom:1!important;unicode-bidi:isolate!important;\
-webkit-text-fill-color:currentcolor!important;-webkit-text-stroke-width:0!important;\
-webkit-text-security:none!important}\
.lyonoyl-heading::before,.lyonoyl-heading::after,.lyonoyl-heading *::before,\
.lyonoyl-heading *::after{content:none!important;display:none!important}\
.lyonoyl-heading::first-line,.lyonoyl-heading *::first-line,.lyonoyl-heading::first-letter,\
.lyonoyl-heading *::first-letter{color:inherit!important;font:inherit!important;\
letter-spacing:inherit!important;word-spacing:inherit!important;\
text-transform:inherit!important;text-decoration:inherit!important;\
text-shadow:inherit!important;background:transparent!important;\
line-height:inherit!important;float:none!important;margin:0!important;padding:0!important;\
vertical-align:baseline!important}\
.lyonoyl-heading{display:block!important;position:relative!important;z-index:1!important;\
margin:0 0 16px!important;padding:0 0 12px!important;border-bottom:1px solid #999!important;\
background:#fff!important;color:#111!important;\
font:13px/1.5 system-ui,-apple-system,\"Segoe UI\",Roboto,sans-serif!important;\
text-align:start!important;overflow-wrap:anywhere!important}\
.lyonoyl-heading[dir=ltr],.lyonoyl-heading[dir=ltr] .lyonoyl-row,\
.lyonoyl-heading[dir=ltr] .lyonoyl-label{direction:ltr!important}\
.lyonoyl-heading[dir=rtl],.lyonoyl-heading[dir=rtl] .lyonoyl-row,\
.lyonoyl-heading[dir=rtl] .lyonoyl-label{direction:rtl!important}\
.lyonoyl-title{display:block!important;margin:0 0 8px!important;font-size:18px!important;\
font-weight:600!important;line-height:1.3!important}\
.lyonoyl-row{display:block!important;margin:0 0 2px!important}\
.lyonoyl-label{display:inline-block!important;min-width:4.5em!important;\
margin-inline-end:8px!important;color:#555!important;font-weight:600!important}\
.lyonoyl-value{display:inline!important}\
.lyonoyl-message{display:block!important;position:relative!important;inset:auto!important;\
margin:0!important;float:none!important;transform:none!important;translate:none!important;\
rotate:none!important;scale:none!important;opacity:1!important;visibility:visible!important;\
filter:none!important;mix-blend-mode:normal!important;clip-path:none!important;\
mask:none!important;zoom:1!important;writing-mode:horizontal-tb!important;\
contain:paint!important;isolation:isolate!important;z-index:0!important;\
content-visibility:visible!important}\
.lyonoyl-title:dir(ltr),.lyonoyl-value:dir(ltr){direction:ltr!important}\
.lyonoyl-title:dir(rtl),.lyonoyl-value:dir(rtl){direction:rtl!important}";

#[cfg(test)]
#[path = "printing_tests.rs"]
mod tests;
