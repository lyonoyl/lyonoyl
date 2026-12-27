//! Windows: the registry, read and written with `reg.exe`, and the system's own page of default
//! apps.
//!
//! Windows lets no application make itself the default: since Windows 8 the choice is kept under a
//! hash only the system's own settings can write. What an application can do is register as one
//! that opens mail links, under the current user, and open that page for the person to choose it.

use std::process::Command;

use crate::ports::mail_links::{MadeDefault, MailLinks, MailLinksError, MailLinksHandler};

/// What this application is registered as: the class that opens a `mailto:` link, and the name it
/// is listed under on the page of default apps.
const CLASS: &str = "LyonoylMail.mailto";
const LISTED_AS: &str = "Lyonoyl Mail";
/// Where the person's choice is kept: newer builds of Windows 11 write it under `UserChoiceLatest`,
/// and the key before it is read where that one is not.
const LATEST_CHOICE: &str =
    r"HKCU\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\mailto\UserChoiceLatest";
const CHOICE: &str =
    r"HKCU\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\mailto\UserChoice";
/// What opens a link when nobody chose: the scheme's own command, from before there was a choice.
const UNCHOSEN: &str = r"HKCR\mailto\shell\open\command";
/// The page of default apps, open at this application's own entry where the system has one.
const SETTINGS_PAGE: &str = "ms-settings:defaultapps?registeredAppUser=Lyonoyl%20Mail";

pub struct SystemMailLinks;

impl MailLinks for SystemMailLinks {
    fn handler(&self) -> Result<MailLinksHandler, MailLinksError> {
        let chosen = match value(LATEST_CHOICE, Some("ProgId"))? {
            None => value(CHOICE, Some("ProgId"))?,
            latest => latest,
        };
        let Some(class) = chosen else {
            return Ok(if value(UNCHOSEN, None)?.is_some() {
                MailLinksHandler::Elsewhere {
                    name: None,
                    icon: None,
                }
            } else {
                MailLinksHandler::Nobody
            });
        };

        if class.eq_ignore_ascii_case(CLASS) {
            return Ok(MailLinksHandler::Here);
        }

        // The name the application gave itself. One that points into a resource, `@{…}`, only
        // the system can read, and a class's own description is no name: most say
        // "URL:MailTo Protocol".
        let name = value(
            &format!(r"HKCR\{class}\Application"),
            Some("ApplicationName"),
        )
        .ok()
        .flatten()
        .filter(|name| !name.starts_with('@'));

        Ok(MailLinksHandler::Elsewhere { name, icon: None })
    }

    fn make_default(&self) -> Result<MadeDefault, MailLinksError> {
        let program = std::env::current_exe().map_err(|_| MailLinksError::Refused)?;
        let program = program.to_str().ok_or(MailLinksError::Refused)?;

        let class = format!(r"HKCU\Software\Classes\{CLASS}");
        let capabilities = format!(r"Software\Clients\Mail\{LISTED_AS}\Capabilities");
        let entries = [
            (class.clone(), None, LISTED_AS.to_owned()),
            (
                format!(r"{class}\DefaultIcon"),
                None,
                format!("\"{program}\",0"),
            ),
            (
                format!(r"{class}\shell\open\command"),
                None,
                format!("\"{program}\" \"%1\""),
            ),
            (
                format!(r"HKCU\{capabilities}"),
                Some("ApplicationName"),
                LISTED_AS.to_owned(),
            ),
            (
                format!(r"HKCU\{capabilities}"),
                Some("ApplicationDescription"),
                LISTED_AS.to_owned(),
            ),
            (
                format!(r"HKCU\{capabilities}\URLAssociations"),
                Some("mailto"),
                CLASS.to_owned(),
            ),
            (
                r"HKCU\Software\RegisteredApplications".to_owned(),
                Some(LISTED_AS),
                capabilities.clone(),
            ),
        ];
        for (key, name, data) in &entries {
            if !write(key, *name, data) {
                return Err(MailLinksError::Refused);
            }
        }

        // Explorer answers 1 whether it opened the page or not, so only its starting is asked.
        quietly(Command::new("explorer.exe").arg(SETTINGS_PAGE))
            .spawn()
            .map_err(|_| MailLinksError::Refused)?;

        Ok(MadeDefault::AskedTheSystem)
    }
}

/// One value of one key: nothing when either is not there, and not known when `reg` could not be
/// asked at all. Without a name, the key's default.
fn value(key: &str, name: Option<&str>) -> Result<Option<String>, MailLinksError> {
    let mut command = Command::new("reg");
    command.arg("query").arg(key);
    match name {
        Some(name) => command.arg("/v").arg(name),
        None => command.arg("/ve"),
    };

    let output = quietly(&mut command)
        .output()
        .map_err(|_| MailLinksError::Unknown)?;
    if !output.status.success() {
        return Ok(None);
    }

    Ok(printed_value(&String::from_utf8_lossy(&output.stdout)))
}

/// The data of the one value `reg query` printed: what follows its type on the line that has one.
///
/// Printed in the console's own code page, so a name outside it comes back with the replacement
/// character in it, and is then no name to show.
fn printed_value(printed: &str) -> Option<String> {
    printed.lines().find_map(|line| {
        let (_, data) = line
            .split_once("REG_SZ")
            .or_else(|| line.split_once("REG_EXPAND_SZ"))?;
        let data = data.trim();

        (!data.is_empty() && !data.contains('\u{FFFD}')).then(|| data.to_owned())
    })
}

/// Writes one text value under the current user, making the key if it is not there.
fn write(key: &str, name: Option<&str>, data: &str) -> bool {
    let mut command = Command::new("reg");
    command.arg("add").arg(key);
    match name {
        Some(name) => command.arg("/v").arg(name),
        None => command.arg("/ve"),
    };
    command.args(["/t", "REG_SZ", "/d", data, "/f"]);

    quietly(&mut command)
        .status()
        .is_ok_and(|status| status.success())
}

/// A console program started by an application that has no console opens a console window of
/// its own for as long as it runs, unless it is asked not to (`CREATE_NO_WINDOW`).
fn quietly(command: &mut Command) -> &mut Command {
    #[cfg(target_family = "windows")]
    {
        use std::os::windows::process::CommandExt;

        command.creation_flags(0x0800_0000);
    }

    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_value_is_what_follows_its_type() {
        let printed = "\r\nHKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\Shell\\Associations\\\
                       UrlAssociations\\mailto\\UserChoice\r\n    ProgId    REG_SZ    \
                       Thunderbird.Url.mailto\r\n\r\n";

        assert_eq!(
            printed_value(printed).as_deref(),
            Some("Thunderbird.Url.mailto")
        );
    }

    #[test]
    fn a_default_value_is_read_the_same_way() {
        let printed =
            "\r\nHKEY_CLASSES_ROOT\\Some.Class\r\n    (Default)    REG_SZ    Some Mail\r\n";

        assert_eq!(printed_value(printed).as_deref(), Some("Some Mail"));
    }

    #[test]
    fn nothing_is_read_from_an_empty_value_or_one_the_console_could_not_print() {
        assert_eq!(printed_value("    (Default)    REG_SZ    \r\n"), None);
        assert_eq!(
            printed_value("    (Default)    REG_SZ    P\u{FFFD}chta\r\n"),
            None
        );
        assert_eq!(printed_value("ERROR: something\r\n"), None);
    }
}
