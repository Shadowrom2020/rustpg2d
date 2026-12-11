"""Fewer triangles for a mesh body before it is dressed (`garments.py`): quadric error half-edge collapses (Garland and Heckbert), each
moving one vertex onto a neighbour, so every vertex left is one of the body's own with its own texture coordinate, weights and labels
(nothing is averaged). Vertices on an open edge (a texture seam) and those `locked` (the head and the hands the garments don't take)
never move; a collapse that would turn a triangle over, or leave the surface pinched (two vertices joined by more than their edge), is not made."""
import heapq

import numpy as np


def _planes(P, T):
    a, b, c = P[T[:, 0]], P[T[:, 1]], P[T[:, 2]]
    n = np.cross(b - a, c - a)
    area = np.linalg.norm(n, axis=1)
    n = n / np.maximum(area, 1e-12)[:, None]
    d = -(n * a).sum(1)
    p = np.c_[n, d]
    # (area-weighted: small triangles count little)
    return np.einsum("ti,tj->tij", p, p) * area[:, None, None]


def simplify(P, T, target, locked=None):
    """The triangles of (P, T) collapsed until `target` are left (or nothing more may go). Returns (kept vertex indices, triangles over
    them as indices into the kept list)."""
    nv = len(P)
    locked = np.zeros(nv, bool) if locked is None else locked.copy()
    T = [list(t) for t in T]
    alive = [True] * len(T)
    vf = [set() for _ in range(nv)]
    for k, t in enumerate(T):
        for v in t:
            vf[v].add(k)
    # (open edges: their vertices stay)
    count = {}
    for t in T:
        for e in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0])):
            key = (min(e), max(e))
            count[key] = count.get(key, 0) + 1
    # (open edges stay: in a supplied mesh they are mostly texture seams, each side its own vertices at the same place, and moving one
    # side without the other would open a crack)
    for (a, b), n in count.items():
        if n != 2:
            locked[a] = locked[b] = True
    Q = np.zeros((nv, 4, 4))
    np.add.at(Q, np.array(T)[:, 0], _planes(P, np.array(T)))
    np.add.at(Q, np.array(T)[:, 1], _planes(P, np.array(T)))
    np.add.at(Q, np.array(T)[:, 2], _planes(P, np.array(T)))
    Ph = np.c_[P, np.ones(nv)]
    stamp = [0] * nv
    gone = [False] * nv

    def nbrs(v):
        s = set()
        for f in vf[v]:
            s.update(T[f])
        s.discard(v)
        return s

    heap = []

    def push(u, v):
        if locked[u] or gone[u] or gone[v]:
            return
        q = Q[u] + Q[v]
        cost = float(Ph[v] @ q @ Ph[v])
        heapq.heappush(heap, (cost, u, v, stamp[u], stamp[v]))

    for (a, b) in count:
        push(a, b)
        push(b, a)
    faces = len(T)
    while faces > target and heap:
        cost, u, v, su, sv = heapq.heappop(heap)
        if gone[u] or gone[v] or su != stamp[u] or sv != stamp[v]:
            continue
        shared = vf[u] & vf[v]
        if not shared:
            continue
        # (link condition: the vertices both touch are only those of the triangles they share)
        common = nbrs(u) & nbrs(v)
        if len(common) != len(shared):
            continue
        # (no triangle turned over or made a sliver)
        ok = True
        for f in vf[u] - shared:
            t = T[f]
            a, b, c = (P[x] for x in t)
            n0 = np.cross(b - a, c - a)
            t2 = [v if x == u else x for x in t]
            a, b, c = (P[x] for x in t2)
            n1 = np.cross(b - a, c - a)
            l0, l1 = np.linalg.norm(n0), np.linalg.norm(n1)
            if l1 < 1e-14 or (n0 @ n1) < .1 * l0 * l1:
                ok = False
                break
        if not ok:
            continue
        for f in shared:
            alive[f] = False
            for x in T[f]:
                vf[x].discard(f)
            faces -= 1
        for f in list(vf[u]):
            T[f] = [v if x == u else x for x in T[f]]
            vf[v].add(f)
        vf[u] = set()
        gone[u] = True
        Q[v] += Q[u]
        stamp[v] += 1
        for w in nbrs(v):
            stamp[w] += 1
        for w in nbrs(v):
            push(w, v)
            push(v, w)
            for x in nbrs(w):
                push(w, x)
                push(x, w)
    T2 = np.array([t for t, a in zip(T, alive) if a])
    keep = np.unique(T2)
    idx = -np.ones(nv, int)
    idx[keep] = np.arange(len(keep))
    return keep, idx[T2]


def simplify_body(body, target, locked, weld_seams=False):
    """A copy of `body` (meshbody.Body) with its triangles collapsed to about `target`, `locked` vertices kept where they are.
    `weld_seams`: texture seams joined first (each seam vertex's twins become one, with the first twin's texture coordinate), so they
    collapse like the rest (for what only takes plain colours, or skin, whose picture between its islands is the skin's own)."""
    import meshbody as mb
    T0 = body.T
    if weld_seams:
        w = body.weld
        T0 = w[body.T]
        locked = locked.copy()
        np.logical_or.at(locked, w, locked)
        locked = locked[w]
    keep, T = simplify(body.P, T0, target, locked)
    b = body.copy()
    for k in ("P", "N", "UV", "J", "W", "zone", "side"):
        setattr(b, k, getattr(body, k)[keep].copy())
    b.T = T
    b.weld = mb.weld(b.P)
    return b
