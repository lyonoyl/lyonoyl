use super::*;

fn read(link: &str) -> MailLink {
    MailLink::parse(link).expect("a mail link")
}

#[test]
fn reads_the_address_a_link_is_to() {
    let link = read("mailto:zeta@example.com");

    assert_eq!(link.to(), ["zeta@example.com"]);
    assert!(link.cc().is_empty() && link.bcc().is_empty());
    assert_eq!((link.subject(), link.body()), ("", ""));
}

#[test]
fn reads_all_five_fields() {
    let link = read(
        "mailto:zeta@example.com?cc=kappa@example.net&bcc=sigma@example.org\
         &subject=The%20quarter&body=First%20line%0D%0ASecond%20line",
    );

    assert_eq!(link.to(), ["zeta@example.com"]);
    assert_eq!(link.cc(), ["kappa@example.net"]);
    assert_eq!(link.bcc(), ["sigma@example.org"]);
    assert_eq!(link.subject(), "The quarter");
    assert_eq!(link.body(), "First line\nSecond line");
}

#[test]
fn takes_every_address_from_the_link_and_its_to_fields() {
    let link = read("mailto:zeta@example.com,kappa@example.net?to=sigma@example.org");

    assert_eq!(
        link.to(),
        ["zeta@example.com", "kappa@example.net", "sigma@example.org"]
    );
}

#[test]
fn reads_an_address_whose_comma_is_written_in_percent_signs() {
    let link = read("mailto:zeta@example.com%2Ckappa@example.net");

    assert_eq!(link.to(), ["zeta@example.com", "kappa@example.net"]);
}

#[test]
fn reads_the_scheme_and_the_field_names_however_they_are_written() {
    let link = read("MailTo:zeta@example.com?SUBJECT=Hello&%43c=kappa@example.net");

    assert_eq!(link.subject(), "Hello");
    assert_eq!(link.cc(), ["kappa@example.net"]);
}

#[test]
fn keeps_a_plus_sign_as_a_plus_sign() {
    let link = read("mailto:zeta+news@example.com?subject=one+two");

    assert_eq!(link.to(), ["zeta+news@example.com"]);
    assert_eq!(link.subject(), "one+two");
}

#[test]
fn keeps_the_address_and_not_the_name_written_beside_it() {
    // The name holds a comma and an address of its own, and neither counts.
    let link = read(
        "mailto:%22Sigma%20%3Csigma@example.org%3E%2C%20Quorin%22%20%3Czeta@example.com%3E,\
         kappa@example.net",
    );

    assert_eq!(link.to(), ["zeta@example.com", "kappa@example.net"]);
}

#[test]
fn passes_over_a_file_to_attach_and_every_other_header() {
    let link = read(
        "mailto:zeta@example.com?attach=/etc/hosts&attachment=file:///Users&in-reply-to=%3Cone@example.com%3E\
         &from=kappa@example.net&x-mailer=anything",
    );

    assert_eq!(link, read("mailto:zeta@example.com"));
}

#[test]
fn keeps_a_subject_on_one_line_so_it_cannot_add_a_header() {
    let link = read("mailto:zeta@example.com?subject=Hello%0D%0ABcc:%20sigma@example.org");

    assert_eq!(link.subject(), "Hello  Bcc: sigma@example.org");
    assert!(link.bcc().is_empty());
}

#[test]
fn leaves_out_an_address_carrying_a_line_break() {
    let link = read("mailto:zeta@example.com%0D%0ABcc:%20sigma@example.org,kappa@example.net");

    assert_eq!(link.to(), ["kappa@example.net"]);
    assert!(link.bcc().is_empty());
}

#[test]
fn leaves_out_an_address_that_reverses_the_text_around_it() {
    let link = read("mailto:zeta%E2%80%AEmoc.elpmaxe@example.com,kappa@example.net");

    assert_eq!(link.to(), ["kappa@example.net"]);
}

#[test]
fn leaves_every_mark_that_reverses_text_out_of_the_subject() {
    for mark in [
        "%D8%9C",
        "%E2%80%8E",
        "%E2%80%8F",
        "%E2%80%AA",
        "%E2%80%AB",
        "%E2%80%AC",
        "%E2%80%AD",
        "%E2%80%AE",
        "%E2%81%A6",
        "%E2%81%A7",
        "%E2%81%A8",
        "%E2%81%A9",
    ] {
        let link = read(&format!("mailto:?subject=Invoice{mark}fdp.exe"));

        assert_eq!(link.subject(), "Invoicefdp.exe", "{mark}");
    }
}

#[test]
fn leaves_out_an_address_that_is_not_one() {
    let link = read(
        "mailto:Zeta%20Quorin,%FF@example.com,,%3Csigma@example.org,zeta,@example.com,zeta@,\
         zeta%07@example.com,zeta%20quorin@example.com,kappa@example.net",
    );

    assert_eq!(link.to(), ["kappa@example.net"]);
}

#[test]
fn keeps_the_line_ends_and_tabs_of_a_text_and_no_other_control_character() {
    let link = read("mailto:?body=one%0Atwo%0Dthree%09four%07%1Bfive");

    assert_eq!(link.body(), "one\ntwo\nthree\tfourfive");
}

#[test]
fn reads_letters_from_any_script() {
    let link = read("mailto:zeta@example.com?subject=%D0%9F%D1%80%D0%B8%D0%B2%D0%B5%D1%82");

    assert_eq!(link.subject(), "Привет");
    assert_eq!(read("mailto:?subject=caf%c3%a9").subject(), "café");
}

#[test]
fn reads_a_percent_sign_without_digits_as_itself() {
    let link = read("mailto:zeta@example.com?subject=100%&body=50%2");

    assert_eq!(link.subject(), "100%");
    assert_eq!(link.body(), "50%2");
}

#[test]
fn takes_the_first_subject_and_the_first_text() {
    let link = read("mailto:?subject=first&subject=second&body=one&body=two");

    assert_eq!((link.subject(), link.body()), ("first", "one"));
}

#[test]
fn passes_over_a_fragment_and_a_field_without_a_value() {
    let link = read("mailto:zeta@example.com?subject&cc=kappa@example.net#somewhere");

    assert_eq!(link.to(), ["zeta@example.com"]);
    assert_eq!(link.cc(), ["kappa@example.net"]);
    assert_eq!(link.subject(), "");
    assert_eq!(read("mailto:?subject&subject=Hello").subject(), "Hello");
}

#[test]
fn reads_a_link_naming_nothing_as_an_empty_message() {
    assert_eq!(read("mailto:"), MailLink::default());
    assert_eq!(read("  mailto:?  "), MailLink::default());
}

#[test]
fn refuses_what_is_not_a_mail_link() {
    for link in [
        "",
        "mailto",
        "https://example.com",
        "mailtox:zeta@example.com",
        "zeta@example.com",
    ] {
        assert_eq!(
            MailLink::parse(link),
            Err(MailLinkRefused::NotAMailLink),
            "{link}"
        );
    }
}

#[test]
fn refuses_a_link_past_the_longest_one_read() {
    let at_most = format!(
        "mailto:?body={}",
        "a".repeat(LONGEST_LINK - "mailto:?body=".len())
    );
    let past = format!("{at_most}a");

    assert!(MailLink::parse(&at_most).is_ok());
    assert_eq!(MailLink::parse(&past), Err(MailLinkRefused::TooLong));
}

#[test]
fn cuts_a_subject_and_a_text_at_their_longest() {
    // Three bytes each, so the longest text ends inside one and is cut at its start.
    let subject = "ж".repeat(LONGEST_SUBJECT + 5);
    let body = "€".repeat(LONGEST_BODY / 3 + 10);
    let link = read(&format!("mailto:?subject={subject}&body={body}"));

    assert_eq!(link.subject().chars().count(), LONGEST_SUBJECT);
    assert_eq!(link.body().len(), LONGEST_BODY - LONGEST_BODY % 3);
    assert!(link.body().chars().all(|c| c == '€'));

    let longest = "a".repeat(LONGEST_BODY);
    assert_eq!(read(&format!("mailto:?body={longest}")).body(), longest);
    assert_eq!(read(&format!("mailto:?body={longest}a")).body(), longest);
}

#[test]
fn keeps_at_most_the_addresses_a_field_holds() {
    let many: Vec<String> = (0..MOST_ADDRESSES + 3)
        .map(|n| format!("zeta{n}@example.com"))
        .collect();
    let link = read(&format!("mailto:{}", many.join(",")));

    assert_eq!(link.to().len(), MOST_ADDRESSES);
    assert_eq!(link.to()[MOST_ADDRESSES - 1], many[MOST_ADDRESSES - 1]);
}

#[test]
fn the_offer_waits_three_days_after_the_first_account() {
    let added = 1_000_000;

    assert!(!offer_due(added, added));
    assert!(!offer_due(added, added + OFFER_WAITS));
    assert!(offer_due(added, added + OFFER_WAITS + 1));
    // A clock set back is not time passing.
    assert!(!offer_due(added, added - 10 * OFFER_WAITS));
}

#[test]
fn leaves_out_an_address_past_the_longest_one_kept() {
    let longest = format!(
        "{}@example.com",
        "z".repeat(LONGEST_ADDRESS - "@example.com".len())
    );
    let past = format!("z{longest}");
    let link = read(&format!("mailto:{longest},{past}"));

    assert_eq!(link.to(), [longest]);
}
