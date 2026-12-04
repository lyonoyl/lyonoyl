//! A `mailto:` link, read for the message it asks to have written.
//!
//! Such a link is a stranger's text however it arrives: a message somebody sent can carry one, and
//! once this application opens the system's mail links, any page in a browser can hand it one. So it
//! is read for five things—who the message goes to, who is copied in sight and out of it, what it
//! is about, and what it starts with—and for nothing else (RFC 6068). A link asking to attach a file
//! is why: clients that honored `attach=` were made to send a file off the disk to whoever wrote
//! the link. What a link names goes into the composer, and nothing leaves until the person sends it.

use thiserror::Error;

use crate::attachment::reorders_text;

/// The longest link read at all, in bytes. A browser hands over links of up to two megabytes; no
/// message started from a link needs more than this, and a longer one is somebody filling memory.
const LONGEST_LINK: usize = 128 * 1024;
/// The longest subject kept, in characters: the most a line of a message's header may hold.
const LONGEST_SUBJECT: usize = 998;
/// The longest text kept, in bytes, cut at a character's edge.
const LONGEST_BODY: usize = 64 * 1024;
/// The most addresses kept in each of the three fields. A link naming more is not somebody asking
/// to be written to.
const MOST_ADDRESSES: usize = 100;
/// The longest address kept, in characters: 64 for the name, one `@`, and 255 for the domain.
const LONGEST_ADDRESS: usize = 320;
/// How long after the first account is added the offer to open mail links here waits, in seconds:
/// three days, time enough to have used the application before being asked to rely on it.
const OFFER_WAITS: i64 = 3 * 24 * 60 * 60;

/// Whether the offer to open mail links here is due, the earliest account here having been added
/// at `first_added` and the time being `now`, both in seconds since 1970.
///
/// Due once more than three days have passed. A clock set back before the account was added is not
/// time passing.
pub fn offer_due(first_added: i64, now: i64) -> bool {
    now.saturating_sub(first_added) > OFFER_WAITS
}

/// What a `mailto:` link asks for: who a new message goes to, and what it starts with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MailLink {
    to: Vec<String>,
    cc: Vec<String>,
    bcc: Vec<String>,
    subject: String,
    body: String,
}

/// Why a link was not read at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MailLinkRefused {
    #[error("the link is not a mailto: link")]
    NotAMailLink,
    #[error("the link is longer than any message started from one needs")]
    TooLong,
}

/// Which of the three address fields an address goes into.
#[derive(Clone, Copy)]
enum Field {
    To,
    Cc,
    Bcc,
}

impl MailLink {
    /// Reads a link, or says why it is not one.
    ///
    /// Everything a link may say besides the five fields is passed over in silence: a file to
    /// attach, the message it answers, who it is from, any other header. So is anything that cannot
    /// be an address—one carrying a line break, which is how a field smuggles in a second header,
    /// or a mark that reverses the text around it—and a subject or a text past its length is cut
    /// rather than refused, since what is left is still what the link asked for.
    pub fn parse(link: &str) -> Result<Self, MailLinkRefused> {
        if link.len() > LONGEST_LINK {
            return Err(MailLinkRefused::TooLong);
        }

        let link = link.trim();
        let rest = link
            .get(..7)
            .filter(|scheme| scheme.eq_ignore_ascii_case("mailto:"))
            .map(|_| &link[7..])
            .ok_or(MailLinkRefused::NotAMailLink)?;
        // A fragment is no part of a mail link: a `#` meant as text is written `%23`.
        let rest = rest.split('#').next().unwrap_or_default();
        let (addresses, fields) = rest.split_once('?').unwrap_or((rest, ""));

        let mut read = Self::default();
        read.add(Field::To, addresses);

        let mut subject_read = false;
        let mut body_read = false;
        for field in fields.split('&') {
            let Some((name, value)) = field.split_once('=') else {
                continue;
            };

            match decoded(name).to_ascii_lowercase().as_str() {
                "to" => read.add(Field::To, value),
                "cc" => read.add(Field::Cc, value),
                "bcc" => read.add(Field::Bcc, value),
                // The first of each wins: a second subject is not an addition to the first.
                "subject" if !subject_read => {
                    subject_read = true;
                    read.subject = subject_from(value);
                }
                "body" if !body_read => {
                    body_read = true;
                    read.body = body_from(value);
                }
                _ => {}
            }
        }

        Ok(read)
    }

    /// Who the message goes to, each an address and nothing else.
    pub fn to(&self) -> &[String] {
        &self.to
    }

    /// Who is copied in on it, in sight of everybody else.
    pub fn cc(&self) -> &[String] {
        &self.cc
    }

    /// Who is copied in on it out of sight. Shown all the same: the composer opens its copy
    /// fields whenever there is somebody in them.
    pub fn bcc(&self) -> &[String] {
        &self.bcc
    }

    /// What the message is about, on one line.
    pub fn subject(&self) -> &str {
        &self.subject
    }

    /// What the message starts with.
    pub fn body(&self) -> &str {
        &self.body
    }

    fn add(&mut self, field: Field, written: &str) {
        let list = match field {
            Field::To => &mut self.to,
            Field::Cc => &mut self.cc,
            Field::Bcc => &mut self.bcc,
        };

        for address in addresses_in(&decoded(written)) {
            if list.len() == MOST_ADDRESSES {
                break;
            }
            list.push(address);
        }
    }
}

/// The addresses in a field, after its percent signs are read.
///
/// Split at the commas between them, and not at one inside quotation marks: a name written beside
/// an address may hold a comma of its own. A name is then left out and only the address inside its
/// brackets kept, since a name is the part of an address that can say anything.
fn addresses_in(field: &str) -> Vec<String> {
    let mut entries = Vec::new();
    let mut entry = String::new();
    let mut quoted = false;

    for character in field.chars() {
        match character {
            '"' => quoted = !quoted,
            ',' if !quoted => {
                entries.push(std::mem::take(&mut entry));
                continue;
            }
            _ => {}
        }
        entry.push(character);
    }
    entries.push(entry);

    entries
        .iter()
        .filter_map(|entry| address_in(entry))
        .collect()
}

/// The address an entry holds, or nothing when what it holds cannot be one: a name and a domain on
/// either side of an `@`, with nothing in it that could make it read as another.
fn address_in(entry: &str) -> Option<String> {
    let entry = entry.trim();
    let address = match (entry.rfind('<'), entry.rfind('>')) {
        (Some(open), Some(close)) if open < close => entry[open + 1..close].trim(),
        _ => entry,
    };
    let (name, domain) = address.rsplit_once('@')?;

    let refused = name.is_empty()
        || domain.is_empty()
        || address.chars().count() > LONGEST_ADDRESS
        || address.contains(['<', '>', '"', ','])
        || address
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || reorders_text(c) || c == '\u{FFFD}');

    (!refused).then(|| address.to_owned())
}

/// A subject on one line: every line break and other control character becomes a space, and the
/// marks that reverse text are left out.
fn subject_from(written: &str) -> String {
    let subject: String = decoded(written)
        .chars()
        .filter(|&c| !reorders_text(c))
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();

    subject.trim().chars().take(LONGEST_SUBJECT).collect()
}

/// A text with its lines ended the way the composer ends them, and no control character but the
/// line's end and the tab.
fn body_from(written: &str) -> String {
    let body = decoded(written).replace("\r\n", "\n").replace('\r', "\n");
    let mut kept: String = body
        .chars()
        .filter(|&c| c == '\n' || c == '\t' || !c.is_control())
        .collect();

    if kept.len() > LONGEST_BODY {
        let mut end = LONGEST_BODY;
        while !kept.is_char_boundary(end) {
            end -= 1;
        }
        kept.truncate(end);
    }

    kept
}

/// A field with its percent signs read: `%` and two hexadecimal digits stand for that byte, and a
/// `%` without them for itself. A plus sign stays a plus sign, as RFC 6068 has it. Bytes that are
/// not UTF-8 become the replacement character, which no address is allowed to hold.
fn decoded(written: &str) -> String {
    let bytes = written.as_bytes();
    let mut read = Vec::with_capacity(bytes.len());
    let mut at = 0;

    while at < bytes.len() {
        if bytes[at] == b'%' && at + 2 < bytes.len() {
            if let (Some(high), Some(low)) = (hex(bytes[at + 1]), hex(bytes[at + 2])) {
                read.push(high << 4 | low);
                at += 3;
                continue;
            }
        }
        read.push(bytes[at]);
        at += 1;
    }

    String::from_utf8_lossy(&read).into_owned()
}

fn hex(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        b'A'..=b'F' => Some(digit - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
