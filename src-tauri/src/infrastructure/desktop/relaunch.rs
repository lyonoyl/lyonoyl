//! Starting this application again: once an update has put a new version where the running one
//! was, and once the files that would not open have been set aside.
//!
//! **After this copy has quit, and the way a click on its Dock icon opens it.** Tauri's own restart
//! asks macOS for another copy while this one is still running, in the background, and macOS gives
//! a copy started that way a Dock icon of its own beside the one a person keeps there: the new
//! version came up behind the window under an icon nobody put in the Dock, while the one they did
//! put there went dark. So a small shell is left behind that waits for this process to end and only
//! then asks macOS to open the application, which starts once, in front, under its own icon.
//!
//! Elsewhere Tauri's restart is the restart: a new process from the file this one started from,
//! which is where an update puts the new version — Windows's program, the AppImage `APPIMAGE`
//! names, or the program a Debian package installed.

#[cfg(target_os = "macos")]
use std::path::Path;

/// What opens an application the way the Dock and the Finder do.
#[cfg(target_os = "macos")]
const OPEN: &str = "/usr/bin/open";

/// How long the shell waits for this process to end, in tenths of a second: far longer than keeping
/// what is being written and closing the databases take. A copy still running after that is one
/// that is stuck, and the new one is opened beside it, as a copy of its own, rather than not at all.
#[cfg(target_os = "macos")]
const WAITS_AT_MOST: u32 = 300;

/// The shell's whole script. `$1` is the process to outlive, `$2` the bundle, `$3` what opens it
/// and `$4` the tenths of a second to wait. Each arrives as an argument of its own, so a path with
/// spaces or quotes in it is a path and never a command.
///
/// An open that fails is asked again, four times more and a fifth of a second apart, rather than
/// leaving nothing running.
#[cfg(target_os = "macos")]
const WAIT_THEN_OPEN: &str = r#"waited=0
while /bin/kill -0 "$1" 2>/dev/null && [ "$waited" -lt "$4" ]; do
  /bin/sleep 0.1
  waited=$((waited + 1))
done
if /bin/kill -0 "$1" 2>/dev/null; then exec "$3" -n "$2"; fi
tries=1
until "$3" "$2"; do
  [ "$tries" -ge 5 ] && exit 1
  /bin/sleep 0.2
  tries=$((tries + 1))
done"#;

/// Starts this application again, as the only copy running.
///
/// On macOS the application ends here, the way Cmd+Q ends it, so what is being written is kept as
/// on any other way out, and the shell left behind opens it again. A binary in no bundle — one run
/// straight out of `target` — has nothing to open, and gets Tauri's restart.
pub fn restart(app: &tauri::AppHandle) {
    #[cfg(target_os = "macos")]
    if let Ok(bundle) = crate::infrastructure::updates::the_bundle_this_is_running_from() {
        let left = open_once_gone(std::process::id(), &bundle, Path::new(OPEN), WAITS_AT_MOST);
        if left.is_ok() {
            app.exit(0);
            return;
        }
    }

    app.restart()
}

/// Leaves behind a shell that opens `bundle` with `open` once the process `pid` has ended.
///
/// Not waited for: it has to outlive this process, and launchd takes it over when this one ends.
#[cfg(target_os = "macos")]
fn open_once_gone(pid: u32, bundle: &Path, open: &Path, waits_at_most: u32) -> std::io::Result<()> {
    the_shell(pid, bundle, open, waits_at_most)
        .spawn()
        .map(drop)
}

/// The shell [`open_once_gone`] leaves behind, with what it is handed. A process group of its own,
/// so nothing sent to this application's group on its way out reaches it.
#[cfg(target_os = "macos")]
fn the_shell(pid: u32, bundle: &Path, open: &Path, waits_at_most: u32) -> std::process::Command {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};

    let mut shell = Command::new("/bin/sh");
    shell
        .arg("-c")
        .arg(WAIT_THEN_OPEN)
        .arg("restart")
        .arg(pid.to_string())
        .arg(bundle)
        .arg(open)
        .arg(waits_at_most.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
    shell
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command};
    use std::time::{Duration, Instant};

    use super::{open_once_gone, the_shell};

    /// Far more than the shell needs, so a busy machine is not a failing test.
    const AT_MOST: Duration = Duration::from_secs(10);

    /// A folder of the test's own, with a stand-in for `open` in it that writes down what it was
    /// handed, one argument a line, and opens nothing. It fails its first `refusals` calls.
    struct Opener {
        dir: PathBuf,
    }

    impl Opener {
        fn new(name: &str, refusals: u32) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("lyonoyl-relaunch-{name}-{}", std::process::id()));
            std::fs::remove_dir_all(&dir).ok();
            std::fs::create_dir_all(&dir).expect("a temporary directory");

            let script = format!(
                "#!/bin/sh\n\
                 calls=$(($(/bin/cat '{calls}' 2>/dev/null || echo 0) + 1))\n\
                 echo \"$calls\" > '{calls}'\n\
                 [ \"$calls\" -le {refusals} ] && exit 1\n\
                 printf '%s\\n' \"$@\" > '{said}'\n",
                calls = dir.join("calls").display(),
                said = dir.join("said").display(),
            );
            std::fs::write(dir.join("open"), script).expect("the stand-in is written");
            std::fs::set_permissions(dir.join("open"), std::fs::Permissions::from_mode(0o755))
                .expect("the stand-in runs");

            Self { dir }
        }

        fn path(&self) -> PathBuf {
            self.dir.join("open")
        }

        fn bundle(&self, name: &str) -> PathBuf {
            self.dir.join(name)
        }

        /// What it was handed, once it has been: nothing within [`AT_MOST`] is `None`.
        fn handed(&self) -> Option<Vec<String>> {
            let until = Instant::now() + AT_MOST;
            while Instant::now() < until {
                if let Ok(said) = std::fs::read_to_string(self.dir.join("said")) {
                    return Some(said.lines().map(str::to_owned).collect());
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            None
        }

        fn calls(&self) -> u32 {
            std::fs::read_to_string(self.dir.join("calls"))
                .ok()
                .and_then(|calls| calls.trim().parse().ok())
                .unwrap_or(0)
        }

        fn has_opened(&self) -> bool {
            self.dir.join("said").exists()
        }
    }

    impl Drop for Opener {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.dir).ok();
        }
    }

    /// A process standing in for the running copy.
    fn a_copy_that_runs() -> Child {
        Command::new("/bin/sleep")
            .arg("30")
            .spawn()
            .expect("a process to outlive")
    }

    /// Ended, and reaped as launchd reaps the real copy: one ended and not yet reaped is still a
    /// process to `kill -0`.
    fn ended(mut copy: Child) {
        copy.kill().ok();
        copy.wait().expect("the process is reaped");
    }

    fn named(bundle: &Path) -> String {
        bundle.display().to_string()
    }

    /// The defect: opened as another copy while the old one still ran, macOS gave the new version a
    /// Dock icon of its own and left the one a person keeps in the Dock dark.
    #[test]
    fn the_application_is_opened_once_the_old_copy_has_ended_and_not_before() {
        let opener = Opener::new("after", 0);
        let bundle = opener.bundle("Lyonoyl Mail.app");
        let copy = a_copy_that_runs();

        open_once_gone(copy.id(), &bundle, &opener.path(), 300).expect("the shell is left");
        std::thread::sleep(Duration::from_millis(500));
        assert!(!opener.has_opened(), "opened while the old copy still ran");

        ended(copy);
        assert_eq!(
            opener.handed(),
            Some(vec![named(&bundle)]),
            "not one plain open of the bundle"
        );
    }

    #[test]
    fn a_copy_that_has_already_ended_is_followed_at_once() {
        let opener = Opener::new("gone", 0);
        let bundle = opener.bundle("Lyonoyl Mail.app");
        let copy = a_copy_that_runs();
        let pid = copy.id();
        ended(copy);

        open_once_gone(pid, &bundle, &opener.path(), 300).expect("the shell is left");

        assert_eq!(opener.handed(), Some(vec![named(&bundle)]));
    }

    /// A copy stuck on its way out still gets the new version opened beside it, as a copy of its
    /// own, rather than nothing at all.
    #[test]
    fn a_copy_that_outlives_the_wait_gets_the_new_one_opened_beside_it() {
        let opener = Opener::new("stuck", 0);
        let bundle = opener.bundle("Lyonoyl Mail.app");
        let copy = a_copy_that_runs();

        open_once_gone(copy.id(), &bundle, &opener.path(), 3).expect("the shell is left");

        assert_eq!(opener.handed(), Some(vec!["-n".to_owned(), named(&bundle)]));
        ended(copy);
    }

    /// The bundle's path arrives as one argument however it is spelt, and nothing in it is run.
    #[test]
    fn a_path_with_quotes_and_a_substitution_in_it_is_a_path_and_never_a_command() {
        let opener = Opener::new("quoted", 0);
        let ran = opener.dir.join("ran");
        let bundle = opener.bundle(&format!(
            "Lyonoyl \"Mail\" '$(/usr/bin/touch {})' ; `/usr/bin/touch {}`.app",
            ran.display(),
            ran.display(),
        ));
        let copy = a_copy_that_runs();
        let pid = copy.id();
        ended(copy);

        open_once_gone(pid, &bundle, &opener.path(), 300).expect("the shell is left");

        assert_eq!(opener.handed(), Some(vec![named(&bundle)]));
        assert!(!ran.exists(), "something in the path was run");
    }

    #[test]
    fn an_open_that_fails_is_asked_again_a_bounded_number_of_times() {
        let opener = Opener::new("refused", 2);
        let bundle = opener.bundle("Lyonoyl Mail.app");
        let copy = a_copy_that_runs();
        let pid = copy.id();
        ended(copy);

        open_once_gone(pid, &bundle, &opener.path(), 300).expect("the shell is left");

        assert_eq!(opener.handed(), Some(vec![named(&bundle)]));
        assert_eq!(opener.calls(), 3);
    }

    #[test]
    fn an_open_that_keeps_failing_is_given_up_after_five_tries() {
        let opener = Opener::new("never", u32::MAX);
        let bundle = opener.bundle("Lyonoyl Mail.app");
        let copy = a_copy_that_runs();
        let pid = copy.id();
        ended(copy);

        // The shell is waited for to its end, the one state in which no try can still come: a fixed
        // pause was cut short by a busy machine, which got four tries in, and could hide a sixth.
        let gave_up = the_shell(pid, &bundle, &opener.path(), 300)
            .status()
            .expect("the shell runs to its end");

        assert!(!gave_up.success(), "the shell did not say it gave up");
        assert_eq!(opener.calls(), 5);
        assert!(!opener.has_opened());
    }
}
