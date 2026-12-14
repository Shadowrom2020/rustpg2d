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
  `aim` (its own clip with the downward stroke aimed at a face in front, `meshclips.aim_at_face`: written as `Aimed_<clip>`),
  `kit` (`kit_clips.glb`); grounded False for one whose heights stay (a jump); a stroke mark `FAST` or `LOW` is found in the clip.
- the builds (`BUILDS`: strong, heavy): every body also comes reshaped (`reshape.py`), an entry of its own (`<bid>_<build>`, ids
  `<figure>_<build>` and `<p>_<build>`) with `base` and `build` saying what it is made of."""

# Bone scales of a slighter figure of the cast (`cast(kind="slim")`: the elder, the priest, the wizard): widths about the bones, the joints
# where they were (`ModelDef.bone_scales`). (bone, width, depth); left and right alike. The broader cast stand on the reshaped builds.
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


BONE_BUILDS = {
    "slim": build(spine=((.86, .84), (.86, .84), (.84, .82)), hips=(.88, .86), arms=(.84, .84), legs=(.86, .86), neck=.92),
}

# The builds every body comes in besides its present one (the lightest, named slim; the dwarves' and half-orcs' present bodies are already
# muscular and stay their lightest): reshaped from it (`reshape.py`, the same skeleton, weights and texture). The player picks one in the
# creator (the races list all three per sex); a build is a look only. What a build shares with its body: the clip file (the joints are
# where they were) but for `ARMS_OUT`, the texture and masks, and the head pieces that don't lie on the body (short hair, the bun, the
# mohawk, the short beard, the helmet, the hats); what it has of its own: the body file (its neck), every outfit, the cloak, the plate, the
# hood (its cape lies on the shoulders), the tail and the hair and beards that hang on sway chains over the back and chest (`BUILD_HEAD`).
BUILDS = ("strong", "heavy")
# The races whose present body is muscular already: their lightest build is named "Sturdy", not "Slim" (`build_name`).
STURDY = ("dwarf", "half_orc")
BUILD_HEAD = {("hair", "long"), ("hair", "shoulder_length"), ("hair", "ponytail"), ("beard", "long"), ("headwear", "hood")}
# The clips a build plays with its arms held out from the body by this many degrees (the upper arm turned out about the chest's front, the
# forearm with it): a heavy belly or a strong back would take the swinging forearms in (`meshclips.arms_out`). Written into the build's
# own small clip file (`<p>_clips.glb`, those clips and its sit only, named `<clip>_<build>`), beside its body's.
ARMS_OUT = {"strong": 4.0, "heavy": 9.0}
ARMS_OUT_CLIPS = ("Idle_3", "Walking", "Running", "Sneaky_Walk", "Sneaky_Walk_inplace", "Hit_Reaction", "Axe_Breathe_and_Look_Around")
# The sitting clips (the animation `sit`: chairs, benches, stools) a build plays with its arms turned out just so far that its forearms and
# hands go no deeper into its fuller lap, belly and chest than its body's own do in the same sit (`meshclips.arms_clear`, solved per
# build: a fixed angle that cleared a heavy man's belly spread a strong woman's arms wide). In the build's own clip file too, `<clip>_<build>`.
ARMS_OUT_SIT = ("sit_straight",)
# The plate fitted to a build (`meshyarmour.fit`): each plate widened about its bone (the cuirass about the torso's middle line: width,
# depth) after it is carried over, so the build reads in armour too (a rigid shell carried by the surface alone hid it).
BUILD_PLATE = {"strong": dict(torso=(1.06, 1.04), pauldrons=1.1, arms=1.08, legs=1.04),
               "heavy": dict(torso=(1.08, 1.12), pauldrons=1.04, arms=1.06, legs=1.07)}
# The races whose builds' plate is not widened but follows the body (`meshyarmour.follow`): fitted on the sturdy body, then moved as the
# body moved into the build (a deeper chest and broader shoulders, a belly, thicker limbs), `gain` times, the pauldrons scaled about the
# shoulder joint. Widened, the dwarves' and half-orcs' three builds looked alike in plate.
PLATE_FOLLOWS = ("dwarf", "half_orc")
BUILD_PLATE_FOLLOW = {"strong": dict(gain=1.0, pauldrons=1.2, pauldrons_out=.015, chest=.5, chest_back=.2, chest_wide=.12),
                      "heavy": dict(gain=1.0, pauldrons=1.06, belly=.55, belly_back=.25, belly_wide=.25)}
# And per race and sex (True: the women), what differs from those (`plate_follow`). `arms`, `legs`: the limbs' plates thickened about their
# bones besides (the followed moves fell short of the build's upper arms and thighs, whose tops came through); `yoke`: the cuirass's top over
# the shoulders raised and pushed out; `seat`: the faulds pushed back round the seat; `waist`, `under`: a woman's breastplate drawn in at
# the waist and under the bust by these instead of `WAIST` and `UNDER` (the heavy belly kept). The dwarf women's builds read apart as the
# men's do (strong: broader and further out in the pauldrons, deeper and wider in the chest; heavy: round over the belly), the half-orcs'
# plate holds their fuller shoulders, upper arms, thighs and seat.
BUILD_PLATE_FOLLOW_BY = {
    ("dwarf", True, "strong"): dict(pauldrons=1.28, pauldrons_out=.025, chest=.8, chest_wide=.18, arms=1.06, legs=1.04, yoke=.15),
    ("dwarf", True, "heavy"): dict(belly=.8, belly_wide=.35, waist=.06, under=.08),
    ("half_orc", False, "heavy"): dict(arms=1.08, legs=1.07, pauldrons=1.17, yoke=.1),
    ("half_orc", True, "strong"): dict(arms=1.08, legs=1.1, pauldrons=1.2, pauldrons_out=-.015, yoke=.15, chest=.7, chest_wide=.16),
    ("half_orc", True, "heavy"): dict(arms=1.06, legs=1.15, seat=.3),
}


def plate_follow(bid):
    """The numbers of `BUILD_PLATE_FOLLOW` for build body `bid`, with its race's and sex's own of `BUILD_PLATE_FOLLOW_BY` over them."""
    spec = BODIES[bid]
    return dict(BUILD_PLATE_FOLLOW[spec["build"]], **BUILD_PLATE_FOLLOW_BY.get((spec["race"], spec["female"], spec["build"]), {}))


# The races whose men grow no beard (the maintainer's rule of 2026-12-13: elves grow none; half-elves, halflings, dwarves of both
# sexes, humans, half-orcs, gnomes and tieflings may choose one, dragonborn and the other women have none). No beard pieces are made for
# them (2026-12-14: the elves' four were removed; the drow's figure is an elf's and wears none).
BEARDLESS = ("elf",)


def grows_beards(bid):
    """Whether body `bid` gets beard pieces: a man of a race not in `BEARDLESS`, or a woman offered beards (the dwarves); never a dragonborn."""
    spec = BODIES[bid]
    return (not spec["female"] or bool(spec.get("beards"))) and not spec.get("dragon") and spec["race"] not in BEARDLESS


def build_name(bid, build):
    """A body's name for the creator's Body row (its figure's `name`): the build alone, as the row stands under the race already ("Slim",
    "Strong", "Heavy"); the lightest build of the races in `STURDY`, already muscular, is "Sturdy"."""
    return "Sturdy" if build == "slim" and bid.rsplit("_", 1)[0] in STURDY else build.capitalize()


# The game's animations and the clips they play (the kit's names: kit.CLIPS and kit.build_clips). Every body's own file holds the same
# twenty clips (CLIP_SET: what Meshy animates for a body, at most twenty), so nothing is carried from one body to another; the kit's
# scripted clips (`kit_clips.glb`: the smith's blow, hoeing, kneading, sweeping, reading, carrying, the spear's) are moved onto each.
CLIP_SET = ("Idle_3", "Walking", "Running", "Sneaky_Walk", "Hit_Reaction", "Dead", "Right_Hand_Sword_Slash", "Heavy_Hammer_Swing", "Thrust_Slash",
            "Archery_Shot", "Right_Jab_from_Guard", "mage_soell_cast_3", "Axe_Breathe_and_Look_Around", "Sword_Parry", "Sword_Parry_Backward",
            "sit_straight", "Sit_and_Drink", "Lie_Down_Hands_Spread", "fish", "Jump_with_Arms_Open")
# A stroke mark found in the clip itself (where the right hand moves fastest, or comes lowest after its highest), for work clips that
# are attacks too (mining with the hammer's swing). Felling (`chop`) is a clip of its own, made on each body's skeleton ("chop":
# `meshclips.chop`, the two-handed chop at a trunk, its stroke at 0: the blade in the trunk).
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
        "chop": ("chop", "Chop", 20, 0.0), "mine": ("aim", "Heavy_Hammer_Swing", 12, LOW),
        "sit": ("own", "sit_straight", 8), "sleep": ("lie", "Lie_Down_Hands_Spread", 8),
        "read": ("kit", "Read", 8), "carry": ("kit", "Carry", 8), "walk_carry": ("kit", "Walk_carry", 12), "rest_spear": ("kit", "Rest_spear", 8),
        "walk_spear": ("kit", "Walk_spear", 12),
        "sweep": ("kit", f"Sweep_medium_{m}", 20), "craft": ("kit", f"Forge_medium_{m}", 20, 0.0), "farm": ("kit", f"Hoe_medium_{m}", 20, 0.0),
        "knead": ("kit", f"Knead_medium_{m}", 20),
    }


MAN = clips_of("m", sneak="Sneaky_Walk_inplace")
WOMAN = clips_of("f")
# Clips of the set no animation plays yet (kept in the clip file: a creator may map them). Lie_Down_Hands_Spread lies on the floor
# where the feet are; `sleep` is its last frame held still, turned so the head lies behind the figure and raised onto a mattress
# (`meshclips.lying`, where "lie"): the game draws a sleeper facing away from the bed's head, so the head lies on the pillow.
UNMAPPED = ("Sit_and_Drink", "Lie_Down_Hands_Spread")
# A bed's mattress above the floor (world pixels, as the engine's `MATTRESS`): a sleeper's pose is raised by it.
MATTRESS = 10.0

# How far apart a sitter's knees stay (meshclips.knees_in: the share of the knee's way out beyond its hip joint that is kept). Meshy's
# sits spread the knees some 60 cm: a skirt or a robe can't hang from knees so far apart, and a woman in a dress sits with them together.
SIT_KNEES_F = {"sit_straight": .1, "Sit_and_Drink": .1}
SIT_KNEES_M = {"sit_straight": .45, "Sit_and_Drink": .45}

# `wings`: the kit's build whose wings a winged figure on this body wears (a sprite on the halfling woman).
# The chairs' seat in model units (where the human's chair sit puts the seat); a short race's `seat` names the clips raised onto it.
SEAT = 0.392
# `cloak_hem`: the cloak's hem above the ground (parts of the height; .05 by default): the short races' end above the ankles, so a
# sitter's cloak on the raised seat doesn't pile on the floor behind the chair. `held`: how big what the hands hold is drawn
# (`ModelDef.held_scale`: items are sized for a grown human; a halfling's or a gnome's sword is smaller, a dwarf's a little).
SHORT = dict(seat=("sit_straight",), wings="small", cloak_hem=.1, held=.72)

HANDS = dict(knuckle=0.67, radius=0.155, curl=3.1, thumb=0.55, thumb_side=0.13)

# What a race's file needs before it is read as a body (`meshprep.py`): the 24-bone files (elves, half-elves, halflings, gnomes) are
# rigged under an armature scaled to centimetres and have no end bones (added there); their sneak moves forward (played in place); some
# name the chair sit otherwise, and the halfling woman has a floor sit only (the halfling man's chair sit is moved onto her, her own
# kept as `sit_ground`); the chair sit leans forward most of its length (its upright start is taken: `trim`); the gnome woman's file
# has split corners (welded).
CHAIR = {"Chair_Sit_Idle_M": "sit_straight"}
UPRIGHT = {"sit_straight": (0.0, 1.25)}
PREP = dict(in_place=("Sneaky_Walk",), neck_skin=True)
HALFLING_F = dict(clips_of("f"), sit_ground=("own", "Sit_Cross_Legged", 8))

BODIES = {
    "human_m": dict(source="base/human_male.glb", race="human", female=False, name="Human", stand=1.7467, height=41.0, ids=("hero", "human_m"), hands=HANDS, cuts=dict(collar=(0.013, 0.22, 0.5, 0.032), cuff=0.018), skin=dict(), hair_uv=None, clips=MAN, sit_knees=SIT_KNEES_M),
    "human_f": dict(source="base/human_female.glb", race="human", female=True, name="Human (female)", stand=1.7069, height=40.0, ids=("heroine", "human_f"), hands=HANDS, cuts=dict(collar=(0.013, 0.22, 0.5, 0.032), cuff=0.018), skin=dict(), hair_uv=None, clips=WOMAN, sit_knees=SIT_KNEES_F),
}


def race(bid, source, name, female, stand, height, ids, prep=PREP, clips=None, **more):
    """A race's body: the human's numbers but where `more` says otherwise."""
    d = dict(source=source, race=bid.rsplit("_", 1)[0], female=female, name=name, stand=stand, height=height, ids=ids, hands=HANDS,
             cuts=dict(collar=(0.013, 0.22, 0.5, 0.032), cuff=0.018), skin=dict(), hair_uv=None, clips=clips or (WOMAN if female else clips_of("m")),
             sit_knees=SIT_KNEES_F if female else SIT_KNEES_M, prep=prep)
    d.update(more)
    BODIES[bid] = d


# `tail`: a tail of that kind (`tails.py`: thin with a spade, thick); `ears`: pointed ears on the mesh (head pieces leave them out: `meshprep.ear_test`); `beards`: a woman offered beards (the dwarves).
# Heights as the kit's races stood beside the human (SRD: a dwarf 4 to 5 ft, a halfling about 3, a gnome 3 to 4, an elf a little under a
# human, a half-elf a human's): `stand` in model units, `height` in world pixels (23.5 a unit, as the human's).
race("dwarf_m", "base/dwarf_male.glb", "Dwarf", False, 1.376, 32.5, ("dwarf", "dwarf_m"), **dict(SHORT, wings="dwarf", held=.85))
race("dwarf_f", "base/dwarf_female.glb", "Dwarf (female)", True, 1.3479, 31.5, ("dwarf_f", "dwarf_f"), beards=True, **dict(SHORT, wings="dwarf", held=.85))
race("elf_m", "base/elf_male.glb", "Elf", False, 1.70, 40.0, ("elf", "elf_m"), ears=True)
race("elf_f", "base/elf_female.glb", "Elf (female)", True, 1.66, 39.0, ("elf_f", "elf_f"), ears=True)
race("halfelf_m", "base/half_elf_male.glb", "Half-elf", False, 1.7467, 41.0, ("halfelf", "halfelf_m"), prep=dict(PREP, clip_names=CHAIR, trim=UPRIGHT), ears=True)
race("halfelf_f", "base/half_elf_female.glb", "Half-elf (female)", True, 1.7069, 40.0, ("halfelf_f", "halfelf_f"), prep=dict(PREP, clip_names=CHAIR, trim=UPRIGHT), ears=True)
race("halfling_m", "base/halfling_male.glb", "Halfling", False, 1.1407, 27.0, ("halfling", "halfling_m"), prep=dict(PREP, clip_names=CHAIR, trim=UPRIGHT), **SHORT, ears=True)
race("halfling_f", "base/halfling_female.glb", "Halfling (female)", True, 1.1182, 26.5, ("halfling_f", "halfling_f"), clips=HALFLING_F,
     prep=dict(PREP, borrow={"sit_straight": ("base/halfling_male.glb", "Chair_Sit_Idle_M")}, trim=UPRIGHT), **SHORT, ears=True)
race("gnome_m", "base/gnome_male.glb", "Gnome", False, 1.22, 28.5, ("gnome", "gnome_m"), prep=dict(PREP, clip_names=CHAIR, trim=UPRIGHT, head_tris=2200), **SHORT, ears=True)
race("gnome_f", "base/gnome_female.glb", "Gnome (female)", True, 1.20, 28.0, ("gnome_f", "gnome_f"), prep=dict(PREP, clip_names=CHAIR, trim=UPRIGHT, weld=True, head_tris=2200), **SHORT, ears=True)
# The tall races (heights as Meshy made them: a half-orc or a dragonborn man 1.9 m, a woman 1.8, a tiefling 1.7). `horns`: horns on the head
# (hair, hoods and helmets leave room round them: `meshprep.horn_test`); `tusks`: a beard leaves them free and the helmet's face is open;
# `dragon`: no hair and no beards, the hood and the helmet open over the snout; `tones`: the creator's skin colours (else the human's), the
# dragonborn's set by their ancestry; `skin`'s `green`: the skin mask takes green skin (`meshbody.skin_mask`). The half-orc's files have split corners (welded). The half-orcs are new ids: `orc` and `orc_f` stay
# the orc's figures (the monsters).
TALL = dict(prep=dict(PREP, clip_names=CHAIR, trim=UPRIGHT))
WELDED = dict(prep=dict(PREP, clip_names=CHAIR, trim=UPRIGHT, weld=True))
GREENS = ["#7d9a62", "#6a8a52", "#8aa06a", "#5e7a54", "#96a078"]
# (the tieflings' deep reds and the dragonborn's scales are darker than a human's skin: the skin mask takes them darker and less coloured)
DEEP = dict(dark=.08, sat=.08)
REDS = ["#b0483e", "#8f3a4a", "#a0584e", "#7a3a5a", "#c06a4a"]
race("half_orc_m", "base/half_orc_male.glb", "Half-orc", False, 1.9, 44.5, ("half_orc", "half_orc_m"), **WELDED, ears=True, tusks=True, tones=GREENS, skin=dict(green=True, sat=.06))
race("half_orc_f", "base/half_orc_female.glb", "Half-orc (female)", True, 1.8, 42.5, ("half_orc_f", "half_orc_f"), **WELDED, ears=True, tusks=True, tones=GREENS, skin=dict(green=True, sat=.06))
race("tiefling_m", "base/tiefling_male.glb", "Tiefling", False, 1.7, 40.0, ("tiefling", "tiefling_m"), **TALL, ears=True, horns=True, tones=REDS, skin=DEEP, tail="thin")
race("tiefling_f", "base/tiefling_female.glb", "Tiefling (female)", True, 1.7, 40.0, ("tiefling_f", "tiefling_f"), **TALL, ears=True, horns=True, tones=REDS, skin=DEEP, tail="thin")
race("dragonborn_m", "base/dragonborn_male.glb", "Dragonborn", False, 1.9, 44.5, ("dragonborn", "dragonborn_m"), **TALL, dragon=True, tones=[], skin=DEEP, tail="thick")
race("dragonborn_f", "base/dragonborn_female.glb", "Dragonborn (female)", True, 1.8, 42.5, ("dragonborn_f", "dragonborn_f"), **TALL, dragon=True, tones=[], skin=DEEP, tail="thick")


# Every body's builds (after the bodies: an entry each, made of its body by `reshape.py`; `name` names its pieces: "Clothes (human, strong)").
for _bid in list(BODIES):
    _spec = BODIES[_bid]
    for _build in BUILDS:
        _fid, _p = _spec["ids"]
        BODIES[f"{_bid}_{_build}"] = dict(_spec, base=_bid, build=_build, ids=(f"{_fid}_{_build}", f"{_p}_{_build}"), name=f"{_spec['name']}, {_build}")
