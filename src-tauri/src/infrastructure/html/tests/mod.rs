//! What is promised of any message, asked of the whole corpus. The files beside this one ask what each
//! thing in a message turns into.

mod bounds;
mod files;
mod journal;
mod links;
mod long_thread;
mod passing_on;
mod pictures;
mod pieces;
mod styles;
mod words;

use super::*;

/// The corpus: every message that ever broke something, kept as a file.
pub(super) fn corpus() -> Vec<(String, Vec<u8>)> {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("tests")
        .join("fixtures")
        .join("eml");

    let mut messages: Vec<(String, Vec<u8>)> = std::fs::read_dir(&directory)
        .expect("the corpus is in the repository")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|kind| kind == "eml"))
        .map(|path| {
            let name = path
                .file_name()
                .expect("a file has a name")
                .to_string_lossy()
                .into_owned();
            (name, std::fs::read(&path).expect("the file is readable"))
        })
        .collect();

    messages.sort_by(|left, right| left.0.cmp(&right.0));
    messages
}

fn named(name: &str) -> Vec<u8> {
    corpus()
        .into_iter()
        .find(|(file, _)| file == name)
        .unwrap_or_else(|| panic!("{name} is in the corpus"))
        .1
}

/// A message built here rather than kept as a file: the lines are joined explicitly, so no
/// formatter can fold them into one and quietly change what is being tested.
fn message(headers: &[&str], body: &[&str]) -> Vec<u8> {
    let mut lines: Vec<&str> = headers.to_vec();
    lines.push("");
    lines.extend_from_slice(body);

    lines.join("\n").into_bytes()
}

fn html_message(body: &[&str]) -> Vec<u8> {
    message(
        &[
            "From: someone@example.com",
            "To: you@example.com",
            "Subject: A message",
            "MIME-Version: 1.0",
            "Content-Type: text/html; charset=utf-8",
        ],
        body,
    )
}

/// What must be true of anything this module hands out, whatever went in.
///
/// Not a list of vectors — a list of the shapes a vector has to take to do anything at all, and
/// all of them are markup. Only what sits between `<` and `>` is looked at: a message that
/// spells `onerror=` in its text is spelling it, and a document where every `<` was escaped is
/// nothing but text however alarming the words in it are.
fn nothing_that_runs(html: &str, from: &str) {
    let lowered = html.to_lowercase();
    let tags = tags_in(&lowered);
    let markup = tags.join(" ");

    // Elements are matched by name rather than by the letters appearing anywhere: `link` is
    // also how the address of an offered link is written, and a rule that cannot tell the two
    // apart is a rule that fires on the thing it is meant to allow.
    for tag in &tags {
        let name = tag
            .trim_start_matches('/')
            .split(|character: char| character.is_whitespace() || character == '/')
            .next()
            .unwrap_or_default();

        assert!(
            !matches!(
                name,
                "script"
                    | "iframe"
                    | "object"
                    | "embed"
                    | "form"
                    | "input"
                    | "link"
                    | "base"
                    | "template"
                    | "noscript"
                    | "svg"
                    | "math"
            ) && !name.starts_with("!--"),
            "{from}: <{name}> survived sanitizing:\n{html}"
        );
    }

    // `style` used to be on that list and is deliberately no longer: a message's own stylesheet is
    // kept, because dropping it showed the message as something other than what was written. What
    // it may not do is stop being a stylesheet -- the element holds raw text, and text that closes
    // it early would put whatever follows into the document. The parser decides where it ends, so
    // this says out loud that nothing between those tags ever looks like markup.
    for block in html.to_lowercase().split("<style").skip(1) {
        let inside = block.split_once('>').map(|(_, rest)| rest).unwrap_or(block);
        let inside = inside.split("</style").next().unwrap_or(inside);

        assert!(
            !inside.contains('<'),
            "{from}: a stylesheet carries markup:\n{html}"
        );
    }

    for forbidden in ["javascript:", "srcdoc"] {
        assert!(
            !markup.contains(forbidden),
            "{from}: {forbidden} survived sanitizing:\n{html}"
        );
    }

    // Any handler at all, rather than the three everyone remembers.
    for (at, _) in markup.match_indices(" on") {
        let rest = &markup[at + 3..];
        let name: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphabetic())
            .collect();
        let follows = rest[name.len()..].chars().next();
        assert!(
            name.is_empty() || follows != Some('='),
            "{from}: an event handler survived: on{name}=\n{html}"
        );
    }

    // Nothing may be fetched from somewhere else, and nothing may be navigated to. What is
    // forbidden is an attribute that does either — not an address written as words: a sender
    // who typed a link into their message typed it for a person to read, and taking it out of
    // the text would lose what they wrote. The frame has no network at all, so text is text.
    for fetching in [
        "srcset=",
        "background=",
        "poster=",
        "action=",
        "data=",
        "url(",
    ] {
        assert!(
            !markup.contains(fetching),
            "{from}: {fetching} survived, and it is how a message reaches somewhere else:\n{html}"
        );
    }

    // Two attributes may survive, and only as names on this origin: a picture that travelled
    // inside the message, and a link that leads back to this application rather than out.
    // No scheme, no host, nothing that leaves here on its own.
    for (attribute, prefix) in [("src=\"", "/"), ("href=\"", "/link/")] {
        for value in attribute_values(&markup, attribute) {
            let name = value.strip_prefix(prefix);
            assert!(
                name.is_some_and(|name| {
                    name.len() == 64 && name.chars().all(|c| c.is_ascii_hexdigit())
                }),
                "{from}: {attribute}{value}\" points somewhere other than here:\n{html}"
            );
        }
    }
}

/// What sits between `<` and `>`, which is the only part of a document that does anything.
fn tags_in(html: &str) -> Vec<&str> {
    html.match_indices('<')
        .filter_map(|(at, _)| {
            let rest = &html[at + 1..];
            rest.find('>').map(|end| &rest[..end])
        })
        .collect()
}

/// Every value of one attribute, as written.
fn attribute_values<'a>(html: &'a str, attribute: &str) -> Vec<&'a str> {
    html.match_indices(attribute)
        .filter_map(|(at, _)| {
            let rest = &html[at + attribute.len()..];
            rest.find('"').map(|end| &rest[..end])
        })
        .collect()
}

#[test]
fn no_message_in_the_corpus_produces_anything_that_runs() {
    // The golden test the stage is about. Every message that ever broke something is in the
    // corpus, and none of them may come out of here able to do anything.
    let corpus = corpus();
    assert!(
        corpus.len() >= 12,
        "the corpus has shrunk: {}",
        corpus.len()
    );

    for (name, raw) in corpus {
        let rendered = body_of(&raw, Viewing::plainly());
        nothing_that_runs(&rendered.html, &name);
    }
}

#[test]
fn the_ways_of_running_code_are_all_gone_and_the_words_are_kept() {
    let rendered = body_of(
        &named("hostile-script-and-handlers.eml"),
        Viewing::plainly(),
    );

    nothing_that_runs(&rendered.html, "script-and-handlers");
    assert!(
        rendered.html.contains("Ordinary text before it.")
            && rendered.html.contains("Ordinary text after it."),
        "the message was emptied rather than cleaned:\n{}",
        rendered.html
    );
}

#[test]
fn markup_that_changes_meaning_when_it_is_read_again_is_gone_too() {
    // The class ammonia itself was bypassed by three times in eleven months. The sanitizer is
    // one layer of four for exactly this reason; what this pins is that the layer does its part.
    let rendered = body_of(&named("hostile-mxss.eml"), Viewing::plainly());

    nothing_that_runs(&rendered.html, "mxss");
    assert!(
        !rendered.html.contains("alert("),
        "a payload survived, even as text:\n{}",
        rendered.html
    );
    // What is not asserted: that the words around the vectors survive. An mXSS vector works by
    // being re-parsed into something else, and the re-parse loses the markup around it too — a
    // message shaped like this renders as almost nothing, which is the right outcome for it and
    // the reason the stage also owes a "show the source" way out.
}

/// A message of text alone, its lines joined as mail joins them.
fn text_message(body: &[&str]) -> Vec<u8> {
    message(
        &[
            "From: zeta@example.com",
            "To: kappa@example.net",
            "Subject: A letter",
            "MIME-Version: 1.0",
            "Content-Type: text/plain; charset=utf-8",
        ],
        body,
    )
}
