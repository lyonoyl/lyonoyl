//! Whether a message says that a file goes with it, asked when one with no file is about to be
//! sent.
//!
//! What is looked for is what hands a file over — "I am attaching the report", "see the
//! attachment" — and not every mention of one: "your attachment does not open" is an ordinary
//! answer, and so is "please attach the invoice". A question asked for nothing teaches people to
//! answer it without reading, so a word that is seldom a promise is left out, however often a
//! promise is what it is.
//!
//! The words of every language the application speaks are looked for in every message: people
//! write in more languages than the one they have chosen for the window.

mod phrases;

/// How many characters of what somebody wrote are looked through: some fifty pages. A message
/// longer than that had most of it pasted, and sending waits for the answer.
const LOOKED_THROUGH: usize = 100_000;

/// Whether the message says that a file goes with it, in what its writer wrote themselves.
///
/// Both come as the composer holds them, in Unicode's form NFC, which the words are written in.
pub fn mentions_attachment(subject: &str, text: &str) -> bool {
    [own_subject(subject), &own_words(text)]
        .into_iter()
        .any(|written| !phrases::promises_in(written).is_empty())
}

/// The subject, unless it is another message's: an answer and a message passed on carry the
/// subject of what they answer or pass on.
fn own_subject(subject: &str) -> &str {
    let inherited = ["re:", "fwd:"].iter().any(|mark| {
        subject
            .get(..mark.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(mark))
    });
    if inherited {
        ""
    } else {
        subject
    }
}

/// What the writer wrote themselves: without the lines quoted, without the signature, and without
/// a message passed on, each told by the mark the composer puts before it, so that a draft opened
/// again is read as it was when it was begun.
///
/// A signature runs to the end or to the next quoted line, the line saying whose words are quoted
/// included. What is written between quoted lines is the writer's own.
fn own_words(text: &str) -> String {
    let mut own = String::new();
    let mut signature = false;

    for line in text.lines().take_while(|line| !passes_a_message_on(line)) {
        if line.starts_with('>') {
            signature = false;
            continue;
        }
        signature |= line.trim_end() == "--";
        if !signature {
            own.push_str(line);
            own.push('\n');
        }
    }

    match own.char_indices().nth(LOOKED_THROUGH) {
        Some((end, _)) => own[..end].to_owned(),
        None => own,
    }
}

/// Whether the line opens a message passed on: words between two rows of dashes.
fn passes_a_message_on(line: &str) -> bool {
    let line = line.trim();
    line.starts_with("-----") && line.ends_with("-----") && line.contains(char::is_alphabetic)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod words_tests;
