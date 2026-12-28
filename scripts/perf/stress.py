#!/usr/bin/env python3
"""The stress project of `scripts/perf/measure.sh`, made through the editor's agent server.

Not shipped: a big game where the example never shows where things stop scaling. Made from an
empty folder the way an agent would make it (as crates/studio/examples/mcp_build.rs does): a new
project with the basics, every asset of the starter library added, then

- `start`: a 200 x 200 map of grass with ~1,000 characters (on daily schedules, patrol routes or
  wandering), ~2,000 props (some with lights, some gatherable, soil plots), ~500 items on the
  ground and two spawners (wolves);
- `outskirts`: a small second map, the map change's target (`teleport outskirts start`);
- `arena`: 29 giant rats around the spawn `start`: a fight of 30 with the hero (`turn start`), who has 5000 hit points and an
  Armor Class of 25: he has to stand when his turn comes.

Deterministic (`--seed`, default 1). The 200 x 200 map is filled in 25 blocks of 40 x 40: each block
is placed one entity at a time on a 40 x 40 staging map, captured as a structure and stamped onto
the big map, because placing entities one by one on the big map gets slower with every entity it
holds (`place_entity` saves the map after each call, and before 0.36.2 checked the whole project,
loading the start map, every time; this script times a sample of such calls on the empty and on
the full map and says so).

Usage (after `cargo build -p rustpg-game -p rustpg-editor`; `--bin target/release` for a release editor):

    scripts/perf/stress.py WORK [--port 7790] [--seed 1] [--bin target/debug] [--blocks 25]

makes WORK/game (the project; a folder), WORK/lib (its own asset library), WORK/editor.log and
WORK/stress-build.txt (what each phase took). WORK is wiped first.
"""

import argparse
import json
import os
import random
import re
import shutil
import socket
import subprocess
import sys
import time
import urllib.request

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
MAP = 200
BLOCK = 40

# Who lives in the town (those of the library that are there), what stands around, what is lying about.
TOWNSFOLK = ["villager", "villager_f", "farmer", "farmer_f", "child_boy", "child_girl", "guard", "guard_f", "merchant", "merchant_f", "baker", "noble", "noble_m",
             "elf", "elf_f", "dwarf", "dwarf_f", "nomad", "nomad_f", "priest-acolyte", "commoner", "knight", "chicken", "dog", "cat", "sheep", "cow"]
LIGHTS = ["street_lamp", "campfire", "brazier", "candle_stand", "wall_lantern", "crystal", "glow_mushrooms"]
GATHER = ["oak_tree", "pine_tree", "apple_tree", "herb_bush", "mushroom_patch", "vein_iron", "vein_copper", "beehive"]


class Server:
    """A Streamable-HTTP MCP client: JSON-RPC over POST, answers as JSON or server-sent events."""

    def __init__(self, port):
        self.url = f"http://127.0.0.1:{port}/mcp"
        self.session = None
        self.next_id = 1

    def post(self, body, want_reply=True):
        data = json.dumps(body).encode()
        headers = {"Content-Type": "application/json", "Accept": "application/json, text/event-stream"}
        if self.session:
            headers["Mcp-Session-Id"] = self.session
        req = urllib.request.Request(self.url, data=data, headers=headers, method="POST")
        with urllib.request.urlopen(req, timeout=3600) as r:
            if not self.session:
                self.session = r.headers.get("Mcp-Session-Id") or r.headers.get("mcp-session-id")
            raw = r.read().decode()
        if not want_reply:
            return None
        if raw.lstrip().startswith("{"):
            return json.loads(raw)
        # (Server-sent events: the reply is the last `data:` line that is a JSON-RPC answer.)
        out = None
        for line in raw.splitlines():
            if line.startswith("data:"):
                payload = line[5:].strip()
                if payload.startswith("{"):
                    msg = json.loads(payload)
                    if "id" in msg:
                        out = msg
        return out

    def start(self):
        r = self.post({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "rustpg-stress", "version": "1"}}})
        if not r or "result" not in r:
            raise SystemExit(f"initialize failed: {r}")
        self.post({"jsonrpc": "2.0", "method": "notifications/initialized"}, want_reply=False)

    def call(self, name, args, ok=True):
        """A tool's reply text; with `ok` an error stops the script."""
        self.next_id += 1
        r = self.post({"jsonrpc": "2.0", "id": self.next_id, "method": "tools/call", "params": {"name": name, "arguments": args}})
        if r is None or "error" in r:
            raise SystemExit(f"{name}: {r}")
        res = r["result"]
        text = "\n".join(c.get("text", "") for c in res.get("content", []) if c.get("type") == "text")
        if ok and res.get("isError"):
            raise SystemExit(f"{name} {json.dumps(args)[:200]}: {text[:500]}")
        return text


def ids_of(path, keep=lambda block: True):
    """The ids of a defs file (RON, one definition per `(` at four spaces) whose block `keep` likes."""
    try:
        s = open(path).read()
    except OSError:
        return []
    out = []
    for b in re.split(r"\n    \(\n", s)[1:]:
        m = re.search(r'^\s*id: "([^"]+)"', b)
        if m and keep(b):
            out.append(m.group(1))
    return out


def plain_prop(b):
    """A prop that stands about on its own: no building, wall piece, door or roof, not huge."""
    if re.search(r"building: Some|block: [1-9]|roof|\bdoor\b|wall|window|plot: true|fence|stairs|ladder|rug|carpet", b):
        return False
    m = re.search(r"hitbox: \(\s*([\d.]+),\s*([\d.]+)", b)
    return not m or (float(m.group(1)) <= 64 and float(m.group(2)) <= 64)


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("work")
    ap.add_argument("--port", default="7790")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--bin", default=os.path.join(ROOT, "target", "debug"))
    ap.add_argument("--blocks", type=int, default=(MAP // BLOCK) ** 2, help="how many of the 25 blocks to fill (a quick try: 1)")
    a = ap.parse_args()
    work = os.path.abspath(a.work)
    rng = random.Random(a.seed)
    shutil.rmtree(work, ignore_errors=True)
    for d in ["home", "cfg", "settings", "tmp"]:
        os.makedirs(os.path.join(work, d))
    log = open(os.path.join(work, "stress-build.txt"), "w")

    def say(line):
        print(line, flush=True)
        log.write(line + "\n")
        log.flush()

    exe = os.path.join(a.bin, "rustpg-editor")
    if not os.path.isfile(exe):
        raise SystemExit(f"{exe} not found: cargo build -p rustpg-game -p rustpg-editor")
    with socket.socket() as s:
        if s.connect_ex(("127.0.0.1", int(a.port))) == 0:
            raise SystemExit(f"port {a.port} is in use: give another with --port")
    home = os.path.join(work, "home")
    env = dict(os.environ, HOME=home, XDG_CONFIG_HOME=os.path.join(home, ".config"), XDG_DATA_HOME=os.path.join(home, ".local/share"), XDG_CACHE_HOME=os.path.join(home, ".cache"),
               RUSTPG_EDITOR_CONFIG=os.path.join(work, "cfg"), RUSTPG_LIBRARY=os.path.join(work, "lib"), RUSTPG_SETTINGS_DIR=os.path.join(work, "settings"),
               TMPDIR=os.path.join(work, "tmp"), RUSTPG_REPO="0", RUSTPG_FOLDER_PROJECTS="1", RUSTPG_MUTE="1")
    # (An X display found through the real home's .Xauthority keeps it: map pictures need no window.)
    xa = os.path.join(os.environ.get("HOME", ""), ".Xauthority")
    if "XAUTHORITY" not in env and os.path.isfile(xa):
        env["XAUTHORITY"] = xa
    editor = subprocess.Popen([exe, "--headless", "--mcp", a.port, "--seconds", "14400"], env=env, stdout=open(os.path.join(work, "editor.log"), "w"), stderr=subprocess.STDOUT)
    try:
        build(a, work, rng, say)
    finally:
        editor.terminate()
        try:
            editor.wait(30)
        except subprocess.TimeoutExpired:
            editor.kill()


def build(a, work, rng, say):
    srv = Server(a.port)
    for _ in range(240):
        try:
            srv.start()
            break
        except OSError:
            time.sleep(0.5)
    else:
        raise SystemExit("the editor's agent server did not answer")
    started = time.time()
    lap = [time.time()]

    def phase(name, detail=""):
        now = time.time()
        say(f"phase {name} s={now - lap[0]:.1f}{' ' + detail if detail else ''}")
        lap[0] = now

    game = os.path.join(work, "game")
    srv.call("create_project", {"path": game, "name": "Stress", "basics": True, "map": [MAP, MAP]})
    info = srv.call("project_info", {})
    start = re.search(r'start map:? *"?([A-Za-z0-9_-]+)', info, re.I)
    start = start.group(1) if start else "start"
    phase("project", f"start_map={start}")

    # Every asset of the starter library (with what each needs), a few hundred a call.
    lib = os.path.join(work, "lib", "defs")
    for kind, file in [("material", "materials"), ("texture", "textures"), ("sound", "sounds"), ("font", "fonts"), ("scatter", "scatter"), ("item", "items"), ("prop", "props"),
                       ("character", "characters"), ("spell", "spells"), ("recipe", "recipes"), ("structure", "structures")]:
        ids = ids_of(os.path.join(lib, file + ".ron"))
        for k in range(0, len(ids), 300):
            t = time.time()
            r = srv.call("library_add", {"assets": [{"kind": kind, "id": i} for i in ids[k:k + 300]]}, ok=False)
            say(f"library_add kind={kind} n={len(ids[k:k + 300])} s={time.time() - t:.1f} said={r.splitlines()[0][:100] if r else ''}")
    phase("library")

    defs = os.path.join(game, "defs")
    chars = set(ids_of(os.path.join(defs, "characters.ron")))
    folk = [c for c in TOWNSFOLK if c in chars]
    props = ids_of(os.path.join(defs, "props.ron"), plain_prop)
    lights = [p for p in LIGHTS if p in props or p in ids_of(os.path.join(defs, "props.ron"))]
    gather = [p for p in GATHER if p in ids_of(os.path.join(defs, "props.ron"))]
    items = ids_of(os.path.join(defs, "items.ron"))
    plots = ["soil_plot"] if "soil_plot" in ids_of(os.path.join(defs, "props.ron")) else []
    others = [p for p in props if p not in lights and p not in gather]
    say(f"kinds townsfolk={len(folk)} props={len(others)} lights={len(lights)} gather={len(gather)} items={len(items)} characters={len(chars)}")
    if not folk or not others or not items:
        raise SystemExit("the library lacks townsfolk, props or items")

    # Evening on a map with day and night: the lights are drawn.
    srv.call("set_project_config", {"patch": {"start_hour": 20.0, "name": "Stress"}})
    srv.call("set_map_settings", {"map": start, "patch": {"lighting": {"mode": "Outdoor", "darkness": 0.7}}})

    # Sample: place_entity on the empty big map (items; part of the 500).
    def sample(n, tag):
        t = time.time()
        for _ in range(n):
            srv.call("place_entity", {"map": start, "kind": "item", "def": rng.choice(items), "x": rng.randrange(2, MAP - 2), "y": rng.randrange(2, MAP - 2)})
        ms = (time.time() - t) * 1000 / n
        say(f"place_entity_on_big_map when={tag} calls={n} ms_per_call={ms:.0f}")

    sample(25, "empty")

    srv.call("create_map", {"name": "staging", "width": BLOCK, "height": BLOCK})
    blocks = [(bx, by) for by in range(MAP // BLOCK) for bx in range(MAP // BLOCK)]
    per = {"character": 1000 // len(blocks), "prop": 2000 // len(blocks), "item": 450 // len(blocks)}
    blocks = blocks[: a.blocks]
    counts = {"schedule": 0, "patrol": 0, "wander": 0, "light": 0, "gather": 0, "plot": 0, "prop": 0, "item": 0}
    for k, (bx, by) in enumerate(blocks):
        t = time.time()
        ox, oy = bx * BLOCK, by * BLOCK
        srv.call("clear_region", {"map": "staging", "x": 0, "y": 0, "w": BLOCK, "h": BLOCK})
        taken = set()

        def free_tile():
            while True:
                x, y = rng.randrange(1, BLOCK - 1), rng.randrange(1, BLOCK - 1)
                if (x, y) not in taken:
                    taken.add((x, y))
                    return x, y

        for _ in range(per["prop"]):
            x, y = free_tile()
            roll = rng.random()
            if roll < 0.15 and lights:
                pid, counts["light"] = rng.choice(lights), counts["light"] + 1
            elif roll < 0.30 and gather:
                pid, counts["gather"] = rng.choice(gather), counts["gather"] + 1
            elif roll < 0.35 and plots:
                pid, counts["plot"] = plots[0], counts["plot"] + 1
            else:
                pid, counts["prop"] = rng.choice(others), counts["prop"] + 1
            srv.call("place_entity", {"map": "staging", "kind": "prop", "def": pid, "x": x, "y": y})
        for _ in range(per["item"]):
            x, y = free_tile()
            counts["item"] += 1
            srv.call("place_entity", {"map": "staging", "kind": "item", "def": rng.choice(items), "x": x, "y": y})
        for c in range(per["character"]):
            x, y = free_tile()
            what = ["schedule", "schedule", "schedule", "schedule", "schedule", "patrol", "patrol", "patrol", "patrol", "wander"][c % 10]
            counts[what] += 1
            patch = {}
            if what == "schedule":
                # Four stops a day, a few tiles apart inside the block (tiles of the big map).
                h0 = rng.uniform(0, 6)
                patch["schedule"] = [{"hour": round((h0 + 6 * s) % 24, 2), "x": ox + rng.randrange(1, BLOCK - 1), "y": oy + rng.randrange(1, BLOCK - 1)} for s in range(4)]
                patch["behavior"] = "Static"
            elif what == "patrol":
                pts = [[ox + rng.randrange(1, BLOCK - 1), oy + rng.randrange(1, BLOCK - 1)] for _ in range(3)]
                patch["patrol"] = {"points": [[ox + x, oy + y]] + pts, "mode": "Loop", "pause": 1.0, "speed": 0.0}
            else:
                patch["behavior"] = {"Wander": {"radius": 3.0}}
            srv.call("place_entity", {"map": "staging", "kind": "character", "def": rng.choice(folk), "x": x, "y": y, "patch": patch})
        sid = f"stress_block_{k:02}"
        srv.call("capture_structure", {"map": "staging", "x": 0, "y": 0, "w": BLOCK, "h": BLOCK, "id": sid, "ground": False, "category": "Stress"})
        srv.call("place_structure", {"map": start, "structure": sid, "x": ox, "y": oy})
        say(f"block {k + 1}/{len(blocks)} at={ox},{oy} s={time.time() - t:.1f}")
    phase("blocks", " ".join(f"{k}={v}" for k, v in counts.items()))

    sample(25, "full")

    # Two spawners of wolves (they come back after a while).
    wolf = "wolf" if "wolf" in chars else folk[0]
    for k, (x, y) in enumerate([(30, 170), (170, 30)]):
        srv.call("add_zone", {"map": start, "name": f"wolves_{k}", "kind": {"Spawner": {"character": wolf, "count": 4, "respawn": {"After": {"minutes": 60.0}}}}, "x": x, "y": y, "w": 6, "h": 6})
    # The map change's target, and the fight of 30.
    srv.call("create_map", {"name": "outskirts", "width": 40, "height": 40, "fill": "grass"})
    srv.call("add_zone", {"map": "outskirts", "name": "start", "kind": "Spawn", "x": 20, "y": 20, "w": 1, "h": 1})
    srv.call("create_map", {"name": "arena", "width": 30, "height": 30, "fill": "grass"})
    srv.call("add_zone", {"map": "arena", "name": "start", "kind": "Spawn", "x": 15, "y": 15, "w": 1, "h": 1})
    rat = "giant-rat" if "giant-rat" in chars else ("wolf" if "wolf" in chars else folk[0])
    ring = [(15 + dx, 15 + dy) for dy in range(-5, 6) for dx in range(-5, 6) if 2 <= abs(dx) + abs(dy) and max(abs(dx), abs(dy)) >= 2]
    rng.shuffle(ring)
    for x, y in ring[:29]:
        srv.call("place_entity", {"map": "arena", "kind": "character", "def": rat, "x": x, "y": y})
    # A hero who stands through a round of them all (a level 1 hero was dead before his first turn: the Defeated screen was measured).
    # (No character creator: a new game makes the hero from his definition.)
    player = re.search(r'\bplayer: "([^"]+)"', open(os.path.join(game, "project.ron")).read()).group(1)
    srv.call("set_project_config", {"patch": {"creation": {"enabled": False}}})
    srv.call("upsert_def", {"kind": "characters", "merge": True, "def": {"id": player, "stats": {"abilities": [18, 14, 18, 10, 12, 10], "hp": 5000, "ac": 25, "speed_ft": 30}}})
    srv.call("delete_map", {"map": "staging", "force": True})
    srv.call("save", {})
    phase("maps")
    maps = srv.call("list_maps", {})
    for line in maps.splitlines()[:8]:
        say("maps " + line)
    say(f"total s={time.time() - started:.1f} seed={a.seed}")


if __name__ == "__main__":
    main()
