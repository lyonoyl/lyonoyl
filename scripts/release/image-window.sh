#!/usr/bin/env bash
#
# Asks whether Finder can be told to lay out the disk image's window, makes the image again until
# that window is what `src-tauri/tauri.conf.json` asks for, and writes its layout again with nothing
# of the Mac it was laid out on.
#
#     finder_answers
#     made_with_its_window <where the build bundles> <the build, as a command and its arguments>
#     laid_out_again <the image>
#
# Sourced by `scripts/release/macos.sh`, after `scripts/lib/progress.sh`; the trap on EXIT it puts back
# is the release's own, `progress_end $?`. Runs the build, finds the image it made, and has
# `scripts/release/image-window.mjs` read the image's window off the image, attached read-only and out
# of Finder's sight, so that nothing writes a layout into it while it is read. The bundler's script
# stops waiting for Finder as soon as Finder has written any layout, so an image can come out with its
# icons in place and no picture behind them, and the build says nothing of it. Such an image is thrown
# away and made again by the same build, run whole again, which signs and notarizes the application
# again before it makes the image; when the last build allowed makes one too, the release stops and
# says so.
#
# Sets `image` to the image made. A build that fails stops the run as it would without this, and so
# does one that makes no image.
#
# `laid_out_again` writes the window's layout in the image again, as `scripts/release/image-window.mjs`
# says, and reads it back. The image is made writable for that and attached out of Finder's sight,
# so that Finder writes nothing into it while it is open, and then compressed again as the bundler
# compresses it. That makes the image's file anew, without the signature Tauri gave it, so it is
# signed again as Tauri signs it, with the identity the release loaded.

# Builds in all before an image without its window stops the release.
image_tries=3

# Whether Finder answers this terminal, which it does only where macOS lets the terminal control it.
# Finder is asked something it alone knows: AppleScript answers for an application's own name by
# itself, without a word to the application, so that question passes in a terminal that may not.
finder_answers() {
  osascript -e 'tell application "Finder" to get name of startup disk' >/dev/null 2>&1
}

# What reads an image's window.
image_window_reader="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/image-window.mjs"

made_with_its_window() {
  local bundles=$1 try shown
  shift
  for ((try = 1; ; try++)); do
    "$@"

    # Found where this kind of build writes, not assumed: this Mac's own kind under `target/release/`
    # and another under its own name, so one path for every kind points at whichever an earlier
    # build happened to leave behind -- a check that passes on a stale artifact while the new one
    # goes out unexamined. The newest there is the one this build just made, because this build is
    # what made it, and the code it holds is asked about after this as well.
    image=$(find "$bundles" -type f -name '*.dmg' -print0 2>/dev/null \
      | xargs -0 ls -t 2>/dev/null | head -1)
    if [ -z "$image" ]; then
      printf '\033[31m%s\033[0m\n' "The build made no disk image, so there is nothing to release." >&2
      return 1
    fi

    # The trap lets go of the image and its mount point whatever ends the run while it is attached.
    # Each of its steps may fail and the next is still taken: under `set -e` a trap stops at the
    # first command that fails, and `hdiutil detach` fails wherever nothing is attached, as when the
    # attach itself failed.
    image_window_at=$(mktemp -d)
    trap 'progress_end $?; hdiutil detach -quiet "$image_window_at" 2>/dev/null || true; rmdir "$image_window_at" 2>/dev/null || true' EXIT
    if ! hdiutil attach -readonly -nobrowse -noautoopen -mountpoint "$image_window_at" "$image" >/dev/null; then
      printf '\033[31m%s\033[0m\n' "The disk image the build made could not be attached to read its window." >&2
      return 1
    fi
    shown=0
    node "$image_window_reader" "$image_window_at" || shown=$?
    if ! hdiutil detach "$image_window_at" >/dev/null; then
      printf '\033[31m%s\033[0m\n' "The disk image read for its window could not be let go of." >&2
      return 1
    fi
    rmdir "$image_window_at"
    trap 'progress_end $?' EXIT

    if [ "$shown" -eq 0 ]; then return 0; fi
    if [ "$try" -ge "$image_tries" ]; then
      printf '\033[31m%s\033[0m\n' "The disk image's window was not what tauri.conf.json asks for in any of the $image_tries builds, so the release stops here." >&2
      return 1
    fi
    # Thrown away, so that the image found after the next build can only be the one it made.
    rm -f "$image"
    echo "So the disk image is made again: build $((try + 1)) of $image_tries."
  done
}

laid_out_again() {
  local made=$1 written
  # The trap lets go of the image and removes what was made of it whatever ends the run halfway,
  # each step taken whether the one before it failed, as in made_with_its_window.
  image_layout_work=$(mktemp -d)
  trap 'progress_end $?; hdiutil detach -quiet "$image_layout_work/at" 2>/dev/null || true; rm -rf "$image_layout_work" || true' EXIT
  if ! hdiutil convert -quiet "$made" -format UDRW -o "$image_layout_work/writable.dmg"; then
    printf '\033[31m%s\033[0m\n' "The disk image could not be made writable to write its window's layout again." >&2
    return 1
  fi
  mkdir "$image_layout_work/at"
  if ! hdiutil attach -readwrite -nobrowse -noautoopen -mountpoint "$image_layout_work/at" "$image_layout_work/writable.dmg" >/dev/null; then
    printf '\033[31m%s\033[0m\n' "The disk image could not be attached to write its window's layout again." >&2
    return 1
  fi
  written=0
  node "$image_window_reader" --again "$image_layout_work/at" || written=$?
  if ! hdiutil detach "$image_layout_work/at" >/dev/null; then
    printf '\033[31m%s\033[0m\n' "The disk image whose layout was written again could not be let go of." >&2
    return 1
  fi
  # The reader has said why.
  if [ "$written" -ne 0 ]; then return 1; fi
  if ! hdiutil convert -quiet "$image_layout_work/writable.dmg" -format UDZO -imagekey zlib-level=9 -o "$image_layout_work/image.dmg"; then
    printf '\033[31m%s\033[0m\n' "The disk image could not be compressed again once its layout was written." >&2
    return 1
  fi
  mv -f "$image_layout_work/image.dmg" "$made"
  if ! codesign --force --sign "$APPLE_SIGNING_IDENTITY" --timestamp "$made"; then
    printf '\033[31m%s\033[0m\n' "The disk image could not be signed again once its layout was written." >&2
    return 1
  fi
  rm -rf "$image_layout_work"
  trap 'progress_end $?' EXIT
}
