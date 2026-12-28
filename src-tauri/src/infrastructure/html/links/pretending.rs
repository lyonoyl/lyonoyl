//! A link whose words name one site while it leads to another.
//!
//! Somebody who reads `example.com` on a link has no reason to look where it leads, so one that
//! leads elsewhere is asked about whatever the settings say, and the question names both sites.
//!
//! What is compared is what is written. A site named in a picture is not seen here, nor one a
//! message builds out of its look, and of the names written without `https://` or `www.` only those
//! with an ending most sites have, in letters that know small and capital: anything with a dot in it
//! would be a site otherwise, down to the end of one sentence and the start of the next.

use url::Url;

use super::words::{CUT, TURNS_AROUND};
use crate::infrastructure::html::text::links_in_text::links_in;

/// The longest name a site can bear, in characters.
const LONGEST_NAME: usize = 253;

/// What a name does not stand right after: there it is a piece of an address, or of something else
/// that is not a sentence.
const NOT_AFTER: [char; 11] = ['/', '\\', '@', '=', '&', '?', '#', '%', '~', '+', '$'];

/// What a name does not stand right before: there it is somebody's name in an address to write to,
/// or a piece of code.
const NOT_BEFORE: [char; 2] = ['@', '('];

/// The endings most sites have, beside those of countries.
const COMMON: [&str; 18] = [
    "app", "biz", "cloud", "club", "com", "dev", "edu", "gov", "info", "mil", "net", "online",
    "org", "shop", "site", "store", "tech", "xyz",
];

/// The endings of countries, but for the four that a file somebody writes about ends with far more
/// often: `md`, `py`, `rs`, and `sh`.
const COUNTRIES: [&str; 244] = [
    "ac", "ad", "ae", "af", "ag", "ai", "al", "am", "ao", "aq", "ar", "as", "at", "au", "aw", "ax",
    "az", "ba", "bb", "bd", "be", "bf", "bg", "bh", "bi", "bj", "bm", "bn", "bo", "br", "bs", "bt",
    "bv", "bw", "by", "bz", "ca", "cc", "cd", "cf", "cg", "ch", "ci", "ck", "cl", "cm", "cn", "co",
    "cr", "cu", "cv", "cw", "cx", "cy", "cz", "de", "dj", "dk", "dm", "do", "dz", "ec", "ee", "eg",
    "er", "es", "et", "eu", "fi", "fj", "fk", "fm", "fo", "fr", "ga", "gb", "gd", "ge", "gf", "gg",
    "gh", "gi", "gl", "gm", "gn", "gp", "gq", "gr", "gs", "gt", "gu", "gw", "gy", "hk", "hm", "hn",
    "hr", "ht", "hu", "id", "ie", "il", "im", "in", "io", "iq", "ir", "is", "it", "je", "jm", "jo",
    "jp", "ke", "kg", "kh", "ki", "km", "kn", "kp", "kr", "kw", "ky", "kz", "la", "lb", "lc", "li",
    "lk", "lr", "ls", "lt", "lu", "lv", "ly", "ma", "mc", "me", "mg", "mh", "mk", "ml", "mm", "mn",
    "mo", "mp", "mq", "mr", "ms", "mt", "mu", "mv", "mw", "mx", "my", "mz", "na", "nc", "ne", "nf",
    "ng", "ni", "nl", "no", "np", "nr", "nu", "nz", "om", "pa", "pe", "pf", "pg", "ph", "pk", "pl",
    "pm", "pn", "pr", "ps", "pt", "pw", "qa", "re", "ro", "ru", "rw", "sa", "sb", "sc", "sd", "se",
    "sg", "si", "sj", "sk", "sl", "sm", "sn", "so", "sr", "ss", "st", "su", "sv", "sx", "sy", "sz",
    "tc", "td", "tf", "tg", "th", "tj", "tk", "tl", "tm", "tn", "to", "tr", "tt", "tv", "tw", "tz",
    "ua", "ug", "uk", "us", "uy", "uz", "va", "vc", "ve", "vg", "vi", "vn", "vu", "wf", "ws", "ye",
    "yt", "za", "zm", "zw",
];

/// The endings written in letters other than Latin that know small and capital.
const IN_OTHER_LETTERS: [&str; 23] = [
    "vermögensberater",
    "vermögensberatung",
    "ελ",
    "ευ",
    "бг",
    "бел",
    "дети",
    "ею",
    "католик",
    "ком",
    "мкд",
    "мон",
    "москва",
    "онлайн",
    "орг",
    "рус",
    "рф",
    "сайт",
    "срб",
    "укр",
    "қаз",
    "հայ",
    "გე",
];

/// The site these words name while the link leads to another, as it is shown to a person.
///
/// The words are read in pieces first, as the elements of the message cut them, and then as the one
/// text they make. In `example.com` with `.example.net` after it in letters of the color they stand
/// on, a person reads the piece; in `exam` with `ple.com` in bold after it, the whole.
pub(in crate::infrastructure::html) fn another_site(words: &str, opens: &str) -> Option<String> {
    let opens = Url::parse(opens).ok()?;
    let host = opens.host_str()?;
    let elsewhere = |words: &str| {
        sites_in(words)
            .iter()
            .find_map(|named| other_than(host, named))
    };

    let whole = words.replace(CUT, "");
    pieces_of(words)
        .find_map(elsewhere)
        .or_else(|| elsewhere(&whole))
        .or_else(|| {
            whole
                .contains(TURNS_AROUND)
                .then(|| whole.chars().rev().collect::<String>())
                .and_then(|turned| elsewhere(&turned))
        })
}

/// The words as elements cut them, where they are cut at all, each without the rest of a name that
/// began in the one before.
fn pieces_of(words: &str) -> impl Iterator<Item = &str> {
    let cut = words.contains(CUT);
    let mut goes_on = false;

    words.split(CUT).filter(move |_| cut).map(move |piece| {
        let begins = match goes_on {
            true => piece.trim_start_matches(in_a_name),
            false => piece,
        };
        if let Some(last) = piece.chars().next_back() {
            goes_on = in_a_name(last);
        }
        begins
    })
}

/// Every site this text names, in the order they stand.
fn sites_in(text: &str) -> Vec<String> {
    let mut sites = Vec::new();
    let mut read_to = 0;

    for link in links_in(text) {
        named_alone(text, read_to..link.at.start, &mut sites);
        read_to = link.at.end;
        let Some(host) = link.url.host_str() else {
            continue;
        };

        // What stands before an `@` in an address is who signs in there, and reads as where it leads.
        let written = &text[link.at];
        let place = written.split_once("//").map_or(written, |(_, place)| place);
        let place = place.split(['/', '?', '#']).next().unwrap_or_default();
        if let Some((signs_in, _)) = place.rsplit_once('@') {
            named_alone(signs_in, 0..signs_in.len(), &mut sites);
        }
        sites.push(host.to_owned());
    }
    named_alone(text, read_to..text.len(), &mut sites);

    sites
}

/// The sites named within a stretch of a text by their names alone, as `example.com` is.
fn named_alone(text: &str, within: std::ops::Range<usize>, sites: &mut Vec<String>) {
    let mut at = within.start;

    while let Some(found) = text[at..within.end].find(in_a_name) {
        let begins = at + found;
        let ends = text[begins..within.end]
            .find(|character| !in_a_name(character))
            .map_or(within.end, |found| begins + found);
        at = ends;

        let before = &text[..begins];
        if (before.ends_with(NOT_AFTER) && !before.ends_with("//"))
            || text[ends..].starts_with(NOT_BEFORE)
        {
            continue;
        }
        // Between two dots in a row no name goes on.
        sites.extend(
            text[begins..ends]
                .split("..")
                .map(|name| name.trim_matches(['.', '-', '_']))
                .filter(|name| is_a_site(name))
                .map(str::to_owned),
        );
    }
}

/// Whether a name can go on with this character.
fn in_a_name(character: char) -> bool {
    match character.is_ascii() {
        true => character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_'),
        false => character.is_lowercase() || character.is_uppercase(),
    }
}

/// Whether this is the name of a site: one with an ending that sites have, and with a letter before
/// the ending of a country, since a number before one is a time or a measure, `5.pm` or `3.cm`.
fn is_a_site(name: &str) -> bool {
    let Some((owner, ending)) = name.rsplit_once('.') else {
        return false;
    };
    let ending = &*ending.to_lowercase();

    let ends_as_one = COMMON.contains(&ending)
        || IN_OTHER_LETTERS.contains(&ending)
        || ending.starts_with("xn--")
        || (COUNTRIES.contains(&ending) && owner.contains(char::is_alphabetic));

    ends_as_one && name.chars().count() <= LONGEST_NAME
}

/// The site under this name as a person is shown it, where it is another than the one at `host`.
fn other_than(host: &str, named: &str) -> Option<String> {
    if is_one_site(host, &named.to_ascii_lowercase()) {
        return None;
    }

    // Compared as the standard writes it: a name in other letters, or in wide ones, has one spelling.
    let named = idna::domain_to_ascii(named).ok()?;
    (!is_one_site(host, &named)).then(|| idna::domain_to_unicode(&named).0)
}

/// Whether two names are of one site: the same name, or one that lies under the other. The dot that
/// may stand at the end of a whole name changes nothing.
fn is_one_site(one: &str, other: &str) -> bool {
    let [one, other] = [one, other].map(|name| {
        let name = name.strip_suffix('.').unwrap_or(name);
        name.strip_prefix("www.").unwrap_or(name)
    });
    let lies_under = |name: &str, above: &str| {
        name.strip_suffix(above)
            .is_some_and(|before| before.is_empty() || before.ends_with('.'))
    };

    lies_under(one, other) || lies_under(other, one)
}

#[cfg(test)]
#[path = "pretending_tests.rs"]
mod tests;
