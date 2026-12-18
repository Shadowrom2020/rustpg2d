"""blender -b -P meshyhead_bl.py -- JOB.json: one reference head made a kit head (meshyhead.py writes the job and explains it).

1. The bust is read and squared (`square`: its plane of symmetry made x = 0, upright); a mouth it has open is closed (`jaw`: what lies under
   the line from the hinge to the mouth's slit turns up about the hinge, the tusks with it).
2. Placed: scaled so the head (chin's underside to crown) is `size` model units tall (`widen` wider than the reference), its chin on the
   kit's chin (`lift` higher), the back of its skull `dz` behind... at the kit's (so a deep face reaches forward, the skull stays over the
   shoulders).
3. The neck: everything under the jaw line (`jawline`: a profile from under the chin, along the jaw's lower border to its angle under the
   ear, then to the base of the skull) is the bust's neck and clothes and goes; the kit's neck column (`Figure.neck_line`, leaning
   forward under the jaw by `lean`) is added and both are remeshed into one surface (`remesh`). The chin's underside, the jaw's angle and
   the skull's base stay the reference's; where they meet the column a fillet is smoothed (`fillet`, model units).
4. Decimated to `faces` triangles; tusks (`tusks`: curved cones from the lower lip's corners) added; the face split and painted as the
   kit's heads are (smooth.py `face_split`, `face_paint`) from meshyhead.py's map at the reference's landmarks.
5. Weighted to the kit's Head and neck bones (`weights`: the head above the jaw line, the neck below, blended over a band), the shade
   baked against the outfit (smooth.py `shade`), written as a kit head file (armature, one material per kit colour)."""
import json
import math
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

job = json.load(open(sys.argv[sys.argv.index("--") + 1]))
sys.path.insert(0, job["kit"])
import face as FM  # noqa: E402
import meshyhead as MH  # noqa: E402
import smooth as SM  # noqa: E402
from figure import IVORY, SKIN, V  # noqa: E402

K = 10.0                       # everything is worked on ten times larger (Blender's smoothing ignores very small faces), then scaled back
_maps = {}


def face_map(spec):
    key = json.dumps(spec, sort_keys=True)
    if key not in _maps:
        _maps[key] = MH.make_face_map(spec)
    return _maps[key][0]


FM.face_map = face_map


def smoothstep(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


REMESH_MAX = 330000       # the most vertices the remeshed head keeps into the fillet's smoothing (memory: about 6 GB there)


def mem(tag):
    """The process's memory now, a line of the log (each step's cost is seen)."""
    rss = next((ln.split()[1] for ln in open("/proc/self/status") if ln.startswith("VmRSS")), "0")
    print(f"STEP mem {tag}: {int(rss) / 1048576:.2f} GB", flush=True)


def get_co(me):
    co = np.empty(len(me.vertices) * 3)
    me.vertices.foreach_get("co", co)
    co = co.reshape(-1, 3)
    return np.stack([co[:, 0], co[:, 2], -co[:, 1]], 1)            # model axes: x, y up, z forward


def set_co(me, p):
    me.vertices.foreach_set("co", np.stack([p[:, 0], -p[:, 2], p[:, 1]], 1).reshape(-1))
    me.update()


def capsule(p, a, b, r):
    """Distance of points `p` from the segment a-b, less the radius there (< 0 inside the capsule)."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    d = b - a
    t = np.clip(((p - a) @ d) / max(d @ d, 1e-12), 0, 1)
    q = a + t[:, None] * d
    return np.linalg.norm(p - q, axis=1) - (r[0] + (r[1] - r[0]) * t)


def jaw_turn(p, j, w):
    """Points turned up about the jaw's hinge by `angle` x their weight (the (z, y) plane)."""
    hz, hy = j["hinge"]
    ang = math.radians(j["angle"]) * w
    dz, dy = p[:, 2] - hz, p[:, 1] - hy
    q = p.copy()
    q[:, 2] = hz + dz * np.cos(ang) - dy * np.sin(ang)
    q[:, 1] = hy + dz * np.sin(ang) + dy * np.cos(ang)
    return q


def onto_side(tree, pts, sink):
    """Points (model units) moved sideways onto the surface: a ray from outside the head (x = 0.5) in at each point's height and depth; the
    hit, `sink` deeper (in x). A point whose ray misses stays."""
    out = []
    for p, d in zip(pts, sink):
        x, y, z = (float(c) for c in p)
        side = 1.0 if x >= 0 else -1.0
        hit = tree.ray_cast(Vector((side * .5 * K, -z * K, y * K)), Vector((-side, 0, 0)))
        if hit[0] is not None:
            x = hit[0].x / K - side * d
        out.append((x, y, z))
    return out


def onto_front(tree, pts, sink):
    """Points moved back onto the surface seen from the front (a ray from z = 0.8 backwards), `sink` deeper."""
    out = []
    for p in pts:
        x, y, z = (float(c) for c in p)
        hit = tree.ray_cast(Vector((x * K, -.8 * K, y * K)), Vector((0, 1, 0)))
        if hit[0] is not None:
            z = -hit[0].y / K - sink
        out.append((x, y, z))
    return out


def tube(bm, pts, radii, seg=12):
    """A closed tube along points (model units) with a radius at each, into the bmesh (Blender's axes, x K)."""
    pts = [np.array(p, float) for p in pts]
    rings = []
    for q, (p, r) in enumerate(zip(pts, radii)):
        t = pts[min(q + 1, len(pts) - 1)] - pts[max(q - 1, 0)]
        t /= max(np.linalg.norm(t), 1e-9)
        a = np.cross(t, [0, 1.0, 0]) if abs(t[1]) < .9 else np.cross(t, [1.0, 0, 0])
        a /= np.linalg.norm(a)
        b = np.cross(t, a)
        ring = []
        for i in range(seg):
            w = p + max(r, 1e-5) * (math.cos(2 * math.pi * i / seg) * a + math.sin(2 * math.pi * i / seg) * b)
            ring.append(bm.verts.new((w[0] * K, -w[2] * K, w[1] * K)))
        rings.append(ring)
    for ra, rb in zip(rings, rings[1:]):
        for i in range(seg):
            bm.faces.new((ra[i], ra[(i + 1) % seg], rb[(i + 1) % seg], rb[i]))
    bm.faces.new(list(reversed(rings[0])))
    bm.faces.new(rings[-1])


def boundary_loops(bm):
    """The open edges as loops of vertices (in order)."""
    left = {e for e in bm.edges if e.is_boundary}
    out = []
    while left:
        e = left.pop()
        chain = [e.verts[0], e.verts[1]]
        while True:
            nxt = next((f for f in chain[-1].link_edges if f in left), None)
            if nxt is None:
                break
            left.discard(nxt)
            w = nxt.other_vert(chain[-1])
            if w is chain[0]:
                break
            chain.append(w)
        out.append(chain)
    return out


def fan_fill(bm, keep=()):
    """Every boundary loop holes_fill left open (a loop through a vertex twice) closed by a fan round its middle: the voxel remesh needs a
    closed surface, a fan that crosses itself does not matter to it. Returns how many loops."""
    left = {e for e in bm.edges if e.is_boundary and not (e.verts[0] in keep and e.verts[1] in keep)}
    loops = 0
    while left:
        e = left.pop()
        chain = [e.verts[0], e.verts[1]]
        while True:
            v = chain[-1]
            nxt = next((f for f in v.link_edges if f in left), None)
            if nxt is None:
                break
            left.discard(nxt)
            chain.append(nxt.other_vert(v))
            if chain[-1] is chain[0]:
                break
        if len(chain) < 3:
            continue
        mid = bm.verts.new(sum((v.co for v in chain[:-1]), chain[0].co * 0) / (len(chain) - 1))
        for a, b in zip(chain, chain[1:]):
            if a is not b:
                try:
                    bm.faces.new((a, b, mid))
                except ValueError:
                    pass
        loops += 1
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return loops


def despeckle(ob, cones, most=4):
    """Specks of the face map's colours gone back to skin: a few faces of an eye's, a brow's or the mouth's colour with only skin round them
    (a face deep in a crease under the eye takes the stroke's colour seen from the front: the dark dots under some of the women's eyes).
    The shapes added for the face (`cones`: nostrils, a dragon's eyes) are left alone."""
    me = ob.data
    mats = [p.material_index for p in me.polygons]
    skin = max(set(mats), key=mats.count)
    keep = set()
    for first, n, _ in cones:
        keep.update(range(first, first + n))
    nb = {}
    for e in me.edges:
        nb.setdefault(e.key, [])
    for p in me.polygons:
        for k in p.edge_keys:
            nb.setdefault(k, []).append(p.index)
    adj = [[] for _ in me.polygons]
    for fs in nb.values():
        for a_ in fs:
            adj[a_] += [b_ for b_ in fs if b_ != a_]
    seen, fixed = set(), 0
    for p in me.polygons:
        i = p.index
        if mats[i] == skin or i in seen or i in keep:
            continue
        isl, stack = [i], [i]
        seen.add(i)
        while stack:
            for j in adj[stack.pop()]:
                if j not in seen and mats[j] == mats[i] and j not in keep:
                    seen.add(j)
                    isl.append(j)
                    stack.append(j)
                    if len(isl) > most:
                        break
        if len(isl) > most:
            continue
        rim = {mats[j] for f in isl for j in adj[f] if j not in isl}
        if rim == {skin}:
            for f in isl:
                me.polygons[f].material_index = skin
            fixed += 1
    return fixed


def _filt(A, wa, we, fn):
    """A min or max filter over a field of elevations (clamped at the ends) by azimuths (round)."""
    out = A.copy()
    for s_ in range(-(wa // 2), wa // 2 + 1):
        out = fn(out, np.roll(A, s_, 1))
    res = out.copy()
    Pd = np.pad(out, ((we // 2, we // 2), (0, 0)), mode="edge")
    for s_ in range(we):
        res = fn(res, Pd[s_:s_ + len(A)])
    return res


def paint_horns(ob, x0, chin, crown, base, tip, curl=None, thin=.07, ring=.004, tip_from=.6, stand=.003, over=.68):
    """A tiefling's horns in colours of their own (`base`, `tip` beyond `tip_from` of the way along), not the skin's. The horn, high on the
    head, is what stands out of the skull by more than 3 mm (the skull: the first surface a ray from the head's middle meets, its narrow
    bumps taken off), with what is thinner than `thin` (its end, which lies along the skull) and what the job's `horn_cut` names (`curl`).
    Each horn's root is cut along the plane through the loop round its foot (moved `ring` toward the skull), so the border is a clean ring;
    the horn is the faces beyond the plane connected to the horn (far from the root the plane no longer decides: the sweep comes down
    behind it), so no skin specks on it and no horn colour on the scalp."""
    me = ob.data
    H = crown - chin

    def thickness(me_):
        """Per vertex: how far the surface goes in along its normal before it meets itself (a horn's width; the skull's is far more)."""
        Q = get_co(me_) / K
        tr = BVHTree.FromPolygons([Vector(q) for q in Q], [list(p.vertices) for p in me_.polygons])
        th = np.full(len(Q), 1.0)
        for v in me_.vertices:
            nv = v.normal
            d = -Vector((nv.x, nv.z, -nv.y))
            hit = tr.ray_cast(Vector(Q[v.index]) + d * 1e-4, d, .3)
            if hit[0] is not None:
                th[v.index] = hit[3]
        return Q, th
    P, th = thickness(me)
    high = P[:, 1] > chin + .4 * H                 # (the horns curl down behind the ears; the ears, thin too, are told apart below)
    nb = [[] for _ in range(len(P))]
    for e in me.edges:
        a_, b_ = e.vertices
        nb[a_].append(b_)
        nb[b_].append(a_)
    def comps(mask):
        seen = np.zeros(len(P), bool)
        got = []
        for s0 in np.nonzero(mask)[0]:
            if seen[s0]:
                continue
            comp, stack = [s0], [s0]
            seen[s0] = True
            while stack:
                for j in nb[stack.pop()]:
                    if mask[j] and not seen[j]:
                        seen[j] = True
                        comp.append(j)
                        stack.append(j)
            got.append(np.array(comp))
        return got
    # (the thin parts: the horns' ends; an ear reaches no higher than the brows)
    thin_parts = [c for c in comps(high & (th < thin)) if len(c) > 30 and P[c, 1].max() > chin + .85 * H]
    tv = np.zeros(len(P), bool)
    for c in thin_parts:
        tv[c] = True
    # (the skull: the first surface a ray from the head's middle meets, its narrow bumps (the horns' roots) taken off by a morphological
    # opening of that radius over elevation and azimuth; it misses the horns' ends, which lie along the skull: those are the thin parts)
    rel = np.abs(P[:, 0] - x0) < .1 * H
    back = float(P[(P[:, 1] > chin + .45 * H) & rel, 2].min())
    front = float(P[(P[:, 1] > chin + .5 * H) & rel, 2].max())
    C = np.array([x0, chin + .58 * H, (back + front) / 2 - .05 * H])
    AZ = np.linspace(-math.pi, math.pi, 145)[:-1]
    EL = np.linspace(-.9, 1.52, 72)
    tree = BVHTree.FromPolygons([Vector(q) for q in P], [list(p.vertices) for p in me.polygons])
    R = np.full((len(EL), len(AZ)), .1)
    for k_, el in enumerate(EL):
        for i_, az in enumerate(AZ):
            hit = tree.ray_cast(Vector(C), Vector((math.sin(az) * math.cos(el), math.sin(el), math.cos(az) * math.cos(el))))
            if hit[0] is not None:
                R[k_, i_] = hit[3]
    R = _filt(_filt(R, 13, 11, np.minimum), 13, 11, np.maximum)

    def excess(X):
        d = X - C
        r = np.linalg.norm(d, axis=1)
        el = np.arcsin(np.clip(d[:, 1] / np.maximum(r, 1e-9), -1, 1))
        az = np.arctan2(d[:, 0], d[:, 2])
        i_ = np.round((az + math.pi) / (2 * math.pi) * len(AZ)).astype(int) % len(AZ)
        k_ = np.clip(np.round((el - EL[0]) / (EL[1] - EL[0])), 0, len(EL) - 1).astype(int)
        return r - R[k_, i_]
    ex = excess(P)
    # (`curl`: the part of the horn the job's `horn_cut` names, its sweep down behind the ear, which lies on the skull: neither thin nor
    # standing out)
    cv = curl(P) if curl else np.zeros(len(P), bool)
    # (what stands out counts over the brows only: the brows, the nose and the cheeks stand out of the skull field too)
    over_ = P[:, 1] > chin + over * H
    horns = [c for c in comps(high & ((over_ & (ex > stand)) | tv | cv)) if tv[c].any()]
    out = []
    planes = []
    for comp in horns:
        # (the root: the horn's vertices with a neighbour that stands out less, the loop round its foot; the plane through them, facing
        # along the horn; `ring` moves it that much toward the skull)
        cs = set(comp.tolist())
        rp = np.array([i for i in comp if any(j not in cs for j in nb[i])])
        if len(rp) < 6:
            continue
        c0 = P[rp].mean(0)
        n = np.linalg.svd(P[rp] - c0)[2][2]
        if np.dot(P[comp].mean(0) - c0, n) < 0:
            n = -n
        c0 = c0 - n * ring
        reach = 1.6 * float(np.linalg.norm(P[rp] - c0, axis=1).max())
        planes.append((c0, n, reach, comp))
    bm = bmesh.new()
    bm.from_mesh(me)
    for c0, n, reach, _ in planes:
        cB = Vector((c0[0], -c0[2], c0[1])) * K
        nB = Vector((n[0], -n[2], n[1]))
        faces = [f for f in bm.faces if any((v.co - cB).length < reach * K for v in f.verts)]
        geom = list({e for f in faces for e in f.edges}) + faces + list({v for f in faces for v in f.verts})
        bmesh.ops.bisect_plane(bm, geom=geom, dist=1e-5 * K, plane_co=cB, plane_no=nB)
    bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 3])
    bm.to_mesh(me)
    bm.free()
    me.update()
    P, th = thickness(me)
    ex = excess(P)
    index = {mt.name.split(".")[0]: i for i, mt in enumerate(me.materials)}
    for name in (base, tip):
        if name not in index:
            mt = me.materials[0].copy()
            mt.name = name
            c = [int(name[i:i + 2], 16) / 255 for i in (1, 3, 5)]
            for nd in mt.node_tree.nodes if mt.use_nodes else ():
                if nd.type == "BSDF_PRINCIPLED":
                    nd.inputs["Base Color"].default_value = (c[0], c[1], c[2], 1.0)
            mt.diffuse_color = (c[0], c[1], c[2], 1.0)
            me.materials.append(mt)
            index[name] = len(me.materials) - 1
    fv = [list(p.vertices) for p in me.polygons]
    cen = np.array([P[v].mean(0) for v in fv])
    fex = np.array([ex[v].mean() for v in fv])
    fth = np.array([th[v].mean() for v in fv])
    cv = curl(P) if curl else np.zeros(len(P), bool)
    fcv = np.array([cv[v].mean() > .5 for v in fv])
    fover = cen[:, 1] > chin + over * H
    adj = [[] for _ in fv]
    by_edge = {}
    for p in me.polygons:
        for k_ in p.edge_keys:
            by_edge.setdefault(k_, []).append(p.index)
    for fs in by_edge.values():
        for a_ in fs:
            adj[a_] += [b_ for b_ in fs if b_ != a_]
    import heapq
    for c0, n, reach, comp in planes:
        side = (cen - c0) @ n
        # (the plane decides near the root only: the horn's sweep comes down behind it again, far from the root)
        hornish = (fth < thin) | fcv
        ok = ((side > 0) & (((fex > .001) & fover) | hornish)) | ((np.linalg.norm(cen - c0, axis=1) > reach) & (((fex > stand) & fover) | hornish))
        cs = set(comp.tolist())
        seeds = [f for f in range(len(fv)) if ok[f] and all(v in cs for v in fv[f])]
        horn = set(seeds)
        stack = list(seeds)
        while stack:
            for j in adj[stack.pop()]:
                if j not in horn and ok[j]:
                    horn.add(j)
                    stack.append(j)
        # (skin faces wholly among the horn's: part of it)
        for _ in range(3):
            add = {j for f in horn for j in adj[f] if j not in horn and side[j] > 0 and all(a_ in horn for a_ in adj[j])}
            horn |= add
        # (the way along the horn from its root: the darker tip beyond `tip_from` of the longest)
        hv = {v for f in horn for v in fv[f]}
        rootv = {v for f in horn for j in adj[f] if j not in horn for v in set(fv[f]) & set(fv[j])}
        dist = {v: 0.0 for v in rootv}
        heap = [(0.0, v) for v in rootv]
        vn = {}
        for f in horn:
            for a_ in fv[f]:
                vn.setdefault(a_, set()).update(fv[f])
        while heap:
            d0, v = heapq.heappop(heap)
            if d0 > dist.get(v, 9e9):
                continue
            for w in vn.get(v, ()):
                d1 = d0 + float(np.linalg.norm(P[w] - P[v]))
                if d1 < dist.get(w, 9e9):
                    dist[w] = d1
                    heapq.heappush(heap, (d1, w))
        top = max(dist.values()) if dist else 0.0
        ntip = 0
        for f in horn:
            far_ = np.mean([dist.get(v, 0.0) for v in fv[f]]) > tip_from * top
            me.polygons[f].material_index = index[tip if far_ else base]
            ntip += far_
        ring_y = float(c0[1])
        out.append(dict(faces=len(horn), tip=int(ntip), verts=len(hv), length=round(top, 4), root=[round(float(x), 4) for x in c0],
                        root_h=round((ring_y - chin) / H, 3), normal=[round(float(x), 3) for x in n]))
    return out


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    info = dict(name=job["name"])
    bpy.ops.import_scene.gltf(filepath=job["ref"])
    ob = next(o for o in bpy.context.scene.objects if o.type == "MESH")
    ob.data.transform(ob.matrix_world)
    ob.matrix_world = Matrix.Identity(4)
    me = ob.data
    info["reference_triangles"] = sum(len(q.vertices) - 2 for q in me.polygons)
    mem(f"read {info['reference_triangles']}")
    # 1. squared; the jaw closed
    sq = job["square"]
    p = MH.squared(MH.fitted(get_co(me), job.get("fit")), sq)
    tusks = [dict(t) for t in job["tusks"]]
    jl = np.array(job["jawline"], float)                         # (z, y) of the reference
    if job.get("jaw"):
        j = job["jaw"]
        hz, hy = j["hinge"]
        mz, my = j["mouth"]
        d = np.array([mz - hz, my - hy])
        d /= np.linalg.norm(d)
        nrm = np.array([d[1], -d[0]])
        if nrm[1] > 0:
            nrm = -nrm
        below = (p[:, 2] - hz) * nrm[0] + (p[:, 1] - hy) * nrm[1]
        w = smoothstep(-.015, .025, below) * smoothstep(hz - .04, hz + .1, p[:, 2])
        p = jaw_turn(p, j, w)
        # (the jaw line and the tusks' roots move with the jaw; a tusk's tip is turned as its root is, the whole tusk rides on the jaw)
        jl3 = np.stack([np.zeros(len(jl)), jl[:, 1], jl[:, 0]], 1)
        bl = (jl3[:, 2] - hz) * nrm[0] + (jl3[:, 1] - hy) * nrm[1]
        jl3 = jaw_turn(jl3, j, smoothstep(-.015, .025, bl) * smoothstep(hz - .04, hz + .1, jl3[:, 2]))
        jl = np.stack([jl3[:, 2], jl3[:, 1]], 1)
        for t in tusks:
            for key in ("a", "c", "b"):
                if t.get(key) is not None:
                    t[key] = jaw_turn(np.array([t[key]], float), j, np.ones(1))[0].tolist()
    if job.get("horn_cut"):
        # (horns that curl round the ear, shortened to one sweep: in side view a ram's horn winds round a middle `c` (z, y); its points lie
        # between the radii `r` from it, beyond `xmin` from the midline (the ears lie nearer the middle in side view, the skull nearer the
        # midline), above `ymin`. Their angle about the middle grows along the horn (0 forward, 90 up, 180 back, 270 down): what lies past
        # `theta` goes, and over the last `taper` degrees before it the horn's section shrinks to its middle, so it ends in a point)
        hc = job["horn_cut"]
        dz, dy = p[:, 2] - hc["c"][0], p[:, 1] - hc["c"][1]
        rr = np.hypot(dz, dy)
        th = np.degrees(np.arctan2(dy, dz)) % 360
        horn = (rr > hc["r"][0]) & (rr < hc["r"][1]) & (np.abs(p[:, 0]) > hc["xmin"]) & (p[:, 1] > hc["ymin"]) & (th > 120)
        # (a ring of the horn's surface at `theta` goes: the horn's end beyond it is then an island of its own, and islands other than the
        # head go with the crumbs below; the ears, nearer the midline, are not touched)
        cut_horn = horn & (np.abs(th - hc["theta"]) < 3)
        t0 = hc["theta"] - hc["taper"]
        for sg in (-1, 1):
            side = horn & (np.sign(p[:, 0]) == sg) & (th > t0) & (th <= hc["theta"])
            # (the horn's middle line: the middles of bins of angle, then per point the line's place at its angle, so the section shrinks
            # smoothly along the horn)
            bins = np.linspace(t0 - 10, hc["theta"] + 10, 21)
            ac, mc = [], []
            for a, b in zip(bins, bins[1:]):
                sel = horn & (np.sign(p[:, 0]) == sg) & (th > a) & (th <= b)
                if sel.sum() > 20:
                    ac.append((a + b) / 2)
                    mc.append(p[sel].mean(0))
            if len(ac) < 3 or not side.any():
                continue
            mc = np.array(mc)
            mid = np.stack([np.interp(th[side], ac, mc[:, c]) for c in range(3)], 1)
            f = np.clip((hc["theta"] - th[side]) / hc["taper"], 0, 1) ** .65
            p[side] = mid + (p[side] - mid) * f[:, None]
        info["horn_cut"] = dict(points=int(horn.sum()), cut=int(cut_horn.sum()))
    else:
        cut_horn = np.zeros(len(p), bool)
    chin, crown = job["chin"], job["crown"] if job["crown"] is not None else float(p[:, 1].max())
    Hm = crown - chin
    band = (np.abs(p[:, 0]) < .04 * Hm) & (p[:, 1] > chin + .55 * Hm) & (p[:, 1] < chin + .8 * Hm)
    zback = float(p[band, 2].min())
    pl = job["place"]
    s = job["size"] / Hm
    wid = job["widen"]
    info.update(place=pl, chin=chin, crown=crown, H=Hm, zback=zback, scale=s, square=dict(yaw=sq["yaw"], roll=sq["roll"], pitch=sq["pitch"]))

    def to_kit(q):
        q = np.asarray(q, float).reshape(-1, 3)
        return np.stack([q[:, 0] * s * wid + pl["kit_x"], (q[:, 1] - chin) * s + pl["kit_chin"] + job["lift"], (q[:, 2] - zback) * s + pl["kit_back"] + job["dz"]], 1)
    info["to_kit"] = dict(s=s, wid=wid, chin=chin, zback=zback, kit_x=pl["kit_x"], kit_chin=pl["kit_chin"] + job["lift"], kit_back=pl["kit_back"] + job["dz"])
    p = to_kit(p)
    jk = to_kit(np.stack([np.zeros(len(jl)), jl[:, 1], jl[:, 0]], 1))
    order = np.argsort(jk[:, 2])
    jz, jy = jk[order, 2], jk[order, 1]

    def line_y(z):
        return np.interp(z, jz, jy)
    for t in tusks:
        for key in ("a", "c", "b"):
            if t.get(key) is not None:
                t[key] = to_kit(t[key])[0].tolist()
        t["r"] = [r * s for r in t["r"]]
    # 2. the bust's neck and clothes go: everything under the jaw line, and under the torso's top
    nk = job["neck"]
    R_ = np.array(nk["rings"])
    depth = line_y(p[:, 2]) - p[:, 1]
    gone = (depth > job["cut"]) | (p[:, 1] < nk["join"]) | cut_horn
    # (the tusks of the reference go too: clean cones take their place after the decimation)
    for t in tusks:
        if t.get("cut"):
            a, b = np.array(t["a"]), np.array(t["b"])
            gone |= capsule(p, a, b, (t["r"][0] * t["cut"], t["r"][0] * t["cut"] * .5)) < 0
    set_co(me, p * K)
    bm = bmesh.new()
    bm.from_mesh(me)
    bm.verts.ensure_lookup_table()
    bmesh.ops.delete(bm, geom=[v for v, g in zip(bm.verts, gone) if g], context="VERTS")
    # (crumbs the cut left: islands far smaller than the head)
    bm.verts.ensure_lookup_table()
    seen, islands = set(), []
    for v in bm.verts:
        if v.index in seen:
            continue
        stack, isl = [v], []
        seen.add(v.index)
        while stack:
            u = stack.pop()
            isl.append(u)
            for e in u.link_edges:
                o = e.other_vert(u)
                if o.index not in seen:
                    seen.add(o.index)
                    stack.append(o)
        islands.append(isl)
    islands.sort(key=len, reverse=True)
    for isl in islands[1:]:
        bmesh.ops.delete(bm, geom=isl, context="VERTS")
    info["islands_dropped"] = len(islands) - 1
    # the neck: lofted from the head's open edge (where the jaw line cut the bust: under the jaw, round its angles, the skull's base) down to
    # the kit's neck ring at the torso's top, and on down the kit's column into the torso. Each point of the edge goes down along a curve
    # that leaves the head straight down and arrives at the ring straight down (a cubic: the neck's surface turns smoothly from the head's
    # edge to the kit's column, no cap and no step), then the whole is remeshed and the seam smoothed.
    loops = boundary_loops(bm)
    loops.sort(key=len, reverse=True)
    edge = loops[0]
    info["edge_points"], info["other_holes"] = len(edge), len(loops) - 1
    bmesh.ops.holes_fill(bm, edges=[e for e in bm.edges if e.is_boundary and not (e.verts[0] in set(edge) and e.verts[1] in set(edge))], sides=0)
    info["fanned"] = fan_fill(bm, keep=set(edge))
    nk = job["neck"]
    x0, join = nk["x"], nk["join"]
    zj, wj_, dj = (float(np.interp(join, R_[:, 0], R_[:, c])) for c in (1, 2, 3))
    E = np.array([[v.co.x, v.co.z, -v.co.y] for v in edge]) / K
    zc_edge = float(E[:, 2].mean())
    below = R_[R_[:, 0] < join - 1e-6][::-1]                       # (the kit's rings under the join, top first)
    M = job.get("loft_steps", 14)
    ts = np.linspace(0, 1, M + 1)[1:]
    h00, h10, h01, h11 = 2 * ts**3 - 3 * ts**2 + 1, ts**3 - 2 * ts**2 + ts, -2 * ts**3 + 3 * ts**2, ts**3 - ts**2
    cols = []
    for v, e in zip(edge, E):
        th = math.atan2((e[2] - zc_edge) / dj, (e[0] - x0) / wj_)
        c, s_ = math.cos(th), math.sin(th)
        b_ = np.array([x0 + wj_ * c, join, zj + dj * s_])
        L = max(e[1] - join, .005)
        # (leaving the head the surface already turns in towards the column: the neck tucks in under the jaw and the skull's base)
        T0 = np.array([0, -L * job.get("loft_top", 1.0), 0]) + (b_ - e) * np.array([1, 0, 1]) * job.get("tuck", 1.2)
        T1 = np.array([0, -L * job.get("loft_bottom", 1.0), 0])
        pts = h00[:, None] * e + h10[:, None] * T0 + h01[:, None] * b_ + h11[:, None] * T1
        pts = list(pts) + [np.array([x0 + rw * c, y, zc + rd * s_]) for y, zc, rw, rd in below]
        cols.append([v] + [bm.verts.new((q[0] * K, -q[2] * K, q[1] * K)) for q in pts])
    n = len(cols)
    for i in range(n):
        A, B = cols[i], cols[(i + 1) % n]
        for k in range(len(A) - 1):
            try:
                bm.faces.new((A[k], B[k], B[k + 1], A[k + 1]))
            except ValueError:
                pass
    mid = bm.verts.new(sum((cl[-1].co for cl in cols), cols[0][-1].co * 0) / n)
    for i in range(n):
        try:
            bm.faces.new((cols[i][-1], cols[(i + 1) % n][-1], mid))
        except ValueError:
            pass
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    info["open_after_loft"] = sum(1 for e in bm.edges if e.is_boundary)
    if info["open_after_loft"]:
        fan_fill(bm)
    bm.to_mesh(me)
    bm.free()
    bpy.context.view_layer.objects.active = ob
    ob.select_set(True)
    if job.get("steps"):
        bpy.ops.object.select_all(action="DESELECT")
        ob.select_set(True)
        bpy.ops.export_scene.gltf(filepath=job["steps"] + "_cut.glb", export_format="GLB", use_selection=True, export_animations=False, export_texcoords=False, export_normals=False)
    mem(f"cut and lofted {len(ob.data.vertices)}")
    SM.apply(ob, "REMESH", mode="VOXEL", voxel_size=job["remesh"] * K)
    mem(f"remeshed {len(ob.data.vertices)}")
    if len(ob.data.vertices) > REMESH_MAX:
        # (a large head, the second dragonborn's long snout and crest, gives half a million vertices at the remesh's cell, and the fillet's
        # Laplacian smoothing on them passed 8 GB: remeshed again as coarse as keeps it under REMESH_MAX; still far finer than the faces kept)
        cell = job["remesh"] * math.sqrt(len(ob.data.vertices) / REMESH_MAX)
        SM.apply(ob, "REMESH", mode="VOXEL", voxel_size=cell * K)
        info["remesh_cell"] = cell
        mem(f"remeshed again at {cell:.5f}: {len(ob.data.vertices)}")
    if job.get("smooth_all"):
        # (a dragon's scales are surface, not shape: the reference's deep scale relief is smoothed away on a coarse remesh, leaving the head's
        # masses; the forms that made it a dragon (brow ridges...) are then built again as smooth tubes, `forms`, and joined by a remesh)
        SM.apply(ob, "REMESH", mode="VOXEL", voxel_size=job.get("coarse", .003) * K)
        SM.apply(ob, "LAPLACIANSMOOTH", lambda_factor=1.0, iterations=job["smooth_all"], use_volume_preserve=True, use_normalized=True)
        if job.get("forms"):
            # (a form raised out of the surface: every vertex near the form's line pushed out along its normal, a smooth bump `h` high and
            # `radii` wide; mirrored)
            me_ = ob.data
            me_.calc_normals() if hasattr(me_, "calc_normals") else None
            co = np.array([v.co[:] for v in me_.vertices])
            nr = np.array([v.normal[:] for v in me_.vertices])
            q = np.stack([co[:, 0], co[:, 2], -co[:, 1]], 1) / K
            nq = np.stack([nr[:, 0], nr[:, 2], -nr[:, 1]], 1)
            disp = np.zeros(len(q))
            for fm in job["forms"]:
                path = to_kit(np.array(fm["path"], float))
                rad = np.array(fm["radii"], float) * s
                hgt = np.array(fm.get("heights", [r * .6 for r in fm["radii"]]), float) * s
                for sg in (-1, 1):
                    pp = path * np.array([sg, 1, 1])
                    best = np.full(len(q), 9e9)
                    rr = np.zeros(len(q))
                    hh = np.zeros(len(q))
                    for a, b, ra, rb, ha, hb in zip(pp, pp[1:], rad, rad[1:], hgt, hgt[1:]):
                        d = b - a
                        t = np.clip(((q - a) @ d) / max(d @ d, 1e-12), 0, 1)
                        dist = np.linalg.norm(q - (a + t[:, None] * d), axis=1)
                        better = dist < best
                        best = np.where(better, dist, best)
                        rr = np.where(better, ra + (rb - ra) * t, rr)
                        hh = np.where(better, ha + (hb - ha) * t, hh)
                    f = np.clip(1 - best / np.maximum(rr, 1e-6), 0, 1)
                    disp = np.maximum(disp, hh * f * f * (3 - 2 * f))
            co = co + np.stack([nq[:, 0], -nq[:, 2], nq[:, 1]], 1) * (disp * K)[:, None]
            for v, c in zip(me_.vertices, co):
                v.co = c
            info["raised"] = int((disp > 1e-4).sum())
        SM.apply(ob, "REMESH", mode="VOXEL", voxel_size=job["remesh"] * K)
        SM.apply(ob, "LAPLACIANSMOOTH", lambda_factor=1.0, iterations=job.get("smooth_after", 6), use_volume_preserve=True, use_normalized=True)
    if job.get("symmetric"):
        # (a reference whose two halves differ (the second female dragonborn: one eye set deeper, a dark hollow on one cheek): the head made
        # of the better half and its mirror image, about the face's middle; -1 keeps the half at -x, 1 the half at +x)
        bm = bmesh.new()
        bm.from_mesh(ob.data)
        xm = pl["kit_x"] * K
        bmesh.ops.translate(bm, verts=bm.verts[:], vec=(-xm, 0.0, 0.0))
        bmesh.ops.symmetrize(bm, input=bm.verts[:] + bm.edges[:] + bm.faces[:], direction="-X" if job["symmetric"] < 0 else "X", dist=1e-4 * K)
        bmesh.ops.translate(bm, verts=bm.verts[:], vec=(xm, 0.0, 0.0))
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])        # (the mirrored half's faces came out inside out: dark in the shade)
        bm.to_mesh(ob.data)
        bm.free()
        ob.data.update()
        info["symmetric"] = job["symmetric"]
    if job.get("steps"):
        bpy.ops.object.select_all(action="DESELECT")
        ob.select_set(True)
        bpy.ops.export_scene.gltf(filepath=job["steps"] + "_remeshed.glb", export_format="GLB", use_selection=True, export_animations=False, export_texcoords=False, export_normals=False)
    # the fillet: where the jaw's underside and the skull's base meet the column (a band round the jaw line), smoothed; the face and the
    # skull above it keep their shape, the column below is smooth already
    q = get_co(ob.data) / K
    dq = line_y(q[:, 2]) - q[:, 1]
    zc_, rw_, rd_ = (np.interp(q[:, 1], R_[:, 0], R_[:, c]) for c in (1, 2, 3))
    rho = np.sqrt(((q[:, 0] - nk["x"]) / rw_) ** 2 + ((q[:, 2] - zc_) / rd_) ** 2)
    f = job["fillet"]
    wj = smoothstep(-f, -f * .25, dq) * (1 - smoothstep(f * 1.5, f * 3, dq)) * (1 - smoothstep(1.6, 2.2, rho))
    g = ob.vertex_groups.new(name="join")
    for i, w_ in enumerate(wj):
        if w_ > 1e-3:
            g.add([i], float(w_), "REPLACE")
    SM.apply(ob, "LAPLACIANSMOOTH", lambda_factor=1.0, iterations=job.get("fillet_it", 30), use_volume_preserve=True, use_normalized=True, vertex_group="join")
    # the column under the fillet is the loft's (no reference surface is kept there): smoothed whole, so the facets of the loft's long
    # strips leave no ridges, which a nod lights up as pleats down the nape
    q = get_co(ob.data) / K
    dq = line_y(q[:, 2]) - q[:, 1]
    zc_, rw_, rd_ = (np.interp(q[:, 1], R_[:, 0], R_[:, c]) for c in (1, 2, 3))
    rho = np.sqrt(((q[:, 0] - nk["x"]) / rw_) ** 2 + ((q[:, 2] - zc_) / rd_) ** 2)
    wc = smoothstep(f * .8, f * 2, dq) * (1 - smoothstep(1.4, 1.9, rho))
    g2 = ob.vertex_groups.new(name="column")
    for i, w_ in enumerate(wc):
        if w_ > 1e-3:
            g2.add([i], float(w_), "REPLACE")
    SM.apply(ob, "LAPLACIANSMOOTH", lambda_factor=1.0, iterations=job.get("column_it", 40), use_volume_preserve=True, use_normalized=True, vertex_group="column")
    mem(f"filleted {len(ob.data.vertices)}")
    if job.get("spots"):
        # (flaws of the reference smoothed away where they are: a spot is a disc (x, y) of radius r seen from the front (mirrored) or from
        # the side (`side`: (z, y)), between the depths or widths of `span`; a dent in a temple, folds in a nape)
        q = get_co(ob.data) / K
        ws = np.zeros(len(q))
        for sp in job["spots"]:
            r = sp["r"] * s
            if sp.get("side"):
                c = to_kit(np.array([[0.0, sp["c"][1], sp["c"][0]]]))[0]
                d = np.hypot(q[:, 2] - c[2], q[:, 1] - c[1])
                lo, hi = sp.get("span", (-9.0, 9.0))
                inside = (np.abs(q[:, 0] - nk["x"]) >= lo * s) & (np.abs(q[:, 0] - nk["x"]) <= hi * s)
            else:
                c = to_kit(np.array([[sp["c"][0], sp["c"][1], 0.0]]))[0]
                d = np.hypot(np.abs(q[:, 0] - nk["x"]) - abs(c[0] - nk["x"]), q[:, 1] - c[1])
                lo, hi = sp.get("span", (-9.0, 9.0))
                zl = to_kit(np.array([[0.0, 0.0, lo], [0.0, 0.0, hi]]))[:, 2] if "span" in sp else (-9e9, 9e9)
                inside = (q[:, 2] >= zl[0]) & (q[:, 2] <= zl[1])
            ws = np.maximum(ws, np.where(inside, 1 - smoothstep(r * .5, r, d), 0.0))
        g3 = ob.vertex_groups.new(name="spots")
        for i, w_ in enumerate(ws):
            if w_ > 1e-3:
                g3.add([i], float(w_), "REPLACE")
        SM.apply(ob, "LAPLACIANSMOOTH", lambda_factor=1.0, iterations=job.get("spots_it", 25), use_volume_preserve=True, use_normalized=True, vertex_group="spots")
        info["spots"] = int((ws > 1e-3).sum())
    SM.apply(ob, "SMOOTH", factor=.5, iterations=2)
    ob.vertex_groups.clear()
    # 3. decimated; tusks; the face painted
    ob.data.materials.clear()
    for name in (SKIN, IVORY):
        mt = bpy.data.materials.new(name)
        c = [int(name[i:i + 2], 16) / 255 for i in (1, 3, 5)]
        mt.diffuse_color = (c[0], c[1], c[2], 1.0)
        mt.use_nodes = True      # (the glTF exporter writes the Principled node's colour, not the viewport's)
        for nd in mt.node_tree.nodes:
            if nd.type == "BSDF_PRINCIPLED":
                nd.inputs["Base Color"].default_value = (c[0], c[1], c[2], 1.0)
        ob.data.materials.append(mt)
    dense = ob.copy()
    dense.data = ob.data.copy()
    bpy.context.scene.collection.objects.link(dense)
    if job.get("steps"):
        bpy.ops.object.select_all(action="DESELECT")
        dense.select_set(True)
        bpy.ops.export_scene.gltf(filepath=job["steps"] + "_dense.glb", export_format="GLB", use_selection=True, export_animations=False, export_texcoords=False, export_normals=False)
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.triangulate(bm, faces=bm.faces[:])
    bm.to_mesh(ob.data)
    bm.free()
    info["remeshed_triangles"] = len(ob.data.polygons)
    # (the neck keeps more of its faces than the head: decimated as freely, its smooth column became long slivers, which a nod or a turn
    # creased into pleats down the nape; a vertex group's weight scales how freely the collapse takes a vertex)
    q = get_co(ob.data) / K
    dq = line_y(q[:, 2]) - q[:, 1]
    gd = ob.vertex_groups.new(name="dec")
    wd = 1 - (1 - job.get("neck_keep", .45)) * smoothstep(-.004, .012, dq)
    for i, w_ in enumerate(wd):
        gd.add([i], float(w_), "REPLACE")
    SM.apply(ob, "DECIMATE", ratio=min(1.0, job["faces"] / len(ob.data.polygons)), vertex_group="dec", vertex_group_factor=1.0)
    ob.vertex_groups.clear()
    info["tris_before_face"] = sum(len(q_.vertices) - 2 for q_ in ob.data.polygons)
    mem("decimated")
    spec = MH.face_spec_kit(job, to_kit)
    cones = []
    for t in tusks:
        a, b = np.array(t["a"]), np.array(t["b"])
        c = np.array(t["c"]) if t.get("c") is not None else (a + b) / 2
        root = a - (c - a) * .25                                    # (from a little inside the lip)
        ts = np.linspace(0, 1, 12)
        path = [(1 - u) ** 2 * root + 2 * u * (1 - u) * c + u * u * b for u in ts]
        r0, prof = t["r"][0], t.get("profile", 1.6)
        for sg in (-1, 1):
            cones.append(dict(path=[[float(sg * q_[0]), float(q_[1]), float(q_[2])] for q_ in path],
                              radii=[float(r0 * max(0.0, 1 - u ** prof) ** .7) for u in ts], color=IVORY))
    # (shapes of their own in the reference's place: a dragon's eyes at the sides of its head, `cones` of the job, both sides; their points
    # put on the surface seen from the side, `onto_side`)
    import figure as FG
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bm.transform(ob.matrix_world)
    tree = BVHTree.FromBMesh(bm)
    bm.free()
    for c3 in job.get("cones", []):
        path = to_kit(np.array(c3["path"], float))
        if c3.get("side"):
            before_ = path.copy()
            path = np.array(onto_side(tree, path, [c3["side"]] * len(path)))
            info.setdefault("cones_missed", []).append(int((np.abs(path[:, 0] - before_[:, 0]) < 1e-9).sum()))
        if c3.get("front"):
            path = np.array(onto_front(tree, path, c3["front"]))
        for sg in (-1, 1) if c3.get("mirror", True) else (1,):
            cones.append(dict(path=[[float(sg * q_[0]), float(q_[1]), float(q_[2])] for q_ in path], radii=[float(r * s) for r in c3["radii"]],
                              color=getattr(FG, c3["color"]), **({"snap": c3["snap"]} if c3.get("snap") is not None else {})))
    spec = dict(spec, cones=cones)
    fjob = dict(face=spec, face_min=.22)
    added = SM.face_split(ob, fjob, K, dense, dense)
    mem("face split")
    made = SM.add_cones(ob, fjob, K)
    count = SM.face_paint(ob, fjob, K, made)
    info["face_added"], info["painted"] = added, {str(k): v for k, v in count.items()}
    info["specks"] = despeckle(ob, made)
    shape_ob = None
    if job.get("horn_paint"):
        shape_ob = ob.copy()
        shape_ob.data = ob.data.copy()
        bpy.context.scene.collection.objects.link(shape_ob)
        tk = info["to_kit"]
        yk = [(y_ - tk["chin"]) * tk["s"] + tk["kit_chin"] for y_ in (job["chin"], job["crown"] if job["crown"] is not None else job["chin"] + .9)]
        curl = None
        if job.get("horn_cut"):
            hc = job["horn_cut"]

            def curl(Q):
                # (the kit's points back in the reference's squared frame, then the horn_cut's test without its end: the whole sweep)
                x = (Q[:, 0] - tk["kit_x"]) / (tk["s"] * tk["wid"])
                y = (Q[:, 1] - tk["kit_chin"]) / tk["s"] + tk["chin"]
                z = (Q[:, 2] - tk["kit_back"]) / tk["s"] + tk["zback"]
                dz_, dy_ = z - hc["c"][0], y - hc["c"][1]
                rr_ = np.hypot(dz_, dy_)
                th_ = np.degrees(np.arctan2(dy_, dz_)) % 360
                return (rr_ > hc["r"][0]) & (rr_ < hc["r"][1]) & (np.abs(x) > hc["xmin"]) & (y > hc["ymin"]) & (th_ > 120)
        info["horn_paint"] = paint_horns(ob, tk["kit_x"], yk[0], yk[1], FG.HORN_DARK, FG.HORN_TIP, curl, **(job["horn_paint"] if isinstance(job["horn_paint"], dict) else {}))
    # 4. weights, the armature, the shade
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=job["rig"])
    new = [o for o in bpy.data.objects if o not in before]
    arm = next(o for o in new if o.type == "ARMATURE")
    for o in new:
        if o.type == "MESH":
            bpy.data.objects.remove(o, do_unlink=True)
    q = get_co(ob.data) / K
    wt = job["weights"]
    # (above the jaw line the head; under it the neck; the blend reaches a little under the line so the skull's base and the jaw's angle
    # turn with the head and the nape bends over a band, not at a crease)
    if wt.get("base") is not None:
        # (the whole neck shares the turn: from the collar's height, where the outfit holds it, up to the jaw line, the Head's weight rises
        # smoothly, so a turn of 60 degrees twists the whole column a little instead of a narrow band a lot (no creases, no wrap), and a
        # nod bends it over its length instead of pinching it under the skull)
        y0 = nk["join"] + wt["base"]
        y1 = line_y(q[:, 2]) + wt["above"]
        u = np.clip((q[:, 1] - y0) / np.maximum(y1 - y0, 1e-6), 0, 1)
        wh = u ** wt.get("power", 1.0)
        wh = wh * wh * (3 - 2 * wh)
    else:
        wh = smoothstep(-wt["below"], wt["above"], q[:, 1] - line_y(q[:, 2]))
    gh, gn = ob.vertex_groups.new(name="Head"), ob.vertex_groups.new(name="neck")
    for i, w_ in enumerate(wh):
        if w_ > 1e-3:
            gh.add([i], float(w_), "REPLACE")
        if w_ < 1 - 1e-3:
            gn.add([i], float(1 - w_), "REPLACE")
    ob.data.shade_smooth()
    others = []
    for c in job["context"]:
        a2, m2 = SM.load(c, K)
        for md in list(m2.modifiers):
            m2.modifiers.remove(md)
        m2.parent = None
        m2.matrix_world = Matrix.Identity(4)
        others.append(m2)
        if a2 is not None:
            bpy.data.objects.remove(a2, do_unlink=True)
    SM.shade(ob, others, SM.REACH * K / 2)
    mem("shaded")
    for o in others + [dense]:
        bpy.data.objects.remove(o, do_unlink=True)
    ob.data.transform(Matrix.Scale(1 / K, 4))
    ob.parent = arm
    am = ob.modifiers.new("Armature", "ARMATURE")
    am.object = arm
    ob.name = job["name"]
    bpy.ops.object.select_all(action="DESELECT")
    ob.select_set(True)
    arm.select_set(True)
    bpy.ops.export_scene.gltf(filepath=job["out"], export_format="GLB", use_selection=True, export_animations=False, export_yup=True, export_apply=False,
                              export_vertex_color="ACTIVE", export_all_vertex_colors=False, export_texcoords=False, export_tangents=False)
    if shape_ob is not None:
        # (the head as it was before its horns were painted, `shape`, for the pieces: the glTF file splits a mesh's vertices where its
        # colours change, and the long seams round the horns, with the slivers the horns' cuts leave, made the horn cutter of
        # meshypieces_bl.py throw holes through hoods, hats and hair; the same surface, one colour, no cuts)
        shape_ob.data.transform(Matrix.Scale(1 / K, 4))
        shape_ob.data.shade_smooth()                            # (flat, the file would split every face's corners apart)
        shape_ob.parent = arm                                   # (placed as the head is: under the armature)
        bpy.ops.object.select_all(action="DESELECT")
        shape_ob.select_set(True)
        arm.select_set(True)
        bpy.ops.export_scene.gltf(filepath=job["shape"], export_format="GLB", use_selection=True, export_animations=False, export_yup=True,
                                  export_apply=False, export_texcoords=False, export_tangents=False)
    info["jawline_kit"] = [[float(z), float(y)] for z, y in zip(jz, jy)]
    print("MESHY " + json.dumps(info), flush=True)


main()
