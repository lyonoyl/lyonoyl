//! The pictures of a message, whatever names them: an element, a style, or the message itself.

use super::*;
use crate::infrastructure::html::styles::stylesheets;
use crate::infrastructure::html::styles::styling;

#[test]
fn a_picture_that_travelled_inside_the_message_is_shown() {
    // Nothing is fetched to show it: the bytes arrived in the message, and they are served
    // from beside the body under a name that means nothing outside this moment.
    let rendered = body_of(&named("inline-image.eml"), Viewing::plainly());

    assert_eq!(rendered.parts.len(), 1, "the picture was not kept");
    assert_eq!(rendered.parts[0].content_type, "image/png");
    assert!(rendered.parts[0].bytes.starts_with(b"\x89PNG"));
    assert!(
        rendered
            .html
            .contains(&format!("src=\"/{}\"", rendered.parts[0].name)),
        "the body does not refer to the picture:\n{}",
        rendered.html
    );
    assert_eq!(rendered.remote_blocked, 0, "nothing was blocked here");
    nothing_that_runs(&rendered.html, "inline-image");
}

#[test]
fn a_picture_the_message_does_not_carry_is_counted_rather_than_shown() {
    // A `cid:` naming a part that is not there is a picture that cannot be shown, and it is
    // counted with the ones that live somewhere else.
    let raw = html_message(&["<p><img src=\"cid:missing@example.com\" alt=\"gone\"></p>"]);

    let rendered = body_of(&raw, Viewing::plainly());

    assert!(rendered.parts.is_empty());
    assert_eq!(rendered.remote_blocked, 1);
    nothing_that_runs(&rendered.html, "missing cid");
}

#[test]
fn a_drawing_is_shown_and_can_still_do_nothing() {
    // An SVG is a document that can carry script, and this build refused it for that. It is shown
    // now, and what makes that safe is that it can only ever be reached as an image: the sanitizer
    // keeps `src` on `img` and drops every element that could point at one as a document. In an
    // `<img>` an engine renders it in a mode where no script runs and no external reference is
    // followed -- and the part is served under a policy that permits nothing besides.
    let raw = message(
        &[
            "From: someone@example.com",
            "Subject: A drawing",
            "MIME-Version: 1.0",
            "Content-Type: multipart/related; boundary=\"rel\"",
        ],
        &[
            "--rel",
            "Content-Type: text/html; charset=utf-8",
            "",
            "<p><img src=\"cid:drawing@example.com\" alt=\"a drawing\"></p>",
            "",
            "--rel",
            "Content-Type: image/svg+xml",
            "Content-ID: <drawing@example.com>",
            "",
            "<svg xmlns=\"http://www.w3.org/2000/svg\"><script>alert(1)</script></svg>",
            "--rel--",
        ],
    );

    let rendered = body_of(&raw, Viewing::plainly());

    assert_eq!(rendered.parts.len(), 1, "the drawing is not shown");
    assert_eq!(rendered.parts[0].content_type, "image/svg+xml");
    assert_eq!(rendered.remote_not_shown, 0);
    assert_eq!(rendered.remote_blocked, 0);

    // Reachable as an image and in no other way: the script it carries is inert in that mode, and
    // there is no element left in the body that could ask for it as a document instead.
    assert!(
        rendered.html.contains("<img"),
        "the body does not point at it as an image"
    );
    for way_in in ["<object", "<embed", "<iframe", "<svg", "<use"] {
        assert!(
            !rendered.html.contains(way_in),
            "{way_in} survived, and it can ask for a picture as a document"
        );
    }
    nothing_that_runs(&rendered.html, "svg part");
}

#[test]
fn a_picture_the_body_never_mentions_is_not_held() {
    // A part can be a picture, carry an identifier, and still be something the body never
    // points at. Holding it for the length of a read is a mailbox of pictures nobody asked for.
    let raw = message(
            &[
                "From: someone@example.com",
                "Subject: One shown, one not",
                "MIME-Version: 1.0",
                "Content-Type: multipart/related; boundary=\"rel\"",
            ],
            &[
                "--rel",
                "Content-Type: text/html; charset=utf-8",
                "",
                "<p><img src=\"cid:shown@example.com\" alt=\"shown\"></p>",
                "",
                "--rel",
                "Content-Type: image/png",
                "Content-Transfer-Encoding: base64",
                "Content-ID: <shown@example.com>",
                "",
                "iVBORw0KGgoAAAANSUhEUgAAABAAAAAQCAIAAACQkWg2AAAAF0lEQVQoz2P8z8DwHwAEjCoGYBSMKgZgFAAA970K/2tqKx4AAAAASUVORK5CYII=",
                "--rel",
                "Content-Type: image/png",
                "Content-Transfer-Encoding: base64",
                "Content-ID: <never-mentioned@example.com>",
                "",
                "iVBORw0KGgoAAAANSUhEUgAAABAAAAAQCAIAAACQkWg2AAAAF0lEQVQoz2P8z8DwHwAEjCoGYBSMKgZgFAAA970K/2tqKx4AAAAASUVORK5CYII=",
                "--rel--",
            ],
        );

    let rendered = body_of(&raw, Viewing::plainly());

    assert_eq!(
        rendered.parts.len(),
        1,
        "a picture nobody points at was kept"
    );
    assert!(rendered
        .html
        .contains(&format!("src=\"/{}\"", rendered.parts[0].name)));
}

#[test]
fn a_message_that_wants_to_report_back_is_counted_and_stopped() {
    let rendered = body_of(&named("hostile-remote-content.eml"), Viewing::plainly());

    nothing_that_runs(&rendered.html, "remote-content");
    assert_eq!(
        (rendered.remote_blocked, rendered.remote_invisible),
        (1, 1),
        "the one that waits to be asked for, and the one nobody can see"
    );
    // The link is offered rather than removed: it leads to this application, which asks
    // before anything leaves the machine.
    assert_eq!(rendered.links.len(), 1);
    assert_eq!(
        rendered.links[0].url,
        "https://tracker.example.net/click?who=you"
    );
    assert!(rendered.html.contains("Read more"));
}

#[test]
fn a_picture_somewhere_else_is_named_rather_than_fetched_by_the_frame() {
    // What the reader asked for is still not fetched by the frame: the body gets a name on
    // this origin, and the bytes are put under it by the application.
    let raw = named("hostile-remote-content.eml");

    let shown = body_of(
        &raw,
        Viewing {
            form: BodyForm::Sent,
            pictures: Pictures::Shown,
        },
    );

    assert_eq!(shown.remote.len(), 1, "the picture is named");
    assert_eq!(
        (shown.remote_blocked, shown.remote_invisible),
        (0, 1),
        "nothing was blocked this time but the one nobody can see"
    );
    for pointed_at in &shown.remote {
        assert!(pointed_at.url.starts_with("http"), "{}", pointed_at.url);
        assert!(shown
            .html
            .contains(&format!("src=\"/{}\"", pointed_at.name)));
        assert!(
            !shown.html.contains(&pointed_at.url),
            "the address is in the body"
        );
    }
    nothing_that_runs(&shown.html, "pictures shown");
}

#[test]
fn nothing_is_named_when_the_reader_did_not_ask() {
    let raw = named("hostile-remote-content.eml");

    let blocked = body_of(&raw, Viewing::plainly());

    assert!(blocked.remote.is_empty());
    assert_eq!((blocked.remote_blocked, blocked.remote_invisible), (1, 1));
}

#[test]
fn a_picture_nobody_can_see_is_fetched_for_nobody() {
    // One of one pixel, one inside something hidden, and one drawn by the style of something hidden,
    // beside a picture there is something to see in. Asked for or not, the three are counted by
    // themselves, and nothing of them is left for the frame to ask for.
    let raw = html_message(&[
        "<p><img src=\"https://example.com/logo.png\" width=\"90\" height=\"30\"></p>",
        "<div style=\"display:none\"><img src=\"https://example.com/hidden.png\"></div>",
        "<p style=\"opacity:0;background:url(https://example.com/ground.png)\">x</p>",
        "<img src=\"https://example.com/open.gif?reader=0\" width=\"1\" height=\"1\">",
    ]);

    for (pictures, waiting, fetched) in [(Pictures::Blocked, 1, 0), (Pictures::Shown, 0, 1)] {
        let body = body_of(
            &raw,
            Viewing {
                form: BodyForm::Sent,
                pictures,
            },
        );

        assert_eq!(body.remote_invisible, 3, "{pictures:?}");
        assert_eq!(body.remote_blocked, waiting, "{pictures:?}");
        let addresses: Vec<&str> = body.remote.iter().map(|one| one.url.as_str()).collect();
        assert_eq!(addresses, vec!["https://example.com/logo.png"; fetched]);
        assert_eq!(
            serving::names_in(&body.html).len(),
            fetched,
            "the page points at a picture that never comes: {}",
            body.html
        );
    }
}

#[test]
fn a_picture_hidden_in_a_way_that_is_not_passed_on_is_one_to_see() {
    // The cleaning drops what would have hidden it, so the frame draws it: called invisible, it would
    // be an empty place no press fills.
    for hiding in [
        "visibility:hidden",
        "position:absolute;left:-9999px",
        "clip-path:inset(100%)",
        "transform:scale(0)",
    ] {
        let body = body_of(
            &html_message(&[&format!(
                "<img src=\"https://example.com/a.png\" style=\"{hiding}\">"
            )]),
            Viewing::plainly(),
        );

        assert_eq!(
            (body.remote_blocked, body.remote_invisible),
            (1, 0),
            "{hiding}"
        );
    }
}

#[test]
fn a_real_message_of_inline_drawings_says_what_is_true_about_them() {
    // The message this came from showed a person "10 pictures are not where the message says they
    // are" and a button to fetch them again. Every one of the ten was inside the message, of a
    // kind this build refused to draw -- so the button could never do anything, and the sentence
    // was about a fault that was not there. They are drawn now.
    let raw = named("inline-pictures-not-drawn-here.eml");

    let shown = body_of(
        &raw,
        Viewing {
            form: BodyForm::Sent,
            pictures: Pictures::Shown,
        },
    );

    assert_eq!(shown.parts.len(), 3, "the drawings are not shown");
    assert_eq!(shown.remote_not_shown, 0);
    assert_eq!(shown.remote_blocked, 0, "nothing here is somewhere else");
    assert!(
        shown.remote.is_empty(),
        "nothing to fetch: they are carried"
    );
}

#[test]
fn a_picture_written_into_the_body_is_served_from_the_body() {
    // Messages carry small pictures this way -- the stars of a rating, an icon in a signature.
    // The sanitizer dropped the whole element before anything could count it: no picture, no
    // notice, and nothing on screen to say why. It is the safest kind there is -- the bytes are
    // already in hand, nothing is fetched, and nobody learns the message was opened.
    let raw = html_message(&[
        "<p>Look</p>",
        "<img src=\"data:image/png;base64,iVBORw0KGgo=\" width=\"20\" height=\"20\">",
    ]);

    let shown = body_of(
        &raw,
        Viewing {
            form: BodyForm::Sent,
            pictures: Pictures::Blocked,
        },
    );

    assert_eq!(shown.parts.len(), 1, "the picture was thrown away");
    assert_eq!(shown.parts[0].content_type, "image/png");
    assert_eq!(shown.parts[0].bytes, b"\x89PNG\r\n\x1a\n");
    assert!(
        shown
            .html
            .contains(&format!("src=\"/{}\"", shown.parts[0].name)),
        "the body does not point at it: {}",
        shown.html
    );
    // Nothing was fetched and nothing is owed: this is not a picture somewhere else.
    assert_eq!(shown.remote_blocked, 0);
    assert_eq!(shown.remote_not_had, 0);
    assert!(shown.remote.is_empty());
}

#[test]
fn a_picture_written_into_the_body_is_served_as_what_it_is() {
    // The kind is decided by the allowlist, never by what the message wrote -- and anything that
    // is not a picture this build serves goes, taking its element with it.
    for written in [
        "data:text/html;base64,PHNjcmlwdD5hbGVydCgxKTwvc2NyaXB0Pg==",
        "data:application/octet-stream;base64,AAAA",
        "data:image/png;base64,",
        "data:image/png;base64,!!!!",
        "data:nonsense",
    ] {
        let raw = html_message(&[&format!("<img src=\"{written}\">")]);

        let shown = body_of(
            &raw,
            Viewing {
                form: BodyForm::Sent,
                pictures: Pictures::Shown,
            },
        );

        assert!(shown.parts.is_empty(), "{written} was served as a picture");
        nothing_that_runs(&shown.html, written);
    }
}

#[test]
fn a_picture_written_into_the_body_survives_the_folding_a_message_puts_in_it() {
    // Base64 in a message arrives wrapped. Read as it stands it is not the picture anybody wrote.
    let raw = html_message(&["<img src=\"data:image/png;base64,iVBO", "Rw0K", "Ggo=\">"]);

    let shown = body_of(
        &raw,
        Viewing {
            form: BodyForm::Sent,
            pictures: Pictures::Blocked,
        },
    );

    assert_eq!(shown.parts.len(), 1, "the folding was read as the picture");
    assert_eq!(shown.parts[0].bytes, b"\x89PNG\r\n\x1a\n");
}

/// Three real messages, kept because each carried a picture that did not appear on screen.
///
/// What they have in common is where the pictures are: five levels of table down, inside a link,
/// behind an Outlook conditional, inside a `<figure>`. What a message wraps a picture in is the
/// message's business, and none of it may decide whether the picture is on screen.
#[test]
fn the_pictures_of_a_real_message_survive_being_read() {
    // (fixture, pictures the message points at somewhere else, the ones among those that nobody can
    // see, pictures it carries in itself)
    for (name, elsewhere, invisible, carried) in [
        ("rating-stars-deep-in-tables", 7usize, 3, 0usize),
        ("signature-picture-inside-the-message", 0, 1, 1),
        ("newsletter-pictures-behind-conditionals", 4, 1, 0),
    ] {
        let raw = std::fs::read(format!("../tests/fixtures/eml/{name}.eml"))
            .expect("the corpus holds it");

        // Nobody asked for them: every one is counted, so the reader is told how many are not on
        // screen and offered the press that changes it.
        let refused = body_of(
            &raw,
            Viewing {
                form: BodyForm::Sent,
                pictures: Pictures::Blocked,
            },
        );
        assert_eq!(
            refused.remote_blocked as usize, elsewhere,
            "{name}: the reader is told nothing about {elsewhere} pictures"
        );
        assert_eq!(refused.remote_invisible, invisible, "{name}");
        assert!(
            refused.remote.is_empty(),
            "{name}: fetched without being asked"
        );
        assert_eq!(
            refused.parts.len(),
            carried,
            "{name}: what it carries is not held"
        );

        // Asked for: every one is listed to be fetched, under a name the body points at.
        let asked = body_of(
            &raw,
            Viewing {
                form: BodyForm::Sent,
                pictures: Pictures::Shown,
            },
        );
        assert_eq!(
            asked.remote.len(),
            elsewhere,
            "{name}: not all of them are fetched, or one nobody can see is"
        );
        assert_eq!(asked.remote_invisible, invisible, "{name}");
        assert_eq!(
            asked.remote_blocked, 0,
            "{name}: counted as refused after being asked for"
        );

        for pointed_at in &asked.remote {
            assert!(
                asked
                    .html
                    .contains(&format!("src=\"/{}\"", pointed_at.name)),
                "{name}: nothing in the body points at a picture it asked for"
            );
        }
        for part in &asked.parts {
            assert!(
                asked.html.contains(&format!("src=\"/{}\"", part.name)),
                "{name}: nothing in the body points at a picture it carries"
            );
        }

        // And the whole way to the frame: held, then served under the name the body wrote.
        let mut ready = asked;
        for pointed_at in &ready.remote.clone() {
            ready.parts.push(crate::ports::body::InlinePart {
                name: pointed_at.name.clone(),
                content_type: "image/png".to_owned(),
                bytes: b"\x89PNG\r\n\x1a\n".to_vec(),
            });
        }

        let held = serving::BodyBeingRead::default();
        let token = held.hold(&ready, None).expect("a name");
        let (page, _) = held.page(&token).expect("the page");

        assert_eq!(
            ready.parts.len(),
            elsewhere + carried,
            "{name}: not every picture reached the frame"
        );
        for part in &ready.parts {
            assert!(page.contains(&part.name), "{name}: the page lost a picture");
            assert!(
                held.part(&part.name).is_some(),
                "{name}: a picture the page points at is served with nothing"
            );
        }
    }
}

#[test]
fn a_style_naming_a_picture_the_message_carries_finds_it() {
    // A message names what it carries with `cid:`, and a background may name it the same way. The
    // `<img>` road has always found these; the style road looked for an address, found none, and
    // counted a picture that could never arrive — a logo the message was carrying all along, drawn
    // as an empty box with a sentence beside it saying nothing could be done.
    let raw = message(
        &[
            "From: someone@example.com",
            "Subject: A logo in a style",
            "MIME-Version: 1.0",
            "Content-Type: multipart/related; boundary=\"rel\"",
        ],
        &[
            "--rel",
            "Content-Type: text/html; charset=utf-8",
            "",
            "<style>p{background-image:url(cid:logo@example.com)}</style><p>T</p>",
            "",
            "--rel",
            "Content-Type: image/gif",
            "Content-ID: <logo@example.com>",
            "Content-Transfer-Encoding: base64",
            "",
            "R0lGODlhAQABAAAAACw=",
            "--rel--",
        ],
    );

    let rendered = body_of(&raw, Viewing::plainly());

    assert_eq!(
        rendered.parts.len(),
        1,
        "the picture it carries is not held"
    );
    assert_eq!(
        (rendered.remote_blocked, rendered.remote_not_shown),
        (0, 0),
        "a picture the message carried was counted as one that did not arrive"
    );
    assert!(
        rendered
            .html
            .contains(&format!("url(/{})", rendered.parts[0].name)),
        "the style does not point at what the message carries: {}",
        rendered.html
    );
}

#[test]
fn a_picture_named_in_a_way_this_build_cannot_read_is_fetched_by_nobody() {
    // The boundary, written down rather than left to be discovered. CSS names a picture in more
    // ways than this build reads: an escape spelling `url(` in another alphabet, a token that never
    // closes, `image-set` with a bare string. None of them is rewritten, and none of them is
    // guessed at either — a build that read an address one way and handed the engine another would
    // be counting one picture and serving a different one. The declaration goes whole instead, and
    // the frame never has the address.
    for spelled in [
        "p{background-image:\\75 rl(https://elsewhere.invalid/a.png)}",
        "p{background-image:url(https://elsewhere.invalid/b.png}",
        "p{background-image:image-set(\"https://elsewhere.invalid/c.png\" 1x)}",
    ] {
        let rendered = body_of(
            &html_message(&[&format!("<style>{spelled}</style><p>T</p>")]),
            Viewing {
                form: BodyForm::Sent,
                pictures: Pictures::Shown,
            },
        );

        assert!(
            rendered.remote.is_empty(),
            "{spelled} became something this build goes and fetches"
        );
        assert_eq!(
            (rendered.remote_blocked, rendered.remote_not_shown),
            (0, 0),
            "{spelled} was counted as a picture"
        );
        assert!(
            !rendered.html.contains("url(") && !rendered.html.contains("elsewhere.invalid"),
            "something of {spelled} reached the frame: {}",
            rendered.html
        );
    }
}

#[test]
fn a_url_in_a_property_that_draws_no_picture_is_nobody_s_picture() {
    // `@import`, a font and a cursor are all `url(` and none of them is a picture. Taking their
    // addresses out would send this application to fetch a stylesheet, a typeface or a pointer,
    // hold the answer as a picture, and tell the reader a picture did not arrive.
    let sheet = "@import url(https://elsewhere.invalid/more.css);\
                 @font-face{src:url(https://elsewhere.invalid/f.woff2)}\
                 a{cursor:url(https://elsewhere.invalid/c.png),auto}";
    let mut asked: Vec<String> = Vec::new();
    let mut ask = |address: &str| {
        asked.push(address.to_owned());
        styling::ThePicture::NeverArriving
    };
    styling::pictures_pointed_at(sheet, &mut ask);
    let mut room = stylesheets::Room::whole();
    let drawn = stylesheets::rebuilt(sheet, &mut room, &mut ask);

    assert!(asked.is_empty(), "asked about {asked:?}");
    assert_eq!(drawn, (String::new(), 0));
}

#[test]
fn a_style_pointing_at_a_scheme_this_build_does_not_fetch_asks_nobody() {
    // The same list an `<img>` is held to. A style is not a second door into the network.
    for pointing in [
        "<div style=\"background-image:url(file:///etc/passwd)\"></div>",
        "<div style=\"background-image:url(javascript:alert(1))\"></div>",
        "<div style=\"background-image:url(ftp://elsewhere.invalid/x.png)\"></div>",
        "<style>div{background-image:url(file:///etc/passwd)}</style><div></div>",
    ] {
        let rendered = body_of(
            &html_message(&[pointing]),
            Viewing {
                form: BodyForm::Sent,
                pictures: Pictures::Shown,
            },
        );

        assert!(
            rendered.remote.is_empty(),
            "{pointing} became something this build goes and fetches"
        );
        assert!(
            !rendered.html.contains("passwd")
                && !rendered.html.contains("javascript")
                && !rendered.html.contains("ftp:"),
            "{pointing} survived into the document: {}",
            rendered.html
        );
    }
}

#[test]
fn a_picture_is_the_same_picture_whether_a_tag_or_a_style_draws_it() {
    // Three ways a message draws the same logo, and until now only the first of them worked: the
    // other two were refused where nothing counted them, so a reader saw an empty box, no number
    // and nothing to press. One road for all three.
    let asked_for = body_of(
        &html_message(&[
            "<style>td{background-image:url(https://elsewhere.invalid/logo.png)}</style>",
            "<table><tr><td>T</td></tr></table>",
            "<div style=\"background:#fff url(https://elsewhere.invalid/logo.png) no-repeat\"></div>",
            "<img src=\"https://elsewhere.invalid/logo.png\">",
        ]),
        Viewing {
            form: BodyForm::Sent,
            pictures: Pictures::Shown,
        },
    );

    assert_eq!(
        asked_for.remote.len(),
        3,
        "the three are not all asked for: {}",
        asked_for.html
    );

    // Each has its own name, and the document points at each of them.
    for pointed_at in &asked_for.remote {
        assert!(
            asked_for.html.contains(&format!("/{}", pointed_at.name)),
            "the document does not point at {}",
            pointed_at.name
        );
    }
    let names: std::collections::HashSet<&str> = asked_for
        .remote
        .iter()
        .map(|one| one.name.as_str())
        .collect();
    assert_eq!(names.len(), 3, "a name was reused between two pictures");

    // And not one of them is an address any more.
    assert!(
        !asked_for.html.contains("elsewhere.invalid"),
        "an address a message wrote is still in the document: {}",
        asked_for.html
    );
}

#[test]
fn a_picture_a_stylesheet_carries_in_itself_needs_nobody_asked() {
    // Written into the message, so nothing is fetched and no host learns it was opened — the same
    // answer an `<img>` carrying its own picture already gets, now given to a style as well.
    let carried = body_of(
        &html_message(&[
            "<div style=\"background-image:url(data:image/gif;base64,R0lGODlhAQABAAAAACw=)\"></div>",
        ]),
        Viewing::plainly(),
    );

    assert_eq!(carried.parts.len(), 1, "the picture it carries is held");
    assert_eq!(carried.remote_blocked, 0, "nobody was asked about it");
    assert!(
        carried
            .html
            .contains(&format!("url(/{})", carried.parts[0].name)),
        "the style does not point at what it carries: {}",
        carried.html
    );
}

#[test]
fn a_stylesheet_asks_this_build_for_its_pictures_and_never_the_network() {
    // A stylesheet used to go out as written, with `default-src 'none'` the single thing between
    // it and a host — so a message's background was refused by the policy, counted by nobody, and
    // drawn as an empty box the reader could not ask about. Its pictures now take the road every
    // other picture takes: the address leaves here, and what stays is a name served from here.
    let asked_nothing = body_of(
        &html_message(&[
            "<style>@import url(http://elsewhere.invalid/x.css);             p{background-image:url(http://elsewhere.invalid/y.png)}</style><p>T</p>",
        ]),
        Viewing {
            form: BodyForm::Sent,
            pictures: Pictures::Blocked,
        },
    );

    // The stylesheet is still the message's own — only the picture's address is gone.
    assert!(
        asked_nothing.html.contains("background-image"),
        "the stylesheet lost more than its addresses: {}",
        asked_nothing.html
    );
    assert!(
        !asked_nothing.html.contains("elsewhere.invalid/y.png"),
        "an address a message wrote is still in the document: {}",
        asked_nothing.html
    );
    // The `@import` names no picture, and it stays behind with everything else a sheet brings in.
    assert!(
        !asked_nothing.html.contains("elsewhere.invalid"),
        "an at-rule was passed on: {}",
        asked_nothing.html
    );
    // Counted, so the reader is told and offered the press that can change it — one picture, not
    // two: a number that counted the `@import` was a press that could never bring anything back.
    assert_eq!(asked_nothing.remote_blocked, 1);
    assert!(asked_nothing.remote.is_empty(), "and nothing was fetched");

    let asked_for = body_of(
        &html_message(&[
            "<style>p{background-image:url(http://elsewhere.invalid/y.png)}</style><p>T</p>",
        ]),
        Viewing {
            form: BodyForm::Sent,
            pictures: Pictures::Shown,
        },
    );

    assert_eq!(
        asked_for.remote.len(),
        1,
        "the picture is one this build fetches"
    );
    assert!(
        asked_for
            .html
            .contains(&format!("url(/{})", asked_for.remote[0].name)),
        "the stylesheet does not point at the name it was given: {}",
        asked_for.html
    );
    assert!(!asked_for.html.contains("elsewhere.invalid"));
}
