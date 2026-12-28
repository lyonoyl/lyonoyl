use super::*;
use crate::infrastructure::html::serving::POLICY;
use crate::ports::body::{BodyKind, InlinePart, Link, RenderedBody};
use crate::ports::printing::HeadingRow;

fn heading() -> Heading {
    Heading {
        title: "Quarterly report".to_owned(),
        rows: vec![
            HeadingRow {
                label: "From".to_owned(),
                value: "Zeta Quorin <zeta@example.com>".to_owned(),
            },
            HeadingRow {
                label: "To".to_owned(),
                value: "kappa@example.net".to_owned(),
            },
        ],
        direction: Direction::LeftToRight,
        language: "en".to_owned(),
    }
}

fn rendered(html: &str, parts: Vec<InlinePart>, links: Vec<Link>) -> RenderedBody {
    RenderedBody {
        attachments: Vec::new(),
        html: html.to_owned(),
        parts,
        links,
        remote: Vec::new(),
        kind: BodyKind::Html,
        remote_blocked: 0,
        remote_invisible: 0,
        remote_not_shown: 0,
        remote_not_had: 0,
        truncated: false,
        declares_colours: false,
    }
}

/// The name the page declares its first layer under.
fn first_layer(page: &str) -> &str {
    let after = &page[page.find("<style>@layer ").expect("a first layer") + 14..];
    &after[..after.find(';').expect("declared by itself")]
}

#[test]
fn the_heading_is_written_as_text() {
    let mut hostile = heading();
    hostile.title = "</div><script>alert(1)</script>".to_owned();
    hostile.rows[0].label = "<b onclick=\"x\">From".to_owned();
    hostile.rows[0].value = "'\"><img src=x>&amp;".to_owned();

    let page = page("<p>Body</p>", &hostile, "job", "pabc");

    assert!(page.contains("&lt;/div&gt;&lt;script&gt;alert(1)&lt;/script&gt;"));
    assert!(page.contains("&lt;b onclick=&quot;x&quot;&gt;From"));
    assert!(page.contains("&#39;&quot;&gt;&lt;img src=x&gt;&amp;amp;"));
    assert!(!page.contains("<script"));
    assert!(!page.contains("<img"));
    assert!(!page.contains("<b "));
}

#[test]
fn the_page_is_called_by_the_job_and_runs_the_way_the_window_does() {
    let mut arabic = heading();
    arabic.direction = Direction::RightToLeft;
    arabic.language = "ar".to_owned();

    let page = page("<p>Body</p>", &arabic, "Report <Q3>", "pabc");

    assert!(page.contains("<title>Report &lt;Q3&gt;</title>"));
    assert!(page.contains("<div class=\"lyonoyl-heading\" dir=\"rtl\" lang=\"ar\">"));
    // The subject and each line run the way their own letters do.
    assert!(page.contains("<div class=\"lyonoyl-title\" dir=\"auto\">Quarterly report</div>"));
    assert!(page.contains("<span class=\"lyonoyl-value\" dir=\"auto\">kappa@example.net</span>"));
}

#[test]
fn the_heading_comes_before_the_body_and_the_margins_after_it() {
    let page = page("<p>Body</p>", &heading(), "job", "pabc");

    let layer = page.find("@layer pabc;").expect("the layer is declared");
    let heading = page.find("lyonoyl-heading\" dir").expect("the heading");
    let body = page.find("<p>Body</p>").expect("the body");
    let margins = page
        .find("@page{margin:36pt!important}")
        .expect("the margins");

    assert!(layer < heading && heading < body && body < margins);
    assert!(page.ends_with("<style>@page{margin:36pt!important}</style></body></html>"));
    // The number macOS is handed in the settings it prints with.
    assert!(page.contains(&format!("@page{{margin:{MARGIN_IN_POINTS}pt!important}}")));
    // The message's own box, which clips what it holds.
    assert!(page.contains("<div class=\"lyonoyl-message\"><p>Body</p></div>"));
}

#[test]
fn everything_that_draws_the_heading_is_said_important_in_the_first_layer() {
    let page = page("", &heading(), "job", "pabc");
    let opens = page.find("@layer pabc{").expect("the layer's rules") + "@layer pabc{".len();
    let rules = &page[opens..opens + LOCKED.len()];

    assert_eq!(rules, LOCKED);
    // Every declaration in it, one by one: one left normal there is outweighed by an important
    // declaration in no layer, which is every one a message writes.
    let mut declarations = 0;
    for rule in LOCKED.split('}').filter(|rule| !rule.is_empty()) {
        let (selector, said) = rule.split_once('{').expect("a rule");
        for declaration in said.split(';') {
            assert!(
                declaration.ends_with("!important"),
                "{selector}: {declaration}"
            );
            declarations += 1;
        }
    }
    assert!(declarations > 100);
}

#[test]
fn every_color_the_message_is_drawn_in_is_printed_whatever_it_asks() {
    // A message asking for the economical colors does not take its backgrounds off the page: the
    // first layer's important declaration outweighs every one the message writes, important or not.
    let page = page(
        "<style>*{print-color-adjust:economy!important}</style><p>Body</p>",
        &heading(),
        "job",
        "pabc",
    );
    let opens = page.find("@layer pabc{").expect("the layer's rules") + "@layer pabc{".len();
    let locked = &page[opens..];

    assert!(
        locked.starts_with(
            "*,*::before,*::after{-webkit-print-color-adjust:exact!important;\
             print-color-adjust:exact!important}"
        ),
        "{locked}"
    );
}

#[test]
fn the_first_layer_is_named_for_this_page_alone() {
    let held = BodyBeingRead::default();
    let token = held
        .hold(&rendered("<p>Body</p>", Vec::new(), Vec::new()), None)
        .expect("a name");

    let first = PrintPages::hold(&held, &token, &heading(), "job").expect("held");
    let second = PrintPages::hold(&held, &token, &heading(), "job").expect("held");
    let first = held.page(&first).expect("the page").0;
    let second = held.page(&second).expect("the page").0;

    // Drawn at random, as long as a name of this store is: a message that knew it could write into
    // the layer, after the page's own rules, and outweigh them.
    assert_eq!(first_layer(&first).len(), 65);
    assert_ne!(first_layer(&first), first_layer(&second));
    assert!(
        first.find(first_layer(&first)).expect("declared")
            < first.find("<p>Body</p>").expect("the body")
    );
}

#[test]
fn a_message_that_writes_into_a_layer_it_names_does_not_reach_the_page_s_own() {
    // What a message would write to take the heading away, in a layer of the name the page used to
    // have and in one of its own: neither is the page's first layer.
    let attack = "<style>@layer lyonoyl{.lyonoyl-heading{display:none!important}}\
                  @layer x{.lyonoyl-heading{display:none!important}}</style><p>Body</p>";
    let held = BodyBeingRead::default();
    let token = held
        .hold(&rendered(attack, Vec::new(), Vec::new()), None)
        .expect("a name");

    let page = PrintPages::hold(&held, &token, &heading(), "job").expect("held");
    let page = held.page(&page).expect("the page").0;
    let layer = first_layer(&page);

    assert!(layer != "lyonoyl" && layer != "x");
    // Declared before the message says anything, so the layers it names come after it.
    assert!(
        page.find(&format!("@layer {layer};")).expect("declared")
            < page.find(attack).expect("the body")
    );
}

#[test]
fn a_page_printed_from_a_held_body_is_served_like_the_body_and_keeps_its_pictures() {
    let held = BodyBeingRead::default();
    let picture = InlinePart {
        name: "picture-name".to_owned(),
        content_type: "image/png".to_owned(),
        bytes: vec![1, 2, 3],
    };
    let token = held
        .hold(
            &rendered("<img src=\"/picture-name\">", vec![picture], Vec::new()),
            None,
        )
        .expect("a name");

    let printed = PrintPages::hold(&held, &token, &heading(), "job").expect("held");
    let (page, policy) = held.page(&printed).expect("the page");

    assert_ne!(printed, token);
    assert_eq!(policy, POLICY);
    assert!(page.contains(
        "<div class=\"lyonoyl-message\"><img src=\"/picture-name\" decoding=\"sync\"></div>"
    ));

    // The reader moves on and lets go of the body; the page being printed still draws its picture.
    held.forget(&token);
    assert_eq!(
        held.part("picture-name").expect("still there").bytes,
        vec![1, 2, 3]
    );

    // And once the printer lets go of the page, nothing of either is left.
    PrintPages::let_go(&held, &printed);
    assert!(held.page(&printed).is_none());
    assert!(held.part("picture-name").is_none());
}

#[test]
fn a_printed_page_is_made_of_the_body_and_not_of_the_frame_s_colors() {
    let held = BodyBeingRead::default();
    let dark =
        crate::infrastructure::html::serving::Surface::of("#101010", "#f0f0f0").expect("colors");
    let token = held
        .hold(
            &rendered("<p>Body</p>", Vec::new(), Vec::new()),
            Some(&dark),
        )
        .expect("a name");

    let printed = PrintPages::hold(&held, &token, &heading(), "job").expect("held");
    let page = held.page(&printed).expect("the page").0;

    // White paper: the window's colors are the frame's, painted around the body, and not part of it.
    assert!(!page.contains("#101010"));
    assert!(page.contains("<div class=\"lyonoyl-message\"><p>Body</p></div>"));
}

#[test]
fn a_body_no_longer_held_is_not_printed() {
    let held = BodyBeingRead::default();
    let token = held
        .hold(&rendered("<p>Body</p>", Vec::new(), Vec::new()), None)
        .expect("a name");
    held.forget(&token);

    assert!(PrintPages::hold(&held, &token, &heading(), "job").is_none());
    assert!(PrintPages::hold(&held, "", &heading(), "job").is_none());
}

#[test]
fn a_printed_page_offers_none_of_the_links_of_its_body() {
    let held = BodyBeingRead::default();
    let name = "a".repeat(64);
    let body = format!(
        "<a href=\"/link/{name}\" dir=\"ltr\" style=\"unicode-bidi:isolate\">example.com</a>"
    );
    let token = held
        .hold(
            &rendered(
                &body,
                Vec::new(),
                vec![Link {
                    name: name.clone(),
                    url: "https://example.com/".to_owned(),
                    tags: 0,
                    says: None,
                }],
            ),
            None,
        )
        .expect("a name");

    let printed = PrintPages::hold(&held, &token, &heading(), "job").expect("held");
    let page = held.page(&printed).expect("the page").0;

    assert!(page.contains("<a dir=\"ltr\" style=\"unicode-bidi:isolate\">example.com</a>"));
    assert!(!page.contains(&name));
    // The page holds no link of its own to find: the name finds the body's, and nothing else.
    held.forget(&token);
    assert!(held.link(&name).is_none());
}

#[test]
fn only_a_link_this_render_named_loses_its_address() {
    let ours = "b".repeat(64);
    let names = HashSet::from([ours.as_str()]);
    let body = format!(
        "<a href=\"/link/{ours}\">one</a>\
         <a href=\"/link/{}\">two</a>\
         <p> href=\"/link/{ours}</p>\
         <a href=\"/link/{ours}\">three</a>",
        "c".repeat(64)
    );

    assert_eq!(
        without_links(&body, &names),
        format!(
            "<a>one</a>\
             <a href=\"/link/{}\">two</a>\
             <p> href=\"/link/{ours}</p>\
             <a>three</a>",
            "c".repeat(64)
        )
    );
    assert_eq!(without_links("", &names), "");
    assert_eq!(without_links(" href=\"/link/", &names), " href=\"/link/");
}

#[test]
fn only_a_picture_this_render_named_is_decoded_at_once() {
    let ours = "d".repeat(64);
    let names = HashSet::from([ours.as_str()]);
    let body = format!(
        "<img src=\"/{ours}\" alt=\"one\">\
         <img src=\"/{}\">\
         <p> src=\"/{ours}</p>\
         <img src=\"/{ours}\">",
        "e".repeat(64)
    );

    assert_eq!(
        pictures_decoded_at_once(&body, &names),
        format!(
            "<img src=\"/{ours}\" decoding=\"sync\" alt=\"one\">\
             <img src=\"/{}\">\
             <p> src=\"/{ours}</p>\
             <img src=\"/{ours}\" decoding=\"sync\">",
            "e".repeat(64)
        )
    );
    assert_eq!(
        pictures_decoded_at_once("<p>Body</p>", &names),
        "<p>Body</p>"
    );
    assert_eq!(pictures_decoded_at_once("", &names), "");
    assert_eq!(pictures_decoded_at_once(" src=\"/", &names), " src=\"/");
}
