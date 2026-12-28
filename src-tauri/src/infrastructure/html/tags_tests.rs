use super::*;

/// A document as one line: what opens, what closes, and the text as it reads.
fn walked(html: &str) -> String {
    steps(html)
        .map(|step| match step {
            Step::Opens(tag) => format!("+{} ", tag.name),
            Step::Closes => "- ".to_owned(),
            Step::Text(text) => format!("{:?} ", as_it_reads(text)),
        })
        .collect::<String>()
        .trim_end()
        .to_owned()
}

fn only_tag(html: &str) -> Tag<'_> {
    let Some(Step::Opens(tag)) = steps(html).next() else {
        panic!("a tag opens: {html}");
    };

    tag
}

#[test]
fn a_document_is_walked_from_its_beginning_to_its_end() {
    assert_eq!(
        walked("one<p>two <b>three</b></p>four"),
        r#""one" +p "two " +b "three" - - "four""#
    );
    assert_eq!(walked(""), "");
    assert_eq!(walked("only text"), r#""only text""#);
}

#[test]
fn an_element_that_holds_nothing_is_never_closed() {
    assert_eq!(
        walked("<p>a<br>b<img src=\"/x\"><wbr>c<hr></p>"),
        r#"+p "a" +br "b" +img +wbr "c" +hr -"#
    );
    for (html, holds) in [("<br>", false), ("<img alt=\"\">", false), ("<p>", true)] {
        assert_eq!(only_tag(html).holds_something(), holds, "{html}");
    }
}

#[test]
fn the_text_of_a_stylesheet_is_no_text_of_the_document() {
    assert_eq!(
        walked("<style>p{color:red}</style><p>seen</p>"),
        r#"+style - +p "seen" -"#
    );
    // One that is never closed runs to the end, as an engine reads it.
    assert_eq!(walked("<style>p{color:red}<p>seen"), "+style");
}

#[test]
fn an_attribute_says_what_the_message_wrote_in_it() {
    let tag =
        only_tag("<a href=\"/link/x\" title=\"a &gt; b &amp; &quot;c&quot;\" style=\"color:red\">");

    assert_eq!(tag.name, "a");
    assert_eq!(tag.says("href"), "/link/x");
    assert_eq!(tag.says("title"), "a > b & \"c\"");
    assert_eq!(tag.says("style"), "color:red");
    assert_eq!(tag.says("dir"), "");
    // The name of one inside the value of another is no attribute.
    assert_eq!(only_tag("<a title=\"alt=x\">").says("alt"), "");
}

#[test]
fn text_reads_as_it_was_before_it_was_escaped() {
    let written = "<a> & \"b\" 'c'\u{A0}d &copy; &amp";
    let mut escaped = String::new();
    crate::infrastructure::html::text::document::escape_into(&mut escaped, written);

    assert_eq!(as_it_reads(&escaped), written);
    assert_eq!(as_it_reads("a&nbsp;b"), "a\u{A0}b");
    // Put back once: what was escaped twice was a person writing about markup.
    assert_eq!(as_it_reads("&amp;lt;"), "&lt;");
    assert_eq!(as_it_reads("Q&A &"), "Q&A &");
}
