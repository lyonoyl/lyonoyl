//! Every picture the Dock can put on, as the file this build carries.

use lyonoyl_domain::preferences::AppIcon;

/// The Dock's pictures, one for each choice, as files beside the code.
fn pictures() -> Vec<(String, Vec<u8>)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("icons/choice/macos");
    AppIcon::ALL
        .into_iter()
        .map(|icon| format!("{}.png", icon.as_str()))
        .map(|name| {
            let bytes =
                std::fs::read(root.join(&name)).unwrap_or_else(|why| panic!("{name}: {why}"));
            (name, bytes)
        })
        .collect()
}

/// A PNG's width, height, bit depth and colour type, as its header gives them: the eight bytes of
/// the signature, then the IHDR chunk's length and name, then its data, which opens with the width
/// and the height, four bytes each and big-endian, and goes on with the bit depth and the colour
/// type. Read by hand so that no decoder is in the tree for a test alone.
fn header(png: &[u8]) -> Option<(u32, u32, u8, u8)> {
    const SIGNATURE: &[u8] = &[0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];
    if png.get(..8)? != SIGNATURE || png.get(12..16)? != b"IHDR" {
        return None;
    }
    let number = |at: usize| Some(u32::from_be_bytes(png.get(at..at + 4)?.try_into().ok()?));
    Some((number(16)?, number(20)?, *png.get(24)?, *png.get(25)?))
}

/// Colour type 6 is RGBA, which the Dock draws with the corners clear.
#[test]
fn every_picture_the_dock_can_wear_is_there_at_the_size_it_is_shown() {
    for (name, bytes) in pictures() {
        assert_eq!(header(&bytes), Some((512, 512, 8, 6)), "macos/{name}");
    }
}
