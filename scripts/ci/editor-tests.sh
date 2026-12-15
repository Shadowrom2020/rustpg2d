#!/usr/bin/env bash
# The editor's own tests (the unit tests of crates/studio), each in a process of its own, one after
# the other.
#
# Why not `cargo test -p rustpg-editor`: a test that draws loads the example project with every
# model, and on a software renderer (CI) a texture on "the card" is main memory too. One such test
# holds about 6 GB there (measured 2026-12-14), and one process running them all does not give the
# memory back between them: it passed 16 GB, the runner's whole memory, and the runner was shut
# down. A process a test ends with the test. The tests' names and results are printed as cargo
# prints them.
#
#   scripts/ci/editor-tests.sh            builds the test binary (cargo test --no-run) and runs it
#   EDITOR_TESTS_BIN=<file> ...           runs that test binary (already built)
#   EDITOR_TESTS_FILTER=<text> ...        only the tests whose name holds the text
set -uo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
bin=${EDITOR_TESTS_BIN:-}
if [ -z "$bin" ]; then
  bin=$(cd "$root" && cargo test -p rustpg-editor --locked --no-run --message-format=json 2>/dev/null \
    | jq -r 'select(.reason == "compiler-artifact" and .profile.test == true and .target.name == "rustpg-editor" and .executable != null) | .executable' | tail -1)
fi
if [ -z "$bin" ] || [ ! -x "$bin" ]; then
  echo "editor-tests: no test binary of rustpg-editor (${bin:-none found})" >&2
  exit 2
fi
# (cargo runs a package's tests in the package's folder: the kept pictures are found from there.)
cd "$root/crates/studio" || exit 2
names=$("$bin" --list --format terse 2>/dev/null | sed -n 's/: test$//p' | grep -F -- "${EDITOR_TESTS_FILTER:-}")
total=$(printf '%s\n' "$names" | grep -c .)
if [ "$total" -eq 0 ]; then
  echo "editor-tests: the test binary lists no test" >&2
  exit 2
fi
log=$(mktemp)
passed=0
failed=()
start=$(date +%s)
while IFS= read -r name; do
  if "$bin" --exact "$name" --test-threads 1 > "$log" 2>&1; then
    passed=$((passed + 1))
    echo "test $name ... ok"
    # (What a comparison of pictures says: `[golden] NAME: ...`, as `--nocapture` would show.)
    grep -a '^\[golden\]' "$log" || true
  else
    code=$?
    failed+=("$name")
    echo "test $name ... FAILED (exit $code)"
    cat "$log"
  fi
done <<< "$names"
rm -f "$log"
echo
if [ ${#failed[@]} -gt 0 ]; then
  echo "failures:"
  printf '    %s\n' "${failed[@]}"
  echo
fi
echo "editor tests: $passed passed; ${#failed[@]} failed; of $total, each in its own process, in $(( $(date +%s) - start )) s"
[ ${#failed[@]} -eq 0 ]
