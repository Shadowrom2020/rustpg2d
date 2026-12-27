#!/usr/bin/env bash
# The numbers of a project, taken the same way each time: loading, an idle frame, walking, a
# fight's round, a map change with its autosave and the first second on a map, from the game's
# `RUSTPG_PERF=1` report (crates/engine/src/perf.rs; Documentation/manual/17-testing.md).
#
#   scripts/perf/measure.sh PROJECT OUT.md
#
# (Every script starts with `wait 0.1`: the first frame after loading has the loading as its time,
# which a `wait` would count.) Each scenario runs RUNS times (default 3) on a scratch copy of PROJECT (its saves left out), with
# RUSTPG_VSYNC=0 RUSTPG_MUTE=1 and scratch settings; OUT.md gets the medians (and each run's
# value), the ten slowest models, the systems' milliseconds a frame, and the logs go beside it.
# Every run has a scratch home of its own, made afresh (HOME, XDG_CACHE_HOME: the
# graphics driver's shader cache starts cold, as at a player's first start), a scratch library and
# editor config (RUSTPG_LIBRARY, RUSTPG_EDITOR_CONFIG): nothing of the user's is read or written
# (the logs: OUT.md.d/).
#   WARM=1                  a later start instead: the runs share one home and settings, which a run that isn't measured
#                           fills first (the driver's shader cache, what the game keeps between its starts)
# The renderer and the build:
#   BIN=target/release      the binaries (default target/debug)
#   RENDERER=gpu            the machine's default adapter (a window on the display)
#   RENDERER=igpu           the integrated GPU (Mesa's Intel driver) in a container, presenting to a
#                           headless Weston (scripts/perf/in-weston.sh): the desktop's compositor
#                           can't show what a GPU without the display draws
#   RENDERER=lavapipe       the software renderer, in a container under Xvfb
#   (The container: docker build -t rustpg-perf:local -f scripts/perf/measure.Dockerfile scripts/perf;
#   PERF_IMAGE names another.)
#   LABEL="debug, NVIDIA"   the column's name (default: BIN and RENDERER)
# The scenarios' places (defaults: the example; a project with maps/arena.map is the stress
# project of scripts/perf/stress.py): MAP_A / MAP_B as MAP:SPAWN (the map change goes A -> B -> A
# by the developer console's `teleport`), FIGHT_ARGS (where a fight starts), WALK (an autoplay line).
set -uo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
PROJECT=${1:?usage: measure.sh PROJECT OUT.md}
OUT=${2:?usage: measure.sh PROJECT OUT.md}
PROJECT=$(cd "$PROJECT" && pwd)
# (Git has most of the example's files in the starter library only.)
if [ "$PROJECT" = "$ROOT/example_project" ]; then "$ROOT/scripts/fill-example.sh" || exit 1; fi
BIN=$(cd "${BIN:-$ROOT/target/debug}" && pwd)
RUNS=${RUNS:-3}
RENDERER=${RENDERER:-gpu}
LABEL=${LABEL:-$(basename "$BIN") $RENDERER$([ "${WARM:-0}" = 1 ] && echo ", warm")}
PERF_IMAGE=${PERF_IMAGE:-rustpg-perf:local}
LOGS="$OUT.d"
WORK=${WORK:-$ROOT/target/scratch/measure-$$}
if [ -f "$PROJECT/maps/arena.map" ]; then
  MAP_A=${MAP_A:-start:start} MAP_B=${MAP_B:-outskirts:start} FIGHT_ARGS=${FIGHT_ARGS:---map arena --spawn start}
else
  # (The forest and the wilds, 1024 x 1024: entering the village would play its intro. `wilds:camp` is the old camp in the middle, where the arrival
  # was before the forest's way came out on the west edge: the same place as the older numbers.)
  MAP_A=${MAP_A:-forest:west} MAP_B=${MAP_B:-wilds:camp} FIGHT_ARGS=${FIGHT_ARGS:---map forest --pos 368,496}
fi
WALK=${WALK:-hold right 4}
# SCENARIOS="idle walk fight mapchange" (default all; `idle` alone for loading).
SCENARIOS=" ${SCENARIOS:-idle walk fight mapchange} "
rm -rf "$WORK" "$LOGS"
mkdir -p "$WORK/proj" "$WORK/settings" "$LOGS"
(cd "$PROJECT" && find . -path ./saves -prune -o -type f -print | cpio -pdm "$WORK/proj" 2>/dev/null)

# game NAME SCRIPT ARGS... : one run, its whole output in $LOGS/NAME.log.
game() {
  local name=$1 script=$2; shift 2
  local envs=(RUSTPG_PERF=1 RUSTPG_VSYNC=0 RUSTPG_MUTE=1 RUSTPG_SETTINGS_DIR="$WORK/settings" HOME="$WORK/home" XDG_CACHE_HOME="$WORK/home/.cache"
    RUSTPG_LIBRARY="$WORK/lib" RUSTPG_EDITOR_CONFIG="$WORK/cfg" RUSTPG_FOLDER_PROJECTS=1 RUSTPG_REPO=0 "RUSTPG_AUTOPLAY=$script")
  rm -rf "$WORK/proj/saves"
  [ "${WARM:-0}" = 1 ] || rm -rf "$WORK/settings" "$WORK/home"
  mkdir -p "$WORK/settings" "$WORK/home" "$WORK/lib" "$WORK/cfg"
  case $RENDERER in
    gpu) env "${envs[@]}" timeout 600 "$BIN/rustpg-game" "$WORK/proj" "$@" > "$LOGS/$name.log" 2>&1 ;;
    igpu|lavapipe)
      local de=()
      for e in "${envs[@]}"; do de+=(-e "$e"); done
      if [ "$RENDERER" = igpu ]; then
        timeout 900 docker run --rm --user "$(id -u):$(id -g)" "${de[@]}" -e RUSTPG_GFX_INFO=1 -e VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/intel_icd.json \
          --device /dev/dri --group-add "$(getent group render | cut -d: -f3)" --group-add "$(getent group video | cut -d: -f3)" \
          -v "$BIN:$BIN:ro" -v "$WORK:$WORK" -v "$ROOT/scripts/perf:/perf:ro" "$PERF_IMAGE" \
          /perf/in-weston.sh "$BIN/rustpg-game" "$WORK/proj" "$@" > "$LOGS/$name.log" 2>&1
      else
        timeout 900 docker run --rm --user "$(id -u):$(id -g)" "${de[@]}" -e RUSTPG_ALLOW_SOFTWARE=1 -e RUSTPG_GFX_INFO=1 \
          -e VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json -v "$BIN:$BIN:ro" -v "$WORK:$WORK" "$PERF_IMAGE" \
          xvfb-run -a -s "-screen 0 1280x720x24" "$BIN/rustpg-game" "$WORK/proj" "$@" > "$LOGS/$name.log" 2>&1
      fi ;;
    *) echo "RENDERER is gpu, igpu or lavapipe"; exit 2 ;;
  esac
}

echo "[measure] $PROJECT ($LABEL): $RUNS runs of each scenario; load before: $(cut -d' ' -f1-3 /proc/loadavg 2>/dev/null)"
# (What the first run of a warm measurement leaves behind; the copy's files are then older than a clock's step too.)
[ "${WARM:-0}" = 1 ] && game warming "wait 0.1; wait 3; quit" --no-title
loads=()
for r in $(seq 1 "$RUNS"); do
  # Loading and the idle frame: the start map, standing still.
  [[ $SCENARIOS == *" idle "* ]] && game "idle-$r" "wait 0.1; wait 3; status; wait 5; status; quit" --no-title
  # Walking (the window between the two status lines).
  [[ $SCENARIOS == *" walk "* ]] && game "walk-$r" "wait 0.1; wait 3; status; $WALK; status; quit" --no-title
  # A fight's round: the hero's turn comes, every other fighter's turn is played without pauses (`[perf] fight
  # round=1`); the frames of three seconds after the hero's turn.
  [[ $SCENARIOS == *" fight "* ]] && game "fight-$r" "seed 5; wait 0.1; wait 2; turn start; turn fast; waitturn 120; status; turn end; wait 3; status; quit" --no-title $FIGHT_ARGS
  # A map change with its autosave, there and back (`--dev` for the console's teleport).
  [[ $SCENARIOS == *" mapchange "* ]] && game "mapchange-$r" "wait 0.1; wait 3; status; console teleport ${MAP_B%%:*} ${MAP_B#*:}; wait 4; status; console teleport ${MAP_A%%:*} ${MAP_A#*:}; wait 4; status; quit" --no-title --dev --map "${MAP_A%%:*}" --spawn "${MAP_A#*:}"
  loads+=("$(cut -d' ' -f1 /proc/loadavg 2>/dev/null)")
done
echo "[measure] load averages after each round: ${loads[*]}"

python3 - "$LOGS" "$RUNS" "$OUT" "$LABEL" "$PROJECT" "$BIN" "$RENDERER" "${loads[*]}" <<'PY'
import os, re, statistics, sys, platform, datetime, subprocess
logs, runs, out, label, project, binp, renderer, loads = sys.argv[1], int(sys.argv[2]), sys.argv[3], sys.argv[4], sys.argv[5], sys.argv[6], sys.argv[7], sys.argv[8]

def lines(name):
    try:
        return open(os.path.join(logs, name)).read().splitlines()
    except OSError:
        return []

def kv(line):
    return dict(m.groups() for m in re.finditer(r'(\w+)=(\S+)', line))

def num(v):
    try:
        return float(v.split('/')[0])
    except (ValueError, AttributeError):
        return None

def windows(ls):
    """The perf lines between the `status` lines: [[lines before the 1st], [between 1st and 2nd], …],
    and the status lines' own frame fields."""
    out, cur, stats = [], [], []
    for l in ls:
        if l.startswith('[autoplay] ') and ' map=' in l:
            out.append(cur); cur = []
            stats.append(kv(l))
        elif l.startswith('[perf] '):
            cur.append(l[7:])
    out.append(cur)
    return out, stats

rows = {}  # metric -> [values per run]
def put(metric, v):
    rows.setdefault(metric, []).append(v)

slow, systems_idle, systems_walk, systems_fight, adapter = {}, {}, {}, {}, ''
no_fight = []  # why a run measured no fight, or only a part of it
for r in range(1, runs + 1):
    ls = lines(f'idle-{r}.log')
    for l in ls:
        if 'adapter' in l.lower() and not adapter:
            adapter = l.strip()[:120]
        if not l.startswith('[perf] '):
            continue
        d = kv(l)
        if l.startswith('[perf] load step='):
            put(f"load: {d['step']} (ms)", num(d['ms']))
        elif l.startswith('[perf] load model '):
            slow.setdefault(d['id'], []).append(num(d['ms']))
        elif l.startswith('[perf] load window_ready'):
            put('load: window ready, since start (ms)', num(d['ms']))
        elif l.startswith('[perf] load first_frame'):
            put('load: first frame, since start (ms)', num(d['ms']))
            put('load: first frame itself (ms)', num(d['took_ms']))
        elif l.startswith('[perf] load poses_settled'):
            put('load: poses settled, since start (ms)', num(d['ms']))
            put('load: poses made until settled', num(d.get('made')))
        elif l.startswith('[perf] mem at=poses_settled'):
            put('memory: resident after loading (MB)', num(d['rss_mb']))
            put('memory: peak (MB)', num(d['peak_mb']))
        elif l.startswith('[perf] held at=loaded') or l.startswith('[perf] held_more at=loaded'):
            for k, v in d.items():
                if k.endswith('_mb'):
                    put(f'memory once loaded: {k} (MB)', num(v))
        elif l.startswith('[perf] poses '):
            put('memory: live poses kept', num(d['live']))
            put('memory: pictures of poses (MB)', num(d['pictures_mb']))
        elif l.startswith('[perf] map first_second'):
            put('first second on the start map: worst frame (ms)', num(d['worst_ms']))
            put('first second on the start map: frames', num(d['frames']))
    w, st = windows(ls)
    if len(st) >= 2:
        put('idle: frame avg (ms)', num(st[1].get('frame_ms')))
        put('idle: frame worst (ms)', num(st[1]['frame_ms'].split('/')[1]) if 'frame_ms' in st[1] else None)
        put('idle: update (ms)', num(st[1].get('update_ms')))
        put('idle: draw (ms)', num(st[1].get('draw_ms')))
        for l in w[1]:
            if l.startswith('systems '):
                for k, v in kv(l).items():
                    if k != 'frames':
                        systems_idle.setdefault(k, []).append(num(v))
    ls = lines(f'walk-{r}.log')
    w, st = windows(ls)
    if len(st) >= 2:
        put('walking: frame avg (ms)', num(st[1].get('frame_ms')))
        put('walking: frame worst (ms)', num(st[1]['frame_ms'].split('/')[1]) if 'frame_ms' in st[1] else None)
        put('walking: update (ms)', num(st[1].get('update_ms')))
        put('walking: draw (ms)', num(st[1].get('draw_ms')))
        for l in w[1]:
            if l.startswith('systems '):
                for k, v in kv(l).items():
                    if k != 'frames':
                        systems_walk.setdefault(k, []).append(num(v))
    ls = lines(f'fight-{r}.log')
    w, st = windows(ls)
    rounds = [kv(l) for l in ls if l.startswith('[perf] fight round=')]
    # The three seconds after the hero's turn count only while the fight goes on.
    seen = [l for l in ls if l.startswith('[autoplay] ') and ' map=' in l]
    lost = [w for w in ('the first round never ended' if not rounds else '', 'the hero was defeated' if any(' menu=defeated' in l for l in seen) else '',
                        'no fight was going on after the first round' if len(seen) < 2 or ' combat=off' in seen[1] else '') if w]
    if ls and lost:
        no_fight.append(f'run {r}: ' + ', '.join(lost))
    if rounds:
        put('fight: fighters', num(rounds[0]['fighters']))
        put("fight: the first round, the AI's turns without pauses (ms)", num(rounds[0]['ms']))
    if not lost and len(st) >= 2:
        put('fight: frame avg (ms)', num(st[1].get('frame_ms')))
        put('fight: frame worst (ms)', num(st[1]['frame_ms'].split('/')[1]) if 'frame_ms' in st[1] else None)
        put('fight: update (ms)', num(st[1].get('update_ms')))
        for l in w[1]:
            if l.startswith('systems '):
                for k, v in kv(l).items():
                    if k != 'frames':
                        systems_fight.setdefault(k, []).append(num(v))
    ls = lines(f'mapchange-{r}.log')
    w, st = windows(ls)
    for k, tag in [(1, 'A to B'), (2, 'B to A')]:
        if len(st) > k:
            put(f'map change {tag}: worst frame (ms)', num(st[k]['frame_ms'].split('/')[1]) if 'frame_ms' in st[k] else None)
        if len(w) > k:
            for l in w[k]:
                d = kv(l)
                # (`enter` is the whole of it: `enter_solid`, `enter_entities`… are its parts.)
                if l.startswith('map step=read'):
                    put(f'map change {tag}: map read (ms)', num(d['ms']))
                elif l.startswith('map ') and d.get('step') == 'enter':
                    put(f'map change {tag}: map entered (ms)', num(d['ms']))
                elif l.startswith('save step='):
                    put(f"map change {tag}: autosave {d['step']} (ms)", num(d['ms']))
                elif l.startswith('map first_second'):
                    put(f'map change {tag}: first second, worst frame (ms)', num(d['worst_ms']))
                    put(f'map change {tag}: first second, frames', num(d['frames']))

def med(v):
    v = [x for x in v if x is not None]
    return statistics.median(v) if v else None

def fmt(x):
    return '-' if x is None else (f'{x:.0f}' if abs(x) >= 100 else f'{x:.1f}' if abs(x) >= 10 else f'{x:.2f}')

cpu = ''
try:
    cpu = [l.split(':', 1)[1].strip() for l in open('/proc/cpuinfo') if l.startswith('model name')][0]
except Exception:
    pass
with open(out, 'w') as f:
    f.write(f'# {label}: {os.path.basename(project)}\n\n')
    f.write(f'{datetime.date.today()}, {cpu}, {platform.system()} {platform.release()}; renderer {renderer}; binaries {binp}; load average after each round: {loads}\n')
    if adapter:
        f.write(f'adapter: `{adapter}`\n')
    # (`best`: the least of the runs; on a shared machine other work only ever adds time.)
    f.write(f'\n| metric | median | best | runs |\n|---|---|---|---|\n')
    for k, v in rows.items():
        best = min((x for x in v if x is not None), default=None)
        f.write(f"| {k} | {fmt(med(v))} | {fmt(best)} | {' / '.join(fmt(x) for x in v)} |\n")
    if no_fight:
        f.write('\n**Not measured, the fight:** ' + '; '.join(no_fight) + '. (The logs `fight-N.log` say what happened.)\n')
    if slow:
        f.write('\nThe slowest models to load (median ms):\n\n')
        for k, v in sorted(slow.items(), key=lambda kv: -med(kv[1]))[:10]:
            f.write(f'- {k}: {fmt(med(v))}\n')
    for title, sysd in [('idle', systems_idle), ('walking', systems_walk), ('fight', systems_fight)]:
        if sysd:
            f.write(f'\nSystems while {title} (median ms a frame over the seconds and runs; nested ones count in their parents):\n\n')
            for k, v in sorted(sysd.items(), key=lambda kv: -(med(kv[1]) or 0))[:16]:
                f.write(f'- {k}: {med(v):.3f}\n')
print(open(out).read())
PY
rm -rf "$WORK"
