"""The bodies made from supplied base meshes (`meshbody.py`): one entry each, everything that body needs as numbers, so the next race
is a new entry here, not new code. Lengths are in parts of the standing height unless said otherwise; heights of cuts are measured
from the joints they name.

- `source`: the base mesh (`base/`), rigged on the kit's bone names (Meshy's rig, no finger bones), with its clips.
- `stand`, `height`: its standing height in model units (the kit's figure of that race and sex, so heights agree with the other races)
  and in world pixels (the definition's `height`).
- `ids`: the model ids it becomes (the kit's ids of that race and sex, so characters, races and saves keep naming them) and the
  prefix of its pieces' files and ids.
- `hands`: the fist (`Body.close_hands`): where the knuckles are and the curl's radius in parts of the hand bone's length, how far the
  fingers turn and the thumb turns in (radians), how far to the thumb's side a vertex is the thumb's.
- `cuts`: `collar` (below the neck joint, how much lower in front per unit forward, how much higher to the sides per unit out, the width
  in the middle that stays level), `cuff` (the hands' line: how far up the forearm from the wrist).
- `skin`: the skin mask's colour tests (`meshbody.skin_mask`); `hair_uv`: where painted hair is in the picture (texture boxes, u0 v0 u1 v1)
  for the hair mask, or none.
- `clips`: animation -> (where from, clip, frames a second[, the stroke mark[, grounded]]): `own` (its file: the twenty clips of `CLIP_SET`),
  `kit` (`kit_clips.glb`); grounded False for one whose heights stay (a jump); a stroke mark `FAST` or `LOW` is found in the clip.
- `builds`: the creator's builds as bone scales (`bone_scales` of the definitions: widths about the bones, joints stay)."""

# Bone scales of the builds (the kit's KIND_MODS read as widths: slim thinner everywhere, sturdy a deeper belly and broader frame,
# muscular a wider chest and thicker arms and thighs). (bone, width, depth); left and right alike.
SPINE = ("Spine", "Spine01", "Spine02")
ARMS = ("Arm", "ForeArm")
LEGS = ("UpLeg", "Leg")


def build(spine=(1, 1, 1), hips=(1, 1), arms=(1, 1), legs=(1, 1), neck=1.0, shoulders=1.0):
    """Bone scales: `spine` the three spine bones' width and depth from the chest down ((w, d) each), the hips, arms, legs, the neck."""
    out = [dict(bone=b, width=w, depth=d) for b, (w, d) in zip(SPINE, spine)]
    out.append(dict(bone="Hips", width=hips[0], depth=hips[1]))
    for side in ("Left", "Right"):
        out += [dict(bone=side + b, width=arms[0] if k == 0 else (arms[0] + 1) / 2, depth=arms[1] if k == 0 else (arms[1] + 1) / 2) for k, b in enumerate(ARMS)]
        out += [dict(bone=side + b, width=legs[0] if k == 0 else (legs[0] + 1) / 2, depth=legs[1] if k == 0 else (legs[1] + 1) / 2) for k, b in enumerate(LEGS)]
        out.append(dict(bone=side + "Shoulder", width=shoulders, depth=shoulders))
    if neck != 1.0:
        out.append(dict(bone="neck", width=neck, depth=neck))
    return [b for b in out if (b["width"], b["depth"]) != (1, 1)]


BUILDS = {
    "slim": build(spine=((.86, .84), (.86, .84), (.84, .82)), hips=(.88, .86), arms=(.84, .84), legs=(.86, .86), neck=.92),
    "sturdy": build(spine=((1.1, 1.14), (1.14, 1.24), (1.16, 1.3)), hips=(1.12, 1.16), arms=(1.1, 1.1), legs=(1.1, 1.1), neck=1.06),
    "muscular": build(spine=((1.16, 1.12), (1.1, 1.06), (1.02, 1.0)), hips=(1.02, 1.0), arms=(1.2, 1.18), legs=(1.08, 1.08), neck=1.1, shoulders=1.08),
}

# The game's animations and the clips they play (the kit's names: kit.CLIPS and kit.build_clips). Every body's own file holds the same
# twenty clips (CLIP_SET: what Meshy animates for a body, at most twenty), so nothing is carried from one body to another; the kit's
# scripted clips (`kit_clips.glb`: the smith's blow, hoeing, kneading, sweeping, reading, carrying, the spear's) are moved onto each.
CLIP_SET = ("Idle_3", "Walking", "Running", "Sneaky_Walk", "Hit_Reaction", "Dead", "Right_Hand_Sword_Slash", "Heavy_Hammer_Swing", "Thrust_Slash",
            "Archery_Shot", "Right_Jab_from_Guard", "mage_soell_cast_3", "Axe_Breathe_and_Look_Around", "Sword_Parry", "Sword_Parry_Backward",
            "sit_straight", "Sit_and_Drink", "Lie_Down_Hands_Spread", "fish", "Jump_with_Arms_Open")
# A stroke mark found in the clip itself (where the right hand moves fastest, or comes lowest after its highest), for work clips that
# are attacks too (felling with the sword's slash, mining with the hammer's swing).
FAST, LOW = "fast", "low"


def clips_of(sex, sneak="Sneaky_Walk"):
    """animation -> (where from, clip, frames a second[, the stroke mark[, grounded]])."""
    m = "f" if sex == "f" else "m"
    return {
        "walk": ("own", "Walking", 12), "run": ("own", "Running", 12), "idle": ("own", "Idle_3", 8), "hurt": ("own", "Hit_Reaction", 12),
        "attack": ("own", "Right_Hand_Sword_Slash", 12), "attack_1h": ("own", "Right_Hand_Sword_Slash", 12), "attack_2h": ("own", "Heavy_Hammer_Swing", 12),
        "attack_thrust": ("own", "Thrust_Slash", 12), "attack_bow": ("own", "Archery_Shot", 12), "attack_cast": ("own", "mage_soell_cast_3", 12),
        "attack_unarmed": ("own", "Right_Jab_from_Guard", 12),
        "idle_1h": ("own", "Axe_Breathe_and_Look_Around", 8), "idle_2h": ("own", "Axe_Breathe_and_Look_Around", 8),
        "block_shield": ("own", "Sword_Parry_Backward", 12), "block_weapon": ("own", "Sword_Parry", 12), "block_2h": ("own", "Sword_Parry", 12),
        "sneak": ("own", sneak, 12), "die": ("own", "Dead", 12),
        "jump": ("own", "Jump_with_Arms_Open", 12, None, False), "fish": ("own", "fish", 12),
        "chop": ("own", "Right_Hand_Sword_Slash", 12, FAST), "mine": ("own", "Heavy_Hammer_Swing", 12, LOW),
        "sit": ("own", "sit_straight", 8),
        "read": ("kit", "Read", 8), "carry": ("kit", "Carry", 8), "walk_carry": ("kit", "Walk_carry", 12), "rest_spear": ("kit", "Rest_spear", 8),
        "walk_spear": ("kit", "Walk_spear", 12),
        "sweep": ("kit", f"Sweep_medium_{m}", 20), "craft": ("kit", f"Forge_medium_{m}", 20, 0.0), "farm": ("kit", f"Hoe_medium_{m}", 20, 0.0),
        "knead": ("kit", f"Knead_medium_{m}", 20),
    }


MAN = clips_of("m", sneak="Sneaky_Walk_inplace")
WOMAN = clips_of("f")
# Clips of the set no animation plays yet (kept in the clip file: a creator may map them). Lie_Down_Hands_Spread lies on the floor
# where the feet are: as `sleep` it put sleepers beside the bed; without a `sleep` clip the engine lays the standing pose on the mattress.
UNMAPPED = ("Sit_and_Drink", "Lie_Down_Hands_Spread")

# How far apart a sitter's knees stay (meshclips.knees_in: the share of the knee's way out beyond its hip joint that is kept). Meshy's
# sits spread the knees some 60 cm: a skirt or a robe can't hang from knees so far apart, and a woman in a dress sits with them together.
SIT_KNEES_F = {"sit_straight": .1, "Sit_and_Drink": .1}
SIT_KNEES_M = {"sit_straight": .45, "Sit_and_Drink": .45}

HANDS = dict(knuckle=0.67, radius=0.155, curl=3.1, thumb=0.55, thumb_side=0.13)

BODIES = {
    "human_m": dict(source="base/human_male.glb", race="human", female=False, name="Human", stand=1.7467, height=41.0, ids=("hero", "human_m"), hands=HANDS, cuts=dict(collar=(0.013, 0.22, 0.5, 0.032), cuff=0.018), skin=dict(), hair_uv=None, clips=MAN, sit_knees=SIT_KNEES_M),
    "human_f": dict(source="base/human_female.glb", race="human", female=True, name="Human (female)", stand=1.7069, height=40.0, ids=("heroine", "human_f"), hands=HANDS, cuts=dict(collar=(0.013, 0.22, 0.5, 0.032), cuff=0.018), skin=dict(), hair_uv=None, clips=WOMAN, sit_knees=SIT_KNEES_F),
}
