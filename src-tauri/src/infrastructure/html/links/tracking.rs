//! The tags in an address that only track.
//!
//! An address in mail often carries more than where it leads. A tag says which mailing brought
//! somebody, and often which reader of it, and the page opens the same without one. So a link is
//! offered without them, and the person asked about it is told how many were taken out: the address
//! they are shown is the one that is copied and the one that opens.
//!
//! Everything else stays as it was written. A parameter these lists do not name may be what finds
//! the page, and a link can still say who followed it, in its path or by leading somewhere that
//! sends them on: one without tags is not one that tells nobody anything, and nothing here says so.

use std::borrow::Cow;

use url::{form_urlencoded, Url};

/// The tags that only track, by the names they are written under, in small letters.
///
/// Each stands for a click, a mailing, or a reader in somebody's statistics, and finds nothing on
/// any page. One that does something besides is not here: by Marketo's `mkt_tok`, its page for
/// leaving a mailing knows who is leaving. Nor is a name plain enough to mean something else on
/// some site: a tag left in tells somebody something, and a parameter taken out by mistake breaks
/// the link.
const TAGS: [&str; 56] = [
    // Google's advertising.
    "dclid",
    "gad_campaignid",
    "gad_source",
    "gbraid",
    "gclid",
    "gclsrc",
    "srsltid",
    "wbraid",
    // Facebook and Instagram.
    "fb_action_ids",
    "fb_action_types",
    "fb_ref",
    "fb_source",
    "fbclid",
    "igsh",
    "igshid",
    // The other networks an advertisement is bought from.
    "epik",
    "li_fat_id",
    "msclkid",
    "rdt_cid",
    "ttclid",
    "twclid",
    "yclid",
    "ymclid",
    "ysclid",
    // The services a mailing is sent through.
    "__hsfp",
    "__hssc",
    "__hstc",
    "__s",
    "_bhlid",
    "_hsenc",
    "_hsmi",
    "_kx",
    "ck_subscriber_id",
    "hsctatracking",
    "mc_cid",
    "mc_eid",
    "ml_subscriber",
    "ml_subscriber_hash",
    "oly_anon_id",
    "oly_enc_id",
    "vero_conv",
    "vero_id",
    // The services visits are counted by.
    "_branch_match_id",
    "_branch_referrer",
    "_openstat",
    "cm_mmc",
    "piwik_campaign",
    "piwik_kwd",
    "pk_campaign",
    "pk_cid",
    "pk_content",
    "pk_keyword",
    "pk_kwd",
    "pk_medium",
    "pk_source",
    "wickedid",
];

/// What the names of a whole family of such tags begin with: every counter of visits reads
/// `utm_`, and Matomo writes `mtm_`.
const FAMILIES: [&str; 2] = ["utm_", "mtm_"];

/// What the name an address carries its own seal under is, or ends with after a `-` or a `_`, as
/// `x-amz-signature` does. What is sealed is often the whole of the address, so nothing is taken out
/// of one that carries a seal: a link that confirms who somebody is would stop opening.
const SEALS: [&str; 3] = ["hmac", "sig", "signature"];

/// An address without the tags that only track, and how many were taken out of it.
pub fn without_tags(mut address: Url) -> (Url, u32) {
    // What follows the `?` of a `mailto:` is the message it asks for.
    let Some(query) = address.query().filter(|_| address.scheme() != "mailto") else {
        return (address, 0);
    };

    let parameters: Vec<&str> = query.split('&').collect();
    if parameters.iter().any(|written| is_named(written, seals)) {
        return (address, 0);
    }

    let kept: Vec<&str> = parameters
        .iter()
        .copied()
        .filter(|written| !is_named(written, only_tracks))
        .collect();
    let taken_out = parameters.len() - kept.len();
    if taken_out == 0 {
        return (address, 0);
    }

    // Where nothing is written among the parameters left, the `?` they stood after goes as well.
    let nothing_left = kept.iter().all(|written| written.is_empty());
    address.set_query((!nothing_left).then(|| kept.join("&")).as_deref());

    (address, u32::try_from(taken_out).unwrap_or(u32::MAX))
}

/// Whether the name a parameter is written under answers `asked`: with what was written escaped read,
/// in small letters, and without the `amp;` left before it in an address escaped twice on its way
/// into the markup.
fn is_named(parameter: &str, asked: fn(&str) -> bool) -> bool {
    let written = parameter.split('=').next().unwrap_or_default();
    let name = form_urlencoded::parse(written.as_bytes())
        .next()
        .map_or(Cow::Borrowed(""), |(name, _)| name)
        .to_ascii_lowercase();

    asked(name.trim_start_matches("amp;"))
}

fn only_tracks(name: &str) -> bool {
    TAGS.contains(&name) || FAMILIES.iter().any(|family| name.starts_with(family))
}

fn seals(name: &str) -> bool {
    SEALS.iter().any(|seal| {
        name.strip_suffix(seal)
            .is_some_and(|before| before.is_empty() || before.ends_with(['-', '_']))
    })
}

#[cfg(test)]
#[path = "tracking_tests.rs"]
mod tests;
