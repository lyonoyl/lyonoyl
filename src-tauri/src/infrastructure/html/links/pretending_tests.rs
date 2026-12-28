use super::*;

/// The site these words name on a link that opens `https://example.com/`.
fn named(words: &str) -> Option<String> {
    another_site(words, "https://example.com/")
}

#[test]
fn a_link_that_leads_where_it_says_pretends_nothing() {
    for (words, opens) in [
        ("example.com", "https://example.com/"),
        ("https://example.com/a?b=c", "https://example.com/other"),
        ("http://example.com", "https://example.com/"),
        ("www.example.com", "https://example.com/"),
        ("example.com", "https://www.example.com/"),
        ("EXAMPLE.Com", "https://example.com/"),
        ("example.com:8080", "https://example.com:8080/"),
        ("Read it on example.com.", "https://example.com/"),
        ("example.com", "https://example.com./"),
        ("https://example.com./a", "https://example.com/"),
        // One place under the other is the same site's.
        ("example.com", "https://click.mail.example.com/"),
        ("shop.example.com", "https://example.com/"),
        ("shop.example.com", "https://www.example.com/"),
        ("www.example.com", "https://shop.example.com/"),
        ("http://192.0.2.7/", "http://192.0.2.7/a"),
        // In whichever spelling the name is written.
        ("ζήτα.example.com", "https://xn--jxagn1d.example.com/"),
        ("ΖΉΤΑ.example.com", "https://xn--jxagn1d.example.com/"),
        ("xn--jxagn1d.example.com", "https://ζήτα.example.com/"),
        ("https://ζήτα.example.com/", "https://ζήτα.example.com/"),
        ("ｅｘａｍｐｌｅ.com", "https://example.com/"),
    ] {
        assert_eq!(another_site(words, opens), None, "{words} on {opens}");
    }
}

#[test]
fn a_link_that_names_another_site_is_told_by_it() {
    for (words, site) in [
        ("example.net", "example.net"),
        ("Example.NET", "example.net"),
        ("https://example.net/login?next=example.com", "example.net"),
        ("HTTP://EXAMPLE.NET", "example.net"),
        ("www.example.net/login", "www.example.net"),
        ("Sign in at example.net, please", "example.net"),
        ("(example.net)", "example.net"),
        ("“example.net”", "example.net"),
        ("example.net/login", "example.net"),
        ("//example.net/login", "example.net"),
        ("see...example.net...", "example.net"),
        ("_example.net_", "example.net"),
        ("http://192.0.2.7/", "192.0.2.7"),
        // A name that only begins or ends as the one it leads to.
        ("example.com.example.net", "example.com.example.net"),
        ("notexample.com", "notexample.com"),
        ("example.community.net", "example.community.net"),
        // One letter of it from another alphabet.
        ("ex\u{430}mple.com", "ex\u{430}mple.com"),
        ("quorin.it", "quorin.it"),
        ("quorin.co.uk", "quorin.co.uk"),
        ("Quorin.РФ", "quorin.рф"),
        ("xn--jxagn1d.example.net", "ζήτα.example.net"),
        // Written among letters that no space parts from it.
        ("请访问example.net查看", "example.net"),
    ] {
        assert_eq!(named(words).as_deref(), Some(site), "{words}");
    }
}

#[test]
fn the_first_of_several_that_leads_elsewhere_is_named() {
    assert_eq!(
        named("example.com, example.net, example.org").as_deref(),
        Some("example.net")
    );
    assert_eq!(
        named("https://example.com or https://example.org or example.net").as_deref(),
        Some("example.org")
    );
}

#[test]
fn words_that_name_no_site_name_none() {
    for words in [
        "",
        " ",
        "Read more",
        "Unsubscribe",
        "...",
        // Somebody to write to: the address mail came to stands on links to its settings.
        "zeta@example.net",
        "Write to zeta@example.net.",
        "mailto:zeta@example.net",
        "zeta.me@example.net",
        // A piece of an address, or of a path.
        "?to=example.net",
        "docs/example.net",
        "@example.net",
        // Numbers, times, and measures.
        "1.10.2",
        "192.0.2.7",
        "5.pm",
        "3.5.cm",
        // Files and code.
        "README.md",
        "main.rs",
        "Node.js",
        "report.pdf",
        "logger.info(message)",
        "e.g. this, i.e. that",
        // The end of a sentence and the start of the next.
        "Thank you.Yours",
        "谢谢。It",
    ] {
        assert_eq!(named(words), None, "{words:?}");
    }
}

#[test]
fn a_site_in_front_of_the_host_is_not_where_the_address_leads() {
    // Everything up to the `@` is who signs in, and a browser goes to what follows.
    let written = "https://example.net@example.com/";
    assert_eq!(
        another_site(written, written).as_deref(),
        Some("example.net")
    );
    let with_a_path_in_it = "https://www.example.net%2Flogin:x@example.com/";
    assert_eq!(
        another_site(with_a_path_in_it, with_a_path_in_it).as_deref(),
        Some("www.example.net")
    );

    for written in [
        "https://zeta@example.com/",
        "https://zeta:secret@example.com/",
        // An `@` in the path signs nobody in.
        "https://example.com/@example.net",
        "https://example.com/to:example.net@here",
        "https://example.com/?to=zeta@example.net",
    ] {
        assert_eq!(another_site(written, written), None, "{written}");
    }
}

#[test]
fn a_name_cut_by_an_element_is_read_in_pieces_and_whole() {
    // What follows the cut may be written so that nobody sees it.
    assert_eq!(
        named("example.net\0.example.com").as_deref(),
        Some("example.net")
    );
    assert_eq!(
        named("example.net\0/\0example.com").as_deref(),
        Some("example.net")
    );
    assert_eq!(
        named("example.com/\0example.net").as_deref(),
        Some("example.net")
    );
    // And a name in several pieces is the one they make.
    assert_eq!(named("exam\0ple.net").as_deref(), Some("example.net"));
    assert_eq!(named("example\0.\0net").as_deref(), Some("example.net"));

    // The rest of a name is not a name.
    for words in [
        "exam\0ple.com",
        "exam\0\0ple.com",
        "\0www.\0example\0.com\0",
        "shop.\0example.com",
        "e\0xample.com",
        "example.com\0/sale",
    ] {
        assert_eq!(named(words), None, "{words:?}");
    }
}

#[test]
fn a_name_written_backwards_and_turned_around_is_read_as_it_is_shown() {
    assert_eq!(named("\u{202E}ten.elpmaxe").as_deref(), Some("example.net"));
    assert_eq!(named("\u{202E}moc.elpmaxe"), None);
    assert_eq!(named("ten.elpmaxe"), None, "backwards on the screen too");
}

#[test]
fn a_link_that_opens_no_site_is_never_told_by_one() {
    for opens in ["mailto:zeta@example.com", "nothing at all", ""] {
        assert_eq!(another_site("example.net", opens), None, "{opens:?}");
    }
}

#[test]
fn a_name_longer_than_any_site_bears_is_none() {
    let long = |letters: usize| format!("{}.net", "a".repeat(letters));

    assert_eq!(named(&long(249)), Some(long(249)), "253 characters");
    assert_eq!(named(&long(250)), None, "254 characters");
}

#[test]
fn the_endings_are_written_as_names_are_compared() {
    for ending in COMMON.iter().chain(&COUNTRIES).chain(&IN_OTHER_LETTERS) {
        assert_eq!(*ending, ending.to_lowercase(), "{ending}");
        assert!(
            ending.chars().all(in_a_name),
            "{ending} is never read whole"
        );
    }
    assert!(COUNTRIES.iter().all(|ending| ending.len() == 2));
}
