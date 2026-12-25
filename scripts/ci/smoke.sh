#!/usr/bin/env bash
# Runtime smoke test: the game and the editor really run on a scratch copy of the example project
# (CI's "Runtime smoke" job; runs the same way on a developer machine). It checks `status` fields
# of scripted runs: title screen, a map with the player, the clock, loading a save game of this version,
# quick-saving, a map change with its autosave, a turn-based fight, how long loading the example
# takes (RUSTPG_PERF), a small game built from an empty project through the agent server of the
# editor without a window and played, and that server's other tools walked on it
# (crates/studio/examples/mcp_build.rs with `walk`), and the editor in a window opening a map.
#
# Needs target/debug/rustpg-game, rustpg-editor and examples/mcp_build:
#   cargo build -p rustpg-game -p rustpg-editor -p xtask && cargo build -p rustpg-editor --example mcp_build
#   scripts/ci/smoke.sh            # BIN=<dir> for other binaries, WORK=<dir> to keep the logs
# Without a display (CI) every run goes through xvfb-run. RUSTPG_OFFSCREEN=1280x720 in front of it opens
# no window at all, neither the game's nor the editor's.
set -uo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
BIN=${BIN:-$ROOT/target/debug}
WORK=${WORK:-${RUNNER_TEMP:-/tmp}/rustpg-smoke}
PORT=${PORT:-7743}
FIXTURES=$ROOT/crates/engine/tests/fixtures
rm -rf "$WORK"
mkdir -p "$WORK/proj" "$WORK/home" "$WORK/settings" "$WORK/cfg" "$WORK/lib"
"$ROOT/scripts/fill-example.sh" || exit 1
(cd "$ROOT/example_project" && find . -path ./saves -prune -o -type f -print | cpio -pdm "$WORK/proj" 2>/dev/null)
# (RUSTPG_REPO=0: started in the checkout, the editor would otherwise be in repository mode.)
export RUSTPG_MUTE=1 RUSTPG_SETTINGS_DIR=$WORK/settings RUSTPG_EDITOR_CONFIG=$WORK/cfg RUSTPG_LIBRARY=$WORK/lib HOME=$WORK/home XDG_CONFIG_HOME=$WORK/home/.config XDG_DATA_HOME=$WORK/home/.local/share XDG_CACHE_HOME=$WORK/home/.cache RUSTPG_REPO=0
# (A field of the kept save that nothing reads any more is an error here, not passed over.)
export RUSTPG_STRICT_SAVES=1
if [ -z "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ] && command -v xvfb-run >/dev/null; then
  X=(xvfb-run -a -s "-screen 0 1280x720x24")
  # No graphics card under Xvfb: the software renderer (lavapipe) is fine for a test.
  export RUSTPG_ALLOW_SOFTWARE=1
else
  X=()
fi
failed=0
# game SCRIPT ARGS... : runs the game with an autoplay script; prints its last [autoplay] line
# (its exit code in $WORK/exit, its output in $WORK/run.log).
game() {
  local script=$1; shift
  RUSTPG_AUTOPLAY="$script" timeout 240 "${X[@]}" "$BIN/rustpg-game" "$WORK/proj" "$@" > "$WORK/run.log" 2>&1
  echo $? > "$WORK/exit"
  cat "$WORK/run.log" >> "$WORK/game.log"
  grep '^\[autoplay\]' "$WORK/run.log" | tail -1
}
# status N : the Nth [autoplay] line of the last run.
status() {
  grep '^\[autoplay\]' "$WORK/run.log" | sed -n "$1p"
}
# expect NAME LINE PATTERN... : every pattern must occur in the line.
expect() {
  local name=$1 line=$2; shift 2
  for pat in "$@"; do
    if ! grep -qF -- "$pat" <<<"$line"; then
      echo "FAIL $name: no '$pat' in: ${line:0:300}"
      failed=$((failed + 1))
      return
    fi
  done
  echo "PASS $name"
}

# The title screen; quitting there ends the game with exit code 0 (a crash while closing, e.g.
# freeing fonts after the graphics context, would show here as 139).
line=$(game "wait 2; status; quit")
expect "title screen" "$line" "menu=title"
if [ "$(cat "$WORK/exit")" = 0 ]; then
  echo "PASS the game quits cleanly"
else
  echo "FAIL the game quits cleanly: exit code $(cat "$WORK/exit")"
  failed=$((failed + 1))
fi

# A map with the player; a new game starts on day 0 at 08:00, twenty hours later it is 04:00 of
# day 1. The same start is the load measurement: RUSTPG_PERF's `load step=game_made` (everything the
# game reads and makes before its first frame) stays within LOAD_LIMIT_MS. The limit is LOAD_FACTOR times
# what a debug build took on lavapipe on the machine the baseline was taken on (Documentation/architecture.md,
# §8 *Measured baselines*): CI's machines are slower and vary, so only a clear slowdown fails.
# Kept 2026-12-01: a lavapipe debug build took 283 to 343 ms once pictures and models were loaded on demand.
# Kept again 2026-12-14 for 0.41.0: 2,750 to 2,810 ms on lavapipe (1,790 ms with a card) with this version's
# figures and first-frame work, nine times the earlier number; why is on ROADMAP.md's 0.42.0 list.
LOAD_KEPT_MS=${LOAD_KEPT_MS:-2800}
LOAD_FACTOR=${LOAD_FACTOR:-6}
LOAD_LIMIT_MS=${LOAD_LIMIT_MS:-$((LOAD_KEPT_MS * LOAD_FACTOR))}
line=$(RUSTPG_PERF=1 game "wait 2; status; settime +20; wait 1; status; quit" --no-title --map house --spawn start)
expect "a map with the player" "$(status 1)" "map=house" "hp=Some(" "fps="
expect "the clock advances a day" "$line" "day=1" "time=04:0"
load=$(grep '^\[perf\] load step=game_made' "$WORK/run.log" | head -1 | sed -E 's/.* ms=([0-9]+).*/\1/')
if [ -n "$load" ] && [ "$load" -le "$LOAD_LIMIT_MS" ]; then
  echo "PASS loading the example: ${load} ms (limit ${LOAD_LIMIT_MS} ms)"
else
  echo "FAIL loading the example: ${load:-no load report} ms, more than ${LOAD_LIMIT_MS} ms (${LOAD_FACTOR} x the kept ${LOAD_KEPT_MS} ms)"
  failed=$((failed + 1))
fi

# The fixture save (a quick save of this version's game) loads, moved to the village's east edge (the hero is put
# there by editing the file: its flags and items stay); the hero steps over the edge (a map change with
# its autosave); quick-saving (F5) writes the file again. One start of the game for the three.
# (The script waits for the maps themselves, `waitmap`: fixed waits were too short on CI's software renderer
# whenever its machine was slow: 6 s after the load and 8 s after the step at 2 to 3 frames a second, 2026-12-18.)
mkdir -p "$WORK/proj/saves"
sed -e 's/^        map: "house"/        map: "village"/' -e 's/^        pos: ([^)]*)/        pos: (2524.0, 1008.0)/' "$FIXTURES/saves/save-current.ron" > "$WORK/proj/saves/quick.ron"
touch -d "2000-01-01" "$WORK/proj/saves/quick.ron"
rm -f "$WORK/proj/saves/autosave.ron"
line=$(game "wait 1; press f9; waitmap village 90; wait 1; status; keydown right; waitmap forest 90; keyup right; wait 2; status; press f5; wait 1; quit" --no-title --map house --spawn start)
expect "a save game loads" "$(status 1)" "map=village" "fixture_flag" '"potion": 2'
expect "a map change with its autosave" "$(status 2)" "map=forest" "autosave=saved"
if grep -q '^        map: "forest"' "$WORK/proj/saves/autosave.ron" 2>/dev/null; then echo "PASS autosave file"; else echo "FAIL autosave file: saves/autosave.ron missing or not on the forest"; failed=$((failed + 1)); fi
if [ "$WORK/proj/saves/quick.ron" -nt "$FIXTURES/saves/save-current.ron" ] && grep -q "version: 4" "$WORK/proj/saves/quick.ron"; then echo "PASS quick save written"; else echo "FAIL quick save written: saves/quick.ron was not written again"; failed=$((failed + 1)); fi

# A turn-based fight: the giant rat asleep north of Whisperwood's path (10,15) notices the hero beside it and one starts; the AI plays the
# enemy's turn (without pauses) until it is the player's turn again, and the player's attack is a roll.
# (waitturn, not fixed waits: on a slow runner the fight starts later.)
line=$(game "seed 5; wait 2; waitturn 30; turn fast; turn end; waitturn 30; turn attack giant-rat; wait 1; status; quit" --no-title --map forest --pos 368,496)
# (Two attack rolls: the rat's on its turn, then the player's.)
expect "a turn-based fight" "$line" "rolls=attack:" ",attack:"

# An agent builds a small game from an empty project through the editor's agent server (an editor
# without a window, which the client starts itself on a scratch project, library and home in
# $WORK/agent-build) and plays it through, then walks the server's other tools on that game (reads
# and paints its map, writes art, captures a structure, sends assets to the scratch library, shares
# and installs a pack; `walk`, what mcp_smoke asks of the example: one editor started for both):
# crates/studio/examples/mcp_build.rs.
if [ -x "$BIN/rustpg-editor" ] && [ -x "$BIN/examples/mcp_build" ]; then
  BIN="$BIN" timeout 900 "${X[@]}" "$BIN/examples/mcp_build" "$WORK/agent-build" "$((PORT + 1))" walk > "$WORK/mcp_build.log" 2>&1
  built=$?
  # (The lines before the walk's mark are the game's, those after it the walk's.)
  if ! sed '/(the tool walk)/,$d' "$WORK/mcp_build.log" | grep -q '^FAIL' && grep -q 'built and played in' "$WORK/mcp_build.log"; then
    echo "PASS a game built from an empty project by the agent client, played through"
  else
    echo "FAIL a game built from an empty project by the agent client:"; sed '/(the tool walk)/,$d' "$WORK/mcp_build.log" | grep -v '^PASS'; failed=$((failed + 1))
  fi
  if [ "$built" = 0 ] && grep -q '(the tool walk: all checks passed)' "$WORK/mcp_build.log"; then
    echo "PASS agent server smoke client (no window)"
  else
    echo "FAIL agent server smoke client (no window):"; sed -n '/(the tool walk)/,$p' "$WORK/mcp_build.log" | grep -v '^PASS'; failed=$((failed + 1))
  fi
else
  echo "SKIP the agent server and the game built by an agent: no $BIN/rustpg-editor or $BIN/examples/mcp_build"
fi

# The new editor in a window: it opens the scratch project (a folder: converted into a project file
# beside it, which it works on), opens a map, and quits cleanly when its script says so.
if [ -x "$BIN/rustpg-editor" ]; then
  out=$(RUSTPG_STUDIO_SCRIPT="wait 2; map.open village; wait 1; status; quit" timeout 120 "${X[@]}" "$BIN/rustpg-editor" "$WORK/proj" 2>&1; echo "[exit] $?")
  printf '%s\n' "$out" >> "$WORK/studio.log"
  line=$(grep '^\[status\]' <<<"$out" | tail -1)
  expect "the editor opens a map" "$line" "project=R(ust)PG_example" "focus=map:village" "map=village"
  expect "the editor quits cleanly" "$(grep '^\[exit\]' <<<"$out")" "[exit] 0"
  if [ -s "$WORK/proj.rpgproject" ]; then echo "PASS the folder becomes a project file"; else echo "FAIL the folder becomes a project file: no $WORK/proj.rpgproject"; failed=$((failed + 1)); fi
else
  echo "SKIP the editor in a window: no $BIN/rustpg-editor"
fi

if [ "$failed" -gt 0 ]; then
  echo "$failed check(s) failed (logs in $WORK)"
  exit 1
fi
echo "all smoke checks passed"
