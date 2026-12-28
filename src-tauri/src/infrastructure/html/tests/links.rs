//! Where a link in a message leads.

use super::*;
use crate::infrastructure::html::serving::LINKS;

#[test]
fn a_link_leads_back_here_and_the_address_stays_behind() {
    let rendered = body_of(&named("newsletter-heavy-layout.eml"), Viewing::plainly());

    assert_eq!(rendered.links.len(), 3, "every link is offered");
    for link in &rendered.links {
        assert!(
            rendered
                .html
                .contains(&format!("href=\"/link/{}\"", link.name)),
            "the body does not carry the name of {}",
            link.url
        );
        assert!(
            !rendered.html.contains(&link.url),
            "the address itself is in the body: {}",
            link.url
        );
    }
}

#[test]
fn an_address_this_build_will_not_open_is_not_offered_at_all() {
    // A `file:` link would open something on this machine; a scheme some other application
    // registered would hand a message whatever that application does with it.
    let raw = html_message(&[
        "<p><a href=\"file:///etc/passwd\">a file</a></p>",
        "<p><a href=\"tel:+15550100\">a number</a></p>",
        "<p><a href=\"mailto:someone@example.com\">an address</a></p>",
    ]);

    let rendered = body_of(&raw, Viewing::plainly());

    assert_eq!(rendered.links.len(), 1, "only the mail address is offered");
    assert_eq!(rendered.links[0].url, "mailto:someone@example.com");
    nothing_that_runs(&rendered.html, "schemes");
}

#[test]
fn which_addresses_may_be_offered_is_a_short_list() {
    assert!(openable("https://example.com/a").is_some());
    assert!(openable("HTTP://example.com").is_some());
    assert!(openable("mailto:someone@example.com").is_some());

    assert!(openable("file:///etc/passwd").is_none());
    assert!(openable("javascript:alert(1)").is_none());
    assert!(openable("data:text/html,<script>alert(1)</script>").is_none());
    assert!(openable("tel:+15550100").is_none());
    assert!(openable("nothing-at-all").is_none());
}

#[test]
fn a_link_is_kept_as_the_parser_writes_it_out() {
    // The standard reads a backslash as a slash, so this is a path on `good.example` to the parser
    // that names the host in the panel — and a sign-in at `evil.example` to the one the system
    // opens links with. Kept as written, the panel names one host and the other opens.
    let raw = html_message(&["<p><a href=\"https://good.example\\@evil.example/\">pay</a></p>"]);

    let rendered = body_of(&raw, Viewing::plainly());

    assert_eq!(rendered.links.len(), 1, "the link was not offered");
    let kept = &rendered.links[0].url;
    assert!(!kept.contains('\\'), "kept as the message wrote it: {kept}");
    assert_eq!(kept, "https://good.example/@evil.example/");
}

#[test]
fn a_link_is_offered_without_the_tags_that_only_track() {
    // In the markup `&` is written as `&amp;`, and a plain one is read the same. A tag is taken out
    // of the address and told of, never silently.
    let raw = html_message(&[
        "<p><a href=\"https://example.com/news?id=7&amp;utm_source=letter&utm_medium=email#top\">\
         read</a></p>",
        "<p><a href=\"https://example.com/news?id=7\">read</a></p>",
    ]);

    let rendered = body_of(&raw, Viewing::plainly());

    let offered: Vec<(&str, u32)> = rendered
        .links
        .iter()
        .map(|link| (link.url.as_str(), link.tags))
        .collect();
    assert_eq!(
        offered,
        [
            ("https://example.com/news?id=7#top", 2),
            ("https://example.com/news?id=7", 0)
        ]
    );
}

#[test]
fn a_link_in_a_messages_text_opens_without_its_tags_and_is_drawn_as_written() {
    let rendered = body_of(
        &text_message(&["Look: https://example.com/a?utm_source=letter&id=7 today"]),
        Viewing::plainly(),
    );

    let [link] = rendered.links.as_slice() else {
        panic!("one link: {}", rendered.html);
    };
    assert_eq!(link.url, "https://example.com/a?id=7");
    assert_eq!(link.tags, 1);
    assert!(
        rendered.html.contains("utm_source"),
        "what the sender wrote is changed: {}",
        rendered.html
    );
}

/// What each link of a message says it leads to, where that is somewhere else.
fn says(raw: &[u8]) -> Vec<Option<String>> {
    body_of(raw, Viewing::plainly())
        .links
        .into_iter()
        .map(|link| link.says)
        .collect()
}

#[test]
fn a_link_says_the_site_its_words_name_when_it_leads_to_another() {
    let raw = html_message(&[
        "<p><a href=\"https://example.net/\">Sign in at <b>example</b>.com</a>",
        "<a href=\"https://example.com/a\">www.example.com</a>",
        "<a href=\"https://example.net/\">www.example.org<br>and more</a>",
        "<a href=\"https://example.net/\">read more</a>",
        "<a href=\"https://example.net/\"><i style=\"display:none\">example.com</i>here</a>",
        "<a href=\"mailto:zeta@example.com\">example.net</a></p>",
    ]);

    assert_eq!(
        says(&raw),
        [
            Some("example.com".to_owned()),
            None,
            Some("www.example.org".to_owned()),
            None,
            None,
            None
        ]
    );
}

#[test]
fn a_name_broken_to_fit_the_window_is_still_one_name() {
    // Its middle is where a word this long is given somewhere to break.
    let before = "a".repeat(1_993);
    let raw = html_message(&[&format!(
        "<p><a href=\"https://example.net/\">{before}(example.com)</a></p>"
    )]);

    let rendered = body_of(&raw, Viewing::plainly());

    assert!(
        rendered.html.contains("(exampl<wbr>e.com)"),
        "{}",
        rendered.html
    );
    assert_eq!(rendered.links[0].says.as_deref(), Some("example.com"));
}

#[test]
fn an_address_in_a_text_says_the_site_written_in_front_of_its_host() {
    let written = "Pay at https://example.com@example.net/ or https://example.org/ today";

    assert_eq!(
        says(&text_message(&[written])),
        [Some("example.com".to_owned()), None]
    );
    // And so it does in markup, as the words of a link that opens the very same.
    let address = "https://example.com@example.net/";
    assert_eq!(
        says(&html_message(&[&format!(
            "<p><a href=\"{address}\">{address}</a></p>"
        )])),
        [Some("example.com".to_owned())]
    );
}

#[test]
fn a_picture_is_asked_for_at_the_address_it_was_given() {
    // Its tags stay: nobody is shown the address, and a picture is found by the whole of it.
    let raw = html_message(&[
        "<p><img src=\"https://example.com/a.png?utm_source=letter&amp;id=7\"></p>",
    ]);

    let rendered = body_of(
        &raw,
        Viewing {
            pictures: Pictures::Shown,
            ..Viewing::plainly()
        },
    );

    let [picture] = rendered.remote.as_slice() else {
        panic!("one picture: {}", rendered.html);
    };
    assert_eq!(
        picture.url,
        "https://example.com/a.png?utm_source=letter&id=7"
    );
}

#[test]
fn a_link_is_handed_over_as_it_was_kept() {
    // Read again when the person says yes, and what is handed to the system is what that reading
    // writes out. For an address kept the way it is offered, that is the same string, so the
    // panel shows exactly what opens.
    for written in [
        "https://good.example\\@evil.example/",
        "HTTPS://Example.COM/Path?q=1#part",
        "https:\\\\example.com\\a",
        "mailto:someone@example.com",
    ] {
        let kept = openable(written).expect("offered");

        assert_eq!(
            openable(kept.as_str()).map(String::from),
            Some(kept.to_string()),
            "{written} is opened as something other than what was shown"
        );
    }
}

#[test]
fn an_address_nothing_can_read_is_not_offered() {
    // An `http` link with no host, or a host with a space in it, is nothing the standard reads,
    // and nothing a person could be told the host of. A no-break space in front is what carries
    // one this far: the sanitizing library reads such an address as a relative one and lets it
    // through, and the folding here takes the space off.
    let raw = html_message(&[
        "<p><a href=\"&#160;http://\">nowhere</a></p>",
        "<p><a href=\"&#160;https://exa mple.com/\">a gap</a></p>",
    ]);

    let rendered = body_of(&raw, Viewing::plainly());

    assert!(
        rendered.links.is_empty(),
        "offered: {:?}",
        rendered
            .links
            .iter()
            .map(|link| link.url.as_str())
            .collect::<Vec<_>>()
    );
    nothing_that_runs(&rendered.html, "unreadable addresses");
}

#[test]
fn an_address_after_a_character_that_turns_text_around_is_drawn_as_it_opens() {
    // Drawn inside the override, an address reads backwards, and one written backwards on purpose
    // reads as somebody else's. Set apart, left to right, it shows what it opens.
    let rendered = body_of(
        &text_message(&["Write to \u{202e}zeta@example.com"]),
        Viewing::plainly(),
    );

    let [link] = rendered.links.as_slice() else {
        panic!("one link: {}", rendered.html);
    };
    assert_eq!(link.url.as_str(), "mailto:zeta@example.com");
    assert!(
        rendered.html.contains(&format!(
            "\u{202e}<a href=\"/{LINKS}/{}\" dir=\"ltr\" style=\"unicode-bidi:isolate\">\
             zeta@example.com</a>",
            link.name
        )),
        "{}",
        rendered.html
    );
}

#[test]
fn an_address_in_plain_text_is_a_link_behind_a_name() {
    // The way an address in markup is: what is in the page is a name, and following it reaches
    // this application, which asks the person before anything leaves the machine.
    let raw = message(
        &[
            "From: zeta@example.com",
            "Subject: Three addresses",
            "Content-Type: text/plain; charset=utf-8",
        ],
        &["Read https://example.com/q?a=1&b=2 and www.example.org, then mailto:kappa@example.net."],
    );

    let rendered = body_of(&raw, Viewing::plainly());

    let opened: Vec<&str> = rendered
        .links
        .iter()
        .map(|link| link.url.as_str())
        .collect();
    assert_eq!(
        opened,
        [
            "https://example.com/q?a=1&b=2",
            "https://www.example.org/",
            "mailto:kappa@example.net"
        ]
    );
    for link in &rendered.links {
        assert!(
            rendered.html.contains(&format!(
                "<a href=\"/{LINKS}/{}\" dir=\"ltr\" style=\"unicode-bidi:isolate\">",
                link.name
            )),
            "{}",
            rendered.html
        );
    }
    // The address as it was written, escaped as the text around it is, and nothing between the
    // links changed.
    assert!(
        rendered
            .html
            .contains(">https://example.com/q?a=1&amp;b=2</a> and <a"),
        "{}",
        rendered.html
    );
    assert!(rendered.html.contains("</a>, then <a"), "{}", rendered.html);
    assert!(
        !rendered.html.contains("href=\"https:"),
        "{}",
        rendered.html
    );
    nothing_that_runs(&rendered.html, "plain text with links");
}

#[test]
fn a_text_of_nothing_but_addresses_offers_as_many_links_as_a_message_has_elements() {
    use crate::infrastructure::html::cost::nesting::MOST_ELEMENTS;

    let addresses = |many: usize| -> String {
        (0..many)
            .map(|at| format!("https://example.com/{at}\r\n"))
            .collect()
    };
    let shown = |many| {
        body_of(
            &message(
                &["Content-Type: text/plain; charset=utf-8"],
                &[&addresses(many)],
            ),
            Viewing::plainly(),
        )
    };

    let all = shown(MOST_ELEMENTS);
    assert_eq!(all.links.len(), MOST_ELEMENTS);

    let more = shown(MOST_ELEMENTS + 5);
    assert_eq!(more.links.len(), MOST_ELEMENTS);
    assert_eq!(more.html.matches("<a href=").count(), MOST_ELEMENTS);
    // The rest are there as they were written.
    assert!(more
        .html
        .contains(&format!("example.com/{}", MOST_ELEMENTS + 4)));
    assert!(!more.truncated);
}

#[test]
fn the_text_of_a_message_offers_its_addresses_as_links_too() {
    let raw = message(
        &[
            "From: zeta@example.com",
            "Subject: Both",
            "MIME-Version: 1.0",
            "Content-Type: multipart/alternative; boundary=\"between\"",
        ],
        &[
            "--between",
            "Content-Type: text/plain; charset=utf-8",
            "",
            "See https://example.com/written.",
            "--between",
            "Content-Type: text/html; charset=utf-8",
            "",
            "<p>See <a href=\"https://example.com/marked\">this</a>.</p>",
            "--between--",
        ],
    );

    let text = body_of(
        &raw,
        Viewing {
            form: BodyForm::Text,
            pictures: Pictures::Blocked,
        },
    );

    assert_eq!(text.kind, BodyKind::PlainText);
    assert_eq!(
        text.links
            .iter()
            .map(|link| link.url.as_str())
            .collect::<Vec<_>>(),
        ["https://example.com/written"]
    );
}

#[test]
fn the_source_shows_its_addresses_as_the_text_they_are() {
    // The source is the message as it arrived, and an address in it is part of what arrived.
    let raw = message(
        &[
            "From: zeta@example.com",
            "Subject: A link",
            "Content-Type: text/plain; charset=utf-8",
        ],
        &["Read https://example.com/a now."],
    );

    let source = body_of(
        &raw,
        Viewing {
            form: BodyForm::Source,
            pictures: Pictures::Blocked,
        },
    );

    assert!(source.links.is_empty());
    assert!(!source.html.contains("<a "), "{}", source.html);
    assert!(source.html.contains("https://example.com/a"));
}

#[test]
fn an_address_folded_across_lines_is_read_as_the_address_that_was_written() {
    // Mail folds. A long address arrives wrapped, and what the parser hands over has the break and
    // the next line's indent inside it. Sent as it stands, no host answers -- and the reader was
    // told the picture could not be fetched, about one nobody had ever asked for correctly.
    let raw = html_message(&[
        "<p>Look</p>",
        "<img src=\"https://pictures.example.com/very/long/path/",
        "picture.png\">",
        "<a href=\"https://example.com/very/long/path/",
        "page\">read on</a>",
    ]);

    let shown = body_of(
        &raw,
        Viewing {
            form: BodyForm::Sent,
            pictures: Pictures::Shown,
        },
    );

    assert_eq!(shown.remote.len(), 1, "the picture was not even recognised");
    assert_eq!(
        shown.remote[0].url, "https://pictures.example.com/very/long/path/picture.png",
        "the address still carries what the wrapping put in it"
    );
    assert_eq!(shown.links.len(), 1, "the link was not recognised");
    assert_eq!(
        shown.links[0].url, "https://example.com/very/long/path/page",
        "a person would be asked about an address nobody wrote"
    );
}
