//! What is walked on above the ground in play ([`crate::decks`]): the map's decks with its placed
//! props', how high what stands somewhere is drawn, the marks on the ground lifted onto a deck,
//! the step sound on one and the status field `deck=`.

use super::*;

impl Game {
    /// The map's decks with those of its placed props (every frame, with the occupancy: a placed
    /// deck can be switched on or moved). Nothing to do in a project without props walked on.
    pub(super) fn refresh_decks(&mut self) {
        if !self.loaded.deck_defs {
            return;
        }
        let db = &self.project.db;
        let mut decks = self.loaded.scenery_decks.clone();
        for e in self.loaded.entities.iter().filter(|e| e.active && e.kind == EntityKind::Prop) {
            if let Some(p) = db.prop(&e.def).filter(|p| p.walk_on.is_some()) {
                decks.push(crate::decks::Deck::of(p, e.body.pos, e.body.facing, false));
            }
        }
        self.loaded.decks = decks;
        self.refresh_bridged();
    }

    /// The tiles the decks carry over a chasm ([`Loaded::bridged`], [`crate::decks::bridged`]); made
    /// again only when it changed (a placed deck switched on or moved).
    fn refresh_bridged(&mut self) {
        let l = &self.loaded;
        let mut tiles: Vec<crate::grid::TilePos> = Vec::new();
        for d in l.decks.iter() {
            for t in crate::decks::bridged(d, &l.map, &l.materials, &l.walls) {
                if !tiles.contains(&t) {
                    tiles.push(t);
                }
            }
        }
        if tiles.len() != l.bridged.len() || tiles.iter().any(|t| !l.bridged.contains(t)) {
            self.loaded.bridged = std::rc::Rc::new(tiles.into_iter().collect());
        }
    }

    /// How high the walked-on top is over ground point `p` (world pixels; 0 off every deck).
    pub(super) fn deck_height(&self, p: Vec2) -> f32 {
        self.loaded.decks.height_at(p)
    }

    /// Where a mark drawn on the ground at `p` goes so that it lies on the deck there (a step on
    /// the ground: `p + deck_shift(p)`); nothing off decks.
    pub(super) fn deck_shift(&self, p: Vec2) -> Vec2 {
        if self.loaded.decks.is_empty() {
            return Vec2::ZERO;
        }
        crate::decks::lift(self.deck_height(p))
    }

    /// Rectangle `r` on the ground (a tile, a ring round a fighter's space) moved onto the deck
    /// under its middle.
    pub(super) fn on_deck(&self, r: Rect) -> Rect {
        let d = self.deck_shift(r.center());
        Rect::new(r.x + d.x, r.y + d.y, r.w, r.h)
    }

    /// How much higher on the screen (pixels) what stands at ground point `p` is drawn: the deck's
    /// height there seen from the view.
    pub(super) fn deck_px(&self, p: Vec2) -> f32 {
        if self.loaded.decks.is_empty() {
            return 0.0;
        }
        self.deck_height(p) * render::iso::HEIGHT * self.view().upright_scale()
    }

    /// The screen position `lift` world pixels above `feet` (an overlay over a head), on a deck
    /// over its top ([`render::iso::View::above`]).
    pub(super) fn above(&self, feet: Vec2, lift: f32) -> Vec2 {
        self.view().above(feet, lift + self.head_base(feet))
    }

    /// How high over the ground point `feet` a mark over the head of whoever stands there starts,
    /// as [`render::iso::View::above`] counts it (upright pixels: a height in the world seen from the
    /// view, [`render::iso::HEIGHT`]): a deck's height; at the bottom of a chasm below the ground, as
    /// far down as the figure is drawn (a health bar, a bubble, a damage number). The figure itself
    /// ([`Self::drawn_lift`]), what it holds and its hands ([`Self::upright`], `body_points`) count the
    /// same height, so the marks keep their place over the head on a deck and down in a chasm.
    pub(super) fn head_base(&self, feet: Vec2) -> f32 {
        (self.deck_height(feet) - self.sunk_at(feet)) * render::iso::HEIGHT
    }

    /// How deep the creature whose feet are exactly at `feet` lies at the bottom of a chasm (0 for
    /// none: anything else standing there).
    pub(super) fn sunk_at(&self, feet: Vec2) -> f32 {
        if self.loaded.chasms.is_empty() {
            return 0.0;
        }
        if self.world.in_chasm.is_some() && self.player().pos == feet {
            return self.chasm_sink(super::turns::Who::Player);
        }
        self.loaded.entities.iter().find(|e| e.in_chasm.is_some() && e.active && e.body.pos == feet).map_or(0.0, |e| self.chasm_sink(super::turns::Who::Npc(e.uid)))
    }

    /// How high what is drawn as `drawn` standing at `anchor` stands on a deck (world pixels): a
    /// figure, an item, a prop (by its footprint's middle: a railing along the deck's edge); not a
    /// deck itself, nor what flies or a room's sector.
    pub(super) fn drawn_lift(&self, drawn: Drawn, anchor: Vec2) -> f32 {
        // (Levitate: a figure hanging in the air is drawn up there.)
        // (At the bottom of a chasm: down at its floor, `chasms.rs`.)
        let hanging = |who: super::turns::Who| if self.aloft(who) { self.ts() * 1.5 } else { 0.0 } - self.chasm_sink(who);
        if self.loaded.decks.is_empty() {
            return match drawn {
                Drawn::Player => hanging(super::turns::Who::Player),
                Drawn::Entity(i) if self.loaded.entities[i].kind == EntityKind::Character => self.entity_lift(&self.loaded.entities[i]),
                _ => 0.0,
            };
        }
        let db = &self.project.db;
        match drawn {
            Drawn::Player => self.deck_height(anchor) + hanging(super::turns::Who::Player),
            Drawn::Entity(i) => self.entity_lift(&self.loaded.entities[i]),
            Drawn::Decor(i) => {
                let d = &self.loaded.map.decor[i];
                match self.loaded.map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)) {
                    Some(p) if p.walk_on.is_some() => 0.0,
                    Some(p) => self.deck_height(crate::decks::prop_middle(p, anchor, d.facing(), d.flip)),
                    None => self.deck_height(anchor),
                }
            }
            Drawn::Projectile(_) | Drawn::Fly(_) | Drawn::Sector(..) => 0.0,
        }
    }

    /// How high placed thing `e` stands on a deck ([`Self::drawn_lift`]).
    pub(super) fn entity_lift(&self, e: &RtEntity) -> f32 {
        let hanging = if e.kind == EntityKind::Character && crate::srd::conditions::buffs(&e.effects).any(|b| matches!(b, crate::srd::conditions::Buff::Levitated { .. })) { self.ts() * 1.5 } else { 0.0 };
        let who = super::turns::Who::Npc(e.uid);
        // (At the bottom of a chasm; a body over one (a corpse, one dying) lies down there too. Anyone
        // else stands at the rim's height: one who never fell, as a bystander standing at the edge.)
        let sunk = if e.in_chasm.is_some() {
            self.chasm_sink(who)
        } else if e.kind == EntityKind::Character && (e.corpse.is_some() || e.fall.is_some()) && !self.loaded.chasms.is_empty() {
            self.chasm_under(e.body.pos).map_or(0.0, |c| c.depth)
        } else {
            0.0
        };
        let hanging = hanging - sunk;
        if self.loaded.decks.is_empty() {
            return hanging;
        }
        match (e.kind == EntityKind::Prop).then(|| self.project.db.prop(&e.def)).flatten() {
            Some(p) if p.walk_on.is_some() => 0.0,
            Some(p) => self.deck_height(crate::decks::prop_middle(p, e.body.pos, e.body.facing, false)),
            None => self.deck_height(e.body.pos) + hanging,
        }
    }

    /// The footstep sound of the deck under `pos`, when it has one of its own.
    pub(super) fn deck_step(&self, pos: Vec2) -> Option<String> {
        let (d, _) = self.loaded.decks.at(pos)?;
        (!d.top.step.is_empty()).then(|| d.top.step.clone())
    }

    /// `deck=H` (the height of the deck under the hero's feet, world pixels, one decimal) or `-`
    /// off decks; `/N` the decks of the map when there are any.
    pub(super) fn deck_status(&self) -> String {
        let n = self.loaded.decks.len();
        match self.loaded.decks.at(self.player().pos) {
            Some((_, h)) => format!("{h:.1}/{n}"),
            None if n > 0 => format!("-/{n}"),
            None => "-".to_string(),
        }
    }
}
