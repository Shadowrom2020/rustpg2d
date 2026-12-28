//! Which bone of one skeleton is which bone of another ([`BoneMap`]): what a clip is carried through (`carry.rs`). Guessed by equal
//! names, by names alike (case, separators, prefixes such as `mixamorig:`, ways to say left and right), then by the shape of the two
//! skeletons ([`Shape`]: the hips, the back, the neck and the head, the tail, each limb's bones from the body outwards), and
//! corrected by hand. A name doesn't count where the shapes say otherwise: the cow's left foreleg begins with a bone called
//! `clavicle.L`, its right one with `clavicle.R` and `frontUpr.R`.

use std::collections::BTreeMap;

use gfx::math::Vec3;
use rustpg_engine::model::carry::Pair;
use rustpg_engine::model::Model;
use serde::{Deserialize, Serialize};

use crate::limbs::limbs;

/// How a pair of bones was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum How {
    Name,
    Alike,
    Shape,
    Hand,
}

impl How {
    pub fn said(self) -> &'static str {
        match self {
            How::Name => "same name",
            How::Alike => "name alike",
            How::Shape => "by shape",
            How::Hand => "by hand",
        }
    }
}

/// What a bone has: its partner, or none by the creator's word.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Partner {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    pub how: How,
}

/// The partner of each bone (by name) of the model that gets clips; one that isn't in it has none.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BoneMap(pub BTreeMap<String, Partner>);

impl BoneMap {
    /// The partner of `bone`.
    pub fn of(&self, bone: &str) -> Option<&str> {
        self.0.get(bone)?.from.as_deref()
    }

    /// How many bones have a partner.
    pub fn paired(&self) -> usize {
        self.0.values().filter(|p| p.from.is_some()).count()
    }

    /// Whether every bone has the same partner in both, however it was found.
    pub fn pairs_as(&self, other: &BoneMap) -> bool {
        self.0.keys().chain(other.0.keys()).all(|b| self.of(b) == other.of(b))
    }

    /// Without the bones either model hasn't (any more).
    pub fn kept(mut self, to: &Model, from: &Model) -> BoneMap {
        let has = |m: &Model, bone: &str| joint(m, bone).is_some();
        self.0.retain(|b, p| has(to, b) && p.from.as_deref().is_none_or(|f| has(from, f)));
        self
    }

    /// The pairs a clip is carried through: the hips move as well, and the bones of an arm (or a wing) point as the other's first, so
    /// that arms stretched out at rest on one skeleton and hanging on the other go the same way. Legs keep how they stand.
    pub fn pairs(&self, to: &Model, from: &Model) -> Vec<Pair> {
        let (shape, theirs) = (Shape::of(to), Shape::of(from));
        self.0
            .iter()
            .filter_map(|(b, p)| {
                let (bone, from) = (joint(to, b)?, joint(from, p.from.as_deref()?)?);
                Some(Pair { bone, from, moves: shape.hips == Some(bone), along: shape.on_arm(bone) && theirs.on_arm(from) })
            })
            .collect()
    }

    /// What can be guessed of `to`'s bones on `from`'s.
    pub fn guess(to: &Model, from: &Model) -> BoneMap {
        let (shape, theirs) = (Shape::of(to), Shape::of(from));
        let names = |m: &Model| -> Vec<(usize, String)> { m.joints.iter().map(|&j| (j, m.nodes[j].name.clone())).filter(|j| !j.1.is_empty()).collect() };
        let (own, other) = (names(to), names(from));
        let mut out: BTreeMap<usize, (usize, How)> = BTreeMap::new();
        let taken = |out: &BTreeMap<usize, (usize, How)>, j: usize| out.values().any(|v| v.0 == j);
        for (b, name) in &own {
            if let Some((f, _)) = other.iter().find(|o| o.1 == *name).filter(|o| shape.fits(*b, &theirs, o.0)) {
                out.insert(*b, (*f, How::Name));
            }
        }
        for (b, name) in &own {
            let (like, only) = (plain(name), |of: &[(usize, String)], like: &(String, Side)| of.iter().filter(|o| plain(&o.1) == *like).count() == 1);
            if out.contains_key(b) || !only(&own, &like) || !only(&other, &like) {
                continue;
            }
            if let Some((f, _)) = other.iter().find(|o| plain(&o.1) == like).filter(|o| !taken(&out, o.0) && shape.fits(*b, &theirs, o.0)) {
                out.insert(*b, (*f, How::Alike));
            }
        }
        for (b, f, shared) in shape.partners(&theirs) {
            if !out.contains_key(&b) && (shared || !taken(&out, f)) {
                out.insert(b, (f, How::Shape));
            }
        }
        let name = |m: &Model, j: usize| m.nodes[j].name.clone();
        BoneMap(out.into_iter().filter(|(b, _)| !name(to, *b).is_empty()).map(|(b, (f, how))| (name(to, b), Partner { from: Some(name(from, f)), how })).collect())
    }
}

/// The joint of `m` called `bone`.
pub fn joint(m: &Model, bone: &str) -> Option<usize> {
    m.joints.iter().copied().find(|&j| !bone.is_empty() && m.nodes[j].name == bone)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Left,
    Right,
    None,
}

/// A bone's name without what differs from program to program, and its side: `mixamorig:LeftUpLeg`, `up_leg.L` and `l_upleg` are one.
fn plain(name: &str) -> (String, Side) {
    let name = name.rsplit(':').next().unwrap_or(name);
    let name = ["mixamorig", "Bip001", "Bip01", "bip001", "bip01", "DEF-", "ORG-"].iter().find_map(|p| name.strip_prefix(p).filter(|r| !r.is_empty())).unwrap_or(name);
    // Words: at separators, where a capital follows a small letter, and round numbers.
    let mut words: Vec<String> = vec![String::new()];
    let mut before = ' ';
    for c in name.chars() {
        let cut = (c.is_uppercase() && before.is_lowercase()) || (c.is_ascii_digit() != before.is_ascii_digit());
        if !c.is_alphanumeric() || cut {
            words.push(String::new());
        }
        if c.is_alphanumeric() {
            words.last_mut().unwrap_or(&mut String::new()).extend(c.to_lowercase());
        }
        before = c;
    }
    words.retain(|w| !w.is_empty());
    let mut side = Side::None;
    words.retain(|w| {
        let s = match w.as_str() {
            "l" | "left" => Side::Left,
            "r" | "right" => Side::Right,
            _ => return true,
        };
        side = s;
        false
    });
    // (`leftupleg`: nothing says where the word ends.)
    if let (Side::None, Some(first)) = (side, words.first_mut()) {
        for (word, s) in [("left", Side::Left), ("right", Side::Right)] {
            if let Some(rest) = first.strip_prefix(word).filter(|r| !r.is_empty()).map(str::to_string) {
                (*first, side) = (rest, s);
                break;
            }
        }
    }
    (words.iter().map(|w| if w.bytes().all(|b| b.is_ascii_digit()) { w.trim_start_matches('0') } else { w }).collect(), side)
}

/// Where a bone belongs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Hips,
    /// The back or the neck.
    Back,
    Head,
    Tail,
    /// A limb's bone: which limb, and which of its bones.
    Limb(usize, bool, Part),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    /// Between the body and the upper bone: a collar bone, a shoulder blade.
    Above,
    Upper,
    Lower,
    /// Where the lower bone ends, and what is below it: a hock, a paw, toes.
    End,
}

/// A limb from the body outwards.
#[derive(Clone, Debug, PartialEq)]
struct Chain {
    /// Counted from the hips on: the legs an animal or a person stands on first, then forelegs or arms, then wings.
    rank: usize,
    left: bool,
    /// Above the upper bone, the nearest to it first.
    above: Vec<usize>,
    upper: usize,
    lower: usize,
    /// The knuckle and what is below it.
    ends: Vec<usize>,
    /// It stands on the ground.
    stands: bool,
    /// The knuckle is a hock: the paw is below it.
    hock: bool,
}

impl Chain {
    /// Its last bones from the paw or the hand on.
    fn paw(&self) -> &[usize] {
        &self.ends[(self.hock as usize).min(self.ends.len())..]
    }
}

/// What the bones of a skeleton are, found from how it stands at rest (facing the front) and what hangs on what.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    pub hips: Option<usize>,
    /// From the hips to where the forelegs, arms or wings hang (that one with them), then to the head, without either.
    spine: Vec<usize>,
    neck: Vec<usize>,
    head: Option<usize>,
    tail: Vec<usize>,
    limbs: Vec<Chain>,
}

impl Shape {
    pub fn of(m: &Model) -> Shape {
        let joints = m.joints_at_rest();
        let find = |n: usize| joints.iter().find(|j| j.0 == n);
        let parent = |n: usize| find(n).and_then(|j| j.3);
        let at = |n: usize| find(n).map_or(Vec3::ZERO, |j| j.2);
        let children = |n: usize| joints.iter().filter(move |j| j.3 == Some(n)).map(|j| j.0);
        // From a joint to the top, itself first.
        let up = |n: usize| std::iter::successors(Some(n), |n| parent(*n)).collect::<Vec<_>>();
        let Some(root) = m.root_joint() else { return Shape::default() };
        let size = joints.iter().map(|j| j.2).fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
        let (middle, wide) = (at(root).x, 0.02 * (size.1 - size.0).max_element());
        let aside = |n: usize| (at(n).x - middle).abs() > wide;
        let below = |n: usize| -> Vec<usize> {
            let mut out = vec![n];
            let mut k = 0;
            while k < out.len() {
                out.extend(children(out[k]));
                k += 1;
            }
            out
        };
        // The longest way down from a joint (without it).
        let down = |n: usize| -> Vec<usize> {
            let Some(far) = below(n).into_iter().rev().max_by_key(|j| up(*j).len()) else { return Vec::new() };
            let mut way: Vec<usize> = up(far).into_iter().take_while(|j| *j != n).collect();
            way.reverse();
            way
        };
        let mut chains: Vec<Chain> = Vec::new();
        for l in limbs(m) {
            if let Some(c) = chains.iter_mut().find(|c| c.upper == l.upper) {
                c.hock = true;
                continue;
            }
            let above: Vec<usize> = up(l.upper).into_iter().skip(1).take_while(|j| aside(*j) && *j != root).collect();
            let ends = std::iter::once(l.knuckle).chain(if l.level { down(l.knuckle) } else { Vec::new() }).collect();
            chains.push(Chain { rank: 0, left: at(l.upper).x > middle, above, upper: l.upper, lower: l.lower, ends, stands: l.level, hock: false });
        }
        // (Where a limb hangs: the joint of the middle it goes out from.)
        let hangs = |c: &Chain| parent(*c.above.last().unwrap_or(&c.upper));
        let deep = |c: &Chain| hangs(c).map_or(0, |h| up(h).len());
        for left in [true, false] {
            let mut side: Vec<usize> = (0..chains.len()).filter(|&k| chains[k].left == left).collect();
            side.sort_by(|a, b| (!chains[*a].stands).cmp(&!chains[*b].stands).then(deep(&chains[*a]).cmp(&deep(&chains[*b]))).then(at(chains[*a].upper).z.total_cmp(&at(chains[*b].upper).z)));
            let legs = side.iter().filter(|k| chains[**k].stands).count();
            for (n, k) in side.into_iter().enumerate() {
                chains[k].rank = if chains[k].stands { n } else { n - legs + legs.max(1) };
            }
        }
        chains.sort_by_key(|c| (c.rank, !c.left));
        // Where both limbs of a rank hang.
        let meet = |rank: usize| {
            let mut of = chains.iter().filter(|c| c.rank == rank).filter_map(&hangs);
            let (a, b) = (of.next()?, of.next()?);
            let b = up(b);
            up(a).into_iter().find(|j| b.contains(j))
        };
        let hips = meet(0).unwrap_or(root);
        let chest = (1..4).find_map(meet).filter(|c| up(*c).contains(&hips));
        let limb_bones: Vec<usize> = chains.iter().flat_map(|c| below(*c.above.last().unwrap_or(&c.upper))).collect();
        // The head: up and to the front from the chest, along the middle.
        let start = chest.unwrap_or(hips);
        let says = |j: usize, word: &str| plain(&m.nodes[j].name).0.contains(word);
        let top = below(start).into_iter().filter(|j| *j != start && !limb_bones.contains(j) && !aside(*j)).max_by(|a, b| (at(*a).y + at(*a).z).total_cmp(&(at(*b).y + at(*b).z)));
        let mut way: Vec<usize> = top.map_or(Vec::new(), |t| up(t).into_iter().take_while(|j| *j != start).collect());
        way.reverse();
        let leaf = |j: usize| children(j).next().is_none();
        let head = way.iter().position(|j| says(*j, "head")).or_else(|| way.iter().rposition(|j| children(*j).count() > 1)).or_else(|| way.iter().rposition(|j| !(leaf(*j) && (says(*j, "end") || says(*j, "nub"))))).filter(|k| at(way[*k]).y + at(way[*k]).z > at(start).y + at(start).z);
        let mut neck = head.map_or(Vec::new(), |k| way[..k].to_vec());
        let head = head.map(|k| way[k]);
        let mut spine: Vec<usize> = chest.map_or(Vec::new(), |c| up(c).into_iter().take_while(|j| *j != hips).collect());
        spine.reverse();
        // (No arms: all of it is the back.)
        if chest.is_none() {
            spine = std::mem::take(&mut neck);
        }
        let body: Vec<usize> = spine.iter().chain(&neck).chain(&head).copied().collect();
        let tail = children(hips)
            .filter(|j| !aside(*j) && !limb_bones.contains(j) && !below(*j).iter().any(|b| body.contains(b)))
            .map(|j| std::iter::once(j).chain(down(j)).collect::<Vec<_>>())
            .filter(|t| t.last().is_some_and(|e| at(*e).z < at(hips).z - 2.0 * wide))
            .max_by_key(Vec::len)
            .unwrap_or_default();
        Shape { hips: Some(hips), spine, neck, head, tail, limbs: chains }
    }

    fn role(&self, j: usize) -> Option<Role> {
        if self.hips == Some(j) {
            return Some(Role::Hips);
        }
        if self.head == Some(j) {
            return Some(Role::Head);
        }
        if self.spine.contains(&j) || self.neck.contains(&j) {
            return Some(Role::Back);
        }
        if self.tail.contains(&j) {
            return Some(Role::Tail);
        }
        self.limbs.iter().find_map(|c| {
            let part = match j {
                _ if c.upper == j => Part::Upper,
                _ if c.lower == j => Part::Lower,
                _ if c.above.contains(&j) => Part::Above,
                _ if c.ends.contains(&j) => Part::End,
                _ => return None,
            };
            Some(Role::Limb(c.rank, c.left, part))
        })
    }

    /// Whether the shapes have nothing against `j` being `other`'s `k`: a bone whose place in the body isn't known may be any.
    fn fits(&self, j: usize, other: &Shape, k: usize) -> bool {
        match (self.role(j), other.role(k)) {
            (Some(a), Some(b)) => a == b,
            _ => true,
        }
    }

    /// Whether `j` belongs to a limb that doesn't stand on the ground: an arm, a wing (its collar bone doesn't count).
    fn on_arm(&self, j: usize) -> bool {
        self.limbs.iter().any(|c| !c.stands && (c.upper == j || c.lower == j || c.ends.contains(&j)))
    }

    /// The bones that are the same by their place in the two bodies: this one's, `other`'s, and whether several may share that one (a back
    /// of more bones than the other's).
    fn partners(&self, other: &Shape) -> Vec<(usize, usize, bool)> {
        let mut out: Vec<(usize, usize, bool)> = Vec::new();
        out.extend(self.hips.zip(other.hips).map(|(a, b)| (a, b, false)));
        out.extend(self.head.zip(other.head).map(|(a, b)| (a, b, false)));
        // Rows of another length: the last goes with the last, the others in proportion.
        for (a, b) in [(&self.spine, &other.spine), (&self.neck, &other.neck), (&self.tail, &other.tail)] {
            if !b.is_empty() {
                out.extend(a.iter().enumerate().map(|(i, j)| (*j, b[((i + 1) * b.len()).div_ceil(a.len()) - 1], true)));
            }
        }
        for c in &self.limbs {
            let Some(o) = other.limbs.iter().find(|o| (o.rank, o.left) == (c.rank, c.left)) else { continue };
            out.extend([(c.upper, o.upper, false), (c.lower, o.lower, false)]);
            out.extend(c.above.iter().zip(&o.above).map(|(a, b)| (*a, *b, false)));
            // (A hock on one of them only has no partner; the paws go together.)
            let (a, b) = if c.hock == o.hock { (&c.ends[..], &o.ends[..]) } else { (c.paw(), o.paw()) };
            out.extend(a.iter().zip(b).map(|(a, b)| (*a, *b, false)));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(file: &str) -> Model {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/starter_library/models").join(file);
        Model::load(&std::fs::read(path).unwrap()).unwrap()
    }

    /// `m` with every bone's name taken away: `b0`, `b1`…
    fn nameless(m: &Model) -> Model {
        let mut m = m.clone();
        for (k, j) in m.joints.clone().into_iter().enumerate() {
            m.nodes[j].name = format!("b{k}");
        }
        m
    }

    fn say(map: &BoneMap) -> String {
        map.0.iter().map(|(b, p)| format!("{b}={}/{}", p.from.as_deref().unwrap_or("-"), p.how.said())).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn names_alike_are_one() {
        let all = ["mixamorig:LeftUpLeg", "LeftUpLeg", "up_leg.L", "l_upleg", "leftupleg", "upLeg_l", "Up Leg Left"];
        assert!(all.iter().all(|n| plain(n) == ("upleg".into(), Side::Left)), "{:?}", all.map(plain));
        assert_eq!((plain("Spine01"), plain("spine_1"), plain("Head")), (("spine1".into(), Side::None), ("spine1".into(), Side::None), ("head".into(), Side::None)));
        assert_eq!((plain("frontLeg.R_03"), plain("RightHand")), (("frontleg3".into(), Side::Right), ("hand".into(), Side::Right)));
        assert_ne!(plain("LeftArm"), plain("LeftForeArm"));
    }

    /// The kit's figure onto itself without a name: every bone that matters is found by the shape, left and right too.
    #[test]
    fn a_figure_without_names_is_known_by_its_shape() {
        let kit = load("human_m.glb");
        let map = BoneMap::guess(&nameless(&kit), &kit);
        let of: BTreeMap<&str, &str> = map.0.iter().map(|(b, p)| (b.as_str(), p.from.as_deref().unwrap())).collect();
        for want in ["Hips", "Spine02", "Spine01", "Spine", "neck", "Head"].into_iter().chain(["LeftShoulder", "LeftArm", "LeftForeArm", "LeftHand", "LeftUpLeg", "LeftLeg", "LeftFoot", "LeftToeBase"]) {
            for want in [want.to_string(), want.replace("Left", "Right")] {
                let k = kit.joints.iter().position(|&j| kit.nodes[j].name == want).unwrap();
                assert_eq!(of.get(format!("b{k}").as_str()), Some(&want.as_str()), "{}", say(&map));
            }
        }
        assert!(map.0.values().all(|p| p.how == How::Shape));
        // With another program's names: by the names, and no bone on two.
        let mut mixamo = kit.clone();
        for j in mixamo.joints.clone() {
            mixamo.nodes[j].name = format!("mixamorig:{}", kit.nodes[j].name);
        }
        let map = BoneMap::guess(&mixamo, &kit);
        assert!(map.paired() == kit.joints.len() && map.0.iter().all(|(b, p)| p.how == How::Alike && b.strip_prefix("mixamorig:") == p.from.as_deref()), "{}", say(&map));
        assert!(BoneMap::guess(&kit, &kit).0.values().all(|p| p.how == How::Name));
    }

    /// The wolf's bones on the cat (names alike), on the cow (whose forelegs' names lie) and on the four-legged rig (no name in common
    /// but few): legs on legs, fore on fore, left on left.
    #[test]
    fn four_legged_skeletons_find_each_other() {
        let wolf = load("wolf.glb");
        let check = |to: &Model, want: &[(&str, &str)]| {
            let map = BoneMap::guess(to, &wolf);
            for (b, f) in want {
                assert_eq!(map.of(b), Some(*f), "{b}\n{}", say(&map));
            }
            let side = |m: &Model, bone: &str| m.joints_at_rest().iter().find(|j| j.1 == bone).map(|j| j.2.x).unwrap();
            for (b, p) in &map.0 {
                let (a, b) = (side(to, b), side(&wolf, p.from.as_deref().unwrap()));
                assert!(a * b >= 0.0 || a.abs().min(b.abs()) < 0.03, "{}", say(&map));
            }
        };
        check(&load("cat.glb"), &[("hips", "hips"), ("head", "head"), ("frontUpr.L", "frontUpr.L"), ("frontFoot.R", "frontFoot.R"), ("rearFoot.L", "rearFoot.L")]);
        check(&load("rig_quadruped.glb"), &[("Hips", "hips"), ("Head", "head"), ("Spine", "chest"), ("FrontLeg_L", "frontUpr.L"), ("FrontShin_L", "frontLwr.L"), ("FrontPaw_L", "frontFoot.L"), ("BackLeg_R", "rearUpr.R"), ("BackPaw_R", "rearFoot.R")]);
        check(&load("cow.glb"), &[("hips", "hips"), ("head", "head"), ("frontLwr.L", "frontLwr.L")]);
    }

    /// A person and an animal: legs on hind legs, arms on forelegs.
    #[test]
    fn a_person_finds_an_animals_limbs() {
        let map = BoneMap::guess(&load("human_m.glb"), &load("wolf.glb"));
        for (b, f) in [("Hips", "hips"), ("Head", "head"), ("LeftArm", "frontUpr.L"), ("RightUpLeg", "rearUpr.R"), ("RightFoot", "rearFoot.R")] {
            assert_eq!(map.of(b), Some(f), "{b}\n{}", say(&map));
        }
    }
}
