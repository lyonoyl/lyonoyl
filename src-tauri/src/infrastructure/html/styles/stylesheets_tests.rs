use super::*;
use crate::testing::cost::{growth, AS_THE_LENGTH};

/// What is kept of a sheet with nothing kept before it, every picture answered "never arriving".
fn kept(css: &str) -> String {
    rebuilt(css, &mut Room::whole(), &mut |_| ThePicture::NeverArriving).0
}

#[test]
fn a_rule_about_elements_by_their_names_is_kept() {
    for (written, passed_on) in [
        ("td { padding: 8px }", "td{padding:8px}"),
        ("p{color:red}td{color:#333;}", "p{color:red}td{color:#333}"),
        ("TD:Hover{color:red}", "td:hover{color:red}"),
        ("*{margin:0}", "*{margin:0}"),
        ("table  tr\n td{color:red}", "table tr td{color:red}"),
        ("ul>li + li{color:red}", "ul>li+li{color:red}"),
        (
            "a:link, a:visited{color:red}",
            "a:link,a:visited{color:red}",
        ),
        ("td > :first-child{margin:0}", "td>:first-child{margin:0}"),
        (
            "tr:nth-child(even){background:#eee}",
            "tr:nth-child(even){background:#eee}",
        ),
        ("p{color:red!important}", "p{color:red!important}"),
        (
            "p{font-family:\"Segoe UI\",Arial}",
            "p{font-family:\"Segoe UI\",Arial}",
        ),
    ] {
        assert_eq!(kept(written), passed_on, "of {written}");
        assert_eq!(kept(passed_on), passed_on, "written anew once more");
    }
}

#[test]
fn a_rule_nothing_in_a_cleaned_message_answers_to_is_left_behind() {
    // No class, no identifier, and no attribute to look for is left there, so the rule would do
    // nothing. What stands beside such a selector is judged on its own.
    for written in [
        ".card{color:red}",
        "#top{color:red}",
        "p.card{color:red}",
        "td[width]{color:red}",
        "[dir=\"rtl\"] p{color:red}",
        ".card p{color:red}",
        "o\\:p{color:red}",
    ] {
        assert_eq!(kept(written), "", "of {written}");
    }

    assert_eq!(kept("p, .card, h1{color:red}"), "p,h1{color:red}");
}

#[test]
fn a_selector_the_engine_would_search_the_page_for_is_left_behind() {
    for selector in [
        "p:has(b)",
        "p:nth-last-child(2)",
        "p:nth-child(3)",
        "p:not(b)",
        "p:is(b,i)",
        "p::before",
        "p:before",
        "p::first-letter",
        "p~b",
        "p &",
        "p>",
        ">p",
        ">p b",
        "p>>b",
        "p>+b",
        "",
        ":",
        "1p",
    ] {
        assert_eq!(kept(&format!("{selector}{{color:red}}")), "", "{selector}");
    }

    assert_ne!(kept("table tr td p{color:red}"), "", "four names");
    assert_eq!(kept("table tr td p b{color:red}"), "", "five names");
}

#[test]
fn what_a_sheet_brings_in_names_or_animates_is_left_behind_and_the_rule_after_it_stays() {
    for before in [
        "@charset \"utf-8\";",
        "@import 'x';",
        "@import url(https://example.com/css2?a=1;b=2);",
        "@import url(\"https://example.com/css2?a=1;b=2\");",
        "@font-face{font-family:x;src:url(https://example.com/x.woff2)}",
        "@keyframes x{from{color:red}to{color:blue}}",
        "@supports (display:grid){p{color:blue}}",
        "@layer x{p{color:blue}}",
        "@page{margin:0}",
        "@mediax{p{color:blue}}",
        "@media-x{p{color:blue}}",
        "<!--",
        "--> <!--",
        "/* p{color:blue} */",
        "/* it's */",
        ".x{color:blue}",
        ".x{content:'}'}",
        ".x{content:\"\\\"}\"}",
        ".x{color:blue;b{color:blue}}",
    ] {
        assert_eq!(
            kept(&format!("{before} p{{color:red}} -->")),
            "p{color:red}",
            "after {before}"
        );
    }
}

#[test]
fn a_rule_for_some_screens_is_kept_with_its_condition() {
    for (written, passed_on) in [
        (
            "@media only screen and (max-width:639px){td{display:block!important}.x{color:red}}",
            "@media only screen and (max-width:639px){td{display:block!important}}",
        ),
        (
            "@MEDIA (prefers-color-scheme: dark) { p { color: #fff } } p{color:red}",
            "@media (prefers-color-scheme: dark){p{color:#fff}}p{color:red}",
        ),
        (
            "@media print,(-webkit-min-device-pixel-ratio:1.5){p{color:red}}",
            "@media print,(-webkit-min-device-pixel-ratio:1.5){p{color:red}}",
        ),
        // Nothing kept inside is nothing to say.
        ("@media screen{.x{color:red}}", ""),
        ("@media screen{@media print{p{color:red}}}", ""),
        ("@media (width<600px){p{color:red}}", ""),
        ("@media (max-width:600px{p{color:red}}", ""),
        ("@media \"x\"{p{color:red}}", ""),
    ] {
        assert_eq!(kept(written), passed_on, "of {written}");
    }

    let query = |long: usize| format!("@media {}{{p{{color:red}}}}", "a".repeat(long));
    assert_ne!(kept(&query(LONGEST_QUERY)), "");
    assert_eq!(kept(&query(LONGEST_QUERY + 1)), "");
}

#[test]
fn a_sheet_is_read_as_the_engine_reads_it() {
    for (written, passed_on) in [
        // A comment stands for a space, wherever it is.
        ("p/* x */{/* y */color:red;/* z */}", "p{color:red}"),
        ("p{color:red}/* never closed td{color:red}", "p{color:red}"),
        ("p{font-family:\"/*\",x;color:red}", "p{color:red}"),
        // What stands in quotes ends nothing.
        (
            "p{font-family:\"a}b\";color:red}",
            "p{font-family:\"a}b\";color:red}",
        ),
        (
            "p{font-family:\"a;b\";color:red}",
            "p{font-family:\"a;b\";color:red}",
        ),
        // A quote left open is given up at the end of the line, with the declaration it is in.
        ("p{font-family:\"a\n;color:red}", "p{color:red}"),
        // A block left open runs to the end, and a brace nobody opened spoils the rule after it.
        ("p{color:red", "p{color:red}"),
        (
            "p{color:red}}td{color:red}b{color:red}",
            "p{color:red}b{color:red}",
        ),
        ("p", ""),
        ("", ""),
        ("{color:red}", ""),
        ("p{}", ""),
    ] {
        assert_eq!(kept(written), passed_on, "of {written}");
    }
}

#[test]
fn what_costs_by_the_element_is_not_said_of_every_element_of_a_name() {
    for declaration in [
        "float:left",
        "float:right!important",
        "padding:1%",
        "padding-left:calc(1% + 1px)",
        "height:100%!important",
        "min-height:50%",
        "display:grid",
        "display:table",
        "display:Inline-Table!important",
        "display:inline",
        "position:fixed",
        "content:'x'",
        "filter:blur(9px)",
        "text-shadow:0 0 1px red",
    ] {
        assert_eq!(kept(&format!("div{{{declaration}}}")), "", "{declaration}");
    }

    for declaration in [
        "float:none!important",
        "padding:10px 0",
        "height:auto!important",
        "width:100%!important",
        "line-height:120%",
        "font-size:90%",
        "background:rgba(0,0,0,.1)",
        "opacity:.5",
        "background-color:#fff",
        "display:block!important",
        "display:none",
        "margin:0 -5px",
    ] {
        assert_eq!(
            kept(&format!("div{{{declaration}}}")),
            format!("div{{{declaration}}}")
        );
    }
}

#[test]
fn what_a_rule_says_of_the_face_is_kept_where_its_names_alone_tell_what_it_falls_on() {
    for (written, passed_on) in [
        (
            "p,h1 b{font:bold 20px Arial;color:red}",
            "p,h1 b{font:bold 20px Arial;color:red}",
        ),
        (
            "p,a:hover,p+p{color:red;font-size:20px}",
            "p{color:red;font-size:20px}a:hover,p+p{color:red}",
        ),
        ("a:hover{font-weight:bold}", ""),
        ("p+p{font-family:Arial;font-style:italic}", ""),
        (
            "@media print{p{font-size:9px;margin:0}b{font-size:9px}}",
            "@media print{p{margin:0}}",
        ),
        // Letters are set in one face whatever is said of these.
        (
            "a:hover{line-height:2;font-variant:small-caps;letter-spacing:1px}",
            "a:hover{line-height:2;font-variant:small-caps;letter-spacing:1px}",
        ),
    ] {
        assert_eq!(kept(written), passed_on, "of {written}");
        assert_eq!(kept(passed_on), passed_on, "written anew once more");
    }
}

#[test]
fn every_rule_written_anew_is_told_with_what_it_says() {
    let sheet = kept("p,td b{color:red}@media print{a:hover{margin:0}}b{font-family:\"x{y}\"}");
    let mut told = Vec::new();
    written_rules(&sheet, &mut |selector, block| told.push((selector, block)));

    assert_eq!(
        told,
        [
            ("p", "color:red"),
            ("td b", "color:red"),
            ("a:hover", "margin:0"),
            ("b", "font-family:\"x{y}\""),
        ]
    );
}

#[test]
fn a_message_s_sheets_come_to_so_many_selectors_and_no_more() {
    let mut room = Room::whole();
    let mut asked = |_: &str| ThePicture::NeverArriving;
    let mut keep = |css: &str| rebuilt(css, &mut room, &mut asked).0;

    let most_but_one = "p{color:red}".repeat(MOST_SELECTORS - 1);
    assert_eq!(keep(&most_but_one), most_but_one);
    // What answers to nothing takes no room, in this sheet or in the next.
    assert_eq!(keep(&".x{color:red}".repeat(MOST_SELECTORS)), "");
    assert_eq!(keep("td,th{color:red}"), "td{color:red}", "the last one");
    assert_eq!(keep("b{color:red}"), "", "past the last one");
}

#[test]
fn a_message_s_sheets_have_so_much_of_them_gone_through_and_no_more() {
    let sized = |bytes: usize| format!("color:red;{}", " ".repeat(bytes - "color:red;".len()));
    let mut room = Room::whole();
    let mut asked = |_: &str| ThePicture::NeverArriving;
    let mut keep = |bytes: usize| {
        let sheet = format!("p{{{}}}td{{color:red}}", sized(bytes));
        rebuilt(&sheet, &mut room, &mut asked).0
    };

    // Too much at once, and what comes after it still fits.
    assert_eq!(keep(LONGEST_STYLESHEET + 1), "td{color:red}");
    let left = LONGEST_STYLESHEET - "color:red".len();
    assert_eq!(keep(left), "p{color:red}", "all that was left");
    assert_eq!(keep(20), "", "nothing is left");
}

#[test]
fn a_picture_is_asked_for_only_where_its_rule_is_kept() {
    let mut asked = Vec::new();
    let (css, never) = rebuilt(
        "td{background:#fff url(https://example.com/a.png)}\
         .x{background:url(https://example.com/b.png)}\
         /* td{background:url(https://example.com/c.png)} */\
         @media screen{th{background-image:url('https://example.com/d.png')}\
         tr{background-image:url(cid:lost)}}\
         p{background-image:url(cid:gone)}",
        &mut Room::whole(),
        &mut |address| {
            asked.push(address.to_owned());
            match address {
                "https://example.com/a.png" => ThePicture::ServedAs("0".repeat(64)),
                "https://example.com/d.png" => ThePicture::ServedAs("1".repeat(64)),
                _ => ThePicture::NeverArriving,
            }
        },
    );

    assert_eq!(
        asked,
        [
            "https://example.com/a.png",
            "https://example.com/d.png",
            "cid:lost",
            "cid:gone"
        ]
    );
    assert_eq!(never, 2);
    assert_eq!(
        css,
        format!(
            "td{{background:#fff url(/{})}}\
             @media screen{{th{{background-image:url(/{})}}tr{{background-image:none}}}}\
             p{{background-image:none}}",
            "0".repeat(64),
            "1".repeat(64)
        )
    );
}

#[test]
fn nothing_kept_of_a_sheet_can_end_it_or_bring_anything_in() {
    for written in [
        "@media </style><b>{p{color:red}}",
        "p</style>{color:red}",
        "p{color:</style><b>}",
        "p{font-family:'</style><b>'}",
        "@import 'x';p{color:red}",
        "</sty/**/le>p{color:red}",
        "p{list-style:url(https://example.com/x)}",
    ] {
        let kept = kept(written);
        assert!(
            !kept.contains(['<', '\\', '@']) && !kept.contains("url("),
            "{written} left {kept}"
        );
    }
}

#[test]
fn a_sheet_costs_what_its_length_costs_whatever_is_written_in_it() {
    for piece in [
        "url(",
        "url(\"",
        "url('x",
        "/*",
        "*/",
        "/",
        "\"",
        "'",
        "\\",
        "{",
        "}",
        ";",
        "@media{",
        "@media(",
        "@x",
        "p{",
        "p,",
        "p{}",
        "p{background:url(",
        "<!--",
        "-->",
        ">",
        "(",
        ")",
    ] {
        let grew = growth(
            |bytes| piece.repeat(bytes / piece.len()),
            |sheet| {
                std::hint::black_box(kept(sheet));
            },
            1 << 13,
        );

        assert!(
            grew < AS_THE_LENGTH,
            "{piece:?} over and over: sixteen times as much took {grew:.0} times as long"
        );
    }
}
