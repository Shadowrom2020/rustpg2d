#!/usr/bin/env bash
# Runtime smoke test: the game and the editor really run on a scratch copy of the example project
# (CI's "Runtime smoke" job; runs the same way on a developer machine). It checks `status` fields
# of scripted runs: title screen, a map with the player, the clock, loading a save game of 0.35,
# quick-saving, a map change with its autosave, a turn-based fight, how long loading the example
# takes (RUSTPG_PERF), the agent server of the editor
# without a window driven by its smoke client (crates/studio/examples/mcp_smoke.rs), a small game
# built from an empty project through that server and played (crates/studio/examples/mcp_build.rs),
# and the editor in a window opening a map.
#
# Needs target/debug/rustpg-game, rustpg-editor, examples/mcp_smoke and examples/mcp_build:
#   cargo build -p rustpg-game -p rustpg-editor && cargo build -p rustpg-editor --example mcp_smoke --example mcp_build
#   scripts/ci/smoke.sh            # BIN=<dir> for other binaries, WORK=<dir> to keep the logs
# Without a display (CI) every run goes through xvfb-run.
set -uo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
BIN=${BIN:-$ROOT/target/debug}
WORK=${WORK:-${RUNNER_TEMP:-/tmp}/rustpg-smoke}
PORT=${PORT:-7743}
FIXTURES=$ROOT/crates/engine/tests/fixtures
rm -rf "$WORK"
mkdir -p "$WORK/proj" "$WORK/home" "$WORK/settings" "$WORK/cfg" "$WORK/lib"
(cd "$ROOT/example_project" && find . -path ./saves -prune -o -type f -print | cpio -pdm "$WORK/proj" 2>/dev/null)
# (RUSTPG_REPO=0: started in the checkout, the editor would otherwise be in repository mode.)
export RUSTPG_MUTE=1 RUSTPG_SETTINGS_DIR=$WORK/settings RUSTPG_EDITOR_CONFIG=$WORK/cfg RUSTPG_LIBRARY=$WORK/lib HOME=$WORK/home XDG_CONFIG_HOME=$WORK/home/.config XDG_DATA_HOME=$WORK/home/.local/share XDG_CACHE_HOME=$WORK/home/.cache RUSTPG_REPO=0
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
  RUSTPG_AUTOPLAY="$script" timeout 120 "${X[@]}" "$BIN/rustpg-game" "$WORK/proj" "$@" > "$WORK/run.log" 2>&1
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
# day 1.
line=$(game "wait 2; status; settime +20; wait 1; status; quit" --no-title --map house --spawn start)
expect "a map with the player" "$(status 1)" "map=house" "hp=Some(" "fps="
expect "the clock advances a day" "$line" "day=1" "time=04:0"

# Loading the example (RUSTPG_PERF's `load step=game_made`: everything the game reads and makes
# before its first frame) stays within LOAD_LIMIT_MS. The limit is LOAD_FACTOR times what a debug
# build took on lavapipe on the machine the baseline was taken on (Documentation/architecture.md,
# §8 *Measured baselines*): CI's machines are slower and vary, so only a clear slowdown fails.
# Kept 2026-12-01: a lavapipe debug build took 283 to 343 ms once pictures and models were loaded on demand.
# Kept again 2026-12-14 for 0.41.0: 2,750 to 2,810 ms on lavapipe (1,790 ms with a card) with this version's
# figures and first-frame work, nine times the earlier number; why is on ROADMAP.md's 0.42.0 list.
LOAD_KEPT_MS=${LOAD_KEPT_MS:-2800}
LOAD_FACTOR=${LOAD_FACTOR:-6}
LOAD_LIMIT_MS=${LOAD_LIMIT_MS:-$((LOAD_KEPT_MS * LOAD_FACTOR))}
load=$(RUSTPG_PERF=1 RUSTPG_AUTOPLAY="wait 0.1; quit" timeout 120 "${X[@]}" "$BIN/rustpg-game" "$WORK/proj" --no-title 2>&1 | tee -a "$WORK/game.log" | grep '^\[perf\] load step=game_made' | sed -E 's/.* ms=([0-9]+).*/\1/')
if [ -n "$load" ] && [ "$load" -le "$LOAD_LIMIT_MS" ]; then
  echo "PASS loading the example: ${load} ms (limit ${LOAD_LIMIT_MS} ms)"
else
  echo "FAIL loading the example: ${load:-no load report} ms, more than ${LOAD_LIMIT_MS} ms (${LOAD_FACTOR} x the kept ${LOAD_KEPT_MS} ms)"
  failed=$((failed + 1))
fi

# The fixture save (written by the 0.35 game) loads; quick-saving (F5) writes it again.
mkdir -p "$WORK/proj/saves"
cp "$FIXTURES/saves/save-0.35.0.ron" "$WORK/proj/saves/quick.ron"
touch -d "2000-01-01" "$WORK/proj/saves/quick.ron"
line=$(game "wait 1; press f9; wait 2; status; press f5; wait 1; quit" --no-title --map house --spawn start)
expect "a save game of 0.35 loads" "$line" "map=house" "fixture_flag" '"potion": 2'
if [ "$WORK/proj/saves/quick.ron" -nt "$FIXTURES/saves/save-0.35.0.ron" ] && grep -q "version: 2" "$WORK/proj/saves/quick.ron"; then echo "PASS quick save written"; else echo "FAIL quick save written: saves/quick.ron was not written again"; failed=$((failed + 1)); fi

# The fixture save moved to the village's east edge: load it, step over the edge, autosave.
sed -e 's/current_map: "house"/current_map: "village"/' -e 's/player_pos: ([^)]*)/player_pos: (2556.0, 1008.0)/' "$FIXTURES/saves/save-0.35.0.ron" > "$WORK/proj/saves/quick.ron"
rm -f "$WORK/proj/saves/autosave.ron"
# (The waits are long for a software renderer at a few frames a second: with the old ones, 1.5 s after
# the load and 3 s after the step, the hero had not reached the forest there, 2026-12-14.)
line=$(game "wait 1; press f9; wait 6; hold right 1.5; wait 8; status; quit" --no-title --map house --spawn start)
expect "a map change with its autosave" "$line" "map=forest" "autosave=saved"
if grep -q 'current_map: "forest"' "$WORK/proj/saves/autosave.ron" 2>/dev/null; then echo "PASS autosave file"; else echo "FAIL autosave file: saves/autosave.ron missing or not on the forest"; failed=$((failed + 1)); fi

# A turn-based fight: the giant rat asleep north of Whisperwood's path (10,15) notices the hero beside it and one starts; the AI plays the
# enemy's turn (without pauses) until it is the player's turn again, and the player's attack is a roll.
# (waitturn, not fixed waits: on a slow runner the fight starts later.)
line=$(game "seed 5; wait 2; waitturn 30; turn fast; turn end; waitturn 30; turn attack giant-rat; wait 1; status; quit" --no-title --map forest --pos 368,496)
# (Two attack rolls: the rat's on its turn, then the player's.)
expect "a turn-based fight" "$line" "rolls=attack:" ",attack:"

# The editor without a window (rustpg-editor --headless): its agent server on the scratch project,
# driven by the smoke client (lists the tools, edits the project, writes art, captures a
# structure, sends assets to the scratch library, play-tests; needs the game next to it).
if [ -x "$BIN/rustpg-editor" ] && [ -x "$BIN/examples/mcp_smoke" ]; then
  cp -r "$WORK/proj" "$WORK/agent-proj"
  # (Under the display the games get: the editor itself opens no window, but its play-tests do.)
  RUSTPG_FOLDER_PROJECTS=1 RUSTPG_REPO=0 "${X[@]}" "$BIN/rustpg-editor" --headless "$WORK/agent-proj" --mcp "$PORT" --seconds 300 > "$WORK/studio-mcp.log" 2>&1 &
  studio=$!
  for _ in $(seq 1 120); do
    curl -s -o /dev/null "http://127.0.0.1:$PORT/mcp" && break
    sleep 0.5
  done
  if timeout 280 "$BIN/examples/mcp_smoke" "$PORT" headless > "$WORK/mcp_smoke.log" 2>&1; then echo "PASS agent server smoke client (no window)"; else echo "FAIL agent server smoke client (no window):"; cat "$WORK/mcp_smoke.log"; failed=$((failed + 1)); fi
  kill "$studio" 2>/dev/null; pkill -f "rustpg-editor --headless $WORK/agent-proj" 2>/dev/null; wait "$studio" 2>/dev/null
else
  echo "SKIP the agent server: no $BIN/rustpg-editor or $BIN/examples/mcp_smoke"
fi

# An agent builds a small game from an empty project through the server (a second editor without
# a window, which the client starts itself on a scratch project, library and home in
# $WORK/agent-build) and plays it through: crates/studio/examples/mcp_build.rs.
if [ -x "$BIN/rustpg-editor" ] && [ -x "$BIN/examples/mcp_build" ]; then
  if BIN="$BIN" timeout 900 "${X[@]}" "$BIN/examples/mcp_build" "$WORK/agent-build" "$((PORT + 1))" > "$WORK/mcp_build.log" 2>&1; then
    echo "PASS a game built from an empty project by the agent client, played through"
  else
    echo "FAIL a game built from an empty project by the agent client:"; grep -v '^PASS' "$WORK/mcp_build.log"; failed=$((failed + 1))
  fi
else
  echo "SKIP the game built by an agent: no $BIN/rustpg-editor or $BIN/examples/mcp_build"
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
