#!/usr/bin/env python3
"""Runs the stages of stages/*.txt against a scratch copy of the example project.

A stage file is a list of autoplay commands (one or more a line, joined with "; "), comments (#)
and directives:
  @args ...          the game's arguments after the project folder (default: --no-title --map house --spawn entrance)
  @from NAME         copy WORK/saves/NAME.ron (else saves/NAME.ron beside this script) to saves/quick.ron
  @at MAP X Y        stand the hero on tile X,Y of MAP in the copied save (a place no spawn point names)
  @save NAME         keep saves/quick.ron afterwards as WORK/saves/NAME.ron (the script presses f5)
  @expect N TEXT     the Nth [autoplay] status line of this run holds TEXT (N = * means any line)
  @reject N TEXT     ... does not hold TEXT
  @log TEXT          the game's output holds TEXT
  @nolog TEXT        the game's output does not hold TEXT
  @error-ok TEXT     an "error:" line holding TEXT is expected
  @env K=V           an extra variable for this run
  @settings fresh    start with empty settings
  @timeout SECS      (default 150)
In commands, {shots} is the stage's picture folder, {work} is WORK.
"""
import glob, os, re, shutil, subprocess, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))


def parse(path):
    st = dict(args="--no-title --map house --spawn entrance", frm=None, save=None, expect=[], reject=[], log=[], nolog=[],
              errok=[], env={}, fresh=False, timeout=150, cmds=[], at=None)
    for raw in open(path, encoding="utf-8"):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith("@"):
            key, _, rest = line[1:].partition(" ")
            if key == "args":
                st["args"] = rest
            elif key == "from":
                st["frm"] = rest
            elif key == "at":
                st["at"] = rest.split()
            elif key == "save":
                st["save"] = rest
            elif key in ("expect", "reject"):
                n, _, text = rest.partition(" ")
                st[key].append((n, text))
            elif key in ("log", "nolog"):
                st[key].append(rest)
            elif key == "error-ok":
                st["errok"].append(rest)
            elif key == "env":
                k, _, v = rest.partition("=")
                st["env"][k] = v
            elif key == "settings":
                st["fresh"] = rest == "fresh"
            elif key == "timeout":
                st["timeout"] = int(rest)
            else:
                sys.exit(f"{path}: unknown directive @{key}")
            continue
        st["cmds"].append(line.rstrip(";"))
    return st


def copy_project(work):
    proj = os.path.join(work, "proj")
    if not os.path.isdir(proj):
        subprocess.run([os.path.join(ROOT, "scripts/fill-example.sh")], check=True)
        shutil.copytree(os.path.join(ROOT, "example_project"), proj, ignore=lambda d, names: ["saves"] if d.endswith("example_project") else [])
    os.makedirs(os.path.join(proj, "saves"), exist_ok=True)
    return proj


def run(work, path):
    name = os.path.basename(path)[:-4]
    st = parse(path)
    proj = copy_project(work)
    shots = os.path.join(work, "shots", name)
    shutil.rmtree(shots, ignore_errors=True)
    os.makedirs(shots)
    for d in ("home", "settings", "saves", "logs"):
        os.makedirs(os.path.join(work, d), exist_ok=True)
    settings = os.path.join(work, "settings")
    if st["fresh"]:
        shutil.rmtree(settings)
        os.makedirs(settings)
    # A stage starts from its own save alone: what earlier runs saved (autosaves) would change what Continue and the load menu offer.
    shutil.rmtree(os.path.join(proj, "saves"), ignore_errors=True)
    os.makedirs(os.path.join(proj, "saves"))
    quick = os.path.join(proj, "saves", "quick.ron")
    if st["frm"]:
        src = os.path.join(work, "saves", st["frm"] + ".ron")
        if not os.path.isfile(src):
            src = os.path.join(HERE, "saves", st["frm"] + ".ron")
        if not os.path.isfile(src):
            print(f"FAIL {name}: no save '{st['frm']}' (run the stage that writes it first)")
            return 0, 1
        shutil.copyfile(src, quick)
        if st["at"]:
            m, x, y = st["at"]
            text = open(quick, encoding="utf-8").read()
            text = re.sub(r'current_map: "[^"]*"', f'current_map: "{m}"', text, count=1)
            text = re.sub(r'player_pos: \([^)]*\)', f'player_pos: ({int(x) * 32 + 16}.0, {int(y) * 32 + 16}.0)', text, count=1)
            open(quick, "w", encoding="utf-8").write(text)
    before = os.stat(quick).st_mtime_ns if os.path.exists(quick) else None
    script = "; ".join(st["cmds"]).replace("{shots}", shots).replace("{work}", work)
    env = dict(os.environ)
    home = os.path.join(work, "home")
    env.update(HOME=home, XDG_CONFIG_HOME=home + "/.config", XDG_DATA_HOME=home + "/.local/share", XDG_CACHE_HOME=home + "/.cache",
               RUSTPG_SETTINGS_DIR=settings, RUSTPG_MUTE="1", RUSTPG_OFFSCREEN="1280x720", RUSTPG_FIXED_STEP="0.0333333",
               RUSTPG_REPO="0", RUSTPG_PHOTOS_DIR=os.path.join(work, "photos"), RUSTPG_AUTOPLAY=script)
    env.update(st["env"])
    binary = os.environ.get("BIN", os.path.join(ROOT, "target", "debug")) + "/rustpg-game"
    began = time.time()
    try:
        p = subprocess.run([binary, proj] + st["args"].split(), env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=st["timeout"])
        out, code = p.stdout.decode("utf-8", "replace"), p.returncode
    except subprocess.TimeoutExpired as e:
        out, code = (e.stdout or b"").decode("utf-8", "replace"), "timeout"
    took = time.time() - began
    open(os.path.join(work, "logs", name + ".log"), "w", encoding="utf-8").write(out)
    lines = [l for l in out.splitlines() if l.startswith("[autoplay] dev=")]
    results = []

    def check(ok, what):
        results.append(ok)
        if not ok:
            print(f"  FAIL {name}: {what}")

    check(code == 0, f"the game ended with {code}")
    check("panicked" not in out, "a panic in the output")
    bad = [l for l in out.splitlines() if l.startswith("error:") and not any(t in l for t in st["errok"])]
    check(not bad, f"error lines: {bad[:3]}")
    for n, text in st["expect"]:
        hay = lines if n == "*" else lines[int(n) - 1:int(n)]
        check(any(text in l for l in hay), f"status {n} lacks '{text}'" + ("" if hay else f" (only {len(lines)} status lines)"))
    for n, text in st["reject"]:
        hay = lines if n == "*" else lines[int(n) - 1:int(n)]
        check(bool(hay) and not any(text in l for l in hay), f"status {n} holds '{text}' or is missing")
    for text in st["log"]:
        check(text in out, f"output lacks '{text}'")
    for text in st["nolog"]:
        check(text not in out, f"output holds '{text}'")
    if st["save"]:
        ok = os.path.isfile(quick) and os.stat(quick).st_mtime_ns != before
        check(ok, "no quick save was written")
        if ok:
            shutil.copyfile(quick, os.path.join(work, "saves", st["save"] + ".ron"))
    good, fail = results.count(True), results.count(False)
    print(f"{'PASS' if not fail else 'FAIL'} {name}: {good} passed, {fail} failed, {took:.0f}s")
    return good, fail


def main():
    work = os.path.abspath(sys.argv[1])
    os.makedirs(work, exist_ok=True)
    stages = sorted(glob.glob(os.path.join(HERE, "stages", "*.txt")))
    if len(sys.argv) > 2:
        stages = [s for s in stages if any(os.path.basename(s).startswith(a) for a in sys.argv[2:])]
    else:
        # A whole run starts from a fresh copy of the example.
        shutil.rmtree(os.path.join(work, "proj"), ignore_errors=True)
    began = time.time()
    good = fail = 0
    for s in stages:
        g, f = run(work, s)
        good, fail = good + g, fail + f
        sys.stdout.flush()
    print(f"{len(stages)} stages, {good} checks passed, {fail} failed, {time.time() - began:.0f}s")
    sys.exit(1 if fail else 0)


main()
