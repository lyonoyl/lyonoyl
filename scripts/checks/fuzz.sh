#!/usr/bin/env bash
# The fuzzer: made-up messages, their markup alone, their beginnings as the list reads them, and
# links, by the million, handed to the code that reads what a stranger wrote. Each of the four
# readings runs for as many minutes as the first argument says, fifteen unless told, on every core
# but one, and starts from messages of the corpus or from short examples, and from what the runs
# before it kept.
#
#     scripts/checks/fuzz.sh              # an hour, fifteen minutes for each reading
#     scripts/checks/fuzz.sh 120          # a night
#     scripts/checks/fuzz.sh 120 markup   # one reading alone, the one a run on GitHub named
#
# It says whether something was found, never what: a message that breaks a reader is a hostile
# message ready to send, and a run on GitHub is read by anybody. The message is in
# tests/fuzz/artifacts/ on the machine that ran it, and what the reader said is in target/fuzz/.
# git ignores both.
set -euo pipefail
cd "$(dirname "$0")/../.."

minutes=${1:-15}
case $minutes in
  '' | *[!0-9]* | 0*) echo "How many minutes for each reading, as a whole number, not: $minutes" >&2; exit 2 ;;
esac
case ${2:-all} in
  all) readings=(message markup listing link) ;;
  message | markup | listing | link) readings=("$2") ;;
  *) echo "The readings are message, markup, listing, and link, not: $2" >&2; exit 2 ;;
esac

if ! cargo fuzz --version >/dev/null 2>&1; then
  echo "cargo-fuzz is missing: cargo install cargo-fuzz --locked --version 0.13.2" >&2
  exit 1
fi

# Awake for as long as this runs. The minutes are the clock's, so a Mac that slept through them would
# say that nothing was found without having looked. `caffeinate` holds sleep off until this process
# ends, however it ends. It is part of macOS; Linux runs this without it.
if [ "$(uname -s)" = Darwin ]; then
  caffeinate -i -s -w $$ &
fi

cores=$(getconf _NPROCESSORS_ONLN)
workers=$((cores > 2 ? cores - 1 : 1))
logs=target/fuzz
mkdir -p "$logs"

# The pinned toolchain and no sanitizer: the memory checks need a nightly compiler, and look for
# faults safe Rust cannot make.
fuzz() { cargo fuzz "$1" --fuzz-dir tests/fuzz --sanitizer none "${@:2}"; }

echo "Building the fuzzer"
if ! fuzz build >"$logs/build.log" 2>&1; then
  tail -n 40 "$logs/build.log" >&2
  exit 1
fi

# Every example of a link in text, in a file of its own: the fuzzer starts from files.
links=$logs/links
mkdir -p "$links"
node -e '
  const { readFileSync, writeFileSync } = require("node:fs");
  const [examples, folder] = process.argv.slice(1);
  JSON.parse(readFileSync(examples, "utf8")).cases.forEach(({ text }, at) => writeFileSync(`${folder}/${at}`, text));
' tests/fixtures/links-in-text.json "$links"

found=0
for reading in "${readings[@]}"; do
  # What is made up goes into the first folder, and the second is only read.
  kept=tests/fuzz/corpus/$reading
  broke=tests/fuzz/artifacts/$reading
  case $reading in
    # Short pages, each about one thing: whole messages are read slower, and most of what they hold is
    # not markup.
    markup) from=tests/fuzz/examples ;;
    link) from=$links ;;
    *) from=tests/fixtures/eml ;;
  esac
  mkdir -p "$kept" "$broke"

  echo "$reading: $minutes min on $workers cores"
  # Ten seconds for one message, twice what the application gives it: longer is a finding, and so is
  # a message that takes 2 GB. In several processes at once libFuzzer passes both over unless told
  # not to. How such a run ended does not say whether something was found: on macOS it ends as a run
  # that found nothing, and on any system it passes over a file it started from. Each finding is
  # written down all the same, so what was written down is asked for as well.
  touch "$logs/$reading.begun"
  ended=0
  fuzz run "$reading" "$kept" "$from" -- \
    -dict=tests/fuzz/words.dict -max_len=16384 -timeout=10 -rss_limit_mb=2048 \
    -ignore_timeouts=0 -ignore_ooms=0 \
    -max_total_time=$((minutes * 60)) -fork="$workers" >"$logs/$reading.log" 2>&1 || ended=$?
  if [ "$ended" = 0 ] && [ -z "$(find "$broke" -type f -newer "$logs/$reading.begun")" ]; then
    echo "$reading: nothing found"
  else
    echo "$reading: FOUND SOMETHING. The message is in $broke/, and what the reader said in $logs/$reading.log"
    found=1
  fi
done

exit "$found"
