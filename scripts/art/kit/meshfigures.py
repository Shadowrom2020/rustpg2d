"""meshfigures.py --out DIR [BODY...] [--steps body,clips,outfits,heads]: builds the figures made from supplied base meshes
(`bodies.py`) into DIR/models and DIR/meshfigures.json (their model definitions), as `build.py` does for the kit's own.

Per body (`<p>` its pieces' prefix, `human_m`):
- `<p>.glb`: the head, the neck down to the collar and the hands from the cuffs, the fingers closed (`meshbody.Body.close_hands`);
  its picture is the base mesh's colour picture at 1024 px with a strip of plain colours below it (the garments' colours, so a piece
  that shows skin and cloth is one textured mesh), `<p>_skin_mask.png` and (when it has painted hair) `<p>_hair_mask.png` in that layout;
- `<p>_clips.glb`: its clips (`meshclips.py`);
- `<p>_<style>.glb`: an outfit (`garments.py`), the skin it leaves bare included;
- `<p>_hair_<style>.glb`, `<p>_beard_<kind>.glb`, `<p>_<headwear>.glb` (`headpieces.py`).
The definitions: the body under its kit id (`hero`), its pieces.

A build (`bodies.BUILDS`: `human_m_strong`…) is a body of its own, its base mesh reshaped (`reshape.py`) after the cut: its body file,
outfits, cloak, plate, tail and the head pieces of `bodies.BUILD_HEAD`; it shares its body's clip file (beside a small one of its own with
the arms held out: `bodies.ARMS_OUT`), texture masks and the other head pieces."""
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import bodies as B  # noqa: E402
import figure as F  # noqa: E402
import meshbody as mb  # noqa: E402
import meshclips as mc  # noqa: E402

TEX = 1024
STEPS = ["body", "clips", "outfits", "cloak", "heads"]
STRIP = 32           # the plain colours' strip under the picture: swatches STRIP px square
PALETTE_W = TEX // STRIP


def strip_layout():
    """The texture's height and the v of the picture's bottom: the picture is squeezed into the rows above the strip (the engine keeps
    textures of at most 1024 px a side), its texture coordinates with it."""
    return TEX, (TEX - STRIP) / TEX


# A swatch is a ramp of its colour, darker to the left (the shade baked into a garment picks its place along it): the colour itself
# lies at FULL of the way along.
SHADE = (.58, 1.08)
FULL = (1 - SHADE[0]) / (SHADE[1] - SHADE[0])
EDGE = 4             # (pixels kept off a swatch's sides: the mipmaps don't mix neighbours)


class Palette:
    """Plain colours as swatches of the strip: each colour's texture coordinate (with a shade: 0 its darkest, 1 its lightest)."""

    def __init__(self, colours):
        self.colours = list(dict.fromkeys(tuple(c) for c in colours))
        assert len(self.colours) <= PALETTE_W, "too many plain colours for the strip"

    def uv(self, colour, shade=None):
        k = self.colours.index(tuple(colour))
        h, _ = strip_layout()
        s = FULL if shade is None else float(np.clip(shade, 0, 1))
        return ((k * STRIP + EDGE + s * (STRIP - 2 * EDGE)) / TEX, (h - STRIP / 2) / h)

    def paint(self, img):
        """`img` (TEX square) with the strip below it."""
        from PIL import Image
        h, _ = strip_layout()
        out = Image.new("RGB", (TEX, h), (0, 0, 0))
        pic = img.resize((TEX, h - STRIP), Image.LANCZOS)
        out.paste(pic, (0, 0))
        # (the strip past the swatches: the picture's bottom row carried down, not black, which the mipmaps would bleed)
        out.paste(pic.crop((0, h - STRIP - 1, TEX, h - STRIP)).resize((TEX, STRIP)), (0, h - STRIP))
        for k, c in enumerate(self.colours):
            t = np.clip((np.arange(STRIP) - EDGE + .5) / (STRIP - 2 * EDGE), 0, 1)
            level = SHADE[0] + t * (SHADE[1] - SHADE[0])
            row = np.clip(np.outer(level, c), 0, 255).astype(np.uint8)
            out.paste(Image.fromarray(np.repeat(row[None], STRIP, 0)), (k * STRIP, h - STRIP))
        return out


def prepare(bid):
    """The body of `bid` scaled, cut at the collar and the cuffs, its hands closed (a build: its body's, then reshaped). Returns (body, grip)."""
    spec = B.BODIES[bid]
    if spec.get("build"):
        return reshaped(bid)
    body = mb.Body(f"{HERE}/{spec['source']}", spec["stand"], spec.get("prep"))
    H = body.height()
    drop, tilt, side, flat = spec["cuts"]["collar"]
    neck = body.joint("neck")
    y0 = neck[1] - drop * H
    body.collar = lambda P: P[:, 1] - (y0 - tilt * np.clip(P[:, 2] - neck[2], 0, None) + side * np.clip(np.abs(P[:, 0]) - flat * H, 0, None))
    body.cut(body.collar, body.in_zones("head", "chest") & (body.P[:, 1] > neck[1] - 0.12 * H))
    cuff = spec["cuts"]["cuff"] * H

    def cuff_field(P):
        out = np.zeros(len(P))
        for s in ("Left", "Right"):
            w, e = body.joint(f"{s}Hand"), body.joint(f"{s}ForeArm")
            u = (w - e) / np.linalg.norm(w - e)
            m = (P[:, 0] >= 0) == (s == "Left")
            out[m] = (P[m] - w) @ u + cuff
        return out
    body.cuff = cuff_field
    body.cut(cuff_field, body.in_zones("fore", "hand"))
    grip = body.close_hands(spec["hands"])
    body.grip = grip
    body.sit_knees = dict(spec.get("sit_knees", {}))
    body.cloak_hem = spec.get("cloak_hem", .05)
    body.bid = bid
    return body, grip


def reshaped(bid):
    """A build's body: its base body as `prepare` makes it, reshaped by `reshape.py` (only positions and normals change)."""
    import reshape
    spec = B.BODIES[bid]
    body, grip = prepare(spec["base"])
    D = reshape.reshape(body, reshape.spec(spec["female"], spec["build"]))
    # (the collar line is a field over positions: asked at a reshaped point, it is asked where that point was, so a raised trapezius doesn't
    # cross it and leave a ragged edge between the body file's neck and an outfit's collar)
    old, P1 = body.collar, body.P.copy()

    def collar(Q, old=old, P1=P1, D=D):
        Q = np.asarray(Q, float)
        out = np.empty(len(Q))
        for i in range(0, len(Q), 2048):
            q = Q[i:i + 2048]
            d2 = ((q[:, None, :] - P1[None]) ** 2).sum(-1)
            out[i:i + 2048] = old(q - D[d2.argmin(1)])
        return out
    body.collar = collar
    body.bid = bid
    return body, grip


def head_tris(body):
    """The triangles of the body's own file: above the collar, and the hands past the cuffs."""
    C = body.P[body.T].mean(1)
    z = body.tri_zone()
    head = (z == mb.ZONES.index("head")) & (body.collar(C) > 0)
    hands = np.isin(z, [mb.ZONES.index("fore"), mb.ZONES.index("hand")]) & (body.cuff(C) > 0)
    # (a neck triangle the collar's cut left on the chest's bones)
    high = (z == mb.ZONES.index("chest")) & (body.collar(C) > 0)
    return head | hands | high


def pictures(bid, body, out, palette):
    """The texture (picture + strip, JPEG for the body, PNG where exact plain colours matter) and the masks. Returns their files."""
    spec = B.BODIES[bid]
    p = spec["ids"][1]
    img = mb.colour_picture(body, TEX)
    full = palette.paint(img)
    skin, share = mb.skin_mask(img, spec["skin"])
    if spec.get("build"):
        # (a build's texture is its body's: the masks are its body's files)
        bp = B.BODIES[spec["base"]]["ids"][1]
        files = {"skin": f"models/{bp}_skin_mask.png"}
        if mb.hair_mask(img, spec) is not None:
            files["hair"] = f"models/{bp}_hair_mask.png"
        return full, files, share
    from PIL import Image
    h, _ = strip_layout()
    sm = Image.new("L", (TEX, h), 0)
    sm.paste(skin.resize((TEX, h - STRIP), Image.LANCZOS), (0, 0))
    sm.save(f"{out}/models/{p}_skin_mask.png", optimize=True)
    files = {"skin": f"models/{p}_skin_mask.png"}
    hm = mb.hair_mask(img, spec)
    if hm is not None:
        m = Image.new("L", (TEX, h), 0)
        m.paste(hm.resize((TEX, h - STRIP), Image.LANCZOS), (0, 0))
        m.save(f"{out}/models/{p}_hair_mask.png", optimize=True)
        files["hair"] = f"models/{p}_hair_mask.png"
    return full, files, share


def uv_into(UV):
    """Texture coordinates of the picture into the picture + strip layout."""
    _, vmax = strip_layout()
    return np.c_[UV[:, 0], UV[:, 1] * vmax]


def write_body(bid, body, out, full):
    spec = B.BODIES[bid]
    p = spec["ids"][1]
    sel = np.where(head_tris(body))[0]
    P, N, T, J, W, UV, _ = mb.sub(body, sel)
    jpg = mb.image_bytes(full, "JPEG", quality=90)
    n = mb.write_piece(f"{out}/models/{p}.glb", body, p, P, N, T, J, W, UV=uv_into(UV), image=jpg, mime="image/jpeg")
    print(f"  models/{p}.glb: {len(P)} vertices, {len(T)} triangles, {n // 1024} KB")
    return sel


def stroke_mark(body, skel, frames, how):
    """Where (0..1) a clip's stroke lands: the right hand at its fastest (`FAST`) or at its lowest after its highest (`LOW`)."""
    j = body.names.index("RightHand")
    y = np.array([skel.world(f)[j][:3, 3] for f in frames])
    if how == B.FAST:
        v = np.linalg.norm(np.diff(y, axis=0), axis=1)
        k = int(np.argmax(v)) + 1
    else:
        top = int(np.argmax(y[:, 1]))
        k = top + int(np.argmin(y[top:, 1]))
    return round(k / max(len(frames) - 1, 1), 3)


def own_clip(bid, body, dst, own, where, clip, grounded=True, anim=None):
    """A clip of the body's own file (`where` "own" or "aim") as the body plays it: (times, frames): a downward stroke aimed at a face in
    front, a sitter's knees drawn together, the feet on the ground, a short body's chair sit raised onto the chairs' seat."""
    spec = B.BODIES[bid]
    frames = mc.own(own[clip], body.k)
    if where == "aim":
        # (a downward stroke aimed at a face in front: mining at a rock face, not into the ground)
        frames = (frames[0], mc.aim_at_face(body, dst, frames[1]))
    if clip in body.sit_knees:
        # (a sitter's knees drawn together: B.BODIES' `sit_knees`)
        frames = (frames[0], mc.knees_in(dst, frames[1], body.sit_knees[clip]))
    times, fr = frames
    if grounded:
        fr, low = mc.ground(body, dst, fr)
        print(f"  {anim or '-':15s} {where:5s} {clip:30s} {times[-1]:5.2f}s feet were {low.min() * 100:+.1f} .. {low.max() * 100:+.1f} cm")
    if clip in spec.get("seat", ()):
        # (a short body's chair sit: on the chairs' seat, its feet hanging: meshprep.on_seat)
        import meshprep
        fr = meshprep.on_seat(body, dst, fr, B.SEAT)
    return times, fr


def sit_depth(base, clip):
    """How deep the forearms and hands of body `base` go into its trunk and thighs in its own sitting clip `clip` (`meshclips.arm_depth`):
    what its builds' sits are held to (`meshclips.arms_clear`)."""
    body, _ = prepare(base)
    dst = mc.Skel.of_body(body)
    _, fr = own_clip(base, body, dst, body.src.clips(), "own", clip)
    return mc.arm_depth(body, dst, fr[0])


def kit_clips_file():
    """The kit's clip file as the build writes it (`kit_clips.glb`: the clips the scripted ones are moved from): the starter library's when
    it holds the build's bytes; else (`compact_models` stored it tightly: keys left out, rotations as 16-bit numbers, so the clips moved
    from it came out a little different) written again by `clips.write` into the temporary folder (the same sources give the same bytes)."""
    import hashlib
    import tempfile
    rel = "models/kit_clips.glb"   # (kit.CLIP_FILE)
    lib = f"{HERE}/../../../assets/starter_library/{rel}"
    want = json.load(open(f"{HERE}/manifest.json"))["files"][rel]["sha256"]
    if hashlib.sha256(open(lib, "rb").read()).hexdigest() == want:
        return lib
    path = os.path.join(tempfile.gettempdir(), "rustpg-kit-embedded", f"{want}_kit_clips.glb")
    if not (os.path.exists(path) and hashlib.sha256(open(path, "rb").read()).hexdigest() == want):
        import clips as kit_clips
        os.makedirs(os.path.dirname(path), exist_ok=True)
        kit_clips.write(path)
    return path


def clips(bid, body, out):
    """The clip file: every animation's clip on this body's skeleton, feet on the ground, and the clips of its set no animation plays.
    Returns (animation -> clip name, animation -> stroke mark found). A build's: only the clips of `bodies.ARMS_OUT_CLIPS`, with the arms
    held out (`meshclips.arms_out`), and its sit (`bodies.ARMS_OUT_SIT`), the arms turned out until the forearms are no deeper in the
    fuller lap and belly than its body's are (`meshclips.arms_clear`), named `<clip>_<build>`; the rest it plays from its body's file."""
    spec = B.BODIES[bid]
    p = spec["ids"][1]
    build = spec.get("build")
    dst = mc.Skel.of_body(body)
    own = body.src.clips()
    kit_g = mb.Glb(kit_clips_file())
    kit_src = mc.Skel.of_file(kit_g)
    kit_clips = kit_g.clips()
    made, done, marks = {}, {}, {}
    entries = list(spec["clips"].items()) + [(None, ("own", c, 8)) for c in B.UNMAPPED if c in own]
    if build:
        entries = [(a, e) for a, e in spec["clips"].items() if e[0] == "own" and e[1] in B.ARMS_OUT_CLIPS + B.ARMS_OUT_SIT]
    for anim, entry in entries:
        where, clip = entry[0], entry[1]
        key = (where, clip)
        if key not in done:
            if where == "lie":
                # (asleep: the lying-down clip's end, still, the head behind, on a mattress: B.MATTRESS in model units)
                times, fr = mc.own(own[clip], body.k)
                frames = mc.lying(body, dst, fr, B.MATTRESS * spec["stand"] / spec["height"])
                done[key] = "Sleep"
                made["Sleep"] = frames
                print(f"  {anim:15s} lie   {clip:30s} its last frame, lying on a mattress")
                continue
            grounded = entry[4] if len(entry) > 4 else True
            if where == "chop":
                # (the two-handed chop, made on this skeleton from its idle's first key: meshclips.chop)
                idle = spec["clips"]["idle"]
                _, ifr = own_clip(bid, body, dst, own, idle[0], idle[1], False)
                times, fr, edge = mc.chop(body, dst, ifr[0], body.grip, spec.get("held", 1.0))
                fr, low = mc.ground(body, dst, fr)
                print(f"  {anim or '-':15s} {where:5s} {clip:30s} {times[-1]:5.2f}s feet were {low.min() * 100:+.1f} .. {low.max() * 100:+.1f} cm; "
                      f"the blade at the blow {edge[0] * 100:+.0f} {edge[1] * 100:.0f} {edge[2] * 100:.0f} cm (left, up, forward)")
            elif where in ("own", "aim"):
                times, fr = own_clip(bid, body, dst, own, where, clip, grounded, anim)
            else:
                times, fr = mc.retarget(kit_src, kit_clips[clip], dst)
                if grounded:
                    fr, low = mc.ground(body, dst, fr)
                    print(f"  {anim or '-':15s} {where:5s} {clip:30s} {times[-1]:5.2f}s feet were {low.min() * 100:+.1f} .. {low.max() * 100:+.1f} cm")
            name = f"Aimed_{clip}" if where == "aim" else clip
            if build and clip in B.ARMS_OUT_SIT:
                target = sit_depth(spec["base"], clip)
                fr, deg = mc.arms_clear(body, dst, fr, target)
                print(f"  {anim}: the arms out {deg:.1f} degrees (the forearms {target * 100:.2f} cm deep on average, as its body's)")
                name = f"{clip}_{build}"
            elif build:
                fr = mc.arms_out(dst, fr, B.ARMS_OUT[build])
                name = f"{clip}_{build}"
            done[key] = name
            made[name] = (times, fr)
        if anim and len(entry) > 3 and entry[3] in (B.FAST, B.LOW):
            marks[anim] = stroke_mark(body, dst, made[done[key]][1], entry[3])
            print(f"  {anim}: stroke at {marks[anim]}")
    n = mc.write(f"{out}/models/{p}_clips.glb", body, made)
    print(f"  models/{p}_clips.glb: {len(made)} clips, {n // 1024} KB")
    return {anim: done[(e[0], e[1])] for anim, e in spec["clips"].items() if (e[0], e[1]) in done}, marks


def clip_maps(bid, found, base=None):
    """The definition's clip rows; a build's (`base`: its body's rows) are its body's, those it made of its own in their place."""
    names, marks = found
    spec = B.BODIES[bid]
    if base is not None:
        return [dict(r, clip=names[r["anim"]]) if r["anim"] in names else r for r in base]
    out = []
    for anim, e in spec["clips"].items():
        d = dict(anim=anim, clip=names[anim], fps=float(e[2]))
        hit = marks.get(anim, e[3] if len(e) > 3 and not isinstance(e[3], str) else None)
        if hit is not None:
            d["hit"] = hit
        out.append(d)
    return out


def main():
    args = sys.argv[1:]
    out = args[args.index("--out") + 1]
    steps = args[args.index("--steps") + 1].split(",") if "--steps" in args else STEPS
    wanted = [a for k, a in enumerate(args) if not a.startswith("--") and args[k - 1] not in ("--out", "--steps", "--styles")] or list(B.BODIES)
    os.makedirs(f"{out}/models", exist_ok=True)
    state = json.load(open(f"{out}/meshfigures.json")) if os.path.exists(f"{out}/meshfigures.json") else {}
    import garments
    palette = Palette(garments.ALL_COLOURS)
    for bid in wanted:
        print(bid, flush=True)
        body, grip = prepare(bid)
        st = state.setdefault(bid, {})
        st["grip"] = grip
        full, masks, share = pictures(bid, body, out, palette)
        st["masks"] = masks
        print(f"  skin mask: {share * 100:.0f} % of the picture; grip {grip}")
        if "body" in steps:
            write_body(bid, body, out, full)
        if "clips" in steps:
            st["clips"] = clip_maps(bid, clips(bid, body, out))
        if "outfits" in steps:
            styles = args[args.index("--styles") + 1].split(",") if "--styles" in args else None
            made = garments.build_all(bid, body, out, full, palette, styles)
            old = [d for d in st.get("pieces", []) if d["id"] not in {m["id"] for m in made}]
            st["pieces"] = old + made
        if "cloak" in steps:
            made = [garments.cloak(bid, body, out)]
            st["pieces"] = [d for d in st.get("pieces", []) if d["id"] not in {m["id"] for m in made}] + made
        if "heads" in steps:
            import headpieces
            made = headpieces.build_all(bid, body, out)
            st["pieces"] = [d for d in st.get("pieces", []) if d["id"] not in {m["id"] for m in made}] + made
        json.dump(state, open(f"{out}/meshfigures.json", "w"), indent=1)


def build_one(out, bid, base=None):
    """Every step for body `bid` into `out`: its state (meshfigures.json's entry). A build needs its body's state (`base`: the clip rows)."""
    import garments
    import headpieces
    import tails
    palette = Palette(garments.ALL_COLOURS)
    spec = B.BODIES[bid]
    body, grip = prepare(bid)
    st = dict(grip=grip)
    full, masks, _ = pictures(bid, body, out, palette)
    st["masks"] = masks
    write_body(bid, body, out, full)
    p = spec["ids"][1]
    if spec.get("build"):
        st["clips"] = clip_maps(bid, clips(bid, body, out), base["clips"])
        st["clip_files"] = base["clip_files"] + [f"models/{p}_clips.glb"]
    else:
        st["clips"] = clip_maps(bid, clips(bid, body, out))
        st["clip_files"] = [f"models/{p}_clips.glb"]
    st["pieces"] = garments.build_all(bid, body, out, full, palette) + [garments.cloak(bid, body, out)] + headpieces.build_all(bid, body, out)
    tail = tails.build(bid, body, out, full)
    if tail:
        st["pieces"] = tails.hide_under(st["pieces"]) + [tail]
        st["parts"] = [tail["id"]]
    # (the Meshy files this process took: build.py marks them in the manifest, and a spawned process has its own meshyhair.TAKEN)
    import meshyhair
    st["taken"] = sorted(meshyhair.TAKEN)
    return st


def own_temp(folder):
    """A mesh process's temporary folder: its own under the build's, so no process writes a file (`kitlib.embedded`,
    `kit_clips_file`) another is reading."""
    import tempfile
    tempfile.tempdir = os.path.join(folder, str(os.getpid()))
    os.makedirs(tempfile.tempdir, exist_ok=True)


def build_bodies(jobs, group, args):
    """`build_one` for every body of `group` in `jobs` processes side by side, saying each as it comes. A body that fails ends the
    build with its name; a process that was killed (out of memory) does too (multiprocessing's Pool would wait for it for ever)."""
    import concurrent.futures
    import multiprocessing
    import tempfile
    done, failed = {}, []
    with tempfile.TemporaryDirectory() as tmp:
        # spawned, not forked: a fork after numpy's threads ran can leave a child waiting on a lock forever
        with concurrent.futures.ProcessPoolExecutor(jobs, multiprocessing.get_context("spawn"), own_temp, (tmp,)) as pool:
            waiting = {pool.submit(build_one, *args(b)): b for b in group}
            for f in concurrent.futures.as_completed(waiting):
                try:
                    done[waiting[f]] = f.result()
                    print(f"  body {waiting[f]} done ({len(done)} of {len(group)})", flush=True)
                except Exception as e:
                    failed.append(f"{waiting[f]}: {type(e).__name__}: {e}")
                except SystemExit as e:
                    failed.append(f"{waiting[f]}: {e}")
    if failed:
        raise SystemExit(f"building {len(failed)} of {len(group)} mesh bodies failed:\n" + "\n".join(failed))
    return [done[b] for b in group]


def build_into(out, wanted=None):
    """Every step for every body (or `wanted`) into `out` (build.py's folder): returns the state (meshfigures.json's). The bodies first,
    then their builds (each takes its body's clip rows); in `$KIT_MESH_JOBS` processes side by side (numpy only, a few GB each; `build.py`
    sets 4)."""
    os.makedirs(f"{out}/models", exist_ok=True)
    wanted = list(wanted or B.BODIES)
    jobs = int(os.environ.get("KIT_MESH_JOBS", "1"))
    state = {}
    bases = [b for b in wanted if not B.BODIES[b].get("build")]
    builds = [b for b in wanted if B.BODIES[b].get("build")]
    missing = sorted({B.BODIES[b]["base"] for b in builds} - set(bases))
    if missing:
        raise SystemExit(f"a build needs its body built with it: {', '.join(missing)}")
    for group, args in ((bases, lambda b: (out, b)), (builds, lambda b: (out, b, state[B.BODIES[b]["base"]]))):
        if jobs > 1 and len(group) > 1:
            done = build_bodies(jobs, group, args)
        else:
            done = [build_one(*args(b)) for b in group]
        for st in done:
            import meshyhair
            meshyhair.TAKEN.update(st.pop("taken", ()))
        state.update(zip(group, done))
    state = {b: state[b] for b in wanted}
    json.dump(state, open(f"{out}/meshfigures.json", "w"), indent=1)
    return state


def body_of(fid):
    """The mesh body a kit figure id stands on (`hero` -> `human_m`), or None."""
    for bid, spec in B.BODIES.items():
        if spec["ids"][0] == fid:
            return bid
    return None


def figure_def(state, bid, fid, name, kind=None, outfit=None, hair=None, beard=None, headwear=None, cloak=False, colors=None, skin=None, playable=False,
               scale=1.0, fits_more=()):
    """A figure on body `bid` (a race's body, one of its builds, or one of the cast): its file and clips, its build's bone scales, the
    pieces it wears, the colours it gives them."""
    spec = B.BODIES[bid]
    st = state[bid]
    base, p = spec["ids"]
    colors = colors or {}
    have = {d["id"] for d in st["pieces"]}
    # (a build wears its body's head pieces where it has none of its own)
    bp = B.BODIES[spec["base"]]["ids"][1] if spec.get("build") else p
    have_base = {d["id"] for d in state[spec["base"]]["pieces"]} if spec.get("build") else have

    def piece(pid):
        if pid in have:
            return pid
        if spec.get("build") and pid.startswith(p + "_") and f"{bp}_{pid[len(p) + 1:]}" in have_base:
            return f"{bp}_{pid[len(p) + 1:]}"
        raise SystemExit(f"{fid}: no piece {pid} on {bid}")
    parts = [piece(f"{p}_{outfit}")] if outfit else []
    parts += [piece(f"{p}_hair_{hair}")] if hair else []
    parts += [piece(f"{p}_beard_{beard}")] if beard else []
    parts += [piece(f"{p}_{headwear}")] if headwear else []
    if spec.get("tail") and fid not in __import__("tails").NO_TAIL:
        parts.append(piece(f"{p}_tail"))
    if cloak is True:
        parts.append(piece(f"{p}_cloak"))
    elif cloak:
        parts.append(f"kit_{cloak}_{spec.get('wings', 'medium')}_{'f' if spec['female'] else 'm'}")
    tones = tones_of(spec)
    sk = colors.get("skin", skin)
    feats = [dict(name="skin", shades=[], colors=tones, mask=st["masks"]["skin"]) | ({"default": list(F.rgb(sk))} if sk else {})]
    for f in ("hair", "clothing", "wings"):
        if colors.get(f):
            feats.append(dict(name=f, shades=[], default=list(F.rgb(colors[f]))))
    d = dict(id=fid, name=name, file=f"models/{p}.glb", clip_files=st["clip_files"], height=round(spec["height"] * scale * 2) / 2, clips=st["clips"],
             features=feats, stand=spec["stand"], grip=st["grip"], parts=parts)
    if spec.get("held", 1) != 1:
        d["held_scale"] = spec["held"]
    if playable:
        d["playable"] = True
    if spec["female"]:
        d["female"] = True
    if kind:
        d["bone_scales"] = B.BONE_BUILDS[kind]
    return d


def piece_defs(state, people):
    """The pieces of every body, each fitting the figures on that body (`people`: figure id -> body); a body's pieces its builds have none
    of their own of (the short hair, the hats…) fit the figures on its builds too."""
    out = []
    for bid, st in state.items():
        spec = B.BODIES[bid]
        p = spec["ids"][1]
        fits = {fid for fid, b in people.items() if b == bid}
        for d in st["pieces"]:
            f = set(fits)
            for build in B.BUILDS:
                bb = f"{bid}_{build}"
                if bb in B.BODIES and not spec.get("build"):
                    bpre = B.BODIES[bb]["ids"][1]
                    own = {x["id"][len(bpre) + 1:] for x in state.get(bb, {}).get("pieces", [])}
                    if bb in state and d["id"][len(p) + 1:] not in own:
                        f |= {fid for fid, b in people.items() if b == bb}
            part = dict(d["part"], fits=sorted(f))
            out.append(dict(d, part=part))
    return out


if __name__ == "__main__":
    main()


def definitions(state):
    """The model definitions (kit.json's shape) of the built bodies in `state` (meshfigures.json)."""
    import garments
    defs = []
    for bid, st in state.items():
        spec = B.BODIES[bid]
        base, p = spec["ids"]
        masks = st.get("masks", {})
        skin = dict(name="skin", shades=[], colors=tones_of(spec), default=None, mask=masks.get("skin"))
        feats = [skin]
        if masks.get("hair"):
            feats.append(dict(name="hair", shades=[], colors=[list(c) for c in garments.HAIRS], mask=masks["hair"]))
        else:
            feats.append(dict(name="hair", shades=[]))
        feats.append(dict(name="clothing", shades=[]))
        bodies = [base]               # (the builds by bone scales left with the old figures; the cast may still have a build: `kind`)
        own_parts = st.get("parts", [])
        for k, bodyid in enumerate(bodies):
            kind = None if k == 0 else list(B.BONE_BUILDS)[k - 1]
            d = dict(id=bodyid, name=spec["name"] + (f" ({kind})" if kind else ""), file=f"models/{p}.glb", clip_files=[f"models/{p}_clips.glb"], height=spec["height"],
                     clips=st.get("clips", []), features=[{kk: v for kk, v in f.items() if v not in (None, [])} | {"shades": f["shades"]} for f in feats],
                     playable=True, stand=spec["stand"], grip=st["grip"], parts=own_parts)
            if spec.get("held", 1) != 1:
                d["held_scale"] = spec["held"]
            if spec["female"]:
                d["female"] = True
            if kind:
                d["bone_scales"] = B.BONE_BUILDS[kind]
            defs.append(d)
        for piece in st.get("pieces", []):
            defs.append(dict(piece, part=dict(piece["part"], fits=bodies + piece["part"].get("fits_more", []))))
    return defs


def tones_of(spec):
    """The creator's skin colours on a body: its race's (`tones`, hex; none for the dragonborn, whose ancestry sets them), else the human's."""
    if "tones" in spec:
        return [list(F.rgb(c)) for c in spec["tones"]]
    return [list(c) for c in SKIN_TONES]


# The creator's skin tones (the kit's SKINS, light to dark).
SKIN_TONES = [(246, 208, 176), (242, 196, 155), (232, 184, 138), (208, 144, 104), (181, 121, 76), (141, 90, 59), (90, 58, 36)]
