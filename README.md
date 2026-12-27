<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="128" alt="Lyonoyl Mail icon for an open-source desktop email client built with Rust">

# Lyonoyl Mail

**The email client that respects your privacy**

[![Rust](https://img.shields.io/badge/Rust-CE422B?logo=rust&logoColor=white)](https://www.rust-lang.org/)
![macOS](https://img.shields.io/badge/macOS-000000?logo=apple&logoColor=white)
![Windows](https://img.shields.io/badge/Windows-0078D4?logo=windows&logoColor=white)
![Linux](https://img.shields.io/badge/Linux-FCC624?logo=linux&logoColor=black)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-blue)](LICENSE)
[![OpenSSF Best Practices](https://www.bestpractices.dev/projects/17446/badge)](https://www.bestpractices.dev/projects/17446)
[![CI](https://github.com/lyonoyl/lyonoyl/actions/workflows/ci.yml/badge.svg)](https://github.com/lyonoyl/lyonoyl/actions/workflows/ci.yml)

</div>

An open-source desktop email client built with Rust, designed for privacy, performance, and simplicity.

![Lyonoyl Mail in a dark theme](docs/screenshots/dark.png)

![Lyonoyl Mail in a light theme](docs/screenshots/light.png)

**11 themes:** six dark and five light

**Available languages:** 🇸🇦 🇧🇩 🇨🇳 🇺🇸 🇫🇷 🇩🇪 🇮🇳 🇮🇩 🇯🇵 🇰🇷 🇧🇷 🇷🇺 🇪🇸 🇹🇭 🇹🇷 🇵🇰 🇻🇳 

## What it protects you from

Mail is the one thing on your computer that strangers send files to every day, without asking.

- **No message runs code.** Lyonoyl Mail cleans every message before you see it and shows it in a frame that runs nothing and reaches nothing.
- **Trackers wait for your yes.** Pictures from the web load only when you ask, and Lyonoyl Mail never sends a read receipt.
- **No link can pretend.** Before a link opens, you see the real address behind it.
- **Attachments never open themselves.** Lyonoyl Mail saves a file a message carries and never runs it.
- **Your passwords stay locked away**, in your system's keychain or behind a master password, never in your mail's files.
- **Lyonoyl Mail encrypts your mail**, so a stolen disk cannot reveal it.
- **Your computer stays unnamed.** Mail you send never names your computer or its system.
- **Nothing phones home.** No telemetry, no analytics, and no update check unless you agree to one.

How each of these works is in [the threat model](docs/security/threat-model.md), and the whole list, by kind, is in [privacy and security](docs/security/privacy-and-security.md). Behind them stands layer upon layer of [defenses](docs/security/defenses.md) against everything from a hostile message to a forged update, each with a check that fails without it, and no change lands until every check passes.

## Corporate Sponsors

<p align="center"><img src="docs/sponsors/logos/fotg_logo.svg" alt="FORGE OF THE GODS" width="96"></p>

<p align="center"><strong>FORGE OF THE GODS</strong><br>
Independent software house building products across software, finance, and technology.</p>

<p align="center"><img src="docs/sponsors/badges/supporting-organization.svg" alt="Supporting Organization" height="20"></p>

<p align="center"><a href="https://fotg.net?utm_source=github&utm_medium=readme&utm_campaign=lyonoyl">www.fotg.net</a></p>

<p>Support independent, open-source software and help make privacy-respecting email accessible to everyone. Your company logo and a link to your product can be featured here, at one of the <a href="docs/sponsors/README.md">sponsor levels</a>.</p>

<p>Be the cat's patron: <a href="mailto:patron@lyonoyl.com">patron@lyonoyl.com</a></p>

<p><a href="mailto:patron@lyonoyl.com?subject=Sponsoring%20Lyonoyl%20Mail"><img src="docs/sponsors/be-the-cats-patron.svg" alt="Become a corporate sponsor of Lyonoyl Mail, the open-source email client that respects your privacy" height="44"></a></p>

## Install and build

### Install

Download Lyonoyl Mail from [the latest release](https://github.com/lyonoyl/lyonoyl/releases/latest).

### Build

Lyonoyl Mail builds from source on macOS, Windows, and Linux: [the build guide](docs/building/overview.md) has the commands for each.

```bash
git clone https://github.com/lyonoyl/lyonoyl.git
cd lyonoyl
npm install
npm run app:build
```

## Documentation

| Document | What is in it |
| --- | --- |
| [Architecture](docs/architecture/overview.md) | How the code is put together, and why |
| [Building](docs/building/overview.md) | What each system needs to build Lyonoyl Mail, the commands, and where each leaves its files |
| [Data model](docs/architecture/data-model.md) | The tables your mail is kept in, and how much room they take |
| [Defenses](docs/security/defenses.md) | Every defense Lyonoyl Mail has, and the test or check that holds it |
| [Development](docs/development/guide.md) | How to run and test Lyonoyl Mail with a mail server for development |
| [Platforms](docs/platforms/differences.md) | Where macOS, Windows, and Linux differ, and what the code does about it |
| [Privacy](https://lyonoyl.com/legal/privacy/privacy_policy) | What reaches the project from your copy, and what its site keeps |
| [Privacy and security](docs/security/privacy-and-security.md) | Every way Lyonoyl Mail keeps your mail private and safe, by kind |
| [Response budgets](docs/performance/response-budgets.md) | How long each action may take, and what was measured |
| [Review checklists](docs/review-checklists/README.md) | What a review checks in mail handling, security, architecture, and responsiveness |
| [Sponsors](docs/sponsors/README.md) | The sponsor levels, and the badge that shows each |
| [Threat model](docs/security/threat-model.md) | What Lyonoyl Mail trusts, what it does not, and how each defense works |
| [User guide](docs/user-guide/overview.md) | How to install Lyonoyl Mail, connect a mailbox, read and write mail, and keep it safe |

## Contributing

Pull requests are welcome: [the contributing guide](.github/CONTRIBUTING.md) says what one needs, and taking part means keeping to [the code of conduct](.github/CODE_OF_CONDUCT.md). The [working contract](AGENTS.md) describes where code goes, what must never break, and the recipe for adding a feature end to end. The [development guide](docs/development/guide.md) explains how to run and test Lyonoyl Mail, and the checks to pass before opening a pull request.

## Security

Found a vulnerability? Report it privately, the way the [security policy](.github/SECURITY.md) describes, rather than in a public issue. An idea that would make Lyonoyl Mail safer is an issue, opened as [getting help](.github/SUPPORT.md) describes.

## Support the Project

Every donation keeps the cat fed. The [donation page](docs/donations/README.md) lists the ways to give.

<a href="docs/donations/README.md"><img src="docs/donations/images/feed-the-cat.svg" alt="Feed the cat: donate to Lyonoyl Mail, the open-source email client that respects your privacy" height="44"></a>

## License

[Apache-2.0](LICENSE)
