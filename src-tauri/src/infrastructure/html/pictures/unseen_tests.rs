use super::*;
use crate::testing::cost::{growth, AS_THE_LENGTH};

/// The name of a picture, told apart from the others by its letter.
fn called(letter: char) -> String {
    letter.to_string().repeat(64)
}

/// Whether nobody can see the picture of this page that is called `{}`.
fn nobody_sees(page: &str) -> bool {
    let name = called('a');
    let unseen = on_a_page(&page.replace("{}", &name), &HashSet::from([name.as_str()])).len();

    unseen == 1
}

#[test]
fn a_picture_of_one_pixel_or_of_none_is_seen_by_nobody() {
    for said in [
        "width=\"1\" height=\"1\"",
        "width=\"0\" height=\"0\"",
        "width=\"1\" height=\"0\"",
        "width=\"600\" height=\"0\"",
        "height=\"0\"",
        "width=\"0\"",
        "width=\"1px\" height=\"1px\"",
        "width=\"1.4\" height=\"1.4\"",
        "style=\"width:1px;height:1px\"",
        "style=\"height:0\"",
        "style=\"width:0;height:0\"",
        // A pixel, as programs that measure a page in points and in inches write it.
        "style=\"width:.75pt;height:.75pt\"",
        "style=\"width:.0083in;height:.0083in\"",
        // No length to the engine, and one pixel to whoever wrote it.
        "style=\"width:1;height:1\"",
        // The style has the first word, and in it the last one said, or the one said to matter.
        "width=\"600\" height=\"200\" style=\"width:1px;height:1px\"",
        "height=\"1\" style=\"width:1px\"",
        "style=\"width:600px;height:200px;width:1px;height:1px\"",
        "style=\"width:1px !important;height:1px;width:600px\"",
        "width=\"600\" height=\"200\" style=\"max-width:1px;max-height:1px\"",
        "width=\"600\" height=\"200\" style=\"max-height:0\"",
        "width=\"1\" height=\"1\" style=\"max-width:100%\"",
        "width=\"1\" height=\"1\" style=\"min-width:0;min-height:auto\"",
        // What is around a picture shows none of it.
        "width=\"1\" height=\"1\" style=\"padding:20px;border:1px solid\"",
    ] {
        assert!(
            nobody_sees(&format!("<p>x<img src=\"/{{}}\" {said}></p>")),
            "{said} was taken for a picture somebody can see"
        );
    }
}

#[test]
fn a_picture_that_is_not_plainly_one_pixel_is_seen() {
    for said in [
        "",
        "width=\"600\" height=\"200\"",
        "width=\"2\" height=\"2\"",
        "width=\"1\" height=\"2\"",
        "width=\"1.5\" height=\"1\"",
        // As long the other way as the picture itself is.
        "width=\"1\"",
        "height=\"1\"",
        "width=\"100%\" height=\"1\"",
        "width=\"1%\" height=\"1%\"",
        // No number to the engine.
        "width=\"auto\" height=\"auto\"",
        "width=\".5\" height=\".5\"",
        "width=\"-1\" height=\"-1\"",
        "width=\"1\" height=\"1\" style=\"width:100%\"",
        "width=\"1\" height=\"1\" style=\"width:auto;height:auto\"",
        "width=\"1\" height=\"1\" style=\"min-width:20px\"",
        "width=\"1\" height=\"1\" style=\"min-height:50%\"",
        "style=\"width:1px;height:1px;width:600px\"",
        "style=\"width:1em;height:1em\"",
        "style=\"width:calc(1px);height:calc(1px)\"",
        "style=\"width:-1px;height:-1px\"",
        "style=\"max-width:100%\"",
    ] {
        assert!(
            !nobody_sees(&format!("<p>x<img src=\"/{{}}\" {said}></p>")),
            "{said} was taken for a picture nobody can see"
        );
    }
}

#[test]
fn a_picture_in_what_is_not_drawn_is_seen_by_nobody() {
    for page in [
        "<img src=\"/{}\" style=\"display:none\">",
        "<img src=\"/{}\" width=\"600\" height=\"200\" style=\"opacity:0\">",
        "<div style=\"display:none\"><img src=\"/{}\"></div>",
        "<div style=\"display:none\"><table><tr><td style=\"display:table-cell\">x<br>\
         <img src=\"/{}\" width=\"600\"></td></tr></table></div>",
        "<div style=\"opacity:0\"><p style=\"opacity:1\"><img src=\"/{}\"></p></div>",
        "<p style=\"display:none;background:url(/{})\">x</p>",
        "<div style=\"display:none\"><p style=\"background:url(/{})\">x</p></div>",
    ] {
        assert!(nobody_sees(page), "{page} shows its picture");
    }
}

#[test]
fn a_picture_beside_what_is_not_drawn_is_seen() {
    for page in [
        "<div style=\"display:none\">x</div><img src=\"/{}\">",
        // None of these holds anything, and what is hidden ends with the element that holds them.
        "<div style=\"display:none\"><br><hr><img alt=\"\">x<wbr>y</div><p><img src=\"/{}\"></p>",
        "<img alt=\"\" style=\"display:none\"><img src=\"/{}\">",
        "<div style=\"display:none\"><p>x</p></div><p style=\"background:url(/{})\">y</p>",
        "<div style=\"display:block;opacity:0.5\"><img src=\"/{}\"></div>",
    ] {
        assert!(!nobody_sees(page), "{page} hides its picture");
    }
}

#[test]
fn a_picture_drawn_under_a_box_of_one_pixel_or_of_none_is_seen_by_nobody() {
    for page in [
        "<div style=\"width:1px;height:1px;background:url(/{})\"></div>",
        "<div style=\"height:0;background-image:url(/{})\">x</div>",
        "<div style=\"max-height:0;background:url(/{})\">x</div>",
        "<div style=\"width:1px;height:1px;padding:0 0 0 0;border:none;background:url(/{})\"></div>",
        "<span style=\"display:inline-block;width:1px;height:1px;background:url(/{})\"></span>",
        "<img width=\"1\" height=\"1\" style=\"background:url(/{})\">",
        // A picture has the size it says even in a line of words.
        "<img style=\"display:inline;width:1px;height:1px;background:url(/{})\">",
        // A quote in a style is written another way than the rest of it.
        "<div style=\"font-family:&quot;Arial&quot;;width:1px;height:1px;background:url(/{})\"></div>",
    ] {
        assert!(nobody_sees(page), "{page} shows its picture");
    }
}

#[test]
fn a_picture_drawn_under_what_is_larger_than_it_says_is_seen() {
    for page in [
        "<div style=\"background:url(/{})\">x</div>",
        "<div style=\"width:1px;background:url(/{})\">x</div>",
        // As large as its words, whatever it says.
        "<span style=\"width:1px;height:1px;background:url(/{})\">x</span>",
        "<div style=\"display:inline;width:1px;height:1px;background:url(/{})\">x</div>",
        // As large as what is in it.
        "<table><tr><td width=\"1\" height=\"1\" style=\"background:url(/{})\">x</td></tr></table>",
        "<table width=\"1\" style=\"height:1px;background:url(/{})\"><tr><td>x</td></tr></table>",
        "<div style=\"display:table-cell;width:1px;height:1px;background:url(/{})\">x</div>",
        // Drawn under what is around it too.
        "<div style=\"width:0;height:0;padding:20px;background:url(/{})\"></div>",
        "<div style=\"width:0;height:0;padding-top:50%;background:url(/{})\"></div>",
        "<div style=\"width:0;height:0;border:9px dashed;background:url(/{})\"></div>",
    ] {
        assert!(!nobody_sees(page), "{page} hides its picture");
    }
}

#[test]
fn a_picture_a_stylesheet_draws_is_seen() {
    for page in [
        "<style>p{width:1px;height:1px;background:url(/{})}</style><p>x</p>",
        "<div style=\"display:none\"><style>p{background:url(/{})}</style></div><p>x</p>",
        // And what one says of a picture is not asked.
        "<style>img{display:none}</style><img src=\"/{}\">",
    ] {
        assert!(!nobody_sees(page), "{page} hides its picture");
    }
}

#[test]
fn each_picture_of_a_page_is_told_by_itself() {
    let [dot, seen, hidden, another] = ['a', 'b', 'c', 'd'].map(called);
    let page = format!(
        "<p><img src=\"/{dot}\" width=\"1\" height=\"1\"><img src=\"/{seen}\" width=\"600\">\
         <b style=\"display:none;background:url(/{hidden}),url(/{another})\">x</b></p>"
    );

    let names = [&dot, &seen, &hidden].map(String::as_str);
    assert_eq!(
        on_a_page(&page, &HashSet::from(names)),
        HashSet::from([dot.as_str(), hidden.as_str()]),
        "one that was not asked about is told, or one that was is not"
    );
    assert_eq!(on_a_page("", &HashSet::from(names)), HashSet::new());
    assert_eq!(on_a_page(&page, &HashSet::new()), HashSet::new());
}

#[test]
fn going_through_a_page_costs_no_more_than_its_length() {
    let page = |units: usize| {
        let one = format!(
            "<div style=\"padding:0;width:1px;height:1px;background:url(/{})\"><img alt=\"\">x",
            called('a')
        );
        one.repeat(units) + &"</div>".repeat(units)
    };
    let name = called('a');
    let names = HashSet::from([name.as_str()]);

    let grew = growth(page, |page| drop(on_a_page(page, &names)), 200);
    assert!(grew < AS_THE_LENGTH, "took {grew:.1} times as long");
}
