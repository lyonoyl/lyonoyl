# Privacy and security

Mail is the one thing on your computer that strangers send files to every day, without asking. This is every way Lyonoyl Mail keeps yours private and safe, by kind.

How Lyonoyl Mail is built to do this, and what it does not cover, is in [the threat model](threat-model.md). Every defense in the code, beside the test or the file that holds it, is in [the defenses](defenses.md).

## Lyonoyl Mail encrypts your mail

- Every page of every database is encrypted, so a stolen disk cannot reveal your mail.
- Message bodies are sealed again inside that, under a key of their own.
- A database opens only under the key it was written with.
- Your mail's folder and its databases are readable by you alone, from the first run.
- What the database sorts stays in memory, and what it frees is written over.
- Lyonoyl Mail never makes a new key over mail it has already encrypted.
- A message you send leaves nothing of itself behind once its copy is in your sent mail.
- Removing an account takes its mail, its password, its drafts, and anything waiting to be sent off this device, and leaves the mail on the server.

## Your passwords stay locked away

- Your passwords and the key to your mail stay locked away, never in your mail's files.
- No password, token, or key is ever written into the log or an error message.
- No library inside Lyonoyl Mail can be made to log what it sends: that ability is left out of the build.
- The log records what the application did, never an address, a subject, or a word of a message.
- A password travels unencrypted only to a server on your own computer, never across a network.
- A secret moved in the keychain is written in its new place before the old one is removed.

## No message runs code

- Lyonoyl Mail cleans every message in its Rust core before you see it, and the window never reads a message's own markup.
- Every message is shown in a frame that runs nothing and reaches nothing, in the reader and under a message you forward alike.
- That frame allows no script, no connection, and no other frame, and shows no picture but the message's own.
- A message reaches its frame by one path inside Lyonoyl Mail, and is never handed to the window as text.
- Each message you open is served under a random name of its own, which answers only while it is open.
- A message prints from the same cleaned copy you see on screen, and nothing in it can run.
- When you print a message, nothing in it can hide or change the sender, the subject, or the date printed above it.
- The window's own rules are on in every build, and let no frame or picture from the web in.
- No script can be placed into every frame at once: Lyonoyl Mail refuses that ability under every name it goes by.
- The window holds exactly the permissions it uses, and none by default.

## No link can pretend

- Before a link opens, you see the real address behind it, until you choose otherwise in the settings.
- When the words of a link give one site's address and it leads to another, Lyonoyl Mail tells you both and asks, whatever you chose.
- The address you are shown is read by the same code that opens it, so what you allow is what opens.
- When a site's name is spelled with letters that look like others, you also see how the link itself writes it.
- A link whose address cannot be read is never offered.
- An address is shown without the characters that turn text around, so one built with them cannot pass for somebody else's.
- A link in a message's text is drawn left to right and set apart, so turned-around text cannot show one address over the one that opens.
- An email address written in a message opens only a new message to that address, carrying nothing else.
- The project's own pages are opened by name, so nothing in the window can send your browser elsewhere through them.

## Trackers wait for your yes

- Pictures from the web load only when you ask, message by message, until you choose otherwise in the settings.
- Even then the message reaches no server itself: Lyonoyl Mail fetches each picture and hands it to the frame.
- The invisible pictures Lyonoyl Mail finds in a message are never loaded, whatever you choose, and it tells you how many it blocked.
- A picture is fetched with no cookies and no referrer, naming the product alone.
- No address outside the public internet is asked for a picture, every redirect on the way is checked again, and none may drop encryption.
- Before a link opens, Lyonoyl Mail removes the tracking tags it knows from its address, and says how many when it asks you about the link.
- Lyonoyl Mail never sends a read receipt.
- It fetches no sender's picture and no site's icon, and loads nothing ahead of time.
- A setting this version cannot read counts as asking first, so a mistake always lands on the careful side.

## Attachments never open themselves

- Lyonoyl Mail saves a file a message carries and never runs it.
- A file opens only when its own bytes show it is a PDF or a picture, never by its name or the type its sender gave it.
- Those bytes are read as the message is shown, and again as the file opens.
- A file's row shows its real name and size, not the type its sender declared.
- A file is saved only where you choose, through your system's own dialog.
- On macOS and Windows a saved file carries the mark of a download, so the system warns before it runs.
- A file opens from a read-only copy in a folder of its own, and every copy is cleared away at the next start.
- A saved file's name loses every character that turns text around, so a program cannot pass for a picture by its name.
- A saved file never starts with a dot that would hide it, and never takes a name Windows keeps for a device.
- A message carried inside another is saved as a file and never opened, whatever it is called.
- Nothing in Lyonoyl Mail unpacks an archive a message carries.
- A file is never written through a link somebody left under the name you chose.

## Your computer stays unnamed

- Mail you send never names your computer or its system.
- Lyonoyl Mail greets a mail server without naming your computer, whose name the server would write into every message you send.
- A message's id is made from the sender's domain, never your computer's name.
- The markers that divide a message into parts say nothing about anybody.
- Every request Lyonoyl Mail makes introduces it by the product's name alone, without your system, processor, or version.

## Nothing phones home

- Lyonoyl Mail sends no telemetry and no analytics.
- It looks for an update only after you say yes, at most once a day, and the request carries no version.
- The servers of a new account are looked up only when you press Continue, never while you type.
- Before asking anybody, Lyonoyl Mail answers from the accounts already on this device and a list of mail domains it carries.
- Only then does it ask the domain itself, over encryption, which learns that somebody is setting up mail there and never the address.
- On macOS, checking a server's certificate fetches nothing the certificate names.

## Signing in through the browser

- A Gmail account signs in on Google's own page, so Lyonoyl Mail never sees its password.
- The only access Lyonoyl Mail asks for is to your mail, and the account is added only when you granted it.
- Every sign-in makes a proof of its own, and the browser's answer is taken only for that sign-in.
- The browser comes back to your computer alone, and no other request can hold up the sign-in.
- The token a sign-in leaves is kept only where your passwords are, and the short-lived one it buys only in memory.
- A token goes only where it is meant to, over encryption, and never on to wherever an answer points.
- A sign-in is kept only once your mailbox opens with it, and an account signs in again only as itself.
- Removing such an account takes its token off this device first, then asks Google to take back the access you gave.
- Gmail is read and sent over encryption from the first byte.

## Your mail is not lost

- Mail is removed from this device only on the server's exact word, and an answer cut short removes nothing.
- Deleting many messages at once in a large folder is put to you first.
- A folder the server renumbered is read again rather than emptied.
- Every message keeps an id of its own, never the number a server gave it.
- What arrives is saved in one step with how far the folder was read, so an interruption leaves nothing half done.
- Your drafts, the outbox, and your settings are written all the way to the disk with every change.
- A message is in the outbox, on disk, before Send finishes.
- A message a server accepted is never handed over again.
- A message the outbox gives back returns to your drafts whole, with its files.
- What you are writing is kept as a draft when Lyonoyl Mail closes.
- A connection opened to read your mail cannot change it, whatever it is told.
- A folder is made, renamed, or deleted only when you ask, over a connection that changes nothing else.
- The inbox, and every folder the server sets aside for a purpose, is never renamed or deleted.
- A folder is deleted from its server only once you type its name, under the sentence saying its messages go with it.
- A folder with another inside it is deleted on no server, so nothing inside goes with it.
- A folder this device has read is never renamed or deleted in place of another made under its name elsewhere.
- A folder you rename takes the folders inside it along, each with its messages.
- A folder leaves this device only when the server's whole list leaves it out, and its messages stay until every other folder is read.
- A move or a delete reaches only the folders of the message's own account.
- A notification's buttons act only on the message it shows, and do nothing while your Mac is locked.
- The trash button in a notification never deletes for good.
- A database a newer version wrote is left exactly as it was, never set aside.

## Writing and sending

- Nothing you type into a message, its subject, or its addresses can become a header of its own.
- What you type goes out as you typed it, every character as itself, with a link only where the composer shows one.
- A message goes only from an account on this device, and only from an address that account owns.
- A message goes out under its mailbox's sender name, never under the display name that only you see.
- A message's size and its number of recipients are checked before anything is saved.
- An alias or a shortcut dropped on a message is not attached: it would tell whoever receives it where the original is kept on your computer, and your user name there.
- Lyonoyl Mail suggests only people an account has written to, from that account's own mail, at most six at a time.
- A suggested name never carries characters that turn text around, and an address that could be misread is never suggested.
- An email link fills in a new message and sends nothing until you press Send.
- From an email link Lyonoyl Mail reads only the addresses, the subject, and the text, and passes over a file to attach.
- An email link's subject stays on one line, and an address carrying a line break is left out.
- An address at a domain written in another script reaches the composer spelled in plain letters, so a look-alike shows what it is.

## No message can bring it down

- A message over 32 MiB is refused before it is read.
- A message of more than 8,000 elements is shown as text.
- A message too complex to display is shown as text.
- A message that trips the reader costs only itself, and the rest of your mail keeps arriving.
- A message that will not show can still be read as text or as its source, and saved as a file.
- A header naming a crowd shows its first hundred addresses and a number.
- Text built to slow down the search for links and addresses costs no more than its length.
- An answer from a mail server is bounded in what it makes Lyonoyl Mail hold.
- A server that trickles, never greets, or keeps talking instead of answering is given up on.

## Only a sealed update installs

- Lyonoyl Mail installs an update only when you press Install, and only when the download carries the project's signature.
- On macOS, the Install button in a notification does nothing while your Mac is locked.
- It trusts only an update the project sealed, and only the files that seal covers, held to their size and fingerprint.
- Only the version offered is installed, from the project's own releases.
- Only the copy that is running is replaced, found from the program itself and never from a path that came from outside.
- On macOS the new version must be signed as the one you run, over every file it holds, before it replaces it.
- An update unpacks within a ceiling, and one that needs a newer system than yours is refused.

## How it is built

- Every line of Lyonoyl Mail is public under the [Apache License 2.0](../../LICENSE).
- Its engine is written in Rust, the memory-safe language now chosen for secure software.
- Every check runs before every change, on the machine making it and again on GitHub.
- The checks on GitHub hold no secret, can only read the code, and use only GitHub's own tools, each fixed to one exact version.
- On every change, and every week, GitHub's CodeQL searches the code for security flaws, holding no secret and able only to read the code and report what it finds.
- Every week a fuzzer spends an hour handing made-up broken messages to the code that reads mail.
- Every week OpenSSF Scorecard rates how the project is kept, and it too holds no secret and can only read the code.
- Each rule is checked by what the code does rather than how it is spelled, and every check is fed something it must refuse.
- Known flaws in the code Lyonoyl Mail is built from are looked for on every run.
- A new version of a part it is built from is taken only once it has been public for seven days.
- Every container it is built or tested in starts from an image fixed to one exact version.
- Nothing in its code names a person, an account, or a machine.
