//! A fight from a script: the autoplay's `turn …` ([`Game::turn_command`]), its `status` fields, and fighters by the names those give them.

use super::*;

impl Game {
    // -------------------------------------------------------------------------- status

    /// `combat=off`, or `round:R:who:moved/speed:A|B[order …]{name:hp/max …}`: the round, whose
    /// turn, its movement and what of the action (A) and bonus action (B) is left.
    pub(in crate::runtime) fn combat_status(&self) -> String {
        let Some(c) = &self.fight else { return "off".into() };
        let f = c.current();
        let order: Vec<String> = c
            .order
            .iter()
            .map(|f| {
                let (hp, max) = self.who_hp(f.who);
                let mark = if f.out { "x" } else if f.down { "!" } else { "" };
                let side = if f.side == Side::Party { "+" } else { "-" };
                // (~ surprised, ^attack / ^SPELL readied, >NAME grappling, <NAME inside.)
                let mut more = String::new();
                if f.surprised && c.round == 1 {
                    more.push('~');
                }
                if f.readied {
                    more.push_str("^attack");
                }
                if let Some((s, ..)) = &f.readied_spell {
                    more.push_str(&format!("^{s}"));
                }
                if let Some(g) = f.grappling {
                    more.push_str(&format!(">{}", self.who_key(g)));
                }
                // (Inside a creature: `<NAME`.)
                if let Some(b) = self.swallower(f.who) {
                    more.push_str(&format!("<{}", self.who_key(b)));
                }
                let n = self.space_n(f.who);
                if n > 1 {
                    more.push_str(&format!("[{n}x{n}]"));
                }
                if self.squeezed(f.who) {
                    more.push_str("#squeezed");
                }
                // (Time Stop: the turns in a row it has left, `*stop2`.)
                if let Some((_, n)) = c.stopped.filter(|s| s.0 == f.who) {
                    more.push_str(&format!("*stop{n}"));
                }
                // (A casting monster's slots left: `$1:2,2:1`.)
                if let Some(left) = self.monster_slots_left(f.who) {
                    more.push_str(&format!("${left}"));
                }
                format!("{side}{}{mark}{more}:{hp}/{max}", self.who_key(f.who))
            })
            .collect();
        let aim = match &c.aim {
            Aim::Move => String::new(),
            Aim::Attack => ":aim=attack".into(),
            Aim::OffHand => ":aim=offhand".into(),
            Aim::Help => ":aim=help".into(),
            Aim::Grapple => ":aim=grapple".into(),
            Aim::Shove => ":aim=shove".into(),
            Aim::Cast(s, slot) => format!(":aim=cast:{s}@{slot}"),
            Aim::Feature(s) => format!(":aim=class:{s}"),
        } + c.menu.as_ref().map_or(String::new(), |m| format!(":menu={}:{}/{}", m.kind.id(), m.sel, m.rows.len())).as_str();
        format!(
            "{}:{}:{}/{}:{}{}{}{aim}@{},{}[{}]",
            c.round,
            self.who_key(f.who),
            c.turn.moved,
            c.turn.speed,
            if c.turn.action { "-" } else { "A" },
            if c.turn.bonus { "-" } else { "B" },
            if f.ai { ":ai" } else { "" },
            c.cursor.0,
            c.cursor.1,
            order.join(" ")
        )
    }

    /// `death_saves=` the downed party members, in a fight or outside one: `name:successes/failures[:stable]`.
    pub(in crate::runtime) fn death_saves_status(&self) -> Vec<String> {
        let down: Vec<(super::Who, super::DeathSaves)> = match &self.fight {
            Some(c) => c.order.iter().filter(|f| f.down).map(|f| (f.who, f.saves)).collect(),
            None => self.turns.dying.iter().map(|d| (d.who, d.saves)).collect(),
        };
        down.into_iter().map(|(w, s)| format!("{}:{}/{}{}", self.who_key(w), s.successes, s.failures, if s.stable { ":stable" } else { "" })).collect()
    }

    /// Autoplay `turn …`: plays the current turn from a script (`move X Y`, `reach X Y`, `attack NAME`,
    /// `action dash|disengage|dodge|hide|ready|search`, `help|grapple NAME`, `offhand NAME [throw|strike]`,
    /// `shove NAME prone|push`, `cast SPELL [NAME | X Y] [slot N]`, `aim SPELL [slot N] [X Y]`, `class ACT [NAME | X Y] [mode N]`, `use ITEM`, `door X Y`, `give NAME` (a healing potion to an ally at 0 HP), `end`, `log [N]`, `ai NAME on|off` (`ai player on`: the hero's turns too),
    /// `fast [on|off]`, `start`). Returns what happened (or why not).
    pub fn turn_command(&mut self, line: &str) -> String {
        let _in = self.put_in_place();
        let a: Vec<&str> = line.split_whitespace().collect();
        let arg = |k: usize| a.get(k).copied().unwrap_or("");
        self.one_thing();
        match arg(0) {
            "start" => return if self.start_combat(false, false) { "fight".into() } else { "no fight".into() },
            "fast" => {
                let on = arg(1) != "off";
                self.turns.fast = on;
                if let Some(c) = &mut self.fight {
                    c.fast = on;
                }
                // (What waits for an attack's blow, now.)
                if on {
                    self.show_all_now();
                }
                return format!("fast={on}");
            }
            // Arms the Heroic Inspiration of the hero (of the party member whose turn the player plays) as the class window's
            // row does (also outside fights).
            "inspire" => return self.arm_inspiration(self.acting()).map_or_else(|e| e.to_string(), |_| "ok".into()),
            "ai" if arg(1) == "player" => {
                self.turns.hero_ai = arg(2) != "off";
                let on = self.turns.hero_ai;
                if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(Who::HERO)) {
                    f.ai = on;
                }
                return "ok".into();
            }
            "ai" => {
                let Some(i) = self.loaded.entities.iter().position(|e| e.companion.is_some() && (e.name.eq_ignore_ascii_case(arg(1)) || e.def == arg(1))) else { return format!("no companion {}", arg(1)) };
                self.set_companion_ai(i, arg(2) != "off");
                return "ok".into();
            }
            _ => {}
        }
        // The attacks of the hero (or of the party member whose turn the player plays) as a fight would roll them (also
        // outside fights): name, bonus, dice, melee reach or ranged range/long in tiles, finesse, disadvantage, the
        // weapon's mastery when it can use it (`:mastery=topple`).
        if arg(0) == "specs" {
            let me = self.acting();
            // (The left hand's bonus attacks too, marked `:offhand`.)
            return self
                .attack_specs(me)
                .iter()
                .chain(&self.offhand_specs(me))
                .map(|s| {
                    let how = if s.ranged { format!("ranged{}/{}", s.range, s.long) } else { format!("melee{}", s.reach) };
                    let mastery = s.mastery.map_or(String::new(), |m| format!(":mastery={}", m.id()));
                    format!("{}:{:+}:{}:{how}{}{}{}{mastery}", s.name, s.bonus, s.dice, if s.finesse { ":finesse" } else { "" }, if s.disadvantage { ":dis" } else { "" }, if s.offhand { ":offhand" } else { "" })
                })
                .collect::<Vec<_>>()
                .join(" ");
        }
        if self.fight.is_none() {
            return "no fight".into();
        }
        // The fight log's last lines (newest last).
        if arg(0) == "log" {
            let Some(c) = self.fight.as_ref() else { return "no fight".into() };
            let n: usize = arg(1).parse().unwrap_or(8);
            return c.log[c.log.len().saturating_sub(n)..].join(" | ");
        }
        // (The Reaction window is read and answered on any fighter's turn.)
        if arg(0) == "menu" && self.fight_menu_open() && !self.players_turn() {
            return self.fight_menu_status();
        }
        if arg(0) == "pick" && self.fight_menu_open() && !self.players_turn() {
            return match arg(1).parse::<usize>() {
                Ok(k) => self.pick_fight_menu_row(k).map_or_else(|e| e.to_string(), |_| "ok".into()),
                Err(_) => "pick K".into(),
            };
        }
        if !self.players_turn() {
            return "not the player's turn".into();
        }
        self.refresh_reach();
        let target = |g: &Game, k: usize| g.who_by_key(arg(k)).ok_or_else(|| format!("no fighter {}", arg(k)));
        let done = |r: Result<(), &'static str>| match r {
            Ok(()) => "ok".to_string(),
            Err(e) => e.to_string(),
        };
        match arg(0) {
            "move" => {
                let t = (arg(1).parse().unwrap_or(-1), arg(2).parse().unwrap_or(-1));
                let Some(c) = self.fight.as_ref() else { return "no fight".into() };
                if !c.reach.contains_key(&t) || self.who_at(t).is_some() {
                    return "Too far".into();
                }
                let here = self.who_tile(c.current().who);
                let path = Self::path_to(&c.reach, here, t);
                self.walk(path);
                if self.chasm_menu_open() { "jump offered".into() } else { "ok".into() }
            }
            // `reach X Y`: the feet of movement the way there costs, `:jump` when it leaps a gap, `-` when out of reach.
            "reach" => {
                let t = (arg(1).parse().unwrap_or(-1), arg(2).parse().unwrap_or(-1));
                let Some(c) = self.fight.as_ref() else { return "no fight".into() };
                c.reach.get(&t).map_or("-".into(), |(feet, _)| format!("{feet}{}", if c.reach.jumped().contains(&t) { ":jump" } else { "" }))
            }
            // `attack NAME` strikes (walking up first); `attack NAME throw` throws the weapon
            // (Attack › Throw), `attack NAME strike` as Attack › Strike. NAME may be words (a name shown: "Goblin Archer").
            "attack" => {
                let mode = a.last().copied().filter(|m| a.len() > 2 && matches!(*m, "throw" | "strike")).unwrap_or("");
                let name = a[1.min(a.len())..a.len() - usize::from(!mode.is_empty())].join(" ");
                // (`attack X Y [throw]`: the wall or the thing on that tile.)
                if let [Some(x), Some(y)] = [arg(1), arg(2)].map(|n| n.parse::<i32>().ok()) {
                    if self.breakable_at((x, y)).is_some() || self.object_at((x, y)).is_none() {
                        return done(self.strike_wall((x, y)));
                    }
                    if let Some(c) = &mut self.fight {
                        c.attack_mode = (mode == "throw").then_some(true);
                    }
                    return done(self.strike_object_at((x, y)));
                }
                match self.who_by_key(&name).ok_or_else(|| format!("no fighter {name}")) {
                    Ok(t) => {
                        let tile = self.who_tile(t);
                        let Some(c) = self.fight.as_mut() else { return "no fight".into() };
                        c.menu = None;
                        c.cursor = tile;
                        match mode {
                            "throw" | "strike" => {
                                c.aim = Aim::Attack;
                                c.attack_mode = Some(mode == "throw");
                                done(self.act_on(&Aim::Attack, t))
                            }
                            _ => {
                                // (Somebody friendly: Attack chosen for it.)
                                let friend = self.is_friend(t);
                                let Some(c) = self.fight.as_mut() else { return "no fight".into() };
                                c.aim = if friend { Aim::Attack } else { Aim::Move };
                                // (Nothing left to attack with: said, not walked up for nothing.)
                                if let Err(why) = self.act_ready(TurnAct::Attack) {
                                    return why.into();
                                }
                                // Too far to walk up and strike this turn (an archer keeping its
                                // distance): as near as the turn's movement goes, as a player clicks a
                                // tile on the way; the attack is next turn's.
                                if let Some(path) = self.closer_to(t) {
                                    self.walk(path);
                                    return "closer".into();
                                }
                                done(self.confirm_at_cursor())
                            }
                        }
                    }
                    Err(e) => e,
                }
            }
            // The choice window: `menu` lists its rows, `pick K` picks row K.
            "menu" => self.fight_menu_status(),
            "pick" => match arg(1).parse::<usize>() {
                Ok(k) => done(self.pick_fight_menu_row(k)),
                Err(_) => "pick K".into(),
            },
            "action" | "end" => {
                let id = if arg(0) == "end" { "end" } else { arg(1) };
                match TurnAct::parse(id) {
                    Some(act) => done(self.take_act(act)),
                    None => format!("no action {id}"),
                }
            }
            // `door X Y`: the door there opened or shut (walked up to first), as a right-click does it.
            "door" => match self.fight_door_at((arg(1).parse().unwrap_or(-1), arg(2).parse().unwrap_or(-1))) {
                Some(d) => done(self.use_door_or_walk(d)),
                None => "No door there".into(),
            },
            // `release`: the current fighter lets go of the creature it grapples.
            "release" => {
                let Some(who) = self.fight.as_ref().map(|c| c.current().who) else { return "no fight".into() };
                if self.fight.as_ref().is_some_and(|c| c.current().grappling.is_none()) {
                    return "not grappling".into();
                }
                self.release_grapple(who);
                "ok".into()
            }
            // `give NAME`: the current fighter gives a healing potion it carries to NAME, an ally at 0 HP next to it.
            "give" => match target(self, 1) {
                Ok(t) => {
                    let Some(me) = self.fight.as_ref().map(|c| c.current().who) else { return "no fight".into() };
                    done(self.give_potion(me, t))
                }
                Err(e) => e,
            },
            // `help X Y`: the fire on the thing there put out.
            "help" if arg(1).parse::<i32>().is_ok() => {
                let Some(me) = self.fight.as_ref().map(|c| c.current().who) else { return "no fight".into() };
                match self.object_at((arg(1).parse().unwrap_or(-1), arg(2).parse().unwrap_or(-1))) {
                    Some(i) => done(self.put_out_object(me, i)),
                    None => "No one there".into(),
                }
            }
            "help" | "grapple" | "offhand" | "shove" => match target(self, 1) {
                Ok(t) => {
                    let aim = match arg(0) {
                        "help" => Aim::Help,
                        "grapple" => Aim::Grapple,
                        "offhand" => Aim::OffHand,
                        _ => Aim::Shove,
                    };
                    if let Some(c) = &mut self.fight {
                        c.shove_push = arg(2) == "push";
                        // (`offhand NAME throw|strike`: the left hand's weapon thrown or struck with.)
                        c.attack_mode = match arg(2) {
                            "throw" => Some(true),
                            "strike" => Some(false),
                            _ => None,
                        };
                    }
                    done(self.act_on(&aim, t))
                }
                Err(e) => e,
            },
            "aim" => {
                // `aim SPELL [slot N] [X Y]`: the spell aimed, the cursor on the tile (screenshots).
                let Some(me) = self.fight.as_ref().map(|c| c.current().who) else { return "no fight".into() };
                let level = self.project.db.spell(arg(1)).map_or(1, |d| d.level);
                let mut words: Vec<&str> = a[2..].to_vec();
                let mut slot = None;
                if let Some(k) = words.iter().position(|w| *w == "slot") {
                    slot = words.get(k + 1).and_then(|n| n.parse::<u32>().ok());
                    words.drain(k..(k + 2).min(words.len()));
                }
                let slot = slot.unwrap_or_else(|| if level == 0 { 0 } else { self.lowest_slot(me, level).unwrap_or(level) });
                self.aim_spell(arg(1), slot);
                if let ([x, y], Some(c)) = (words.as_slice(), self.fight.as_mut()) {
                    c.cursor = (x.parse().unwrap_or(c.cursor.0), y.parse().unwrap_or(c.cursor.1));
                }
                "ok".into()
            }
            "cast" => {
                // `cast SPELL [NAME | X Y] [slot N] [mode M]`: at a fighter, a tile, or the cursor's aim; a spell with
                // modes in mode M (its name or number, `SpellPart::Mode`; else the first).
                let Some(me) = self.fight.as_ref().map(|c| c.current().who) else { return "no fight".into() };
                let mut words: Vec<&str> = a[2..].to_vec();
                if let Some(k) = words.iter().position(|w| *w == "mode") {
                    let m = words.get(k + 1).copied().unwrap_or("");
                    words.drain(k..(k + 2).min(words.len()));
                    let modes: Vec<String> = self.project.db.spell(arg(1)).map_or(Vec::new(), |d| d.modes().iter().map(|x| x.to_ascii_lowercase()).collect());
                    let Some(n) = m.parse::<usize>().ok().filter(|n| *n < modes.len()).or_else(|| modes.iter().position(|x| x.replace(' ', "_") == m.to_ascii_lowercase())) else { return format!("no mode {m}") };
                    self.resolving.mode = n;
                }
                let (rest, slot) = match words.iter().position(|w| *w == "slot") {
                    Some(k) => (words[..k].to_vec(), words.get(k + 1).and_then(|n| n.parse::<u32>().ok())),
                    None => (words.clone(), None),
                };
                let id = arg(1);
                let level = self.project.db.spell(id).map_or(1, |d| d.level);
                let slot = slot.unwrap_or_else(|| if level == 0 { 0 } else { self.lowest_slot(me, level).unwrap_or(level) });
                let at = match rest.as_slice() {
                    [] => {
                        self.aim_spell(id, slot);
                        let Some(cur) = self.fight.as_ref().map(|c| c.cursor) else { return "no fight".into() };
                        if self.project.db.spell(id).is_some_and(|d| d.area.is_some() || d.range == crate::skills::SpellRange::Caster) { CastAt::Tile(cur) } else { CastAt::On(self.who_at(cur).unwrap_or(me)) }
                    }
                    [x, y] if x.parse::<i32>().is_ok() => CastAt::Tile((x.parse().unwrap_or(0), y.parse().unwrap_or(0))),
                    [name] => match self.who_by_key(name) {
                        Some(w) => CastAt::On(w),
                        None => return format!("no fighter {name}"),
                    },
                    _ => return "cast SPELL [NAME | X Y] [slot N]".into(),
                };
                // (A wand's spell picked in the Cast window: from the wand. A scroll read (`use ITEM`): its spell at its
                // own level, no slot, the scroll used up.)
                let scroll = self.fight.as_ref().is_some_and(|c| c.scroll.as_deref() == Some(id));
                let slot = if scroll { level } else { slot };
                let r = self.cast_item_spell(id, at).unwrap_or_else(|| self.cast_spell_in_fight(id, slot, at, scroll));
                if scroll && r.is_ok() {
                    self.use_up_scroll(me, id);
                }
                if let Some(c) = &mut self.fight {
                    c.aim = Aim::Move;
                }
                done(r)
            }
            "class" => {
                // A class action: on the named fighter or at tile X Y, else the nearest fitting one, else itself; one that casts a
                // spell with modes in the mode numbered N (`mode N` at the end).
                let Some(me) = self.fight.as_ref().map(|c| c.current().who) else { return "no fight".into() };
                let named = if let [.., "mode", n] = a.as_slice() {
                    self.resolving.mode = n.parse().unwrap_or(0);
                    a.len() > 4
                } else {
                    a.len() > 2
                };
                if let (Ok(x), Ok(y)) = (arg(2).parse::<i32>(), arg(3).parse::<i32>()) {
                    let t = self.who_at((x, y)).unwrap_or(me);
                    return done(self.use_class_act_at(arg(1), t, Some((x, y))));
                }
                let t = if !named { self.class_act_default_target(arg(1)).unwrap_or(me) } else { match target(self, 2) { Ok(t) => t, Err(e) => return e } };
                done(self.use_class_act(arg(1), t))
            }
            // `use ITEM`: from the bag of whose turn the player plays, else the hero's.
            "use" => done(self.use_item_said(self.played_member().map_or(Who::HERO, Who::of), arg(1))),
            other => format!("unknown turn command {other}"),
        }
    }

    /// A character fighting under uid `old` goes on under uid `new` (it joined the party in the fight: a
    /// companion's uid): its place in the order, who it grapples or is grappled by, its key; on the party's side.
    pub(in crate::runtime) fn rename_fighter(&mut self, old: u32, new: u32) {
        if old == new || self.fight.is_none() {
            return;
        }
        let key = self.who_key(Who::of(new));
        let ai = self.loaded.entities.iter().find(|e| e.uid == new).and_then(|e| e.companion.as_ref()).is_none_or(|l| l.ai);
        // (Not fighting yet: it joins the fight, its initiative rolled, at the end of the round; however far, as
        // every party member does, 0.44.)
        let fighting = self.fight.as_ref().is_some_and(|c| c.order.iter().any(|f| f.who == Who::of(old)));
        if !fighting {
            let Some(i) = self.who_index(Who::of(new)) else { return };
            let ts = self.ts();
            let who = Who::of(new);
            let dex = self.who_dex(who);
            let init = initiative_roll(initiative_dice(crate::srd::Mode::Normal), crate::srd::Mode::Normal, self.who_initiative(who), conditions::rules(self.who_conditions(who)).d20_penalty);
            let name = self.who_name(who);
            let e = &mut self.loaded.entities[i];
            e.body.move_target = None;
            e.body.moving = false;
            e.body.pos = feet_spot(feet_tile(e.body.pos, ts), ts);
            self.occupy(i);
            if let Some(c) = &mut self.fight {
                c.order.push(Fighter { key, init, dex, ..new_fighter(who, Side::Party, ai) });
                c.log(format!("{name} {} ({init})", crate::lang::tr_ui("joins the fight")));
            }
            return;
        }
        let Some(c) = self.fight.as_mut() else { return };
        for f in &mut c.order {
            if f.who == Who::of(old) {
                f.who = Who::of(new);
                f.key = key.clone();
                f.side = Side::Party;
                f.ai = ai;
            }
            if f.grappling == Some(Who::of(old)) {
                f.grappling = Some(Who::of(new));
            }
        }
        for w in c.helped.iter_mut() {
            if *w == Who::of(old) {
                *w = Who::of(new);
            }
        }
    }

    /// Who plays fighter `uid`'s turns (a party member's AI toggle).
    pub(in crate::runtime) fn set_fighter_ai(&mut self, uid: u32, on: bool) {
        if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(Who::of(uid))) {
            f.ai = on;
        }
    }

    /// Who as an [`ActiveCondition::by`](crate::srd::ActiveCondition) tag: `player` or the uid.
    pub(in crate::runtime) fn who_tag(&self, who: Who) -> String {
        match who.npc() {
            None => "player".into(),
            Some(uid) => uid.to_string(),
        }
    }

    /// The fighter a [`Self::who_tag`] names (None = unknown, not on the map).
    pub(in crate::runtime) fn who_of_tag(&self, tag: &str) -> Option<Who> {
        match tag {
            "" => None,
            "player" => Some(Who::HERO),
            t => t.parse::<u32>().ok().map(Who::of).filter(|w| self.who_index(*w).is_some()),
        }
    }

    /// The name scripts and status use: "player", a character's name, else its definition id.
    pub(in crate::runtime) fn who_key(&self, who: Who) -> String {
        let here = self.loaded.entities.who(who).map(|e| if e.name.is_empty() { e.def.clone() } else { e.name.clone() });
        here.or_else(|| self.fight.as_ref()?.fighter(who).map(|f| f.key.clone())).unwrap_or_else(|| "?".into())
    }

    /// A combatant by the name `status` gives it ("player", a name, a definition id; `nearest`:
    /// the nearest foe of whose turn it is still standing).
    /// (Nobody of that name in the fight: a friendly being outside it.)
    pub(in crate::runtime) fn who_by_key(&self, key: &str) -> Option<Who> {
        self.fighter_by_key(key).or_else(|| self.loaded.entities.iter().filter(|e| e.name == key || e.def == key).map(|e| e.who()).find(|w| self.is_friend(*w)))
    }

    fn fighter_by_key(&self, key: &str) -> Option<Who> {
        let c = self.fight.as_ref()?;
        // (Several of that name: the one nearest to whose turn it is.)
        let here = self.who_tile(c.current().who);
        if key.eq_ignore_ascii_case("nearest") {
            let side = c.current().side;
            return c.order.iter().filter(|f| !f.out && !f.down && f.side != side).map(|f| f.who).min_by_key(|w| {
                let t = self.who_tile(*w);
                t.0.abs_diff(here.0).max(t.1.abs_diff(here.1))
            });
        }
        let nearest = |matches: &dyn Fn(Who) -> bool| {
            c.order.iter().filter(|f| !f.out).map(|f| f.who).filter(|w| matches(*w)).min_by_key(|w| {
                let t = self.who_tile(*w);
                t.0.abs_diff(here.0).max(t.1.abs_diff(here.1))
            })
        };
        // Its name in `combat=` first; else the name shown (a definition's, "Goblin Archer") or its definition's id.
        nearest(&|w| self.who_key(w).eq_ignore_ascii_case(key)).or_else(|| {
            nearest(&|w| match w.npc() {
                None => !key.is_empty() && self.world.person.name.eq_ignore_ascii_case(key),
                Some(uid) => self.who_name(w).eq_ignore_ascii_case(key) || self.loaded.entities.iter().any(|e| e.uid == uid && e.def == key),
            })
        })
    }
}
