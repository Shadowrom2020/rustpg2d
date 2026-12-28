//! The party's formations (0.44, design points 10 and 12): the walking order outside fights. A formation is a list of
//! slots on a small grid, one per party member in the party's order (the leader first, then the hero unless it leads,
//! then the members in the order they joined); slot 0 is the leader's, in front. Four are predefined (two columns, a
//! wedge, a single file, a diamond: each drawn for every party size from 1 to [`MOST`]) and the player has two own ones
//! ([`PartyFormation::own`], saved). `runtime/formation.rs` turns the chosen one with the way the leader walks and has
//! the party follow it; a fight starts where everyone stands.

use serde::{Deserialize, Serialize};

/// A slot: `[column, row]`: the column across the way the leader walks (+ = to its right), the row back from the front
/// (+ = further behind).
pub type Slot = [i32; 2];

/// The most characters a formation places (the largest party).
pub const MOST: usize = 8;
/// The grid a formation's slots are on: columns from `-COLS` to `COLS`, rows from 0 to `ROWS - 1`.
pub const COLS: i32 = 3;
pub const ROWS: i32 = 8;

/// The formations by their ids (`set_formation`), in the order the key steps through them.
pub const IDS: [&str; 6] = ["columns", "wedge", "file", "diamond", "own1", "own2"];

/// The name players read (English: `tr_ui` translates it).
pub fn label(id: &str) -> &'static str {
    match id {
        "wedge" => "Wedge",
        "file" => "Single file",
        "diamond" => "Diamond",
        "own1" => "Own formation 1",
        "own2" => "Own formation 2",
        _ => "Two columns",
    }
}

/// A predefined formation's slots for a party of `n` (1 to [`MOST`]); `None` for an id that is no predefined one.
pub fn predefined(id: &str, n: usize) -> Option<Vec<Slot>> {
    let n = n.clamp(1, MOST);
    let slots: Vec<Slot> = match id {
        // Two side by side, row after row (the leader on the left of the first row).
        "columns" => (0..n as i32).map(|k| [k % 2, k / 2]).collect(),
        // A V with the leader at its tip; an even party puts the last one right behind the tip, between the wings.
        "wedge" => {
            const V: [Slot; 7] = [[0, 0], [-1, 1], [1, 1], [-2, 2], [2, 2], [-3, 3], [3, 3]];
            let mut v = V[..n - (1 - n % 2)].to_vec();
            if n.is_multiple_of(2) {
                v.push([0, 1]);
            }
            v
        }
        "file" => (0..n as i32).map(|k| [0, k]).collect(),
        // A diamond with the leader at its front tip, as round as the party's size allows.
        "diamond" => match n {
            1 => vec![[0, 0]],
            2 => vec![[0, 0], [0, 1]],
            3 => vec![[0, 0], [-1, 1], [1, 1]],
            4 => vec![[0, 0], [-1, 1], [1, 1], [0, 2]],
            5 => vec![[0, 0], [-1, 1], [1, 1], [0, 2], [0, 1]],
            6 => vec![[0, 0], [-1, 1], [1, 1], [-1, 2], [1, 2], [0, 3]],
            7 => vec![[0, 0], [-1, 1], [1, 1], [-1, 2], [1, 2], [0, 3], [0, 2]],
            _ => vec![[0, 0], [-1, 1], [1, 1], [-2, 2], [2, 2], [-1, 3], [1, 3], [0, 4]],
        },
        _ => return None,
    };
    Some(slots)
}

/// Whether `slots` can be an own formation for a party of up to `members` (the game's party size): one slot per member
/// (at least `members`, at most [`MOST`]), each on the grid, no two on one tile, nobody in front of the leader's (the
/// first). Err says why not.
pub fn validate(slots: &[Slot], members: usize) -> Result<(), String> {
    let least = members.clamp(1, MOST);
    if slots.len() < least || slots.len() > MOST {
        return Err(format!("{} slots: one per party member is {least} to {MOST}", slots.len()));
    }
    for (k, s) in slots.iter().enumerate() {
        if s[0].abs() > COLS || !(0..ROWS).contains(&s[1]) {
            return Err(format!("slot {k} [{}, {}] is off the grid (columns -{COLS} to {COLS}, rows 0 to {})", s[0], s[1], ROWS - 1));
        }
        if slots[..k].contains(s) {
            return Err(format!("slot {k} [{}, {}] is taken twice", s[0], s[1]));
        }
        if s[1] < slots[0][1] {
            return Err(format!("slot {k} [{}, {}] is in front of the leader's", s[0], s[1]));
        }
    }
    Ok(())
}

/// An own formation's slots for a party of `n`: the stored ones, with a free tile in or behind the leader's row added for
/// each member beyond them (none stored: two columns). The stored slots past `n` are kept.
pub fn filled(own: &[Slot], n: usize) -> Vec<Slot> {
    let mut slots = if own.is_empty() { predefined("columns", n).unwrap_or_default() } else { own.to_vec() };
    while slots.len() < n.min(MOST) {
        let Some(t) = free_behind(&slots, slots[0][1]) else { break };
        slots.push(t);
    }
    slots
}

/// The first tile no slot takes, at or behind row `front` (the middle column first, then out to the sides).
fn free_behind(slots: &[Slot], front: i32) -> Option<Slot> {
    (front.max(0)..ROWS).flat_map(|r| (0..=COLS).flat_map(move |c| if c == 0 { vec![[0, r]] } else { vec![[-c, r], [c, r]] })).find(|t| !slots.contains(t))
}

/// Why a move in the formation window is refused (English: `tr_ui` translates it).
pub const IN_FRONT: &str = "Nobody may stand in front of the leader.";

/// The formation window's move (0.44): of an own formation's `slots` (at least `n`, see [`filled`]), the `k`-th of the
/// `n` shown goes to tile `to`: onto a free tile it moves, onto a taken one the two swap (also with a stored slot past
/// `n`, which isn't shown). Refused when one of the shown would then stand in front of the leader's (slot 0); a stored
/// slot past `n` that would is put on a free tile behind the leader's row instead. `Ok` with the new slots (the same ones
/// when nothing changes).
pub fn moved(slots: &[Slot], n: usize, k: usize, to: Slot) -> Result<Vec<Slot>, &'static str> {
    let mut out = slots.to_vec();
    if k >= out.len() || k >= n || to[0].abs() > COLS || !(0..ROWS).contains(&to[1]) {
        return Ok(out);
    }
    match out.iter().position(|s| *s == to) {
        Some(m) if m == k => return Ok(out),
        Some(m) => out.swap(k, m),
        None => out[k] = to,
    }
    let front = out[0][1];
    if out.iter().take(n).any(|s| s[1] < front) {
        return Err(IN_FRONT);
    }
    for m in n..out.len() {
        if out[m][1] < front {
            let rest: Vec<Slot> = out.iter().enumerate().filter(|(j, _)| *j != m).map(|(_, s)| *s).collect();
            if let Some(t) = free_behind(&rest, front) {
                out[m] = t;
            }
        }
    }
    validate(&out, 1).map_err(|_| IN_FRONT)?;
    Ok(out)
}

fn default_chosen() -> String {
    "columns".into()
}

fn default_own() -> [Vec<Slot>; 2] {
    [own_default(0), own_default(1)]
}

/// Own formation `j`'s (0 or 1) first slots, which *Reset* in the formation window puts back: two columns, the wedge.
pub fn own_default(j: usize) -> Vec<Slot> {
    predefined(if j == 0 { "columns" } else { "wedge" }, MOST).unwrap_or_default()
}

/// The party's formations as the save keeps them (`WorldState.party.formation`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PartyFormation {
    /// The one the party walks in: one of [`IDS`].
    #[serde(default = "default_chosen")]
    pub chosen: String,
    /// The player's two own formations (`own1`, `own2`): at first copies of two columns and of the wedge for a party of
    /// eight.
    #[serde(default = "default_own")]
    pub own: [Vec<Slot>; 2],
}

impl Default for PartyFormation {
    fn default() -> Self {
        PartyFormation { chosen: default_chosen(), own: default_own() }
    }
}

impl PartyFormation {
    /// Nothing chosen nor edited (not written into the save).
    pub fn is_default(&self) -> bool {
        *self == PartyFormation::default()
    }

    /// The chosen formation's id (an unknown one in a save reads as two columns).
    pub fn id(&self) -> &str {
        IDS.iter().find(|i| **i == self.chosen).copied().unwrap_or("columns")
    }

    /// The chosen formation's places for `n` characters, each relative to the leader's slot (the first is `[0, 0]`).
    /// More characters than its slots (summoned creatures beside a full party): one behind the other after the last
    /// row.
    pub fn places(&self, n: usize) -> Vec<Slot> {
        let id = self.id();
        let slots = match id {
            "own1" | "own2" => {
                let own = &self.own[if id == "own1" { 0 } else { 1 }];
                if own.is_empty() { predefined("columns", n).unwrap_or_default() } else { own.iter().take(n).copied().collect() }
            }
            _ => predefined(id, n).unwrap_or_default(),
        };
        let lead = slots.first().copied().unwrap_or([0, 0]);
        let mut out: Vec<Slot> = slots.iter().map(|s| [s[0] - lead[0], s[1] - lead[1]]).collect();
        let back = out.iter().map(|s| s[1]).max().unwrap_or(0);
        for k in out.len()..n {
            out.push([0, back + 1 + (k as i32 - slots.len().max(1) as i32).max(0)]);
        }
        out
    }
}

/// A place `[column, row]` (relative to the leader's) as a step on the map's tiles, with the leader walking `heading`
/// (one of the eight ways: each part -1, 0 or 1). Diagonally the slots stand a diagonal step apart: no two places meet.
pub fn turned(place: Slot, heading: (i32, i32)) -> (i32, i32) {
    let (fx, fy) = heading;
    // (To the right of the way it walks, y growing down the map.)
    let (rx, ry) = (-fy, fx);
    (place[0] * rx - place[1] * fx, place[0] * ry - place[1] * fy)
}

/// The nearest of the eight ways to direction `d` (tile space); `None` for no direction.
pub fn heading_of(dx: f32, dy: f32) -> Option<(i32, i32)> {
    if dx == 0.0 && dy == 0.0 {
        return None;
    }
    let a = dy.atan2(dx);
    let k = (a / std::f32::consts::FRAC_PI_4).round() as i32;
    Some(match k.rem_euclid(8) {
        0 => (1, 0),
        1 => (1, 1),
        2 => (0, 1),
        3 => (-1, 1),
        4 => (-1, 0),
        5 => (-1, -1),
        6 => (0, -1),
        _ => (1, -1),
    })
}

/// A heading as status shows it: E is along the map's x, S along its y.
pub fn heading_name(h: (i32, i32)) -> &'static str {
    match h {
        (1, 0) => "E",
        (1, 1) => "SE",
        (0, 1) => "S",
        (-1, 1) => "SW",
        (-1, 0) => "W",
        (-1, -1) => "NW",
        (0, -1) => "N",
        _ => "NE",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_predefined_formation_fits_every_party() {
        for id in &IDS[..4] {
            for n in 1..=MOST {
                let slots = predefined(id, n).unwrap();
                assert_eq!(slots.len(), n, "{id} for {n}");
                assert_eq!(slots[0], [0, 0], "{id}: the leader in front");
                assert!(validate(&slots, n).is_ok(), "{id} for {n}: {:?}", validate(&slots, n));
            }
        }
        assert!(PartyFormation::default().own.iter().all(|o| validate(o, MOST).is_ok()));
    }

    #[test]
    fn turning_keeps_places_apart() {
        for h in [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)] {
            let places = predefined("diamond", 8).unwrap();
            let tiles: Vec<(i32, i32)> = places.iter().map(|p| turned(*p, h)).collect();
            for (k, t) in tiles.iter().enumerate() {
                assert!(!tiles[..k].contains(t), "{h:?}: {tiles:?}");
            }
            assert_eq!(heading_of(h.0 as f32, h.1 as f32), Some(h));
        }
        // East: the second column to the south, the rows to the west.
        assert_eq!(turned([1, 0], (1, 0)), (0, 1));
        assert_eq!(turned([0, 2], (1, 0)), (-2, 0));
        // South: the right hand is west.
        assert_eq!(turned([1, 1], (0, 1)), (-1, -1));
    }

    #[test]
    fn own_formations_are_checked() {
        assert!(validate(&[[0, 0], [0, 1], [0, 1], [1, 1]], 4).is_err(), "two on one tile");
        assert!(validate(&[[0, 0], [0, 1]], 4).is_err(), "too few");
        assert!(validate(&[[0, 0], [0, 1], [5, 1], [1, 1]], 4).is_err(), "off the grid");
        assert!(validate(&[[0, 1], [0, 0], [1, 1], [-1, 1]], 4).is_err(), "in front of the leader");
        assert!(validate(&[[1, 0], [0, 1], [2, 1], [1, 2]], 4).is_ok());
        let f = PartyFormation { chosen: "own1".into(), own: [vec![[1, 0], [0, 1], [2, 1], [1, 2]], vec![]] };
        assert_eq!(f.places(5), vec![[0, 0], [-1, 1], [1, 1], [0, 2], [0, 3]]);
    }

    #[test]
    fn the_windows_moves_keep_the_rules() {
        // Two columns for eight, four shown: [0,0] [1,0] [0,1] [1,1] | [0,2] [1,2] [0,3] [1,3].
        let own = own_default(0);
        // To a free tile: the slot moves.
        assert_eq!(moved(&own, 4, 3, [-2, 4]).unwrap()[3], [-2, 4]);
        // Onto another's tile: the two swap.
        let s = moved(&own, 4, 1, [0, 1]).unwrap();
        assert_eq!((s[1], s[2]), ([0, 1], [1, 0]));
        // Onto a stored slot that isn't shown: the two swap as well.
        let s = moved(&own, 4, 2, [1, 3]).unwrap();
        assert_eq!((s[2], s[7]), ([1, 3], [0, 1]));
        // In front of the leader: refused; the leader behind one of the shown: refused.
        let back = [[0, 1], [1, 1], [0, 2], [1, 2]];
        assert_eq!(moved(&back, 4, 1, [3, 0]), Err(IN_FRONT));
        assert_eq!(moved(&own, 4, 0, [-1, 2]), Err(IN_FRONT));
        // The leader and the one beside it two rows back: the hidden ones in front of them move behind.
        let s = moved(&moved(&own, 2, 1, [1, 2]).unwrap(), 2, 0, [0, 2]).unwrap();
        assert_eq!((s[0], s[1]), ([0, 2], [1, 2]));
        assert!(validate(&s, MOST).is_ok() && s.len() == MOST, "{s:?}");
        // The same tile, off the grid: nothing changes.
        assert_eq!(moved(&own, 4, 2, [0, 1]).unwrap(), own);
        assert_eq!(moved(&own, 4, 2, [9, 1]).unwrap(), own);
        // Filled for a larger party than stored.
        assert_eq!(filled(&[[0, 0], [1, 0]], 4), vec![[0, 0], [1, 0], [-1, 0], [-2, 0]]);
        assert_eq!(filled(&[], 2), vec![[0, 0], [1, 0]]);
    }
}
