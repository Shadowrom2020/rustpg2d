#!/usr/bin/env python3
"""Measures the example's fights for a party of four (0.44, *Fights for four*).

Each run starts the game (`target/debug/rustpg-game`, build it first) on a scratch copy of
`example_project` under `target/tmp/balance/`, with a scratch HOME, RUSTPG_SETTINGS_DIR,
RUSTPG_MUTE=1, RUSTPG_OFFSCREEN=1280x720, a fixed clock (RUSTPG_FIXED_STEP=0.05) and frames as fast
as they come (RUSTPG_VSYNC=0): ONE game at a time, each with a timeout. Never the real
`example_project/saves/`, never the real HOME.

A run: a new game on the quiet battle map `wayside` with the hero made from a ready-made party
member's definition (the copy's `project.ron`: `player`, the creator and the step *Your party*
off); three ready-made members join (`join_party`), the party gets the experience of the fight's
level (`give_xp`, four shares) and takes every level-up's first choices (`levelup`), a long rest;
then it is teleported to the fight's map (its encounter zones pick their groups for the party there)
and placed where the fight starts; every turn is the AI's (`turn ai NAME on`, `turn ai player on`,
`turn fast on`); `waitpeace` and `status` until the fight is over. A dialog in the fight (Rook's
mercy, the bandit chief's shout) is answered with E (`answer`: its first choice).

Usage:
  scripts/balance/fights.py run [--fights a,b] [--mixes A,B,C] [--seeds 1,2,3] [--out FILE]   (JSON lines, appended)
  scripts/balance/fights.py table RESULTS.txt [--old OLD_DUO.txt] [--before BEFORE.txt] > table.md

Each JSON line: fight, map, level, cls (the hero's class), mix, party (the members), seed, result
(WIN | LOSS | BROKE (over with foes of it still about) | STUCK | NOFIGHT), rounds, hp / maxhp (the hero), comps (the members at the end), down (party
members at 0 hit points at the end, the hero included), fell (members who were at 0 at any look),
hp_left (the party's hit points left / its maximum, percent), foes (the foes at the fight's start),
xp (their XP total), enc (`encounters=`), start, secs.
"""
import json
import os
import re
import shutil
import subprocess
import sys
import time

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
WORK = os.path.join(ROOT, "target", "tmp", "balance")
GAME = os.path.join(ROOT, "target", "debug", "rustpg-game")

# The party mixes: the hero's definition and the three who join (their placed names).
MIXES = {
    "A": ("party_fighter", "fighter", ["edda", "milo", "fenwick"]),  # fighter + cleric, rogue, wizard
    "B": ("party_wizard", "wizard", ["urzha", "corwin", "linden"]),  # wizard + barbarian, bard, druid
    "C": ("party_rogue", "rogue", ["gunnar", "suri", "zara"]),  # rogue + fighter, monk, sorcerer: no healer
}

# The fights: map, the spawn point the party is teleported to, the tile the hero stands on (the old
# tables' `start`), the level the party has there (the story's assumption: Whisperwood 1, the old
# mine 2, the Wilds 3), the encounter zone (None: placed foes), what is set up first (console lines).
FIGHTS = {
    "rook_rats": ("forest", "mine", (17, 14), 1, None, []),
    "rat_den": ("forest", "mine", (8, 37), 1, "rat_den", []),
    "goblin_camp": ("forest", "mine", (31, 41), 1, "goblin_camp", []),
    "wolf_hollow": ("forest", "mine", (47, 5), 1, "wolf_hollow", []),
    "bandits": ("forest", "mine", (57, 36), 1, None, []),
    "cart_bandits": ("forest", "mine", (21, 26), 1, None, ['set_active("cart_bandit_1", true)', 'set_active("cart_bandit_2", true)']),
    "mine_north": ("mine", "entrance", (12, 7), 2, "mine_rats", []),
    "rat_nest": ("mine", "entrance", (7, 13), 2, "rat_nest", []),
    "lake_bats": ("mine_depths", "from_mine", (13, 23), 2, "lake_bats", []),
    "spider_lair": ("mine_depths", "from_mine", (26, 21), 2, "spider_lair", []),
    "wilds_goblins": ("wilds", "start", (214, 36), 3, "spawner_0", []),
    "wilds_rats": ("wilds", "start", (335, 630), 3, "spawner_1", []),
    "wilds_scouts": ("wilds", "start", (766, 897), 3, "spawner_2", []),
    "wilds_wolves": ("wilds", "start", (256, 588), 3, "wolves_0", []),
    "wilds_bats": ("wilds", "start", (160, 452), 3, None, []),
    "wilds_practice": ("wilds", "start", (49, 512), 3, "practice", []),
    "ogre": ("wilds", "start", (491, 537), 3, None, []),
    "orc_camp": ("wilds", "start", (552, 558), 3, "orc_camp_m", []),
}

# The placed foes that go by a name of their own in the fight's order: their definitions.
NAMED = {"rook": "deserter", "bandit_chief": "bandit_chief", "outlaw_1": "outlaw", "outlaw_2": "outlaw", "cart_bandit_1": "outlaw", "cart_bandit_2": "outlaw", "grumbold": "cave_troll", "lair_spider": "giant-wolf-spider", "bridge_ogre": "ogre", "orc_chief": "orc_chief", "orc_patrol_1": "orc", "orc_patrol_2": "orc"}

# A hero of a casting class learns and prepares what fights need (the level-up window's first choices are often
# no fighting spells): the spells learnt, then prepared, as far as the level allows.
HERO_SPELLS = {"wizard": ["magic-missile", "burning-hands", "sleep", "shield", "scorching-ray", "shatter"]}

# The SRD's experience by level (the hero's level L needs XP[L - 1]) and the SRD 5.2.1's XP budget
# per character (Low, Moderate, High), as `crates/engine/src/srd/encounter.rs` has them.
XP_FOR_LEVEL = [0, 300, 900, 2700, 6500, 14000, 23000, 34000, 48000, 64000, 85000, 100000, 120000, 140000, 165000, 195000, 225000, 265000, 305000, 355000]
BUDGET = [[50, 75, 100], [100, 150, 200], [150, 225, 400], [250, 375, 500], [500, 750, 1100]]


def budgets(level, size=4):
    return [b * size for b in BUDGET[min(max(level, 1), len(BUDGET)) - 1]]


def word(xp, level, size=4):
    low, moderate, high = budgets(level, size)
    return "Low" if xp <= low else "Moderate" if xp <= moderate else "High" if xp <= high else "Deadly"


def prepare(proj, hero_def):
    """A fresh scratch copy of the example (without saves) with the hero made from `hero_def`."""
    if os.path.isdir(proj):
        shutil.rmtree(proj)
    subprocess.run([os.path.join(ROOT, "scripts/fill-example.sh")], check=True)
    shutil.copytree(os.path.join(ROOT, "example_project"), proj, ignore=shutil.ignore_patterns("saves"))
    path = os.path.join(proj, "project.ron")
    text = open(path, encoding="utf-8").read()
    text = re.sub(r'\n    player: "[^"]*",', f'\n    player: "{hero_def}",', text, count=1)
    text = re.sub(r"(\n    creation: \(\n        enabled: )true", r"\1false", text, count=1)
    text = re.sub(r"(\n    party_building: \(\n        enabled: )true", r"\1false", text, count=1)
    open(path, "w", encoding="utf-8").write(text)


def character_xp(proj):
    """Each character definition's experience (its stat block's `xp`)."""
    text = open(os.path.join(proj, "defs", "characters.ron"), encoding="utf-8").read()
    out = {}
    for block in re.split(r'\n    \(\n        id: ', text)[1:]:
        m = re.match(r'"([^"]+)"', block)
        x = re.search(r"\n            xp: (\d+),", block)
        if m:
            out[m.group(1)] = int(x.group(1)) if x else 0
    for name, d in NAMED.items():
        out[name] = out.get(d, 0)
    return out


def script(fight, mix, seed):
    fmap, spawn, (x, y), level, _zone, setup = FIGHTS[fight]
    _, _, members = MIXES[mix]
    e = "press e; wait 0.3; press e; wait 0.3"
    s = [f"seed {seed}", "wait 1"]
    for m in members:
        s += [f'console join_party("{m}")', "wait 0.5", e, e]
    if level > 1:
        s += [f"console give_xp({4 * XP_FOR_LEVEL[level - 1]})", "wait 1"]
        s += ["levelup"] * (4 * level + 4)
    for sp in HERO_SPELLS.get(MIXES[mix][1], []):
        s += [f'console learn_spell("{sp}")', f'console prepare_spell("{sp}")']
    s += [e, e] + [f'console heal_character("{w}", 999)' for w in ["player"] + members] + ["wait 0.5", "status"]
    s += [f'console teleport("{fmap}", "{spawn}")', f"waitmap {fmap} 120"]
    s += [f"console {line}" for line in setup]
    spots = [(x, y), (x - 1, y), (x, y + 1), (x - 1, y + 1)]
    s += [f'console place("{w}", {sx}, {sy})' for w, (sx, sy) in zip(["player"] + members, spots)]
    s += ["wait 0.2", "turn ai player on"] + [f"turn ai {m} on" for m in members] + ["turn fast on", "wait 0.5", "status", "console start_combat()", "wait 0.5", "status"]
    # (The AI's turns again each time: a map change gives a member's turns back to the player.)
    again = ["turn ai player on"] + [f"turn ai {m} on" for m in members]
    # (A look at least every second of the fight; after it the loop goes on a while: foes that fled or lost
    # sight of the party come back and fight on, a fight that was won stays over.)
    for _ in range(200):
        s += ["waitpeace 1", "answer"] + again + ["status", "wait 0.3"]
    s += ["wait 1", "status", "quit"]
    return "; ".join(s)


FIELD = re.compile(r"(\w+)=(\[[^\]]*\]|\S+)")


def fields(line):
    f = dict(FIELD.findall(line))
    m = re.search(r"combat=(\S+?)\[(.*?)\] death_saves=", line)
    if m:
        f["combat"] = m.group(1)
        f["_order"] = m.group(2).split()
    return f


def who(entry, xp_of):
    """The name of an entry of `combat=`'s order (`+player!:0/14`, `-giant-ratx:0/0`, `-grumbold>urzha[2x2]#squeezed:8/33`):
    without its side, its marks, and the `x` of one out of the fight (when the name without it is a character)."""
    name = re.sub(r"\[.*?\]|#\S*|>\S*", "", entry[1:].rsplit(":", 1)[0]).rstrip("!*+")
    if name.endswith("x") and name[:-1] in xp_of:
        return name[:-1]
    return name[:-1] if name.endswith("x") and name[:-1] in ("player",) else name


def run_one(fight, mix, seed, xp_of):
    fmap, _, (x, y), level, zone, _ = FIGHTS[fight]
    hero_def, cls, members = MIXES[mix]
    proj = os.path.join(WORK, "proj_" + mix)
    env = dict(os.environ)
    home = os.path.join(WORK, "home")
    env.update({"HOME": home, "XDG_CONFIG_HOME": os.path.join(home, ".config"), "XDG_DATA_HOME": os.path.join(home, ".local/share"), "RUSTPG_SETTINGS_DIR": os.path.join(WORK, "settings"), "RUSTPG_MUTE": "1", "RUSTPG_OFFSCREEN": "1280x720", "RUSTPG_FIXED_STEP": "0.05", "RUSTPG_VSYNC": "0", "RUSTPG_AUTOPLAY": script(fight, mix, seed)})
    env.pop("RUSTPG_PERF", None)
    for d in (home, env["RUSTPG_SETTINGS_DIR"]):
        os.makedirs(d, exist_ok=True)
    saves = os.path.join(proj, "saves")
    if os.path.isdir(saves):
        shutil.rmtree(saves)
    t0 = time.time()
    try:
        done = subprocess.run([GAME, proj, "--no-title", "--dev", "--map", "wayside", "--spawn", "party"], env=env, capture_output=True, text=True, timeout=240)
        out, err = done.stdout, done.stderr
    except subprocess.TimeoutExpired as e:
        out = (e.stdout or b"").decode() if isinstance(e.stdout, bytes) else (e.stdout or "")
        err = (e.stderr or b"").decode() if isinstance(e.stderr, bytes) else (e.stderr or "")
    secs = round(time.time() - t0)
    os.makedirs(os.path.join(WORK, "logs"), exist_ok=True)
    # (The log keeps the looks in the fight, the last look and every other line: the quiet looks are many and long.)
    lines = out.splitlines()
    looks_at = [k for k, l in enumerate(lines) if l.startswith("[autoplay] dev=")]
    kept = [l for k, l in enumerate(lines) if not l.startswith("[autoplay] dev=") or " combat=off " not in l or k in looks_at[-1:]]
    open(os.path.join(WORK, "logs", f"{fight}_{mix}_{seed}.log"), "w", encoding="utf-8").write("\n".join(kept) + "\n--- stderr\n" + err)
    looks = [fields(l) for l in out.splitlines() if l.startswith("[autoplay] dev=")]
    looks = [f for f in looks if f.get("map") == fmap]
    rec = {"fight": fight, "map": fmap, "level": level, "cls": cls, "mix": mix, "party": ",".join(members), "seed": seed, "start": f"({x},{y})", "secs": secs}
    fought = [f for f in looks if "_order" in f]
    if not looks or not fought:
        rec.update({"result": "NOFIGHT", "rounds": 0, "foes": [], "xp": 0, "enc": looks[-1].get("encounters", "") if looks else ""})
        return rec
    last = looks[-1]
    # (The look with the most foes in the fight's order: those who joined later too; the fallen stay in it.)
    widest = max(fought, key=lambda f: sum(o.startswith("-") for o in f["_order"]))
    foes = [who(o, xp_of) for o in widest["_order"] if o.startswith("-")]
    rec["foes"] = foes
    rec["xp"] = sum(xp_of.get(f, 0) for f in foes)
    rec["enc"] = fought[0].get("encounters", "")
    rec["rounds"] = max(int(f["combat"].split(":")[0]) for f in fought)
    # (The party in the fight's order: +NAME:HP/MAX; who was at 0 at any look.)
    fell = set()
    maxhp, lasthp = {}, {}
    for f in fought:
        for o in f["_order"]:
            if o.startswith("+"):
                name = who(o, {})
                now, top = (int(v) for v in o.rsplit(":", 1)[1].split("/"))
                maxhp[name] = max(maxhp.get(name, 0), top)
                lasthp[name] = now
                if now <= 0:
                    fell.add(name)
    rec["fell"] = sorted(fell)
    # The end: the hero's hit points, the members' (companions=, dead=; one gone from both, e.g. carried off by a
    # grab, keeps its last hit points of the fight).
    hp = int(re.sub(r"\D", "", last.get("hp", "0")) or 0)
    comps = last.get("companions", "[]")
    dead = last.get("dead", "-")
    rec["hp"], rec["maxhp"] = hp, maxhp.get("player", hp)
    rec["comps"] = comps
    rec["dead"] = dead
    left = {"player": hp}
    for m in members:
        mm = re.search(rf'"{m}:(-?\d+)/(\d+)([^"]*)"', comps)
        left[m] = int(mm.group(1)) if mm else 0 if m in dead else lasthp.get(m, 0)
    down = [w for w, v in left.items() if v <= 0]
    rec["down"] = len(down)
    total = sum(maxhp.get(w, 0) for w in left)
    rec["hp_left"] = round(100 * sum(max(v, 0) for v in left.values()) / total) if total else 0
    over = last.get("combat", "off") == "off" and "_order" not in last
    # (Foes of the fight still about at the end, within 15 tiles of where it started: `ai=` NAME:STATE@X,Y.)
    near = []
    for a in re.findall(r'"([^":]+):(\w+)@(-?\d+),(-?\d+)"', last.get("ai", "")):
        if a[0] in foes and abs(int(a[2]) - x) <= 15 and abs(int(a[3]) - y) <= 15:
            near.append(f"{a[0]}:{a[1]}")
    rec["foes_left"] = near
    if last.get("menu") == "defeated" or (over and len(down) == len(left)):
        rec["result"] = "LOSS"
    elif over and near:
        rec["result"] = "BROKE"
    elif over:
        rec["result"] = "WIN"
    else:
        rec["result"] = "STUCK"
    return rec


def run(args):
    fights = args.get("--fights", ",".join(FIGHTS)).split(",")
    mixes = args.get("--mixes", ",".join(MIXES)).split(",")
    seeds = [int(s) for s in args.get("--seeds", "1,2,3,4,5").split(",")]
    out = args.get("--out", os.path.join(ROOT, "target", "kept-pictures", "encounter-levels", "results-four.txt"))
    os.makedirs(WORK, exist_ok=True)
    for mix in mixes:
        prepare(os.path.join(WORK, "proj_" + mix), MIXES[mix][0])
    xp_of = character_xp(os.path.join(WORK, "proj_" + mixes[0]))
    for fight in fights:
        for mix in mixes:
            for seed in seeds:
                rec = run_one(fight, mix, seed, xp_of)
                with open(out, "a", encoding="utf-8") as f:
                    f.write(json.dumps(rec) + "\n")
                print(f"{fight} {mix} seed {seed}: {rec['result']} rounds {rec.get('rounds')} down {rec.get('down')} hp_left {rec.get('hp_left')}% xp {rec.get('xp')} ({rec['secs']} s)", flush=True)


def table(args, path):
    rows = [json.loads(l) for l in open(path, encoding="utf-8") if l.strip()]
    old = {}
    if "--old" in args:
        for l in open(args["--old"], encoding="utf-8"):
            r = json.loads(l)
            old.setdefault(r["fight"], []).append(r)
    by = {}
    for r in rows:
        by.setdefault(r["fight"], []).append(r)
    before = {}
    if "--before" in args:
        for l in open(args["--before"], encoding="utf-8"):
            r = json.loads(l)
            before.setdefault(r["fight"], []).append(r)
    print("| Fight | Level | Word for four | XP | Budgets for four (Low / Moderate / High) | Wins | Lost / broken off | Members down at the end (avg) | Fell in the fight (avg) | HP left (avg) | Rounds (avg, ended fights) | Before (four, the old groups) | Old duo (hero + Dagny) |")
    print("|---|---|---|---|---|---|---|---|---|---|---|---|---|")
    for fight in FIGHTS:
        rs = by.get(fight)
        if not rs:
            continue
        level = rs[0]["level"]
        xps = sorted({r.get("xp", 0) for r in rs})
        xp = round(sum(r.get("xp", 0) for r in rs) / len(rs))
        wins = sum(r["result"] == "WIN" for r in rs)
        avg = lambda k: sum(r.get(k, 0) if not isinstance(r.get(k), list) else len(r[k]) for r in rs) / len(rs)
        # (Rounds of the fights that ended: a stuck one counts its hundreds of rounds of nothing.)
        ended = [r for r in rs if r["result"] != "STUCK"] or rs
        rounds = sum(r.get("rounds", 0) for r in ended) / len(ended)
        o = old.get(fight, [])
        old_s = f"{sum(r['result'] == 'WIN' for r in o)} of {len(o)}" if o else "-"
        xp_s = str(xps[0]) if len(xps) == 1 else f"{xps[0]}-{xps[-1]} (avg {xp})"
        lost = sum(r["result"] == "LOSS" for r in rs)
        broke = sum(r["result"] in ("BROKE", "STUCK") for r in rs)
        b = before.get(fight, [])
        before_s = f"{word(round(sum(r.get('xp', 0) for r in b) / len(b)), level)}, {sum(r['result'] == 'WIN' for r in b)} of {len(b)} won, {sum(r.get('down', 0) for r in b) / len(b):.1f} down" if b else "-"
        print(f"| {fight} | {level} | {word(xp, level)} | {xp_s} | {' / '.join(map(str, budgets(level)))} | {wins} of {len(rs)} | {lost} / {broke} | {avg('down'):.1f} | {avg('fell'):.1f} | {avg('hp_left'):.0f} % | {rounds:.1f} | {before_s} | {old_s} |")


def main():
    argv = sys.argv[1:]
    if not argv:
        print(__doc__)
        return
    args = {}
    rest = []
    k = 1
    while k < len(argv):
        if argv[k].startswith("--") and k + 1 < len(argv):
            args[argv[k]] = argv[k + 1]
            k += 2
        else:
            rest.append(argv[k])
            k += 1
    if argv[0] == "run":
        run(args)
    elif argv[0] == "table":
        table(args, rest[0])
    else:
        print(__doc__)


if __name__ == "__main__":
    main()
