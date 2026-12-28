#!/bin/sh
# Puts the starter library's files that example_project uses in place (crates/checkout): git keeps them only once, in
# assets/starter_library. Every script that copies or reads example_project calls this first; it takes a moment when
# everything is there. A built xtask does it when there is one (a run with a scratch HOME has no cargo), else cargo.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
for x in "$root/target/debug/xtask" "$root/target/release/xtask"; do
  # (One built before it knew the task fails: the next one, or cargo, does it and says what is wrong.)
  if [ -x "$x" ] && "$x" fill-example "$root" 2>/dev/null; then exit 0; fi
done
cd "$root" && exec cargo xtask fill-example "$root"
