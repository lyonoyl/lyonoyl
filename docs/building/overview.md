# Building Lyonoyl Mail

Lyonoyl Mail builds on macOS, Windows, and Linux, for arm64 and x64. Each system builds its own application and installers, and a Mac builds every system's.

## What each system needs

| System | What a build needs |
| --- | --- |
| All three | [Rust](https://rustup.rs) through `rustup`, with the toolchain `rust-toolchain.toml` names, and [Node.js](https://nodejs.org) 20.19+, 22.12+, or 24+ |
| macOS | 13 Ventura or newer, with the Xcode Command Line Tools |
| Windows | 11, with Visual Studio Build Tools for C++, Perl, and LLVM on arm64 |
| Linux | WebKitGTK 2.44 or newer, with `build-essential`, `pkg-config`, `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libsoup-3.0-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, and `libssl-dev` on Ubuntu |

After cloning, run `npm install` once. Every build asks this machine for what it needs before it starts, names what is missing with how to get it, and refuses a variable that would hand the databases' encryption to another library, as [What encrypts the databases](../platforms/differences.md#what-encrypts-the-databases) says. `npm run check:machine` asks the same, and for what the preflight needs as well.

**A build signs in to Google only with the project's client compiled in**, and without it adds every account with a password. [Signing in to Google](../development/guide.md#signing-in-to-google) says where a build reads it.

**A copy updates itself only when its build compiled in the update key's public half**, which a release command reads from the identity file as [The key, once](../development/guide.md#the-key-once) says. A copy installed from a build without it never looks for updates, and `npm run app:build` never compiles it in.

## macOS

| Command | What it makes |
| --- | --- |
| `npm run app:build` | The application, unsigned, at `target/release/bundle/macos/Lyonoyl Mail.app`, which Gatekeeper refuses on every Mac but this one |
| `npm run app:release` | The disk image for this Mac's processor, signed and notarized, laid out in `publish/<version>/files/` |
| `npm run app:release:mac`, `:mac:arm64` | The disk image for arm64, Apple silicon, at `target/release/bundle/dmg/` |
| `npm run app:release:mac:x64` | The disk image for x64, Intel, under `target/x86_64-apple-darwin/` |
| `npm run app:release:mac:both` | Both, one full build after the other |

A disk image is signed with a Developer ID certificate and notarized by Apple, with the identity [the development guide](../development/guide.md#the-order) sets up. The release itself, every system's installers laid out with the version's notes, is in [Every release](../development/guide.md#every-release).

## Windows

`scripts/dev/windows-toolchain.ps1` installs what a build needs and is missing, Rust and Node.js included: run `powershell -NoProfile -ExecutionPolicy Bypass -File scripts\dev\windows-toolchain.ps1` from the root of the tree in a terminal run as administrator, then open a new terminal, since one opened before keeps the PATH it had. PowerShell refuses to run npm's own launcher, so npm is called as `npm.cmd`.

| Command | What it makes |
| --- | --- |
| `npm.cmd run app:build` | The application, unsigned, at `target/release/lyonoyl.exe` |
| `npm.cmd run app:release` | The `-setup.exe` installer for this machine's processor, unsigned |
| `npm.cmd run app:release:windows:arm64`, `:windows:x64` | The installer for that processor: Windows on arm64 makes both, and Windows on x64 the one for x64 |
| `npm.cmd run app:release:tests` | The installer, with the Rust tests run here first |

## Linux

| Command | What it makes |
| --- | --- |
| `npm run app:build` | The application, unsigned, at `target/release/lyonoyl` |
| `npm run app:release` | The `.AppImage` and the `.deb` for this machine's processor, unsigned |
| `npm run app:release:tests` | The same, with the Rust tests run here first |

Linux builds for its own processor alone, since a build links against the system's libraries for the processor it is for.

## Every system, from a Mac

| Command | What it makes |
| --- | --- |
| `npm run app:release:all` | Every installer, for arm64 and x64: macOS on the Mac, Windows in its guest, and Linux in a container |
| `npm run app:release:all:notes` | The release: every installer, made once, then laid out with the version's notes and sealed, as [Every release](../development/guide.md#every-release) says |
| `npm run app:release:windows:arm64`, `:windows:x64`, `:linux:arm64`, `:linux:x64` | One system's installers for one processor, made the same way |

Windows needs the guest [the virtual machines guide](../platforms/virtual-machines.md) builds, Linux needs Docker, every build needs the Google client in the identity file, and macOS the signing identity as well. [Every system's installers, from a Mac](../development/guide.md#every-systems-installers-from-a-mac) says how it works and how long each build takes.

## Where the installers go

`npm run app:release`, `npm run app:release:all`, and the commands for Windows and Linux lay the installers out in `publish/<version>/files/` at the root of the tree, which git leaves out: each named `lyonoyl-mail-<system>-<processor>`, and beside Windows's the program it installs, gzipped, which a copy on Windows takes to update itself, beside `SHA256SUMS` over every file there, with each build's log in `publish/<version>/logs/`. Before a file is laid out, the build asks the file itself for its version and its processor, and the program inside for the directory it was built in, which it must not carry.
