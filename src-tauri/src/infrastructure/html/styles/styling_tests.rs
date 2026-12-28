use super::*;

#[test]
fn of_several_declarations_the_last_or_the_last_important_one_holds() {
    let holds = |style: &str, spoken_of: &[&str]| settled(&properties_in(style), spoken_of);

    assert_eq!(holds("color:red;color:blue", &["color"]), "blue");
    assert_eq!(holds("color:red!important;color:blue", &["color"]), "red");
    assert_eq!(
        holds("color:red!important;color:blue !important", &["color"]),
        "blue"
    );
    assert_eq!(
        holds("font-size:12px;font:0/0 a", &["font", "font-size"]),
        "0/0 a"
    );
    assert_eq!(
        holds("font:0/0 a;font-size:12px", &["font", "font-size"]),
        "12px"
    );
    assert_eq!(holds("color:red", &["display"]), "");
    assert_eq!(holds("", &["display"]), "");
}

#[test]
fn a_length_comes_to_pixels_where_it_is_the_same_everywhere() {
    for (length, pixels) in [
        ("0", 0.0),
        ("0%", 0.0),
        ("0em", 0.0),
        (".0px", 0.0),
        ("1px", 1.0),
        ("+1.5px", 1.5),
        ("-9px", -9.0),
        ("12pt", 16.0),
        ("1pc", 16.0),
        ("1rem", 16.0),
        ("1in", 96.0),
        ("2.54cm", 96.0),
        ("25.4mm", 96.0),
        ("101.6q", 96.0),
    ] {
        let read = in_pixels(length).expect(length);
        assert!((read - pixels).abs() < 0.001, "{length} is {read}");
    }

    for length in [
        "",
        "1",
        "1em",
        "50%",
        "auto",
        "px",
        "calc(0px)",
        "1.2.3px",
        "1e-3px",
    ] {
        assert_eq!(in_pixels(length), None, "{length:?}");
    }
}

#[test]
fn what_is_not_drawn_says_so_in_its_style() {
    let hidden = |style: &str| is_hidden(&properties_in(style));

    for style in ["display:none", "opacity:0", "opacity:0.0", "opacity:0%"] {
        assert!(hidden(style), "{style}");
    }
    for style in [
        "",
        "display:block",
        "opacity:1",
        "opacity:.5",
        "display:none;display:block",
    ] {
        assert!(!hidden(style), "{style}");
    }
}
