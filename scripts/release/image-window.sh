#!/usr/bin/env bash
#
# Makes the disk image again until its window is what `src-tauri/tauri.conf.json` asks for.
#
#     made_with_its_window <where the build bundles> <the build, as a command and its arguments>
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

# Builds in all before an image without its window stops the release.
image_tries=3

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
    image_window_at=$(mktemp -d)
    trap 'progress_end $?; hdiutil detach -quiet "$image_window_at" 2>/dev/null; rmdir "$image_window_at" 2>/dev/null' EXIT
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
