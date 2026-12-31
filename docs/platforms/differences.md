# Platform differences

Lyonoyl Mail ships on macOS, Windows, and Linux. This page records where the three differ, what the code does about it, and which differences are unverified.

Verified means someone ran the application and watched the behavior, the engine probe ran and reported a number, or a test asked the library itself on that system. Reasoned means the platform API was read and the call is the right one, but nobody has run it there.

## What is supported

| | Supported | Built and measured on | What a release carries |
| --- | --- | --- | --- |
| macOS | 13 Ventura and later | a Mac with Apple Silicon | a signed, notarized `.dmg` |
| Windows | 11 | Windows 11 on arm64, a virtual machine | an installer, `-setup.exe`, not signed |
| Linux | Ubuntu 24.04 LTS | Ubuntu 24.04 on arm64, a virtual machine | an `.AppImage` and a `.deb`, neither signed |

What this page marks verified was run on these three. A release carries each system's installers, for arm64 and x64, and on Windows and Linux only what this page records has been checked. The installers for x64 are made on a Mac, Windows's in the arm64 guest with Visual Studio's compiler for x64 and Linux's in a container under Rosetta, and no x64 machine here runs them: what this page verifies, it verified on arm64.

**Windows 11 rather than 10**, because WebView2 ships with the system there. On Windows 10 it is a runtime a person has to have, and the frame a message is shown in is the whole of how a message is rendered.

**Ubuntu 24.04 LTS is the reference, not the definition of Linux.** Another distribution works if it has these, and a person can check for themselves rather than look for their name in a list:

| Needs | Why |
| --- | --- |
| WebKitGTK 2.44 or newer (`libwebkit2gtk-4.1`) | The engine every question on this page is about |
| A Secret Service provider, or the master password | Where account passwords and the key the mail is written under live. The master-password path is reasoned |
| An XDG portal backend, or Zenity | The file dialog is a portal over D-Bus, and the dialog library falls back to Zenity where there is none; without either there is no dialog |
| glibc 2.39 or newer, for the `.deb` | What 24.04 builds against. Below it the package does not install; the `.AppImage` carries more of its own |
| FUSE's `fusermount` program, for the `.AppImage`—`fuse3` carries it | The `.AppImage` mounts itself through FUSE, and without the program does not start, saying none was found |

**What the packages are told, and where.** `npm run app:build` makes a bare binary on Windows and Linux, and `npm run app:release` makes the packages there—the `-setup.exe` installer, the `.AppImage`, and the `.deb`—and asks each what it is; these are the fields `tauri build` reads when it bundles them. There is no "minimum Windows version" or "minimum Linux version" to set—those floors are the engine and the libraries, not a field. What `tauri.conf.json` does carry:

| | Set to | Why |
| --- | --- | --- |
| `macOS.minimumSystemVersion` | `13.0` | Otherwise the floor is whatever the Rust target defaults to—a side effect standing where a decision belongs |
| `macOS.dmg` | a background, the window's size, and where the two icons stand | The disk image opens on a window that shows where to drag the application: the picture, `src-tauri/images/dmg-background.tiff`, holds both sizes Finder draws, for an ordinary screen and a Retina one, and an arrow on the line between the two places, and Finder lays the window out while the image is built |
| `windows.webviewInstallMode` | `skip` | The default downloads WebView2 from Microsoft **during installation**. On Windows 11 it is part of the system, so the installer does not reach the network before the application has been started once. The cost: on a Windows without it—a stripped or LTSC build—the application does not start and the installer does not say why |
| `linux.deb.depends` | the portal, a GTK or KDE backend, Zenity | The file dialog is an XDG portal over D-Bus, with Zenity where there is none |
| `linux.rpm.depends` | the portal and Zenity | The same |

`macOS.hardenedRuntime` is on by Tauri's default, which is what notarization requires, and `scripts/release/macos.sh` refuses a build without it.

## Where data is kept

| Platform | Folder | Base |
| --- | --- | --- |
| macOS | `~/Library/Application Support/Lyonoyl Mail/` | data directory |
| Windows | `%LOCALAPPDATA%\Lyonoyl Mail\` | **local** data directory |
| Linux | `~/.local/share/lyonoyl-mail/` | `$XDG_DATA_HOME` |

The databases are in a folder of their own inside it, `databases`—`profile.sqlite3`, `accounts/`, and on a Linux desktop with no keyring the file of secrets—beside the journal's `logs` and the updater's `updates`. A start that finds them at the top of the data folder moves them into it, the whole set or nothing.

Windows uses the local folder rather than the roaming one on purpose: the mail index reaches gigabytes, and a roaming profile copies its contents over the network at every sign-in. SQLite in WAL mode can also corrupt a database on a network share.

Linux keeps the lowercase hyphenated name its file managers and shells expect.

**A file opened from a message is copied into the folder for caches**, under the same name as the data folder: `~/Library/Caches/Lyonoyl Mail/Opened/` on macOS, `$XDG_CACHE_HOME/lyonoyl-mail/Opened/` on Linux, and on Windows, whose folder for caches is the local data directory itself, `%LOCALAPPDATA%\Lyonoyl Mail\Opened\`, beside `databases`. Each copy is read-only, in a folder of its own that is read-only too on macOS and Linux—Windows pays no attention to a folder's read-only attribute—and carries the mark of a download on macOS and Windows, as a saved file does. Every copy goes at the next start, and the oldest go first once the copies would weigh more than they may; Windows will not delete a file a program holds open, so there a copy still being shown stays, read-only, until a later start. The copy's folder, its permissions, its mark, and the sweep are **verified** on this Mac by the adapter's tests, which run in a folder of their own under the system's folder for temporary files; where the folder for caches lies is reasoned on all three.

## How many files the application may hold open

Every account holds its database, the database's log, and its connections to the server, and the system's own libraries open their files out of the same allowance. Before anything opens a file, the application raises its soft limit to 10,240, or to the hard limit where that is lower, and leaves a limit that is already higher as it is.

| Platform | Started from | Soft limit at the start | Status |
| --- | --- | --- | --- |
| macOS | Finder, the Dock, or `open` | 256 | **verified** |
| macOS | a terminal | the shell's own: 1,048,576 on the machine it was measured on | **verified** |
| Linux | a desktop session | 1,024 under systemd's defaults | reasoned |
| Windows | anywhere | no limit of this kind, and nothing is changed | reasoned |

When the limit runs out, AppKit, Metal, and the keychain cannot read their own files, and the application stops before its window is drawn. A run from a terminal, which is how development and the tests run, starts far above 256 and never reaches it, so the test of this starts the code again under the 256 a launch from Finder gets.

## Only one copy at a time

Opening the application while it is already open brings the existing window forward rather than starting a second copy. The same on all three, through `tauri-plugin-single-instance`: a named mutex on Windows, a name on the D-Bus session bus on Linux, and a socket in `/tmp` on macOS.

**Verified** on macOS. Reasoned elsewhere: the mechanism differs per platform and only the plugin knows the difference, so what has been watched here is the behavior, not each implementation.

## Email links

An email link, a `mailto:` link followed in a browser or another application, opens a new message here once Lyonoyl Mail is the application the system hands such links to. Which application that is, how it changes, and how a link arrives are each the system's own.

| Platform | Which application opens them | Making it this one | How a link arrives | Status |
| --- | --- | --- | --- | --- |
| macOS | `URLForApplicationToOpenURL` on `NSWorkspace`, with the name Finder shows and the application's icon | `setDefaultApplicationAtURL:toOpenURLsWithScheme:`, for the scheme `Info.plist` declares | the application's `Opened` event, whether it was running or started for the link | reasoned |
| Windows | the `UserChoiceLatest` of `mailto` under the current user, or its `UserChoice` where that is not there, read with `reg.exe`, and the scheme's own command where nobody chose; named by the `ApplicationName` the chosen class gives itself, and by nothing where it gives none | the application registers under the current user as one that opens `mailto` and opens the system's page of default apps at its entry, where the person chooses it: no application may make itself the default there | as an argument: a first start reads it, and a second start hands it to the copy already running | reasoned |
| Linux | `xdg-mime query default x-scheme-handler/mailto`, which says nobody chose by an empty answer, or on KDE and LXQt by failing with nothing printed, and the name in that desktop entry | a hidden desktop entry, `lyonoyl-mail-links.desktop`, in the person's own folder of applications, starting this program or the AppImage it runs from, made the default by `xdg-mime` | as an argument, as on Windows | reasoned |

A development build, the build made for screenshots, and the application at its first start offer neither the button in the settings nor the offer in the sidebar: each would hand every email link to a copy that is gone once the work stops. Where the system cannot say which application opens them, the settings offer no button either: making this one goes to the same system.

## Signing in through the browser

Adding a Google account shows Google's page in the browser the person chose for web addresses, asked through `tauri-plugin-opener`: `open` on macOS, the shell's own handler on Windows, and `xdg-open` on Linux. Where nothing opens it—a Linux desktop with no browser set—the window says no browser could be opened, and nothing waits. The page sends the browser back to `127.0.0.1`, at a port the system chose, which every system serves the same way, and a sign-in nobody finishes stops after fifteen minutes.

When the sign-in ends, the window is brought forward the way a second start brings it. macOS does that. Windows keeps the foreground for the application the person last used and may flash the window's button on the taskbar instead, and on Wayland the compositor decides, and may only say the application wants attention.

A build signs in to Google only when it was compiled with the project's client, which `npm run app` and `npm run app:build` read the same way on all three—[the development guide](../development/guide.md#signing-in-to-google) says how. **Reasoned** on all three.

## Updates

A copy a release installed asks for the manifest of its own kind—`macos`, `windows`, `appimage`, or `deb`—and puts the version it offers where it runs from, each system its own way. A build made without the update key never looks, and neither does a program moved out of the place its installer put it. What comes down is held to the seal and the digest on every system, and on a Mac to the running copy's own signature as well: Windows's and Linux's builds are not signed, so the seal is the one lock there, as [the threat model](../security/threat-model.md) says.

| Platform | What is replaced, and how | Status |
| --- | --- | --- |
| macOS | The application bundle it runs from, by two renames, once the bundle that came down meets the running copy's designated requirement; the restart waits for this copy to end and opens the new one under its Dock icon | **verified**—an installed copy offered, downloaded, and put in place the next release by itself, and restarted into it |
| Windows | The program the installer laid out—one with the installer's `uninstall.exe` beside it—by two renames. Windows lets a running program's file be renamed and not removed, so the old one waits beside the new until the next start clears it away; the version in Windows's list of installed programs follows the program | **verified**—an installed copy for arm64, and one for x64 under Windows's emulation, offered the next release, put it in place, and restarted into it; the restart cleared the old program away, and the list of installed programs gave the new version |
| Linux, `.AppImage` | The `.AppImage` it runs from, which `APPIMAGE` names, by two renames; the old one is removed at once, and the restart starts the new one by the same name | **verified**—an installed copy for arm64 offered the next release, put it in place under its own name, and restarted into it; the copy for x64 runs the same code and was not tried |
| Linux, `.deb` | The package, by the system's `apt-get` as root, run through `pkexec`, which asks for the password; a person who dismisses the question has stopped the update, and the version stays on offer | **verified**—an installed package for arm64 offered the next release, asked for the password through the system's own prompt, installed it, and restarted into it; a dismissed question is held by the tests alone, and the copy for x64 runs the same code and was not tried |

## Window position and size

The window stores its position, its size, and its mode (normal, maximized, full screen), and is **made** at that place and that size rather than made and then moved. A window created at one size and moved to another afterwards is a window a person watches change, and on macOS both the move and the maximize are animated. On Windows and Linux the mode is asked for as the window is built as well.

On macOS the runtime sets the place of a window it has just made a second time, in a step it queues for the main thread, and tao queues the zoom of a maximized window the same way, ahead of that step. A window asked to be maximized as it is built would be zoomed and then moved, at its zoomed size, to the place it had before it was maximized: neither maximized nor where it was left. So there a window left maximized is built at that place and zoomed once it is up, in a step tao queues behind the runtime's; the zoom is seen, and zooming back takes the window to that place. A window as large as the free area is put at the top by AppKit as it is made, and a step queued behind the runtime's puts it back there (`restore_and_show` in `src-tauri/src/bootstrap/window.rs`).

AppKit calls a window zoomed when it fills the free area of the screen, and such a window is stored as maximized. Measured: moved 3 points off it, the window is still zoomed, so it opens filling the free area again; moved 36 points down, it is not, and opens where it was left.

The size is read as the inner size and written back the same way, so nothing drifts on any platform: Windows measures the client rectangle, Linux asks GTK for the window size, macOS the content view.

| Platform | Position | Size | Mode | Status |
| --- | --- | --- | --- | --- |
| macOS | `NSWindow` frame | content view | full screen reported as maximized as well, so it is checked first | **verified** |
| Windows | `GetWindowRect` / `SetWindowPos` | client rectangle | distinct states | reasoned |
| Linux (X11) | `gtk_window_move` | GTK size | distinct states | reasoned |
| Linux (Wayland) | **not possible** | works | works | reasoned |

### Wayland cannot place its own windows

The protocol gives a client no way to learn its absolute position or to move itself; the compositor decides. GTK accepts the move request and ignores it, and the position it reports is whatever it last cached. Nothing fails and nothing is lost: the size and the mode are restored, the position is not. There is no fix at the application level—every Wayland application behaves this way.

### Mixed DPI on Windows

Coordinates are stored in logical units, and the divisor between logical and physical differs per monitor. A window left on a 150% secondary monitor can therefore be restored to the wrong place when the primary monitor is at 100%.

The rule that discards geometry landing outside every connected screen keeps the worst case away—the window never opens out of sight—but it can open on the wrong monitor.

### The settling window after a restore

A window manager answers a size request with what it is willing to grant, and that answer arrives as a resize event. Events are ignored for 500 ms after the restore so the answer does not overwrite the size the user chose. On a heavily loaded machine, or with a slow compositor, a correction could arrive later than that and be stored. If a user reports "the window keeps shrinking," this is the first place to look.

## The window's own bar

| Platform | The bar | Status |
| --- | --- | --- |
| macOS | none: the content reaches the top and the buttons float over its corner | **verified** |
| Windows | the system's own | reasoned |
| Linux | the system's own | reasoned |

macOS puts the application's name in the menu bar, so a strip inside the window repeating it is a strip of mail nobody can read. The title bar is therefore taken away there and the content given the height back, with only the top-left corner moved down out from under the close, minimize, and zoom buttons.

In its place, the strip under the buttons, across every column, answers as the bar would wherever a press lands on neither a control nor text a person could select: pressed, it moves the window with the pointer, and double-clicked, it does what System Settings has a double click on a title bar do—zoom the window, minimize it, or leave it as it is (`src/app/title-bar.ts`).

Nowhere else. On Windows and Linux the title bar is how a window is moved, closed, and told apart in a task switcher, and an application without one behaves unlike every other one on the desktop.

Which of the two the interface is in is read from the user agent, because that is the one thing available before anything else loads. Being wrong about it on Windows or Linux costs a few pixels of padding and a top that moves the window as the system's bar above it does, rather than anything a person notices.

## The count on the application's icon

What nobody has read, across every account's inbox, drawn on the icon the system shows in its Dock or taskbar. Zero takes the badge off rather than drawing a 0.

| Platform | How | Status |
| --- | --- | --- |
| macOS | `set_badge_count`—a number on the Dock icon | reasoned |
| Linux | `set_badge_count`—the same call, where the desktop supports a launcher badge | reasoned |
| Windows | **no count**: the taskbar takes a picture laid over the icon, so a number there means drawing one into an image at the size it asks for. Nothing is drawn | reasoned |

Every row is reasoned rather than measured: the count that reaches the call is covered by tests, and nobody has watched an icon change on any of the three.

The number is read from the same query the sidebar's per-account counts come from, so the icon and the rows under it cannot disagree. It is redrawn when the application starts, when a pass reports a change, and after every change a person makes, not on a timer: the query walks every account's inbox.

## The picture the application shows while it runs

The kitten on one of nine backgrounds, chosen on the last step of the onboarding or under Appearance in the settings—Ember, the one it is built with, until somebody picks another—and the same picture whether the window is light or dark. What the system draws from the application's own files—Finder, a notification—stays the picture it was built with, whichever is chosen.

| Platform | How | Status |
| --- | --- | --- |
| macOS | `setApplicationIconImage` on the shared `NSApplication`, on the main thread | **verified** |
| Windows | **not offered**: the taskbar button keeps the program's own picture whatever the window wears, since `set_icon` changes only the small one in the window's corner | **verified** |
| Linux | **not offered**: a desktop shows the picture of the application's desktop entry wherever it finds one, rather than its window's | reasoned |

It is put on when the application starts and after every change to a setting.

## The keychain prompt on macOS, and why it is a development-build problem

A macOS keychain item remembers which application created it, by that application's **code signature**, and asks the user before letting anyone else read it. A signed application reading back its own secrets is not asked at all—that is the normal, quiet case, and it is what a released build does.

A development build is not that. `cargo build` produces an ad-hoc signature with no team identifier and an identifier that carries a hash of the binary:

```
Identifier=lyonoyl-72f66b62bab0efc6
Signature=adhoc
TeamIdentifier=not set
```

The hash changes with every rebuild, so macOS sees a different application each time, the stored item's access list never matches, and the dialog appears again. **Always Allow** adds the current binary to the list and holds until the next Rust rebuild; a change to the interface alone does not rebuild it.

Two rules follow:

- **Secrets are created by the application, never by a test binary.** An item written by `cargo test` belongs to the test binary, and the application is a stranger to it from the first read. The local development accounts are added through the ordinary account form, like any other.
- **Signing is what removes the dialog**, and a certificate is what makes a signature stable. Nothing else does: keeping secrets outside the keychain would trade a dialog for the one thing this product promises not to do.

**A certificate is what makes the requirement stop moving.** Measured: signed with a certificate rather than ad-hoc, the designated requirement `codesign` records against a keychain item names the certificate instead of the binary, and is **byte for byte the same after a rebuild**—no `cdhash`, nothing derived from the bytes. That is the whole of why signing removes the dialog, and it holds for any certificate the system trusts for code signing. `scripts/lib/holds-still.sh` is the same question asked of a build, and every signed build here runs it: `npm run app` with a certificate set up, `npm run app:dev-build`, and `npm run app:release:mac`.

**How a build is signed** is in [the development guide](../development/guide.md#signing-and-why-it-is-not-only-for-releases), and the identity it signs with is kept outside the tree. On a checkout nobody has set up, a development build is ad-hoc and asks as above.

**A development account uses the keychain exactly like any other.** There is no bypass and no constant password: `SystemCredentialStore` treats every account the same, so everything above applies to the three local accounts as much as to a real one.

**The keychain API decides whether anyone is asked at all.** macOS keeps a password behind a list of applications allowed to read it. `SecItemAdd`—the modern API, and the one the `keyring` crate uses—stores an item with **no such list**, so every read asks the person, whatever the application is signed with and whether or not the keychain is unlocked. `SecKeychainAddGenericPassword` records the application that created the item, and reading back what you wrote yourself is then silent.

So on macOS the store is `security-framework` directly rather than `keyring`. A secret written through the modern API is invisible to the older API's search, so a read that finds nothing there falls back to the modern one, moves the secret across, and never has to ask about it again. Measured: writing and reading a secret takes about a second, with no dialog—`cargo test --lib a_secret_this_application_wrote -- --ignored`.

**A password stored by another build is typed once more.** An item created by a build that no longer exists cannot be read quietly by this one, and no routine fixes that from the outside—a routine that rewrites the entries is itself a test binary, which is the first rule above. Adding the account again asks for the password, stores it from the running application, and the question stops: `AddAccount` recognizes an account that is already there but has no readable password and replaces the entry instead of refusing.

**Where a binary sits decides how long the keychain takes to identify it.** Measured with the same binary and the same signature, run from two places:

| Run from | `SecKeychainAddGenericPassword` |
| --- | --- |
| `target/debug/`—where the application is | 18 ms |
| `target/debug/deps/` | 30 s |

`deps` held 672,356 files. Identifying an executable by its path means the system looking at the directory holding it, and in one that size it takes half a minute. Nothing about the signature, the certificate, or the item's access list is involved: strip the signature and it is still 30 s there and 18 ms one level up.

**So a keychain measurement is a measurement of where the binary ran from.** Test binaries sit in a directory of their own, `target/debug/build/<package>/<hash>/out/`, and nothing has been timed from there. From where the application actually runs, taking a handle costs 45 µs, finding an item 3.7 ms and writing one 18 ms. The `#[ignore]`d tests that reach the real store are still worth having, and what they say about *time* has to be read knowing where they ran from.

**A dialog nobody sees does not stop the mail.** It can be behind another window or on another desktop, and a read that waits for it waits forever: the synchronization round stops, every account with it, and nothing on screen explains why. So a read gives the store twenty seconds and then treats it as unavailable—long enough for someone who sees the dialog to answer, short enough that one they do not see costs a round rather than the day. Storing a secret has no such limit: that happens because a person asked for it, and they are there.

**The key the databases are written under is still listened for once those twenty seconds pass.** The window comes up saying the key could not be had, and the read goes on: a person who answers the dialog after that has the databases open the moment they do, and the window reads everything again, with nothing to quit and start again.

Windows and Linux do not behave this way. Credential Manager grants any process of the same user access to its own entries without asking; Secret Service asks once to unlock the collection, per session rather than per application.

## Where secrets go, and what happens when there is nowhere

macOS and Windows always have a store: Keychain and Credential Manager. A Linux desktop may have no Secret Service at all—a minimal window manager, a server session, a container—and then there is nowhere to put a mailbox password.

| Platform | Where secrets go | When the store is absent | Status |
| --- | --- | --- | --- |
| macOS | Keychain, through the older API that records the creating application | cannot happen | **verified** |
| Windows | Credential Manager, through `keyring` | cannot happen | reasoned |
| Linux | Secret Service, through `keyring` | a master password and a file beside the databases | reasoned |

Which one a device gets is decided by the first start that writes anything, by reading an entry that was never written. A store that is there answers "no such entry"; one that is not there fails to be reached at all. Two answers count as absent—no store configured for this build, and a platform that could not answer—and everything else counts as present, **including a store that exists but is locked**. That asymmetry is deliberate: asking someone whose keyring is merely locked for a master password would put their secrets in a file while their system store sits there, which is exactly the confusion that is forbidden.

**Once something is written, what is beside the databases decides, and nothing is asked.** The key the databases are written under stays in the store it was made in. A file beside them is where that key is, and it stays their store once a keyring answers. Databases with no file beside them were written under a key a keyring holds: when that keyring does not answer, the window says to start or unlock it and offers Start fresh for one that is gone for good, and no file is made—it would hold everything but that key. No store that answers that it holds no key for databases already written is given a new one, whichever store it is: a keyring whose own database is locked answers that it holds nothing, the item can sit in a keychain that has dropped out of the list macOS searches, and a key made then is kept in front of the one the databases were written under while opening nothing. A key is made only by a start that finds no databases. Where the key may come back, the window says it could not be read: a store that would not hand it over, a Linux keyring that says it holds nothing, and a file of secrets. The macOS keychain and Credential Manager are always there, and an answer from either that it holds no key is not waited out: the window shows the databases as files that will not open and offers Start fresh beside them. Start fresh sets the databases aside and leaves the file where it is, so a device with a file keeps it and a device without one is asked again at the next start.

The file itself is Argon2id at 256 MB of memory over the master password, and one sealed block underneath a header that names that cost—sealed together with it, so a file claiming a cheaper derivation is refused rather than opened. Mode `0600`, written through a neighbor and a rename. Nothing is created until a master password is chosen, and the file is closed again at every start.

The file, the derivation, and the classification are covered by tests; the rows are reasoned because a real Secret Service that is absent, present, or locked has not been run on a Linux desktop.

## What encrypts the databases

Every system writes the same files: SQLCipher 4's format, every page encrypted with AES-256-CBC and authenticated with HMAC-SHA512 under the raw key from the store, so a file written on one opens on the others. What SQLCipher takes its ciphers from differs, and `src-tauri/Cargo.toml` decides it in one place, a table that applies to every system but macOS.

| Platform | Library | Where it comes from | Status |
| --- | --- | --- | --- |
| macOS | CommonCrypto | Part of the system, and patched with it | **verified**—`the_databases_are_encrypted_by_the_library_this_system_is_built_with` answers `commoncrypto` |
| Windows | OpenSSL 3.6 | Compiled from source into the build: Windows has no libcrypto of its own | **verified**—the same test answers `openssl` on Windows 11 for arm64 |
| Linux | OpenSSL 3.6 | Compiled from source into the build | **verified**—the same test answers `openssl` on Ubuntu 24.04 for arm64 |

`a_database_another_build_wrote_opens_in_this_one` opens, under the library the system takes, a database each library wrote, the write-ahead log included. On every system, LIBSQLITE3_SYS_USE_PKG_CONFIG links a SQLCipher of the system's in place of the one built here; on macOS, OPENSSL_DIR, or OPENSSL_LIB_DIR with OPENSSL_INCLUDE_DIR, plain or prefixed with the target, sends SQLCipher to that library, which the Mac that built it has and another may not; and on Windows and Linux, OPENSSL_NO_VENDOR links the system's OpenSSL. The machine check refuses the variables, the provider test a test build made under them, and `scripts/release/macos.sh` an application that links anything outside the system; a build kept for this machine runs here with the library it was pointed at.

## Asking where a file goes

Saving a message hands it to the system's own panel, and the three systems disagree about how one is raised.

| Platform | The panel | Backend | Status |
| --- | --- | --- | --- |
| macOS | `NSSavePanel` | AppKit, and **only from the main thread** | **verified** |
| Windows | `IFileSaveDialog` | Win32 | reasoned |
| Linux | the desktop portal's file chooser | XDG portal over D-Bus, out of process | reasoned |

**What is saved carries the mark of a download on macOS and Windows.** On macOS the file is marked `com.apple.quarantine`—`0081`, the moment, *Lyonoyl Mail*—through the file itself as it is written, which is what Gatekeeper reads before anything in it runs; on a FAT or exFAT disk the mark lives in a `._` file beside it. **Verified** on this Mac: the adapter's tests read it back, and on a FAT32 and an exFAT disk image it is in the `._` file beside the saved one. On Windows the mark is the zone of the internet, `ZoneId=3`, in the file's second stream, `Zone.Identifier`, which SmartScreen and Protected View read; a disk without second streams takes the file without it. **Reasoned**: compiled here with Windows' branches swapped in, and its test runs only on Windows. Linux has no such mark.

**Only from the main thread** is not a preference. AppKit draws a panel on the main thread alone: the dialog library hops there itself while the application runs and panics where it does not, and the other two systems are forgiving by accident rather than by design. So the panel is raised on the thread the event loop runs on, and the command that wants an answer waits on a blocking thread. Which leaves one way to hang the application—asking from the event loop's own thread, so that it waits for itself—and that thread's identity is recorded at startup, where it is known, and compared before anything is raised.

**Linux takes the portal rather than the toolkit.** The library offers a GTK backend as well, and this process already runs a GTK event loop of its own; a second one nested inside it is a class of problem worth not having. The portal is a separate process reached over D-Bus, so there is no toolkit reentrancy at all. The cost is a runtime dependency: a Linux package pulls in a portal backend, and Zenity, which is what the library falls back to when a portal is not there.

## Printing a message

A message is printed from a window of its own that is never shown. Its page is the message as the core holds it for the reader, under the lines the reader shows above it, and each system's own dialog prints it, on paper or into a PDF.

| Platform | The dialog | How it is raised | Status |
| --- | --- | --- | --- |
| macOS | the print sheet, over the main window | `NSPrintOperation` from the page's `WKWebView`, run modal for the main window | **verified**—the sheet came up over the main window with the message on its pages, and saved them as a PDF |
| Windows | the system's print dialog, over the main window | WebView2's `ShowPrintUI`, asked for the system's dialog | **verified**—the dialog came up over the main window, stayed over it when that one was pressed, and saved the message as a PDF, on Windows 11 for arm64 |
| Linux | GTK's print dialog, over the main window | WebKitGTK's `PrintOperation`, run as a dialog | **verified**—the dialog came up over the main window and saved the message as a PDF, on Ubuntu 24.04 for arm64 |

**The window goes when the printing does, where the system says when that is.** On macOS the operation is let go once the job is handed over or the sheet is cancelled, and on Linux the operation says it finished or failed, so the window closes then. WebView2 says nothing once its dialog closes, so on Windows the window stays hidden until the next message is printed or the main window closes.

**One message at a time.** A print is left to finish before the next one begins—on macOS and Linux until its pages are drawn, and on Windows until its dialog is closed—and another message is refused as busy until then, because its print would take the first one's window away. A job whose end Linux never tells holds the next one up for a minute and no longer. On Windows and Linux, the same message asked for again while its dialog is on its way or up opens nothing more, so a button pressed twice prints once.

**On Windows the dialog leaves the main window free to be pressed.** The window a message is printed from belongs to the main one there, so the dialog stays over both instead of going behind the one that was pressed. WebView2 answers a second dialog with an error of its own while the first is up, and tells nobody when the first is closed. A dialog disables the window it belongs to for as long as it is up, though, so the core asks that window until it is free again. Closing Lyonoyl Mail while the dialog is up ends the application and leaves the dialog, which is WebView2's own, on the screen until somebody closes it.

**WebView2 asks the message's scheme for something of its own when a page is printed.** Nothing held for a message has a name of that shape, so it is answered as not found, and the reader does not count it as a picture missing from the message.

**The preview on macOS is placed by the settings it is handed.** WebKit places the pages of the sheet's preview by the margins of the settings it prints with, and the pages it prints by the page's own `@page` rule, so each print is handed settings of its own carrying the page's margin. Handed the system's, the preview draws every page too high and cuts the subject off the first.

**A large picture set as a background can stand empty in the macOS preview.** A page in a window that is never shown has every picture off screen, and WebKit decodes a large picture off screen while it goes on drawing without it. A picture in the message's markup is marked to be decoded first, so the preview holds it; one a message's style sets as a background carries no such mark, and the preview can show its place empty, though the pages printed hold it.

**Ctrl+P never reaches WebView2 on Windows.** WebView2 prints the page that holds the focus when Ctrl+P reaches it, and in the main window that page is the application itself, so the window keeps the key from it everywhere and prints the message being read instead, where there is one. Ctrl+Shift+P, which WebView2 answers with the system's dialog for the same page, is kept from it as well and prints nothing.

## Logging out

Quitting, closing the window, and a restart reach the run callback in `src-tauri/src/lib.rs` on all three, and that callback is where the message being written is kept on the way out. Logging out reaches it where the system tells the application it is ending: macOS calls `applicationWillTerminate`, as it does for Cmd+Q, Windows sends `WM_ENDSESSION`, and tao ends its loop for either, which reaches the callback as `RunEvent::Exit`.

A Linux desktop tells this application nothing. tao registers its GTK application with no session manager, so nothing asks it before the session ends, and the session then takes the process down—with the display it draws on, or with a signal nothing here handles—without the callback being run. Logging out there keeps only what was last saved of the message being written, and nothing else the callback writes on the way out is written either.

| Platform | Logging out reaches the run callback | Status |
| --- | --- | --- |
| macOS | through `applicationWillTerminate` | reasoned |
| Windows | through `WM_ENDSESSION` | reasoned |
| Linux | **not at all** | reasoned |

## Showing a message, and what each engine actually does

A message body is served on its own scheme with the policy in the response header and embedded in `<iframe sandbox="">`. Every part of that is engine behavior, and the three engines are three different programs.

**Any system can answer for itself.** The engine probe—how to run it is in [the development guide](../development/guide.md#asking-a-webview-engine-what-it-does), and [the virtual machines guide](virtual-machines.md) builds the machines—writes the rows on this page—whether the frame loaded, whether the picture was fetched, whether the policy was enforced. Somebody running a distribution not listed here can run the probe and send back its row.

**How the rows below are answered.** A probe renders one message through the real scheme handler and counts what the frame asks for, with one picture pointed at a socket in this process that the policy must forbid—so "the policy is enforced" stops being a thing to believe and becomes a number.

The message it renders carries three pictures—one that came with it, a drawing, which is the kind an engine may treat differently, and one pointing at the socket—a stylesheet of its own that reaches for the same socket four ways, and a link. The sanitizer lets none of these reaches through, and the probe hands the engine the message without it: what is asked is whether the policy holds them back by itself.

**Four of the five reaches are exercised and one is not.** Weakened, all three engines fetch the `@import`, the `@font-face`, the background, and the picture; in place, none of them fetches any. The cursor cannot be made to fetch without a pointer over the element, so it is carried and not counted. The font is *applied* rather than only declared—declared and unused it is never fetched, and a fixture that does not create the condition it checks comes back quiet whatever the policy says.

**Nothing here clicks the link, and nothing can.** A document under `sandbox` has the sandboxed automatic features flag set, so it cannot even refresh itself to one—measured rather than assumed. The link is carried for the other half of that question: whether an engine ever leaves a message frame *without* being asked to. None does. Whether a link a person clicks is refused before it navigates is answered by a person. **Linux has not been asked that question.** On Windows the answer is no, since the frame's navigation is not handed to the handler at all. All three engines answered the rest: the document loaded, the picture that came with the message was fetched, nothing reached the socket.

| What | macOS (WKWebView) | Windows (WebView2) | Linux (WebKitGTK) |
| --- | --- | --- | --- |
| A frame on a custom scheme loads at all | **verified** | **verified** | **verified** |
| The response-header policy applies to it | **verified**—the message's own styles apply and nothing else loads | **verified**—weakened, the picture left; in place, nothing did | **verified**—weakened, the picture left; in place, nothing did |
| A picture served from the same scheme is shown | **verified**—in the frame the reader sees, `<iframe sandbox="">`, whose origin is opaque | **verified**—the same, with the policy naming the scheme in both of its spellings | **verified**—same frame, same opaque origin |
| A link inside the frame is refused before it navigates | **verified by a person**—the message stays on screen and the window is asked; no probe can click | **no**—the frame's navigation is not handed to the handler at all, and that is a property of the dependency rather than an untested question | **not asked**—nobody has clicked one here |
| Nothing leaves the frame unasked | **verified**—the message carries a link and the engine never went to it | **verified**—the same | **verified**—the same |
| A stylesheet the message wrote cannot reach the network | **verified**—`@import`, `@font-face`, and a background at a live socket, all three refused; the cursor is carried and not counted | **verified**—the same three, the same way | **verified**—the same three, the same way |
| How long the page around a costly message waits while it is laid out | **verified**—23 ms for a message of as many elements as one may have, and 1,036 ms for the costliest text one may show | **not measured**—the loop of the process waited 36 ms for as many elements as a message may have, and the page was not asked | **not measured**—the loop of the process waited 21 ms for the same, and the page was not asked |

**The probe opens the message inside the frame the reader gets.** The reader shows it inside `<iframe sandbox="">`, and an empty `sandbox` gives the document a **unique opaque origin**, in which `img-src 'self'` matches no URL at all—measured on WKWebView both ways: at the top of a window the picture is fetched, inside the frame it is not. So the policy names the scheme it serves on instead of leaning on `'self'`, which grants a message nothing, since `lyomsg` is not a scheme the sanitizer passes. All three engines are measured in that frame.

**A custom scheme has two spellings and a policy has to carry both.** It is `lyomsg://` on macOS and Linux and `http://lyomsg.localhost` on Windows, so `img-src lyomsg:` alone is a policy that names nothing on Windows—measured on WebView2, where the frame loaded and every picture in it was refused. The address is built in Rust, so the difference lives in one place; `tauri.conf.json` writes `frame-src` both ways, and the message's own policy does the same. A test holds both, because dropping either is invisible on whichever machine the change is typed on.

**Chromium hands a parent's policy down into a frame on a custom scheme.** With a permissive page around it, a message whose own policy names the wrong spelling still showed its pictures—the inherited one allowed them. That is why the probe's own wrapper is written with the policy the application window carries rather than a convenient one: a wrapper that permits more than the window does buys a measurement that the product would not get.

**Weakening the policy to `img-src *` proves nothing here**: a run that used it would come back quiet for the wrong reason: `*` does not cover a scheme that is not one of the network ones, so it forbids the picture this build serves rather than permitting everything. The weakening that isolates the network question is `img-src * lyomsg:`—measured on WebKitGTK, that one sends the engine to the socket and the run comes back a `2`, while `*` alone sends it nowhere and fetches nothing.

Verified means one of two things: someone opened a real message in the running application and looked—a newsletter with nested tables, inline styles, three remote pictures, and three links, and a message carrying a picture inside itself, which was done on macOS—or the probe was run and reported a number, which was done on all three.

The probe also hands the page the frame stands in a small piece of work every fifty milliseconds and records how long the longest one waited. That is the row about a costly message, and it is measured rather than watched. It asks the page and not the loop of the process: WKWebView lays the frame out on the thread the page answers on, and the loop goes on turning meanwhile. The instrument is not blind—a deliberate three-second block of the page comes back as 2,979 ms.

Every row above that says **verified** was answered by the probe opening the message in the frame the reader gets, and on each system the same run was made to fail first: with `img-src * lyomsg: …`, `font-src *`, and `style-src *`, all three engines fetched `imported.css`, `a-font.woff2`, `a-background.png`, and the picture pointing at the socket, and each run came back a `2`. A quiet answer counts because of that.

**Measured**: macOS 15 on Apple Silicon; Windows 11 Home 26200 on arm64 with WebView2 151.0.4129.107; Ubuntu 24.04.4 LTS on arm64 with WebKitGTK 2.52.3 in a Wayland session. The engines are the same on x86-64, and the display server is not the subject of any row here. [The virtual machines guide](virtual-machines.md) is how the two guests were built.

### The three engines do not fetch the same number of times

| | Requests the scheme received, the document's and the pictures' together | Requests for a picture inside the message |
| --- | --- | --- |
| WKWebView | 3 | 1 per picture |
| WebKitGTK | 2 | 1 |
| WebView2 | 3 | 2 |

A picture's name answers every request until its body is closed, since a webview decides for itself how often it fetches one, and WebView2 asks twice. **A document's name answers the same way.** A second request answered with nothing would be an empty document replacing the one already rendering and canceling the pictures it had begun to load—a message that appears blank, or with its pictures missing, for reasons nothing on screen explains. Closing its body ends a name: the reader leaving the message, or a redraw replacing it.

### The number an application exits with does not reach the shell on Linux

`AppHandle::exit(code)` carries the code on macOS and does not on Linux: the probe reported that the policy had been ignored and the shell still saw a `0`. Anything whose answer is an exit code has to end the process itself—the probe calls `std::process::exit` after its report is written and flushed. With that, the number arrives on all three: measured `2` for a policy that was not enforced on macOS, Windows, and Linux alike.

### A 204 does not cancel a navigation on a custom scheme

WKWebView does not treat `204 No Content` as "nothing to show, stay where you are" for a scheme the application serves: it commits the navigation and replaces the document, and the message is gone. What works is refusing the navigation before it happens, in the handler Tauri gives the window, which is also what "navigation is intercepted in Rust" means. The other two engines are untested here. Where the handler is shown a frame's navigation, the mechanism does not rest on what a status code means to an engine; WebView2 never shows it one, so on Windows it does (next section).

### The link gate does not cover the message frame on Windows

Refusing the navigation is what keeps the message on screen when a link is followed, and the handler that refuses it is given the window at creation. WebView2 does not hand a *frame's* navigation to that handler—it has `FrameNavigationStarting` for that, and the layer this application is built on does not expose it. A link the sanitizer rewrote reaches the scheme handler as a request instead, and that handler answers it: the window is told about the link and asks, exactly as elsewhere, and nothing is served back. Whether WebView2 then keeps the message on screen is not measured.

A link that got past the sanitizer is the case the gate exists for, and on Windows nothing in this application refuses it. Nobody is asked about such a link on any system: the window asks only about a link the sanitizer rewrote. Whether the window's own `frame-src`, which names only the message scheme, stops the frame before it leaves is not measured.

## Where the tests that ask a real server run

Wherever Docker will hold a Linux container, the Mac included. Measured on the two guests as well:

| Machine | Docker | What happens |
| --- | --- | --- |
| macOS, Apple Silicon | Docker Desktop | both containers start; reading answers on 1143 and sending on 1587 |
| Windows 11 guest | Windows containers | Alpine's image → no matching manifest for `windows/amd64` |
| Linux guest | yes | reading answers on 1143; the sending container on 1587, and the reading image as it stands, have not been run there |

Where nothing answers, the tests that ask a real server skip themselves, and the preflight refuses to run without one.

## Other differences

- **Keyboard**: every shortcut but one answers to Command or Control on all three, read in one place, `src/shared/ui/keys.ts`, so no screen chooses for itself; `src/shared/platform.ts` writes each shortcut the way its system does. The one that differs is Archive: Control and Command with A on macOS, as in Apple's Mail, and Control and Shift with A on Windows and Linux.
- **Selecting several messages**: a row is added to the selection by a click with Command on macOS and with Control on Windows and Linux, since on macOS Control with a click opens the row's menu; the place in the list moves without reading by Option and an arrow on macOS and by Alt and an arrow elsewhere, read in `src/shared/ui/keys.ts` and `src/features/message-list/choosing/usePicked.ts`. Only macOS has a menu bar, so its Message menu, and Select All in its Edit menu selecting every message, are macOS's alone; on Windows and Linux the window's own keys and the row's menu do what those items do.
- **About Lyonoyl Mail**: in the application menu on macOS, as every application there has it, and under Updates in the settings on all three, which is the one way to it on Windows and Linux, where there is no menu bar.
- **Native dialogs**: the file picker is the system's own, asked for in Rust, and a path never comes from the window. Seen on macOS; on the two guests the portal is a dependency of the package rather than something this application arranges.
- **Notifications**: a built `.app` on macOS hands its notices to the system's notification center itself, and asks it for permission the first time it has something to say, which the system then asks the person; a notice raised while that question is open waits for the answer, and only the newest about mail and the newest about an update are shown. A notice that shows something of the message carries up to two buttons, Move to trash and Move to junk, and a notice saying a newer version is out carries one, Install, which brings the window forward and starts the install the sidebar's strip starts; each does nothing until the Mac is unlocked, and a notice with buttons is taken away when the application quits, since nothing else can answer them. The library asks the system to open no window when a button is pressed, so Install brings the window forward itself. A build `npm run app` runs, a copy the center will not take, and Windows and Linux show their notices through the notification plugin instead, as text with no buttons, so there a notice says a newer version is out and the strip does the rest; there nothing in the application asks for permission, and each system decides whether to ask. None of the asking has been watched here, and the buttons are reasoned from the code and the library's own, not pressed. A built `.app` carries `CFBundleIdentifier` and `icon.icns`, and macOS attributes its notices to it; a build `npm run app` runs is posted as Terminal, which the notification plugin names for every development build. The application at its first start, which `npm run app:clean` runs, shows none: its first notice would leave it a line in the system's notification settings that outlasts it.
- **What a certificate can make this application fetch**: everything it fetches other than mail—a picture, server discovery, the update check—is checked on macOS against the chain the host sent, with the system told to fetch nothing. Left to itself the system fetches an intermediate the host left out from the address the certificate names, which whoever answered chose. Told to fetch nothing, macOS refuses such a chain unless this Mac already keeps the missing certificate, while mail keeps the system's own check and has it fetched. Measured by a test serving a certificate that names an address on this machine for its issuer: nothing reaches that address, and with the system's own check in its place the system asks it. Linux checks a chain against the system's store and fetches nothing, for mail or anything else. Windows keeps the system's own check for everything, and it can fetch the issuer a certificate names and ask where its revocation is kept, so a host a message names can still have a request sent to an address the address policy never sees. Reasoned from the verifier's code, not run.
- **Dropping files on a message**: macOS and Windows hand dropped files to the page, which passes the name and the bytes of each to the core. WebKitGTK keeps files from the page: it says only that addresses are dragged, with no text beside them, and left to itself writes the whole path of each file into the field it was dropped on. So on Linux the core hears the drop from GTK, beside the engine, and the page asks it which files those were, by name and token. On macOS a file another program only promised, as Photos and Mail do, reaches the page as well, from a copy the engine makes, which the core takes away. Tried in the built application on macOS and, on Ubuntu 24.04 on arm64 with WebKitGTK 2.52.6, in a container on X11 and in a Wayland session of sway, with files, folders, aliases, shortcuts, links, files that cannot be read, and files too heavy to send, and on macOS with promised files as well, written by a test in place of the program that promises them. Windows was not run: there it is reasoned from what the engine does with a dropped file.
- **Copying a link's address**: Copy link, in the panel asking whether to open a link, writes the address with the web view's own clipboard, `navigator.clipboard.writeText`, while the press is handled. It was measured on each engine with the window's own code, served as the application serves it, and in each the panel said the link was copied and another program read the whole address off the system's clipboard: in the WebKit of macOS 26.1 and in WebKitGTK 2.52.3 on Ubuntu 24.04 on arm64, in a Wayland session and on X11, from a scheme of its own at `localhost`, like the application's `tauri://localhost`, marked secure on Linux as Tauri marks it, pressed by a script the engine runs as a person's action; and in Microsoft Edge 159 on Windows 11 on arm64, the engine of WebView2 159, at `http://tauri.localhost`, pressed with a mouse event. The application itself was not pressed on any of the three.
