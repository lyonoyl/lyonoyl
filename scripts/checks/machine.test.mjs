import { describe, expect, it } from "vitest";
import { ABOUT, WINDOWS_TOOLCHAIN, WRAPS_AFTER, checkMachine, closedConnections, pinnedToolchain, satisfies, versionIn } from "./machine.mjs";

const NOW = 2_000_000_000;
const ROOT = "/work/lyonoyl";
const HOME = "/work/account";

const TOOLCHAIN = [
  "[toolchain]",
  'channel = "1.98.1"',
  'components = ["clippy", "rustfmt", "llvm-tools"]',
].join("\n");

const PACKAGE = JSON.stringify({ engines: { node: "^20.19.0 || ^22.12.0 || >=24.0.0" } });

/** What every command on a complete Mac answers. */
const COMPLETE = {
  "xcode-select -p": "/Library/Developer/CommandLineTools",
  "sw_vers -productVersion": "26.1",
  "npm ls --depth=0": "lyonoyl@1.0.0",
  "rustup --version": "rustup 1.29.0",
  "rustup toolchain list": "stable-aarch64-apple-darwin\n1.98.1-aarch64-apple-darwin (active)",
  "rustup component list --installed --toolchain 1.98.1":
    "cargo-aarch64-apple-darwin\nclippy-aarch64-apple-darwin\nllvm-tools-aarch64-apple-darwin\nrustfmt-aarch64-apple-darwin",
  "rustc --version": "rustc 1.98.1 (48a229cea)",
  [`${HOME}/.cargo/bin/cargo-audit --version`]: "cargo-audit 0.22.2",
  [`${HOME}/.cargo/bin/cargo-about --version`]: `cargo-about ${ABOUT}`,
  "python3 --version": "Python 3.14.2",
  "git --version": "git version 2.50.1 (Apple Git-155)",
  "docker --version": "Docker version 29.8.1, build 4a63305",
  "docker compose version": "Docker Compose version v5.5.1",
  "sysctl -n kern.boottime": `{ sec = ${NOW - 3 * 86400}, usec = 0 }`,
};

/**
 * A machine that answers from a table: a command it does not list fails, as one that is not
 * installed does. `answers` replaces or removes (with `null`) entries of the complete Mac's.
 */
function machine({ platform = "darwin", answers = {}, files = [], node = "v20.20.0", netstat = [] } = {}) {
  const table = { ...COMPLETE, ...answers };
  const ran = [];
  const said = [];
  const waited = [];
  let listing = 0;
  return {
    ran,
    said,
    waited,
    platform,
    root: ROOT,
    home: HOME,
    env: { PATH: "/usr/bin:/bin" },
    node,
    exists: (path) =>
      [`${ROOT}/node_modules`, `${HOME}/.cargo/bin/cargo-audit`, `${HOME}/.cargo/bin/cargo-about`, ...files].includes(path),
    read: (path) => ({ "package.json": PACKAGE, "rust-toolchain.toml": TOOLCHAIN })[path],
    run: (command, args) => {
      const asked = [command, ...args].join(" ");
      ran.push(asked);
      if (asked === "netstat -anp tcp") return { ok: true, out: (netstat[listing++] ?? netstat.at(-1) ?? []).join("\n") };
      const out = table[asked];
      return out == null ? { ok: false, out: `${command}: command not found` } : { ok: true, out };
    },
    now: () => NOW,
    wait: async (seconds) => waited.push(seconds),
    say: (text) => said.push(text),
  };
}

const named = (answers) => answers.map((answer) => [answer.ok, answer.name]);
const lacking = (answers) => answers.filter((answer) => !answer.ok);

describe("what this machine has, asked", () => {
  it("finds everything on a complete Mac, and waits for nothing", async () => {
    const mac = machine();

    const answers = await checkMachine(mac);

    expect(lacking(answers)).toEqual([]);
    expect(named(answers)).toEqual([
      [true, "Xcode Command Line Tools"],
      [true, "macOS 26.1"],
      [true, "Node.js 20.20.0"],
      [true, "npm packages"],
      [true, "Rust 1.98.1, with clippy, rustfmt, llvm-tools"],
      [true, "rustc on PATH is 1.98.1, as rust-toolchain.toml pins"],
      [true, "the databases are encrypted by the library src-tauri/Cargo.toml names"],
      [true, "cargo-audit 0.22.2"],
      [true, `cargo-about ${ABOUT}`],
      [true, "Python 3.14.2"],
      [true, "git 2.50.1"],
      [true, "Docker 29.8.1, Compose 5.5.1"],
      [true, "closed connections are cleared: 3.0 days since the last restart"],
    ]);
    expect(mac.waited).toEqual([]);
  });

  it("names everything that is missing in one run, each with how to get it", async () => {
    const mac = machine({
      answers: { "python3 --version": null, "docker --version": null, "xcode-select -p": null },
    });

    const answers = lacking(await checkMachine(mac));

    expect(answers.map((answer) => [answer.name, answer.fix])).toEqual([
      ["the Xcode Command Line Tools are not installed", "xcode-select --install"],
      ["python3 is not installed", "xcode-select --install"],
      [
        "Docker is not installed, and the development mail server runs in it",
        "Docker Desktop: https://docs.docker.com/desktop/setup/install/mac-install/",
      ],
    ]);
  });

  it("asks only what a build needs where it is asked for a build", async () => {
    const mac = machine({ answers: { "docker --version": null, "python3 --version": null } });

    const answers = await checkMachine(mac, { build: true });

    expect(lacking(answers)).toEqual([]);
    expect(answers.map((answer) => answer.name).at(-1)).toBe(
      "the databases are encrypted by the library src-tauri/Cargo.toml names",
    );
    expect(mac.ran.some((command) => /cargo-audit|cargo-about|docker|python3|git |sysctl/.test(command))).toBe(false);
  });

  it("installs nothing while it asks", async () => {
    const mac = machine({ answers: { "rustup toolchain list": "stable-aarch64-apple-darwin" } });

    await checkMachine(mac);

    expect(mac.ran.filter((command) => / install\b/.test(command))).toEqual([]);
  });

  it("says each answer as it comes, the missing ones with their fix", async () => {
    const mac = machine({ answers: { "git --version": null } });

    await checkMachine(mac);

    expect(mac.said).toContain("  \u001b[31m✗ git is not installed\u001b[0m\n      → xcode-select --install\n");
  });
});

describe("Node.js and the npm packages", () => {
  it.each([
    ["v20.18.9", false],
    ["v20.19.0", true],
    ["v21.7.3", false],
    ["v22.11.0", false],
    ["v22.12.0", true],
    ["v23.9.0", false],
    ["v24.0.0", true],
    ["v25.1.0", true],
  ])("takes %s as %s against the range package.json names", async (node, ok) => {
    const answers = await checkMachine(machine({ node }));

    expect(answers.find((answer) => answer.name.startsWith("Node.js")).ok).toBe(ok);
  });

  it("refuses a range it cannot read rather than passing it", () => {
    expect(() => satisfies("20.19.0", "~20.19.0")).toThrow("~20.19.0 is a range this check does not read");
  });

  it("asks for npm ci where the packages are not installed at all", async () => {
    const mac = machine();
    mac.exists = (path) => path !== `${ROOT}/node_modules` && path.includes("/.cargo/bin/");

    const answer = lacking(await checkMachine(mac))[0];

    expect([answer.name, answer.fix]).toEqual(["npm packages are not installed", "npm ci"]);
  });

  it("asks for npm ci where the installed packages do not match package.json", async () => {
    const mac = machine({ answers: { "npm ls --depth=0": null } });

    const answer = lacking(await checkMachine(mac))[0];

    expect([answer.name, answer.fix]).toEqual(["npm packages do not match package.json", "npm ci"]);
  });
});

describe("Rust", () => {
  it("reads the pinned channel and its components from rust-toolchain.toml", () => {
    expect(pinnedToolchain(TOOLCHAIN)).toEqual({ channel: "1.98.1", components: ["clippy", "rustfmt", "llvm-tools"] });
  });

  it("asks for the pinned toolchain with its components where it is not installed", async () => {
    const mac = machine({ answers: { "rustup toolchain list": "stable-aarch64-apple-darwin" } });

    const answers = lacking(await checkMachine(mac));

    expect(answers.map((answer) => [answer.name, answer.fix])).toEqual([
      [
        "Rust 1.98.1, which rust-toolchain.toml pins, is not installed",
        "rustup toolchain install 1.98.1 --component clippy,rustfmt,llvm-tools",
      ],
    ]);
  });

  it("does not report cargo's tools missing because the toolchain is", async () => {
    const mac = machine({ answers: { "rustup toolchain list": "", "rustc --version": null } });

    const answers = await checkMachine(mac);

    expect(answers.find((answer) => answer.name.startsWith("cargo-audit")).ok).toBe(true);
    expect(answers.some((answer) => answer.name.startsWith("rustc on PATH"))).toBe(false);
  });

  it("names a component the pinned toolchain lacks", async () => {
    const mac = machine({
      answers: { "rustup component list --installed --toolchain 1.98.1": "clippy-aarch64-apple-darwin\nrustfmt-aarch64-apple-darwin" },
    });

    expect(lacking(await checkMachine(mac))[0].name).toBe("Rust 1.98.1 lacks llvm-tools");
  });

  it("names the directory of rustup's own cargo and rustc where another rustc is first on PATH", async () => {
    const mac = machine({ answers: { "rustc --version": "rustc 1.99.0 (aaaaaaaaa)" }, files: ["/opt/homebrew/opt/rustup/bin/rustup"] });

    const answer = lacking(await checkMachine(mac))[0];

    expect(answer.name).toBe("rustc on PATH is 1.99.0, and the tree pins 1.98.1");
    expect(answer.fix).toBe(
      "put /opt/homebrew/opt/rustup/bin first on PATH: only rustup's own cargo and rustc read rust-toolchain.toml",
    );
  });

  it("asks for Rust's library for x64 where a Mac on arm64 builds for it", async () => {
    const mac = machine({ answers: { "rustc -vV": "rustc 1.98.1\nhost: aarch64-apple-darwin" } });

    const answers = lacking(await checkMachine(mac, { build: true, processor: "x64" }));

    expect(answers.map((answer) => [answer.name, answer.fix])).toEqual([
      ["Rust 1.98.1 has no library for x86_64-apple-darwin, which a build for x64 needs", "rustup target add x86_64-apple-darwin --toolchain 1.98.1"],
    ]);
  });

  it("asks for rustup where it is not installed, the way a Mac installs it", async () => {
    const answer = lacking(await checkMachine(machine({ answers: { "rustup --version": null } })))[0];

    expect(answer.fix).toBe("brew install rustup, and put $(brew --prefix rustup)/bin first on PATH; or https://rustup.rs");
  });

  it("finds cargo's tools where cargo does, in the bin directory CARGO_HOME names", async () => {
    const mac = machine({ answers: { "/cargo/bin/cargo-audit --version": "cargo-audit 0.21.0" } });
    mac.env = { PATH: "/usr/bin", CARGO_HOME: "/cargo" };
    mac.exists = (path) => [`${ROOT}/node_modules`, "/cargo/bin/cargo-audit", `${HOME}/.cargo/bin/cargo-about`].includes(path);

    const answers = await checkMachine(mac);

    expect(answers.find((answer) => answer.name.startsWith("cargo-audit")).name).toBe("cargo-audit 0.21.0");
    expect(answers.find((answer) => answer.name.startsWith("cargo-about")).ok).toBe(false);
  });

  it("asks for cargo-about at the version the licence list is collected with, built with its cli feature", async () => {
    const mac = machine();
    mac.exists = (path) => [`${ROOT}/node_modules`, `${HOME}/.cargo/bin/cargo-audit`].includes(path);

    const answer = lacking(await checkMachine(mac))[0];

    expect([answer.name, answer.fix]).toEqual(["cargo-about is not installed", `cargo install cargo-about --locked --features cli --version ${ABOUT}`]);
  });

  it("notes another cargo-about without failing on it", async () => {
    const mac = machine({ answers: { [`${HOME}/.cargo/bin/cargo-about --version`]: "cargo-about 0.10.1" } });

    const answer = (await checkMachine(mac)).find((one) => one.name.startsWith("cargo-about"));

    expect(answer.ok).toBe(true);
    expect(answer.note).toContain(`collected with ${ABOUT}`);
  });
});

describe("Docker and the system", () => {
  it("asks for Compose where Docker has none", async () => {
    const answer = lacking(await checkMachine(machine({ answers: { "docker compose version": null } })))[0];

    expect(answer.name).toBe("Docker 29.8.1 has no Compose, and the mail server is started with it");
  });

  it("reads a version written with a v before it", () => {
    expect(versionIn("Docker Compose version v5.5.1")).toBe("5.5.1");
  });

  it("names where Windows gets Python and git", async () => {
    const box = machine({
      platform: "win32",
      answers: { ...WINDOWS, "python3 --version": null, "git --version": null },
      files: [`${HOME}/.cargo/bin/cargo-audit.exe`, `${HOME}/.cargo/bin/cargo-about.exe`, VSWHERE],
    });
    box.env = { PATH: "C:\\Windows", PROCESSOR_ARCHITECTURE: "ARM64" };

    const answers = lacking(await checkMachine(box));

    expect(answers.map((answer) => answer.fix)).toEqual([
      "https://www.python.org/downloads/windows/",
      "https://git-scm.com/download/win",
    ]);
  });

  it("refuses a macOS older than a build is made on", async () => {
    const answer = lacking(await checkMachine(machine({ answers: { "sw_vers -productVersion": "12.7.6" } })))[0];

    expect([answer.name, answer.fix]).toEqual(["macOS 12.7.6, where 13 Ventura or newer is needed", "update macOS"]);
  });
});

/** Where Visual Studio keeps the tool that says what it has installed, and what a complete Windows answers. */
const VSWHERE = "C:\\Program Files (x86)\\Microsoft Visual Studio\\Installer\\vswhere.exe";
const ASKED_ARM64 = `${VSWHERE} -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.ARM64 -property catalog_productDisplayVersion`;
const ASKED_X64 = `${VSWHERE} -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property catalog_productDisplayVersion`;
const WINDOWS = {
  [ASKED_ARM64]: "17.14.9",
  "perl -v": "\nThis is perl 5, version 40, subversion 0 (v5.40.0) built for MSWin32-x64-multi-thread",
  "clang --version": "clang version 20.1.8\nTarget: aarch64-pc-windows-msvc",
};

describe("Windows", () => {
  /** A Windows machine on `processor`, as it names itself, answering from `answers`, holding `files`. */
  const windows = ({ processor = "ARM64", answers = WINDOWS, files = [VSWHERE], emulated } = {}) => {
    const box = machine({ platform: "win32", answers, files });
    box.env = { PATH: "C:\\Windows", PROCESSOR_ARCHITECTURE: processor, ...(emulated ? { PROCESSOR_ARCHITEW6432: emulated } : {}) };
    return box;
  };

  it("finds what a build needs on arm64, and asks nothing a Mac is asked", async () => {
    const box = windows();

    const answers = await checkMachine(box, { build: true });

    expect(lacking(answers)).toEqual([]);
    expect(named(answers).slice(0, 3)).toEqual([
      [true, "Visual Studio 17.14.9, with its C++ tools for arm64"],
      [true, "Perl 5.40.0"],
      [true, "LLVM 20.1.8"],
    ]);
    expect(box.ran.some((command) => command.startsWith("xcode-select") || command.startsWith("sw_vers"))).toBe(false);
  });

  it("asks Visual Studio for the tools of the processor Windows runs on, not of the one a program is emulated as", async () => {
    const box = windows({ processor: "AMD64", emulated: "ARM64" });

    await checkMachine(box, { build: true });

    expect(box.ran).toContain(ASKED_ARM64);
    expect(box.ran).not.toContain(ASKED_X64);
  });

  it("asks for the x64 tools and no clang on x64", async () => {
    const box = windows({ processor: "AMD64", answers: { ...WINDOWS, [ASKED_ARM64]: null, [ASKED_X64]: "17.14.9", "clang --version": null } });

    const answers = await checkMachine(box, { build: true });

    expect(lacking(answers)).toEqual([]);
    expect(answers[0].name).toBe("Visual Studio 17.14.9, with its C++ tools for x64");
    expect(box.ran.some((command) => command.startsWith("clang"))).toBe(false);
  });

  it("sends everything missing to the script that installs it", async () => {
    const box = windows({ answers: {}, files: [] });

    const answers = lacking(await checkMachine(box, { build: true }));

    expect(answers.slice(0, 3).map((answer) => [answer.name, answer.fix])).toEqual([
      ["Visual Studio's C++ tools for arm64 are not installed", WINDOWS_TOOLCHAIN],
      ["Perl is not installed, and the OpenSSL the databases are encrypted with is built with it", WINDOWS_TOOLCHAIN],
      ["LLVM is not installed, and on arm64 the code that encrypts connections is compiled with its clang", WINDOWS_TOOLCHAIN],
    ]);
  });

  it("takes Visual Studio without the tools for this processor as missing them", async () => {
    const box = windows({ answers: { ...WINDOWS, [ASKED_ARM64]: "" } });

    expect(lacking(await checkMachine(box, { build: true }))[0].name).toBe("Visual Studio's C++ tools for arm64 are not installed");
  });

  it("says where Perl and clang are when they are installed and not on PATH", async () => {
    const box = windows({
      answers: { [ASKED_ARM64]: "17.14.9" },
      files: [VSWHERE, "C:\\Strawberry\\perl\\bin\\perl.exe", "C:\\LLVM\\bin\\clang.exe"],
    });

    const answers = lacking(await checkMachine(box, { build: true }));

    expect(answers.slice(0, 2).map((answer) => answer.fix)).toEqual([
      "add C:\\Strawberry\\perl\\bin to PATH, then open a new terminal",
      "add C:\\LLVM\\bin to PATH, then open a new terminal",
    ]);
  });

  it("refuses a processor a build is not made for", async () => {
    const answer = lacking(await checkMachine(windows({ processor: "x86" }), { build: true }))[0];

    expect([answer.name, answer.fix]).toEqual(["Windows on x86, where arm64 or x64 is needed", "Windows on arm64 or x64"]);
  });

  const HOST = { "rustc -vV": "rustc 1.98.1 (48a229cea)\nbinary: rustc\nhost: aarch64-pc-windows-msvc" };
  const TARGETS = "rustup target list --installed --toolchain 1.98.1";

  it("asks for the x64 tools and Rust's library for x64, and no clang, where arm64 builds for x64", async () => {
    const box = windows({ answers: { ...WINDOWS, ...HOST, [ASKED_X64]: "17.14.9", [TARGETS]: "aarch64-pc-windows-msvc\r\nx86_64-pc-windows-msvc" } });

    const answers = await checkMachine(box, { build: true, processor: "x64" });

    expect(lacking(answers)).toEqual([]);
    expect(answers[0].name).toBe("Visual Studio 17.14.9, with its C++ tools for x64");
    expect(named(answers)).toContainEqual([true, "Rust's library for x86_64-pc-windows-msvc, for a build for x64"]);
    expect(box.ran).not.toContain(ASKED_ARM64);
    expect(box.ran.some((command) => command.startsWith("clang"))).toBe(false);
  });

  it("sends what a build for x64 lacks on arm64 to the script that installs it, told the processor", async () => {
    const box = windows({ answers: { ...WINDOWS, ...HOST, [TARGETS]: "aarch64-pc-windows-msvc" } });

    const answers = lacking(await checkMachine(box, { build: true, processor: "x64" }));

    expect(answers.map((answer) => [answer.name, answer.fix])).toEqual([
      ["Visual Studio's C++ tools for x64 are not installed", `${WINDOWS_TOOLCHAIN} -For x64`],
      ["Rust 1.98.1 has no library for x86_64-pc-windows-msvc, which a build for x64 needs", `${WINDOWS_TOOLCHAIN} -For x64`],
    ]);
  });

  it("asks for clang where x64 builds for arm64, and sends it to the script told the processor", async () => {
    const box = windows({ processor: "AMD64", answers: { ...WINDOWS, "clang --version": null, "rustc -vV": "host: x86_64-pc-windows-msvc", [TARGETS]: "aarch64-pc-windows-msvc" } });

    const answers = lacking(await checkMachine(box, { build: true, processor: "arm64" }));

    expect(answers.map((answer) => [answer.name, answer.fix])).toEqual([
      ["LLVM is not installed, and on arm64 the code that encrypts connections is compiled with its clang", `${WINDOWS_TOOLCHAIN} -For arm64`],
    ]);
  });

  it("asks nothing more where the processor asked for is this machine's own, and nothing of the kind where none is asked", async () => {
    const own = windows({ answers: { ...WINDOWS, ...HOST } });
    const none = windows({ answers: { ...WINDOWS, ...HOST } });

    expect(lacking(await checkMachine(own, { build: true, processor: "arm64" }))).toEqual([]);
    await checkMachine(none, { build: true });

    expect(own.ran).not.toContain(TARGETS);
    expect(none.ran).not.toContain("rustc -vV");
  });
});

describe("Linux", () => {
  const LINUX = {
    "cc --version": "cc (Ubuntu 13.2.0) 13.2.0",
    "pkg-config --version": "1.8.1",
    "pkg-config --exists webkit2gtk-4.1": "",
    "pkg-config --exists gtk+-3.0": "",
    "pkg-config --exists libsoup-3.0": "",
    "pkg-config --exists ayatana-appindicator3-0.1": "",
    "pkg-config --exists librsvg-2.0": "",
    "pkg-config --exists openssl": "",
    "pkg-config --modversion webkit2gtk-4.1": "2.48.3",
  };

  it("finds the libraries a Linux build links against, and asks nothing a Mac is asked", async () => {
    const box = machine({ platform: "linux", answers: LINUX });

    const answers = await checkMachine(box);

    expect(lacking(answers)).toEqual([]);
    expect(answers[0].name).toBe("WebKitGTK 2.48.3, and the other libraries the build links against");
    expect(box.ran.some((command) => command.startsWith("sysctl") || command.startsWith("xcode-select"))).toBe(false);
  });

  it("names the packages of exactly the libraries that are missing", async () => {
    const box = machine({
      platform: "linux",
      answers: { ...LINUX, "pkg-config --exists webkit2gtk-4.1": null, "pkg-config --exists librsvg-2.0": null },
    });

    const answer = lacking(await checkMachine(box))[0];

    expect(answer.name).toBe("libraries the build links against are missing: webkit2gtk-4.1, librsvg-2.0");
    expect(answer.fix).toBe("on Debian and Ubuntu, sudo apt-get install libwebkit2gtk-4.1-dev librsvg2-dev");
  });

  it("refuses a WebKitGTK older than 2.44", async () => {
    const box = machine({ platform: "linux", answers: { ...LINUX, "pkg-config --modversion webkit2gtk-4.1": "2.42.5" } });

    expect(lacking(await checkMachine(box))[0].name).toBe("WebKitGTK 2.42.5, where 2.44 or newer is needed");
  });

  it("asks for pkg-config before it can ask about a library", async () => {
    const box = machine({ platform: "linux", answers: { ...LINUX, "pkg-config --version": null } });

    const answers = lacking(await checkMachine(box));

    expect(answers.map((answer) => answer.fix)).toEqual(["sudo apt-get install pkg-config"]);
  });

  it("refuses a build for the other processor, and says where one is made", async () => {
    const box = machine({ platform: "linux", answers: { ...LINUX, "rustc -vV": "host: aarch64-unknown-linux-gnu" } });

    const answers = lacking(await checkMachine(box, { build: true, processor: "x64" }));

    expect(answers.map((answer) => [answer.name, answer.fix])).toEqual([
      ["A Linux build for x64 is made on x64, and this machine builds for another", "npm run app:release:linux:x64, on a Mac, which makes it in a container"],
    ]);
  });
});

describe("whether this Mac still clears closed connections", () => {
  const boot = (secondsAgo) => ({ "sysctl -n kern.boottime": `{ sec = ${NOW - secondsAgo}, usec = 0 }`, "sysctl -n net.inet.tcp.msl": "15000" });
  const held = (count, from = 0) =>
    Array.from({ length: count }, (_, at) => `tcp4  0  0  127.0.0.1.${50000 + from + at}  127.0.0.1.1143  TIME_WAIT  `);

  it("is not watched on a Mac that has run less than 2^32 ms", async () => {
    const mac = machine({ answers: boot(Math.floor(WRAPS_AFTER) - 1), netstat: [held(100)] });

    const answer = await closedConnections(mac);

    expect(answer.ok).toBe(true);
    expect(mac.waited).toEqual([]);
  });

  it("is watched for twice the segment lifetime and a margin from 2^32 ms of uptime on", async () => {
    const mac = machine({ answers: boot(Math.ceil(WRAPS_AFTER)), netstat: [held(100), []] });

    const answer = await closedConnections(mac);

    expect(answer).toEqual({ ok: true, name: "closed connections are cleared: 49.7 days since the last restart" });
    expect(mac.waited).toEqual([35]);
  });

  it("finds a Mac that keeps them, and says to restart it", async () => {
    const mac = machine({ answers: boot(67 * 86400), netstat: [held(100), held(100)] });

    const answer = await closedConnections(mac);

    expect(answer.ok).toBe(false);
    expect(answer.name).toBe("this Mac has run 67 days without a restart and no longer clears closed connections");
    expect(answer.why[0]).toBe("100 of the 100 closed connections held 35 s ago are still held, though macOS lets one go after 30 s.");
    expect(answer.fix).toBe("restart the Mac, and run this again");
  });

  it("takes half of them gone as a Mac that clears them, and more than half kept as one that does not", async () => {
    const half = machine({ answers: boot(60 * 86400), netstat: [held(100), held(50)] });
    const most = machine({ answers: boot(60 * 86400), netstat: [held(100), held(51)] });

    expect((await closedConnections(half)).ok).toBe(true);
    expect((await closedConnections(most)).ok).toBe(false);
  });

  it("counts only the connections it saw at first, not the ones that closed while it watched", async () => {
    const mac = machine({ answers: boot(60 * 86400), netstat: [held(100), held(1000, 100)] });

    expect((await closedConnections(mac)).ok).toBe(true);
  });

  it("does not wait where no connection is held at all", async () => {
    const mac = machine({ answers: boot(60 * 86400), netstat: [[]] });

    const answer = await closedConnections(mac);

    expect(answer.ok).toBe(true);
    expect(mac.waited).toEqual([]);
  });

  it("does not wait where the uptime cannot be read", async () => {
    const mac = machine({ answers: { "sysctl -n kern.boottime": null }, netstat: [held(100)] });

    expect((await closedConnections(mac)).name).toBe("closed connections: uptime unknown, not asked");
    expect(mac.waited).toEqual([]);
  });
});

describe("what encrypts the databases", () => {
  // The answer of the check about the library, by the two names it gives: other checks speak of
  // encryption too, Perl's and LLVM's on Windows among them.
  const cipher = (answers) =>
    answers.find((answer) => answer.name.startsWith("the databases are encrypted by") || answer.name.includes("which sends the databases' encryption"));

  const CLEAN = "then run cargo clean -p libsqlite3-sys, and cargo clean -p libsqlite3-sys --release";
  const SSL = "/opt/homebrew/opt/openssl@3";

  it("refuses on a Mac what sends SQLCipher to another library, and says how to undo it", async () => {
    for (const set of [
      { OPENSSL_DIR: SSL },
      { AARCH64_APPLE_DARWIN_OPENSSL_DIR: SSL },
      { OPENSSL_LIB_DIR: `${SSL}/lib`, OPENSSL_INCLUDE_DIR: `${SSL}/include` },
      { OPENSSL_LIB_DIR: `${SSL}/lib`, AARCH64_APPLE_DARWIN_OPENSSL_INCLUDE_DIR: `${SSL}/include` },
    ]) {
      const mac = machine();
      mac.env = { PATH: "/usr/bin:/bin", ...set };

      const answer = cipher(await checkMachine(mac, { build: true }));

      const names = Object.keys(set).join(" ");
      expect([names, answer.ok, answer.fix]).toEqual([names, false, `unset ${names}, ${CLEAN}`]);
    }
  });

  it("takes either OpenSSL directory alone on a Mac, which leaves SQLCipher where it was", async () => {
    for (const set of [
      { OPENSSL_LIB_DIR: `${SSL}/lib` },
      { OPENSSL_INCLUDE_DIR: `${SSL}/include` },
      { X86_64_APPLE_DARWIN_OPENSSL_LIB_DIR: `${SSL}/lib` },
    ]) {
      const mac = machine();
      mac.env = { PATH: "/usr/bin:/bin", ...set };

      expect([Object.keys(set)[0], cipher(await checkMachine(mac, { build: true })).ok]).toEqual([Object.keys(set)[0], true]);
    }
  });

  it("says how to undo it in the words of the system it runs on", async () => {
    const box = machine({ platform: "win32" });
    box.env = { PATH: "C:\\Windows", LIBSQLITE3_SYS_USE_PKG_CONFIG: "1" };

    const answer = cipher(await checkMachine(box, { build: true }));

    expect(answer.fix).toBe(`remove LIBSQLITE3_SYS_USE_PKG_CONFIG from the environment, ${CLEAN}`);
    expect(answer.why).toEqual(["A build made under LIBSQLITE3_SYS_USE_PKG_CONFIG links a SQLCipher of the system's in place of the one built here."]);
  });

  it("gives the reason of the variable it found, not of the system", async () => {
    const mac = machine();
    mac.env = { PATH: "/usr/bin:/bin", LIBSQLITE3_SYS_USE_PKG_CONFIG: "1" };

    expect(cipher(await checkMachine(mac, { build: true })).why).toEqual([
      "A build made under LIBSQLITE3_SYS_USE_PKG_CONFIG links a SQLCipher of the system's in place of the one built here.",
    ]);
  });

  it("refuses on Windows and Linux what links the system's OpenSSL in place of the one built in", async () => {
    for (const [platform, name, fix] of [
      ["linux", "OPENSSL_NO_VENDOR", `unset OPENSSL_NO_VENDOR, ${CLEAN}`],
      ["linux", "AARCH64_UNKNOWN_LINUX_GNU_OPENSSL_NO_VENDOR", `unset AARCH64_UNKNOWN_LINUX_GNU_OPENSSL_NO_VENDOR, ${CLEAN}`],
      ["win32", "X86_64_PC_WINDOWS_MSVC_OPENSSL_NO_VENDOR", `remove X86_64_PC_WINDOWS_MSVC_OPENSSL_NO_VENDOR from the environment, ${CLEAN}`],
    ]) {
      const box = machine({ platform });
      box.env = { PATH: "/usr/bin:/bin", [name]: "1" };

      const answer = cipher(await checkMachine(box, { build: true }));

      expect([name, answer.ok, answer.fix]).toEqual([name, false, fix]);
    }
  });

  it("takes OPENSSL_NO_VENDOR set to 0 as off, and does not ask about it on a Mac", async () => {
    for (const [platform, value] of [["linux", "0"], ["win32", "0"], ["darwin", "1"]]) {
      const box = machine({ platform });
      box.env = { PATH: "/usr/bin:/bin", OPENSSL_NO_VENDOR: value };

      expect([platform, cipher(await checkMachine(box, { build: true })).ok]).toEqual([platform, true]);
    }
  });

  it("does not ask about the OpenSSL variables where SQLCipher is meant to take OpenSSL", async () => {
    for (const platform of ["linux", "win32"]) {
      const box = machine({ platform });
      box.env = { PATH: "/usr/bin:/bin", OPENSSL_DIR: "/usr/local/ssl" };

      expect([platform, cipher(await checkMachine(box, { build: true })).ok]).toEqual([platform, true]);
    }
  });

  it("refuses a system SQLCipher on every system, an empty value included, and takes 0 as off", async () => {
    for (const [platform, value, ok] of [
      ["darwin", "1", false],
      ["linux", "", false],
      ["win32", "yes", false],
      ["darwin", "0", true],
    ]) {
      const box = machine({ platform });
      box.env = { PATH: "/usr/bin:/bin", LIBSQLITE3_SYS_USE_PKG_CONFIG: value };

      expect([platform, value, cipher(await checkMachine(box, { build: true })).ok]).toEqual([platform, value, ok]);
    }
  });
});
