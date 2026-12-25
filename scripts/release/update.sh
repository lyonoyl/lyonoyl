#!/usr/bin/env bash
#
# A release: what a person downloads, the update every installed copy takes, and the manifest that
# tells the copies, each of them sealed.
#
#     scripts/release/update.sh --notes <notes.json> [disk image...]
#
# `npm run app:release:all:notes` runs this once every build is made, with the image of each kind of
# Mac the run laid out. By hand, it takes the images named, or the newest under `target`, from the
# commit the images were built from. The application in each archive is the one a person drags out
# of its image, so a copy that updates itself and a copy downloaded fresh are the same program. Each
# image adds its kind to what is written for the version; the sums are sealed and the release read
# back once, after the last, so an image left in the folder without its archive is refused as a file
# that would be published with it.
#
# The notes are what changed, for a person: one JSON object holding a text for each language the
# window has a catalogue for, under the catalogue's name. Every catalogue gets one,
# because every word a person reads is in the language they chose. A copy shows the one in its
# person's language once it has updated. Needed the first time a version is written down; given
# again, they replace what was written.
#
# It reads the update key from the identity file the release already uses — `LYONOYL_UPDATE_PUBKEY`
# and `LYONOYL_UPDATE_KEY_PATH`, which `scripts/release/make-update-key.sh` writes — and asks for
# the key's password at the terminal, or takes it from `LYONOYL_UPDATE_KEY_PASSWORD` where a
# password manager hands it over. Never put the password in the identity file: a key with its
# password beside it is a key with no password.
#
# Everything of one version goes under `publish/<version>/`, at the root of the tree and out of git.
# `files/` is what its GitHub release holds:
#
#     lyonoyl-mail-macos-<kind>.dmg          what a person downloads
#     lyonoyl-mail-macos-<kind>.app.tar.gz   what a copy takes
#     SHA256SUMS, SHA256SUMS.minisig         every file's digest, sealed
#
# and `manifest/<copy>/` is what the site answers for at `updates/v1/<copy>/`: `latest.json` and
# `latest.json.minisig`, a manifest, sealed, which carries the notes in every language, for each
# kind of copy the release carries files for — `macos`, `windows`, `appimage` and `deb`, which
# `scripts/release/manifests.mjs` writes. The source is the commit the release's tag names, which
# GitHub archives itself.
#
# `<kind>` is `arm64`, `x64`, or `universal` for an image carrying both, and no name holds the
# version, which is the folder's. `files/` holds what the same run laid out there for Windows and
# Linux as well — their installers, and beside Windows's the program a copy there takes to update
# itself, gzipped — and the sums cover every file in it. The code
# every copy runs reads all of it back before the run ends. It publishes nothing and commits
# nothing: what goes where, and in which order, it says at the end, and
# `scripts/release/check-published.sh` asks the site afterwards.

set -euo pipefail

say() { printf '\n\033[1m%s\033[0m\n' "$1"; }
no() { printf '\033[31m%s\033[0m\n' "$1" >&2; }

# Taken out of the environment before anything else runs, and kept in a variable nothing inherits.
# Left there, it would reach every program below — node, the signer, cargo, and every build script
# and procedural macro a rebuild runs — and any of them could seal an update with it.
password="${LYONOYL_UPDATE_KEY_PASSWORD:-}"
unset LYONOYL_UPDATE_KEY_PASSWORD

notes=""
images=()
while [ $# -gt 0 ]; do
  case "$1" in
    --notes)
      notes="${2:-}"
      [ -n "$notes" ] || { no "--notes needs the file the notes are in."; exit 1; }
      shift 2
      ;;
    -*)
      no "Not something this takes: $1"
      exit 1
      ;;
    *)
      images+=("$1")
      shift
      ;;
  esac
done

# Made whole before moving to the root of the tree, so a path given relative to where this was
# started still means what it meant there.
absolute() {
  case "$1" in
    /*) printf '%s' "$1" ;;
    *) printf '%s/%s' "$PWD" "$1" ;;
  esac
}
[ -z "$notes" ] || notes=$(absolute "$notes")
given=0
while [ "$given" -lt "${#images[@]}" ]; do
  images[given]=$(absolute "${images[given]}")
  given=$((given + 1))
done

cd "$(dirname "$0")/../.."

if [ -n "$notes" ] && [ ! -f "$notes" ]; then
  no "There are no notes at $notes"
  exit 1
fi

say "The tree"
# The release is made from a commit, the one its tag names, so the tree must be that commit:
# anything changed and not committed would be in the build and missing from what the tag holds.
changed=$(git status --porcelain 2>/dev/null || echo "git could not say")
if [ -n "$changed" ]; then
  no "The tree holds changes that are not committed, so the commit would not be what was built:"
  printf '%s\n' "$changed" | head -10 >&2
  exit 1
fi
echo "the commit the source is made from: $(git rev-parse --short HEAD)"

say "The update key"
# shellcheck disable=SC1091
. scripts/lib/signing-identity.sh sealing
# Read from the identity file as well, where it does not belong, it leaves the environment the same
# way and is used once.
password="${password:-${LYONOYL_UPDATE_KEY_PASSWORD:-}}"
unset LYONOYL_UPDATE_KEY_PASSWORD
echo "the public half is named, and the secret half is there and readable only by you"

say "The disk images"
if [ "${#images[@]}" -eq 0 ]; then
  # The newest, because the run that made it is the run this follows.
  newest=$(find target -type f -name '*.dmg' -print0 2>/dev/null \
    | xargs -0 ls -t 2>/dev/null | head -1 || true)
  [ -z "$newest" ] || images=("$newest")
fi
if [ "${#images[@]}" -eq 0 ]; then
  no "There is no disk image to make an update from. npm run app:release:mac makes one."
  exit 1
fi
checked=0
while [ "$checked" -lt "${#images[@]}" ]; do
  image="${images[checked]}"
  if [ ! -f "$image" ]; then
    no "There is no disk image at $image"
    exit 1
  fi
  before=0
  while [ "$before" -lt "$checked" ]; do
    if [ "$image" -ef "${images[before]}" ]; then
      no "The same disk image is named twice: $image"
      exit 1
    fi
    before=$((before + 1))
  done
  echo "$image"
  checked=$((checked + 1))
done

mounts=$(mktemp -d)
said=$(mktemp)
# `set +e` first: a detach that fails must not stop the rest of the tidying, or turn a finished run
# into a failed one.
tidy() {
  set +e
  for at in "$mounts"/*; do
    hdiutil detach -quiet "$at" 2>/dev/null
    rmdir "$at" 2>/dev/null
  done
  rmdir "$mounts" 2>/dev/null
  rm -f "$said"
}
trap tidy EXIT

# Each image stays open until the run ends: the last one's application is what the read-back below
# holds every archive to, and every image of a release is signed by the same team.
laid=""
opened=0
for image in "${images[@]}"; do
  opened=$((opened + 1))
  mounted="$mounts/$opened"
  mkdir "$mounted"
  if ! hdiutil attach -nobrowse -readonly -quiet -mountpoint "$mounted" "$image"; then
    no "The disk image could not be opened. If it is open in the Finder, eject it and run this again."
    exit 1
  fi

  app="$mounted/Lyonoyl Mail.app"
  if [ ! -d "$app" ]; then
    no "The disk image does not hold the application."
    exit 1
  fi

  say "The application in $(basename "$image")"
  codesign --verify --deep --strict "$app" || { no "The application's signature does not hold."; exit 1; }
  xcrun stapler validate -q "$app" || { no "No notarization ticket is stapled to the application."; exit 1; }
  spctl --assess --type execute "$app" || { no "Gatekeeper refuses the application."; exit 1; }

  # Every copy this update reaches holds it to the requirement its own signature carries, and a copy
  # whose requirement names no team holds an update to nothing but the seal — so one that does not
  # name Apple's authority and a team is refused here, before it ships. Read into a variable and
  # matched, never printed: it names the team.
  requirement=$(codesign -d -r- "$app" 2>&1 || true)
  case "$requirement" in
    *"anchor apple generic"*"certificate leaf[subject.OU]"*) ;;
    *)
      no "The application's signing requirement does not name Apple's authority and a team, so a copy"
      no "that took it would hold every later update to the seal alone."
      exit 1
      ;;
  esac
  unset requirement
  echo "signed, notarized, stapled, held to one team, and accepted by Gatekeeper"

  plist="$app/Contents/Info.plist"
  version=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$plist")
  tree=$(sed -n '/^\[workspace\.package\]/,/^\[/s/^version *= *"\(.*\)"/\1/p' Cargo.toml)
  if [ "$version" != "$tree" ]; then
    no "The image holds $version and this tree is $tree, so it is not the build this tree made."
    exit 1
  fi
  echo "version $version"

  binary="$app/Contents/MacOS/$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$plist")"

  # A copy that takes an update carrying no key, or another key, never takes the one after it. Read
  # into a variable and then compared, never piped into `grep -q`: under `pipefail` a match that ends
  # grep early kills the command upstream and reads as a failure.
  carried=$(grep -caF "$LYONOYL_UPDATE_PUBKEY" "$binary" || true)
  if [ "$carried" = "0" ]; then
    no "The application in the image does not carry the update key the identity file names."
    no "Every copy that took it would never be updated again. Build it with that key set."
    exit 1
  fi
  echo "it carries the update key, so a copy that takes it can take the next one"

  # The kinds of Mac it holds code for, under the names a copy asks with.
  machines=""
  for kind in $(lipo -archs "$binary"); do
    case "$kind" in
      arm64) machines="$machines aarch64" ;;
      x86_64) machines="$machines x86_64" ;;
      *)
        no "The application holds code for $kind, which no copy of it asks for."
        exit 1
        ;;
    esac
  done
  machines="${machines# }"
  # A file's name carries the processor as Apple, Microsoft and Node name it, which is how people know
  # it; the manifest's keys stay as a copy asks with them.
  case "$machines" in
    *" "*) label="universal" ;;
    aarch64) label="arm64" ;;
    x86_64) label="x64" ;;
  esac
  echo "for $machines"

  # One image of each kind: a second would take the first one's place in the folder and the manifest.
  case " $laid " in
    *" $label "*)
      no "Two images for $label Macs were named, and a release has one of each kind."
      exit 1
      ;;
  esac
  laid="$laid $label"

  say "The disk image and the archive"
  out="publish/$version/files"
  manifests="publish/$version/manifest"
  mkdir -p "$out" "$manifests"
  stem="lyonoyl-mail-macos-$label"
  name="$stem.app.tar.gz"
  archive="$out/$name"
  rm -f "$archive"

  # The image as it was made and signed, under the name a release gives it.
  # One the run laid out there already is that file, and stays as it is.
  [ "$image" -ef "$out/$stem.dmg" ] || cp "$image" "$out/$stem.dmg"

  # The bundle and nothing about this machine. No extended attributes and no AppleDouble files to
  # carry them, and no owner's name: tar writes the name of whoever made an archive into every entry
  # unless told otherwise, and an archive published to everybody would carry it.
  #
  # No time in the compressed stream either, so the same image makes the same archive byte for byte.
  # A run repeated after its archive was uploaded then changes nothing that is already published.
  COPYFILE_DISABLE=1 tar --options 'gzip:!timestamp' --no-mac-metadata --no-xattrs --no-acls \
    --no-fflags --uid 0 --gid 0 --numeric-owner -czf "$archive" -C "$mounted" "Lyonoyl Mail.app"
  # And read back for anything that names this Mac or whoever built on it, as the image was:
  # scripts/release/traces.mjs.
  node scripts/release/traces.mjs "$archive"
  bytes=$(stat -f '%z' "$archive")
  sha256=$(shasum -a 256 "$archive" | cut -d' ' -f1)
  echo "$out/$stem.dmg"
  echo "$archive, $bytes bytes"

  say "The manifests and the notes"
  # One for each kind of copy the release carries files for. What an earlier run of this version wrote
  # is what this one adds to: the first image of a release with an image for each kind of Mac.
  LYONOYL_VERSION="$version" LYONOYL_MACHINES="$machines" LYONOYL_FILE="$name" \
    LYONOYL_BYTES="$bytes" LYONOYL_SHA256="$sha256" LYONOYL_NOTES="$notes" \
    LYONOYL_FILES="$out" LYONOYL_LOGS="publish/$version/logs" LYONOYL_INTO="$manifests" \
    node scripts/release/manifests.mjs
done

say "The sums"
# Every file of the release by what it hashes to, written the way `shasum` writes them so anybody can
# check a download with the tool they already have. Every file in the folder, whichever run made it:
# what is in the folder is what is published.
# Written beside the folder rather than in it, so the file being written is not among the files it
# names.
summed=$(mktemp)
(
  cd "$out"
  find . -maxdepth 1 -type f ! -name 'SHA256SUMS' ! -name 'SHA256SUMS.minisig' -print \
    | sed 's|^\./||' | LC_ALL=C sort | while IFS= read -r file; do shasum -a 256 "$file"; done
) > "$summed"
mv "$summed" "$out/SHA256SUMS"
sed 's/^[0-9a-f]*  /  /' "$out/SHA256SUMS"

say "Sealing"
if [ -z "$password" ]; then
  # `IFS=` so a passphrase that starts or ends with a space is read as it was typed.
  if ! IFS= read -rsp "The update key's password: " password </dev/tty; then
    no "There is no terminal to ask for the password at, and LYONOYL_UPDATE_KEY_PASSWORD is not set."
    exit 1
  fi
  echo >&2
fi

seal() {
  # The password reaches the tool through its environment and never through a command line, which
  # any process on this machine can read.
  # A key handed over in the environment as well would collide with the one named here.
  if ! env -u TAURI_SIGNING_PRIVATE_KEY -u TAURI_SIGNING_PRIVATE_KEY_PATH \
    TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$password" \
    npx tauri signer sign -f "$LYONOYL_UPDATE_KEY_PATH" "$1" >/dev/null 2>"$said"; then
    no "The seal could not be made over $1 -- a wrong password, most likely. What the tool said:"
    sed 's/^/  /' "$said" >&2
    exit 1
  fi

  # The tool writes minisign wrapped in one more layer of base64, under `.sig`. Every copy reads
  # minisign as minisign, and minisign names a seal `.minisig`, so it is unwrapped and named here,
  # once.
  base64 --decode < "$1.sig" > "$1.minisig"
  rm -f "$1.sig"
}

seal "$out/SHA256SUMS"
for written in "$manifests"/*/latest.json; do
  seal "$written"
done
unset password
echo "the sums and every manifest are sealed"

say "What every copy makes of it"
# Read back by the code every copy runs — the seals, each manifest's shape, the sums and every file
# they name, what the folder holds besides, each archive's size and digest, the Mac's application
# inside and its signature, its version and the kinds of Mac it holds code for, Windows's program,
# its version, its processor and the update key it carries, and the AppImage's processor — through a
# test that runs only when asked to. One that is not found passes nothing, so the count is checked
# as well as the result.
asked=$(
  LYONOYL_RELEASE_PUBKEY="$LYONOYL_UPDATE_PUBKEY" \
    LYONOYL_RELEASE_MANIFESTS="$PWD/$manifests" \
    LYONOYL_RELEASE_FILES="$PWD/$out" \
    LYONOYL_RELEASE_APP="$app" \
    cargo test -p lyonoyl --lib -- --ignored --exact \
    infrastructure::updates::before_publishing::every_copy_takes_the_release_on_this_disk 2>&1
) || {
  printf '%s\n' "$asked" | tail -40 >&2
  no "A copy would refuse this release, so it is not one to publish."
  exit 1
}
case "$asked" in
  *"test result: ok. 1 passed"*) echo "every copy takes it" ;;
  *)
    printf '%s\n' "$asked" | tail -20 >&2
    no "The check of the release did not run, so nothing is known about it."
    exit 1
    ;;
esac

# The kinds of copy the release has a manifest for, by the folder each is in.
kinds=""
for folder in "$manifests"/*/; do
  folder="${folder%/}"
  kinds="$kinds ${folder##*/}"
done

say "Ready, and nothing is published"
echo "  In this order:"
echo
echo "  1. The files of the release: a GitHub release of v$version holding every file in"
echo "       $out/"
echo "  2. scripts/release/check-published.sh $version, which brings every file back from the site and holds"
echo "     it to the sums made here."
echo "  3. Then the manifests, so that lyonoyl.com answers for updates/v1/<copy>/ with what is in"
echo "       $manifests/<copy>/"
echo "     for each of:$kinds."
echo "     They go last: a manifest out before its files sends every copy after a file that is not"
echo "     there."
echo "  4. scripts/release/check-published.sh $version once more, which says the manifest is out."
