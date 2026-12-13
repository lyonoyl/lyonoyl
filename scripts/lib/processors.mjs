// The two processors Lyonoyl Mail is built for, in the names Apple, Microsoft and Node use for them,
// arm64 and x64, and the Rust target that builds for each. A machine's own target is what its
// compiler answers to `rustc -vV`; the target for the other processor on the same system is the same
// name with the processor's part changed, which holds for every system a build is made on.

/** The first part of a Rust target, for each processor. */
const IN_RUST = { arm64: "aarch64", x64: "x86_64" };

/** The processor a Rust target is for: arm64 or x64, or null for any other. */
export function processorOf(triple) {
  if (/^aarch64-/.test(triple ?? "")) return "arm64";
  if (/^x86_64-/.test(triple ?? "")) return "x64";
  return null;
}

/** The Rust target for `processor` on the system `host` builds for, or null where either is not one a build is made for. */
export function tripleFor(host, processor) {
  if (!processorOf(host) || !IN_RUST[processor]) return null;
  return host.replace(/^[^-]+/, IN_RUST[processor]);
}

/** The processor a word after a command asks for, `--arm64` or `--x64`, or null where none does. */
export function processorAsked(words) {
  const asked = words.filter((word) => word === "--arm64" || word === "--x64");
  return asked.length ? asked.at(-1).slice(2) : null;
}
