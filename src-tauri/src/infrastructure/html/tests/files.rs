//! What a message carries beside its body, listed from real messages in the corpus.

use super::*;

#[test]
fn a_message_with_an_invoice_lists_it_by_name_and_size() {
    let rendered = body_of(&named("with-attachment.eml"), Viewing::plainly());

    assert_eq!(rendered.attachments.len(), 1);
    let file = &rendered.attachments[0];
    assert_eq!(file.name, "invoice.pdf");
    assert!(file.bytes > 0, "a file with no bytes is not a file");
}

#[test]
fn a_picture_a_style_meant_to_draw_is_counted_rather_than_dropped_in_silence() {
    // The one way a picture used to leave without a trace. The refusal itself is right — a
    // background fetched from a host tells its owner the message was opened, exactly as a
    // picture does — but a reader was shown an empty box where a logo belongs and told
    // nothing, with no number and nothing to press.
    let raw = message(
        &[
            "From: zeta@example.com",
            "To: kappa@example.net",
            "Subject: A signature drawn by a style",
            "MIME-Version: 1.0",
            "Content-Type: text/html; charset=utf-8",
        ],
        &[
            "<p>Best,</p>",
            "<div style=\"width:160px;height:60px;background-image:url(https://example.net/logo.png)\"></div>",
        ],
    );

    let rendered = body_of(&raw, Viewing::plainly());

    assert_eq!(
        rendered.remote_blocked, 1,
        "the picture the style draws was not counted, so nothing on screen names it"
    );
    // Counted with the ones a press can still get, because now it can: the address was taken
    // out and this application will fetch it the moment the reader asks.
    assert_eq!(rendered.remote_not_shown, 0);
    assert!(
        !rendered.html.contains("example.net"),
        "an address a message wrote is still in the document"
    );
}

#[test]
fn a_message_with_a_document_and_a_photograph_lists_both() {
    // A corpus of messages carrying one file says nothing about the second. A listing that
    // stopped after the first, or kept one entry per name, or passed over a part because its
    // kind was a picture, satisfied every other test here.
    let rendered = body_of(&named("two-files.eml"), Viewing::plainly());

    assert_eq!(rendered.attachments.len(), 2);

    let invoice = &rendered.attachments[0];
    assert_eq!(invoice.name, "invoice.pdf");
    assert_eq!(invoice.bytes, 78);

    let photograph = &rendered.attachments[1];
    assert_eq!(photograph.name, "photo.jpg");
    assert_eq!(photograph.bytes, 331);

    // Each is asked for by where it sits, so two files sharing a name would still be two.
    assert_ne!(invoice.at, photograph.at);
}

#[test]
fn either_of_the_two_comes_back_by_where_it_sits() {
    // The adapter itself, not the fake the use case is tested against: what a person saves is
    // the part they pressed, and a build that answered the first one to every question would
    // pass every test that only ever asks for one.
    use crate::ports::message_parts::MessageParts;

    let raw = named("two-files.eml");
    let rendered = body_of(&raw, Viewing::plainly());
    let listed = &rendered.attachments;

    let (name, bytes) = MimeParts
        .file_at(&raw, listed[1].at)
        .expect("the message is read now")
        .map(|file| (file.name, file.bytes))
        .expect("the photograph is where the listing said");
    assert_eq!(name, "photo.jpg");
    assert_eq!(bytes.len(), 331);
    assert_eq!(&bytes[..2], b"\xff\xd8", "and it is the photograph itself");

    let (name, bytes) = MimeParts
        .file_at(&raw, listed[0].at)
        .expect("the message is read now")
        .map(|file| (file.name, file.bytes))
        .expect("the invoice is where the listing said");
    assert_eq!(name, "invoice.pdf");
    assert_eq!(bytes.len(), 78);
    assert!(bytes.starts_with(b"%PDF"));
}

#[test]
fn the_bytes_are_not_carried_with_the_listing() {
    // A message with four photographs in it is four photographs nobody has asked for yet. The
    // listing is a name and a size; the bytes are fetched when somebody asks to save one.
    let rendered = body_of(&named("with-attachment.eml"), Viewing::plainly());

    // The whole rendered body must not have grown by the size of what it lists.
    let listed: u64 = rendered.attachments.iter().map(|file| file.bytes).sum();
    assert!(listed > 0);
    assert!(
        rendered.html.len() < 4096,
        "the body is the body, not the body plus its attachments"
    );
}

#[test]
fn a_name_written_to_read_backwards_is_offered_as_what_it_is() {
    // The corpus message is named with a right-to-left override so `holiday<RLO>gnp.exe` reads
    // as `holidayexe.png`. The override is a control character, and a control character is not
    // part of a name this application hands to a save panel.
    let rendered = body_of(&named("hostile-rtlo-filename.eml"), Viewing::plainly());

    assert_eq!(rendered.attachments.len(), 1);
    let offered = &rendered.attachments[0].name;

    // Named exactly. Asserting only that it ends `.exe` passed while the override was still
    // in the middle of the name — which is the whole attack, and which a raw filename would
    // also have satisfied.
    assert_eq!(offered, "holidaygnp.exe");
    assert!(!offered.contains('\u{202E}'));
}

#[test]
fn a_picture_the_body_shows_is_not_also_a_file_beside_it() {
    // Listed twice, it would be a photograph somebody saves and then finds already in the
    // message. A part the body points at belongs to the body.
    let rendered = body_of(&named("inline-image.eml"), Viewing::plainly());

    assert!(
        rendered.attachments.is_empty(),
        "an inline picture is part of the body: {:?}",
        rendered.attachments
    );
    assert!(!rendered.parts.is_empty(), "and it is still shown");
}

#[test]
fn a_message_that_is_only_text_carries_nothing() {
    let rendered = body_of(&named("plain-text.eml"), Viewing::plainly());

    assert!(rendered.attachments.is_empty());
}

#[test]
fn a_table_a_note_and_a_page_written_in_text_are_listed_as_the_files_they_are() {
    // The parser reads every text part as text, whatever it is for, and a listing that took
    // only bytes passed a spreadsheet and a calendar invitation over as though the message
    // carried nothing: not offered to save, and not passed on with it.
    use crate::ports::message_parts::MessageParts;

    let raw = named("text-files.eml");
    let rendered = body_of(&raw, Viewing::plainly());

    assert_eq!(
        rendered
            .attachments
            .iter()
            .map(|file| (file.name.as_str(), file.bytes))
            .collect::<Vec<_>>(),
        vec![("figures.csv", 35), ("notes.txt", 60), ("summary.html", 25)]
    );
    assert!(
        !rendered.html.contains("Totals"),
        "the page attached to the message was shown as the message"
    );
    let (name, bytes) = MimeParts
        .file_at(&raw, rendered.attachments[0].at)
        .expect("the message is read now")
        .map(|file| (file.name, file.bytes))
        .expect("the table is where the listing said");
    assert_eq!(name, "figures.csv");
    assert_eq!(bytes, b"month,total\nOctober,12\nNovember,15\n");
}

#[test]
fn a_file_is_taken_out_of_a_message_behind_the_guards_showing_it_passes() {
    // Each of the guards' three answers, without making the machine busy: a test that took
    // the places the process shares would take them from every test beside it.
    use crate::infrastructure::html::cost::guards::Guarded;
    use crate::infrastructure::html::parts::files::taken_out;
    use crate::ports::message_parts::{FileTakenOut, NotReadNow};

    let found = Some(FileTakenOut {
        name: "invoice.pdf".to_owned(),
        bytes: b"%PDF-1.7".to_vec(),
        a_message: false,
    });
    assert_eq!(taken_out(Guarded::Answered(found.clone())), Ok(found));
    assert_eq!(taken_out(Guarded::Answered(None)), Ok(None));
    // A refusal is the moment as well: the listing came from a reading that finished.
    assert_eq!(taken_out(Guarded::Refused), Err(NotReadNow));
    assert_eq!(taken_out(Guarded::Busy), Err(NotReadNow));
}

#[test]
fn no_file_is_taken_out_of_a_message_past_what_this_build_reads() {
    // The reader lists no file of such a message, and nothing takes one out of it either.
    use crate::ports::message_parts::{MessageParts, NotReadNow};

    let mut raw = [
        "From: zeta@example.com",
        "To: sigma@example.org",
        "Subject: Too much",
        "MIME-Version: 1.0",
        "Content-Type: multipart/mixed; boundary=\"g1\"",
        "",
        "--g1",
        "Content-Type: application/pdf; name=\"Statement.pdf\"",
        "Content-Disposition: attachment; filename=\"Statement.pdf\"",
        "",
        "%PDF-1.7",
        "--g1",
        "Content-Type: text/plain",
        "",
        "",
    ]
    .join("\r\n")
    .into_bytes();
    raw.resize(crate::infrastructure::html::LARGEST_MESSAGE + 1, b'.');

    assert_eq!(MimeParts.file_at(&raw, 1), Err(NotReadNow));
}

#[test]
fn a_message_carried_inside_is_taken_out_as_the_listing_names_it_and_says_what_it_is() {
    // Named `scan.pdf` by its sender and beginning as a PDF does, it is still a message: listed
    // as one that does not open, offered under the name the listing shows, and said to be a
    // message, which opening refuses whatever it is called.
    use crate::ports::message_parts::MessageParts;

    let raw = [
        "From: zeta@example.com",
        "To: sigma@example.org",
        "Subject: The statement",
        "MIME-Version: 1.0",
        "Content-Type: multipart/mixed; boundary=\"c1\"",
        "",
        "--c1",
        "Content-Type: text/plain; charset=utf-8",
        "",
        "Attached.",
        "--c1",
        "Content-Type: message/rfc822",
        "Content-Disposition: attachment; filename=\"scan.pdf\"",
        "",
        "Subject: Carried",
        "",
        "%PDF-1.7",
        "--c1--",
        "",
    ]
    .join("\r\n")
    .into_bytes();
    let rendered = body_of(&raw, Viewing::plainly());

    assert_eq!(rendered.attachments.len(), 1, "{:?}", rendered.attachments);
    let listed = &rendered.attachments[0];
    assert!(
        !listed.opens,
        "a carried message was listed as one that opens"
    );
    assert!(listed.name.ends_with(".eml"), "{}", listed.name);

    let taken = MimeParts
        .file_at(&raw, listed.at)
        .expect("the message is read now")
        .expect("the message is where the listing said");
    assert!(taken.a_message, "a carried message was not said to be one");
    assert_eq!(
        taken.name, listed.name,
        "offered under another name than the one listed"
    );
}

#[test]
fn a_file_opens_when_its_own_bytes_are_a_document_of_pages_or_a_picture() {
    // Never by the name: a program called a PDF is listed as one that does not open, and a
    // picture with no name to say so as one that does. The listing reads the bytes saving
    // would write, and opening reads them again by the same rule.
    use crate::ports::message_parts::MessageParts;

    let raw = [
        "From: zeta@example.com",
        "To: sigma@example.org",
        "Subject: The statement",
        "MIME-Version: 1.0",
        "Content-Type: multipart/mixed; boundary=\"o1\"",
        "",
        "--o1",
        "Content-Type: text/plain; charset=utf-8",
        "",
        "Attached.",
        "--o1",
        "Content-Type: application/octet-stream; name=\"Statement.pdf\"",
        "Content-Disposition: attachment; filename=\"Statement.pdf\"",
        "Content-Transfer-Encoding: base64",
        "",
        "JVBERi0xLjcKJeLjz9MK",
        "--o1",
        "Content-Type: application/pdf; name=\"Invoice.pdf\"",
        "Content-Disposition: attachment; filename=\"Invoice.pdf\"",
        "Content-Transfer-Encoding: base64",
        "",
        "TVqQAAMAAAA=",
        "--o1",
        "Content-Type: application/octet-stream",
        "Content-Disposition: attachment; filename=\"scan\"",
        "Content-Transfer-Encoding: base64",
        "",
        "/9j/4AAQSkZJRgA=",
        "--o1",
        "Content-Type: text/plain; name=\"notes.txt\"",
        "Content-Disposition: attachment; filename=\"notes.txt\"",
        "",
        "Nothing to open.",
        "--o1--",
        "",
    ]
    .join("\r\n")
    .into_bytes();
    let rendered = body_of(&raw, Viewing::plainly());

    assert_eq!(
        rendered
            .attachments
            .iter()
            .map(|file| (file.name.as_str(), file.opens))
            .collect::<Vec<_>>(),
        vec![
            ("Statement.pdf", true),
            ("Invoice.pdf", false),
            ("scan", true),
            ("notes.txt", false),
        ]
    );
    for file in &rendered.attachments {
        let (_, bytes) = MimeParts
            .file_at(&raw, file.at)
            .expect("the message is read now")
            .map(|file| (file.name, file.bytes))
            .expect("the file is where the listing said");
        assert_eq!(
            lyonoyl_domain::attachment::opens::opens_as(&file.name, &bytes).is_some(),
            file.opens,
            "{} is listed one way and opened another",
            file.name
        );
    }
}

/// A note with a message carried inside it, as a mail app passes one on as a file, and the
/// lines of the message it carries.
fn carrying_a_message(disposition: &str) -> (Vec<u8>, Vec<u8>) {
    let carried = [
        "From: Kappa Vandel <kappa@example.net>",
        "To: zeta@example.com",
        "Subject: About Tuesday",
        "",
        "Shall we meet at noon?",
    ]
    .join("\r\n");
    let raw = [
        "From: zeta@example.com",
        "To: sigma@example.org",
        "Subject: Fwd: About Tuesday",
        "MIME-Version: 1.0",
        "Content-Type: multipart/mixed; boundary=\"m4\"",
        "",
        "--m4",
        "Content-Type: text/plain; charset=utf-8",
        "",
        "See below.",
        "--m4",
        "Content-Type: message/rfc822",
        disposition,
        "",
        &carried,
        "--m4--",
        "",
    ]
    .join("\r\n");
    (raw.into_bytes(), carried.into_bytes())
}

#[test]
fn a_message_carried_inside_is_a_file_named_by_its_subject() {
    // What a mail app sends when it passes a message on as a file. Read as nothing, it was a
    // note saying "see below" with nothing below it.
    use crate::ports::message_parts::MessageParts;

    let (raw, carried) = carrying_a_message("Content-Disposition: attachment");
    let rendered = body_of(&raw, Viewing::plainly());

    assert_eq!(
        rendered
            .attachments
            .iter()
            .map(|file| file.name.as_str())
            .collect::<Vec<_>>(),
        vec!["About Tuesday.eml"]
    );
    let (_, bytes) = MimeParts
        .file_at(&raw, rendered.attachments[0].at)
        .expect("the message is read now")
        .map(|file| (file.name, file.bytes))
        .expect("the message is where the listing said");
    assert_eq!(bytes, carried);
    assert_eq!(rendered.attachments[0].bytes, carried.len() as u64);
}

#[test]
fn a_message_carried_inside_keeps_the_name_it_was_given_and_ends_as_a_message() {
    let named = |disposition: &str| {
        let (raw, _) = carrying_a_message(disposition);
        body_of(&raw, Viewing::plainly())
            .attachments
            .into_iter()
            .map(|file| file.name)
            .collect::<Vec<_>>()
    };

    assert_eq!(
        named("Content-Disposition: attachment; filename=\"Lunch.EML\""),
        vec!["Lunch.EML"]
    );
    assert_eq!(
        named("Content-Disposition: attachment; filename=\"Lunch\""),
        vec!["Lunch.eml"]
    );
    assert_eq!(
        named("Content-Disposition: inline; filename=\"../../Lunch\""),
        vec!["Lunch.eml"],
        "a name that points somewhere else names a file and nothing more"
    );
}

#[test]
fn a_message_carried_encoded_is_the_message_it_decodes_to() {
    // The standard says a carried message goes as written; some mail apps encode it all the
    // same. Read in place, its bytes would be the encoding rather than the message.
    use crate::ports::message_parts::MessageParts;

    let raw = [
        "From: zeta@example.com",
        "Subject: Fwd: About Tuesday",
        "MIME-Version: 1.0",
        "Content-Type: multipart/mixed; boundary=\"m5\"",
        "",
        "--m5",
        "Content-Type: text/plain; charset=utf-8",
        "",
        "See below.",
        "--m5",
        "Content-Type: message/rfc822",
        "Content-Transfer-Encoding: base64",
        "",
        "RnJvbTogS2FwcGEgVmFuZGVsIDxrYXBwYUBleGFtcGxlLm5ldD4NClN1YmplY3Q6IEFib3V0IFR1ZXNkYXkNCg0KU2hhbGwgd2U/",
        "--m5--",
        "",
    ]
    .join("\r\n")
    .into_bytes();
    let rendered = body_of(&raw, Viewing::plainly());

    assert_eq!(rendered.attachments.len(), 1);
    assert_eq!(rendered.attachments[0].name, "About Tuesday.eml");
    let (_, bytes) = MimeParts
        .file_at(&raw, rendered.attachments[0].at)
        .expect("the message is read now")
        .map(|file| (file.name, file.bytes))
        .expect("the message is where the listing said");
    assert_eq!(
        bytes,
        b"From: Kappa Vandel <kappa@example.net>\r\nSubject: About Tuesday\r\n\r\nShall we?"
            .to_vec()
    );
}

#[test]
fn what_a_message_carried_inside_holds_is_not_a_file_of_this_one() {
    // The places in a message are counted through the messages inside it as well.
    use crate::ports::message_parts::MessageParts;

    let raw = message(
        &[
            "From: zeta@example.com",
            "MIME-Version: 1.0",
            "Content-Type: multipart/mixed; boundary=\"m6\"",
        ],
        &[
            "--m6",
            "Content-Type: message/rfc822",
            "",
            "Subject: Carried",
            "Content-Type: multipart/mixed; boundary=\"in\"",
            "",
            "--in",
            "Content-Type: application/pdf",
            "Content-Disposition: attachment; filename=\"inner.pdf\"",
            "",
            "%PDF-1.7",
            "--in--",
            "--m6",
            "Content-Type: application/pdf",
            "Content-Disposition: attachment; filename=\"outer.pdf\"",
            "",
            "%PDF-1.7",
            "--m6--",
        ],
    );
    let ours = vec!["Carried.eml", "outer.pdf"];

    let listed = body_of(&raw, Viewing::plainly()).attachments;
    assert_eq!(
        listed.iter().map(|file| &file.name).collect::<Vec<_>>(),
        ours
    );
    let taken: Vec<String> = (0..8)
        .filter_map(|at| {
            MimeParts
                .file_at(&raw, at)
                .expect("the message is read now")
        })
        .map(|file| file.name)
        .collect();
    assert_eq!(taken, ours, "taken out from any place there is");
}

#[test]
fn a_file_said_to_be_encoded_and_sent_as_it_was_is_still_a_file() {
    // It says quoted-printable, and the `=` in its link stands for no letter.
    use crate::ports::message_parts::MessageParts;

    let link = "<a href=\"https://www.example.com/?id=x\">x</a>";
    let raw = message(
        &[
            "From: zeta@example.com",
            "MIME-Version: 1.0",
            "Content-Type: multipart/mixed; boundary=\"q1\"",
        ],
        &[
            "--q1",
            "Content-Type: text/plain",
            "",
            "See the file.",
            "--q1",
            "Content-Type: text/html",
            "Content-Disposition: attachment; filename=\"links.html\"",
            "Content-Transfer-Encoding: quoted-printable",
            "",
            link,
            "--q1--",
        ],
    );

    let listed = body_of(&raw, Viewing::plainly()).attachments;
    assert_eq!(listed.len(), 1, "{listed:?}");
    let taken = MimeParts
        .file_at(&raw, listed[0].at)
        .expect("the message is read now")
        .expect("the file is where the listing said");
    assert_eq!(taken.bytes, link.as_bytes());
}

#[test]
fn a_page_or_a_note_sent_under_a_name_beside_the_text_is_a_file() {
    // Sent to be shown where it stands, and still a file. Read as the message, a page would take
    // the place of the words above it, and a note would be nowhere at all.
    use crate::ports::message_parts::MessageParts;

    for (kind, name, written) in [
        ("html", "page.html", "<p>A page.</p>"),
        ("plain", "note.txt", "A note."),
    ] {
        let raw = format!(
            "From: zeta@example.com\nMIME-Version: 1.0\n\
             Content-Type: multipart/mixed; boundary=m7\n\n\
             --m7\nContent-Type: text/plain\n\nSee the file.\n\
             --m7\nContent-Type: text/{kind}\n\
             Content-Disposition: inline; filename=\"{name}\"\n\n{written}\n--m7--\n"
        );
        let shown = body_of(raw.as_bytes(), Viewing::plainly());

        assert_eq!(shown.kind, BodyKind::PlainText, "{name}");
        assert!(shown.html.contains("See the file."), "{name}");
        let [listed] = &shown.attachments[..] else {
            panic!("{name}: {:?}", shown.attachments);
        };
        let taken = MimeParts
            .file_at(raw.as_bytes(), listed.at)
            .expect("the message is read now")
            .expect("the file is where the listing said");
        assert_eq!(taken.name, name);
        assert_eq!(taken.bytes, written.as_bytes());
    }
}

#[test]
fn a_message_carried_inside_goes_with_one_passed_on() {
    use crate::ports::message_parts::MessageParts;

    let (raw, carried) = carrying_a_message("Content-Disposition: attachment");

    let passed = MimeParts.passed_on(&raw).expect("nothing else is reading");

    assert_eq!(
        passed.files,
        vec![("About Tuesday.eml".to_owned(), carried)]
    );
    assert_eq!(passed.text, "See below.");
}

#[test]
fn a_message_whose_text_is_named_like_a_file_is_still_read_as_its_text() {
    // Some clients name the one part a message has. It is what the message says, and
    // listing it would offer it as a file beside itself.
    let raw = message(
        &[
            "From: zeta@example.com",
            "To: kappa@example.net",
            "Subject: A note",
            "MIME-Version: 1.0",
            "Content-Type: text/plain; charset=utf-8; name=\"note.txt\"",
            "Content-Disposition: inline; filename=\"note.txt\"",
        ],
        &["Back on Monday."],
    );

    assert!(body_of(&raw, Viewing::plainly()).attachments.is_empty());
}

/// A message with a line of text and one file under it, the file's lines as they arrived.
fn with_a_file(headers: &[&str], lines: &[&str]) -> Vec<u8> {
    let mut body = vec![
        "--d1",
        "Content-Type: text/plain; charset=utf-8",
        "",
        "It is attached.",
        "--d1",
    ];
    body.extend_from_slice(headers);
    body.push("");
    body.extend_from_slice(lines);
    body.push("--d1--");

    message(
        &[
            "From: zeta@example.com",
            "To: kappa@example.net",
            "Subject: One file",
            "MIME-Version: 1.0",
            "Content-Type: multipart/mixed; boundary=\"d1\"",
        ],
        &body,
    )
}

/// The one file a message lists, and the bytes saving it writes.
fn the_file_of(raw: &[u8]) -> (crate::ports::body::Attached, Vec<u8>) {
    use crate::ports::message_parts::MessageParts;

    let mut listed = body_of(raw, Viewing::plainly()).attachments;
    assert_eq!(listed.len(), 1, "{listed:?}");
    let file = listed.remove(0);
    let taken = MimeParts
        .file_at(raw, file.at)
        .expect("the message is read now")
        .expect("the file is where the listing said");
    assert_eq!(taken.name, file.name);
    assert_eq!(taken.bytes.len() as u64, file.bytes);

    (file, taken.bytes)
}

#[test]
fn a_file_damaged_on_its_way_is_listed_with_what_is_left_and_says_so() {
    for (headers, line, left) in [
        (
            [
                "Content-Type: image/png; name=\"chart.png\"",
                "Content-Disposition: attachment; filename=\"chart.png\"",
                "Content-Transfer-Encoding: base64",
            ],
            "iVBORw0KGgo=====\u{2603}\u{2603}%%%%",
            &b"\x89PNG\r\n\x1a\n"[..],
        ),
        // Read as text by the parser, and a file all the same.
        (
            [
                "Content-Type: text/csv; charset=utf-8; name=\"figures.csv\"",
                "Content-Disposition: attachment; filename=\"figures.csv\"",
                "Content-Transfer-Encoding: base64",
            ],
            "bW9udGgsdG90YWwK\u{2603}",
            &b"month,total\n"[..],
        ),
        // Nothing of it is left, and it was sent.
        (
            [
                "Content-Type: application/zip; name=\"all.zip\"",
                "Content-Disposition: attachment; filename=\"all.zip\"",
                "Content-Transfer-Encoding: base64",
            ],
            "\u{2603}%%%%",
            &b""[..],
        ),
    ] {
        let (file, bytes) = the_file_of(&with_a_file(&headers, &[line]));

        assert!(file.damaged, "{} arrived whole", file.name);
        assert_eq!(bytes, left, "{}", file.name);
    }
}

#[test]
fn a_file_whose_line_a_server_broke_is_whole_and_opens() {
    // A line longer than a server passes on is broken where it stands, with a mark that stands
    // for nothing in base64. Whether anything is gone the bytes do not tell, so it is said to be
    // damaged all the same.
    let (file, bytes) = the_file_of(&with_a_file(
        &[
            "Content-Type: application/pdf; name=\"Statement.pdf\"",
            "Content-Disposition: attachment; filename=\"Statement.pdf\"",
            "Content-Transfer-Encoding: base64",
        ],
        &["JVBERi0xLj!", " cKJeLjz9MK"],
    ));

    assert_eq!(bytes, b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n");
    assert!(file.opens);
    assert!(file.damaged);
}

#[test]
fn a_file_that_arrived_whole_is_not_said_to_be_damaged() {
    for (encoding, lines) in [
        // Broken anywhere, with room around it, and with nothing to fill its last letters out:
        // written so by mail programs, and all of it there.
        ("base64", &["iVBO", "", "  Rw0KGgo  "][..]),
        ("base64", &["iVBORw0KGgo="][..]),
        ("base64", &[][..]),
        // An `=` that stands for nothing, in a file sent as it was.
        ("quoted-printable", &["https://example.com/?id=x"][..]),
        ("8bit", &["\u{2603}"][..]),
        ("7bit", &["%%%%"][..]),
    ] {
        let encoded = format!("Content-Transfer-Encoding: {encoding}");
        let (file, _) = the_file_of(&with_a_file(
            &[
                "Content-Type: application/octet-stream; name=\"file.bin\"",
                "Content-Disposition: attachment; filename=\"file.bin\"",
                &encoded,
            ],
            lines,
        ));

        assert!(!file.damaged, "{encoding}: {lines:?}");
    }
}

#[test]
fn a_message_carried_encoded_and_damaged_says_so() {
    let carried = |line: &str| {
        the_file_of(&with_a_file(
            &[
                "Content-Type: message/rfc822",
                "Content-Transfer-Encoding: base64",
            ],
            &[line],
        ))
    };

    let (whole, _) = carried("U3ViamVjdDogTHVuY2gNCg0KTm9vbj8=");
    assert_eq!(whole.name, "Lunch.eml");
    assert!(!whole.damaged);

    let (damaged, bytes) = carried("U3ViamVjdDogTHVu!Y2gNCg0KTm9vbj8=");
    assert_eq!(damaged.name, "Lunch.eml");
    assert!(damaged.damaged);
    assert_eq!(bytes, b"Subject: Lunch\r\n\r\nNoon?");
}

#[test]
fn a_picture_damaged_on_its_way_is_not_drawn_and_is_a_file_that_says_so() {
    let page = "Content-Type: text/html; charset=utf-8";
    let pointed_at = "<p>See</p><img src=\"cid:chart@example.com\" alt=\"The chart\">";

    // Where a page points at it, and where it stands in the body by itself.
    for written in [pointed_at, "<p>See</p>"] {
        let with = |picture: &str| {
            message(
                &[
                    "From: zeta@example.com",
                    "To: kappa@example.net",
                    "Subject: The chart",
                    "MIME-Version: 1.0",
                    "Content-Type: multipart/mixed; boundary=\"d2\"",
                ],
                &[
                    "--d2",
                    page,
                    "",
                    written,
                    "--d2",
                    "Content-Type: image/png; name=\"chart.png\"",
                    "Content-Disposition: inline; filename=\"chart.png\"",
                    "Content-ID: <chart@example.com>",
                    "Content-Transfer-Encoding: base64",
                    "",
                    picture,
                    "--d2--",
                ],
            )
        };

        let whole = body_of(&with("iVBORw0KGgo="), Viewing::plainly());
        assert_eq!(whole.parts.len(), 1, "{written}");
        assert!(whole.attachments.iter().all(|file| !file.damaged));

        let shown = body_of(&with("iVBO!Rw0KGgo="), Viewing::plainly());
        assert!(shown.parts.is_empty(), "{written}");
        let (file, _) = the_file_of(&with("iVBO!Rw0KGgo="));
        assert_eq!(file.name, "chart.png", "{written}");
        assert!(file.damaged, "{written}");
    }
}

#[test]
fn the_text_a_message_reads_as_is_not_also_a_file() {
    // The other side of the rule above: a text part the message is made of is the message,
    // and listing it would offer somebody what they are reading as a file beside it.
    for name in ["plain-text.eml", "html-and-text.eml", "text-files.eml"] {
        let rendered = body_of(&named(name), Viewing::plainly());

        assert!(
            rendered
                .attachments
                .iter()
                .all(|file| file.name != "attachment"),
            "{name} listed its own text as a file: {:?}",
            rendered.attachments
        );
    }
    assert!(body_of(&named("html-and-text.eml"), Viewing::plainly())
        .attachments
        .is_empty());
}
