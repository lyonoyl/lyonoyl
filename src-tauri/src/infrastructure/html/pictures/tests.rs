use super::*;
use crate::testing::cost::{growth, AS_THE_LENGTH};

/// A picture from somewhere else, told apart from the others by the letter its name is made of.
fn picture(letter: char, url: &str) -> RemotePicture {
    RemotePicture {
        name: letter.to_string().repeat(64),
        url: url.to_owned(),
    }
}

/// A picture somebody can see and one nobody can, each drawn by an element and by a style.
fn two_of_each() -> (String, Vec<RemotePicture>) {
    let pointed_at = vec![
        picture('a', "https://example.com/logo.png"),
        picture('b', "https://example.com/open.gif"),
        picture('c', "https://example.com/ground.png"),
        picture('d', "https://example.com/seen.gif"),
    ];
    let [a, b, c, d] = ['a', 'b', 'c', 'd'].map(|letter| picture(letter, "").name);
    let page = format!(
        "<style>p{{color:red}}</style><p><img src=\"/{a}\" alt=\"Logo\" width=\"90\">\
         <img alt=\"\" src=\"/{b}\" width=\"1\" height=\"1\"></p>\
         <p style=\"background:#fff url(/{c}) no-repeat\">x</p>\
         <p style=\"display:none;background-image:url(/{d})\">y</p>"
    );

    (page, pointed_at)
}

fn names(pictures: &[RemotePicture]) -> Vec<char> {
    pictures
        .iter()
        .filter_map(|picture| picture.name.chars().next())
        .collect()
}

#[test]
fn pictures_nobody_asked_for_wait_and_none_is_left_on_the_page() {
    let (page, pointed_at) = two_of_each();

    let settled = settled(page, pointed_at, Pictures::Blocked);

    assert!(settled.fetched.is_empty());
    assert_eq!((settled.waiting, settled.invisible), (2, 2));
    assert_eq!(
        settled.page,
        "<style>p{color:red}</style><p><img alt=\"Logo\" width=\"90\">\
         <img alt=\"\" width=\"1\" height=\"1\"></p>\
         <p style=\"background:#fff none no-repeat\">x</p>\
         <p style=\"display:none;background-image:none\">y</p>"
    );
}

#[test]
fn pictures_asked_for_are_fetched_but_for_the_ones_nobody_can_see() {
    let (page, pointed_at) = two_of_each();

    let settled = settled(page, pointed_at, Pictures::Shown);

    assert_eq!(
        names(&settled.fetched),
        ['a', 'c'],
        "in the order they came"
    );
    assert_eq!((settled.waiting, settled.invisible), (0, 2));
    let [a, c] = ['a', 'c'].map(|letter| picture(letter, "").name);
    assert_eq!(
        settled.page,
        format!(
            "<style>p{{color:red}}</style><p><img src=\"/{a}\" alt=\"Logo\" width=\"90\">\
             <img alt=\"\" width=\"1\" height=\"1\"></p>\
             <p style=\"background:#fff url(/{c}) no-repeat\">x</p>\
             <p style=\"display:none;background-image:none\">y</p>"
        )
    );
}

#[test]
fn an_address_a_picture_somebody_can_see_comes_from_too_is_no_tracker() {
    let page = |second: &str| {
        let [a, b] = ['a', 'b'].map(|letter| picture(letter, "").name);
        (
            format!("<img src=\"/{a}\" width=\"9\"><img src=\"/{b}\" width=\"1\" height=\"1\">"),
            vec![
                picture('a', "https://example.com/a.gif"),
                picture('b', second),
            ],
        )
    };

    let (written, pointed_at) = page("https://example.com/a.gif");
    let the_same = settled(written.clone(), pointed_at, Pictures::Shown);
    assert_eq!(names(&the_same.fetched), ['a', 'b']);
    assert_eq!((the_same.waiting, the_same.invisible), (0, 0));
    assert_eq!(the_same.page, written);

    let (written, pointed_at) = page("https://example.com/b.gif");
    let another = settled(written, pointed_at, Pictures::Shown);
    assert_eq!(names(&another.fetched), ['a']);
    assert_eq!((another.waiting, another.invisible), (0, 1));
}

#[test]
fn a_picture_that_is_not_on_the_page_is_none_of_it() {
    for remote in [Pictures::Blocked, Pictures::Shown] {
        let dropped = vec![picture('a', "https://example.com/a.png")];
        let page = format!("<p>x</p><a href=\"/link/{}\">y</a>", "0".repeat(64));

        let settled = settled(page.clone(), dropped, remote);

        assert!(settled.fetched.is_empty());
        assert_eq!((settled.waiting, settled.invisible), (0, 0));
        assert_eq!(settled.page, page);
    }
}

#[test]
fn what_else_a_page_holds_behind_a_name_stays_where_it_is() {
    let [carried, link] = ['0', '1'].map(|letter| picture(letter, "").name);
    let gone = picture('a', "https://example.com/a.png");
    let others = format!(
        "<a href=\"/link/{link}\">x</a><img src=\"/{carried}\" width=\"1\" height=\"1\">\
         <p style=\"background:url(/{carried})\">1/2, and/or \u{e9}/\u{e9}</p>"
    );
    let page = format!("{others}<img src=\"/{}\">", gone.name);

    let settled = settled(page, vec![gone], Pictures::Blocked);

    assert_eq!((settled.waiting, settled.invisible), (1, 0));
    assert_eq!(settled.page, format!("{others}<img>"));
}

#[test]
fn settling_costs_no_more_than_there_is_to_settle() {
    let many = |units: usize| {
        let pointed_at: Vec<RemotePicture> = (0..units)
            .map(|at| RemotePicture {
                name: format!("{at:064x}"),
                url: format!("https://example.com/{at}.gif"),
            })
            .collect();
        let page = pointed_at
            .iter()
            .map(|picture| format!("<img src=\"/{}\" width=\"1\" height=\"1\">", picture.name))
            .collect::<String>();
        (page, pointed_at)
    };

    for remote in [Pictures::Blocked, Pictures::Shown] {
        let grew = growth(
            many,
            |(page, pointed_at)| drop(settled(page.clone(), pointed_at.clone(), remote)),
            400,
        );
        assert!(grew < AS_THE_LENGTH, "took {grew:.1} times as long");
    }
}
