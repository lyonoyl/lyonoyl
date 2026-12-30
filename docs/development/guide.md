# Working on Lyonoyl Mail

How to run it, develop against a mail server, and make a release. How to build it on each system is in [the build guide](../building/overview.md), what the product is and how to install it in [the README](../../README.md), and the rules a change has to follow in [the working contract](../../AGENTS.md).

## What the preflight needs

A build needs what [the build guide](../building/overview.md#what-each-system-needs) lists, and the preflight needs more:

| Requirement | Version | Install |
| --- | --- | --- |
| [Docker](https://docs.docker.com/get-docker/) with Compose | any current | Docker Desktop on macOS and Windows, Docker Engine with its Compose plugin on Linux |
| `cargo-audit` | any current | `cargo install cargo-audit --locked` |
| `cargo-about` | 0.9.2, the one the license list is collected with | `cargo install cargo-about --locked --features cli --version 0.9.2` |
| Python 3 and git | any current | the Xcode Command Line Tools on macOS, the system's packages on Linux |

`npm run check:machine` asks whether this machine has all of it, what a build needs included, and names what is missing with how to get it; the preflight asks the same as its first step.

## Running it

| Command | What it does |
| --- | --- |
| `npm start` | **Asks what you want and runs it.** It offers only what this machine can do, and says why when it leaves the release out. |
| `npm run app` | Work on the code: a debug build with hot reload. Editing the interface updates the open window; editing Rust rebuilds and restarts it. On macOS it signs what it launches—see below for why that is not about distributing anything. |
| `npm run app:dev-build` | macOS. A debug build of the application's bundle, signed, at `target/debug/bundle/macos/Lyonoyl Mail.app`, for working against rather than for sending anybody. |
| `npm run app:screenshots` | macOS. The application over a made-up scene, for taking screenshots: [A build for screenshots](#a-build-for-screenshots). |
| `npm run app:clean` | macOS. The application at its first start, beside the real one, and gone once it is quit: [The application at its first start](#the-application-at-its-first-start). |

The build to keep, and each system's installers, are in [the build guide](../building/overview.md).

Two commands look like they should run the app but do not: `npm run build` only bundles the frontend, and `npm run dev` serves that frontend in a browser, where the native part is missing and every call into it fails.

### macOS: the keychain and development builds

Every account keeps its password in the system store, the three development accounts `scripts/mail-server/reset.sh` fills included: there is no development bypass, and the application holds no password of its own. The build for screenshots is apart from this, and holds nobody's mail: [A build for screenshots](#a-build-for-screenshots).

macOS asks before letting a development build read a password back, because every `cargo build` produces an ad-hoc signature the system treats as a new application. **Signing with a certificate is what stops it, and `npm run app` does that**—see below. On a checkout with no certificate set up, expect the dialog and answer it with **Always Allow**, which holds until the next Rust rebuild.

The measurements, and why a keychain timing taken from `cargo test` means nothing, are in [the platform differences](../platforms/differences.md).

### A mail server to develop against

Connecting the application to a real mailbox to debug synchronization is how a developer loses their own mail. There is a local server instead—Dovecot for reading and Postfix for sending, in two containers, reachable only from this machine. Start it before `cargo test`: without it, the tests that ask a real server what it did skip themselves and pass.

```bash
docker compose -f docker/mail-server/compose.yml up -d --build --wait
scripts/mail-server/reset.sh                   # every development mailbox back to the corpus
scripts/mail-server/seed.sh you@example.com 50 # a larger mailbox, 50 copies of the corpus
```

It reads on `127.0.0.1:1143` and takes mail to send on `127.0.0.1:1587`, both without encryption, which the client accepts for loopback addresses and nothing else. Any address works as a user name—its mailbox is made the first time it is used—and the password is always `lyonoyl`. It advertises `CONDSTORE`, `QRESYNC`, and `SPECIAL-USE`, so all three synchronization strategies can be exercised against it.

**The tests do not read the development accounts.** A test that needs mail signs in as an address of its own and fills that mailbox itself—`corpus-…@lyonoyl.local` with the corpus, over IMAP, left alone while it holds the corpus byte for byte from the first UID, and started over and filled again when it holds anything else—so a server started on an empty volume is enough for the whole suite. The development accounts are for a person looking at the application. `scripts/mail-server/reset.sh --if-fresh` fills them only when none of them holds a message in any folder and empties nothing; `scripts/checks/preflight.sh` runs it that way.

**It relays nowhere.** Sending asks you to sign in first, and takes recipients at `example.com`, `example.net`, `example.org`, `lyonoyl.local`, `first-domain.test`, and `second-domain.test` only. Each message is filed in the inbox that signs in as the address it was sent to. Any other recipient is refused while the message is still being addressed, so nothing sent here reaches anybody.

**Watching a sent message arrive.** Add two accounts on the account screen—`zeta@first-domain.test` and `kappa@second-domain.test`, say—each reading from `127.0.0.1` port `1143` and sending through `127.0.0.1` port `1587`, no encryption on either, the address as the user name and `lyonoyl` as the password. Write from one to the other and send; the message is in the other's inbox at its next pass, or at once after you press the refresh button. The server's side of it, as it happens:

```bash
docker logs -f lyonoyl-mail-submission    # "status=sent (250 2.0.0 ... Saved)" is the hand-over
docker exec lyonoyl-mail-server doveadm search -u kappa@second-domain.test mailbox INBOX all
```

`scripts/mail-server/reset.sh` drops anything still waiting to be delivered before it empties the mailboxes, so a reset leaves nothing behind that arrives afterwards.

Stop it with `docker compose -f docker/mail-server/compose.yml down -v`; the `-v` throws the mailboxes away as well.

### The application at its first start

`npm run app:clean` builds the application with the `clean` feature, which no other build compiles in, opens it, and waits for it to be quit. It is the application, reading and sending real mail and signing in to Google when the identity file gives the client, as a person meets it the first time it starts: for showing that start from the beginning, as often as it is wanted.

- **It touches nothing of the real application's.** Its profile is `~/Library/Application Support/Lyonoyl Mail Clean`, emptied at every start, its secrets are filed in the keychain under `Lyonoyl Mail Clean`, it never looks for an update or offers to open email links, and the system knows it as another application, `com.lyonoyl.mail.clean`, so it runs beside the real one.
- **Quitting it takes away everything it left**: the profile, the keychain entries filed under its name, what macOS keeps for it by its identifier, and the application itself. It shows no notifications, since the first would leave it a line in the system's notification settings that nothing takes away. Ctrl-C in the terminal ends it the same way, and a second Ctrl-C stops the command at once and leaves the rest to the next run.
- **Show it with a Google account the real application does not hold.** Removing an account here takes back what Google granted the client both of them sign in as.
- **An application `app:build` left in `target/release/bundle/`** is set aside while it builds and put back.

### A build for screenshots

`npm run app:screenshots` builds the application with the `screenshots` feature, which no other build compiles in, and opens it. It is the application in every part a person sees, over a profile of its own that is emptied at every start and filled from a scene: the accounts, their groups, the language, and the mail, read by the pass every account is read with, from servers that answer out of the scene.

- **Its mail comes from no server, and what is done in it goes to none.** Every pass, every message opened, and every account checked or added is answered from the scene, and an account the scene does not have has no connection. Marking a message, moving it, throwing it out, and sending one are taken as a server takes them and passed on to nobody: the scene does not change, and the next start plays it again. What a person asks the window for still goes where it would: a link, the pictures from the web in a message, the settings a domain publishes for its mail.
- **It touches nothing of the real application's.** Its profile is `~/Library/Application Support/Lyonoyl Mail Screenshots`, its secrets are kept in memory while it runs, and the system's store is never asked, it never looks for an update, and the system knows it as another application, `com.lyonoyl.mail.screenshots`, so it runs beside the real one.
- **It is left at `target/screenshots/Lyonoyl Mail.app`.** Opening it again plays the scene again, dated from that moment. An application `app:build` left in `target/release/bundle/` is set aside while it builds and put back.

The scenes are in `mocks/screenshots/`, a folder each, named by language; `en` is the one there is, and it is played unless another is named: `npm run app:screenshots -- --<language>` plays `mocks/screenshots/<language>`. A folder holds `scene.json`, and beside it whatever its messages written in HTML show. The test suite reads and plays every folder there, so a scene that would be refused is refused by `scripts/checks/preflight.sh` before anybody builds it.

| Field | What it holds |
| --- | --- |
| `language` | The window's language, as its catalog is named. The system's where there is none. |
| `welcome` | `true` opens the window on the welcome, as on a first start. Behind it where there is none. |
| `appearance`, `palette` | `light`, `dark`, or `system`, and one of that appearance's palettes as the settings store it: `paper`, `nord`. Light on Paper where there is neither. |
| `accounts` | An `address`, a `name` where the account goes by one, and its `mail`. Every account has an inbox, drafts, sent mail, an archive, junk, and trash, whether or not anything is in them. The top of the sidebar is in the order they are listed, and a group stands where its first account is. |
| `from`, `to` | `Name <address>`, or an address alone. `to` is the account where there is none. |
| `subject`, `text` | The subject, and what the message says as plain text, which the list shows under the subject. |
| `html` | A file in the scene's folder holding the message as HTML, which is what the reader shows. A picture it names by a path in that folder, `<img src="moodboard/cover.jpg">`, travels inside the message, so the file opens in a browser the way the reader shows it. PNG, JPEG, GIF, or WebP. |
| `open` | The message the window opens on, chosen in the list. One in a scene at most. |
| `ago` | How long before the start it arrived: `40m`, `5h`, `3d`. |
| `folder` | `inbox`, `sent`, `archive`, `junk`, or `trash`. The inbox where there is none. |
| `unread`, `flagged` | As the list shows them. Read and unflagged where they are absent. |
| `id`, `answers` | A name for a message, and the name of the message this one answers: the two are one conversation, and the answer arrives after what it answers. |
| `groups` | A `name`, the `accounts` in it in the order they are drawn, and `collapsed` where it is folded. An account is in one group at most, and a group with none in it stands last. |

A field nothing reads, an address that is not one, an answer to nothing, and a file outside the scene's folder are refused with the place they are in. The window does not open over a scene it refused, and the script prints what was said.

### Every system's installers, from a Mac

`npm run app:release:all` makes every installer on one Mac, one build at a time: macOS here, Windows in the Windows guest, and Linux in a container, each for arm64 and for x64. `npm run app:release:windows:x64`, and the three other commands for Windows and Linux, make one of them the same way. Each build is `npm run app:release` run on its system, and what each made is gathered in `publish/<version>/`, where everything of the version is.

- **What is built is the tree as it is here.** Every file git holds, or would hold once added, and none it ignores, so a build that needs a file git leaves out fails; the run names the commit and how many changes are not committed in it.
- **Windows is the guest [the virtual machines guide](../platforms/virtual-machines.md) builds.** SSH reaches it as `lyonoyl-windows` and UTM knows it as *Windows 11 ARM64*, and `LYONOYL_WINDOWS_SSH` and `LYONOYL_WINDOWS_VM` name others; one that is off is started, and shut down once its builds are done, and a build cut short by Windows restarting on its own to finish its updates is made again, once, when the guest answers again.
- **What a Windows build needs is installed first.** Before each build, `scripts/dev/windows-toolchain.ps1 -For <processor>` installs what the guest lacks, and the build for x64 is compiled on the arm64 guest with Visual Studio's compiler for x64.
- **Linux is `docker/linux-build/Dockerfile`.** An image for each processor, x64 under Rosetta, with the tree, the toolchain, and the build in a volume for each, `lyonoyl-linux-arm64` and `lyonoyl-linux-x64`, which `docker volume rm` takes away whole.
- **The Google client and the update key's public half go to each build on its standard input.** Both are read from the identity file here, and no guest and no container has them written down.
- **Each build opens what it made.** The AppImage unpacks itself, the Debian package and the Windows installer are unpacked without being installed or run, and a build stops where anything in them names the machine it was made on or whoever made it there: the home directory however a path writes it, and the name of the account or the computer where it holds anything but letters, since a plain word stands in other people's licenses and libraries as well.
- **A build that fails leaves the others to finish**, and the run ends failed, naming the build and its log.
- **A second run makes only what is missing.** A build made before from the same files, whose installers are here as it made them, with the update key compiled in where the identity file names one, is not made again.
- **The release is the same run, with its notes.** `npm run app:release:all:notes` makes the builds this makes, then lays the release out from them, as [Every release](#every-release) says.

`files/` there holds every installer, named by the system and the processor and never by the version, which is the folder's, and beside each Windows installer the program it installs, gzipped, which is what a copy on Windows takes to update itself, with `SHA256SUMS` over every file in it; `logs/` holds each build's whole output and its record: each file it made, its size, its digest, whether it is signed, and whether the update key is compiled in. Sums that change take away the seal the release made over them, and the run says so. The run ends with a table of every file, its size, the processor it is for, whether it is signed, and how long its build took, and fails where a build does not carry the update key the identity file names, since a copy installed from it never updates itself.

**How long each takes**, measured on an Apple silicon Mac:

| Build | How long |
| --- | --- |
| macOS for arm64 | 13 min 27 s, the whole preflight included |
| Linux for arm64 | 5 min 36 s from an empty volume, and 1 min 7 s once it holds a build |
| Linux for x64, under Rosetta | About ten minutes the first time, and 8 min 28 s once for its image; 2 min 3 s once its volume holds a build |
| Windows for arm64, in the guest | 28 min 38 s when the application's code has changed, 19 min 14 s of it compiling the application's own crate, and 2 min 36 s when it has not |
| Windows for x64, in the guest | 21 min 47 s when the application's code has changed, 17 min 27 s of it compiling the application's own crate, and 16 min 41 s the first time, Rust's library for x64 included |

## Before a commit

`scripts/checks/preflight.sh` must be green before every commit, and it is the whole answer: GitHub runs the same checks again on every pull request, as [On GitHub](#on-github) says. It fails the run rather than warning: a failed step is recorded and the steps after it still run, so the summary names every failure. Two things stop it outright: a tool it needs and cannot find, at the first step, and a mail server it cannot start, at the second—a check that skips itself and reports green is the fault it refuses.

**It ends with a summary.** Every step, passed or failed, with how long it took, and under a failed one what failed: for the two test suites, every failed test, grouped by the test program or the file it is in, with where it stopped, the first lines of what it said, and why where the reason is one the summary knows—a mail server that stopped, a connection to it that never completed, a machine with no port left. `scripts/checks/failed-tests.mjs` reads what the suites wrote: the Rust suite's whole output stays in `target/preflight/rust-tests.log` and the component suite's report in `target/preflight/frontend-tests.json`. The Rust suite runs with `--no-fail-fast`, so a failed test program does not keep the ones after it from running.

| What it asks | Why it is in the list |
| --- | --- |
| This machine | `scripts/checks/machine.mjs`: everything the steps below call, asked at once, each missing thing with how to get it—what a build needs, as [the build guide](../building/overview.md#what-each-system-needs) lists it, and [what the preflight needs](#what-the-preflight-needs). The `rustc` first on PATH must be rustup's own, since only it honors `rust-toolchain.toml`, and a newer clippy refuses this tree on lints the pinned one lacks. It refuses an environment that sends SQLCipher to another library, as [What encrypts the databases](../platforms/differences.md#what-encrypts-the-databases) says. On a Mac that has run 49.7 days without a restart, it watches for 35 seconds whether the system still clears closed connections: one that keeps them hangs new connections at random, the tests' to the mail server among them, so it says to restart the Mac. |
| The development mail server | Alone, the tests that ask a real mail server what it did skip themselves and pass when nothing answers, so this run starts the server itself and sets `LYONOYL_MAIL_SERVER_REQUIRED=1`, which turns each of those skips into a failure. It asks Docker first, and stops at once, saying which, when that gets no answer within 20 seconds or Docker refuses this user. It then starts the server, waits up to 180 seconds for it to report healthy, and stops if either of its two ports does not come up. Where it stops, it names the command that ran and prints what Docker says about the two containers. A server whose development accounts hold no mail at all is filled from the corpus; one where any of them holds mail is left as it is. |
| `cargo fmt --check`, `cargo clippy -D warnings` | Formatting and lints, with warnings refused. |
| `cargo clippy --features screenshots` | The same over the build for screenshots, which no other step compiles. |
| `cargo clippy --features clean` | The same over the application at its first start, which no other step compiles either. |
| `cargo test --workspace` | Everything, including the tests that talk to that server. |
| `cargo clippy --release` | That the release profile still compiles, and without a warning, which the debug one does not prove. |
| `scripts/checks/layering.sh` and its self-test | The boundaries, the permanent prohibitions, the content policy, and the anonymity rules—and then whether the gate would still refuse each of them. |
| `npm run typecheck`, `npm test` | The types and the component suite. |
| The generated bindings | Regenerated and compared, so a DTO that drifted cannot be committed. |
| The license list | Rebuilt from the tree and compared with what is committed: a dependency arrives with its license rather than announcing it. Then the window is built in memory and every package in it must have a notice in the list. A package that publishes no license file stops the collector; its project's notice goes in `src-tauri/licences/copied/` and is named in `scripts/licences/collect-npm.mjs`. |
| `cargo audit --deny yanked`, `npm audit --audit-level=high` | An advisory published against something already here—on the npm side, one rated high or critical—and a crate pulled from the registry. |
| `npm run build` | The bundle built rather than only checked. |
| `npx tauri build` | The application, built the way `npm run app:build` builds it: linked, with the frontend it carries, and on macOS packed as the `.app` with its icons and resources. A check that compiles is not a build that builds. |

**Seven advisories print on every run, and they are known.** `proc-macro-error` (RUSTSEC-2024-0370) is unmaintained, pulled in at build time by the macros of the Linux window toolkit rather than by anything that reads mail, and it is not a vulnerability. `chrono` and `pin-utils` (RUSTSEC-2026-0543, -0441) are unmaintained too: they come with `async-imap`, the IMAP client, which holds the dates a server sends in one and pins its futures with the other, and neither is a vulnerability. `zvariant`, `zbus_names`, and `zvariant_derive` (RUSTSEC-2026-0370, -0371, -0372) are unmaintained as well: they are the D-Bus layer that notifications, the Secret Service, opening a link, and the one-copy rule speak on Linux, and none of them is a vulnerability either. `glib` 0.18.5 (RUSTSEC-2024-0429) has unsoundness in two iterator implementations; it reaches this tree only through the Linux window toolkit, and nothing here touches `VariantStrIter`. Anything else it prints is new.

**One run at a time.** A second run in the same tree stops at once and names the process already running: the gate's self-test plants violations in the tree, and two runs would refuse each other's. A run killed outright leaves its lock and what it planted; the next run takes the lock over and removes those files, unstaging the one the self-test stages.

**A pass is recorded.** A run that passes records the tree it checked in `target/preflight/passed`. With `--if-changed`, which `npm run app:release:mac` passes, a tree unchanged since then is asked again only the advisories and what a build needs of this machine.

**A commit for the project is the product's, and the gate checks it.** A clone that commits under the product's name—`git config user.name` set to *Lyonoyl Mail*—has to commit at the address the product has committed under before, with commit signing turned off. The address is the one real thing involved, so it is not written here: the gate reads it from the history, and `LYONOYL_COMMIT_ADDRESS` in the environment names a different one when it has to change. Any other name is a contributor's own, and the gate does not ask about it; a pull request lands as one commit authored by the product.

### On GitHub

`.github/workflows/ci.yml` runs the checks again for every pull request and every push to the default branch. On Linux it runs `scripts/checks/preflight.sh` whole, the development mail server included, on a machine that installs first what [the preflight needs](#what-the-preflight-needs). On macOS and Windows it runs Clippy and the Rust tests, which compile the code each of those systems has of its own; neither machine holds the server's Linux containers, so the tests that ask it skip themselves there. The rest—the component suite, the gates, the license list, the advisories, and the build—runs on Linux alone. A job named CI passes once the other three have, and the default branch takes a pull request only once CI has passed.

**It holds no secret.** The checks need neither the Google client nor a signing key, so the workflow is given neither; its token can read the repository and nothing more, and every action in it is GitHub's own, pinned to a full commit with its release named beside it. A run on a pull request from outside the project starts once a maintainer has looked at the change.

**A failed run is read like one here.** Its log is the preflight's own summary, with what failed under each failed step. A step that passes here and fails there is a difference between the two machines to find, never a run to start again until it passes. A job GitHub found no machine for says so in its annotations, and that job alone is started again.

**CodeQL reads the code for security flaws.** `.github/workflows/codeql.yml` runs GitHub's CodeQL over the Rust, the TypeScript, the Python some of the checks are written in, and the workflows themselves, on every pull request, every push to the default branch, and every week, and whenever it is started from the Actions tab. Nothing is built for it: CodeQL reads each language as it stands, and compiles and runs only the Rust crates' build scripts and macros, without which the code they write cannot be read. It leaves the tests out: it reads the Rust as a release build compiles it, with `cfg(test)` turned off, and no file only the tests compile or run, whose made-up passwords and keys would each stand as a finding; `tests/repository/codeql.test.ts` fails when such a file is read, or when any other file is left out. What it finds stands on the repository's Security tab, under Code scanning, and on the pull request it came from. It holds no secret, and its token can read the repository and write what CodeQL found, and nothing more.

**OpenSSF Scorecard scores how the project is kept.** `.github/workflows/scorecard.yml` runs it every week, and whenever it is started from the Actions tab: it scores from 0 to 10 whether actions are pinned, what tokens may do, how the default branch is guarded, whether changes are reviewed, and the rest of its checks, and writes the score, with what each check found, into the run's summary. It publishes nothing, holds no secret, and its token can only read.

**The fuzzer runs every week.** `.github/workflows/fuzz.yml` runs [the fuzzer](#the-fuzzer) on Linux for an hour, and whenever it is started from the Actions tab. A run that finds something fails, and says which reading broke and nothing more: anybody signed in to GitHub can read its log and take its files, and a message that breaks a reader is a hostile message ready to send. The message is gone with that run's machine, so the reading it named is given more time here, `scripts/checks/fuzz.sh 120 markup`, until it breaks here as well. The workflow holds no secret, and its token can only read.

## The fuzzer

`scripts/checks/fuzz.sh` hands made-up messages to the code that reads what a stranger wrote, one after another, until a reader breaks or the time is up. It runs four readings, each for fifteen minutes unless its first argument names another number, on every core but one, and one of them alone when its second argument names it:

| Reading | What it is handed | What is asked of it |
| --- | --- | --- |
| `message` | A whole message, shown as it was sent, as its text, and as its source, put into words for the search, and forwarded | The page the frame is served, read again as an engine reads it, holds only the elements and attributes the sanitizer keeps, leads only to names this build gave out, and ends with its own stylesheet; opened with its pictures and without them, a message has as many invisible ones and as many others; a file is offered under a safe name |
| `markup` | The markup of a message with nothing around it, with its pictures and without | The same of the page and its pictures, reached many times sooner than through a whole message |
| `listing` | A message's headers and the first of its text | The preview is one line within its length, and no address or identifier an answer would carry ends its header's line |
| `link` | A link in a message, in a text, or handed over by the system | What opens is what was shown, and a message started from a link holds nothing the link smuggled in |

What is asked is in `src-tauri/src/infrastructure/html/asked_of_any_message.rs`, and `cargo test` asks it of every message in the corpus. The fuzzer itself is a crate of its own in `tests/fuzz/`, which no other command builds. It needs `cargo-fuzz`, installed with `cargo install cargo-fuzz --locked --version 0.13.2`, and a C++ compiler, and runs on macOS and Linux on the toolchain `rust-toolchain.toml` pins.

**It goes on from where it stopped.** Each run starts from what is written by hand—the corpus for `message` and `listing`, the short pages in `tests/fuzz/examples/` for `markup`, the examples in `tests/fixtures/links-in-text.json` for `link`—and from what the runs before it kept in `tests/fuzz/corpus/`, so a run on a machine that has run it before reaches further than a first one. That last folder can be deleted at any time. A page added to the examples stays short and about one thing: from whole messages the same minutes try six times fewer pages.

**A finding stays on the machine until its fix ships.** The run says which reading broke, not on what: the message is in `tests/fuzz/artifacts/`, what the reader said in `target/fuzz/`, and git ignores both. `cargo fuzz tmin <reading> <file> --fuzz-dir tests/fuzz --sanitizer none -- -timeout=10` cuts the message down to what still breaks it. The fix carries a message of that shape in `tests/fixtures/eml/`, as a fix for any message does, and a finding somebody could use is reported as [the security policy](../../.github/SECURITY.md) says.

**Its lock holds the product's versions.** A fuzzer that read messages with another version of a parser would prove nothing about this one, so `tests/repository/fuzz.test.ts` fails when `tests/fuzz/Cargo.lock` and `Cargo.lock` disagree. After a crate changes, or the version is raised, copy the second over the first and run `cargo metadata --manifest-path tests/fuzz/Cargo.toml --format-version 1`, which keeps what the fuzzer uses and adds what only it does.

## The log

Every run writes what happened—the journal, as the code calls it—into a `logs` folder in the data folder, beside the `databases` folder that holds `profile.sqlite3` and `accounts/`. One file per run, named for the moment it started and the process, rolling at 8 MB and stopping after eight of them; twenty runs or 64 MB are kept, whole runs at a time, and the oldest go first.

```
YYYY-MM-DDThh:mm:ss.mmmZ      312 detail  body.rendered kind=html held=0 toFetch=0 blocked=2 invisible=1 notShown=9 links=14 truncated=no bytes=~65536 took=3ms
```

The moment in UTC, milliseconds since this run began, how much it is, the event, then its fields. `awk '{print $4}'` over a file is a list of everything that happened.

**Finding it** is a button rather than a path to remember: Settings → Storage → *Show the log folder* opens it in whatever the system uses to look at folders. No path crosses the boundary in either direction—the window asks for the folder, and which one it is belongs to the core.

**Three levels.** `trouble` is somebody losing something, `worth` is a milestone of the application—an update offered—and `detail` is one line per item: a message opened, a pass, and what it cost. Every build writes `worth`, so nothing about one message is written down unless somebody turns it up. Turn it up either way:

```bash
LYONOYL_LOG=detail npm run app     # a terminal
touch "<data directory>/logs/detail"   # a person who has never opened one
```

The file is read at startup, which is also the only way to turn it up on the run where the profile will not open—and that is the run where it is wanted. It stays up for as long as the file is there, and removing it turns it back down.

**Why updating mail takes as long as it does is a question the journal answers.** At `detail`, every pass records what it cost in `took`—`saidHello` of it opening connections, and `inList`, `inFolders`, `inBackfill`, and `inBodies` by phase—beside `opened`, which is how many times the application said hello to a server during it, split by phase the same way in `onList` to `onBodies`, and `readers`, how many connections read its folders at once: with more than one, the phases are added up over them and come to more than `took`. A pass that read its inbox records in `inboxAt` when the inbox was written down, counted as the phases are, from when the account's reading began; on a pass started by a server saying mail arrived, that is when the mail reaches the window, while a pass of a round or of a press of refresh tells the window when it ends. A round records its own total and how many accounts it read at once, and every watch records what it heard—`arrived`, `changed`, `quiet`, `cannotPush`, or `failed`—and how long it `lasted`, which says when a server spoke of new mail. Every build records a mail server that stops answering: `server.paused` says in `for` how long no new connection is opened to it before one probe goes, and `server.resumed` says in `after` how long it was silent once it answers. `scripts/dev/where-the-time-went.sh` reads the newest journal and prints them; it takes `LYONOYL_LOGS` for a directory somewhere else.

`opened` is the number that decides the rest. The rule it exists for is in [the response budgets](../performance/response-budgets.md): a unit of work may not carry its own connection. A pass says `opened` as many as its `readers`—one, and up to four for a pass somebody asked for—and more only where a failure made it start a conversation again. One over six folders that says `opened=7` is opening one per folder; one that says `opened=57` is opening one per message as well.

**What a record may say is decided by the compiler, not by care.** Everything a field can carry is in `src-tauri/src/ports/journal.rs`, and none of it holds a string: there is nowhere to put an address, a subject, a filename, or the text of somebody else's error, so none of them can arrive. Sizes are rounded to a power of two, because an exact length says which message was opened. `nothing_a_message_wrote_reaches_the_journal` renders the whole corpus with the journal turned up and searches the file for anything those messages said, through base64 as well as plain.

**`log` and `tracing` are silenced at compile time**, and that is a security measure rather than tidiness: `async-imap` writes the request line it is about to send at trace level, which is `LOGIN` with the password on it, and the raw response, which is the message. Both crates are named in `src-tauri/Cargo.toml` with `max_level_off` and `release_max_level_off` so the macros expand to nothing, which no subscriber, environment variable, or dependency can undo. The test in `lib.rs` is what fails if the features are ever dropped.

## Asking a webview engine what it does

Three of the four layers message rendering rests on are properties of an engine this project did not write, and two of them cannot be checked by looking at a window: whether the policy served with a message is **enforced** looks identical to whether it is ignored, until something reaches the network. [The platform differences](../platforms/differences.md) say, row by row, which of the engines' answers were measured and which are only reasoned.

The probe asks the engine instead of watching it. It renders one message through the real scheme handler, and that message carries three pictures: two that traveled inside it, which the frame must fetch, and one pointing at a socket in this process, which the frame must not. Everything the frame asks for is counted; anything arriving at the socket is the policy having been ignored.

```bash
cargo build --package lyonoyl          # a debug build: the probe does not exist in a release one
LYONOYL_ENGINE_PROBE=1 ./target/debug/lyonoyl
```

**Close the application first.** One instance of this build runs at a time, so a probe started while the app is open exits at once—no window, no report, no line saying why. An empty answer here is that, and not a measurement.

**A real message instead of that one.** Give the variable a path or the name of a message in `tests/fixtures/eml/` and the probe renders that message through the whole of the real path—the sanitizer, the fetcher, the network, the store—and reports what the window then asked for:

```bash
LYONOYL_ENGINE_PROBE=tests/fixtures/eml/rating-stars-deep-in-tables.eml ./target/debug/lyonoyl
```

**Why one picture is not on screen** is said out loud by a development build, at the moment it is decided: whether nothing arrived, whether the host answered with a kind this build does not show, or whether the bytes were not the picture the header claimed. No address and no host appears in it—those are written by whoever sent the message. Run `npm run app` from a terminal and the lines are there among the rest.

`longest_wait_ms` is the other one. The probe hands the page the message's frame stands in a piece of work every fifty milliseconds while the engine lays out a message sitting on the bound this build allows, and records how long the longest one waited. It asks the page and not the loop of the process, because an engine may lay the frame out on the thread the page answers on while that loop goes on turning. A window that has stopped answering is a person with no sidebar, no list, and no way to leave the message—and from outside that looks exactly like a message that is merely slow. Counting how many pieces arrived would not see it: work handed to a blocked page is not lost, it queues and runs late.

`parts_missed` is the number worth having: a picture the frame asked for and the store no longer had. Zero is what an ordinary message must give. Anything else is a message rendering with holes in it, and it is the number that tells that apart from a picture that was never fetched at all. A development build also says the same thing on standard output the moment it happens, so `npm run app` shows it without a probe.

What it shows the engine is one message carrying everything a policy has to hold back at once: two pictures that came with it, one pointing at a socket in this process, a stylesheet reaching for that same socket by `@import`, `@font-face`, and a background, and a link. `paths_that_left` names whichever of them got out, so a failure says which way rather than only that there was one.

It opens a window, waits ten seconds, writes `engine-probe.json` into the working directory, and stops. The exit code is the same answer in one number: `0` all is well, `2` **the policy was not enforced**, `3` the frame never fetched the message, `1` the probe could not run. The probe ends the process itself, because `AppHandle::exit` does not carry the number on Linux.

What each engine answered is in [the platform differences](../platforms/differences.md#showing-a-message-and-what-each-engine-actually-does).

`pages_asked_for` counts every request the frame makes of the scheme—the document's, and each picture's, which is looked up as a page first—so it runs ahead of `parts_asked_for`, which counts the pictures alone. The page the probe puts the frame in comes from the same scheme and is counted with neither, and whether the frame loaded the message is asked of the message's own name. Both kinds of name answer every request until their body is closed: WebView2 asks for a picture twice where the others ask once, and a name that answered only once would leave the picture missing there.

**Make it fail before believing it.** Every answer but one checks itself: the frame loaded, the picture was fetched. "Nothing reached the socket" does not—an engine that refuses that fetch for a reason of its own reads exactly like a policy that held. So weaken the policy the frame is served with in `src-tauri/src/infrastructure/html/serving.rs` to `img-src * lyomsg:`, `font-src *`, and `style-src *`, rebuild, and run it again: the socket must ring, `paths_that_left` must name the way out, and the exit code must be `2`. Weakened, all three engines fetch all four. Then put the policy back. `img-src *` alone is not that weakening: it does not name the scheme, and [the platform differences](../platforms/differences.md) have the run where it came back quiet for the wrong reason.

**Run it in a virtual machine over SSH.** It needs a desktop session, so the machine has to have one open—but nobody has to look at it. On Ubuntu that is a graphical login; on Windows an interactive session. Copy the report back and it is the platform's row, measured.

An SSH shell is not inside that session and has to be handed its environment, or the window has nowhere to open:

```bash
export XDG_RUNTIME_DIR=/run/user/$(id -u)
export WAYLAND_DISPLAY=wayland-0     # DISPLAY=:0 on an X11 session
export DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/$(id -u)/bus
```

**It is a debug build only.** `#[cfg(debug_assertions)]`, and `cargo clippy --release` proves it compiles out.

### Setting up a machine to measure on

Three scripts build the machines the other two engines run on, and [the virtual machines guide](../platforms/virtual-machines.md) is the whole procedure step by step—what is free, what goes from where to where, and what has to be true before anything can be driven from outside the guest.

| | Run it | What it does |
| --- | --- | --- |
| `scripts/vm/prepare-host.sh` | On your machine | Makes the key the guests will trust, and gathers the script and the public key into a folder and an `.iso` to carry in |
| `scripts/vm/prepare-linux.sh` | Once, inside the Linux guest | SSH with that key, the Tauri build dependencies, Rust, Node |
| `scripts/vm/prepare-windows.ps1` | Once, inside the Windows guest, elevated | SSH with that key, and PowerShell as the shell a session is given |

Each guest script checks every step after taking it and stops at the first that did not hold, and each is safe to run again. The first one has to be run by a person at the guest's own keyboard: until it has, there is no way in—which is what it is for.

## A component from shadcn/ui

The interface is built on shadcn/ui, and shadcn/ui is copied in rather than installed: its components are in `src/shared/ui/primitives/`, kept as its command wrote them, and the three variants they are styled through—`data-open`, `data-closed`, `data-disabled`—are in `src/index.css`. The command is not a dependency of this project, so a new component is added by running it from the registry:

```bash
npx shadcn@latest add <component>
```

It writes into `src/shared/ui/primitives/`, as `components.json` says. If it adds `shadcn` to `package.json` or `@import "shadcn/tailwind.css"` to `src/index.css`, take both out again: a variant the new component uses and `src/index.css` does not hold yet is copied there from that stylesheet. The notice for everything copied is `src-tauri/licences/copied/shadcn-ui.md`, and the license list `scripts/checks/preflight.sh` rebuilds carries it.

## A crate's new version

**Cargo takes a crate version only once it has been public for seven days.** `.cargo/config.toml` sets `registry.global-min-publish-age`, so every resolution—`cargo update`, or a dependency added to a manifest and picked by the next command—passes over a version published within the week and takes the newest one older than that, and Cargo says so as it locks: `as of 7 days ago`. What `Cargo.lock` already holds stays, and a version crates.io records no publication time for is not held back.

**An urgent fix is taken by naming it.** `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow cargo update -p <crate> --precise <version>` takes that version however new it is; without the variable, Cargo refuses even a version named exactly. The fix's own new dependencies come in with it, each named with its age as Cargo locks them, so the lock's diff is read before it is committed.

**That file is everyone's, and holds nothing else.** A setting of your own—a runner that signs above all, since it names an identity—goes in `.cargo/local.toml`, which git ignores and the shared file reads when it is there, and the shared file's setting wins over anything in it. `scripts/checks/layering.sh` refuses the shared file holding anything more, the setting cut below a week or gone, and a file tracked under any other `.cargo/`.

## Signing, and why it is not only for releases

**The keychain is the reason a development build is signed**, and not distributing anything. An unsigned build is named to the system by the hash of its own binary, so every rebuild is a new application, the keychain stops recognizing it, and it can end up unable to read the key its own databases are encrypted under. Signed, it is named by the bundle and the certificate instead, and that name does not move. [The platform differences](../platforms/differences.md) carry the measurement.

`scripts/lib/holds-still.sh` is that property as a check: it asks what a build is named by and refuses one named by a hash. Everything below runs it, because "it is signed" is a different claim—a signature can still leave the hash in the name.

**`npm run app` signs what it launches**, which is where this matters most—a session of hot reloading is a rebuild every few minutes, and an unsigned rebuild is a new application to the keychain. Tauri only signs when it bundles and `tauri dev` never bundles, so the build and the launch are taken apart by a runner: `scripts/dev/runner-macos.sh` builds, signs, and then launches. Tauri is handed a process either way.

That runner is a shell script and the keychain it exists for is macOS's, so `scripts/dev/app.mjs` hands it to Tauri on macOS and nowhere else—Windows and Linux get an ordinary `tauri dev`. On macOS without a certificate set up, the runner says so at every rebuild and carries on as an ordinary `cargo`: a development session is not worth stopping over.

**The identifier is the part that is easy to get wrong.** A bare binary's identity is its file name unless it is told otherwise, so a signed `lyonoyl` would be a *different* application from `Lyonoyl Mail.app` and would need its own permission. The runner names it with the bundle's own identifier, read from `tauri.conf.json` so the two cannot drift apart, and then both carry the same rule byte for byte—one answer covers everything.

**`npm run app:dev-build` is for running the real bundle**, signed the same way. Notarization is what lets *other* machines open the application; this build is for this machine, so there is no App Store Connect key, no network, and no waiting on Apple.

**`npm run app:release:mac` is for a build somebody else opens.** Gatekeeper refuses an application, and a signed disk image, that is not notarized on every machine that did not build it, so this one signs, notarizes, and staples both, and then asks Gatekeeper what it made.

**Nothing about the identity is in this repository, and that is invariant 21 rather than an oversight.** No certificate, no team, no account, no key. `tauri.conf.json` names no signing identity, so a plain checkout builds unsigned and says so. What the build needs it reads from a file kept outside the tree:

```
~/.config/lyonoyl/signing.env      chmod 600
```

`LYONOYL_SIGNING_ENV` names another path for it. Each value in single quotes—a certificate name holds spaces and parentheses, and a line that does not quote it is a shell syntax error about a parenthesis. The first is all a development build needs; the next three are what notarizing a release needs on top; the next two are the update key, which `scripts/release/make-update-key.sh` writes there itself. Every build made with the file compiles the public half in, a development build as well, so a development build asks about updates like any other copy, and a signed one is offered a newer release once there is one. The last two are the client Google issued the project, which a build signs people in to Google as—[signing in to Google](#signing-in-to-google) says what they do:

| Name | What it is | Needed for |
| --- | --- | --- |
| `APPLE_SIGNING_IDENTITY` | The Developer ID Application certificate, named in full | Both |
| `APPLE_API_ISSUER` | The issuer of the App Store Connect key | A release |
| `APPLE_API_KEY` | That key's identifier | A release |
| `APPLE_API_KEY_PATH` | Where the `.p8` file is, also outside this tree | A release |
| `LYONOYL_UPDATE_PUBKEY` | The public half of the update key, compiled into every build made with this file | An update |
| `LYONOYL_UPDATE_KEY_PATH` | Where the secret half is, also outside this tree | An update |
| `LYONOYL_GOOGLE_CLIENT_ID` | The identifier of the client Google issued the project | Signing in to Google |
| `LYONOYL_GOOGLE_CLIENT_SECRET` | The secret Google issued with it | Signing in to Google |

The notary is asked with an App Store Connect key: one file, carrying no account password, revoked on its own without touching anything else.

### Signing in to Google

**A build signs people in to Google only when it is compiled with the project's client**, both halves of it, which the core reads while it is compiled. `npm run app` and `npm run app:build` take them from the environment, or else from the identity file, on every system: the same file under the home directory, or wherever `LYONOYL_SIGNING_ENV` says, and only these two names are read from it. Each says so when it has no client. A build without one offers no choice of provider—adding an account goes straight to the form for a server and a password—and a Google account a build with the client added fetches no mail there: the sidebar says that copy was built without that way of signing in.

**A release refuses to build without them**, and looks for both in what it built. A release is what every installed copy updates to, and one built without the client would leave each Google account added with an earlier one unable to fetch its mail.

**A sign-in asks Google for the mail alone, and Gmail says whose it is.** Asked beside who the person is, the mail becomes a box of its own on Google's page, and Continue without it grants a sign-in that can read nothing; asked alone, it is granted or refused whole. The address the account is called by comes from Gmail's profile of the mailbox the token opens, and its name from the address that mailbox sends as. So the project the client belongs to has the Gmail API turned on, in its library of APIs; a project without it signs nobody in, mail is still read and sent over IMAP and SMTP, and the Gmail API is asked those two things alone.

**The journal says how each sign-in ended**, at `worth`, so every build writes it: `signIn.answered` with what the page sent the browser back with—`aCode`, `accessDenied`, or `anotherError`—then, once Google has exchanged that code for a token, `signIn.granted` with `mail=yes` or `mail=no`, and `signIn.mailbox` with the status Gmail answered when it would not say whose mailbox the token opens: `status=403` is a project with the Gmail API turned off. Nothing else of a sign-in is written: no address, no code, no token.

**The secret is not one, and is kept like one all the same.** Google's own documentation says a desktop application cannot keep its client secret, since anyone holding the application can read it out; what protects a sign-in is the code challenge and the address it returns to on this machine, not the secret. It stays out of this tree regardless, because it names the project and whoever registered it, which is invariant 21.

### The order

**For a signed development build**, which is the one wanted day to day:

1. **A Developer ID Application certificate**, requested from the developer portal and installed in the login keychain with its private key. `security find-identity -v -p codesigning` lists it.
2. **Write `~/.config/lyonoyl/signing.env`** holding `APPLE_SIGNING_IDENTITY` and nothing else, in single quotes as above, and `chmod 600` it.
3. **`npm run app` or `npm run app:dev-build`.** Both sign. The second refuses before building if the file is missing, unreadable, or names a certificate this machine does not hold, and afterwards checks that what it built is named by the certificate rather than by a hash; the first warns at every rebuild and carries on as an ordinary `cargo` when the file is missing or unreadable, and stops with what `codesign` said when the certificate it names cannot sign.
4. **Let the signed build read the secrets the unsigned builds stored, once.** Their rule names the build that wrote them, and a signed application is a different one, so the first signed run is asked about each item exactly as a rebuild is. Answer Always Allow: the rule then names the signed build, which holds still from one build to the next. Keep the database key's item rather than removing it. Removed, it is not made again over the profile it opened: the next start offers Start fresh, which sets that profile aside with its accounts, settings, and drafts, and only the start after it makes a new key, over no databases.

**For a release**, the certificate in step 1 is the organization's Developer ID Application certificate, and to that add:

5. **An App Store Connect key** with the Developer role, downloaded once as a `.p8`. Apple does not offer it a second time. Put it outside this tree and `chmod 600` it.
6. **Add the other three values** to the same identity file: `APPLE_API_ISSUER`, `APPLE_API_KEY`, and `APPLE_API_KEY_PATH`. No team identifier: the notary is asked with the key, and the key carries the team. It is read only when notarizing as an Apple ID and a password, which this does not do.
7. **`npm run app:release:mac`.** Same refusals, plus a key that is missing or readable by more than its owner, an identity file without both halves of the Google client, a terminal that may not control Finder, which arranges the window the disk image opens in—macOS asks once, and the answer is Allow—and an open disk image of the application. Then the preflight with `--if-changed`, the build, the signature, the notarization, and the staple. The Finder window that opens near the end of the build is left alone until the release says Done. Once the build has made the disk image, the release reads the window it opens in off the image itself—the picture behind it, and where the application and the link to Applications stand—and an image whose window came out without what `tauri.conf.json` asks for is made again, up to three builds in all, before the release stops and says so. The window's layout is then written again with nothing in it but the window—Finder writes into it where it laid the window out, under the home directory of whoever built it, and what it knows of this Mac—and the image is compressed and signed again.
8. **It opens what it made and asks Gatekeeper about that**, rather than assuming: the disk image is found wherever the build put it, its own signature verifies, and then it is mounted so every question is asked of what a person would download: every file in it and every sector of its volume are read for anything naming this Mac or whoever built on it—the home directory however a path writes it, the account's name, the computer's names, and the identifiers of the Mac and its disks—and the application a person would drag out of it is named by the certificate rather than by a hash, signed, carrying the Google client, hardened runtime on, linking nothing but the system's own libraries, a notarization ticket stapled to it, and accepted by `spctl`. Any of those failing fails the run.

   The stapled ticket is the one that earns its place. Tauri skips notarization with a warning and exits zero when the credentials are missing, so a forgotten secret otherwise produces a green build and an application every other Mac refuses to open.

   **Then the disk image goes to the notary itself**, has its own ticket stapled to it, and is asked about by its own signature, the way a Mac that downloaded it asks before opening it. Gatekeeper there refuses a signed image the notary never saw, whatever the application inside carries. The Mac that built the image never asks, because nothing marked it as downloaded, so an image that opens there proves nothing about this.

A *Developer ID Installer* certificate is for `.pkg` files and is needed for neither—a `.dmg` is signed with the Application one.

## An update

**A copy updates itself only from what this project sealed, and only after its user said yes.** The first start asks, in the onboarding, whether to look for a newer version once a day, with the box clear; the answer is written when the onboarding is finished, and the settings change it later. The look names the product and not its version. Nothing is fetched before that answer is written. A build made without the update key never looks, whatever the answer.

**A copy asks one address, the project's site, `lyonoyl.com`**, for the files a release lays out below. The site answers with each file or redirects the copy to wherever it keeps it, over HTTPS and in a chain of at most ten addresses, and how it does that is its own business. The site is trusted with nothing but being there: what installs is decided by the seal and the digest, and on a Mac by the Developer ID as well.

What a copy fetches is two small files—`updates/v1/<copy>/latest.json` and its seal, `latest.json.minisig`, where `<copy>` is its kind: `macos`, `windows`, `appimage`, or `deb`—and, once a person presses *Install*, the file the manifest names for its processor, from the release's folder on the site; a name that would leave that folder is refused before anything is fetched. The file is held to the size and SHA-256 the signed manifest names before anything is done with it, and then each kind holds it to its own:

- **A Mac's archive** is unpacked in the application's own data folder, or in a hidden folder beside the running copy when that copy is on another volume, to at most a gigabyte, and must hold one application that meets the running copy's own designated requirement—the same identifier, the same team, Apple's certificate authority—which `codesign` checks over every file the bundle's signature seals. That application must also run on this Mac: code for the kind of Mac the copy runs as, and a system no newer than this one, read from its property list and its executable's header. The bundle is swapped in by two renames, and a copy whose own requirement names no team is not one an update replaces.
- **Windows's program**, gzipped, is unpacked beside the running one, to at most a gigabyte, held to being a Windows program for this copy's processor at the version offered, and swapped in by two renames; the new version is written into the program's entry in Windows's list of installed programs. Windows will not let a running program's file go, so the next start clears the old one away. Only a program with the installer's `uninstall.exe` beside it is one an update replaces.
- **An AppImage** is put beside the running one, held to being an AppImage for this copy's processor, and swapped in by two renames, and the restart starts it by the same name. The file `APPIMAGE` names is this copy only while the program runs from inside the folder `APPDIR` names.
- **A Debian package** is read by `dpkg-deb` and held to being the package the running program belongs to, for the same architecture, at the version offered, then installed by the system's `apt-get` as root, run through `pkexec`, which asks for the password, and told to remove nothing; dismissed, the version stays on offer.

A Mac holds an update to two locks, the seal and its own signature. Windows's and Linux's builds are not signed, so the seal is the one lock there.

### The key, once

```
scripts/release/make-update-key.sh
```

It makes the key outside this tree—`~/.config/lyonoyl/update.key`, locked with a password the tool asks for at the terminal—and adds `LYONOYL_UPDATE_PUBKEY` and `LYONOYL_UPDATE_KEY_PATH` to the identity file. Every build made from then on compiles the public half in, and **a copy takes an update sealed by that key and by no other, for as long as it exists**: a second key is a release every installed copy refuses, and so is a lost one. Keep the key and its password somewhere that outlives this machine. The script refuses to run over a key that is there, or one the identity file already names, and refuses a key that opens with no password.

**The team is fixed the same way.** A copy on a Mac holds an update to the identifier and the team its own signature names, so a release signed by another team, or under another bundle identifier, is one every Mac's copy installed before it refuses.

### Every release

A release command names the system, then the processor as Apple, Microsoft and Node name it. The Mac's make a notarized image, a build to try or to keep, and `npm run app:release:all:notes` makes the release itself:

| Command | What it makes |
| --- | --- |
| `npm run app:release:mac` | A notarized image for arm64, Apple silicon, the same as `npm run app:release:mac:arm64` |
| `npm run app:release:mac:arm64` | A notarized image for arm64, Apple silicon |
| `npm run app:release:mac:x64` | A notarized image for x64, Intel |
| `npm run app:release:mac:both` | Both, one full build after the other, each with an image of its own |
| `npm run app:release:all:notes` | The release: every installer for every system and processor, made once, then laid out for publishing with the version's notes and sealed |

The version is the tree's own: `[workspace.package] version` in `Cargo.toml`, repeated in `package.json` and `tauri.conf.json`, which `tests/repository/release.test.ts` holds equal, and in the two locks, `Cargo.lock`, which the next build levels by itself, and the fuzzer's, leveled as [its section](#the-fuzzer) says. A release says the version and the processor first. A processor other than this Mac's own needs Rust's library for it, and the release names the one to add before it starts.

1. **The notes**, in `publish/<version>/` at the root of the tree, which git leaves out: `notes.json`, a non-empty text under the name of every catalog in `src/shared/i18n/locales/`, which a copy shows in the language its user chose, and `release.md`, the text of the GitHub release, in English. Notes that leave a catalog out or name a language without one are refused.
2. **The release**, from the commit to publish, with `npm run app:release:all:notes`. Before anything is built it refuses a tree with changes not committed, a missing `notes.json` or `release.md`, notes that leave a catalog out, and an identity file that names no update key, and asks for the update key's password once, trying it on a throwaway file. It makes every installer as `npm run app:release:all` does, and a build made before from the same tree is not made again, so a run of that command first leaves this one only the layout. Once every build is made, each carrying the Google client and the update key, it lays the release out in one run of `scripts/release/update.sh` from the images the Macs' builds laid out, as they are. Everything of the version is then in `publish/<version>/`:

   | Path | What it is |
   | --- | --- |
   | `files/lyonoyl-mail-macos-<processor>.dmg` | What a person downloads |
   | `files/lyonoyl-mail-macos-<processor>.app.tar.gz` | What a copy takes, with nothing of this machine in it, read back for that as the disk image is |
   | `files/lyonoyl-mail-windows-<processor>-setup.exe` | What a person on Windows downloads |
   | `files/lyonoyl-mail-windows-<processor>.exe.gz` | What a copy on Windows takes: the program that installer installs, gzipped |
   | `files/lyonoyl-mail-linux-<processor>.AppImage` and `.deb` | What a person on Linux downloads, and what a copy of each kind takes whole |
   | `files/SHA256SUMS`, `files/SHA256SUMS.minisig` | Every file's digest, sealed with the update key |
   | `notes.json` | What changed, in every catalog language, written before the release |
   | `release.md` | The text of the GitHub release, written before the release |
   | `manifest/<copy>/latest.json`, `manifest/<copy>/latest.json.minisig` | A manifest for each kind of copy the release has files for—`macos`, `windows`, `appimage`, and `deb`—sealed, each with the version and what changed in every catalog language |

   A kind of copy is offered a file only where the record of the build that made it says the update key is compiled in, and Windows's program only beside the installer from the same build. Anything else stops the run, with the command that makes the file again.

   Once it is laid out, the code every copy runs reads all of it back: the seals; each manifest; the sums and every file they name; the application inside each Mac's archive, its signature, its version, and the processors it holds code for; Windows's program, its version, its processor, and the update key it carries; and each AppImage's processor. A file that is neither one a manifest offers nor the installer beside one is refused, since it would be published with the release.
3. **The GitHub release**, by hand, first as a draft: tagged `v<version>` at the commit it was built from and titled `Lyonoyl Mail <version>`, with `release.md` as its text and every file in `files/`. It is published only once every one of those files is in it, since a published release takes no more. GitHub archives the tag's source itself.
4. **`scripts/release/check-published.sh <version>`**, which brings every file back through the site, the way a copy asks, and holds each to the sums sealed here.
5. **The manifests, last**: the site answering for `updates/v1/<copy>/` with what is in `manifest/<copy>/`, for each kind of copy the release has a manifest for, and `scripts/release/check-published.sh <version>` once more, which says each is out. A manifest out before its files sends every copy after a file that is not there.

**What the site must do** is answer for each of those paths over HTTPS, with the file itself or by redirecting the copy, in a chain of at most ten addresses, the first included, and with no bot check or challenge in front of it: a copy is not a browser.

**A version is published once.** No file of a release is added, replaced, or deleted afterwards; a mistake is fixed by the next patch version. The repository's release immutability setting holds it to that: once a release is published, GitHub lets nobody change its files or move its tag, and the tag of a deleted release cannot be used again.

**What the read-back cannot ask is the copies already out there.** It holds the application to the requirement of the one it was packed from, so a release signed under another identifier or team passes it, and is refused by every Mac's copy installed before it—the paragraph about the team above is the whole of the defense.
