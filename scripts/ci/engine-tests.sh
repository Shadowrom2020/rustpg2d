#!/usr/bin/env bash
# The engine's tests as CI runs them: its unit tests, every test binary of crates/engine/tests but
# `play`, its doc tests, and of `play` (each test a game in a process of its own) only the tests
# named in scripts/ci/play-tests.txt.
#
# Why not `cargo test -p rustpg-engine`: the 77 play tests of 2026-12-14 took 75 minutes on CI's software
# renderer (there are 233 on 2026-12-26); the list keeps the ones that show what only that machine does. All of them run in the
# checks before merging, on a machine with a graphics card (AGENTS.md).
#
#   scripts/ci/engine-tests.sh            what CI runs
#   PLAY_TESTS=all scripts/ci/engine-tests.sh   every play test (a release, a doubt)
#   PLAY_TESTS_LIST=FILE scripts/ci/engine-tests.sh   another list (trying the script itself)
# Extra arguments go to cargo (e.g. --config ...). The environment is cargo test's own
# (RUSTPG_GPU_TESTS, RUSTPG_ALLOW_SOFTWARE, RUSTPG_PLAY_TESTS = games at once).
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"
list=${PLAY_TESTS_LIST:-scripts/ci/play-tests.txt}

# Every test binary but `play`: a new file in crates/engine/tests is run without being named here.
others=()
for f in crates/engine/tests/*.rs; do
  others+=(--test "$(basename "$f" .rs)")
done
cargo test -p rustpg-engine --locked "$@" --lib "${others[@]}"
cargo test -p rustpg-engine --locked "$@" --doc

if [ "${PLAY_TESTS:-}" = all ]; then
  cargo test -p rustpg-engine --locked "$@" --test play
  exit 0
fi
mapfile -t names < <(grep -v '^[[:space:]]*#' "$list" | sed 's/[[:space:]]*$//' | grep .)
if [ ${#names[@]} -eq 0 ]; then
  echo "engine-tests: $list names no test" >&2
  exit 2
fi
# (A name the binary doesn't know would only run fewer tests: counted below.)
out=$(mktemp)
status=0
cargo test -p rustpg-engine --locked "$@" --test play -- --exact "${names[@]}" 2>&1 | tee "$out" || status=$?
ran=$(grep -a -E '^test result:' "$out" | tail -1 | sed -E 's/.* ([0-9]+) passed; ([0-9]+) failed.*/\1 \2/')
rm -f "$out"
read -r passed failed <<< "${ran:-0 0}"
if [ "$status" -ne 0 ]; then
  exit "$status"
fi
if [ $((passed + failed)) -ne ${#names[@]} ]; then
  echo "engine-tests: $list names ${#names[@]} tests, the play binary ran $((passed + failed)): a name there is no test's (renamed or removed?)" >&2
  exit 1
fi
echo "engine-tests: the ${#names[@]} play tests of $list passed (PLAY_TESTS=all runs all of them)"
