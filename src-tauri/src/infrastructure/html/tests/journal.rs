//! That nothing a message wrote is written down.

use super::*;

#[test]
fn nothing_a_message_wrote_reaches_the_journal() {
    // The whole corpus, rendered with the journal turned all the way up, and then the file read
    // back looking for anything the messages themselves said. The type barrier is what makes this
    // true and this is what says the barrier is still there — a `Value` variant taking a string
    // added next month compiles, and fails here.
    //
    // Searched by what a message *contains* rather than by a list of things to look for: a grep
    // for one known address proves nothing about the next one. Every run of letters that looks
    // like a host or an address in any of these messages has to be absent, and the messages are
    // searched through their encodings, because base64 hides a hostname from a naive scan.
    let at = std::env::temp_dir().join(format!("lyonoyl-journal-leak-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&at);
    std::fs::create_dir_all(&at).expect("a directory to write into");

    let writing_to =
        crate::infrastructure::journal::install(&at, crate::ports::journal::Note::Detail)
            .expect("a journal");

    let messages = corpus();
    assert!(messages.len() > 5, "the corpus is what makes this a test");

    let mut said: Vec<String> = Vec::new();

    for (name, raw) in &messages {
        for pictures in [Pictures::Blocked, Pictures::Shown] {
            let _ = body_of(
                raw,
                Viewing {
                    form: BodyForm::Sent,
                    pictures,
                },
            );
        }

        // What this message could leak: every word of it long enough to be a name, taken from the
        // raw bytes and from anything base64 inside it decodes to.
        said.extend(words_worth_hiding(raw));
        let _ = name;
    }

    // The corpus crosses no bound and draws no picture where a style may not, and nothing above
    // hands a body to the frame, so each of those is made to happen here: an event that never
    // reaches the file is an event the level check below says nothing about.
    let crossing = [
        format!("<p style=\"{}\">Long.</p>", "margin: 0; ".repeat(300)),
        format!(
            "<style>p{{{}}}</style><p>Sheet.</p>",
            "margin: 0; ".repeat(10_000)
        ),
        "<p style=\"quux: url(https://example.com/a.png)\">Drawn.</p>".to_owned(),
    ];
    let held = serving::BodyBeingRead::default();
    for html in &crossing {
        let shown = body_of(
            &html_message(&[html]),
            Viewing {
                form: BodyForm::Sent,
                pictures: Pictures::Blocked,
            },
        );
        let _ = held.hold(&shown, None);
    }

    crate::infrastructure::journal::flush();

    let written = std::fs::read_to_string(&writing_to).unwrap_or_default();
    let lowered = written.to_ascii_lowercase();

    for word in &said {
        assert!(
            !lowered.contains(word.as_str()),
            "a message's own word reached the journal: {word:?}"
        );
    }

    // And the journal did write something, or the assertions above are about an empty file.
    assert!(
        written.contains("body.rendered"),
        "the journal recorded nothing at all"
    );

    // And nothing about one message is kept at a level a build writes by default. A line there for
    // every message opened is a record of when somebody read their mail, in a file the databases'
    // key does not cover. Read from the level each line carries, since this journal keeps them all.
    let kept_by_default: Vec<&str> = written
        .lines()
        .filter(|line| is_about_one_message(line) && !is_at_detail(line))
        .collect();
    assert!(
        kept_by_default.is_empty(),
        "an event about one message is written at a level a build keeps: {kept_by_default:#?}"
    );

    let _ = std::fs::remove_dir_all(&at);
}

/// Whether a journal line is about one message, read from the event it names.
fn is_about_one_message(line: &str) -> bool {
    let event = line.split_whitespace().nth(3).unwrap_or_default();
    ["body.", "picture.", "store.", "style.", "stylesheet."]
        .iter()
        .any(|about| event.starts_with(about))
}

/// Whether a journal line was written at `detail`, which nobody gets without asking for it.
fn is_at_detail(line: &str) -> bool {
    line.split_whitespace().nth(2) == Some("detail")
}

/// Every run of characters in a message that would identify somebody if it were written down.
///
/// Hosts, addresses and any long word, from the bytes as they are and from what the base64 in them
/// decodes to. Short words are left out: `to`, `png` and `image` appear in a message and in this
/// build's own vocabulary alike, and a test that failed on those would be a test nobody could keep.
fn words_worth_hiding(raw: &[u8]) -> Vec<String> {
    let mut found = Vec::new();

    for text in [
        String::from_utf8_lossy(raw).to_string(),
        decoded_base64(raw),
    ] {
        for word in text
            .to_ascii_lowercase()
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '@'))
        {
            let looks_like_a_name = word.len() >= 12
                && (word.contains('.') || word.contains('@'))
                && word.bytes().any(|byte| byte.is_ascii_alphabetic());

            if looks_like_a_name {
                found.push(word.to_owned());
            }
        }
    }

    found.sort_unstable();
    found.dedup();
    found
}

/// What the base64 in a message decodes to, so a hostname folded into an attachment is searched too.
fn decoded_base64(raw: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bytes = Vec::new();
    let mut held = 0u32;
    let mut bits = 0u32;

    for character in raw {
        match ALPHABET.iter().position(|allowed| allowed == character) {
            Some(value) => {
                held = (held << 6) | value as u32;
                bits += 6;
                if bits >= 8 {
                    bits -= 8;
                    bytes.push((held >> bits) as u8);
                }
            }
            // Anything outside the alphabet ends the run rather than being skipped, so two
            // unrelated stretches are not spliced into a word that was never there.
            None => {
                held = 0;
                bits = 0;
            }
        }
    }

    String::from_utf8_lossy(&bytes).to_string()
}
