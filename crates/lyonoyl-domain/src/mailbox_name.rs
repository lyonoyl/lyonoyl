//! Turning the name a server puts on the wire into the name a person reads.
//!
//! IMAP has no identifier for a mailbox. The protocol addresses one by its name and by nothing
//! else — `SELECT "INBOX/Work"` — so the string on the wire is not a label, it is the address.
//! RFC 8474 added `MAILBOXID`, and almost nothing implements it; even where it exists, `SELECT`
//! still takes the name.
//!
//! What the wire carries is not text anybody wrote. RFC 3501 §5.1.3 encodes everything outside
//! printable US-ASCII as modified BASE64 of UTF-16BE, between `&` and `-`, with `,` where BASE64
//! would use `/`. So the Russian for "Sent" arrives as `&BB4EQgQ,BEAEMAQyBDsENQQ9BD0ESwQ1-` and,
//! shown as it arrived, reads as line noise.
//!
//! This decodes it **for showing**. The wire name is kept exactly as it came and is what every
//! command is given: decoding what is sent would address a mailbox nobody has. The one name written
//! the other way is a name a person types for a folder they make or rename, encoded once by
//! [`on_the_wire`] and kept as the server is given it.
//!
//! RFC 9051 (IMAP4rev2) and RFC 6855 (UTF8=ACCEPT) let a server send UTF-8 directly. Such a name
//! has no `&` in it and passes through untouched, which is what makes one rule serve both.

/// The name as a person should read it.
///
/// Anything this cannot make sense of comes back exactly as it arrived: a folder shown under an
/// odd name is a folder somebody can still open, and one this refused would be a folder that
/// disappeared.
pub fn readable(wire: &str) -> String {
    let mut read = String::with_capacity(wire.len());
    let mut rest = wire;

    while let Some(at) = rest.find('&') {
        read.push_str(&rest[..at]);
        rest = &rest[at + 1..];

        let Some(end) = rest.find('-') else {
            // An opening with no close. Not a name this understands.
            read.push('&');
            read.push_str(rest);
            return read;
        };

        let encoded = &rest[..end];
        rest = &rest[end + 1..];

        // `&-` is how the wire spells an ampersand.
        if encoded.is_empty() {
            read.push('&');
            continue;
        }

        match decoded(encoded) {
            Some(text) => read.push_str(&text),
            None => {
                read.push('&');
                read.push_str(encoded);
                read.push('-');
            }
        }
    }

    read.push_str(rest);
    read
}

/// One `&…-` run, as the characters it stands for.
fn decoded(encoded: &str) -> Option<String> {
    let mut bits: u32 = 0;
    let mut held = 0u32;
    let mut units: Vec<u16> = Vec::new();

    for character in encoded.chars() {
        let value = sextet(character)?;
        bits = (bits << 6) | u32::from(value);
        held += 6;

        if held >= 16 {
            held -= 16;
            units.push(((bits >> held) & 0xFFFF) as u16);
        }
    }

    // What is left over must be padding, and padding is zero. Anything else is a name that was
    // cut short or was never this encoding at all.
    if held >= 6 || (bits & ((1 << held) - 1)) != 0 {
        return None;
    }

    String::from_utf16(&units).ok()
}

/// The value of one character of modified BASE64, where `,` stands where `/` would.
fn sextet(character: char) -> Option<u8> {
    match character {
        'A'..='Z' => Some(character as u8 - b'A'),
        'a'..='z' => Some(character as u8 - b'a' + 26),
        '0'..='9' => Some(character as u8 - b'0' + 52),
        '+' => Some(62),
        ',' => Some(63),
        _ => None,
    }
}

/// The name a server is given for a name a person wrote: the way back from [`readable`].
///
/// Printable US-ASCII stands for itself, `&` is written `&-`, and every run of anything else goes
/// as modified BASE64 of its UTF-16 between `&` and `-` (RFC 3501 §5.1.3). Every name has exactly
/// one such spelling, and [`readable`] gives back the name it was made from: a folder made here
/// is shown under the name it was given.
///
/// Nothing is decided here about what a name may hold. That is the folder's rule, and a name it
/// lets through is written whatever it holds.
pub fn on_the_wire(name: &str) -> String {
    let mut wire = String::with_capacity(name.len());
    let mut run: Vec<u16> = Vec::new();

    for character in name.chars() {
        if (' '..='~').contains(&character) {
            encoded_run(&mut wire, &mut run);
            match character {
                '&' => wire.push_str("&-"),
                other => wire.push(other),
            }
        } else {
            let mut units = [0u16; 2];
            run.extend_from_slice(character.encode_utf16(&mut units));
        }
    }
    encoded_run(&mut wire, &mut run);

    wire
}

/// Writes one run of characters outside printable US-ASCII as `&…-`, and empties it.
fn encoded_run(wire: &mut String, run: &mut Vec<u16>) {
    if run.is_empty() {
        return;
    }

    wire.push('&');
    let mut bits: u32 = 0;
    let mut held = 0u32;
    for unit in run.drain(..) {
        bits = (bits << 16) | u32::from(unit);
        held += 16;
        while held >= 6 {
            held -= 6;
            wire.push(character_of((bits >> held) & 0x3F));
        }
        // Only what is still to be written is kept, so the next unit never pushes it out of range.
        bits &= (1 << held) - 1;
    }
    // What is left over is padded with zeros to a whole character, which is what `decoded` reads
    // as the end of a run.
    if held > 0 {
        wire.push(character_of((bits << (6 - held)) & 0x3F));
    }
    wire.push('-');
}

/// The character of modified BASE64 standing for a value under 64.
fn character_of(value: u32) -> char {
    // The value is six bits wide by construction, so every arm below is a character in range.
    let value = value as u8;
    match value {
        0..=25 => char::from(b'A' + value),
        26..=51 => char::from(b'a' + value - 26),
        52..=61 => char::from(b'0' + value - 52),
        62 => '+',
        _ => ',',
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_is_already_readable_is_left_alone() {
        assert_eq!(readable("INBOX"), "INBOX");
        assert_eq!(readable("INBOX/Work"), "INBOX/Work");
        assert_eq!(readable(""), "");
    }

    #[test]
    fn the_examples_the_standard_itself_gives() {
        // RFC 3501 §5.1.3, with the cast in place of the name the standard gives.
        assert_eq!(
            readable("~zeta/mail/&U,BTFw-/&ZeVnLIqe-"),
            "~zeta/mail/台北/日本語"
        );
    }

    #[test]
    fn a_russian_folder_reads_as_russian() {
        // What a provider in Russia calls its sent folder, and what it looks like on the wire.
        assert_eq!(
            readable("&BB4EQgQ,BEAEMAQyBDsENQQ9BD0ESwQ1-"),
            "Отправленные"
        );
    }

    #[test]
    fn an_ampersand_is_spelled_out_rather_than_encoded() {
        assert_eq!(readable("Black &- White"), "Black & White");
        assert_eq!(readable("&-"), "&");
    }

    #[test]
    fn a_name_a_newer_server_sends_as_it_is_passes_through() {
        // RFC 9051 and RFC 6855: no `&`, nothing to decode, nothing to get wrong.
        assert_eq!(readable("Ζήτα"), "Ζήτα");
    }

    #[test]
    fn a_run_that_makes_no_sense_is_shown_as_it_arrived_rather_than_lost() {
        // A folder under an odd name can still be opened. One this refused would be a folder that
        // vanished from the sidebar.
        assert_eq!(readable("&not base64-"), "&not base64-");
        assert_eq!(readable("&AAA"), "&AAA");
    }

    #[test]
    fn several_runs_in_one_name() {
        // Two runs and a delimiter between them: `&A5Y-` is the Greek capital zeta and `&A7Y-` the
        // small one, worked out from the code points rather than guessed.
        assert_eq!(readable("&A5Y-/&A7Y-"), "Ζ/ζ");
    }

    #[test]
    fn a_name_written_for_the_server_is_spelled_as_the_standard_spells_it() {
        // The spellings above, written rather than read: each is the one encoding of its name.
        assert_eq!(on_the_wire("INBOX/Work"), "INBOX/Work");
        assert_eq!(
            on_the_wire("~zeta/mail/台北/日本語"),
            "~zeta/mail/&U,BTFw-/&ZeVnLIqe-"
        );
        assert_eq!(
            on_the_wire("Отправленные"),
            "&BB4EQgQ,BEAEMAQyBDsENQQ9BD0ESwQ1-"
        );
        assert_eq!(on_the_wire("Ζ/ζ"), "&A5Y-/&A7Y-");
    }

    #[test]
    fn an_ampersand_is_written_out_and_never_opens_a_run() {
        assert_eq!(on_the_wire("Black & White"), "Black &- White");
        assert_eq!(on_the_wire("&"), "&-");
        assert_eq!(on_the_wire("&&"), "&-&-");
    }

    #[test]
    fn a_character_beyond_the_first_plane_goes_as_its_two_halves() {
        // U+1F4EC is D83D DCEC in UTF-16: the bytes D8 3D DC EC, six bits at a time 54 3 55 28
        // 59 and 0, counted by hand from the code point.
        assert_eq!(on_the_wire("📬"), "&2D3c7A-");
        assert_eq!(readable("&2D3c7A-"), "📬");
    }

    #[test]
    fn a_run_ends_before_a_hyphen_that_belongs_to_the_name() {
        assert_eq!(on_the_wire("Ж-"), "&BBY--");
        assert_eq!(readable("&BBY--"), "Ж-");
    }

    #[test]
    fn whatever_is_written_reads_back_as_the_name_it_was_made_from() {
        for name in [
            "",
            "Work",
            "Работа & отдых",
            "a&b Ж c &",
            "-&-",
            "Ζήτα/Κάππα/Σίγμα",
            "台北 2026",
            "Mail 📬 and 📨",
            "Ж",
            "ЖЖ",
            "ЖЖЖ",
            "tab\there",
        ] {
            let wire = on_the_wire(name);
            assert!(
                wire.chars()
                    .all(|character| (' '..='~').contains(&character)),
                "{name:?} went out as {wire:?}, which is not printable ASCII"
            );
            assert_eq!(readable(&wire), name, "{name:?} went out as {wire:?}");
        }
    }
}
