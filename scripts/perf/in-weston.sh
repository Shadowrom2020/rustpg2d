#!/usr/bin/env bash
# in-weston.sh PROGRAM ARGS...: runs PROGRAM as a Wayland client of a headless Weston (its GL
# renderer on the container's GPU), so a GPU that drives no display (the integrated one beside a
# discrete card) can present: measure.sh's RENDERER=igpu.
set -u
export XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-$(mktemp -d)}
weston --backend=headless --renderer=gl --width=1280 --height=720 --socket=perf-wayland --idle-time=0 > "$XDG_RUNTIME_DIR/weston.log" 2>&1 &
w=$!
for _ in $(seq 1 100); do [ -S "$XDG_RUNTIME_DIR/perf-wayland" ] && break; sleep 0.1; done
WAYLAND_DISPLAY=perf-wayland RUSTPG2D_WAYLAND=1 "$@"
status=$?
kill "$w" 2>/dev/null
exit $status
