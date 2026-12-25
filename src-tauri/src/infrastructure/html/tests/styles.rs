//! What a message may say about how it looks.

use super::*;
use crate::infrastructure::html::cleaning::places_taken;
use crate::infrastructure::html::styles::stylesheets;
use crate::infrastructure::html::styles::styling;
use crate::infrastructure::html::styles::styling::plain_value;

#[test]
fn a_message_may_say_how_it_looks() {
    // A newsletter is written in inline styles. Cutting them shows the reader something other
    // than what was written — and inside a frame with no network and no script, the reasons
    // CSS is usually cut do not apply.
    let raw = html_message(&[
        "<div style=\"background-color:#ffffff;padding:24px;border-radius:12px\">",
        "<p style=\"color:#111318;font-size:22px;font-weight:600\">A heading</p>",
        "</div>",
    ]);

    let rendered = body_of(&raw, Viewing::plainly());

    assert!(rendered.html.contains("background-color:#ffffff"));
    assert!(rendered.html.contains("padding:24px"));
    assert!(rendered.html.contains("font-weight:600"));
    nothing_that_runs(&rendered.html, "styled");
}

#[test]
fn what_the_sender_hid_stays_hidden() {
    // A preheader is written to be read by the list and not by the reader. Dropping the
    // declaration that hides it puts a line on screen that nobody wrote to be seen.
    let raw = html_message(&[
        "<div style=\"display:none;max-height:0;overflow:hidden\">The preheader.</div>",
        "<p>The message.</p>",
    ]);

    let rendered = body_of(&raw, Viewing::plainly());

    assert!(rendered.html.contains("display:none"), "{}", rendered.html);
}

#[test]
fn a_declaration_that_fetches_or_runs_is_dropped_and_the_rest_is_kept() {
    let raw = html_message(&[
            "<p style=\"color:#111;background:url('https://tracker.example.net/p.png');padding:8px\">Text</p>",
        ]);

    let rendered = body_of(&raw, Viewing::plainly());

    assert!(rendered.html.contains("color:#111"));
    assert!(rendered.html.contains("padding:8px"));
    assert!(!rendered.html.contains("tracker"), "{}", rendered.html);
    nothing_that_runs(&rendered.html, "url in style");
}

/// What `filtered_style` keeps, with nothing to serve.
///
/// Every address is answered "never arriving", so what comes back is the filter's own decision
/// rather than what a fetch would have put there.
fn kept_style(style: &str) -> Option<String> {
    styling::filtered_style(style, |_| styling::ThePicture::NeverArriving).0
}

#[test]
fn a_declaration_is_what_the_engine_takes_for_one() {
    // Whoever counts brackets inside quotes takes the first of these for one declaration about
    // letters, and the engine for three, the second of which puts a box over the message.
    for (written, passed_on) in [
        (
            "font-family:\"(\";position:fixed;font-family:\")\"",
            "font-family:\"(\";font-family:\")\"",
        ),
        (
            "font-family:\"a;b\";color:red",
            "font-family:\"a;b\";color:red",
        ),
        ("font-family:'it\";color:red", ""),
        ("font-family:'a\n;color:red", "color:red"),
        ("font-family:'a\nb'", ""),
        (
            "background:url(it's.png);color:red",
            "background:none;color:red",
        ),
        (
            "background:url(\"a(b.png\");color:red",
            "background:none;color:red",
        ),
        ("width:calc(1px;color:red", ""),
        ("width:1px);color:red", "color:red"),
        ("color:red}p{color:red", ""),
        ("color:red!important", "color:red!important"),
        ("color:red ! IMPORTANT", "color:red ! IMPORTANT"),
        ("color:red!x", ""),
    ] {
        assert_eq!(
            kept_style(written).unwrap_or_default(),
            passed_on,
            "of {written}"
        );
    }
}

#[test]
fn what_is_worked_out_again_for_every_box_around_it_is_not_passed_on() {
    for value in [
        "display:grid",
        "display:Inline-Grid!important",
        "display:inline grid",
        "display:var(--box,grid)",
        "height:-webkit-fill-available",
        "min-height:stretch!important",
        "max-height:-moz-available",
    ] {
        assert_eq!(kept_style(value), None, "kept: {value}");
    }

    for value in [
        "height:100%",
        "height:calc(100% - 1px)",
        "max-height:none",
        "width:-webkit-fill-available",
        "width:calc((100% - 20px) / 2)",
        "display:inline-block",
        "display:inline-flex",
        "color:var(--text,rgb(1,2,3))",
        "margin:0 -5px",
        "font-family:\"Name (Two)\",Arial",
        "background-image:linear-gradient(to right,red,rgba(0,0,0,.5))",
    ] {
        assert_eq!(kept_style(value).as_deref(), Some(value));
    }
}

#[test]
fn a_float_says_itself_which_side_it_is_on() {
    for value in [
        "float:inherit",
        "float:inline-start",
        "float:var(--side,left)",
    ] {
        assert_eq!(kept_style(value), None, "kept: {value}");
    }
}

#[test]
fn a_cell_takes_the_columns_and_rows_a_browser_would_give_it() {
    for (written, taken) in [
        ("3", Some(3)),
        (" 2", Some(2)),
        ("007", Some(7)),
        ("100%", Some(100)),
        ("1000", Some(1_000)),
        ("65534", Some(1_000)),
        ("99999999999999999999", Some(1_000)),
        ("0", None),
        ("-1", None),
        ("", None),
        ("two", None),
    ] {
        assert_eq!(places_taken(written), taken, "of {written:?}");
    }

    let shown = body_of(
        &html_message(&["<table><tr><td colspan=\"100%\" rowspan=\"0\">x</td></tr></table>"]),
        Viewing::plainly(),
    );
    assert!(
        shown.html.contains("<td colspan=\"100\">x"),
        "{}",
        shown.html
    );
}

#[test]
fn the_shapes_that_make_a_declaration_something_else_are_refused() {
    for value in [
        "width:expression(alert(1))",
        "color:attr(title type(*))",
        "behavior:url(#default#time2)",
        "-moz-binding:url(http://example.net/x.xml)",
        "background:image-set('https://example.net/a.png')",
        "color:\\75rl(https://example.net/a.png)",
        "font-family:'</style><script>alert(1)</script>'",
    ] {
        assert_eq!(kept_style(value), None, "kept: {value}");
    }
}

#[test]
fn a_fragment_that_is_not_a_declaration_is_dropped_and_carries_nothing_with_it() {
    // A comment in a declaration list hides what follows it from whoever reads the list. What
    // is written out here is rebuilt from declarations this build recognised, so the comment
    // is not among them — and what follows it is judged on its own, not on where it sat.
    let kept = kept_style("color:red;/*;padding:8px").expect("something is kept");

    assert_eq!(kept, "color:red;padding:8px");
    assert!(!kept.contains("/*"), "a comment reached the output: {kept}");
}

#[test]
fn a_property_this_build_does_not_know_is_not_passed_on() {
    // Everything kept describes text, spacing, colour or the size of a box. What is left out
    // is what makes a frame behave unlike a document.
    for value in [
        "position:fixed;top:0",
        "animation:spin 1s infinite",
        "content:'x'",
        "pointer-events:none",
        "z-index:99999",
        "transform:scale(40)",
    ] {
        assert_eq!(kept_style(value), None, "kept: {value}");
    }
}

#[test]
fn a_declaration_list_longer_than_anyone_writes_is_dropped_whole() {
    let long = "color:red;".repeat(400);

    assert!(long.len() > styling::LONGEST_STYLE);
    assert_eq!(kept_style(&long), None);
}

#[test]
fn what_is_kept_is_written_out_again_rather_than_trimmed() {
    // Whatever shape the message wrote it in is gone: the property is lowercased, the spacing
    // is this build's, and nothing between the declarations survives.
    let kept = kept_style("  COLOR : #Fff ;  padding:8px  ").expect("both are kept");

    assert_eq!(kept, "color:#Fff;padding:8px");
}

#[test]
fn the_attributes_that_predate_css_carry_numbers_and_nothing_else() {
    assert_eq!(plain_value("600"), Some("600".to_owned()));
    assert_eq!(plain_value("100%"), Some("100%".to_owned()));
    assert_eq!(plain_value("#f2f3f5"), Some("#f2f3f5".to_owned()));
    assert_eq!(plain_value("center"), Some("center".to_owned()));

    assert_eq!(plain_value("600\" onload=\"alert(1)"), None);
    assert_eq!(plain_value("url(https://example.net/a.png)"), None);
    assert_eq!(plain_value(&"9".repeat(64)), None);
    assert_eq!(plain_value(""), None);
}

#[test]
fn a_presentational_attribute_carrying_something_else_is_dropped() {
    // The value is escaped on the way out, so this is not the boundary — it is the layer that
    // means the boundary never has to hold. What a `width` may carry is a number.
    let raw = html_message(&[
        "<table width=\"url('https://tracker.example.net/a.png')\">",
        "<tr><td colspan=\"2\">A cell</td></tr>",
        "</table>",
    ]);

    let rendered = body_of(&raw, Viewing::plainly());

    assert!(!rendered.html.contains("tracker"), "{}", rendered.html);
    assert!(
        rendered.html.contains("colspan=\"2\""),
        "the plain one was dropped too"
    );
    nothing_that_runs(&rendered.html, "junk width");
}

#[test]
fn a_table_written_the_old_way_keeps_its_shape() {
    let raw = html_message(&[
        "<table width=\"600\" cellpadding=\"0\" bgcolor=\"#ffffff\">",
        "<tr valign=\"top\"><td width=\"50%\" align=\"center\">One</td></tr>",
        "</table>",
    ]);

    let rendered = body_of(&raw, Viewing::plainly());

    assert!(rendered.html.contains("width=\"600\""));
    assert!(rendered.html.contains("bgcolor=\"#ffffff\""));
    assert!(rendered.html.contains("align=\"center\""));
    nothing_that_runs(&rendered.html, "old table");
}

#[test]
fn a_message_that_paints_itself_is_known_by_its_tags_and_its_styles() {
    for painting in [
        r##"<p style="color: #ffffff">Hi</p>"##,
        r##"<div style="background-color: #000000">Hi</div>"##,
        r##"<table bgcolor="#000000"><tbody><tr><td>Hi</td></tr></tbody></table>"##,
        r##"<body text="#ffffff">Hi</body>"##,
        "<style>p { color: red }</style><p>Hi</p>",
        "<STYLE>p { background: black }</STYLE><p>Hi</p>",
        r##"<a title="a > b" style="color: red">Hi</a>"##,
    ] {
        assert!(
            names_a_colour(painting),
            "taken for a message without colours: {painting}"
        );
    }
}

#[test]
fn words_about_colour_do_not_make_a_message_paint_itself() {
    // A message that names no colour is drawn on the window's own surface; taken for one that
    // does, a letter about a favourite colour is a white page in a dark window.
    let typed = typed::markup("Favourite color: blue\nhttps://wa.me/1?text=hi");
    for words in [
        "<p>Favourite color: blue</p>",
        "<p>Write on https://wa.me/1?text=hi</p>",
        r##"<p style="border-color: #cccccc">background: none of it</p>"##,
        r##"<a href="https://wa.me/1?text=hi">wa.me</a>"##,
        "<style>p { margin: 0 }</style><p>color: everywhere</p>",
        typed.as_str(),
    ] {
        assert!(
            !names_a_colour(words),
            "taken for a message painting itself: {words}"
        );
    }
}

#[test]
fn a_message_keeps_the_rules_of_its_stylesheet_that_do_anything() {
    // Without them it is shown as something other than what was written. A rule about a class does
    // nothing, since no class is left on anything, and a sheet of nothing else goes with its tags.
    for (where_it_is, raw) in [
        (
            "in the head, where a message puts it",
            "<html><head><style>p{border-radius:5px}.card{margin:0}</style></head><body><p class=\"card\">Text</p></body></html>",
        ),
        (
            "in the body",
            "<html><body><style>.card{margin:0}</style><style>p{border-radius:5px}</style><p>Text</p></body></html>",
        ),
    ] {
        let shown = body_of(
            &html_message(&[raw]),
            Viewing {
                form: BodyForm::Sent,
                pictures: Pictures::Blocked,
            },
        );

        assert!(
            shown
                .html
                .contains("<style>p{border-radius:5px}</style><p>Text</p>")
                && shown.html.matches("<style").count() == 1,
            "{where_it_is}: {}",
            shown.html
        );
    }
}

#[test]
fn a_stylesheet_cannot_carry_anything_that_runs() {
    // The element holds raw text, so the question is whether a message can close it early and put
    // something else after. It cannot: the parser decides where it ends, and what follows is
    // cleaned like anything else.
    for raw in [
        "<style>a{}</style ><script>alert(1)</script><p>T</p>",
        "<style>a{content:'</style><script>alert(1)</script>'}</style><p>T</p>",
        "<style>@import 'x';</style><script>alert(1)</script><p>T</p>",
        "<template><style>x{}</style></template><p>T</p>",
        "<style onload=\"alert(1)\">a{}</style><p>T</p>",
    ] {
        let shown = body_of(
            &html_message(&[raw]),
            Viewing {
                form: BodyForm::Sent,
                pictures: Pictures::Blocked,
            },
        );

        nothing_that_runs(&shown.html, raw);
        assert!(
            !shown.html.contains("alert"),
            "something that runs survived: {}",
            shown.html
        );
    }
}

#[test]
fn the_only_url_a_style_may_carry_is_a_name_this_build_minted() {
    // The rewriting takes every address out and puts a name in its place. This is the rule that
    // holds when the rewriting did not happen — a shape it did not recognise, or a property that
    // draws nothing and is therefore never rewritten — and it is the whole of what stops a style
    // fetching anything: the one form allowed is `url(/` and sixty-four hex characters, which a
    // message cannot spell.
    let ours = "0".repeat(64);
    assert!(
        kept_style(&format!("background-image:url(/{ours})")).is_some(),
        "a name this build minted was refused"
    );

    for spelled in [
        // A property that draws nothing is never rewritten, so the address arrives here as the
        // message wrote it and this is what refuses it.
        "list-style:url(https://elsewhere.invalid/dot.png)",
        // A drawing property whose value this build cannot read as a token: nothing was taken out,
        // so what is left has to be refused whole.
        "background-image:url(https://elsewhere.invalid/logo.png",
        "background-image:url(\"https://elsewhere.invalid/logo.png",
        "background-image:url(\\68 ttps://elsewhere.invalid/logo.png)",
        // A name of the right shape is still not a name of ours. This one reaches the filter with
        // nothing rewritten because the property is not one that draws.
        "list-style:url(/00000000000000000000000000000000000000000000000000000000000000000)",
        "list-style:url(/not-hex-and-far-too-short)",
    ] {
        assert!(kept_style(spelled).is_none(), "{spelled} was let through");
    }

    // And where the rewriting did happen, what it wrote is a name or nothing — never the address.
    for spelled in [
        "background-image:url(https://elsewhere.invalid/logo.png)",
        "background-image:url(//elsewhere.invalid/logo.png)",
        "background:#fff url(https://elsewhere.invalid/x.png) no-repeat",
    ] {
        let kept = kept_style(spelled).unwrap_or_default();
        assert!(
            !kept.contains("elsewhere.invalid"),
            "{spelled} kept its address: {kept}"
        );
    }
}

#[test]
fn an_address_in_brackets_is_one_address_and_not_the_first_half_of_one() {
    // A bracket in a path is ordinary in real mail, and ending the token at the first `)` did two
    // things at once: this application went and fetched an address nobody had written, and the
    // half left behind re-opened a string that swallowed every rule after it.
    let mut asked: Vec<String> = Vec::new();
    let (served, _, _) = stylesheets::rebuilt(
        "p{background-image:url(\"https://elsewhere.invalid/logo(1).png\")}td{padding:8px}",
        &mut stylesheets::Room::whole(),
        &mut |address| {
            asked.push(address.to_owned());
            styling::ThePicture::NeverArriving
        },
    );

    assert_eq!(asked, ["https://elsewhere.invalid/logo(1).png"]);
    assert_eq!(served, "p{background-image:none}td{padding:8px}");
}

#[test]
fn a_stylesheet_that_says_it_ends_and_does_not_is_not_a_way_into_the_document() {
    // `</stylex` is CSS text and not an end tag — html5ever ends the element only where the name
    // does. A scan that stopped at the first `</style` came out of step with the document and went
    // on to rewrite a paragraph's own words, and in one shape turned an address written only as
    // prose into something this application fetched.
    // Three blocks, and the middle of the first one holds both halves of a tag. Ending the first
    // block at `</stylex` leaves the walk one tag out of step, and from there what it takes for a
    // stylesheet is the document between two real tags — a paragraph, whose words are then read as
    // declarations and whose address is fetched.
    let body = "<style>a{}</stylex b{}<style c{}</style>\
                <p>p{background-image:url(https://elsewhere.invalid/x.png)}</p>\
                <style>d{}</style>";
    let rendered = body_of(
        &html_message(&[body]),
        Viewing {
            form: BodyForm::Sent,
            pictures: Pictures::Shown,
        },
    );

    assert!(
        rendered
            .html
            .contains("<p>p{background-image:url(https://elsewhere.invalid/x.png)}</p>"),
        "text outside a stylesheet was rewritten: {}",
        rendered.html
    );
    assert!(
        rendered.remote.is_empty(),
        "an address written as prose was asked for"
    );
}

#[test]
fn a_stylesheet_longer_than_this_build_walks_is_not_walked() {
    // The bound is on how much of a message's writing is read at all: a thread that has begun on a
    // message cannot be stopped, and four of them are all there are.
    let sheet = format!("p{{background-image:{}}}", "url(a),".repeat(20_000));
    assert!(sheet.len() > 64 * 1024);

    let began = std::time::Instant::now();
    let mut asked = 0;
    styling::pictures_pointed_at(&sheet, |_| {
        asked += 1;
        styling::ThePicture::NotAskedFor
    });

    assert_eq!(asked, 0, "a stylesheet past the bound was walked");
    assert!(began.elapsed() < std::time::Duration::from_secs(1));
}

#[test]
fn the_largest_stylesheet_this_build_walks_is_walked_in_a_moment() {
    // The bound is what makes the cost safe, so this is a test about the bound rather than about
    // the loop: whatever the walk does per token, the most of it a message can buy has to finish
    // inside a fraction of what `guards` allows a whole body. Raise the bound and this is what
    // says the arithmetic no longer holds.
    let sheet = format!("p{{background-image:{}}}", "url(a),".repeat(9_000));
    assert!(sheet.len() < styling::LONGEST_STYLESHEET);

    let began = std::time::Instant::now();
    let mut asked = 0;
    styling::pictures_pointed_at(&sheet, |_| {
        asked += 1;
        styling::ThePicture::NotAskedFor
    });

    assert_eq!(asked, 9_000);
    assert!(
        began.elapsed() < std::time::Duration::from_secs(1),
        "the largest stylesheet this build walks took {:?}",
        began.elapsed()
    );
}

#[test]
fn a_style_attribute_past_its_bound_is_dropped_before_anything_walks_it() {
    let long = format!("background-image:{}", "url(a),".repeat(1_000));
    assert!(long.len() > styling::LONGEST_STYLE);

    let mut asked = 0;
    let (kept, blocked, never) = styling::filtered_style(&long, |_| {
        asked += 1;
        styling::ThePicture::NotAskedFor
    });

    assert_eq!(kept, None);
    assert_eq!((asked, blocked, never), (0, 0, 0));
}

#[test]
fn what_is_counted_is_what_survived_the_filter() {
    // A picture in a declaration the filter then dropped was a number in front of somebody with
    // nothing behind it, and a press that could not help.
    let (kept, blocked, never) = styling::filtered_style("background-image:url(a)/*", |_| {
        styling::ThePicture::NotAskedFor
    });

    assert_eq!(kept, None, "a comment reached the output");
    assert_eq!(
        (blocked, never),
        (0, 0),
        "a dropped declaration was counted"
    );
}
