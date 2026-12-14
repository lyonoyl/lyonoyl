use std::io::Write;

use super::*;
use crate::ports::updates::Token;

/// A folder of its own for one test.
struct AFolder(PathBuf);

impl AFolder {
    fn new(name: &str) -> Self {
        let at =
            std::env::temp_dir().join(format!("lyonoyl-windows-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&at);
        std::fs::create_dir_all(&at).expect("a folder");
        Self(at)
    }

    fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// `bytes`, written to a file of their own here.
    fn holding(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let file = self.join(name);
        std::fs::write(&file, bytes).expect("a file");
        file
    }
}

impl Drop for AFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `text` as a version resource writes it, in UTF-16.
fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

/// The start of a Windows program holding code for `machine`: the old header, which says the
/// program's own begins at 0x80, and the program's own header there.
fn a_program(machine: u16) -> Vec<u8> {
    let mut program = vec![0u8; 0x100];
    program[..2].copy_from_slice(b"MZ");
    program[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    program[0x80..0x84].copy_from_slice(b"PE\0\0");
    program[0x84..0x86].copy_from_slice(&machine.to_le_bytes());
    program
}

/// One string of a version resource as the resource compiler lays it out: its length, its value's
/// length and its type, two bytes each; the key and its null; nulls to a four-byte boundary; then
/// the value and its null.
fn a_string(key: &str, value: &str) -> Vec<u8> {
    let mut string = vec![0x30, 0x00, 0x06, 0x00, 0x01, 0x00];
    string.extend(utf16(key));
    string.extend([0, 0]);
    while string.len() % 4 != 0 {
        string.push(0);
    }
    string.extend(utf16(value));
    string.extend([0, 0]);
    string
}

/// A program for `machine` whose version resource names `version` as the product's.
fn a_program_at(machine: u16, version: &str) -> Vec<u8> {
    let mut program = a_program(machine);
    program.extend(a_string("FileVersion", version));
    program.extend(a_string("ProductVersion", version));
    program
}

fn version(written: &str) -> Version {
    Version::parse(written).expect("a version")
}

/// `bytes`, gzipped.
fn gzipped(bytes: &[u8]) -> Vec<u8> {
    let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gzip.write_all(bytes).expect("written");
    gzip.finish().expect("finished")
}

#[test]
fn a_programs_processor_is_read_from_its_own_header() {
    assert_eq!(a_programs_processor(&a_program(0xaa64)), Some("aarch64"));
    assert_eq!(a_programs_processor(&a_program(0x8664)), Some("x86_64"));
    // A processor this application is not built for.
    assert_eq!(a_programs_processor(&a_program(0x014c)), None);
}

#[test]
fn what_is_not_a_windows_program_has_no_processor() {
    let mut not_its_own_header = a_program(0x8664);
    not_its_own_header[0x80..0x84].copy_from_slice(b"NE\0\0");
    let mut past_the_end = a_program(0x8664);
    past_the_end[0x3c..0x40].copy_from_slice(&0x1000u32.to_le_bytes());
    let mut as_far_as_can_be = a_program(0x8664);
    as_far_as_can_be[0x3c..0x40].copy_from_slice(&u32::MAX.to_le_bytes());

    assert_eq!(a_programs_processor(b"#!/bin/sh\necho hello\n"), None);
    assert_eq!(a_programs_processor(&not_its_own_header), None);
    assert_eq!(a_programs_processor(&past_the_end), None);
    assert_eq!(a_programs_processor(&as_far_as_can_be), None);
    assert_eq!(a_programs_processor(&a_program(0x8664)[..0x40]), None);
    assert_eq!(a_programs_processor(&[]), None);
}

#[test]
fn a_programs_version_is_read_from_its_version_resource() {
    assert_eq!(
        the_version_it_says(&a_program_at(0xaa64, "1.2.0")),
        Some("1.2.0".to_owned())
    );
}

#[test]
fn the_nulls_after_a_key_are_passed_over() {
    let mut program = a_program(0xaa64);
    program.extend(utf16("ProductVersion\0"));
    program.extend([0, 0, 0, 0]);
    program.extend(utf16("1.2.0\0"));

    assert_eq!(the_version_it_says(&program), Some("1.2.0".to_owned()));
}

/// The key can stand where its value is not a version — in a string table, in a comment the
/// resource carries — and the value that reads as one is the one.
#[test]
fn the_first_value_that_reads_as_a_version_is_the_one() {
    let mut program = a_program(0xaa64);
    program.extend(a_string("ProductVersion", "the product's version"));
    program.extend(a_string("ProductVersion", "1.2.0"));

    assert_eq!(the_version_it_says(&program), Some("1.2.0".to_owned()));
}

#[test]
fn a_value_at_the_end_of_the_file_is_read_to_its_end() {
    let mut program = a_program(0xaa64);
    program.extend(utf16("ProductVersion\0"));
    program.extend(utf16("1.2.0"));

    assert_eq!(the_version_it_says(&program), Some("1.2.0".to_owned()));
}

#[test]
fn a_program_that_names_no_version_has_none() {
    let mut a_key_with_nothing_after = a_program(0xaa64);
    a_key_with_nothing_after.extend(utf16("ProductVersion\0"));
    let mut another_key = a_program(0xaa64);
    another_key.extend(a_string("FileVersion", "1.2.0"));

    assert_eq!(the_version_it_says(&a_program(0xaa64)), None);
    assert_eq!(the_version_it_says(&a_key_with_nothing_after), None);
    assert_eq!(the_version_it_says(&another_key), None);
    assert_eq!(the_version_it_says(&[]), None);
}

#[test]
fn a_version_is_two_to_four_numbers_between_dots() {
    assert!(reads_as_a_version("1.2"));
    assert!(reads_as_a_version("1.2.0"));
    assert!(reads_as_a_version("1.2.0.0"));
    assert!(!reads_as_a_version("1"));
    assert!(!reads_as_a_version("1.2.0.0.0"));
    assert!(!reads_as_a_version("1..2"));
    assert!(!reads_as_a_version("1.2."));
    assert!(!reads_as_a_version("1.2.x"));
    assert!(!reads_as_a_version("v1.2.0"));
    assert!(!reads_as_a_version("1.2.0 "));
    assert!(!reads_as_a_version(""));
}

#[test]
fn what_came_down_is_held_to_being_this_copys_program_at_the_version_offered() {
    let folder = AFolder::new("arrived");
    let ours = folder.holding("ours", &a_program_at(0xaa64, "1.2.0"));

    assert_eq!(a_program_for(&ours, "aarch64", version("1.2.0")), Ok(()));
}

#[test]
fn a_program_for_another_processor_is_not_one_this_copy_runs() {
    let folder = AFolder::new("another-processor");
    let theirs = folder.holding("theirs", &a_program_at(0x8664, "1.2.0"));

    assert_eq!(
        a_program_for(&theirs, "aarch64", version("1.2.0")),
        Err(UpdateError::NotOursToReplace)
    );
}

#[test]
fn a_program_at_another_version_or_none_is_not_the_one_offered() {
    let folder = AFolder::new("another-version");
    let older = folder.holding("older", &a_program_at(0xaa64, "1.1.0"));
    let unnamed = folder.holding("unnamed", &a_program(0xaa64));

    assert_eq!(
        a_program_for(&older, "aarch64", version("1.2.0")),
        Err(UpdateError::NotTheVersionOffered)
    );
    assert_eq!(
        a_program_for(&unnamed, "aarch64", version("1.2.0")),
        Err(UpdateError::NotTheVersionOffered)
    );
}

#[test]
fn what_is_not_a_program_at_all_is_not_ours() {
    let folder = AFolder::new("not-a-program");
    let text = folder.holding("text", b"not a program at all");

    assert_eq!(
        a_program_for(&text, "aarch64", version("1.2.0")),
        Err(UpdateError::NotOurs)
    );
    assert_eq!(
        a_program_for(&folder.join("gone"), "aarch64", version("1.2.0")),
        Err(UpdateError::Unavailable)
    );
}

#[test]
fn the_program_a_gzip_holds_is_written_out_whole() {
    let folder = AFolder::new("ungzipped");
    let program = a_program_at(0x8664, "1.2.0");
    let download = folder.holding("download", &gzipped(&program));
    let into = folder.join("program");

    assert_eq!(ungzipped(&download, &into, UNPACKS_TO_AT_MOST), Ok(()));
    assert_eq!(std::fs::read(&into).expect("written"), program);
}

/// Past the ceiling is refused, whatever the gzip was sealed as; up to it is not.
#[test]
fn a_gzip_that_unpacks_past_the_ceiling_is_not_ours() {
    let folder = AFolder::new("ceiling");
    let download = folder.holding("download", &gzipped(&[7u8; 4096]));

    assert_eq!(
        ungzipped(&download, &folder.join("past"), 4095),
        Err(UpdateError::NotOurs)
    );
    assert_eq!(ungzipped(&download, &folder.join("up-to"), 4096), Ok(()));
}

/// Written only where nothing is. A swap clears the names it writes to first, so a file still there
/// is one that would not go, and it is left as it is.
#[test]
fn a_program_is_never_written_over_a_file_already_there() {
    let folder = AFolder::new("already");
    let download = folder.holding("download", &gzipped(b"new"));
    let into = folder.holding("program", b"old");

    assert_eq!(
        ungzipped(&download, &into, UNPACKS_TO_AT_MOST),
        Err(UpdateError::Unavailable)
    );
    assert_eq!(std::fs::read(&into).expect("kept"), b"old");
}

#[test]
fn a_program_with_the_uninstaller_beside_it_is_one_the_installer_laid_out() {
    let folder = AFolder::new("laid-out");
    let program = folder.holding("lyonoyl.exe", b"program");
    folder.holding("uninstall.exe", b"uninstaller");

    assert!(laid_out_by_the_installer(&program));
    assert!(laid_out_by_the_installer(&folder.join("LYONOYL.EXE")));
}

#[test]
fn a_program_with_no_uninstaller_beside_it_was_put_there_some_other_way() {
    let folder = AFolder::new("not-laid-out");
    let program = folder.holding("lyonoyl.exe", b"program");

    assert!(!laid_out_by_the_installer(&program));
}

#[test]
fn an_uninstaller_that_is_a_folder_or_a_program_with_no_extension_is_neither() {
    let folder = AFolder::new("neither");
    let program = folder.holding("lyonoyl.exe", b"program");
    std::fs::create_dir(folder.join("uninstall.exe")).expect("a folder");
    let elsewhere = AFolder::new("no-extension");
    let no_extension = elsewhere.holding("lyonoyl", b"program");
    elsewhere.holding("uninstall.exe", b"uninstaller");

    assert!(!laid_out_by_the_installer(&program));
    assert!(!laid_out_by_the_installer(&no_extension));
}

/// The tests run as a program out of `target`, with no uninstaller beside it: such a copy replaces
/// nothing, and the download does not stay behind.
#[test]
fn a_copy_the_installer_did_not_lay_out_replaces_nothing_and_keeps_no_download() {
    let folder = AFolder::new("no-copy");
    let download = folder.holding(
        "1.2.0-lyonoyl-mail-windows-x64.exe.gz",
        &gzipped(&a_program_at(0x8664, "1.2.0")),
    );
    let staged = Staged {
        version: version("1.2.0"),
        at: Token::of(download.to_string_lossy().into_owned()),
    };

    assert_eq!(
        swap_it_in(&folder.0, &staged),
        Err(UpdateError::NotOursToReplace)
    );
    assert!(!download.exists());
}

/// The installer writes the program's entry under the product's name, in the part of the registry
/// of the person it installs for, which is the person running it unless the configuration says
/// otherwise.
#[test]
fn the_entry_written_to_is_the_one_the_installer_makes() {
    let written = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tauri.conf.json"))
        .expect("the configuration");
    let configuration: serde_json::Value = serde_json::from_str(&written).expect("JSON");
    let name = configuration["productName"].as_str().expect("a name");
    let installs_for = configuration["bundle"]["windows"]["nsis"]["installMode"]
        .as_str()
        .unwrap_or("currentUser");

    assert_eq!(installs_for, "currentUser");
    assert_eq!(
        ITS_ENTRY,
        format!(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{name}")
    );
}
