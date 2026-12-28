use super::*;
use crate::infrastructure::html::tests::corpus;
use crate::ports::body::{Link, RemotePicture};

/// Whether asking this panics, which is how a broken promise is said.
fn refused(asked: impl FnOnce() + std::panic::UnwindSafe) -> bool {
    std::panic::catch_unwind(asked).is_err()
}

fn drawn(html: &str) -> RenderedBody {
    RenderedBody {
        html: html.to_owned(),
        ..RenderedBody::nothing()
    }
}

#[test]
fn every_message_in_the_corpus_is_read_as_promised() {
    for (_, raw) in corpus() {
        a_message(&raw);
        a_listing(&raw);
    }
}

#[test]
fn a_message_cut_anywhere_is_read_as_promised() {
    // A message arrives cut: a connection ends, a server hands over a part of one. Every length is
    // too many to ask in a test, so the cuts fall a prime apart, which lands them in every header,
    // boundary and encoding sooner or later.
    for (_, raw) in corpus() {
        for end in (1..raw.len().min(4_096)).step_by(211) {
            a_message(&raw[..end]);
            a_listing(&raw[..end]);
        }
    }
}

#[test]
fn markup_with_nothing_around_it_is_read_as_promised() {
    for html in [
        "",
        "<p>The words.</p>",
        "<p>The words",
        "<a href=\"https://example.com/\">x</a><img src=\"https://example.com/a.png\">",
        "<table><p>x<td><style>p{color:red}</style><b><p>y</b>z",
        "<svg><style><a title=\"</style><img src onerror=1>\"></svg>",
        "<math><mtext><table><mglyph><style><!--</style><img src onerror=1>-->",
        "<p style=\"background:url(https://example.com/a.png);width:expression(1)\">x</p>",
        "<img src=\"https://example.com/a.gif\" width=\"1\" height=\"1\"><div style=\"display:none\">\
         <img src=\"//example.com/b.png\"><p style=\"background:url(//example.com/c.png)\">x</div>\
         <img src=\"https://example.com/b.png\"><img src=\"ftp://example.com/d.png\">",
        "<style>@import url(https://example.com/a.css);p{background:url(https://example.com/a.png)}\
         @media(min-width:9px){p{background:url(data:image/gif;base64,R0lGODlhAQABAAAAACw=)}}</style>\
         <p>x</p>",
        "<style>@media(width:9javascript:px){p{color:red}}@media url(x){p{margin:0}}</style><p>x</p>",
    ] {
        a_markup(html);
    }
}

#[test]
fn links_are_read_as_promised() {
    for written in [
        "https://example.com/a?b=c#d",
        "https://good.example\\@evil.example/",
        "HTTP://EXAMPLE.COM:80/%2e%2e/x",
        "javascript:alert(1)",
        "see www.example.com, and https://example.com/.",
        "write to zeta@example.com or <mailto:kappa@example.net>",
        "mailto:zeta@example.com?subject=Hi%0D%0ABcc:kappa@example.net&body=a%0Db",
        "mailto:%22Zeta%20Quorin%22%20%3Czeta@example.com%3E,kappa@example.net?cc=sigma@example.org",
        "mailto:zeta%E2%80%AE@example.com?subject=%E2%80%AEtxt",
        "",
    ] {
        a_link(written);
    }
}

#[test]
fn a_page_that_breaks_a_promise_is_refused() {
    let elsewhere = "https://elsewhere.invalid/x.png";
    let unheld = "0".repeat(64);

    for html in [
        "<script>1</script>".to_owned(),
        "<iframe></iframe>".to_owned(),
        "<svg></svg>".to_owned(),
        "<p onclick=\"1\">x</p>".to_owned(),
        "<p id=\"x\">x</p>".to_owned(),
        "<!-- x -->".to_owned(),
        format!("<a href=\"{elsewhere}\">x</a>"),
        // The right shape, and a name nothing here holds.
        format!("<a href=\"/link/{unheld}\">x</a>"),
        format!("<img src=\"/{unheld}\">"),
        format!("<img src=\"{elsewhere}\">"),
        format!("<p style=\"background:url({elsewhere})\">x</p>"),
        format!("<p style=\"background:url(/{unheld})\">x</p>"),
        "<p style=\"background:u\\72l(x)\">x</p>".to_owned(),
        format!("<style>p{{background:url({elsewhere})}}</style>"),
        format!("<style>@media print{{p{{background:url(/{unheld})}}}}</style>"),
        format!("<style>@import \"{elsewhere}\";</style>"),
        "<style>@font-face{font-family:x}</style>".to_owned(),
        "<style>p{background:u\\72l(x)}</style>".to_owned(),
        "<style>@media \\70rint{p{color:red}}</style>".to_owned(),
        "<style>p{color:red}@</style>".to_owned(),
        // Never closed, so the page's own last stylesheet is text inside this one.
        "<style>p{}".to_owned(),
    ] {
        assert!(refused(|| a_body(&drawn(&html))), "{html} was let through");
    }
}

#[test]
fn a_page_that_keeps_every_promise_is_not_refused() {
    let name = "a".repeat(64);
    let picture = "b".repeat(64);
    let body = RenderedBody {
        links: vec![Link {
            name: name.clone(),
            url: "https://example.com/".to_owned(),
            tags: 0,
            says: None,
        }],
        remote: vec![RemotePicture {
            name: picture.clone(),
            url: "https://example.com/a.png".to_owned(),
        }],
        ..drawn(&format!(
            "<style>p{{color:red}}@media (min-width:9px){{p{{background:url(/{picture})}}}}</style>\
             <p title=\"onclick=1\" style=\"margin:0;background:url(/{picture})\">\
             <a href=\"/link/{name}\" rel=\"noopener noreferrer\">x</a></p>"
        ))
    };

    a_body(&body);
}

#[test]
fn a_link_that_opens_something_else_or_carries_a_tag_is_refused() {
    for url in [
        "file:///etc/hosts",
        "https://EXAMPLE.com",
        "no address",
        "https://example.com/?utm_source=letter",
    ] {
        let body = RenderedBody {
            links: vec![Link {
                name: "a".repeat(64),
                url: url.to_owned(),
                tags: 0,
                says: None,
            }],
            ..RenderedBody::nothing()
        };
        assert!(refused(|| a_body(&body)), "{url} was let through");
    }
}

#[test]
fn a_link_that_names_a_site_nobody_can_read_is_refused() {
    let naming = |says: &str| RenderedBody {
        links: vec![Link {
            name: "a".repeat(64),
            url: "https://example.com/".to_owned(),
            tags: 0,
            says: Some(says.to_owned()),
        }],
        ..RenderedBody::nothing()
    };

    for says in ["", "example.net now", "example\u{202E}ten.net"] {
        assert!(
            refused(|| a_body(&naming(says))),
            "{says:?} was let through"
        );
    }
    a_body(&naming("example.net"));
}

#[test]
fn a_file_name_that_leads_somewhere_is_refused() {
    for name in [
        "",
        " ",
        ".hidden",
        "ends.",
        "a/b",
        "a\\b",
        "a:b",
        "a\u{0}b",
        "holiday\u{202E}gnp.exe",
    ] {
        assert!(refused(|| a_file_name(name)), "{name:?} was let through");
    }
    a_file_name("report 1.0.pdf");
}

#[test]
fn a_page_larger_than_is_drawn_is_refused() {
    let page = |html: String| RenderedBody {
        kind: BodyKind::Html,
        ..drawn(&html)
    };

    a_body(&page("<b></b>".repeat(MOST_ELEMENTS)));
    let nested = |levels| "<div>".repeat(levels) + &"</div>".repeat(levels);
    a_body(&page(nested(DEEPEST_NESTING)));
    for more in [
        "<b></b>".repeat(MOST_ELEMENTS + 1),
        nested(DEEPEST_NESTING + 1),
    ] {
        assert!(refused(|| a_body(&page(more))));
    }
}

#[test]
fn a_picture_fetched_for_no_place_on_the_page_is_refused() {
    let fetched = |html: &str| RenderedBody {
        remote: vec![RemotePicture {
            name: "a".repeat(64),
            url: "https://example.com/a.png".to_owned(),
        }],
        ..drawn(html)
    };

    a_body(&fetched(&format!("<img src=\"/{}\">", "a".repeat(64))));
    assert!(refused(|| a_body(&fetched("<p>x</p>"))));
}

#[test]
fn a_message_that_says_something_else_of_its_pictures_once_they_are_asked_for_is_refused() {
    let told = |to_load: usize, blocked, invisible| RenderedBody {
        kind: BodyKind::Html,
        remote: vec![
            RemotePicture {
                name: "a".repeat(64),
                url: "https://example.com/a.png".to_owned(),
            };
            to_load
        ],
        remote_blocked: blocked,
        remote_invisible: invisible,
        ..RenderedBody::nothing()
    };

    the_same_pictures(&told(0, 3, 1), &told(2, 1, 1));
    for (waiting, asked_for) in [
        // One fetched unasked, one that was not said to wait, and one that was invisible until then.
        (told(1, 2, 1), told(2, 1, 1)),
        (told(0, 3, 1), told(3, 1, 1)),
        (told(0, 3, 1), told(3, 0, 0)),
    ] {
        assert!(refused(|| the_same_pictures(&waiting, &asked_for)));
    }
}
