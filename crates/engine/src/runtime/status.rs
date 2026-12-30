//! The `status` line (`Game::status`): what autoplay, the editor's Play tab and the smoke run read
//! about the game, a part a line. A new field is one line here, put beside the fields it belongs
//! with (not at the end, where every branch adds its own: two branches then meet only when they
//! add beside the same field), with its `*_status` function in its system's own file. Fields are
//! never moved or renamed: scripts, tests and the manual's `17-testing.md` read them by name.

use std::fmt::{Debug, Display, Write};

use super::{skin, text, Game};
use crate::render;

/// The line being written: each part after a space (also when a part is empty, as `format!` did).
#[derive(Default)]
struct Status {
    line: String,
    started: bool,
}

impl Status {
    fn space(&mut self) {
        if self.started {
            self.line.push(' ');
        }
        self.started = true;
    }

    /// `KEY=value`.
    fn put(&mut self, key: &str, value: impl Display) {
        self.space();
        let _ = write!(self.line, "{key}={value}");
    }

    /// `KEY=value` with the value as Rust writes it for debugging (`["a", "b"]`, `Some(3)`).
    fn debug(&mut self, key: &str, value: impl Debug) {
        self.space();
        let _ = write!(self.line, "{key}={value:?}");
    }

    /// A part that writes its own keys (`xp=N level=N`, `walls=…`).
    fn part(&mut self, text: impl Display) {
        self.space();
        let _ = write!(self.line, "{text}");
    }
}

impl Game {
    /// One-line summary of the game state (for logs and automated tests).
    pub fn status(&self) -> String {
        let _in = self.put_in_place();
        let p = self.player().pos / self.ts();
        let mut out = Status::default();
        out.part(self.dev_status());
        out.part(self.perf.borrow_mut().report());
        out.put("said", self.said_status());
        out.put("weather", self.weather_status());
        out.put("wind", self.wind_status());
        out.put("cloth", self.cloth_status());
        out.put("menu", self.menu_status());
        out.put("autosave", self.autosave_status());
        out.put("cutscene", self.cutscene_status());
        out.put("ui_hidden", self.hud.hidden);
        out.put("photo", self.photo_status());
        out.put("window", self.window_status());
        out.put("journal", self.journal_status());
        out.debug("npcs", self.npc_items_status());
        out.debug("fx", self.fx_status());
        out.put("shots", self.shots_status());
        out.put("worldmap", format_args!("{{{}}}", self.world_map_status()));
        out.put("minimap", self.minimap_status());
        out.put("travel", self.travel_status());
        out.put("journey", self.journey_status());
        out.put("road_encounters", self.road_encounters_status());
        out.put("world_place", self.world_place_status());
        out.put("places", self.places_status());
        out.put("spell_marks", self.spell_marks_status());
        out.put("vehicles", self.vehicles_status());
        out.put("upkeep", self.upkeep_status());
        out.put("skills", format_args!("{{{}}}", self.skills_status()));
        out.part(self.progression_status());
        out.part(self.effects_status());
        out.debug("ai", self.ai_status());
        out.debug("bestiary", self.bestiary_status());
        out.put("dialog_log", self.world.story.dialog_log.len());
        out.put("shake", self.juice_status());
        out.put("time", self.clock_text());
        out.debug("light", self.loaded.map.lighting.mode);
        out.put("lights", self.lights().len());
        out.put("room", self.room_status());
        out.put("indoor", self.indoor_status());
        out.put("lit_windows", self.lit_windows_status());
        out.put("sun", render::scene3d::sun_said(render::scene3d::Sky::of(self.loaded.map.lighting, self.world.clock.hour, self.project.config.shadow_softness)));
        out.put("shadows", render::scene3d::shadows_said());
        out.put("smoothing", render::scene3d::smoothing_said());
        out.put("water", render::scene3d::water_said());
        out.put("water_field", self.painters.ground.water_said(&self.loaded.map.name));
        out.debug("patrol", self.patrol_status());
        out.debug("schedule", self.schedule_status());
        out.debug("companions", self.companions_status());
        out.put("party", self.party_status());
        out.put("dead", self.dead_status());
        out.put("waiting", self.waiting_status());
        out.put("own", self.own_members_status());
        out.put("leader", self.leader_status());
        out.put("walking", self.walking_status());
        out.put("actor", self.who_key(self.actor()));
        out.put("formation", self.formation_status());
        out.put("formwin", self.formwin_status());
        out.put("loads", self.member_loads_status());
        out.put("memberbags", self.member_bags_status());
        out.debug("stores", self.stores_status());
        out.debug("dropped", {
            let ts = self.ts();
            let here = self.loaded.entities.iter().filter(|e| e.active && e.uid >= crate::state::DROPPED_UID_BASE);
            here.map(|e| format!("{}x{}@{},{}", e.def, e.count, (e.body.pos.x / ts).floor(), ((e.body.pos.y - 1.0) / ts).floor())).collect::<Vec<_>>()
        });
        out.put("ground_loot", self.ground_loot_status());
        out.debug("player", format!("{}|{:?}|{}", self.world.person.name, self.world.person.sex, self.player_appearance().map_or("-".to_string(), |a| a.model)));
        out.put("race", self.race_status());
        out.put("factions", self.factions_status());
        out.put("hooks", self.hooks_status());
        out.debug("plugins", &self.plugins.ids);
        out.debug("plugin_keys", self.plugin_keys_status().0);
        out.put("plugin_keys_at", self.plugin_keys_status().1);
        // (The step *Your party* after it, when its page is open: `party_builder.rs`.)
        out.debug("creator", self.creator_status().or_else(|| self.party_builder_status()));
        out.debug("quests", self.world.story.quests.iter().map(|(k, q)| format!("{k}:{}:{:?}", q.stage, q.status)).collect::<Vec<_>>());
        out.debug("achievements", self.achievements_status());
        out.put("minigame", self.minigame_status());
        out.put("image", self.image_status());
        out.put("pose", self.pose_status());
        out.put("actorpose", self.actor_pose_status());
        out.put("climbing", self.climbing_status());
        out.debug("gather", self.gather_status());
        out.debug("props", self.prop_states_status());
        out.debug("crops", self.crops_status());
        out.debug("doors", self.doors_status());
        out.debug("homes", self.homes_status());
        out.debug("furniture", self.furniture_status());
        out.debug("activities", self.activities_status());
        out.debug("work", self.work_status());
        out.put("day", self.world.clock.day);
        out.put("parallax", {
            let (a, m) = (&self.assets, &self.loaded.map.parallax);
            format!("{}behind,{}above", render::parallax::count(a, m, false), render::parallax::count(a, m, true))
        });
        out.put("ground", self.ground_status());
        out.put("deck", self.deck_status());
        out.put("lang", self.lang_status());
        out.put("units", self.units_status());
        out.debug("fonts", text::status().0);
        out.put("missing_glyphs", text::status().1);
        out.put("skin", skin::status());
        out.debug("menu_rows", self.menu_rows_status().0);
        out.put("title_bg", self.menu_rows_status().1);
        out.debug("hud", self.script_ui_status().0);
        out.put("script_window", self.script_ui_status().1);
        out.debug("pictures", self.pictures_status());
        out.put("screen", self.screen_status());
        out.put("loading_sign", self.loading_sign_status());
        out.debug("timers", self.timers_status());
        out.put("input", self.input_status());
        out.debug("texts", &self.world.story.texts);
        out.debug("routes", self.routes_status());
        out.debug("common", self.common_status());
        out.put("camera", self.camera_status());
        out.put("view", self.view_status());
        out.put("interface", self.interface_status());
        out.put("texture_detail", self.texture_detail_status());
        out.part(self.cover_status());
        out.put("scroll", self.scroll_status());
        out.put("aim", self.heal_pick_status());
        out.put("orders", self.order_menu_status());
        out.put("lock_menu", self.lock_menu_status());
        out.put("attack_ask", self.attack_ask_status());
        out.put("chasm_menu", self.chasm_menu_status());
        out.debug("lock_note", self.lock_note_status());
        out.put("compwin", self.companion_win_status());
        out.put("loot", self.loot_status());
        out.put("desc_scroll", self.windows.scrolls.status());
        out.debug("shop", self.shop_status());
        out.debug("crafting", self.crafting_status());
        out.put("map", &self.loaded.map.name);
        out.put("tile", format_args!("({},{})", p.x.floor(), p.y.floor()));
        out.debug("hp", self.world.hero.hp);
        out.put("temp_hp", self.world.hero.temp_hp);
        out.debug("vars", &self.world.story.vars);
        out.debug("equip", crate::defs::EquipSlot::ALL.map(|s| self.world.hero.equipment.item(s).unwrap_or("-").to_string()));
        out.put("turned", self.turned_status());
        out.put("enemies", self.enemies_alive());
        out.put("busy", self.events.runner.busy());
        out.put("dialog", self.ui.dialog_open());
        out.debug("dialog_text", self.ui.dialog_text().unwrap_or(""));
        out.debug("dialog_options", self.ui.dialog_options());
        out.put("dialog_by", if self.ui.dialog_answerer().is_empty() { "-" } else { self.ui.dialog_answerer() });
        out.debug("inv", self.world.hero.inventory.summary());
        out.put("bag", format_args!("{}/{}", self.world.hero.inventory.used_slots(), self.world.hero.inventory.capacity()));
        out.debug("flags", &self.world.story.flags);
        out.debug("music", self.audio.current_music());
        out.put("music_loop", self.audio.music_loop_status());
        out.debug("sounds", self.audio.recent());
        out.debug("foes", self.foes_status());
        out.put("combat", self.combat_status());
        out.debug("death_saves", self.death_saves_status());
        out.put("bodies", self.bodies_status());
        out.put("corpses", self.corpses_status());
        out.put("sneak", self.sneak_status());
        out.put("battle", self.battle_status());
        out.put("music_fade", self.audio.music_fade_status());
        out.put("music_effect", self.audio.music_effect_status());
        out.debug("captions", self.captions_status());
        out.debug("emotes", self.emotes_status());
        out.debug("barks", self.barks_status());
        out.put("barks_shown", self.barks_shown());
        out.debug("ambience", self.audio.ambient_status());
        out.debug("friends", self.friends_status());
        out.put("marks_shown", self.quest_marks_shown());
        out.debug("markers", self.markers_status());
        out.debug("offers", self.offers_status());
        out.part(self.hits_status());
        out.put("shown", self.shown_status());
        out.debug("anims", self.anims_status());
        out.debug("held", self.held_status());
        out.debug("parts", self.parts_status());
        out.put("models", self.assets.models.status());
        out.put("rolls", self.rolls_status());
        out.put("abilities", self.world.person.abilities.text());
        out.put("prof", crate::srd::abilities::signed(crate::srd::abilities::proficiency_bonus(self.world.player_level()) as i64));
        out.put("profs", self.world.person.proficiencies.iter().cloned().collect::<Vec<_>>().join(","));
        out.put("sheet", self.sheet_status());
        out.debug("statblocks", self.statblocks_status());
        out.debug("encounters", self.encounter_status());
        out.put("class", self.class_status());
        out.put("feats", self.feats_status());
        out.put("alignment", self.alignment_status());
        out.put("god", self.god_status());
        out.put("levelup", self.levelup_status());
        out.put("rest", self.rest_status());
        out.put("hit_dice", self.hit_dice_status());
        out.put("exhaustion", self.exhaustion_status());
        out.put("inspiration", self.inspiration_status());
        out.put("resources", self.resources_status().join(","));
        out.put("class_fx", self.class_fx_status().join(","));
        out.put("money", self.money_status());
        out.put("weapon", self.weapon_status());
        out.put("masteries", self.masteries_status(super::who::Who::HERO));
        out.put("armor", self.armor_status());
        out.put("attuned", self.attuned_status());
        out.put("charges", self.charges_status());
        out.put("ammo", self.ammo_status());
        out.put("knocked_out", if self.world.maps.knocked_out.is_empty() { "-".to_string() } else { self.world.maps.knocked_out.iter().map(|k| format!("{}@{}", if k.name.is_empty() { &k.def } else { &k.name }, k.map)).collect::<Vec<_>>().join(",") });
        out.put("out_cold", self.out_cold_status());
        out.put("sight", self.sight_status());
        out.put("eyes", self.eyes_status());
        out.put("fall", self.fall_status());
        out.put("chasm", self.chasm_status());
        out.debug("survival", self.survival_status());
        out.debug("membersurvival", self.member_survival_status());
        out.put("load", self.load_status());
        out.put("senses", self.senses_status());
        out.put("bar", self.bar_status());
        out.put("search", self.search_status());
        out.debug("objects", self.objects_status());
        out.debug("burning", self.burning_status());
        out.debug("traps", self.traps_status());
        out.put("coating", self.coating_status());
        out.put("membercoating", self.member_coating_status());
        out.put("diseases", self.diseases_status());
        out.put("memberdiseases", self.member_diseases_status());
        out.put("curses", self.curses_status());
        out.put("monster_fx", self.monster_fx_status());
        out.put("react", self.react_status());
        out.part(self.shapes_status());
        out.put("areas", self.areas_status());
        out.put("auras", self.auras_status());
        out.put("detect", self.detect_status());
        out.put("talk", self.talk_status());
        out.debug("moves", self.moves_status());
        out.put("marked", self.marked_status());
        out.put("outline", self.outline_status());
        out.put("clock", self.clock_status());
        out.debug("toasts", {
            let mut t = self.achievement_toasts_status();
            t.extend(self.ui.toasts_status(self.toasts_top()));
            t
        });
        out.line
    }
}
