//! Linux: `xdg-mime`, which the settings of every desktop read and write, and an entry describing
//! this application to them.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::ports::mail_links::{MadeDefault, MailLinks, MailLinksError, MailLinksHandler};

/// The entry that says this application opens mail links, under the person's own applications.
///
/// An entry of its own rather than the one a package installs: a package's entry is the package's,
/// and this one names the program that is running, wherever it was installed or unpacked. Not shown
/// among the applications, so the menu does not list this one twice.
const ENTRY: &str = "lyonoyl-mail-links.desktop";
const SCHEME: &str = "x-scheme-handler/mailto";
/// The most of another application's entry read for its name.
const LONGEST_ENTRY: u64 = 64 * 1024;

pub struct SystemMailLinks;

impl MailLinks for SystemMailLinks {
    fn handler(&self) -> Result<MailLinksHandler, MailLinksError> {
        let output = Command::new("xdg-mime")
            .args(["query", "default", SCHEME])
            .output()
            .map_err(|_| MailLinksError::Unknown)?;

        let Some(entry) = chosen(
            output.status.code(),
            &String::from_utf8_lossy(&output.stdout),
        )?
        else {
            return Ok(MailLinksHandler::Nobody);
        };
        if entry == ENTRY {
            return Ok(MailLinksHandler::Here);
        }

        Ok(MailLinksHandler::Elsewhere {
            name: name_of(&entry),
            icon: None,
        })
    }

    fn make_default(&self) -> Result<MadeDefault, MailLinksError> {
        // An AppImage runs from a folder that is gone once it stops; the file itself is what
        // starts it again.
        let program = std::env::var_os("APPIMAGE")
            .map(PathBuf::from)
            .or_else(|| std::env::current_exe().ok())
            .ok_or(MailLinksError::Refused)?;
        let written = entry_for(&program).ok_or(MailLinksError::Refused)?;
        let folder = own_applications().ok_or(MailLinksError::Refused)?;

        std::fs::create_dir_all(&folder).map_err(|_| MailLinksError::Refused)?;
        std::fs::write(folder.join(ENTRY), written).map_err(|_| MailLinksError::Refused)?;

        let chosen = Command::new("xdg-mime")
            .args(["default", ENTRY, SCHEME])
            .status()
            .is_ok_and(|status| status.success());

        if chosen {
            Ok(MadeDefault::Done)
        } else {
            Err(MailLinksError::Refused)
        }
    }
}

/// The entry `xdg-mime query default` answered with, from how it ended and what it printed.
///
/// Nobody having chosen is said two ways: an empty answer, and on KDE and LXQt, whose own tools it
/// asks, the failure of the operation, 4, with nothing printed. Any other end is a desktop that
/// could not be asked.
fn chosen(code: Option<i32>, printed: &str) -> Result<Option<String>, MailLinksError> {
    let entry = printed.trim();

    match code {
        Some(0 | 4) if entry.is_empty() => Ok(None),
        Some(0) => Ok(Some(entry.to_owned())),
        _ => Err(MailLinksError::Unknown),
    }
}

/// The entry, or nothing for a program whose path an entry cannot hold as it is.
///
/// The path is quoted, and inside quotes an entry gives `"`, `` ` ``, `$` and `\` meanings of
/// their own: a path holding one, or anything that would end the line, is refused rather than
/// escaped twice over. A `%` is written twice, as every `%` that is not a field code must be.
fn entry_for(program: &Path) -> Option<String> {
    let program = program.to_str()?;
    if program
        .chars()
        .any(|c| matches!(c, '"' | '`' | '$' | '\\') || c.is_control())
    {
        return None;
    }
    let program = program.replace('%', "%%");

    Some(format!(
        "[Desktop Entry]\nType=Application\nName=Lyonoyl Mail\nExec=\"{program}\" %u\n\
         MimeType={SCHEME};\nNoDisplay=true\nTerminal=false\n"
    ))
}

/// Where the person's own applications are described: `$XDG_DATA_HOME/applications`, or
/// `~/.local/share/applications` when that is not set to a full path.
fn own_applications() -> Option<PathBuf> {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|data| data.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join(".local/share")))?;

    Some(data.join("applications"))
}

/// The name another application's entry gives it, from the first folder that holds the entry.
fn name_of(entry: &str) -> Option<String> {
    // An entry's name is a file name and nothing more: one that could lead out of the folders
    // searched is not looked for.
    if entry.contains('/') || entry.starts_with('.') {
        return None;
    }

    let shared = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|dirs| !dirs.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".to_owned());
    let folders = own_applications().into_iter().chain(
        shared
            .split(':')
            .filter(|dir| Path::new(dir).is_absolute())
            .map(|dir| Path::new(dir).join("applications")),
    );

    folders.into_iter().find_map(|folder| {
        let mut written = String::new();
        std::fs::File::open(folder.join(entry))
            .ok()?
            .take(LONGEST_ENTRY)
            .read_to_string(&mut written)
            .ok()?;

        name_in(&written)
    })
}

/// The `Name` of the `[Desktop Entry]` group, as written for every language.
fn name_in(entry: &str) -> Option<String> {
    let mut in_entry = false;

    for line in entry.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            if key.trim() == "Name" && !value.trim().is_empty() {
                return Some(value.trim().to_owned());
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_having_chosen_is_an_empty_answer_or_the_failure_kde_and_lxqt_give() {
        assert_eq!(chosen(Some(0), "\n"), Ok(None));
        assert_eq!(chosen(Some(4), ""), Ok(None));
    }

    #[test]
    fn the_entry_chosen_is_the_line_printed() {
        assert_eq!(
            chosen(Some(0), "thunderbird.desktop\n"),
            Ok(Some("thunderbird.desktop".to_owned()))
        );
    }

    #[test]
    fn any_other_end_is_a_desktop_that_could_not_be_asked() {
        for (code, printed) in [
            (Some(4), "thunderbird.desktop\n"),
            (Some(3), ""),
            (Some(1), ""),
            (None, ""),
        ] {
            assert_eq!(
                chosen(code, printed),
                Err(MailLinksError::Unknown),
                "{code:?} {printed:?}"
            );
        }
    }

    #[test]
    fn the_entry_names_the_program_it_starts_and_the_links_it_opens() {
        let written = entry_for(Path::new("/opt/Lyonoyl Mail/lyonoyl")).expect("an entry");

        assert!(written.starts_with("[Desktop Entry]\n"));
        assert!(written.contains("\nExec=\"/opt/Lyonoyl Mail/lyonoyl\" %u\n"));
        assert!(written.contains("\nMimeType=x-scheme-handler/mailto;\n"));
        assert!(written.contains("\nNoDisplay=true\n"));
    }

    #[test]
    fn a_path_an_entry_cannot_hold_as_it_is_is_refused() {
        for path in [
            "/opt/a\"b",
            "/opt/a`b",
            "/opt/$HOME",
            "/opt/a\\b",
            "/opt/a\nExec=x",
        ] {
            assert_eq!(entry_for(Path::new(path)), None, "{path:?}");
        }
    }

    #[test]
    fn a_percent_sign_in_the_path_is_written_twice() {
        let written = entry_for(Path::new("/opt/100%/lyonoyl")).expect("an entry");

        assert!(written.contains("Exec=\"/opt/100%%/lyonoyl\" %u"));
    }

    #[test]
    fn the_name_is_the_one_in_the_desktop_entry_group() {
        let entry = "[Desktop Action compose]\nName=Write\n\n[Desktop Entry]\nType=Application\n\
                     Name[ru]=Почта\nName = Some Mail\nExec=some-mail %u\n";

        assert_eq!(name_in(entry).as_deref(), Some("Some Mail"));
        assert_eq!(name_in("[Desktop Entry]\nType=Application\n"), None);
    }

    #[test]
    fn an_entry_that_could_lead_out_of_the_folders_is_not_looked_for() {
        assert_eq!(name_of("../../etc/passwd"), None);
        assert_eq!(name_of(".hidden.desktop"), None);
    }
}
