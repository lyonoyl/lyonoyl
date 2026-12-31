//! A file that stands for another one: a Mac's alias, a Windows shortcut.
//!
//! It opens nothing on anybody else's machine, and it says where on this one the original lies,
//! the name of the home folder included. A system's own dialog follows it to the original; a file
//! dropped on the window arrives as it is.

/// How an alias begins: the header of the bookmark it is.
const ALIAS: &[u8] = b"book\0\0\0\0mark\0\0\0\0";

/// How a shortcut begins: the length of its header, and the class every shortcut names.
const SHORTCUT: &[u8] = b"\x4c\0\0\0\x01\x14\x02\0\0\0\0\0\xc0\0\0\0\0\0\0\x46";

/// Whether this is a file that only stands for another, by the way it begins: an alias carries no
/// ending in its name to tell it by.
pub fn stands_for_another(bytes: &[u8]) -> bool {
    bytes.starts_with(ALIAS) || bytes.starts_with(SHORTCUT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_alias_and_a_shortcut_are_told_by_how_they_begin() {
        // The first bytes of an alias made by macOS, and of a shortcut as Microsoft's MS-SHLLINK
        // lays one out.
        let alias = [
            0x62, 0x6f, 0x6f, 0x6b, 0, 0, 0, 0, 0x6d, 0x61, 0x72, 0x6b, 0, 0, 0, 0, 0x38,
        ];
        let shortcut = [
            0x4c, 0, 0, 0, 0x01, 0x14, 0x02, 0, 0, 0, 0, 0, 0xc0, 0, 0, 0, 0, 0, 0, 0x46, 0x9b,
        ];

        assert!(stands_for_another(&alias));
        assert!(stands_for_another(&shortcut));
    }

    #[test]
    fn a_file_of_its_own_stands_for_nothing_else() {
        for bytes in [
            b"".as_slice(),
            b"book",
            b"bookmarks of the week",
            b"\x4c\0\0\0",
            b"\x4c\0\0\0 the rest of some other format",
            b"%PDF-1.4",
        ] {
            assert!(!stands_for_another(bytes), "{bytes:?}");
        }
    }
}
