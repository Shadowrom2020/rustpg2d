"""A kit figure as voxel blocks on the kit's skeleton, built piece by piece: the body (head and
neck, with what its race adds), outfits, hair, beards, headwear and cloaks. Every piece is its own
mesh on the same bones, so the engine can draw any combination in one pose.

Sizes are in voxels of the first look study (0.045 m, about one world pixel) times `R` = 4: two
voxels to a pixel of the drawn figure at the game's usual size, so a face, hands and hems have room
(see README.md). The shapes are round: limbs, the neck and the torso's rows are circles and
ellipses of unrounded widths, the head a rounded box with a dome and a narrower jaw; hair, beards
and hats are shells grown from the head's own shape."""
import numpy as np

from kitlib import X, Y, Z, Mesh, Rig, Vox, frame, norm, rgb

R = 4
V = 0.045 / R
# The grain the kit was first built at (R = 2): head pieces keep their names by the head's size
# in its voxels (`kit_hair_short_10`), and the smoothing works on a figure scaled to its voxels.
R0 = 2

# The kit's colours. Colour features recolour exact colours, so pieces share these.
SKIN, HAIR, EYE = "#e0ac84", "#5a3a22", "#2a2230"
CLOTH, CLOTH_DARK, TROUSERS, BOOTS = "#3f6fb0", "#2c4c7c", "#6b5a48", "#4a3526"
LEATHER, LEATHER_DARK = "#9a6a3c", "#5e3e24"
METAL, METAL_DARK, MAIL, MAIL_DARK, TRIM = "#aab4c2", "#6c7686", "#8d949f", "#70767f", "#c9a03c"
IVORY, HORN, DRAGON_EYE, CLOAK = "#efe8d0", "#d8cfae", "#f2c84b", "#3d5a3a"
APRON, RAG, STRAW = "#e4dccb", "#7a6248", "#d6b25c"
WING, WING_DARK = "#e8e2d2", "#c4bca8"
EYE_WHITE = "#e6e0d4"


def shade(h, k):
    return "#%02x%02x%02x" % tuple(min(255, int(v * k)) for v in rgb(h))


MOUTH, BELLY = shade(SKIN, .74), shade(SKIN, 1.12)

# Torso outline by height (0 = crotch, 1 = shoulders), in first-study voxels.
W_M = [(0, 6.0), (.12, 7.0), (.3, 6.6), (.45, 5.8), (.62, 6.6), (.8, 8.0), (.93, 8.0), (1, 6.8)]
W_F = [(0, 6.0), (.12, 7.2), (.3, 6.6), (.47, 4.6), (.62, 5.6), (.8, 6.8), (.93, 6.6), (1, 5.6)]
D_M = [(0, 3.4), (.15, 4.0), (.45, 3.2), (.8, 4.2), (1, 3.4)]
D_F = [(0, 3.4), (.15, 4.0), (.45, 3.0), (.72, 4.4), (.85, 4.2), (1, 3.2)]


def rnd(x):
    return int(x + 0.5)


def ev(x):
    return max(2, 2 * rnd(x / 2))


def u(x):
    return max(1, rnd(x * R))


def interp(keys, t):
    for (a, va), (b, vb) in zip(keys, keys[1:]):
        if a <= t <= b:
            return va + (vb - va) * (t - a) / (b - a)
    return keys[-1][1]


def ell(i, k, ci, ck, ri, rk, p=2.0):
    """How far (i, k) is from (ci, ck) in an ellipse of radii ri, rk (1 = on its edge; `p` 2 a
    circle's, larger towards a box)."""
    return abs((i - ci) / ri) ** p + abs((k - ck) / rk) ** p


TH = R                            # how thick shells are (hair, pauldrons, cuffs): 0.045 units

# ---------------------------------------------------------------- outfits: colours by zone

def clothes():
    return dict(pelvis=CLOTH, waist=CLOTH, chest=CLOTH, belt=LEATHER, buckle=METAL, neckline=True, upper=[(0, CLOTH)], fore=[(0, CLOTH), (.4, SKIN)],
                thigh=[(0, CLOTH), (.26, TROUSERS)], shin=[(0, TROUSERS), (.45, BOOTS)], foot=BOOTS)


def leather_armor():
    return dict(pelvis=LEATHER, waist=LEATHER, chest=LEATHER, belt=LEATHER_DARK, buckle=METAL, strap=LEATHER_DARK, neckline=True, upper=[(0, CLOTH)], pauldron={(0, .34): LEATHER_DARK},
                fore=[(0, CLOTH), (.2, LEATHER_DARK)], thigh=[(0, LEATHER), (.14, TROUSERS)], shin=[(0, TROUSERS), (.2, BOOTS)], shin_shell={(.2, .32): BOOTS}, foot=BOOTS)


def chain_mail():
    return dict(pelvis=MAIL, waist=MAIL, chest=MAIL, bands=(MAIL, MAIL_DARK), belt=LEATHER_DARK, buckle=METAL, collar=MAIL_DARK, upper=[(0, MAIL), (.6, CLOTH)], pauldron={(0, .25): MAIL_DARK},
                fore=[(0, CLOTH), (.3, LEATHER_DARK)], thigh=[(0, MAIL), (.3, TROUSERS)], shin=[(0, TROUSERS), (.3, BOOTS)], foot=BOOTS)


def plate_armor():
    return dict(pelvis=METAL, waist=METAL_DARK, chest=METAL, bands=(METAL_DARK, METAL), belt=TRIM, collar=METAL_DARK, upper=[(0, METAL), (.7, METAL_DARK)], pauldron={(0, .5): METAL},
                fore=[(0, METAL)], hand=METAL_DARK, thigh=[(0, METAL), (.85, METAL_DARK)], thigh_shell={(0, .25): METAL}, shin=[(0, METAL_DARK), (.15, METAL)], foot=METAL_DARK)


def robe():
    return dict(pelvis=CLOTH, waist=CLOTH, chest=CLOTH, belt=TRIM, neckline=True, upper=[(0, CLOTH)], fore=[(0, CLOTH)], cuff={(.45, 1): CLOTH}, thigh=[(0, CLOTH_DARK)],
                shin=[(0, CLOTH_DARK), (.7, BOOTS)], foot=BOOTS, skirt=CLOTH, hem=TRIM)


def apron():
    """A shirt and trousers under a pale apron (bakers, innkeepers, millers)."""
    return dict(clothes(), buckle=None, panel=dict(color=APRON, top=.82, legs=.6))


def smith_apron():
    """Bare arms, thick gloves and a leather apron."""
    return dict(pelvis=TROUSERS, waist=CLOTH, chest=CLOTH, belt=LEATHER_DARK, neckline=True, upper=[(0, CLOTH), (.3, SKIN)], fore=[(0, SKIN), (.55, LEATHER_DARK)], hand=LEATHER_DARK,
                thigh=[(0, TROUSERS)], shin=[(0, TROUSERS), (.45, BOOTS)], foot=BOOTS, panel=dict(color=LEATHER_DARK, top=.8, legs=.75))


def dress():
    """A bodice with short sleeves and a long skirt."""
    return dict(pelvis=CLOTH, waist=CLOTH, chest=CLOTH, belt=CLOTH_DARK, neckline=True, upper=[(0, CLOTH), (.55, SKIN)], fore=[(0, SKIN)], thigh=[(0, CLOTH_DARK)],
                shin=[(0, CLOTH_DARK), (.7, BOOTS)], foot=BOOTS, skirt=CLOTH, hem=CLOTH_DARK)


def tabard():
    """Mail under a tabard in the wearer's colour (guards)."""
    return dict(chain_mail(), upper=[(0, MAIL)], fore=[(0, MAIL), (.55, LEATHER_DARK)], thigh=[(0, MAIL), (.3, TROUSERS)], panel=dict(color=CLOTH, top=1.0, legs=.45, back=True, trim=TRIM))


def doublet():
    """A fitted jacket with buttons, hose and boots (merchants, nobles, the crier)."""
    return dict(pelvis=CLOTH, waist=CLOTH, chest=CLOTH, belt=LEATHER, buckle=TRIM, collar=CLOTH_DARK, buttons=TRIM, upper=[(0, CLOTH)], pauldron={(0, .2): CLOTH_DARK}, fore=[(0, CLOTH), (.8, TRIM)],
                thigh=[(0, CLOTH), (.2, CLOTH_DARK)], shin=[(0, CLOTH_DARK), (.5, BOOTS)], foot=BOOTS)


def rags():
    """A torn tunic, bare arms and feet (goblins)."""
    return dict(pelvis=RAG, waist=RAG, chest=RAG, belt=LEATHER_DARK, neckline=True, upper=[(0, RAG), (.25, SKIN)], fore=[(0, SKIN)], thigh=[(0, RAG), (.35, SKIN)], shin=[(0, SKIN)], foot=SKIN,
                ragged=True)


def loincloth():
    """A bare chest and a cloth round the hips (trolls, ogres)."""
    return dict(pelvis=RAG, waist=SKIN, chest=SKIN, belt=LEATHER_DARK, upper=[(0, SKIN)], fore=[(0, SKIN), (.7, LEATHER_DARK)], thigh=[(0, RAG), (.3, SKIN)], shin=[(0, SKIN)], foot=SKIN, ragged=True)


OUTFITS = dict(clothes=clothes, leather_armor=leather_armor, chain_mail=chain_mail, plate_armor=plate_armor, robe=robe, apron=apron, smith_apron=smith_apron, dress=dress, tabard=tabard,
               doublet=doublet, rags=rags, loincloth=loincloth)
HAIR_STYLES = ("short", "long", "ponytail", "bun", "mohawk")
BEARDS = ("short", "long")
HEADWEAR = ("helmet", "hood", "straw_hat", "chef_hat", "wizard_hat")

# A garment's darker shade for its hems and cuffs (the same colours, so features still match).
HEM = {CLOTH: CLOTH_DARK, LEATHER: LEATHER_DARK, METAL: METAL_DARK, MAIL: MAIL_DARK}
GARMENT = {CLOTH, CLOTH_DARK, LEATHER, LEATHER_DARK, METAL, METAL_DARK, MAIL, MAIL_DARK, RAG, APRON}
SOLE = LEATHER_DARK


class Figure:
    """One build (proportions and sex) of the kit. Each method returns a piece's `Mesh`."""
    P = 2.8          # the head's superellipse: between a circle (2) and a box

    def __init__(self, build):
        self.b = build
        self.rig = Rig().proportions(**build.get("rig", {}))
        bulk = build.get("bulk", 1.0)
        self.TW, self.TD = build.get("wide", 1.0), build.get("deep", 1.0)
        self.aw = rnd((2 * bulk + 0.2) * R)
        self.lw = rnd(3 * bulk * R)
        self.hn = rnd(5.5 * build.get("head", 1.0) * R)        # (round heads a little larger than the first boxy ones)
        self._head = None
        self._torso = None

    # ---------------------------------------------------------------- shared layout
    def limb(self, blocks, a, b, w, bone, zones, shell=None):
        """A round limb from `a` to `b`, `w` voxels thick, coloured by `zones` (from which part of
        its length on, which colour); a flat hand with a thumb and fingers; raised hems where a
        garment ends and boot tops where boots begin; `shell`: rings `TH` thick over parts of it
        (pauldrons, cuffs)."""
        a, b = np.asarray(a, float), np.asarray(b, float)
        x, y, z = frame(b - a)
        length = np.linalg.norm(b - a)
        rows = max(1, rnd(length / V))
        v = Vox(a - x * w * V / 2 - z * w * V / 2, x, y, z, (V, length / rows, V), bone)
        blocks.append(v)
        c, r = (w - 1) / 2, w / 2
        hand = bone.endswith("Hand")
        cols = []
        for j in range(rows):
            col = None
            for start, cc in zones:
                if j >= rnd(start * rows):
                    col = cc
            cols.append(col)
        for j in range(rows):
            for i in range(w):
                for k in range(w):
                    if hand:
                        if ell(i, k, c, c, r * .62, r) > 1.1:
                            continue
                        if j >= rows - u(.75) and k in (rnd(w * .3) - 1, rnd(w * .62) - 1):
                            continue                      # between the fingers
                    elif ell(i, k, c, c, r, r) > 1.1:
                        continue
                    v.set(i, j, k, cols[j])
        if hand:
            # The thumb, from the palm's front edge, forward and down.
            for j in range(1, max(2, rows // 2 + 1)):
                for i in (rnd(c) - 1, rnd(c)):
                    for k in range(w, w + (2 if j < rows // 2 else 1)):
                        v.set(i, j, k, cols[j])
        else:
            for j in range(rows - 1):
                if cols[j] != cols[j + 1] and cols[j] in GARMENT:
                    self.ring(v, j, c, r + 1, HEM.get(cols[j], cols[j]))
                if cols[j + 1] == BOOTS and cols[j] != BOOTS:
                    self.ring(v, j + 1, c, r + 1, BOOTS)
        for (f0, f1), cc in (shell or {}).items():
            for j in range(rnd(f0 * rows), rnd(f1 * rows)):
                for i in range(-TH, w + TH):
                    for k in range(-TH, w + TH):
                        if (i, j, k) not in v.cells and ell(i, k, c, c, r + TH, r + TH) <= 1.1:
                            v.set(i, j, k, cc)
        v.rows, v.w = rows, w
        return v

    @staticmethod
    def ring(v, j, c, r, color):
        lo, hi = int(np.floor(c - r - 1)), int(np.ceil(c + r + 1))
        for i in range(lo, hi + 1):
            for k in range(lo, hi + 1):
                if ell(i, k, c, c, r, r) <= 1.1:
                    v.set(i, j, k, color)

    def torso(self):
        """Rows of the torso: (width, depth, zone) from the crotch up, and where they are."""
        if self._torso is None:
            rig = self.rig
            hips, neck = rig.p("Hips"), rig.p("neck")
            up = (rig.p("LeftUpLeg")[1] + rig.p("RightUpLeg")[1]) / 2
            y0, y1 = up - .045, neck[1]
            n = max(4, rnd((y1 - y0) / V))
            female = self.b.get("female")
            dims, fdims = [], []
            for j in range(n):
                t = (j + .5) / n
                fw, fd = interp(W_F if female else W_M, t) * self.TW * R, interp(D_F if female else D_M, t) * self.TD * R
                dims.append((ev(fw), ev(fd), 0 if t < .3 else 1 if t < .62 else 2))
                fdims.append((fw, fd))
            self._torso = dict(n=n, y=(y0, y1), h=(y1 - y0) / n, ctr=np.array([hips[0], y0, (hips[2] + rig.p("Spine")[2]) / 2]), dims=dims, fdims=fdims, belt=rnd(.3 * n),
                               chest=next(j for j in range(n) if dims[j][2] == 2))
        return self._torso

    # ---------------------------------------------------------------- the head's shape
    def head_inside(self, i, j, k, grow=0.0, straight=False):
        """Is cell (i, j, k) of the head's block inside the head grown by `grow` voxels? A rounded
        box with a dome above 58 % of its height and a jaw narrowing below 42 %; `straight`: no
        jaw (hair hanging at the back and sides)."""
        n = self.hn
        c = (n - 1) / 2
        h = n / 2 + grow
        y = (j + .5) / (n + grow)
        a = b = 1.0
        if y > .58:
            s = max(0.0, 1 - ((y - .58) / .44) ** 2)
            if s <= 0:
                return False
            a = b = s ** .5
        if y < .42 and not straight:
            t = (.42 - y) / .42
            if t > 1:
                return False
            a *= 1 - .32 * t ** 1.4
            b *= 1 - .12 * t
        return abs((i - c) / (h * a)) ** self.P + abs((k - c) / (h * b)) ** self.P <= 1.0

    def head(self):
        """The head's own voxels (a block on the Head bone) and its face's measures."""
        if self._head is None:
            H = self.rig.p("Head")
            n = self.hn
            v = Vox(np.array([H[0] - n * V / 2, H[1] - .03, H[2] + .012 - n * V / 2]), X, Y, Z, V, "Head")
            for i in range(n):
                for j in range(n):
                    for k in range(n):
                        if self.head_inside(i, j, k):
                            v.set(i, j, k, SKIN)
            e = rnd(n * .5)
            ew, eh, gap = max(1, rnd(R * .9)), max(1, rnd(R * .75)), u(1)
            l0 = n // 2 - (gap + 1) // 2 - ew if n % 2 else n // 2 - gap // 2 - ew
            front = {}
            for (i, j, k) in v.cells:
                front[(i, j)] = max(k, front.get((i, j), k))
            self._head = dict(v=v, n=n, cc=max(1, n // 5), eye=e, ew=ew, eh=eh, l0=l0, r0=n - l0 - ew, mouth=e - u(1.25), front=front)
        return self._head

    def horn(self, v, start, d, length, r0, color=HORN, bend=(0.0, 0.0, 0.0)):
        """A horn from cell `start` along direction `d` (bending by `bend` a voxel), `length`
        voxels long, `r0` thick at its root and pointed."""
        p, d = np.array(start, float), norm(np.asarray(d, float))
        steps = max(1, rnd(length))
        for s in range(steps):
            r = max(.6, r0 * (1 - s / steps))
            lo, hi = np.floor(p - r).astype(int), np.ceil(p + r).astype(int)
            for i in range(lo[0], hi[0] + 1):
                for j in range(lo[1], hi[1] + 1):
                    for k in range(lo[2], hi[2] + 1):
                        if (i - p[0]) ** 2 + (j - p[1]) ** 2 + (k - p[2]) ** 2 <= r * r:
                            v.set(i, j, k, color)
            p = p + d
            d = norm(d + np.asarray(bend, float))

    # ---------------------------------------------------------------- pieces
    def body(self, ears=False, tusks=False, dragon=False, tail=False, horns=False, goblin=False, troll=False, skull=False):
        """The head and neck, with what a race adds to them: a face (brows, eyes set in with their
        whites, a nose, a mouth, ears), a goblin's big yellow eyes and long ears, a dragon's snout,
        a skull."""
        m = Mesh(self.rig)
        hd = self.head()
        v, n, e, ew, eh, mo = Vox.like(hd["v"]), hd["n"], hd["eye"], hd["ew"], hd["eh"], hd["mouth"]
        v.cells = dict(hd["v"].cells)
        base = hd["v"].cells
        front = hd["front"]
        mid = n // 2
        c = (n - 1) / 2

        def sink(i, j, color, d=1):
            # The front cell taken away (`d` deep), the one behind coloured: an eye or a mouth set in.
            k = front.get((i, j))
            if k is None:
                return
            for s in range(d):
                v.cells.pop((i, j, k - s), None)
            v.set(i, j, k - d, color)

        def out(i, j, color, d=1):
            k = front.get((i, j))
            if k is None:
                return
            for s in range(1, d + 1):
                v.set(i, j, k + s, color)

        def paint(i, j, color):
            k = front.get((i, j))
            if k is not None:
                v.set(i, j, k, color)
        nose = [mid - 1, mid] if n % 2 == 0 else [mid]
        if dragon:
            # A snout from the lower face, its lower jaw lighter; eyes at the sides above it; horns
            # swept back from the brow and a ridge over the skull.
            a, b = u(1), n - u(1)
            long = u(3.5)
            for i in range(a, b):
                for j in range(u(.75), u(3)):
                    edge = min(i - a, b - 1 - i)
                    for k in range(rnd(c), n + long - (1 if edge < u(.5) else 0) - (1 if j >= u(3) - u(.5) else 0)):
                        if (i, j, k) not in v.cells:
                            v.set(i, j, k, BELLY if j < u(1) + u(.75) else SKIN)
            for i0 in (u(.5), n - u(.5) - ew):
                for i in range(i0, i0 + ew):
                    for j in range(u(3), u(3) + eh):
                        paint(i, j, DRAGON_EYE)
            for i0, d in ((u(1.5), -1), (n - 1 - u(1.5), 1)):
                k0 = front.get((i0, n - u(1.5)), rnd(c))
                self.horn(v, (i0, n - u(1.5), k0 - u(1)), (d * .25, .45, -1), u(3.5), u(.7), bend=(0, .04, 0))
            for k in range(0, n - u(1)):
                tops = [j for (i, j, kk) in base if kk == k and i in nose]
                if tops:
                    for i in nose:
                        for jj in range(max(tops) + 1, max(tops) + 1 + max(1, u(.4))):
                            v.set(i, jj, k, HORN)
        elif skull:
            # Eye sockets and a nose hole set deep, teeth; hollow cheeks.
            for i0 in (hd["l0"], hd["r0"]):
                for i in range(i0 - 1, i0 + ew + 1):
                    for j in range(e - 1, e + eh):
                        sink(i, j, EYE, 2)
            for i in nose:
                for j in range(e - u(1), e - 1):
                    sink(i, j, EYE, 2)
            for i in range(u(.75), n - u(.75)):
                if (i // max(1, u(.4))) % 2 == 0:
                    sink(i, mo - 1, EYE)
                    sink(i, mo, EYE)
            for (i, j, k) in list(v.cells):
                if 1 <= j < e - 1 and k >= c and (i - c) * (i - c) > (n / 2 - u(.6)) ** 2:
                    v.cells.pop((i, j, k), None)
        else:
            lid = MOUTH
            for i0 in (hd["l0"], hd["r0"]):
                if goblin:
                    # Big yellow eyes, a dark pupil low and toward the nose: they must read at
                    # the game's size.
                    gw, gh = ew + u(.5), eh + u(.5)
                    gi = i0 - (u(.5) if i0 == hd["l0"] else 0)
                    for x in range(gw):
                        for j in range(e - u(.25), e - u(.25) + gh):
                            if x in (0, gw - 1) and j in (e - u(.25), e - u(.25) + gh - 1):
                                continue                  # rounded corners
                            inner = x >= gw - u(.5) if i0 == hd["l0"] else x < u(.5)
                            pupil = inner and j < e - u(.25) + u(.5)
                            paint(gi + x, j, EYE if pupil else DRAGON_EYE)
                    for x in range(-1, gw + 1):
                        out(gi + x, e - u(.25) + gh, SKIN, 1)
                    continue
                for x in range(ew):
                    iris = 0 < x < ew - 1 if ew >= 3 else True
                    for j in range(e, e + max(1, eh - 1)):
                        sink(i0 + x, j, EYE if iris else EYE_WHITE)
                    if eh >= 2:
                        sink(i0 + x, e + eh - 1, lid)
                # The brow: a ridge over the eye, in the hair's colour (skin on trolls).
                for x in range(-1, ew + 1):
                    out(i0 + x, e + eh, SKIN if troll else HAIR, 2 if troll else 1)
            # The nose: a ridge between the eyes down to its tip, the tip wider.
            for j in range(mo + 2, e + 1):
                for i in nose:
                    out(i, j, SKIN, 2 if j <= mo + 3 or goblin else 1)
            for i in (nose[0] - 1, nose[-1] + 1):
                out(i, mo + 2, SKIN)
            if goblin or troll:
                for i in nose:
                    for j in range(mo + 2, e):
                        out(i, j, SKIN, u(.75))
            # The mouth: a line set in.
            for i in range(mid - u(.6), n - (mid - u(.6))):
                sink(i, mo, MOUTH)
        # Ears: a human's small, at the eyes' height; an elf's long and pointed; a goblin's longer.
        rows = {}
        for (i, j, k) in base:
            rows.setdefault(j, []).append((i, k))
        if not (ears or goblin or dragon or skull):
            for j in range(e - u(1), e + u(.5)):
                row = [i for (i, k) in rows.get(j, []) if abs(k - c) <= 1]
                if not row:
                    continue
                for i in (min(row) - 1, max(row) + 1):
                    for k in range(rnd(c) - u(.4), rnd(c) + u(.4)):
                        v.set(i, j, k, SKIN)
        if goblin:
            row = [i for (i, k) in rows.get(e, [])]
            lo, hi = min(row), max(row)
            for i0, d in ((lo - 1, -1), (hi + 1, 1)):
                steps = u(2.5)
                for step in range(steps):
                    # (Tapering to the tip, but thick enough everywhere that the smoothing keeps
                    # it: read at the game's size, the ears are what makes a goblin.)
                    tall = max(u(.5), rnd(u(1.75) * (1 - step / steps * .8)))
                    deep = max(u(.5), rnd(u(1) * (1 - step / steps * .6)))
                    for kk in range(deep):
                        for jj in range(tall):
                            v.set(i0 + d * step, e + step // 3 + jj - tall // 2, n // 2 - step // 2 - kk, SKIN)
        if ears:
            row = [i for (i, k) in rows.get(e, [])]
            lo, hi = min(row), max(row)
            for i0, d in ((lo - 1, -1), (hi + 1, 1)):
                steps = u(1.75)
                for step in range(steps):
                    deep = max(u(.5), rnd(u(.9) * (1 - step / steps * .5)))
                    for kk in range(deep):
                        for w in range(max(1, u(.5))):
                            v.set(i0 + d * (step // 2) + d * w * 0, e - u(.25) + step, n // 2 - step // 2 - kk + w, SKIN)
        if tusks or troll:
            for i in (hd["l0"] + ew - 1, hd["r0"]):
                for j in range(mo - u(.5), mo + u(.75 if troll else .5)):
                    for ii in (i, i + (1 if i == hd["r0"] else -1)):
                        out(ii, j, IVORY, u(.5))
        if horns:
            for i0, d in ((u(1.5), -1), (n - 1 - u(1.5), 1)):
                k0 = front.get((i0, n - u(1)), rnd(c)) - u(1.5)
                self.horn(v, (i0, n - u(1.25), k0), (d * .35, 1, -.2), u(2.5), u(.55), bend=(0, -.04, -.08))
        v.emit(m)
        # The neck: round.
        rig = self.rig
        neck, head = rig.p("neck"), rig.p("Head")
        nw = ev(2 * R)
        nrows = max(1, rnd((head[1] - .03 - neck[1]) / V))
        nv = Vox(np.array([neck[0], neck[1], neck[2] + .005]), X, Y, Z, (V, (head[1] - .03 - neck[1]) / nrows, V), "neck")
        for j in range(nrows):
            for i in range(-nw // 2, nw // 2):
                for k in range(-nw // 2, nw // 2):
                    if ell(i + .5, k + .5, 0, 0, nw / 2, nw / 2) <= 1.08:
                        nv.set(i, j, k, SKIN)
        nv.emit(m)
        if tail:
            self.tail(m, horn_tip=horns)
        return m

    def tail(self, m, horn_tip=False):
        hips = self.rig.p("Hips")
        w = ev(3 * R) if not horn_tip else ev(1.5 * R)
        d = self.torso()["dims"][0][1]
        v = Vox(np.array([hips[0], hips[1] - .09, hips[2]]), X, Y, Z, V, "Hips")
        steps = u(11)
        for s in range(steps):
            ww = max(1, rnd(w * (1 - s / steps * .8)))
            j = -rnd(s * 1.25 * R0 / R)
            for i in range(-ww // 2, ww - ww // 2):
                for jj in range(j - 1, j + ww):
                    if ell(i + .5, jj - j - ww / 2 + 1, 0, 0, ww / 2 + .5, ww / 2 + .5) <= 1.15:
                        v.set(i, jj + u(2) - ww, -d // 2 - 1 - s, SKIN)
        v.emit(m)

    def outfit(self, name):
        """Everything below the neck in one outfit: torso, arms, hands, legs and feet; round torso
        rows, a raised belt and buckle, round boots with soles."""
        o = OUTFITS[name]()
        m = Mesh(self.rig)
        rig, t = self.rig, self.torso()
        n, dims, fdims, belt0, h = t["n"], t["dims"], t["fdims"], t["belt"], t["h"]
        bones = ["Hips", "Spine02", {"Spine01": .5, "Spine": .5}]
        zcol = [o["pelvis"], o["waist"], o["chest"]]
        vox = [Vox(t["ctr"], X, Y, Z, (V, h, V), bone) for bone in bones]
        inside = lambda i, k, w, d: ell(i + .5, k + .5, 0, 0, w / 2, d / 2, 2.3) <= 1.0  # noqa: E731
        for j, (w, d, z) in enumerate(dims):
            col = zcol[z]
            if o.get("bands") and col == o["bands"][0] and (j // u(1)) % 2:
                col = o["bands"][1]                           # mail and plate bands: every other row
            belt = o.get("belt") and belt0 <= j < belt0 + u(1)
            if belt:
                col = o["belt"]
            fw, fd = fdims[j]
            ww, dd = (w + 2, d + 2) if belt else (w, d)
            fw, fd = (fw + 2, fd + 2) if belt else (fw, fd)
            for i in range(-ww // 2 - 1, ww // 2 + 1):
                for k in range(-dd // 2 - 1, dd // 2 + 1):
                    if inside(i, k, fw, fd):
                        vox[z].set(i, j, k, col)

        def front(j, i, color, back=False):
            ks = [k for (a, b, k) in vox[dims[j][2]].cells if a == i and b == j]
            if not ks:
                return
            for k in [max(ks)] + ([min(ks)] if back else []):
                vox[dims[j][2]].set(i, j, k, color)
        if o.get("buckle"):
            for j in range(belt0, belt0 + u(1)):
                for i in range(-u(.6), u(.6)):
                    edge = j in (belt0, belt0 + u(1) - 1) or i in (-u(.6), u(.6) - 1)
                    front(j, i, o["buckle"] if edge else o["belt"])
        if o.get("strap"):
            for j in range(belt0 + u(1), n):
                w = dims[j][0]
                x = (w // 2 - 2) - (n - 1 - j) * (w - 3) / max(1, n - 1 - belt0)
                for e in range(max(1, rnd(R * .6))):
                    front(j, rnd(x) - e, o["strap"], back=True)
        if o.get("collar"):
            for j in range(n - u(1), n):
                for (i, jj, k) in list(vox[2].cells):
                    if jj == j and abs(i + .5) < u(1.5):
                        vox[2].set(i, jj, k, o["collar"])
        elif o.get("neckline"):
            for step, j in enumerate(range(n - 1, n - 1 - u(1), -1)):
                for i in range(-u(.5) + step, u(.5) - step):
                    front(j, i, SKIN)
        if o.get("buttons"):
            for j in range(belt0 + u(1), n - u(1), u(.75)):
                for i in (-1, 0):
                    front(j, i, o["buttons"])
        panel = o.get("panel")
        if panel:
            # An apron or a tabard: the middle of the front (and back) from the hips up.
            for j in range(0, rnd(panel["top"] * n)):
                if o.get("belt") and belt0 <= j < belt0 + u(1):
                    continue
                w = dims[j][0]
                for i in range(-w // 2 + 1, w // 2 - 1):
                    edge = panel.get("trim") and (i - (-w // 2 + 1) < u(.4) or w // 2 - 2 - i < u(.4) or j >= rnd(panel["top"] * n) - u(.4))
                    front(j, i, panel["trim"] if edge else panel["color"], back=panel.get("back", False))
        if o.get("ragged"):
            for (i, j, k) in [c for c in vox[0].cells if c[1] < u(.5) and ((c[0] // u(.5)) * 7 + (c[2] // u(.5)) * 3) % 4 == 0]:
                vox[0].cells.pop((i, j, k))
        blocks = list(vox)
        if o.get("skirt"):
            blocks.append(self.skirt(o["skirt"], o.get("hem")))
        for s in ("Left", "Right"):
            a, b, hnd, end = (rig.p(f"{s}{nm}") for nm in ("Arm", "ForeArm", "Hand", "Hand_End"))
            self.limb(blocks, a, b, self.aw, f"{s}Arm", o["upper"], o.get("pauldron"))
            self.limb(blocks, b, hnd, self.aw, f"{s}ForeArm", o["fore"], o.get("cuff"))
            self.limb(blocks, hnd, hnd + norm(end - hnd) * .09, self.aw, f"{s}Hand", [(0, o.get("hand", SKIN))])
            a, b, f = (rig.p(f"{s}{nm}") for nm in ("UpLeg", "Leg", "Foot"))
            thigh = self.limb(blocks, a, b, self.lw, f"{s}UpLeg", o["thigh"], o.get("thigh_shell"))
            if panel and not o.get("skirt"):
                # The apron's or tabard's flap over the thighs (the block's front is its last layer).
                for j in range(0, rnd(panel["legs"] * thigh.rows)):
                    for i in range(thigh.w):
                        ks = [k for (a2, b2, k) in thigh.cells if a2 == i and b2 == j]
                        if ks:
                            thigh.set(i, j, max(ks), panel["color"])
                            if panel.get("back"):
                                thigh.set(i, j, min(ks), panel["color"])
            self.limb(blocks, b, f, self.lw, f"{s}Leg", o["shin"], o.get("shin_shell"))
            w = self.lw
            rows, length, toe = max(2, rnd(f[1] / V)), w + u(2), u(1.5)
            fv = Vox(np.array([f[0] - w * V / 2, 0.0, f[2] + .045 - length * V / 2]), X, Y, Z, (V, f[1] / rows, V), f"{s}Foot")
            r = w / 2
            for j in range(rows):
                for i in range(w):
                    for k in range(length):
                        ahead = length - 1 - k
                        if ahead < toe and j >= rows - 1 - (toe - 1 - ahead) * rows // (2 * toe):
                            continue                     # the toe slopes down
                        # Round toe and heel seen from above.
                        dz = max(0.0, r - .5 - ahead, r - .5 - k)
                        if ell(i, dz, (w - 1) / 2, 0, r, r) > 1.05:
                            continue
                        sole = j < max(1, u(.25)) and o["foot"] != SKIN
                        fv.set(i, j, k, SOLE if sole else o["foot"])
            blocks.append(fv)
        for v in blocks:
            v.emit(m)
        return m

    def bones(self):
        """A skeleton below the neck: a spine, ribs, a pelvis and thin limbs, in the skin colour (a
        skeleton's "skin" is bone), with the dark between the ribs left open."""
        m = Mesh(self.rig)
        rig, t = self.rig, self.torso()
        n, dims, h = t["n"], t["dims"], t["h"]
        bones = ["Hips", "Spine02", {"Spine01": .5, "Spine": .5}]
        vox = [Vox(t["ctr"], X, Y, Z, (V, h, V), bone) for bone in bones]
        sh = max(1, u(.5))
        for j, (w, d, z) in enumerate(dims):
            rib = z == 2 and ((n - 1 - j) // max(1, u(.5))) % 3 != 2          # two rows of rib, one gap
            hip = j < u(1.5)
            for i in range(-w // 2, w // 2):
                for k in range(-d // 2, d // 2):
                    if ell(i + .5, k + .5, 0, 0, w / 2, d / 2, 2.3) > 1.0:
                        continue
                    spine = abs(i + .5) < u(.75) and k < -d // 2 + u(1.5)
                    shell = ell(i + .5, k + .5, 0, 0, w / 2 - sh, d / 2 - sh, 2.3) > 1.0
                    if spine or ((rib or hip) and shell and not (rib and abs(i + .5) < u(.5) and k > 0)):
                        vox[z].set(i, j, k, SKIN)
        blocks = list(vox)
        aw, lw = max(2, self.aw - u(1)), max(2, self.lw - u(1.5))
        for s in ("Left", "Right"):
            a, b, hnd, end = (rig.p(f"{s}{nm}") for nm in ("Arm", "ForeArm", "Hand", "Hand_End"))
            self.limb(blocks, a, b, aw, f"{s}Arm", [(0, SKIN)], {(0, .12): SKIN, (.9, 1): SKIN})
            self.limb(blocks, b, hnd, aw, f"{s}ForeArm", [(0, SKIN)])
            self.limb(blocks, hnd, hnd + norm(end - hnd) * .09, aw + u(.5), f"{s}Hand", [(0, SKIN)])
            a, b, f = (rig.p(f"{s}{nm}") for nm in ("UpLeg", "Leg", "Foot"))
            self.limb(blocks, a, b, lw, f"{s}UpLeg", [(0, SKIN)], {(.9, 1): SKIN})
            self.limb(blocks, b, f, lw, f"{s}Leg", [(0, SKIN)])
            rows, length = max(2, rnd(f[1] / V)), lw + u(2)
            fv = Vox(np.array([f[0] - lw * V / 2, 0.0, f[2] + .045 - length * V / 2]), X, Y, Z, (V, f[1] / rows, V), f"{s}Foot")
            for j in range(rows):
                for i in range(lw):
                    for k in range(length):
                        if j < max(1, rows // 2) or k < lw:
                            fv.set(i, j, k, SKIN)
            blocks.append(fv)
        for v in blocks:
            v.emit(m)
        return m

    def skirt(self, color, hem):
        """A skirt from the hips down to the ankles, widening, with folds round its hem."""
        rig, t = self.rig, self.torso()
        hips = rig.p("Hips")
        top = (rig.p("LeftUpLeg")[1] + rig.p("RightUpLeg")[1]) / 2
        low = rig.p("LeftFoot")[1] + .018
        rows = max(1, rnd((top - low) / V))
        w0, d0 = t["dims"][rnd(.12 * t["n"])][:2]
        v = Vox(np.array([hips[0], low, t["ctr"][2]]), X, Y, Z, (V, (top - low) / rows, V), "Hips")
        for j in range(rows):
            f = 1 - j / max(1, rows - 1)                       # 1 at the hem
            fw, fd = w0 + R * 2 * (.7 + .5 * f), d0 + R * 3 * (.9 + .4 * f)
            w, d = ev(fw), ev(fd)
            col = hem if hem and j < max(1, u(.5)) else color
            for i in range(-w // 2 - 1, w // 2 + 1):
                for k in range(-d // 2 - 1, d // 2 + 1):
                    ang = np.arctan2(k + .5, i + .5)
                    fold = .04 * (1 - j / rows) * np.cos(ang * 9)
                    if ell(i + .5, k + .5, 0, 0, fw / 2, fd / 2, 2.2) <= 1.0 + fold:
                        v.set(i, j, k, col)
        return v

    def cap(self, v, color, rows, front=False, back=None, sides=None, top=True, grow=None):
        """A shell grown from the round head (`grow` voxels, TH by default): over the top down to
        row `rows` (thin over the forehead unless `front`; none above `rows` unless `top`), the
        back down to `back`, the sides down to `sides`."""
        hd = self.head()
        head, n = hd["v"].cells, hd["n"]
        t = TH if grow is None else grow
        c = (n - 1) / 2
        lo = rows
        start = min(lo, back if back is not None else lo, sides if sides is not None else lo)
        for i in range(-t - 1, n + t + 1):
            for k in range(-t - 1, n + t + 1):
                x, z = (i - c) / (n / 2), (k - c) / (n / 2)
                for j in range(start, n + t + 1):
                    if (i, j, k) in head:
                        continue
                    if j >= lo:
                        if not top:
                            continue
                        thin = not front and z > .35
                        ok = self.head_inside(i, j, k, grow=min(1, t) if thin else t)
                    else:
                        straight = self.head_inside(i, j, k, grow=t, straight=True)
                        ok = straight and ((back is not None and j >= back and z < -.3) or (sides is not None and j >= sides and abs(x) > .5 and k < n - u(2)))
                    if ok:
                        v.set(i, j, k, color)

    def hair(self, style):
        hd = self.head()
        head, n = hd["v"], hd["n"]
        v = Vox.like(head)
        mid = n // 2
        c = (n - 1) / 2
        if style == "mohawk":
            # A crest over the middle of the skull from the nape to the brow, standing up.
            w = max(2, u(.75))
            for i in range(mid - w // 2, mid - w // 2 + w):
                for k in range(-TH, n):
                    for j in range(rnd(n * .45), n + u(2.5)):
                        z = (k - c) / (n / 2)
                        if (i, j, k) in head.cells or z > .55:
                            continue
                        if self.head_inside(i, j, k, grow=u(2) * (1 - max(0.0, z) * .8)) and (j > n * .6 or z < -.2):
                            v.set(i, j, k, HAIR)
        else:
            long = style == "long"
            self.cap(v, HAIR, n - u(1), back=-u(3) if long else n - u(3), sides=u(1) if long else n - u(2))
            # A fringe over the brow, uneven, lying on the forehead.
            for i in range(1, n - 1):
                for j in range(n - u(1) - (u(.5) if (i // max(1, u(.5))) % 3 == 0 else 0), n):
                    k = hd["front"].get((i, j))
                    if j > hd["eye"] + hd["eh"] + 1 and k is not None:
                        for d in range(1, max(2, TH)):
                            v.set(i, j, k + d, HAIR)
            if style == "ponytail":
                w = max(1, u(.75))
                for i in range(mid - w // 2, mid - w // 2 + w):
                    for k in range(-TH - w, -TH):
                        for j in range(-u(1), n - u(2)):
                            if ell(i + .5 - mid, k + .5 + TH + w / 2, 0, 0, w / 2 + .3, w / 2 + .3) > 1.2:
                                continue
                            v.set(i, j, k, TRIM if j >= n - u(2) - max(1, u(.5)) else HAIR)
            if style == "bun":
                b = u(3)
                i0, j0, k0 = mid - b // 2, n - u(1), -TH - u(2)
                cb = (b - 1) / 2
                for i in range(i0, i0 + b):
                    for j in range(j0, j0 + b):
                        for k in range(k0, -TH + 2):
                            if ((i - i0 - cb) / (b / 2)) ** 2 + ((j - j0 - cb) / (b / 2)) ** 2 + ((k - k0 - cb) / (b / 2)) ** 2 <= 1.05:
                                v.set(i, j, k, HAIR)
        m = Mesh(self.rig)
        v.emit(m, hidden=head.cells)
        return m

    def beard(self, kind):
        hd = self.head()
        head, n, t = hd["v"], hd["n"], TH
        c = (n - 1) / 2
        v = Vox.like(head)
        for j in range(0, hd["mouth"] + 1):
            for i in range(-t, n + t):
                for k in range(-t, n + t):
                    if (i, j, k) in head.cells or not self.head_inside(i, j, k, grow=t * .7):
                        continue
                    if (k - c) / (n / 2) < -.1:
                        continue
                    if j == hd["mouth"] and abs(i - c) <= u(.8):
                        continue                              # the mouth shows
                    v.set(i, j, k, HAIR)
        if kind == "long":
            steps = u(5)
            for step, j in enumerate(range(-1, -steps, -1)):
                half = (n / 2 - 1) * (1 - step / max(1, steps - 1)) + 1
                for i in range(n):
                    for k in range(n - u(2.5) + min(step, u(.5)), n + t - u(1)):
                        if ell(i, k, c, n - u(1.5), half + .5, u(1.6)) <= 1.0:
                            v.set(i, j, k, HAIR)
        m = Mesh(self.rig)
        v.emit(m, hidden=head.cells)
        return m

    def headwear(self, kind):
        """Hats, a helmet and a hood, grown from the round head like hair. Hats bring the hair that
        shows under them (at the back and the sides, in the hair colour)."""
        hd = self.head()
        head, n, t, e, eh = hd["v"], hd["n"], TH, hd["eye"], hd["eh"]
        c = (n - 1) / 2
        v = Vox.like(head)

        def tops(i0, i1):
            """The highest cell of `v` in each column (i, k) with i0 <= i < i1."""
            out = {}
            for (i, j, k) in v.cells:
                if i0 <= i < i1:
                    out[(i, k)] = max(j, out.get((i, k), j))
            return out
        if kind == "helmet":
            self.cap(v, METAL, 0, front=True)
            # The eye slit across the face, a nose guard left in the middle.
            for (i, j, k) in list(v.cells):
                if e - 1 <= j < e + eh + 1 and (k - c) / (n / 2) > .3 and abs(i - c) > max(.6, R * .4):
                    v.cells.pop((i, j, k))
            # A rim round the lower edge.
            for (i, j, k) in list(v.cells):
                if j < u(.5):
                    v.set(i, j, k, METAL_DARK)
            # A crest over the top, front to back.
            w = max(1, u(.6))
            for (i, k), j in tops(rnd(c - w / 2 + .5), rnd(c - w / 2 + .5) + w).items():
                if (k - c) / (n / 2) < .75:
                    for jj in range(j + 1, j + 1 + u(1.25)):
                        v.set(i, jj, k, TRIM)
        elif kind in ("straw_hat", "chef_hat", "wizard_hat"):
            col = dict(straw_hat=STRAW, chef_hat=APRON, wizard_hat=CLOTH)[kind]
            brim = n - u(1.5)
            # The hair that shows under the hat: at the back and the sides, down to the ears.
            self.cap(v, HAIR, brim, back=n - u(3.5), sides=n - u(3), top=False)
            # The crown, as thick at the front as all round.
            self.cap(v, col, brim, front=True)
            if kind != "chef_hat":
                # A round brim, two voxels thick, wider on the straw hat.
                b = u(2) if kind == "straw_hat" else u(1.5)
                r = n / 2 + t + b
                for i in range(-t - b - 1, n + t + b + 1):
                    for k in range(-t - b - 1, n + t + b + 1):
                        if ell(i, k, c, c, r, r, 2.2) <= 1.0:
                            for j in (brim - 1, brim):
                                if (i, j, k) not in head.cells:
                                    v.set(i, j, k, col)
            if kind == "chef_hat":
                # A band from the brim up, then the puffed top, wider than the band.
                h = u(2.5)
                top = n + t - 1
                for j in range(brim, top + h):
                    f = max(0.0, (j - top) / h)
                    r = n / 2 + t if j < top else n / 2 + t + u(.6) * np.sin(np.pi * min(1.0, f * 1.4)) - u(1.2) * max(0.0, f - .7) / .3
                    for i in range(-t - u(1), n + t + u(1)):
                        for k in range(-t - u(1), n + t + u(1)):
                            if (i, j, k) not in head.cells and ell(i, k, c, c, r, r, 2.2) <= 1.0:
                                v.set(i, j, k, col)
            if kind == "wizard_hat":
                # The cone, its tip bent back; a band of trim round its foot.
                steps = u(5)
                k_top = max(j for (i, j, k) in v.cells)
                for s in range(steps):
                    half = (n / 2 + t) * (1 - (s + 1) / (steps + 1)) + .5
                    lean = rnd(.08 * (R0 * s / R) ** 2 * R)
                    for i in range(rnd(c - half) - 1, rnd(c + half) + 2):
                        for k in range(rnd(c - half) - lean - 1, rnd(c + half) - lean + 2):
                            if ell(i, k + lean, c, c, half, half) <= 1.0:
                                v.set(i, k_top - u(1) + s, k, TRIM if s < u(.5) else col)
        else:
            # A hood: over the head, down the back and the sides to the shoulders, the face open,
            # a thicker rim round the opening.
            self.cap(v, CLOTH, n - u(1), front=True, back=-u(1.5), sides=-u(1.5))
            for i in range(-t - 1, n + t + 1):
                for j in range(-u(1.5), n):
                    for k in range(n - u(3), n - u(1.75)):
                        x = (i - c) / (n / 2)
                        if abs(x) > .45 and (i, j, k) not in head.cells and self.head_inside(i, j, k, grow=t + u(.4), straight=True):
                            v.set(i, j, k, CLOTH_DARK)
        m = Mesh(self.rig)
        v.emit(m, hidden=head.cells)
        return m

    def cloak(self):
        rig, t = self.rig, self.torso()
        n, h, q, dims = t["n"], t["h"], t["chest"], t["dims"]
        y0 = t["y"][0]
        hips, knee, foot = rig.p("Hips"), rig.p("LeftLeg"), rig.p("LeftFoot")
        th = max(2, TH - 1)
        m = Mesh(self.rig)
        up = Vox(t["ctr"], X, Y, Z, (V, h, V), {"Spine01": .5, "Spine": .5})
        for j in range(q, n + 1):
            w, d, _ = dims[min(j, n - 1)]
            w += 2 * u(1)
            for i in range(-w // 2, w // 2):
                for k in range(-d // 2 - th - 1, -d // 2 + u(1.5)):
                    if j < n and k >= -d // 2 - 1:
                        continue                              # behind the back only
                    if j == n and k >= -d // 2 and abs(i + .5) < w / 2 - u(1):
                        continue                              # over the shoulders: two straps
                    up.set(i, j, k, CLOAK)
        up.emit(m)
        low_y = (knee[1] + foot[1]) / 2
        rows = max(1, rnd((y0 + q * h - low_y) / V))
        w, d, _ = dims[q]
        w += 2 * u(1)
        lo = Vox(np.array([hips[0], low_y, t["ctr"][2] - V * .5]), X, Y, Z, (V, (y0 + q * h - low_y) / rows, V), "Hips")
        for j in range(rows):
            ww = w + 2 * rnd(u(1) * (1 - j / rows))
            for i in range(-ww // 2, ww // 2):
                if j < u(.5) and (i // u(.5)) % 4 == 0:
                    continue                                  # a ragged hem
                for k in range(-d // 2 - th - 1, -d // 2 - 1):
                    lo.set(i, j, k, CLOAK)
        lo.emit(m)
        return m

    def wings(self, kind):
        """Folded wings on the back, worn in the cloak's place: feathered (an angel's, a harpy's)
        or a bat's (a devil's, a gargoyle's). Their colours are the feature `wings`."""
        t = self.torso()
        n, h, q, dims = t["n"], t["h"], t["chest"], t["dims"]
        m = Mesh(self.rig)
        v = Vox(t["ctr"], X, Y, Z, (V, h, V), {"Spine01": .5, "Spine": .5})
        _, d, _ = dims[min(q + 1, n - 1)]
        thick = u(.75)
        back = -d // 2 - 2
        bat = kind == "bat"
        span, top, low = u(9), n + u(5.5), q - u(9)
        for a in range(span):
            f = (a + .5) / span
            hi = q + (top - q) * (1 - ((f - .5) / .5) ** 2 * (.5 if f < .5 else 1))      # the arm arches up, then down to the tip
            lo = low + (hi - low) * f ** (1.6 if bat else 2.4)                             # the lower edge rises to the tip
            if bat and (a // max(1, u(.5))) % 4 == 3:
                lo += u(1.5)                                                               # scallops between the fingers
            for j in range(rnd(lo), rnd(hi) + 1):
                edge = j >= rnd(hi) - u(.5)
                rib = bat and (a // max(1, u(.5))) % 4 == 0
                band = not bat and ((j - a // 2) // max(1, u(.5))) % 4 == 0
                cc = WING_DARK if (edge or rib or band) else WING
                for sx in (1, -1):
                    i = sx * (a + u(.5)) - (1 if sx < 0 else 0)
                    for k in range(back - thick + 1, back + 1):
                        v.set(i, j, k, cc)
        for i in range(-u(.5), u(.5)):                                                   # where the wings join the back
            for j in range(q, n):
                for k in range(back - thick + 1, back + 1):
                    v.set(i, j, k, WING_DARK)
        v.emit(m)
        return m

    def stand(self):
        """The standing figure's height (model units): floor to the top of the bare head."""
        hd = self.head()
        return float(hd["v"].o[1] + hd["n"] * V)
