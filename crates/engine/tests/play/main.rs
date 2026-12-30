//! The game played without a window: the tests that start a game (most on a scratch copy of the
//! example project) or draw with the engine's renderer. Until 0.37 each was a test binary of its
//! own, linked on its own and run by cargo after the one before; here they are linked once, and
//! each test runs in a process of its own beside the others (`common::start`: at most four at
//! once, `RUSTPG_PLAY_TESTS=N` changes that).
//!
//! They need a graphics adapter (the game loads its pictures and models). Without one they are
//! skipped, unless `RUSTPG_GPU_TESTS=1` asks for them (CI does, with Vulkan's software
//! renderer: `RUSTPG_ALLOW_SOFTWARE=1`). One of them alone: `cargo test -p rustpg-engine
//! --test play doors`.
//!
//! On a software renderer (CI) a frame's time is mostly its pixels: a test draws at 640 x 360
//! unless what it checks is a picture of a size of its own (`headless`, `furniture`); what it
//! points at, it finds through `Game::tile_to_screen`, whatever the size. A test plays one game
//! where it can, loading a save for each place (`Game::load_game`), and waits for what it
//! waits for (`common::until`) instead of a fixed number of frames. Its game loads only what it asks
//! for (`common::start`; 0.45), as a player's does where loading is what is tested (`common::start_whole`).

mod common;

mod aim_escape;
mod another_game;
mod areas_and_counts;
mod asked_only;
mod attack_clips;
mod bad_data;
mod barks;
mod bestiary;
mod bites;
mod burning_things;
mod bursts_and_auras;
mod carried;
mod charges_and_rages;
mod chasms;
mod classes;
mod click_walk;
mod cloth;
mod conditions;
mod console_place;
mod corpses;
mod counters;
mod cover;
mod creator;
mod creator_casters;
mod curses_and_ways;
mod curtains;
mod cutscene_pointer;
mod cutscene_wait;
mod damage;
mod death;
mod decks;
mod desc_scroll;
mod doors;
mod drops;
mod enemies_and_slots;
mod entering;
mod equip_slot;
mod every_action;
mod every_field;
mod every_function;
mod faction_kills;
mod failed_saves;
mod faith;
mod feats;
mod fight_answers;
mod fight_by_ai;
mod fight_cursor;
mod fight_jumps;
mod fight_menu;
mod fires_and_quarries;
mod first_frame;
mod follow_ups;
mod formation_window;
mod friends;
mod furniture;
mod hazards;
mod headless;
mod hero_from_definition;
mod holy_water;
mod hp_max;
mod hud_pointer;
mod initiative;
mod hunts;
mod inner_walls;
mod interior_clicks;
mod intro;
mod lit_panes;
mod lit_windows;
mod loading_sign;
mod locks;
mod long_fight;
mod loose_ends;
mod made_clips;
mod map_key;
mod mastery;
mod max_hp;
mod minimap;
mod mirrored_door;
mod missing_spells;
mod monster_spells;
mod monster_tricks;
mod monsters_and_doors;
mod multiattack;
mod multiclass;
mod on_top;
mod outside_fights;
mod own_home;
mod own_language;
mod party;
mod party_builder;
mod party_carry;
mod party_concentration;
mod party_death;
mod party_ends;
mod party_fights;
mod party_formation;
mod party_full;
mod party_join;
mod party_lead;
mod party_members;
mod party_played;
mod party_potion;
mod party_rope;
mod party_speaker;
mod party_state;
mod party_walk;
mod party_world;
mod perf_report;
mod pickpocket;
mod playthrough_finds;
mod plugin_keys;
mod quest_story;
mod respawn;
mod round_buildings;
mod roadside;
mod rogue;
mod said;
mod save_round_trip;
mod save_while_loading;
mod saved_music;
mod scaling;
mod screens;
mod script_targets;
mod searching;
mod shots;
mod sleepers;
mod slots_and_sight;
mod spell_pieces;
mod spell_times;
mod spells;
mod starter_clothes;
mod stores;
mod swallowing;
mod tab_keys;
mod testroom;
mod things_used;
mod time_passes;
mod trap_events;
mod traps;
mod travel;
mod twins;
mod two_games;
mod units;
mod unseen_frames;
mod undying_and_rest;
mod vehicles;
mod wards_and_marks;
mod water_field;
mod whose_eyes;
mod wild_shape;
mod words_and_leaps;
mod world_paths;
