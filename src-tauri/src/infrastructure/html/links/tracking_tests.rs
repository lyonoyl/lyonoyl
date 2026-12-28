use std::hint::black_box;

use super::*;
use crate::infrastructure::html::openable;
use crate::testing::cost::{growth, AS_THE_LENGTH};

/// The address a link written so is offered as, and how many tags were taken out of it.
fn offered(written: &str) -> (String, u32) {
    let (address, tags) = without_tags(openable(written).expect("an address this build opens"));

    (address.into(), tags)
}

/// Holds that a link is offered as it was written, with nothing taken out of it.
fn stays(written: &str) {
    assert_eq!(offered(written), (written.to_owned(), 0));
}

#[test]
fn a_tag_is_taken_out_and_the_rest_stays_in_its_order() {
    assert_eq!(
        offered("https://example.com/news?utm_source=letter&id=7&fbclid=abc&page=2#part"),
        ("https://example.com/news?id=7&page=2#part".to_owned(), 2)
    );
}

#[test]
fn an_address_with_nothing_but_tags_is_left_without_a_question_mark() {
    assert_eq!(
        offered("https://example.com/news?utm_source=letter&utm_medium=email#part"),
        ("https://example.com/news#part".to_owned(), 2)
    );
    for written in ["?gclid", "?&gclid=abc", "?&&gclid=abc&"] {
        assert_eq!(
            offered(&format!("https://example.com/{written}")),
            ("https://example.com/".to_owned(), 1),
            "{written}"
        );
    }
}

#[test]
fn an_address_without_tags_stays_as_it_is_written() {
    for written in [
        "https://example.com/news",
        "https://example.com/news?",
        "https://example.com/news?&&",
        "https://example.com/news?id",
        "https://example.com/news?=7",
        "https://example.com/news?id=7&id=8&&next=%2Fa%3Fb&plus=a+b&space=a%20b",
        "https://example.com/news?name=%D0%B6&quote=%27#utm_source=letter",
        "https://zeta:word@example.com:8443/a;b/c?q=1",
        "http://192.0.2.7/news?id=7",
    ] {
        stays(written);
    }
}

#[test]
fn what_stays_beside_a_tag_is_not_written_anew() {
    // Taking the parameters apart and putting them together again would write a space as `+`, and
    // a site that asks for the one it gave out would be asked for another.
    assert_eq!(
        offered("https://example.com/?a=1%202&&b=c+d&utm_id=5&e=%2f&f"),
        ("https://example.com/?a=1%202&&b=c+d&e=%2f&f".to_owned(), 1)
    );
}

#[test]
fn a_tag_is_known_however_its_name_is_written() {
    for written in [
        "UTM_Source=letter",
        "hsCtaTracking=abc",
        "utm%5Fsource=letter",
        "%75%74%6D_source=letter",
        "utm_source",
        "utm_source=",
        "utm_source=a=b",
        "utm_something_new=1",
        "amp;utm_source=letter",
    ] {
        assert_eq!(
            offered(&format!("https://example.com/?id=7&{written}")),
            ("https://example.com/?id=7".to_owned(), 1),
            "{written}"
        );
    }
}

#[test]
fn a_name_that_only_looks_like_a_tag_stays() {
    for written in [
        "utm=1",
        "xutm_source=1",
        "my_gclid=1",
        "fbclid2=1",
        "gclid.=1",
        "next=utm_source",
        "next=%26utm_source%3Dletter",
        "url=https%3A%2F%2Fexample.net%2F%3Futm_source%3Dletter",
    ] {
        stays(&format!("https://example.com/?{written}"));
    }
}

#[test]
fn a_parameter_that_does_more_than_track_stays() {
    // By it, the page for leaving a mailing knows who is leaving.
    stays("https://example.com/unsubscribe?mkt_tok=abc");
}

#[test]
fn an_address_that_carries_a_seal_is_left_whole() {
    // What is sealed may be every parameter there is: without one of them the site refuses the
    // link, and it is by such links that people confirm who they are.
    for seal in [
        "hmac",
        "sig",
        "SIG",
        "signature",
        "X-Amz-Signature",
        "oauth_signature",
    ] {
        stays(&format!(
            "https://example.com/confirm?id=7&utm_source=letter&{seal}=abc"
        ));
    }

    // A name that only ends in the same letters seals nothing.
    for named in ["design", "sigma", "newsig"] {
        assert_eq!(
            offered(&format!(
                "https://example.com/?utm_source=letter&{named}=abc"
            )),
            (format!("https://example.com/?{named}=abc"), 1),
        );
    }
}

#[test]
fn a_mail_link_is_left_as_it_is_written() {
    // What follows its `?` is the message it asks for, headers and text.
    stays("mailto:zeta@example.com?subject=Hello&utm_source=letter");
}

#[test]
fn nothing_more_is_taken_out_of_an_address_already_without_tags() {
    let written = openable("https://example.com/?a=1&utm_source=b&gclid=c&d").expect("read");
    let (once, tags) = without_tags(written);
    assert_eq!(tags, 2);

    assert_eq!(without_tags(once.clone()), (once, 0));
}

#[test]
fn every_name_is_written_as_it_is_compared_and_once() {
    let mut names: Vec<&str> = TAGS
        .iter()
        .chain(&FAMILIES)
        .chain(&SEALS)
        .copied()
        .collect();
    let many = names.len();

    assert!(names.iter().all(|name| *name == name.to_ascii_lowercase()));
    assert!(
        TAGS.iter()
            .all(|tag| !FAMILIES.iter().any(|family| tag.starts_with(family))),
        "a tag is named beside the family it belongs to"
    );

    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), many, "a name is written twice");
}

#[test]
fn an_address_is_read_in_time_however_many_parameters_it_has() {
    for parameter in ["a&", "utm_source=a&"] {
        let grew = growth(
            |many| {
                openable(&format!("https://example.com/?{}", parameter.repeat(many)))
                    .expect("an address")
            },
            |address| {
                black_box(without_tags(address.clone()));
            },
            500,
        );

        assert!(grew < AS_THE_LENGTH, "{parameter} {grew}");
    }
}
