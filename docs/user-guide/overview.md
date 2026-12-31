# Using Lyonoyl Mail

This guide takes you from installing Lyonoyl Mail to reading and writing mail, and says what is left to you to keep your mail safe. How each protection works is in [the threat model](../security/threat-model.md).

## Install it

**On macOS 13 Ventura or later**, download the disk image from [the latest release](https://github.com/lyonoyl/lyonoyl/releases/latest): the file ending in `macos-arm64.dmg` for a Mac with Apple silicon, or the one ending in `macos-x64.dmg` for a Mac with an Intel processor. Open it, drag Lyonoyl Mail onto Applications as its window shows, and start it from there. The release is signed and notarized.

**On Windows 11**, download the installer from the same release: the file ending in `windows-x64-setup.exe` for most PCs, or the one ending in `windows-arm64-setup.exe` for a PC with an Arm processor. Open it and follow its steps: it installs Lyonoyl Mail for you alone, and asks for no administrator's password. The installer is not signed, so your browser may ask whether to keep it, and Windows may stop it with *Windows protected your PC*: keep it, then press *More info* and *Run anyway*.

**On Linux**, download from the same release the `.deb` on Ubuntu and the distributions that install `.deb` packages, or the `.AppImage` on any other: `linux-x64` in its name for most PCs, or `linux-arm64` for one with an Arm processor. Open the `.deb` with your system's software installer, or, in the folder it was saved to, run `sudo apt install ./lyonoyl-mail-linux-x64.deb`, with `arm64` in place of `x64` for that file. The `.AppImage` is the application itself: allow it to run as a program in its properties, or with `chmod +x`, and open it. It mounts itself through FUSE, which a desktop usually has; where it says no `fusermount` was found, install the `fuse3` package. [The platform differences](../platforms/differences.md#what-is-supported) say which versions Lyonoyl Mail runs on and what another distribution needs, and [the build guide](../building/overview.md) how to build it yourself.

## The first start

On a Linux desktop with no keyring, Lyonoyl Mail asks you to choose a master password. It locks the file that holds your mailbox passwords and the key your mail is encrypted under, so no mailbox can be added or read until you choose one. It takes at least 12 characters, and nothing can recover it: without it, nothing Lyonoyl Mail keeps on this device opens again. Every later start asks for it once to unlock your mail. On macOS, on Windows, and on a Linux desktop with a keyring, the system's own store holds these instead—Keychain, Credential Manager, or the keyring—and no master password is needed.

A short welcome then shows how Lyonoyl Mail protects you and asks for a few choices, among them whether to check for updates, light or dark and the colors for it, and, where your system lets it change, which icon Lyonoyl Mail shows. The colors and the icon change the moment you choose them. The update check stays off unless you tick it. Every choice can be changed later in the settings.

## Connect a mailbox

Lyonoyl Mail reads mail over IMAP and sends it over SMTP, so it works with any provider that offers them, and a Gmail or Google Workspace mailbox can also sign in on Google's own page.

Press **Connect an email account** on the first screen. For another mailbox, press the + beside **Settings** at the bottom of the sidebar, or above it when the sidebar is collapsed, then **Add account**. The first question is where your mail is: choose **Google** or **Other mail server**, then press **Continue**. **Group**, on the same screen, puts the mailbox in a group you made.

### With Google

Google's page opens in your browser. Sign in there and allow Lyonoyl Mail access to your mail: the mailbox is added once you have allowed it, and Lyonoyl Mail never sees your Google password. **Cancel**, beside **Continue**, stops waiting for the browser. The mailbox's **Sender name** is the name Gmail sends your mail under, or empty when Gmail has none, and its **Display name** is empty, so the sidebar shows its address; change either on the mailbox's screen in the settings and press **Save**. Its address is your Google account's, and stays as it is.

Changing your Google password signs the mailbox out, and so does taking Lyonoyl Mail's access back in your Google Account. Lyonoyl Mail then asks you to sign in again: press **Sign in again** and sign in on Google's page with the same Google account.

The release signs in to Google. A copy built from source does so only when it is built with the project's Google client, as [the development guide](../development/guide.md#signing-in-to-google) says; without it, adding a mailbox starts at the form below, with **Group** on it.

### With another mail server

1. Type your **Email address** and **Password**. **Sender name** is optional: Lyonoyl Mail puts it next to your address on every message you send from this mailbox.
2. Press **Continue**. Lyonoyl Mail looks up the server settings: it knows those of common providers, and for any other address it asks the domain in the address, at the two places a domain may publish them, and nobody else. When it finds them, it connects and adds the mailbox.
3. When it cannot find them, it shows **Connection details**. Fill in **Incoming mail (IMAP)** and **Outgoing mail (SMTP)** from your provider's help pages, then press **Check connection** and **Add account**. **Same servers as** copies the servers of a mailbox you already added, and a blank sending server adds the mailbox for reading only.

**Gmail, iCloud, Yahoo, and Fastmail take an app password here**, made in your account's security settings with the provider, rather than the password you sign in with. Lyonoyl Mail says so under the address when it knows your provider needs one.

For encryption, choose **TLS** or **STARTTLS**: **None** is accepted only for a server on this device. Your password goes straight to the store described above and is never written to Lyonoyl Mail's database or to its log. A mailbox signed in with Google keeps what Google gave it in the same store, in place of a password.

## Read mail

The sidebar lists your mailboxes and their folders, with **All inboxes** and your groups. **Get new mail** asks every server at once. Your mail is kept on this device, so what has arrived can be read offline.

When a mailbox stops updating, a line at the bottom of the sidebar says what is wrong. Press that line to see which mailboxes are not updating, why, and when each was last updated. Some of them have a button underneath. **Try again** asks the mailbox's server once more, and **Sign in again** or **Enter the password again** opens the mailbox's screen so you can sign in on Google's page or enter the password. When the sidebar is collapsed, a warning icon above the + replaces that line; press the icon to expand the sidebar.

Select a message in the list to read it. The reader offers **Reply**, **Reply to everybody**, **Forward**, **Forward as attachment**, **Archive**, **Move to…**, **Move to junk**, **Move to trash**, and **Flag**, and shows a message **As sent**, as **Text**, or as its **Source**. The arrow keys ← and → expand and collapse a conversation.

Press `n` to open the next unread message down the list, or `p` for the previous one, however far away it is. When it is inside a collapsed conversation, the conversation expands and the message opens there. On a Mac, **Next Unread Message** and **Previous Unread Message** in the **Message** menu do the same.

- **Pictures from the web wait for you.** A message that points at pictures kept elsewhere says how many were not loaded, and **Show pictures** fetches them. Fetching one tells whoever keeps it that the message was opened just then. An invisible picture shows you nothing, so the ones Lyonoyl Mail finds are never fetched, and the line above the message says how many were blocked.
- **Links ask first.** Clicking a link to a website shows **Open this link?** with the real address it leads to. When the link shows one site's address but leads to another, the question says so, and when the name of the site it leads to has letters other than a to z, the question shows how the link itself writes that name. The tracking tags Lyonoyl Mail knows, such as `utm_source`, which tell a site where you came from and often who you are, are removed from the address first, and the question says how many there were. **Copy link**, the button at the end of the address box, copies the whole address without opening it. With **Ask before opening a link** turned off under **Reading** in the settings, links open at once, and Lyonoyl Mail asks only about one that shows one site's address but leads to another, or that leads to a site whose name has letters other than a to z.
- **The sender's address is shown.** **From** shows the sender's address beside the name, so a misleading name does not stand alone.
- **With more than one mailbox, each message says which one it is in.** The reader shows the mailbox's address on the **Mailbox** line. In a list with mail from more than one mailbox—**All inboxes**, a group, or a search—each message shows that address on the last line of its row, lined up with the date above it. A **Compact** list shows it just before the date, but only when the list is wide enough. The **To** line cannot be relied on for this, since the sender writes it.
- **Email links and addresses open a new message.** Clicking an email link in a message opens a new message filled in as the link asks, and clicking an address under **From**, **To**, or **Copy to** opens one to that address—each from the mailbox the message is in, or, if that one cannot send, the first you connected that can. Nothing is sent until you press **Send**.
- **Print** opens your system's print dialog, where you can also save the message as a PDF. The page carries the subject, **From**, **To**, **Copy to**, and **Received** above the message, and its links print as text that leads nowhere.
- **Files are listed under Files**, by their real name and size, including a photograph shown between the words of a message. **Save…** puts a file where you choose through the system's dialog. **Open** is offered only for a PDF or a picture, judged by what the file is rather than what it is called, and shows a read-only copy in the application your system uses for it. A file damaged on its way to you is listed too, with a line that says so, and what is left of it can still be opened or saved.

## Find mail

Type in **Search mail**, or press `/`. Message text is searched only in mail held on this device.

The filter at the foot of the list, **Show only unread messages**, hides read mail in every folder you open and in every search, and **Show all messages** brings it back. On a Mac, **Only Unread Messages** in the **View** menu does the same. A message you open stays in the list once it is read, until you open another.

## Sort and clear mail

Select several messages with ⇧↑ and ⇧↓, with Space, or with ⌘A, and **Archive**, **Move to…**, **Move to junk**, **Not junk**, **Move to trash**, **Delete for good…**, **Mark as read**, **Mark as unread**, **Flag**, and **Unflag** act on all of them. After messages are moved, **Undo** in the notice that follows, or ⌘Z, puts them back. **Delete for good…** and **Empty the trash** ask before they act, because neither can be undone.

**Flag** puts a flag on a message you want to find again, and **Unflag** takes it off. The flag is kept on your mail server, so every device that reads the account shows it. Where a row of the list stands for a conversation, it shows the flag while any message of that conversation in the inbox is flagged, and **Unflag** in the row's menu takes the flag off all of them.

**Move to junk** moves a message to the folder your mail server marks for junk, and in that folder **Not junk** moves it to the inbox. Neither blocks or trusts a sender: where the next message from them arrives is up to your mail server. Both are unavailable where your mail server marks no folder for junk.

**Groups** keep mailboxes together in the sidebar and show their mail as one list. A mailbox is in one group at a time, and removing a group leaves its mailboxes in place.

## Folders

Right-click a folder in the sidebar for **New folder in this account…**, **Rename…**, and **Delete…**, or, with more than one mailbox, right-click a mailbox's row for **New folder…**. Lyonoyl Mail makes, renames, and deletes a folder on your mail server, so every device that reads the account sees the change, and a folder made, renamed, or deleted on another device changes here too the next time the account is checked. Renaming a folder takes the folders inside it along. The inbox and the folders your mail server marks for a purpose, such as sent mail and the trash, can be neither renamed nor deleted.

Deleting a folder asks you to type its name, and takes the messages in it for good, from the mail server and from this device: a message that is also in another folder stays there. A folder with other folders inside it can be deleted only once they are out of it: delete them, or rename them so they are no longer inside it.

To file mail in another folder of the same mailbox, drag it from the list onto that folder in the sidebar, or open **Move to…**, type the first letters of the folder's name, and press Enter. Picking up one of several messages selected in one folder carries them all, and picking up any other message carries it alone.

## Write mail

Press **Compose**, `c`, or ⌘N. Choose the mailbox in **From**, fill in **To** and **Subject**, and write in **Message**. **Add copies** opens **Copy to** and **Blind copy to**, whose addresses nobody else sees. **Attach a file** adds a file, and so does dropping files anywhere on the message. **Send** sends the message. If your message mentions an attachment and no file is attached, Lyonoyl Mail asks first: **Attach a file**, **Send anyway**, or **Cancel** to go back to the message.

When Lyonoyl Mail is your default email app, clicking an email link on a website or in another app opens a new message from the first mailbox you connected that can send, filled in as the link asks, and nothing is sent until you press **Send**. A file the link asks to attach is never attached. A few days after you connect your first mailbox, if Lyonoyl Mail is not your default email app, the sidebar asks **Make Lyonoyl Mail your default email app?** until you press **Make default** or **No thanks**. The same choice is under **Default email app** in the settings.

A signature belongs to a mailbox: set it with **Add signature…** in the composer or in the settings, and it goes below what you write in every message you start from that mailbox. Closing a message you have not sent asks whether to **Save as draft**, where it waits in Drafts, or **Discard** it.

## Keyboard shortcuts

`?` shows this list in the window. If your keyboard writes another alphabet, such as Russian or Greek, a letter in this list is the key that types it on a US keyboard.

| macOS | Windows and Linux | What it does |
| --- | --- | --- |
| `c` or `⌘N` | `c` or `Ctrl+N` | Write a message |
| `r` or `⌘R` | `r` or `Ctrl+R` | Reply to the message being read |
| `a` or `⇧⌘R` | `a` or `Ctrl+Shift+R` | Reply to everybody on the message being read |
| `f` or `⇧⌘F` | `f` or `Ctrl+Shift+F` | Forward the message being read |
| `⌘P` | `Ctrl+P` | Print the message being read |
| `/` | `/` | Search |
| `u` | `u` | Mark read or unread |
| `⇧⌘L` | `Ctrl+Shift+L` | Flag or unflag |
| `⌃⌘A` | `Ctrl+Shift+A` | Archive the message |
| `⇧⌘M` | `Ctrl+Shift+M` | Move the message to a folder you choose |
| `⇧⌘J` | `Ctrl+Shift+J` | Move the message to junk, or from junk to the inbox |
| `n` | `n` | Open the next unread message |
| `p` | `p` | Open the previous unread message |
| `↑` `↓` | `↑` `↓` | Move through the list |
| `⇧↑` `⇧↓` | `Shift+↑` `Shift+↓` | Extend the selection up or down |
| `⌥↑` `⌥↓` | `Alt+↑` `Alt+↓` | Move the outline without opening a message |
| Space | Space | Add the outlined message to the selection, or take it out |
| `⌘A` | `Ctrl+A` | Select every message in the list |
| `←` `→` | `←` `→` | Expand or collapse a conversation |
| `↩` | `Enter` | Open the message |
| `⌫` or `⌘⌫` | `Delete` or `Ctrl+Delete` | Move to the trash, or delete for good if already there |
| `⌘Z` | `Ctrl+Z` | Put back what you moved last |
| `⎋` | `Esc` | Close the open screen |
| `?` | `?` | Show this list |
| `⌘,` | `Ctrl+,` | Open the settings |

## Settings

Every choice in the settings takes effect at once and is kept.

- **Default email app**: which app starts a new message when you click an email link on a website or in another app, and **Make Lyonoyl Mail the default**. On Windows the button opens Windows Settings, where you choose Lyonoyl Mail for email.
- **Groups**: make, rename, and remove the groups that hold mailboxes together in the sidebar.
- **Mailboxes**: each mailbox's **Display name**, which only you see and which the sidebar shows in place of its address, its **Sender name**, connection, signature, and group, and **Remove this account**, which takes its mail, its password, its drafts, and anything waiting to be sent off this device and leaves the mail on the server. For a mailbox signed in with Google, it also asks Google to take back the access you gave Lyonoyl Mail, which then signs that mailbox out of Lyonoyl Mail on every device. A change to the names alone is saved without the password.
- **Notifications**: whether you are notified of new mail and newer versions, and whether a notification about a new message shows who it is from, what it is about, and how it begins.
- **Storage**: how much space the mail on this device takes up, mailbox by mailbox. Lyonoyl Mail clears nothing by itself. **Show the log folder** and **Write a report** are here too.
- **Appearance**: light, dark, or following the system, the colors for each, and, where your system lets it change, the app icon.
- **Reading**: how tightly mail is listed, whether pictures from the web wait for **Show pictures** or load as you read, and whether Lyonoyl Mail asks before it opens a link.
- **Language**: the language of the application itself. Mail is shown in the language it was written in.
- **Updates**: the update check, the version you run, and **About Lyonoyl Mail**.
- **Licenses**: the parts of Lyonoyl Mail that other people made, and the license for each.

## Updates

With **Check for updates automatically** on, Lyonoyl Mail asks the project's site once a day whether a newer version is out and offers it with its size. It installs one only when you press **Install**, and only when the download carries the project's signature. When it finds a newer version while you are working in another app, it also shows a notification, once per version, unless **Notifications** is set to **Never**. On macOS that notification has its own **Install** button, which brings Lyonoyl Mail to the front and works just like the one in the sidebar; a locked Mac asks you to unlock it first. A copy installed from the `.deb` hands the new version to your system's installer, which asks for your password first; dismissed, the version stays on offer. **Restart now** then starts the new version, and its notes say what changed. [The privacy policy](https://lyonoyl.com/legal/privacy/privacy_policy) says what the check sends. A copy built from source is brought up to date by building it again from the latest source.

**About Lyonoyl Mail**, in the Lyonoyl Mail menu on macOS and under **Updates** in the settings, shows the version you run and the license it comes under, and opens the project's pages in your browser: the release notes, the source code, ways to donate, the licenses, the terms of service, and the privacy policy. On a copy a release installed, it also has **Check for updates**, which asks the project's site at once, whether or not the daily check is on, and offers a newer version it finds in the sidebar.

## Keep your mail safe

What Lyonoyl Mail does on its own is in [What it protects you from](../../README.md#what-it-protects-you-from). What is left to you:

- **Keep encryption on.** Choose TLS or STARTTLS for both servers.
- **Sign in with Google for a Gmail address, and use an app password where another provider offers one**, so either can be taken back without changing the password you sign in with.
- **Read the address before you open a link**, and press **Cancel** when it is not the site you expected.
- **Look at the sender's address, not the name alone**, before you answer or open a file: anybody can send mail under any name.
- **Leave pictures on Ask me**, so a sender does not learn when you opened a message.
- **Save a file you did not expect, and leave it closed.** On macOS and Windows a saved file carries the mark of a download, so the system warns before it runs.
- **Keep the master password somewhere safe.** Nothing recovers it, and the account settings, drafts, and unsent messages it locks exist nowhere else.
- **Keep the update check on**, or download each new release yourself, so fixes reach you.
- **Choose what a notification shows** if others can see your screen, which your system may light even while it is locked.
- **Lock your computer when you leave it.** Anything running as you can read what Lyonoyl Mail holds, and nothing in it defends against a compromised system.

The limits of each protection are in [What is not covered](../security/threat-model.md#what-is-not-covered), and what holds differently on Windows and Linux is in [the platform differences](../platforms/differences.md).

## Where your data is

Your mail, your accounts, and your settings are kept in a folder [the platform differences](../platforms/differences.md#where-data-is-kept) name for each system, and every page of every database is encrypted. The log records what the application did and never an address, a subject, or a word of a message: **Show the log folder** in the settings opens it.

## Get help

A question or a problem goes to [the issue forms](../../.github/SUPPORT.md), and the log sent with a report helps find the cause. A security flaw is reported privately, as [the security policy](../../.github/SECURITY.md) says.
