use super::*;

/// The words of the link called `x` on a page, with `|` where an element begins or ends in a line.
///
/// `LINK` in the page stands for what makes an element that link, and `OTHER` for another one.
fn on_the_link(page: &str) -> String {
    let [link, other] = ["x", "y"].map(|name| format!("href=\"/{LINKS}/{name}\""));
    let page = page.replace("LINK", &link).replace("OTHER", &other);

    on_links(&page)
        .get("x")
        .map(|words| words.replace(CUT, "|"))
        .unwrap_or_default()
}

#[test]
fn the_words_of_a_link_are_the_text_in_it() {
    assert_eq!(
        on_the_link("<p>Before <a LINK>on the link</a> after</p>"),
        "on the link"
    );
    assert_eq!(on_the_link("<a LINK></a>"), "");
    // An anchor that leads nowhere is no link.
    assert_eq!(on_the_link("<a>nothing</a>"), "");
}

#[test]
fn a_word_goes_on_through_what_stands_in_its_line_and_the_place_is_kept() {
    assert_eq!(
        on_the_link("<a LINK>www.<b>example</b>.com</a>"),
        "www.|example|.com"
    );
    // The places a long word may break at are put there by this build and part nothing.
    assert_eq!(on_the_link("<a LINK>exam<wbr>ple</a>"), "example");
    for display in ["inline", "inline-block", "-webkit-inline-box"] {
        assert_eq!(
            on_the_link(&format!(
                "<a LINK>exam<div style=\"display:{display}\">ple</div></a>"
            )),
            "exam|ple|",
            "{display}"
        );
    }
}

#[test]
fn a_word_ends_where_the_page_parts_it() {
    for page in [
        "<a LINK>one<br>two</a>",
        "<a LINK>one<div>two</div></a>",
        "<a LINK><p>one</p><p>two</p></a>",
        "<a LINK><table><tr><td>one</td><td>two</td></tr></table></a>",
        "<a LINK>one<span style=\"display:block\">two</span></a>",
        "<a LINK>one<b style=\"float:right\">two</b></a>",
    ] {
        let words = on_the_link(page);
        assert_eq!(
            words.split_whitespace().collect::<Vec<_>>(),
            ["one", "two"],
            "{page}"
        );
        assert!(!words.contains('|'), "{page}: {words}");
    }
}

#[test]
fn what_is_not_drawn_is_no_word() {
    for page in [
        "<a LINK>seen<span style=\"display:none\">not</span></a>",
        "<a LINK>seen<span style=\"opacity:0\">not</span></a>",
        "<a LINK>seen<span style=\"display:none\"><b style=\"display:inline\">not</b></span></a>",
        "<a LINK>seen<span style=\"display:inline;display:none!important;display:inline\">not\
         </span></a>",
        "<a LINK>seen<span style=\"font-size:0\">not</span></a>",
        "<a LINK>seen<span style=\"font-size:1px\">not</span></a>",
        "<a LINK>seen<span style=\"font:0/0 a\">not</span></a>",
        "<a LINK>seen<span style=\"font-size:0\"><b style=\"font-size:2em\">not</b></span></a>",
        // Nor does it part the word it is put in.
        "<a LINK>se<div style=\"display:none\">not</div>en</a>",
        "<a LINK>se<b style=\"font-size:0\">not</b>en</a>",
    ] {
        assert_eq!(on_the_link(page).replace('|', ""), "seen", "{page}");
    }
}

#[test]
fn letters_set_back_to_a_size_that_is_read_are_read() {
    // The markup newsletters are written with sets the letters of a cell to nothing, to take the
    // room between its pictures away, and those of the text in it back.
    for size in [
        "font-size:13px",
        "font-size:medium",
        "font:bold 13px/20px a",
    ] {
        assert_eq!(
            on_the_link(&format!(
                "<div style=\"font-size:0px\"><a LINK><span style=\"{size}\">read</span></a></div>"
            ))
            .replace('|', ""),
            "read",
            "{size}"
        );
    }
}

#[test]
fn a_picture_stands_between_two_pieces_of_a_word() {
    // It may be a pixel wide, and nobody sees that anything is there.
    assert_eq!(on_the_link("<a LINK>one<img src=\"/x\">two</a>"), "one|two");
    assert_eq!(
        on_the_link("<a LINK>one<img style=\"display:block\" src=\"/x\">two</a>"),
        "one two"
    );
}

#[test]
fn words_are_read_as_they_stand_on_the_screen() {
    assert_eq!(
        on_the_link("<a LINK>a &lt; b &amp; c&nbsp;d</a>"),
        "a < b & c\u{A0}d"
    );
    // Without what draws nothing, a mark that turns text around among it, but for the one that turns
    // letters around: that is told by what reads the words.
    assert_eq!(
        on_the_link("<a LINK>e\u{AD}xa\u{200B}m\u{FE0F}p\u{200E}l\u{34F}e</a>"),
        "example"
    );
    assert_eq!(
        on_the_link("<a LINK>\u{202E}elpmaxe</a>"),
        "\u{202E}elpmaxe"
    );
}

#[test]
fn a_link_inside_another_has_words_of_its_own() {
    let page = "<a OTHER>outer<table><tr><td><a LINK>inner</a></td></tr></table>again</a>";

    assert_eq!(on_the_link(page), "inner");
    let turned = page
        .replace("OTHER", "ANOTHER")
        .replace("LINK", "OTHER")
        .replace("ANOTHER", "LINK");
    assert_eq!(
        on_the_link(&turned).split_whitespace().collect::<Vec<_>>(),
        ["outer", "||", "again"]
    );
}

#[test]
fn what_is_beside_the_words_is_none_of_them() {
    assert_eq!(
        on_the_link("<a LINK title=\"example.com\">read</a>"),
        "read",
        "what is shown only under the pointer"
    );
    assert_eq!(
        on_the_link("<a LINK>re<style>a{color:red}</style>ad</a>").replace([' ', '|'], ""),
        "read",
        "a stylesheet"
    );
}
