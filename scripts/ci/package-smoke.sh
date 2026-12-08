#!/usr/bin/env bash
# Smoke run of a release's packages: the game and the editor as they were packaged really start on
# this machine, a map draws and `status` prints. One script for the three platforms of CI's
# release checks (bash: Linux, macOS, and Git Bash on Windows):
#   - Packages (Linux): the binaries out of the AppImage, under Xvfb (.github/actions/packages);
#   - Windows package: the Windows zip unpacked on windows-latest (ci.yml);
#   - macOS package: the signed app on macos-latest (ci.yml);
#   - Web game: the editor out of the AppImage exports the example for the web, a headless Chrome
#     plays it (ci.yml).
# What it checks (sections, CHECKS="game editor web", default "game editor"):
#   game    the title screen (`status`: menu=title) and a clean exit (code 0); a map entered
#           (--no-title --map house: map=house, hp=Some(), its picture (`shot`) not one colour;
#   editor  the agent server without a window (--headless --mcp): initialize, the tools, a picture
#           of the village drawn off screen (screenshot_map) not one colour; the editor's window
#           (RUSTPG_STUDIO_SCRIPT) opening the village: status focus=map:village, its picture not
#           one colour, a clean exit;
#   web     the editor's Publishing page exports the example for the web, a local web server serves
#           it, BROWSER (Chrome / Chromium / Brave, headless, SwiftShader's WebGL) opens it with
#           ?autoplay=: the status line (menu=title) and the picture from the browser console.
# Every run has a time limit (LIMIT seconds): a window that hangs (on Windows a panic waits in a
# message box) fails instead of holding the runner.
#
#   GAME=<game binary> EDITOR=<editor binary> EXAMPLE=<example_project> scripts/ci/package-smoke.sh
#   WORK=<dir> (logs and pictures kept there), PORT (the agent server's, default 7745; the web
#   server takes PORT+1), LIMIT (seconds per run, default 240), BROWSER (for CHECKS=web).
# Needs curl and Python 3 (reads the pictures; standard library only). Prints PASS / FAIL lines as
# smoke.sh does and exits with 1 when a check failed.
# Without a graphics card set RUSTPG_ALLOW_SOFTWARE=1 (a software renderer is refused otherwise:
# players get a message, never a slow game): Xvfb on Linux (set here), WARP on Windows' runners.
# (Written for bash 3.2 too, macOS's own: an empty array is expanded as ${X[@]+"${X[@]}"}.)
set -uo pipefail
GAME=${GAME:-}
EDITOR=${EDITOR:-}
EXAMPLE=${EXAMPLE:-}
CHECKS=${CHECKS:-game editor}
PORT=${PORT:-7745}
LIMIT=${LIMIT:-240}
WORK=${WORK:-${RUNNER_TEMP:-${TMPDIR:-/tmp}}/rustpg-package-smoke}

win=
case "$(uname -s)" in MINGW* | MSYS* | CYGWIN*) win=1 ;; esac
# A path as the programs take it: on Windows D:/a/... (both Git Bash and the programs read it);
# no automatic conversion of arguments that look like paths.
native() { if [ -n "$win" ]; then cygpath -m "$1"; else printf '%s' "$1"; fi; }
if [ -n "$win" ]; then export MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*'; fi

failed=0
fail() {
  echo "FAIL $*"
  failed=$((failed + 1))
}
want() { case " $CHECKS " in *" $1 "*) return 0 ;; esac; return 1; }

[ -n "$EXAMPLE" ] && [ -f "$EXAMPLE/project.ron" ] || { echo "FAIL no example project: EXAMPLE=$EXAMPLE"; exit 1; }
PY=
for p in python3 python; do
  if command -v "$p" > /dev/null && "$p" -c 'import sys; assert sys.version_info >= (3, 6)' 2> /dev/null; then PY=$p; break; fi
done
[ -n "$PY" ] || { echo "FAIL no Python 3 to read the pictures with"; exit 1; }

rm -rf "$WORK"
mkdir -p "$WORK"
WORK=$(native "$(cd "$WORK" && pwd)")
EXAMPLE=$(native "$EXAMPLE")
mkdir -p "$WORK/home" "$WORK/settings" "$WORK/cfg" "$WORK/lib"
cp -R "$EXAMPLE" "$WORK/proj"
rm -rf "$WORK/proj/saves"
# The picture check (picture below): a PNG's pixels, standard library only.
cat > "$WORK/picture.py" << 'EOF'
import struct, sys, zlib
from collections import Counter
path = sys.argv[1]
data = open(path, 'rb').read()
if data[:8] != b'\x89PNG\r\n\x1a\n':
    sys.exit('not a PNG')
pos, idat, plte = 8, b'', None
while pos < len(data):
    n, kind = struct.unpack('>I4s', data[pos:pos + 8])
    body = data[pos + 8:pos + 8 + n]
    if kind == b'IHDR':
        w, h, depth, ctype, _, _, interlace = struct.unpack('>IIBBBBB', body)
    elif kind == b'PLTE':
        plte = body
    elif kind == b'IDAT':
        idat += body
    pos += 12 + n
channels = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}.get(ctype)
if depth != 8 or interlace or channels is None:
    sys.exit('a PNG this check does not read (depth %d, colour type %d, interlace %d)' % (depth, ctype, interlace))
raw, stride = zlib.decompress(idat), w * channels
prev, colours, i = bytearray(stride), Counter(), 0
for y in range(h):
    f, line = raw[i], bytearray(raw[i + 1:i + 1 + stride])
    i += 1 + stride
    for x in range(stride):
        a = line[x - channels] if x >= channels else 0
        b = prev[x]
        c = prev[x - channels] if x >= channels else 0
        if f == 1: line[x] = (line[x] + a) & 255
        elif f == 2: line[x] = (line[x] + b) & 255
        elif f == 3: line[x] = (line[x] + (a + b) // 2) & 255
        elif f == 4:
            p = a + b - c
            pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
            line[x] = (line[x] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
    prev = line
    for x in range(0, stride, channels * 3):
        colours[bytes(line[x:x + channels])] += 1
total = sum(colours.values())
top = colours.most_common(1)[0][1] / total
print('%dx%d, %d colours, the commonest on %.1f %% of the pixels' % (w, h, len(colours), top * 100))
sys.exit(0 if len(colours) >= 8 and top <= 0.97 else 1)
EOF
# Scratch settings, editor configuration and asset library; RUSTPG_REPO=0: never the repository's
# example or starter library. HOME too where the programs read it (not on Windows).
export RUSTPG_MUTE=1 RUSTPG_SETTINGS_DIR=$WORK/settings RUSTPG_EDITOR_CONFIG=$WORK/cfg RUSTPG_LIBRARY=$WORK/lib RUSTPG_REPO=0 RUSTPG_FOLDER_PROJECTS=1
# What the game draws with ([gfx] line in the logs).
export RUSTPG_GFX_INFO=1
[ -z "$win" ] && export HOME=$WORK/home XDG_CONFIG_HOME=$WORK/home/.config XDG_DATA_HOME=$WORK/home/.local/share XDG_CACHE_HOME=$WORK/home/.cache

X=()
if [ "$(uname -s)" = Linux ] && [ -z "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ] && command -v xvfb-run > /dev/null; then
  X=(xvfb-run -a -s "-screen 0 1280x720x24")
  # No graphics card under Xvfb: the software renderer (lavapipe) is fine for a test.
  export RUSTPG_ALLOW_SOFTWARE=1
fi
echo "package smoke on $(uname -s) $(uname -m): checks [$CHECKS], work in $WORK${RUSTPG_ALLOW_SOFTWARE:+, software renderers allowed}"

# limit SECS COMMAND...: runs COMMAND, stopped after SECS (exit code 124 or above 128): GNU timeout
# on Linux and in Git Bash, Perl's alarm on macOS (no timeout there), else a watchdog.
limit() {
  local secs=$1 pid dog code
  shift
  if timeout --version > /dev/null 2>&1; then
    timeout -k 10 "$secs" "$@"
  elif [ -z "$win" ] && command -v perl > /dev/null; then
    # (The command in a process group of its own, stopped whole at the limit or when this is
    # stopped: what it started can't keep the output's pipe open.)
    perl -e '$s = shift @ARGV; $pid = fork; die "fork: $!\n" unless defined $pid;
      if (!$pid) { setpgrp(0, 0); exec {$ARGV[0]} @ARGV or die "exec $ARGV[0]: $!\n" }
      sub stop { kill "TERM", -$pid; sleep 3; kill "KILL", -$pid; exit $_[0] }
      $SIG{ALRM} = sub { stop(142) }; $SIG{TERM} = sub { stop(143) }; alarm $s;
      waitpid($pid, 0); exit($? & 127 ? 128 + ($? & 127) : $? >> 8)' "$secs" "$@"
  else
    "$@" &
    pid=$!
    (sleep "$secs"; kill "$pid"; sleep 10; kill -9 "$pid") > /dev/null 2>&1 &
    dog=$!
    wait "$pid"
    code=$?
    kill "$dog" 2> /dev/null
    return $code
  fi
}

# expect NAME LINE PATTERN... : every pattern must occur in the line.
expect() {
  local name=$1 line=$2
  shift 2
  for pat in "$@"; do
    if ! grep -qF -- "$pat" <<< "$line"; then
      fail "$name: no '$pat' in: ${line:0:400}"
      return 1
    fi
  done
  echo "PASS $name"
}

# picture NAME FILE: a PNG that is not one colour (at least 8 colours, none on more than 97 % of
# the pixels: a black, white or cleared window fails).
picture() {
  local name=$1 file=$2 said
  if [ ! -s "$file" ]; then
    fail "$name: no picture was written ($file)"
    return
  fi
  if said=$("$PY" "$WORK/picture.py" "$file" 2>&1); then
    echo "PASS $name ($said)"
  else
    fail "$name: $file: ${said:-not read}"
  fi
}

# ---------------------------------------------------------------- the game
if want game; then
  if [ -z "$GAME" ]; then
    fail "the game: no GAME given"
  else
    GAME=$(native "$GAME")
    # game LOG SCRIPT ARGS...: runs the game on the scratch copy; its output (and "[exit] CODE") to LOG.
    game() {
      local log=$1 script=$2
      shift 2
      (RUSTPG_AUTOPLAY="$script" limit "$LIMIT" ${X[@]+"${X[@]}"} "$GAME" "$WORK/proj" "$@" 2>&1; echo "[exit] $?") | tr -d '\r' > "$log"
    }
    game "$WORK/game-title.log" "wait 2; status; quit"
    grep '^\[gfx\]' "$WORK/game-title.log" | head -1
    expect "the game's title screen" "$(grep '^\[autoplay\]' "$WORK/game-title.log" | tail -1)" "menu=title" || tail -20 "$WORK/game-title.log"
    expect "the game quits cleanly" "$(grep '^\[exit\]' "$WORK/game-title.log")" "[exit] 0"
    game "$WORK/game-map.log" "wait 6; status; shot $WORK/game-map.png; wait 2; quit" --no-title --map house --spawn start
    expect "the game on a map" "$(grep '^\[autoplay\]' "$WORK/game-map.log" | tail -1)" "map=house" "hp=Some(" || tail -20 "$WORK/game-map.log"
    picture "the game's picture of the map" "$WORK/game-map.png"
  fi
fi

# ---------------------------------------------------------------- the editor
# mcp JSON: one request to the agent server (the session's id once there is one); the answer.
mcp() {
  curl -s -m 120 "http://127.0.0.1:$PORT/mcp" -X POST -H 'Content-Type: application/json' -H 'Accept: application/json, text/event-stream' ${SID:+-H "Mcp-Session-Id: $SID"} -d "$1"
}
if want editor; then
  if [ -z "$EDITOR" ]; then
    fail "the editor: no EDITOR given"
  else
    EDITOR=$(native "$EDITOR")
    # The agent server without a window, on a copy of its own.
    cp -R "$WORK/proj" "$WORK/agent-proj"
    limit "$LIMIT" "$EDITOR" --headless "$WORK/agent-proj" --mcp "$PORT" --seconds $((LIMIT - 20)) > "$WORK/editor-agent.log" 2>&1 &
    agent=$!
    SID=
    for _ in $(seq 1 90); do
      curl -s -m 2 -D "$WORK/mcp-headers.txt" -o "$WORK/mcp-init.txt" "http://127.0.0.1:$PORT/mcp" -X POST -H 'Content-Type: application/json' -H 'Accept: application/json, text/event-stream' \
        -d '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"package-smoke","version":"0"}}}' && break
      sleep 1
    done
    if grep -q '"serverInfo":{"name":"rustpg-editor"' "$WORK/mcp-init.txt" 2> /dev/null; then
      echo "PASS the editor's agent server answers"
      SID=$(grep -i '^mcp-session-id:' "$WORK/mcp-headers.txt" | tr -d '\r' | cut -d' ' -f2)
      mcp '{"jsonrpc":"2.0","method":"notifications/initialized"}' > /dev/null
      mcp '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}' > "$WORK/mcp-tools.txt"
      if grep -q '"name":"get_map"' "$WORK/mcp-tools.txt"; then echo "PASS the agent server's tools"; else fail "the agent server's tools: no get_map in $(head -c 300 "$WORK/mcp-tools.txt")"; fi
      # A picture of the village drawn off screen (a graphics device without a window).
      mcp '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"screenshot_map","arguments":{"map":"village","x":24,"y":16,"w":20,"h":14}}}' > "$WORK/mcp-shot.txt"
      if "$PY" - "$WORK/mcp-shot.txt" "$WORK/editor-agent-map.png" << 'EOF'
import base64, json, sys
text = open(sys.argv[1], encoding='utf-8', errors='replace').read()
# Plain JSON, or server-sent events whose data lines hold it.
bodies = [l[5:].strip() for l in text.splitlines() if l.startswith('data:')] or [text]
for b in bodies:
    try:
        content = json.loads(b)['result']['content']
    except (ValueError, KeyError, TypeError):
        continue
    for c in content:
        if c.get('type') == 'image':
            open(sys.argv[2], 'wb').write(base64.b64decode(c['data']))
            sys.exit(0)
sys.exit(1)
EOF
      then
        picture "the agent server's picture of the village (off screen)" "$WORK/editor-agent-map.png"
      else
        fail "the agent server's picture of the village: no picture in $(head -c 400 "$WORK/mcp-shot.txt")"
      fi
    else
      fail "the editor's agent server answers: no serverInfo (log $WORK/editor-agent.log)"
      tail -20 "$WORK/editor-agent.log"
    fi
    kill "$agent" 2> /dev/null
    wait "$agent" 2> /dev/null
    grep -m1 '^\[studio\] pictures' "$WORK/editor-agent.log"

    # The editor's window: the scratch project, the village's map, a picture of the window.
    # (The picture is taken with the next frame, which a software renderer may need seconds for: Windows' runner once quit before it.)
    (RUSTPG_STUDIO_SCRIPT="wait 3; map.open village; wait 2; status; shot $WORK/editor-window.png; wait 10; quit" limit "$LIMIT" ${X[@]+"${X[@]}"} "$EDITOR" "$WORK/proj" 2>&1; echo "[exit] $?") | tr -d '\r' > "$WORK/editor-window.log"
    expect "the editor's window opens a map" "$(grep '^\[status\]' "$WORK/editor-window.log" | tail -1)" "focus=map:village" "map=village" || tail -20 "$WORK/editor-window.log"
    picture "the editor's window" "$WORK/editor-window.png"
    expect "the editor quits cleanly" "$(grep '^\[exit\]' "$WORK/editor-window.log")" "[exit] 0"
  fi
fi

# ---------------------------------------------------------------- the web game
if want web; then
  BROWSER=${BROWSER:-}
  if [ -z "$BROWSER" ]; then
    for b in google-chrome google-chrome-stable chromium chromium-browser brave; do
      if command -v "$b" > /dev/null; then BROWSER=$(command -v "$b"); break; fi
    done
  fi
  if [ -z "$EDITOR" ] || [ -z "$BROWSER" ]; then
    fail "the web game: needs EDITOR (exports it) and BROWSER (plays it)"
  else
    EDITOR=$(native "$EDITOR")
    # Exported by the editor's Publishing page: the web game alone.
    cp -R "$WORK/proj" "$WORK/web-proj"
    (RUSTPG_STUDIO_SCRIPT="wait 2; publish linux off; publish windows off; publish macos off; publish zip off; publish pack off; publish appimage off; publish flatpak off; publish web on; publish out $WORK/web-out; publish go; publish wait; status; quit" \
      limit "$LIMIT" ${X[@]+"${X[@]}"} "$EDITOR" "$WORK/web-proj" 2>&1; echo "[exit] $?") | tr -d '\r' > "$WORK/web-export.log"
    page=$(find "$WORK/web-out" -name index.html 2> /dev/null | head -1)
    if ! expect "the editor exports the web game" "$(grep '^\[publish\]' "$WORK/web-export.log" | tail -1)" "result=done"; then
      tail -20 "$WORK/web-export.log"
    elif [ -n "$page" ]; then
      site=$(dirname "$page")
      "$PY" -m http.server "$((PORT + 1))" --bind 127.0.0.1 --directory "$site" > "$WORK/web-server.log" 2>&1 &
      server=$!
      script="wait 3; status; shot web; quit"
      query=$("$PY" -c 'import sys, urllib.parse; print(urllib.parse.quote(sys.argv[1]))' "$script")
      # Headless with SwiftShader's WebGL (no graphics card); the console's lines on stderr. The
      # script's `quit` prints `[autoplay] quit` and closes the page where the browser lets it: the
      # browser is stopped once that line is in the log (or it ended), or at the limit.
      limit "$LIMIT" "$BROWSER" --headless=new --no-sandbox --no-first-run --no-default-browser-check --user-data-dir="$WORK/browser" \
        --use-angle=swiftshader --enable-unsafe-swiftshader --enable-logging=stderr --v=0 \
        "http://127.0.0.1:$((PORT + 1))/index.html?autoplay=$query" > "$WORK/web-browser.log" 2>&1 &
      browser=$!
      for _ in $(seq 1 "$LIMIT"); do
        grep -q '\[autoplay\] quit' "$WORK/web-browser.log" 2> /dev/null && break
        kill -0 "$browser" 2> /dev/null || break
        sleep 1
      done
      kill "$browser" 2> /dev/null
      wait "$browser" 2> /dev/null
      kill "$server" 2> /dev/null
      wait "$server" 2> /dev/null
      expect "the web game's title screen (in the browser)" "$(grep -o '\[autoplay\].*' "$WORK/web-browser.log" | grep -v '^\[autoplay\] quit' | tail -1)" "menu=title" || grep -iE 'error|panicked|CONSOLE' "$WORK/web-browser.log" | tail -20
      expect "the web game ends on the script's quit" "$(grep -o '\[autoplay\] quit' "$WORK/web-browser.log" | tail -1)" "[autoplay] quit"
      grep -o 'data:image/png;base64,[A-Za-z0-9+/=]*' "$WORK/web-browser.log" | head -1 | cut -d, -f2 > "$WORK/web-shot.b64"
      "$PY" -c 'import base64, sys; open(sys.argv[2], "wb").write(base64.b64decode(open(sys.argv[1]).read().strip()))' "$WORK/web-shot.b64" "$WORK/web-title.png" 2> /dev/null
      picture "the web game's picture" "$WORK/web-title.png"
    else
      fail "the web export: no index.html under $WORK/web-out (log $WORK/web-export.log)"
    fi
  fi
fi

if [ "$failed" -gt 0 ]; then
  echo "$failed check(s) failed (logs in $WORK)"
  exit 1
fi
echo "all package smoke checks passed"
