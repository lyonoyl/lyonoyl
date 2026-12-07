use super::*;
use crate::infrastructure::http::testing::host;

/// Stand-in bytes. Nothing here parses a picture — what is being checked is that the bytes
/// arrive whole and are labelled by this build rather than by the host.
/// A real picture opening, and one whose first bytes happen to be letters — which is why the
/// fixture is a GIF. A body of made-up letters is exactly what this build now refuses.
const PICTURE: &[u8] = b"GIF89a00";

fn service(runtime: &tokio::runtime::Runtime) -> RemotePictures {
    let road = Arc::new(crate::infrastructure::net::TransportPolicy::new().expect("a policy"));

    RemotePictures::new(
        Arc::new(HttpClient::reaching_anywhere(road)),
        runtime.handle().clone(),
    )
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("a runtime")
}

#[test]
fn a_picture_is_fetched_and_served_as_what_this_build_shows() {
    let (url, _asked) =
        host("HTTP/1.1 200 OK\r\nContent-Type: image/gif\r\nContent-Length: 8\r\n\r\nGIF89a00");
    let runtime = runtime();

    let fetched = service(&runtime).fetch(&[url]);

    assert_eq!(fetched.len(), 1);
    let PictureOutcome::Shown(picture) = &fetched[0] else {
        panic!("the picture arrived: {:?}", fetched[0]);
    };
    assert_eq!(picture.content_type, "image/gif");
    assert_eq!(picture.bytes, PICTURE);
}

#[test]
fn a_drawing_is_served_as_what_it_is_and_not_as_what_it_claimed() {
    let (url, _asked) =
        host("HTTP/1.1 200 OK\r\nContent-Type: image/svg+xml\r\nContent-Length: 5\r\n\r\n<svg>");
    let runtime = runtime();

    // Shown, and shown as a drawing: the type it goes out under is the one the allowlist
    // names, never the one the host wrote. What keeps that safe is that a picture is reachable
    // as an image and in no other way.
    let fetched = service(&runtime).fetch(&[url]);
    let PictureOutcome::Shown(picture) = &fetched[0] else {
        panic!("the drawing was refused: {:?}", fetched[0]);
    };
    assert_eq!(picture.content_type, "image/svg+xml");
}

#[test]
fn a_host_that_answers_something_else_leaves_that_picture_missing() {
    // One host that is down, or answering with a page, is not a message that cannot be read.
    // A page is not "a kind this build does not show" either: nothing was refused here, and a
    // host that answers with a redirect now may answer with the picture in a minute.
    let (refused, _a) = host("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
    let (page, _b) =
        host("HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 6\r\n\r\n<html>");
    let runtime = runtime();

    assert_eq!(
        service(&runtime).fetch(&[refused, page]),
        vec![PictureOutcome::CouldNotBeHad, PictureOutcome::CouldNotBeHad]
    );
}

#[test]
fn a_kind_this_build_does_not_show_is_not_a_host_that_failed() {
    // Both end with nothing on screen and they are not the same thing to say. One is this
    // build's own limit; the other is a host that may answer differently next time.
    let (icon, _b) =
        host("HTTP/1.1 200 OK\r\nContent-Type: image/x-icon\r\nContent-Length: 4\r\n\r\nicon");
    let (page, _c) =
        host("HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 6\r\n\r\n<html>");
    let runtime = runtime();

    assert_eq!(
        service(&runtime).fetch(&[icon, page]),
        vec![
            PictureOutcome::NotAKindShownHere,
            PictureOutcome::CouldNotBeHad,
        ]
    );
}

#[test]
fn what_comes_back_lines_up_with_what_went_in() {
    // The caller puts each picture where the body expects it, by position. An answer out of
    // order would put one message's picture under another's name.
    let (first, _a) =
        host("HTTP/1.1 200 OK\r\nContent-Type: image/gif\r\nContent-Length: 8\r\n\r\nGIF89a00");
    let (missing, _b) = host("HTTP/1.1 500 Nope\r\nContent-Length: 0\r\n\r\n");
    let (last, _c) =
        host("HTTP/1.1 200 OK\r\nContent-Type: image/gif\r\nContent-Length: 6\r\n\r\nGIF87a");
    let runtime = runtime();

    let fetched = service(&runtime).fetch(&[first, missing, last]);

    assert_eq!(fetched.len(), 3);
    let shown = |outcome: &PictureOutcome| match outcome {
        PictureOutcome::Shown(picture) => picture.content_type.clone(),
        other => panic!("expected a picture, got {other:?}"),
    };
    assert_eq!(shown(&fetched[0]), "image/gif");
    assert_eq!(fetched[1], PictureOutcome::CouldNotBeHad);
    assert_eq!(shown(&fetched[2]), "image/gif");
}

#[test]
fn a_message_may_not_point_at_more_pictures_than_this_build_fetches() {
    // The finding this closes: nothing capped how many one message could ask for, and two
    // megabytes of HTML has room for tens of thousands of addresses.
    let (url, _asked) =
        host("HTTP/1.1 200 OK\r\nContent-Type: image/gif\r\nContent-Length: 8\r\n\r\nGIF89a00");
    let many: Vec<String> = std::iter::repeat_n(url, MOST + 40).collect();
    let runtime = runtime();

    let fetched = service(&runtime).fetch(&many);

    assert_eq!(
        fetched.len(),
        many.len(),
        "the answer lines up with the question"
    );
    assert!(
        fetched
            .iter()
            .skip(MOST)
            .all(|outcome| *outcome == PictureOutcome::CouldNotBeHad),
        "something past the cap was fetched"
    );
}

/// The budget has to leave room for one picture and cost less than all of them: checked where
/// the numbers are, when the file is compiled.
const _: () = assert!(LARGEST_TOGETHER >= LARGEST);
const _: () = assert!(LARGEST_TOGETHER <= MOST * LARGEST);

#[test]
fn nothing_asked_for_is_nothing_fetched() {
    let runtime = runtime();

    assert!(service(&runtime).fetch(&[]).is_empty());
}

mod what_counts_as_a_picture {
    use super::wire::Served;

    /// What a host served under the claim that does not matter here.
    fn served(bytes: &[u8]) -> Served {
        Served {
            claimed: String::new(),
            bytes: bytes.to_vec(),
        }
    }

    fn looks_like(bytes: &[u8], kind: &str) -> bool {
        served(bytes).opens_as(kind)
    }

    #[test]
    fn a_picture_is_recognised_by_how_it_starts() {
        assert!(looks_like(&[0xFF, 0xD8, 0xFF, 0xE0], "image/jpeg"));
        assert!(looks_like(b"\x89PNG\r\n\x1a\nrest", "image/png"));
        assert!(looks_like(b"GIF89a...", "image/gif"));
        assert!(looks_like(b"RIFF\0\0\0\0WEBPVP8 ", "image/webp"));
    }

    #[test]
    fn an_empty_answer_is_not_a_picture() {
        // A tracking host answering a blocked request with an empty 200. Counting it as fetched is
        // how the notice disappeared while the message still had no pictures in it.
        assert!(!looks_like(b"", "image/png"));
        assert!(!looks_like(b"", "image/jpeg"));
    }

    #[test]
    fn a_page_served_as_a_picture_is_not_one() {
        assert!(!looks_like(b"<!doctype html><html>", "image/png"));
        assert!(!looks_like(b"{\"error\":\"blocked\"}", "image/jpeg"));
    }

    #[test]
    fn a_type_with_no_marker_is_taken_at_its_word_unless_it_is_empty() {
        // Being unable to check is not a reason to refuse; being handed nothing is.
        assert!(looks_like(b"anything at all", "image/x-something"));
        assert!(!looks_like(b"", "image/x-something"));
    }
}
