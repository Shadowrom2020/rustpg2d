"""byhand_test.py: the tests of `byhand.py` and of what apply.py and sync.py keep of the changes made by hand (run by
`the_kits_scripts_keep_what_was_made_by_hand` in crates/editor-core/tests/content.rs). The standard library only; the part that calls
apply.py's own functions, which need numpy, is left out where there is none."""
import json
import os
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import byhand as H  # noqa: E402

try:
    import numpy  # noqa: F401
    import apply
except ImportError:
    apply = None

MODELS = '''[
    (
        id: "man",
        file: "models/man.glb",
        clip_files: [
            "models/man_clips.glb",%s
        ],
        height: 40.0,
        clips: [
            (
                anim: "walk",
                clip: "W",
                fps: 12.0,
            ),%s
        ],
        bone_scales: [
            (
                bone: "neck",
                width: %s,
                depth: 0.92,
            ),
        ],
    ),
    (
        id: "kit_hat",
        file: "models/kit_hat.glb",
        height: 40.0,
        part: Some((
            slot: "headwear",
            fits: [
                "man",%s
            ],%s
        )),
    ),%s
]
'''
WAVE = '''
            (
                anim: "wave",
                clip: "wave",
                fps: 12.0,
                hit: Some(0.4),
                as_made: true,
            ),'''
FIT = '''
            fitted: [
                (
                    bone: "Head",
                    offset: (0.0, 0.02, 0.0),
                ),
                (
                    body: "man_stout",
                    scale: 1.1,
                ),
            ],'''
STOUT = '''
    (
        id: "man_stout",
        file: "models/man.glb",
        height: 40.0,
    ),'''
TABLE = {"man": dict(file="models/man.glb", clip_files=["models/man_clips.glb"], clips=[dict(anim="walk", clip="W", fps=12)], bone_scales=[dict(bone="neck", width=0.9199999999999999, depth=0.92)]),
         "kit_hat": dict(file="models/kit_hat.glb", clip_files=[], clips=[], bone_scales=[])}


def project(root, made="", clip="", width="0.92", fits="", fitted="", more="", races='["man"]', files=()):
    os.makedirs(f"{root}/defs")
    os.makedirs(f"{root}/models")
    open(f"{root}/defs/models.ron", "w").write(MODELS % (made, clip, width, fits, fitted, more))
    open(f"{root}/defs/races.ron", "w").write(races)
    for f in files:
        open(f"{root}/models/{f}", "w").write("glTF")
    return root


BY_HAND = dict(made='\n            "models/man_made.glb",', clip=WAVE, width="1.2", fits='\n                "man_stout",', fitted=FIT, more=STOUT, races='["man", "man_stout"]', files=["man_made.glb"])


class ByHand(unittest.TestCase):
    def test_a_build_is_laid_under_what_was_changed_by_hand(self):
        cases = json.load(open(f"{HERE}/byhand_cases.json", encoding="utf-8"))["cases"]
        self.assertGreater(len(cases), 6)
        for c in cases:
            self.assertEqual(H.plain(H.merged(c["was"], c["base"], c["fresh"], set(c["kit"]))), H.plain(c["want"]), c["name"])

    def test_a_race_keeps_the_bodies_listed_by_hand(self):
        have = ["man", "man_slim", "man_stout", "gone"]
        self.assertEqual(H.bodies(["man", "man_strong"], have, {"man", "man_strong", "man_slim"}, lambda b: b != "gone"), ["man", "man_strong", "man_stout"])

    def test_the_table_is_written_read_and_brought_up_to_date(self):
        with tempfile.TemporaryDirectory() as d:
            H.write(TABLE, "abc", f"{d}/t.json")
            self.assertEqual(H.load(f"{d}/t.json"), H.plain(TABLE))
            json.dump([dict(id="man", file="models/man.glb", height=40, clips=[dict(anim="walk", clip="W2", fps=12.0)])], open(f"{d}/kit.json", "w"))
            H.note(d, False, f"{d}/t.json", "def")
            t = H.load(f"{d}/t.json")
            self.assertEqual((t["man"]["clips"][0]["clip"], t["man"]["clip_files"], sorted(t)), ("W2", [], ["kit_hat", "man"]))
            H.note(d, True, f"{d}/t.json", "def")
            self.assertEqual((sorted(H.load(f"{d}/t.json")), json.load(open(f"{d}/t.json"))["sources"]), (["man"], "def"))

    def test_what_was_changed_by_hand_is_listed_and_missed_when_lost(self):
        with tempfile.TemporaryDirectory() as d:
            built, mine = project(f"{d}/built"), project(f"{d}/mine", **BY_HAND)
            self.assertEqual(H.by_hand(built, TABLE), [])
            self.assertEqual(H.by_hand(mine, TABLE), [("man", "clips in models/man_made.glb; clips set for wave; its proportions"), ("kit_hat", "moved on its bone (2)"), ("man_stout", "a model of its own on models/man.glb")])
            self.assertEqual(H.lost(mine, mine, TABLE), {})
            self.assertEqual(H.lost(mine, built, TABLE), {"man": "models/man_made.glb, the clip of wave, its proportions", "kit_hat": "how it is moved on its bone", "man_stout": "the model", "models/man_made.glb": "the file"})

    def test_the_kits_own_table_is_whole(self):
        t = H.load()
        self.assertTrue(len(t) > 1000 and t["hero"]["file"] == "models/human_m.glb" and len(t["wizard"]["bone_scales"]) == 13)
        self.assertFalse([i for i, m in t.items() if any(f.endswith(H.MADE) for f in m["clip_files"]) or any(c.get("as_made") for c in m["clips"])])

    @unittest.skipUnless(apply, "apply.py needs numpy")
    def test_apply_keeps_the_files_and_races_of_what_was_made_by_hand(self):
        class Ed:
            """The editor's agent server, with a race."""
            def __init__(self):
                self.done = []

            def call(self, tool, timeout=0, **a):
                self.done.append((tool, a.get("id") or a.get("def", {}).get("id"), a.get("def")))
                if tool == "list_defs":
                    return "human"
                if tool == "get_def" and a["kind"] == "races":
                    return json.dumps(dict(id="human", bodies_male=["hero", "hero_stout", "gone"], bodies_female=[]))
                if tool == "get_def" and a["id"] == "gone":
                    raise SystemExit("no such model")
                return "{}" if tool != "get_def" else json.dumps(dict(id=a["id"]))
        with tempfile.TemporaryDirectory() as d:
            root = project(f"{d}/p", more='\n    (\n        id: "own",\n        file: "models/kit_old_a.glb",\n    ),', files=["kit_old_a.glb", "kit_old_b.glb", "kit_old_a_made.glb"])
            with open(f"{root}/defs/models.ron", "a") as f:
                f.write("".join(f'(id: "{i}", file: "models/{i}.glb")\n' for i in ("kit_old_a", "kit_old_b")))
            ed = Ed()
            apply.prune(ed, root)
            self.assertEqual(sorted(os.listdir(f"{root}/models")), ["kit_old_a.glb", "kit_old_a_made.glb"])
            apply.set_races(ed)
            (_, _, race), = [x for x in ed.done if x[0] == "upsert_def" and x[1] == "human"]
            self.assertEqual((race["bodies_male"][0], race["bodies_male"][-1], "gone" in race["bodies_male"]), ("hero", "hero_stout", False))


if __name__ == "__main__":
    unittest.main(warnings="ignore")
