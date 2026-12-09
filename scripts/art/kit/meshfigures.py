"""meshfigures.py --out DIR [BODY...] [--steps body,clips,outfits,heads]: builds the figures made from supplied base meshes
(`bodies.py`) into DIR/models and DIR/meshfigures.json (their model definitions), as `build.py` does for the kit's own.

Per body (`<p>` its pieces' prefix, `human_m`):
- `<p>.glb`: the head, the neck down to the collar and the hands from the cuffs, the fingers closed (`meshbody.Body.close_hands`);
  its picture is the base mesh's colour picture at 1024 px with a strip of plain colours below it (the garments' colours, so a piece
  that shows skin and cloth is one textured mesh), `<p>_skin_mask.png` and (when it has painted hair) `<p>_hair_mask.png` in that layout;
- `<p>_clips.glb`: its clips (`meshclips.py`);
- `<p>_<style>.glb`: an outfit (`garments.py`), the skin it leaves bare included;
- `<p>_hair_<style>.glb`, `<p>_beard_<kind>.glb`, `<p>_<headwear>.glb` (`headpieces.py`).
The definitions: the body under its kit id (`hero`) with its builds (`hero_slim`…: bone scales), its pieces."""
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import bodies as B  # noqa: E402
import meshbody as mb  # noqa: E402
import meshclips as mc  # noqa: E402

TEX = 1024
STRIP = 32           # the plain colours' strip under the picture: swatches STRIP px square
PALETTE_W = TEX // STRIP


def strip_layout():
    """The texture's height and the v of the picture's bottom: the picture is squeezed into the rows above the strip (the engine keeps
    textures of at most 1024 px a side), its texture coordinates with it."""
    return TEX, (TEX - STRIP) / TEX


class Palette:
    """Plain colours as swatches of the strip: each colour's texture coordinate."""

    def __init__(self, colours):
        self.colours = list(dict.fromkeys(tuple(c) for c in colours))
        assert len(self.colours) <= PALETTE_W, "too many plain colours for the strip"

    def uv(self, colour):
        k = self.colours.index(tuple(colour))
        h, _ = strip_layout()
        return ((k + 0.5) * STRIP / TEX, (h - STRIP / 2) / h)

    def paint(self, img):
        """`img` (TEX square) with the strip below it."""
        from PIL import Image
        h, _ = strip_layout()
        out = Image.new("RGB", (TEX, h), (0, 0, 0))
        out.paste(img.resize((TEX, h - STRIP), Image.LANCZOS), (0, 0))
        for k, c in enumerate(self.colours):
            out.paste(Image.new("RGB", (STRIP, STRIP), c), (k * STRIP, h - STRIP))
        return out


def prepare(bid):
    """The body of `bid` scaled, cut at the collar and the cuffs, its hands closed. Returns (body, grip)."""
    spec = B.BODIES[bid]
    body = mb.Body(f"{HERE}/{spec['source']}", spec["stand"])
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


def clips(bid, body, out):
    """The clip file: every animation's clip on this body's skeleton, feet on the ground."""
    spec = B.BODIES[bid]
    p = spec["ids"][1]
    dst = mc.Skel.of_body(body)
    own = body.src.clips()
    other_spec = B.BODIES[spec["other"]]
    other_src = mb.Glb(f"{HERE}/{other_spec['source']}")
    other_body = None
    kit_g = mb.Glb(f"{HERE}/../../../assets/starter_library/models/kit_clips.glb")
    kit_src = mc.Skel.of_file(kit_g)
    kit_clips = kit_g.clips()
    made, done = {}, {}
    for anim, entry in spec["clips"].items():
        where, clip = entry[0], entry[1]
        key = (where, clip)
        if key in done:
            continue
        if where == "own":
            frames = mc.own(own[clip], body.k)
        elif where == "other":
            if other_body is None:
                other_body = mb.Body(f"{HERE}/{other_spec['source']}", other_spec["stand"])
            frames = mc.retarget(mc.Skel.of_body(other_body), other_src.clips()[clip], dst, k_src=other_body.k)
        else:
            frames = mc.retarget(kit_src, kit_clips[clip], dst)
        times, fr = frames
        grounded = entry[4] if len(entry) > 4 else True
        if grounded:
            fr, low = mc.ground(body, dst, fr)
            print(f"  {anim:15s} {where:5s} {clip:30s} {times[-1]:5.2f}s feet were {low.min() * 100:+.1f} .. {low.max() * 100:+.1f} cm")
        name = clip if where == "own" else f"{clip}"
        done[key] = name
        made[name] = (times, fr)
    n = mc.write(f"{out}/models/{p}_clips.glb", body, made)
    print(f"  models/{p}_clips.glb: {len(made)} clips, {n // 1024} KB")
    return {anim: done[(e[0], e[1])] for anim, e in spec["clips"].items()}


def clip_maps(bid, names):
    spec = B.BODIES[bid]
    out = []
    for anim, e in spec["clips"].items():
        d = dict(anim=anim, clip=names[anim], fps=float(e[2]))
        if len(e) > 3 and e[3] is not None:
            d["hit"] = e[3]
        out.append(d)
    return out


def main():
    args = sys.argv[1:]
    out = args[args.index("--out") + 1]
    steps = args[args.index("--steps") + 1].split(",") if "--steps" in args else ["body", "clips"]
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
        if "heads" in steps:
            import headpieces
            made = headpieces.build_all(bid, body, out)
            st["pieces"] = [d for d in st.get("pieces", []) if d["id"] not in {m["id"] for m in made}] + made
        json.dump(state, open(f"{out}/meshfigures.json", "w"), indent=1)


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
        skin = dict(name="skin", shades=[], colors=[list(c) for c in SKIN_TONES], default=None, mask=masks.get("skin"))
        feats = [skin]
        if masks.get("hair"):
            feats.append(dict(name="hair", shades=[], colors=[list(c) for c in garments.HAIRS], mask=masks["hair"]))
        else:
            feats.append(dict(name="hair", shades=[]))
        feats.append(dict(name="clothing", shades=[]))
        bodies = [base] + [f"{base}_{k}" for k in B.BUILDS]
        own_parts = st.get("parts", [])
        for k, bodyid in enumerate(bodies):
            kind = None if k == 0 else list(B.BUILDS)[k - 1]
            d = dict(id=bodyid, name=spec["name"] + (f" ({kind})" if kind else ""), file=f"models/{p}.glb", clip_files=[f"models/{p}_clips.glb"], height=spec["height"],
                     clips=st.get("clips", []), features=[{kk: v for kk, v in f.items() if v not in (None, [])} | {"shades": f["shades"]} for f in feats],
                     playable=True, stand=spec["stand"], grip=st["grip"], parts=own_parts)
            if spec["female"]:
                d["female"] = True
            if kind:
                d["bone_scales"] = B.BUILDS[kind]
            defs.append(d)
        for piece in st.get("pieces", []):
            defs.append(dict(piece, part=dict(piece["part"], fits=bodies + piece["part"].get("fits_more", []))))
    return defs


# The creator's skin tones (the kit's SKINS, light to dark).
SKIN_TONES = [(246, 208, 176), (242, 196, 155), (232, 184, 138), (208, 144, 104), (181, 121, 76), (141, 90, 59), (90, 58, 36)]
