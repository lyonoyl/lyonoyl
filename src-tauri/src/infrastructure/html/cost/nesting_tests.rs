use super::*;

use dom_query::{Document, NodeData, NodeRef};
use html5ever::parse_fragment;

use crate::infrastructure::html::{body_of, BodyKind, Viewing};

/// Every element in the tree a reader builds of this markup, by name, with how deep it lies: the
/// parser's own tree, kept whole by a library that knows nothing of the measuring.
fn built(html: &str, read_as: ReadAs) -> Vec<(String, usize)> {
    let document = match read_as {
        ReadAs::Body | ReadAs::Cleaned => parse_fragment(
            Document::fragment_sink(),
            ParseOpts::default(),
            QualName::new(None, ns!(html), local_name!("div")),
            Vec::new(),
            false,
        )
        .one(html),
        ReadAs::Page => Document::from(html),
    };

    let mut found = Vec::new();
    let mut left: Vec<(NodeRef<'_>, usize)> = vec![(document.root(), 0)];
    while let Some((node, above)) = left.pop() {
        let mut depth = above;
        let within = node.query(|node| match &node.data {
            NodeData::Element(element) => {
                let the_page = element.name.ns == ns!(html)
                    && ["html", "head", "body"].contains(&&*element.name.local);
                depth += usize::from(!the_page);
                found.push((element.name.local.to_string(), depth));
                element.template_contents
            }
            _ => None,
        });

        // What a template holds is a document of its own to this library.
        if let Some(contents) = within.flatten() {
            left.push((NodeRef::new(contents, node.tree), depth));
        }
        left.extend(node.children().into_iter().map(|child| (child, depth)));
    }

    found.sort();
    found
}

/// The same of the tree that was measured.
fn measured(html: &str, read_as: ReadAs) -> Vec<(String, usize)> {
    let mut parser = reading(read_as);
    let mut rest = html;
    while !rest.is_empty() {
        let (piece, after) = rest.split_at(next_piece(rest));
        parser.process(StrTendril::from_slice(piece));
        rest = after;
    }
    let tree = parser.finish();

    let depths = tree.how_many_each_lies_in(|element| !element.is_the_page());
    let elements = tree.elements.borrow();
    let mut found: Vec<(String, usize)> = elements
        .iter()
        .zip(depths)
        .filter(|(element, _)| {
            // Only what is in the document: the parser takes some of what it made out again.
            let mut at = element.lies_in;
            while let Node::Element(above) = at {
                at = elements[above].lies_in;
            }
            at == Node::Document
        })
        .map(|(element, depth)| (element.name.local.to_string(), depth))
        .collect();

    found.sort();
    found
}

/// Pieces of markup on which reading and counting tags part ways, and ordinary ones between them.
const PIECES: [&str; 75] = [
    "word ",
    "\n",
    "&amp;",
    "&nbsp",
    "<",
    ">",
    "\"",
    "<p>",
    "</p>",
    "<p>",
    "<div>",
    "</div>",
    "<div title=\"</div>\">",
    "<div title='<b>'>",
    "<div title=</div>>",
    "<div/>",
    "<DIV>",
    "</DiV >",
    "<b>",
    "</b>",
    "<b title=1>",
    "<i>",
    "</i>",
    "<font color=red>",
    "</font>",
    "<a href=x>",
    "</a>",
    "<nobr>",
    "<span>",
    "</span>",
    "<br>",
    "</br>",
    "<hr>",
    "<img src=x>",
    "<li>",
    "<ul>",
    "</ul>",
    "<h1>",
    "</h2>",
    "<table>",
    "</table>",
    "<tr>",
    "<td>",
    "</td>",
    "<caption>",
    "<col>",
    "<tbody>",
    "<form>",
    "</form>",
    "<button>",
    "<select>",
    "<option>",
    "</select>",
    "<template>",
    "</template>",
    "<svg>",
    "</svg>",
    "<title>",
    "</title>",
    "<math>",
    "<mi>",
    "<annotation-xml encoding=text/html>",
    "<![CDATA[<div>]]>",
    "<!--",
    "-->",
    "--!>",
    "<!-->",
    "</ </div>",
    "<textarea>",
    "</textarea>",
    "<noscript>",
    "</noscript>",
    "<frameset>",
    "<frame>",
    "<body title=x>",
];

/// A document put together out of the pieces, the same one for the same seed.
fn put_together(seed: u64) -> String {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut next = |below: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % below as u64) as usize
    };

    let pieces = 1 + next(60);
    (0..pieces).map(|_| PIECES[next(PIECES.len())]).collect()
}

/// Two versions of the parser would be two readers of the same text, which is what measuring with
/// the parser itself is there to end. What passes a message on is held to this one by the compiler:
/// its tree is written out by it.
#[test]
fn a_message_is_measured_with_the_parser_the_sanitizer_reads_with() {
    let lock = include_str!("../../../../../Cargo.lock");
    let reads_with = |package: &str| {
        let named = format!("name = \"{package}\"");
        lock.split("[[package]]")
            .find(|one| one.lines().any(|line| line == named))
            .and_then(|one| one.lines().find(|line| line.contains("\"html5ever")))
            .map(|line| line.trim().trim_end_matches(','))
    };

    assert!(reads_with("ammonia").is_some());
    assert_eq!(reads_with("lyonoyl"), reads_with("ammonia"));
}

#[test]
fn the_tree_measured_is_the_tree_a_reader_builds() {
    for seed in 0..3_000 {
        let html = put_together(seed);
        for read_as in [ReadAs::Body, ReadAs::Page] {
            assert_eq!(
                measured(&html, read_as),
                built(&html, read_as),
                "read as {read_as:?}: {html:?}"
            );
        }
    }
}

/// Both readers, for what holds of either.
const EITHER: [ReadAs; 2] = [ReadAs::Body, ReadAs::Page];

#[test]
fn nothing_written_around_an_element_hides_how_deep_it_lies() {
    // Each opens one level and says something beside it that whoever counts tags could take for
    // the end of it.
    for one in [
        "<div></b>",
        "<div title=\"</div>\">",
        "<div title='</div>'>",
        "<div title=</div>>",
        "<div></ </div>",
        "<div><?</div>",
        "<div><!</div>",
        "<div><!-->",
        "<div><!--</div>--!>",
        "<div><!--</div>-->",
        "<DIV></>",
        "<svg><g><![CDATA[</g></svg>]]></svg><div>",
    ] {
        for read_as in EITHER {
            assert_eq!(
                bound_passed(&one.repeat(DEEPEST_NESTING + 1), read_as),
                Some(Bound::Depth),
                "{one} read as {read_as:?}"
            );
        }
    }
}

#[test]
fn nothing_written_before_a_deep_document_hides_it() {
    let deep = "<div>".repeat(DEEPEST_NESTING + 1);

    for before in [
        "<!-->",
        "<!--->",
        "<!-- --!>",
        "<textarea><!--</textarea>",
        "<TEXTAREA><!--</TextArea >",
        "<title><!--</title>",
        "<style></stylex></style>",
        "<svg><title>",
        "<svg><desc><textarea></textarea>",
        "<svg><style>",
        "<math><mi>",
        "<math><annotation-xml encoding=\"text/html\">",
        "<select></select>",
        "<template>",
        "<table><tr><td>",
    ] {
        for read_as in EITHER {
            assert_eq!(
                bound_passed(&format!("{before}{deep}"), read_as),
                Some(Bound::Depth),
                "{before} read as {read_as:?}"
            );
        }
    }
}

#[test]
fn an_element_of_a_drawing_that_is_named_as_the_page_is_not_the_page() {
    let named_as_it = format!("<svg>{}", "<html>".repeat(DEEPEST_NESTING));

    for read_as in EITHER {
        assert_eq!(
            bound_passed(&named_as_it, read_as),
            Some(Bound::Depth),
            "read as {read_as:?}"
        );
    }
}

#[test]
fn what_a_parser_reads_as_text_is_no_level_and_no_element() {
    let typed = "<div>".repeat(MOST_ELEMENTS + 1);

    for (before, after) in [
        ("<textarea>", "</textarea>"),
        ("<xmp>", "</xmp>"),
        ("<plaintext>", ""),
        ("<!--", "-->"),
        ("<!--", ""),
        ("<p title=\"", "\">"),
    ] {
        for read_as in EITHER {
            assert_eq!(
                bound_passed(&format!("{before}{typed}{after}"), read_as),
                None,
                "{before} read as {read_as:?}"
            );
        }
    }
}

#[test]
fn what_noscript_holds_is_text_to_the_one_reader_and_markup_to_the_other() {
    let held = format!("<noscript>{}", "<div>".repeat(DEEPEST_NESTING + 1));

    assert_eq!(bound_passed(&held, ReadAs::Body), None);
    assert_eq!(bound_passed(&held, ReadAs::Page), Some(Bound::Depth));
}

#[test]
fn as_many_elements_as_the_bound_allows_are_within_it_and_one_more_is_past_it() {
    // The page around them is the reader's own, whether or not the message wrote it.
    for before in ["", "<html><head></head><body>"] {
        for read_as in EITHER {
            let allowed = format!("{before}{}", "<i>x</i>".repeat(MOST_ELEMENTS));
            let past = format!("{allowed}<i>x</i>");

            assert_eq!(bound_passed(&allowed, read_as), None, "{read_as:?}");
            assert_eq!(
                bound_passed(&past, read_as),
                Some(Bound::Elements),
                "{read_as:?}"
            );
        }
    }
}

#[test]
fn an_element_a_parser_makes_by_itself_is_counted_like_one_the_message_opened() {
    // A paragraph nobody opened, a line break written as its own end, and the row group and the row
    // of a cell that stands in neither: two of its four elements are written.
    for (one, makes) in [("</p>", 1), ("</br>", 1), ("<table><td></table>", 4)] {
        let count = MOST_ELEMENTS / makes;
        assert_eq!(
            bound_passed(&one.repeat(count), ReadAs::Body),
            None,
            "{one}"
        );
        assert_eq!(
            bound_passed(&one.repeat(count + 1), ReadAs::Body),
            Some(Bound::Elements),
            "{one}"
        );
    }
}

#[test]
fn an_element_made_again_carries_its_attributes_again() {
    // Left open where its paragraph ends, it is made again in every paragraph after it.
    let carrying = |bytes: usize, paragraphs: usize| {
        let name_and_what_parts_it = "title".len() + 1;
        format!(
            "<p><b title=\"{}\"></p>{}",
            "x".repeat(bytes - name_and_what_parts_it),
            "<p>x</p>".repeat(paragraphs)
        )
    };

    for read_as in EITHER {
        // Half of what a body may hold: twice that is the whole of it, and three times is past it.
        let half = LARGEST_BODY / 2;
        assert_eq!(bound_passed(&carrying(half, 1), read_as), None);
        assert_eq!(
            bound_passed(&carrying(half, 2), read_as),
            Some(Bound::Weight)
        );
    }
}

#[test]
fn a_page_that_says_what_it_carries_again_and_again_is_past_the_bound() {
    // Each adds one attribute to the same element, and a reader goes through all it has to find
    // which: the cost is the square of how many there are, and none of them makes an element.
    let again: String = (0..20_000).map(|n| format!("<html a{n}>")).collect();

    for read_as in EITHER {
        assert_eq!(bound_passed(&again, read_as), Some(Bound::Weight));
    }
}

#[test]
fn a_message_that_comes_to_more_once_it_is_cleaned_is_shown_as_its_text() {
    // A marquee keeps the paragraphs in it apart from the one around it, and the cleaning keeps
    // what it holds and not the marquee. Without it every paragraph ends the one before, and all
    // that was left open there is made again in the next.
    const OPEN: usize = 100;
    let written = |paragraphs: usize| {
        let open: String = (0..OPEN).map(|n| format!("<b align={n}>")).collect();
        format!("<p>{open}<marquee>{}", "<p>word</p>".repeat(paragraphs))
    };
    let shown = |html: &str| {
        let raw = format!("Content-Type: text/html\r\n\r\n{html}");
        body_of(raw.as_bytes(), Viewing::plainly())
    };

    let grows = written(MOST_ELEMENTS / OPEN);
    assert_eq!(bound_passed(&grows, ReadAs::Body), None);
    let as_text = shown(&grows);
    assert_eq!(as_text.kind, BodyKind::PlainText);
    assert_eq!(as_text.html.matches("word").count(), MOST_ELEMENTS / OPEN);

    let stays_within = shown(&written(10));
    assert_eq!(stays_within.kind, BodyKind::Html);
    assert_eq!(stays_within.html.matches("word").count(), 10);
}

#[test]
fn a_message_the_parser_takes_too_long_over_is_given_up() {
    // One tag, one element, and nothing for the other bounds to see: each attribute is compared
    // with every one before it.
    let crowded: String = (0..300_000).map(|n| format!("a{n} ")).collect();
    let page = format!("<p {crowded}>x");
    let asked = Instant::now();
    let began = asked
        .checked_sub(LONGEST_READING)
        .expect("this machine has been on for longer than a message may be read");

    // The time is the message's, whichever of its pages it is in, and is asked after every piece:
    // the whole of this is minutes in a build made to be debugged.
    for pages in [vec![page.as_str()], vec!["<p>Short.</p>", &page]] {
        assert_eq!(
            bound_passed_since(began, pages, ReadAs::Body),
            Some(Bound::Time)
        );
    }
    assert!(asked.elapsed() < LONGEST_READING);
}
