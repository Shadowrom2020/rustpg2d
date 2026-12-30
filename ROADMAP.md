# R(ust)PG roadmap

Planned features of R(ust)PG, grouped into themed releases, with the design decisions and the
code hook points already worked out so that a session can start an item without re-exploring the
codebase. What is shipped is in [CHANGELOG.md](CHANGELOG.md); the rules for branches, versions
and releases are in [AGENTS.md](AGENTS.md); coding and verification rules in [CLAUDE.md](CLAUDE.md).

Status marks: `[ ]` open · `[~] feature/<branch>` in progress · `[x]` done, waiting for the release.
Shipped versions are not listed here: CHANGELOG.md is their record.

## Compatibility until 1.0.0

The user's policy (2026-12-01, replacing that of 2026-11-16): **until 1.0.0 compatibility is not
kept.** Every release before 1.0.0 may change or replace formats, settings, looks and script
functions freely.

- **Build the feature the simplest way.** Old looks and settings are replaced, not kept beside
  the new ones; no dead fields, no two ways of storing one thing, no converters written for the
  sake of older projects. Older project, map and save files may stop loading where that makes an
  item easier and faster to build.
- **What is free is still done:** a new field with a serde default and a new enum variant
  appended at the end cost nothing and keep the example, the starter library and the tests'
  files loading; that is convenience, not a promise.
- **Said, not hidden:** what stops loading or changes meaning goes on a **Breaking:** line in the
  release's CHANGELOG section. The files of older versions in `crates/engine/tests/fixtures/`
  are changed or removed only with the user's word.
- **The user's own data** is never changed without a backup, whatever the formats do (CLAUDE.md).
- **From 1.0.0 on, compatibility is a hard rule** (see the *1.0.0* section):
  - everything made with any 1.x release loads in later 1.x releases;
  - every format change comes with a migration step;
  - script functions are deprecated rather than removed until 2.0.
  The formats are reviewed and frozen in 1.0.0's *Format review and the migration chain*; what a
  creator made with the last 0.x release is what 1.0.0 opens.

## How to work from this roadmap

Instructions for every session (people and coding agents) that implements roadmap items:

1. **Pick the item.** Unless the user names one, take the first open item of the lowest
   unreleased version, in the order listed (later items build on earlier ones). Read its whole
   block: *Goal*, *Design* (defaults are decided; keep them unless the user says otherwise),
   *Engine* (none, or the agreed engine addition), *Touch points*, *Example*, *Verify*. Line numbers are not given on purpose: find the named
   functions and structs with grep, they move.
2. **Content or engine?** Plan the item as content first (CLAUDE.md, *Content route*): events,
   scripts, definitions, structures and assets in the starter library and the example project.
   When an engine addition is unavoidable, propose the smallest generic one to the user and wait
   for the go-ahead before changing Rust code. Record the outcome in the item's *Engine* line:
   "none (content)" or the agreed addition and why.
3. **Branch.** `git checkout master && git pull --ff-only && git checkout -b feature/<item-slug>`
   (the slug is given in the item's heading). One item per branch; a release's items are
   separate pull requests into `master`.
4. **Mark it.** Change the item's mark to `[~] feature/<slug>` in the first commit of the branch
   and to `[x]` (version left empty until the release) in the last one. Keep the *Design* block
   true: if the implementation deviates, edit the block so the roadmap matches the code.
5. **Compatibility** follows *Compatibility until 1.0.0* below: until 1.0.0 it is not kept (the
   user, 2026-12-01). What costs nothing is still done, as in CLAUDE.md's
   rules: new `Action`, `Cond`, `TriggerOn`, `ZoneKind`, `OnUnlock` variants are appended; new
   fields get `#[serde(default)]`; new map object fields go into the RON `Meta` of `map/io.rs`;
   save games (`WorldState`) and definitions of every released version still load. Add a test
   that parses an old RON without the new fields when you add fields to `WorldState` or a
   definition. A break is only made when the policy allows it and the user agreed to it.
6. **A feature is done when** it works in the running binaries, its assets are in the starter
   library (and the example project when it shows it), is covered by the scripted checks in
   *Verify* (autoplay / editor script + screenshots, on a scratch copy of the example project),
   has tests where engine logic changed, is documented
   (the manual in `Documentation/manual/`, its `08-scripting.md` for every script function,
   the editor's `API` table, CHANGELOG *Unreleased*), and `cargo build / clippy -D warnings / test --workspace`
   pass. The example project (`example_project/`, edited with the editor or its AI agent
   server) shows the feature: add new entities instead of recreating existing ones, so uids
   stay stable.
7. **Commit, push and open pull requests only when the user asks.** When all items of a
   version are `[x]` (or the user decides to ship early), cut `release/X.Y.Z` as described in
   AGENTS.md and remove the version's section from this file (its design notes live on in the
   CHANGELOG and the code).
8. **Changing the roadmap** is fine: reorder, move items between versions, split or merge
   them, add new ideas to *Backlog*. Keep every item's block in the same shape. Don't delete
   design notes of open items; replace them.
9. **Record what you decided.** When the implementation deviates from the *Design* block, add
   a *Decided while building* paragraph to the item (before *Touch points*) instead of
   rewriting the design; later items and the release notes rely on it. The *Verify* block
   lists what was actually checked; say in the report what was compile-checked only (e.g.
   editor fields below the visible area, which the editor script cannot scroll to).
10. **Scripted checks that hold up.** Park the autoplay mouse before navigating menus
   (`drag 2 2 2 2` as the first command), or the real pointer over the test window changes
   the selection. Start from a crafted `saves/quick.ron` (`press f9`) to skip arrival
   cut-scenes; a pending dialog blocks autosaves and queued actions (`press e` twice). Add a
   `status()` field for every new state (`attacking=`, `shake=`, `sneak=`, …) rather than
   reading screenshots for it; use screenshots for looks. Never delete with a relative path
   after `cd`; use a fresh scratch folder instead.
11. **Dependencies and packages.** A new crate that links a system library (as gilrs did libudev until 0.40.0)
    means: the CI apt lines (`ci.yml`, `release.yml`), the README's build prerequisites, a
    check that the release game still needs glibc ≤ 2.35 (`objdump -T target/release/
    rustpg2d-game | grep GLIBC_`), the Debian 12 container (`ldd`), and the Flatpak permissions
    (`--device`, `--socket`) in `editor-core/src/package.rs` and `xtask/src/dist.rs`.
12. **Example content.** `example_project/` and the starter library
    (`assets/starter_library/`) are plain files: edit them with the editor or its AI
    agent server (CLAUDE.md, *Example content*), send new or changed example assets to the
    starter library (`library_send` with `replace`, plus `drop_script_triggers` for assets whose
    triggers run the example's story scripts; the library set to that folder) and commit both together; existing entities keep their uids; give new example
    characters their own ids; never touch `example_project/saves/`.
13. **Branches that touch the same files.** Start the second item's branch from the first one
    (as *Save thumbnails* did from *Screen shake*, both in `menu.rs`), open the pull requests
    in that order, and say so in the pull request text. One pull request per item.
14. **Documentation per item**, all before the report: the manual chapter of the area
    (`Documentation/manual/`; controls in `15-players-guide.md`, events in `07-events.md`),
    a README highlight for notable features, `08-scripting.md` for every script function (a test
    fails otherwise), the editor's `API` table, CHANGELOG under the matching `###` heading of
    *Unreleased* (Gameplay, Editor, Fixes, Documentation, Maintenance), the roadmap mark.
15. **CI hiccups.** A job that fails within a minute with a download timeout
    (`static.rust-lang.org`) is the runner's network: `gh run rerun <id> --failed`.
16. **Cutting a release.** `release/X.Y.Z` from master: version in `Cargo.toml` (the build
    updates `Cargo.lock`), `## Unreleased` → `## X.Y.Z — date`, README *Current version*,
    the version's roadmap section removed from this file (the CHANGELOG is its record),
    `starter_history.ron` current (`cargo run -p rustpg2d-editor-core --example starter_history`; the
    tests fail otherwise), `cargo xtask check-version release/X.Y.Z`, pull request into master, merge after the
    checks: the Release workflow tags and publishes it.

## The road to 1.0.0

The order weighs how many creators each step unlocks against its size:

1. **Text and looks:** whether a game can be made for a market at all.
2. **Commands and plugins:** the event commands and plugins creators expect.
3. **The SRD 5.1 ruleset:** the rules of the tabletop's open reference document, with turn-based
   combat, classes and spells, instead of yet another JRPG maker (the user's decision, 2026-11-16).
4. **Content:** one content release, right after the rules (moved before *Reach* on 2026-11-20).
5. **Reach:** editor comfort, then the editor rewritten on a new foundation (*The Studio*, the
   user's request of 2026-11-26) and what testing it by hand turned up (*Finishing touches*),
   then the project made easier, faster and less fragile (*Solid ground*, the user's request of
   2026-11-30), a new look (painted and realistic instead of pixel art, the user's decision of
   2026-12-01) and a world to explore (corpses, a world map, round ground), then the world drawn in three dimensions with the isometric look kept, finer shapes, a world more beautiful (water with depth, interiors with four walls, people who work and sit believably, figures made from base meshes, the harbour as a port town: 0.39.0 to 0.41.0, released with 0.42.0, the user's requests of 2026-12-04 to 2026-12-08), then the engine itself made faster and tidier now that the browser no longer holds it back (*Engine optimization*, 0.42.0: threads, refactorings, the ideas gathered there; the user's request of 2026-12-10), then ground that rises and falls (*More depth to the world*, 0.43.0: mountains, dunes, ridges and ravines, waterfalls and glaciers, rocks and hills to climb; the user's request of 2026-12-14), then a party of four the player leads (*A party*, 0.44.0), then the big refactor and clean-up (*A firm base*, 0.45.0: the architecture revised, a complete test, weak spots and technical debt; the user's request of 2026-12-22), then cloth that moves well and buildings with a distinctive fantasy look (*More beautiful*, 0.46.0; the user's request of 2026-12-24), then a way in for new creators,
   then the platforms
   (*Shipping*: Steam and signed downloads, just before 1.0.0; mouse and keyboard only, no
   controllers, touch or phones: the user's decisions of 2026-11-23 and 2026-12-01).
6. **1.0.0:** the formats freeze.

Behind us: everything up to *More depth to the world*, all released as pre-releases
(`v0.35.0-alpha.1`, *A New View*: the isometric view and visual scripts; `v0.36.0-alpha.1`, *The
Studio*: the new editor and platform layer; `v0.36.1-alpha.1`, *Finishing touches*: what testing
the Studio by hand turned up; `v0.36.2-alpha.1`, *Solid ground*: loading, scaling, memory, the
weak spots, dark rooms and lit windows; `v0.37.0-alpha.1`, *A new look*: the smooth renderer, the
world's painted art, finer voxel figures, the painted interface, maps and the journal on
parchment; `v0.38.0-alpha.1`, *A world to explore*: lootable corpses, world maps with travel,
encounters and vehicles, plugin keys, round ground; `v0.42.0-alpha.1`, 2026-12-18, *Engine
optimization*, which carried 0.39.0 to 0.41.0 (*In three dimensions*, *Finer shapes*, *A world more
beautiful*: the world drawn in three dimensions, round buildings, figures made from base meshes
with three builds, water with depth and reflections, people who work and sit believably, interiors
with four walls and their own light, the harbour as the port town Brindle Cove, controllers gone,
the web game gone, the new name R(ust)PG) with it, and the engine's memory and speed work, the
SRD 5.2.1 in ten parts, icons on definitions and textures instead of sprites; `v0.43.0-alpha.1`,
2026-12-21, *More depth to the world*: chasms and ravines, cliffs and mountain borders, the
ship's deck, water with a set way and the sea; `v0.44.0-beta.1`, 2026-12-23, *A party*: a party of
full characters the player plays, its leader and formations, death and revival, the party builder,
fights for the party's size; `v0.46.0-alpha.1`, 2026-12-28, which carried *A firm base* (0.45.0: the engine's and
the editor's parts put in order, everything before 0.45.0 refused plainly, the tests widened to a played-through game and a
walked-through editor) and *More beautiful* (0.46.0: cloth that moves well, buildings in two styles with natural walls,
the rest of the SRD's spells and rules in fifteen batches, burning things, the thrown vials). Their record is [CHANGELOG.md](CHANGELOG.md); how
the result works and why, with what is still open (*Known gaps*), is
[Documentation/architecture.md](Documentation/architecture.md); the notes written while they were
built are in git history (`ROADMAP.md` before its clean-ups of 2026-11-30, 2026-12-05, 2026-12-06,
2026-12-14 and 2026-12-21; ideas and rough spots they left are in the *Backlog* below). Next:
*Creators' tools* (0.47.0).

Each version has a theme, and items may move between versions.

Almost every item below changes the engine. The user agreed to the direction with this roadmap,
and each item's *Engine* line names the addition. When an item starts, confirm its details with
the user in a short plan before changing Rust code (CLAUDE.md, *Content first*). Build whatever
can be content as content: the library and example parts of each item.

## 0.44.0 — A party

The maintainer (2026-12-17) has a party system in mind for this release (*Learning* moved from 0.44.0 to 0.45.0 and
*Shipping* from 0.45.0 to 0.46.0 for it). **Until it is built:** fights are tuned for the party the story gives (the hero
and Dagny), and a lone hero is deliberately not balanced (no balance work is done for a hero without companions). What
the lone hero meets today, measured (`target/kept-pictures/encounter-levels/results-lone.txt`, lone fighter and wizard,
five seeds each): the Whisperwood rat den (Low, level 2) is lost five of five by the wizard (`"cls": "wizard"`, every seed
`LOSS`) and four of five by the fighter, and the goblin camp (Moderate) by the wizard in four of five (one run stuck).

**Compatibility:** not kept (*Compatibility until 1.0.0*).

**Design** (the maintainer's, 2026-12-17; nothing is added to it here):
1. The hero has a party with them. A party always has 4 characters: the hero and 3 others.
2. One ready-made character per class is created who can join the hero's party. They are the example project's content
   and are not copied to the starter library.
3. At the start of the example project the player chooses the 3 party members they want.
4. The player may also create their own party members with the character creator (the creator run again for each new
   member); a game's creator can switch this off.
5. A character can be removed from the party; they then wait in the next tavern for the player to invite them again
   (a self-made member too, like the ready-made ones).
6. Building the party is a step after the character creator, which a game's creator can switch off.
7. The player plays all four party members in fights.
8. A party member's level is set to the hero's level automatically when they join the party: a member who joins is given
   exactly the lowest experience of the hero's level, not more.
9. Experience the party gains is divided evenly among its members, so each levels up when their own experience reaches
   the level.
10. The player chooses the party's formation from several predefined ones (two columns, a wedge, a single file, a
    diamond) and has exactly two own formations beside them, which they edit.
11. A formation window sets them: a row of buttons at the top, one per formation, each drawn as a small pattern of dots
    (the last two are the player's own, numbered), and below it a grid of tiles on which the party members' portraits
    stand; the player drags a portrait to another tile to edit an own formation, each own formation on a tab of its
    own. The window is drawn in the game's own skin (`runtime/skin.rs`), with the party members' portraits.
12. A formation only sets the walking order while exploring. When a fight starts, the characters stay where they are.
13. Outside of fights the player can switch to a single character and move only that one, the others staying where they
    are (and switch back to moving the whole party).
14. All fights are balanced for a party of 4 characters (this replaces today's tuning for the hero and Dagny; the lone
    hero stays unbalanced until then).
15. Dagny and Old Finn become ordinary villagers (no longer companions). Until this release Dagny stays what the content
    round of 2026-12-17 made her: a level 1 human fighter in the fighter's standard gear.

16. A rope frees a comrade who fell into a shallow chasm (the user, 2026-12-18, with 0.43.0's chasms: "a party member
    could use a rope to free the fallen comrade"; the fall, the save and the climbing check are 0.43.0's).

Hirelings (a tavern NPC offering characters to hire) are not part of this release: see the backlog.

**The maintainer's answers** (2026-12-21, to the questions the plan below raised):
- *Who leads:* the main hero leads the group by default, and the player can choose another member.
- *Death:* dead is dead. The group can loot the body and can choose to carry the corpse with them. A cleric revives the
  dead from the level that gives the spell, or the party goes to a temple and pays for the reviving.
- *Inventories:* each party member has an inventory of their own (encumbrance and its effects are counted per member);
  the player moves items from one member to another.
- *Compatibility:* not a concern (older saves with Dagny and Old Finn as companions may stop loading: a **Breaking:** line).
- *After leaving:* as an alternative to the next tavern, a member who leaves may pick one of the game's taverns at random
  and tell the party where to find them. Decided the same day: **the random one**, and it is the game creator's to script
  (the engine gives what a script needs, the behaviour itself is a script of the example project).
- *A carried body* is an item with the weight of the dead character.
- *The party's size* is variable (a setting of the game's creator, four by default; the maintainer, 2026-12-21), and the
  creator gets a tool that scales fights and encounters to it and indicates their difficulty (part *Fights for four*).
- *The leader in fights:* fights stay as they are, each member acting on its own turn; the leader matters outside fights.
- *The rope* gives advantage on the climbing check.

**Parts** (the order they are built in; each is merged into `develop` on its own after the checks, and each starts with a
short plan of its details for the maintainer, as every engine item does):

- [x] The party itself — `feature/party` (merged 2026-12-21)
  *Goal:* four characters are one party the engine knows: who is in it, who leads, who joined and who left.
  *Design:* points 1, 8 and 9, and the answers on the leader and on inventories: the hero and the members up to the
  party's size (a setting, four by default; a script reads why one more can't join); a
  member who joins gets exactly the lowest experience of the hero's level; experience is divided evenly; the leader is the
  hero unless the player chooses another member (talk and checks are then that member's); every member keeps an inventory
  of their own with their own encumbrance, and items are handed from one to another in the party's windows.
  *Engine:* the party in `WorldState` (members, leader) replacing the companions' list; joining and leaving as today's
  events; the experience split; the member windows' bags and the hand-over. *Touch points:* `runtime/companions.rs`,
  `companion_ui.rs`, `progression.rs`, `inventory_ui.rs`, the script functions (`follow`, `is_companion`…: what stays,
  what is renamed), `status`. *Verify:* play tests for joining at the hero's level, the split, a leader chosen, an item
  handed over and the encumbrance it changes; a scripted run with pictures of the windows.
- [x] All four played in fights — `feature/party-fights` (merged 2026-12-21)
  *Goal:* the player plays every party member on its turn. *Design:* point 7; the members' AI is no longer used for the
  party (it stays for other allies). *Engine:* the turn's owner instead of "the hero" in `runtime/turns/` (movement,
  actions, spells, reactions, the action bar, the level-up choices of each member). *Verify:* a fight played through by
  autoplay with four members, each acting; the kept fights' tests.
- [x] Death in the party — `feature/party-death` (merged 2026-12-21)
  *Goal:* a dead member stays dead until someone brings them back. *Design:* the answer on death: the body is looted
  like any corpse and can be carried (its weight on the carrier); *Revivify* and *Raise Dead* work on it by the SRD; a
  temple's priest revives for a fee. *Engine:* a carried body is an item with the weight of the dead character (the
  maintainer, 2026-12-21), made when the body is picked up and laid down again as the body; *Content:* the temple's service at Brindle Cove's temple and the village chapel.
  *Verify:* a member killed, carried, revived by a spell and by the temple, in play tests and a scripted run.
- [x] Walking as a party — `feature/party-walk` (merged 2026-12-22)
  *Goal:* the party walks in a formation, or one member walks alone. *Design:* points 10, 12 and 13: the predefined
  formations (two columns, a wedge, a single file, a diamond) set the walking order only; a fight starts where everyone
  stands; a key or a click on a portrait switches to one member and back to the whole party. *Engine:* formation
  following in `runtime/companions.rs` / `movement.rs`, the single-member mode, the party's portraits on the HUD.
  *Verify:* scripted walks with pictures in each formation, through a door and along a pier; a member sent ahead alone.
- [x] The formation window — `feature/formation-window` (merged 2026-12-22)
  *Goal:* point 11 as written: buttons for the formations with their dot patterns, the grid with the portraits, two own
  formations edited by dragging, in the game's skin. *Engine:* a window in `runtime/` over the skin, the two own
  formations in the save. *Verify:* autoplay words for the window, pictures, a formation edited and walked.
- [x] Building the party — `feature/party-builder` (merged 2026-12-22)
  *Goal:* the step after the character creator. *Design:* points 3, 4 and 6: the ready-made characters offered, own
  members made by running the creator again, each of the two switchable by the game's creator in the settings.
  *Engine:* the step in `runtime/creator.rs`, two fields of `ProjectConfig` on their settings page, the editor's form.
  *Verify:* a new game with three ready-made members, one with an own member, and one with the step switched off.
- [x] The example's party — `feature/example-party` (merged 2026-12-22)
  *Goal:* the example plays as a party of four. *Design:* points 2, 5 and 15 and the answer on leaving: one ready-made
  character per class (twelve, the example's only: not in the starter library), each with a look, a few lines and their
  *Joined the party* / *Left the party* events; a member who leaves picks one of the game's taverns at random, says
  which, and waits there: scripted in the example (its *Left the party* event), so a creator sees how it is done and can
  script another behaviour; Dagny and Old Finn become ordinary villagers. *Content* throughout (characters, dialogs, scripts,
  German). *Verify:* each of the twelve joined and dismissed in a scripted run, found again in the tavern named.
- [x] Fights for four — `feature/party-balance` (merged 2026-12-22; three seeds a mix, not five)
  *Goal:* point 14: every fight of the example is fair for four, and a creator sees how hard a fight is for the party's
  size (the maintainer, 2026-12-21: "an algorithm to scale fights and encounters would be great so a game creator has a
  tool that indicates the difficulty"): the editor says an encounter's difficulty (the SRD's Low / Moderate / High, and
  beyond) for the game's party size and a level, and scales an encounter's numbers to a size on request. *Design:* the encounter measurements of
  `target/kept-pictures/encounter-levels/` made again with parties of four (several class mixes, five seeds each), the
  encounters' numbers changed until Low, Moderate and High mean what the SRD says. *Content.* *Verify:* the table of
  results kept beside the old one.
- [x] The rope — `feature/party-rope` (merged 2026-12-22)
  *Goal:* point 16: a member with a rope frees a comrade who fell into a shallow chasm. *Design:* 0.43.0's fall, save and
  climbing check stay; with a rope in a member's bag the comrade climbs out with advantage on the check (the maintainer,
  2026-12-21). *Verify:* a play test at the example's chasm.
- [x] Members are full characters — `feature/party-full` (merged 2026-12-23)
  *Goal:* the maintainer's playtest of 2026-12-22: "Companions should be full characters like the hero, the hero is only
  the overall leader". *Design:* whoever acts (`Game::actor()`: the member walked alone or leading, else the hero) casts
  its own spells, uses and unpacks its own things, wears a backpack, opens locks with its own tools, climbs, sits, gathers
  and jumps; a member keeps its conditions, hit dice, hunger and thirst and rests as the hero does (no healing by
  waiting); events, dialogs, scripts, shops and crafting read whoever set them off (`ActionCtx.subject`, `{speaker}`,
  `speaker()`), the hero when nobody did. *Verify:* the play tests `party_full`, `party_world`, `party_state`,
  `party_speaker`.

**What exists today** (a party of the story, not a system):
- Companions join by script: Dagny and Old Finn through `party_answer` (`follow(name)`, `set_class(name, class, level)`,
  `equip(name, item)`); `is_companion`, `stop_following`, `order(name, "follow" | "stay")`; the party menu and the
  companion windows (`open_companion`: class, level, gear).
- Party members with a class share the experience and level up with the hero (their choices wait in the level-up window).
- A character's events *Joined the party* / *Left the party* (whichever way it joins or leaves; not on loading), and
  `give_xp(amount, target)` / `xp(target)` / `xp_for_level(n)` for one member's experience (0.42; Dagny's *Joined the party*
  brings her to the hero's level with them).
- In a fight a member is played by the AI (its rules, among them the potion rule: drinking a healing potion when
  hurt); `turn ai NAME on|off` and `turn give` (items between the hero and a member) are the autoplay's words for it.
- Encounters' XP budgets (the SRD's Low / Moderate / High) are counted for the party's size.

## 0.45.0 — A firm base

The big refactor and clean-up before new creators arrive (the maintainer's request of 2026-12-22, in their words: "Big
refactor and cleanup. I want to revise the engines architecture, do a complete test and find weak spots and improve the
technical base. We should also find technical debt and work on these."). No new features for players or creators: what
they see should be the same game and the same editor, sturdier. *Learning* moved from 0.45.0 to 0.46.0 and *Shipping* from
0.46.0 to 0.47.0 for it.

**Compatibility:** not kept (*Compatibility until 1.0.0*): formats, settings and looks may change; what breaks is a **Breaking:** line in the CHANGELOG. A refactoring that needs no break makes none.

**How this release works.** The first three items find things and write them down; they change little code. Each ends with
a list the maintainer reads and decides on (what is mended in this release, what goes to the backlog, what is left as it
is). The later items are built from those decisions, so their *Design* blocks are filled in then. Engine and editor changes
are this release's whole point: the maintainer's go-ahead is given per list, not per line.

- [x] The architecture, revised — `feature/architecture-review`

  **Goal.** Know what the engine and the editor are today, against what `Documentation/architecture.md` says they are, and
  decide what their shape should be for 1.0.0.

  **Design.**
  - Read every crate against the architecture document and the workspace map: where a module does two jobs, where two
    modules do one, where the layers leak (the runtime reaching into drawing, the editor reaching into the runtime, `gfx`'s
    thread-local context), which decisions of the document no longer hold.
  - Known starting points: the hero and a party member are two kinds of thing (`Who::Player` beside `Who::Npc`, the
    hero's state on `WorldState`, a member's on its entity and on `Companion`: the cause of 0.44.0's "the cast menu shows
    the hero's spells"); `runtime/mod.rs` (6,640 lines), `studio/src/shell.rs` (7,118), `render/model.rs` (5,707),
    `runtime/creator.rs` (2,930); the editor's agent server working on whole projects where a caller means a few files
    (`compact_models`, `save_defs` writing every definitions file); the figure kit's scripts beside the editor.
  - The result is a written review (in `Documentation/architecture.md`, a section of its own while the release is built):
    each finding with what it costs today, the change proposed, its size and its risk; and a target picture of the
    architecture for 1.0.0.

  **Engine.** None in this item (reading and writing only).

  **Verify.** The maintainer has read the review and marked each finding: now, backlog, or leave.

  **So far (2026-12-24).** The review was written and its findings were worked off (*Technical debt* below). What they
  changed and decided is in `Documentation/architecture.md` §8 (*What the 0.45.0 review changed and decided*); each finding with what
  became of it, and the target picture, is in git history (`git show c7e47071:Documentation/architecture.md`).

- [~] The complete test — `feature/complete-test`

  **Goal.** Everything the engine and the editor can do, tried once on purpose, and a map of what no test covers.

  **Design.**
  - The example played from the title to its end by scripted runs with pictures looked at: every map, quest, shop, fight
    kind, the party's whole life (built, played, a member dead and raised, left and found again), every window and menu,
    every setting, save and load at each stage, the nine languages on screen.
  - The editor: every page, workshop, tool and command through the window's script, every agent tool through `mcp_smoke` /
    `mcp_build`, an export of each package kind run on its platform (Linux here, Windows under Proton by the maintainer,
    macOS on the test Mac).
  - A coverage map: each module of `Documentation/dev/workspace-map.md` with the tests that reach it, and the ones none
    reaches; the status fields, autoplay words and script words no test uses.
  - Long runs: hours of the world's clock in one session (memory, handles, frame times through `RUSTPG_PERF`), the stress
    project of `scripts/perf/stress.py`.
  - What it finds goes into the list of *Weak spots* below, each with how to reproduce it.

  **Engine.** Test hooks only where a thing can't be seen from a script (a `status` field, an autoplay word).

  **Verify.** The coverage map and the list of findings exist; the scripted playthrough is kept as a script that runs
  again (`scripts/`), so the next release can repeat it.

  **So far (2026-12-24).** Done: the playthrough (`scripts/playthrough/`), the editor walk (`scripts/editor-walk/`), both
  with their findings (G1 to G28, E1 to E21) and hooks (H1 to H8) mended, and the coverage map
  (`Documentation/dev/test-coverage.md`). Left: the long runs (`RUSTPG_PERF`, the stress project), and the exports for
  Windows and macOS run on their platforms (`Documentation/dev/complete-test-editor.md`, *Exports*).

  **The long runs (2026-12-25).** Debug build, RTX 4060 (Vulkan), off screen at 1280 x 720, without vsync, the machine
  shared (load 1 to 10). `scripts/perf/measure.sh` on the example, medians of three runs: first frame 2171 ms after the start
  (best 1589), idle 2.2 ms a frame, walking 2.0, a fight 3.9, the map change's worst frame 41.2 ms (2026-12-24: 1948 and
  1903, 2.1, 2.0 to 2.2, 3.3 to 3.5, 37 to 41). The stress project: first frame 3098 ms, idle 16.4, walking 17.4 (best runs 8.7
  and 8.5), a fight's first round 2.4 s for 30 fighters, map change worst 21.5 ms there and 64.3 back; its fight frame
  times are worth nothing, since the rats defeat the level 1 hero before the script's turn. Soak of the game (saves loaded,
  maps changed by the console, three fights a cycle): 22 and 44 minutes, no crash and no `error:` line, file handles 36
  and threads mostly 8 throughout, frame times not drifting. **Memory does not settle:** resident plus swapped grew by
  about 5 MB a minute (two-minute medians about 1.0 GB early, 1.2 to 1.3 GB late; on entering the forest 1358 MB in the first
  cycle, 1709 in the seventeenth), while what the game counts as held (textures, models, pictures) stayed the same from
  the second cycle on; the cause is found below. The editor without a window, `mcp_smoke` three times on one project:
  665 MB at the start, 2625 after the first pass, 1830 and 1850 after the others, 1.71 GB after 14 minutes idle (passes 2
  and 3 fail three checks each, expectedly: what pass 1 made is there already). Not found again: walking through a map's exit
  in the soak (maps were changed by the console).

  **The growing memory (2026-12-25).** The game itself holds nothing more: counted by a scratch allocator, the bytes of its
  own heap are the same at every visit of a map from the second cycle on (the village 600 MB, the shop 220), after 70 loads of the same
  save too. Two things grew. (1) Freed memory glibc kept: map changes alone left 4 to 5 MB behind each round of five
  maps, since glibc puts large blocks into its arenas after the first was freed, and had 30 arenas (one a loading
  thread). Mended: `sys::keep_memory_together` (blocks from 256 KB on by themselves, four arenas). (2) The NVIDIA driver
  (620.85.02) notes the time of every `vkQueueSubmit` and never lets go of it off screen: about 300 bytes a frame here, and 16 a submission in a
  bare Vulkan loop without wgpu or the engine. Not ours to mend; with a window, which presents its
  frames, it does not happen (measured 2026-12-26: the village in a window without the frame limit, seven minutes, 136,000
  frames: resident and swapped memory together 681 MB after 30 s, 684 after two minutes, 636 at the end; at 300 bytes a frame
  it would have grown by about 40 MB). Players are not affected; scripted runs off screen are. The soak again, 40 minutes, the same script: on
  entering the shop 773 MB in the second cycle and 891 in the fifteenth (before: 995 and 1216), the forest 1067 and 1189
  (1469 and 1705), the village 920 and 1060 (1290 and 1519); what the driver and the game hold (`heap_mb`) taken off, the shop 270 and
  271, the forest 225 and 231, the village 243 and 254.
  The price (debug build, three starts of each in turn): the first frame 0.1 to 0.35 s later, a frame in the village 3.6 to 3.9 ms instead of 3.4 to 3.7.

- [~] Weak spots — `feature/weak-spots`

  **Goal.** Find where the game or the editor breaks, hangs, loses data or says nothing when something is wrong.

  **Design.**
  - Bad data: every file kind (project, definitions, maps, saves, packs, models, pictures, sounds, scripts, translations)
    truncated, emptied, with a wrong version, with ids that name nothing: a plain message and carrying on, never a panic
    (the rule of CLAUDE.md's *Coding guide*); a fuzzing run over the readers.
  - Panics and exits: every `unwrap` / `expect` / index / `process::exit` in non-test code looked at (0.44.0 found a
    start error leaving the process with the window open: a segmentation fault); threads that can die silently.
  - State that is lost: what a save does not keep (0.44.0: a member's conditions and temporary hit points are gone on
    every map change), what an undo in the editor does not bring back, what a crash of the editor loses.
  - The edges of the rules: fights that cannot end (a regenerating troll ran 1,000 rounds, archers fleeing out of reach
    break a fight off), a monster spawned on a tile it can't leave, zones that share a rectangle.
  - The open rough spots gathered in the *Backlog* and in `Documentation/architecture.md`'s *Known gaps*, each tried again:
    still true, or gone.
  - Each weak spot is written down with its cause and mended in this item when it is small; a larger one becomes an item
    of its own below, with the maintainer's word.

  **Engine.** The mends, as they are decided.

  **Verify.** A test for each mended spot that fails without the mend.

  **So far (2026-12-24).** The complete test's findings are mended. Mended since (2026-12-24): nothing is left beside a file
  that couldn't be written (`sys::write`), the *Generate art* key's file is private from the start, *Keep* keeps every kind,
  typing a save's name replaces the one offered, a packed game's window title,
  the saves of play-tests kept outside the `.rpgproject` file (the maintainer's decision: a folder of the project's own in the user's data place, `playsaves.rs`), the title screen's events after a *Wait*, the
  manual on a member's temporary hit points, the ids on the character workshop's figure cards, the scroll hint of an item's
  description that lay on the scroll bar. The maintainer's choices of 2026-12-24, mended the same day: *Warding Bond* ends as
  the SRD 5.2.1 says, *Polymorph* gives temporary hit points, the rogue's *Steady Aim*, *Fast Hands* and *Second-Story Work*
  are played out (and events ask for a feature: *Has feature*, `has_feature`), what the title screen can't play is skipped
  with a message and listed in the manual, an hour's rest runs conditions and spells down, a script's `prepare_spell` doesn't
  count the always prepared spells. Left as it is (the maintainer, 2026-12-24): the editor's map view draws with
  the device's default graphics options, so a map looks the same for every creator. Mended (2026-12-25): a scene's next line no longer waits for a route the scene doesn't wait for;
  in a fight a move route's waits, jumps and clips take the rounds' time as its steps do; what a new game, a load and a map
  change clear is one table (`Documentation/architecture.md` §4) with its faults mended (a load in a fight, areas and windows left open);
  furniture facing up after a script's `place()`; every place that lets hours pass runs down what lasts (`Game::pass_hours`);
  `change_shape`'s `keep_hp` false is described as it works; the script API's version is 0.45;
  a quest's marker hangs over its target (`runtime/markers.rs`); a spell's rounds are counted on its caster's turns
  (`rounds_run`: Shield ends as the next turn begins, a minute is ten rounds, *until the end of your next turn* through that
  turn); a moment's incapacity, passing out from a poison and a ritual end a concentration; what is dropped lands in front, or
  on a free tile beside; `duplicate_def` and `delete_def` mark the project changed; the texts of `damage_around`,
  `damage_area` and `walk_to`; the editor script's `windowshot` gives up after five seconds instead of waiting for ever.
  Mended (2026-12-25): what lasts a round says whether it ends at the start or the end of the turn of the one who did it, or of
  the one who has it (`LastsUntil`: spell parts, stat blocks, class effects), class features and monsters' actions count their
  rounds as spells do, *Intimidating Presence* and a rage last as the SRD 5.2.1 says, and `approach` says that it goes through walls.
  Mended (2026-12-26): what a failed save does and what ends it (`Aftermath`: repeated and second saves, escapes, damage, the end
  of the one who did it) for monsters and class features, a rage kept by a foe's save or a bonus action, the spells that act as
  they are cast, the one-round effects of nine spells and *Stunning Strike*. Left (each needs a system of its own): a ghost's
  possession, a kraken's swallowing, an aboleth's command over the charmed, webs and ropes that can be cut, whirlwinds that carry
  their victims (and a gelatinous cube that carries its own). Mended (2026-12-26): what ends an effect and whom it takes by the
  SRD 5.2.1 (*Help* shakes a sleeper awake, *Flaming Sphere* rolls, three of a kind for *Flesh to Stone*, what ends a rage, the
  gazes of basilisk and medusa, hit effects with an end, a size or only at 0 hit points, one thing a turn after *Abjure Foes*).
  Mended (2026-12-25): charges that ask for their run, no spells while raging, *Mindless* and *Persistent Rage*, *Heat Metal*'s save and the
  weapon let go, the cloaker's shared damage, hit point maximum lost to a poison, *Flesh to Stone* for good.
  Mended (2026-12-25): the hit point maximum that drained life, *Harm* and a mummy's curse take (`MaxHpLoss`, `runtime/max_hp.rs`), and
  the fight log, which says the damage taken instead of the damage rolled.
  Mended (2026-12-25): whom a vampire's *Bite* and a succubus's *Draining Kiss* take and what the bite gives back (`TargetState`,
  `StatAction.drains`), *Uncanny Dodge* on the whole hit, no failed death save without damage.
  Mended (2026-12-26): what belongs to a monster's *Multiattack* (`StatBlock.multiattack_of`, `turns/multi.rs`), the vampire's *Charm*,
  charms and dominations that end or are saved against again when hurt, two damage types of a spell as one hit, *Superior Hunter's
  Defense* as Resistance to a type.
  Mended (2026-12-26): concentration that holds nobody any more, damage taken by temporary hit points, the AI's choice among equal attacks,
  the levels of monsters' spells, one more target for a higher slot, what was named in a Multiattack and not built (roper, copper and gold
  dragons, clay golem) and the vampire's *Beguile*. Left: a rust monster's *Antennae* (an item has no wear of its own).
  Open, found since (the grouping is a proposal):

  *Mended with the rest of A4 (2026-12-24):* a fall outside a fight hurts a party member too, and poison outside fights counts a
  member's resistances once.

  *Choices for the maintainer:* none left.

- [~] Technical debt — `feature/tech-debt` (several branches: one per decided part)

  **Goal.** Pay what the reviews found: the code easier to change, the same behaviour.

  **Design.** Filled in from the three lists above once the maintainer has marked them. Expected parts:
  - **One kind of character.** The hero becomes a party member like the others, the overall leader only: one place for a
    character's bag, gear, spells, conditions, rests and saves; "who acts" asked in one function. The gaps the audit of
    2026-12-22 listed (checks, light, ladders and furniture, rests and hit dice, event conditions and script functions
    with a target, shops and crafting) close with it.
  - **Large files split** by what they do (`runtime/mod.rs`, `shell.rs`, `render/model.rs`, `creator.rs`), no behaviour
    changed, the workspace map kept true.
  - **Dead and doubled code** removed: what nothing calls, helpers written twice, settings nothing reads, assets nothing
    uses (the editor's own clean-up run on the example and the starter library).
  - **Dependencies** brought up to date together (egui and wgpu by hand, as AGENTS.md says), the Rust toolchain's pin
    raised.
  - **The tools around the code:** the checks before merging as one script in the repository (today a session's own
    `gate-run.sh`), the test run's time (which tests are slow, which can share a start), CI's minutes, the figure kit's
    build and apply as one command that says what it would change before it does.
  - **Documents kept true and short:** CLAUDE.md, AGENTS.md, the architecture document and the manual read against the
    code once; what repeats is said in one place.

  **Engine.** Refactorings; a format changes only where the review decided it (then a **Breaking:** line).

  **Verify.** The whole test suite and the scripted playthrough of *The complete test* pass before and after each part;
  the kept pictures do not change; frame times and loading times measured with `scripts/perf/measure.sh` before and after.

  **So far (2026-12-24).** Of the review's findings A1 to A24 are done (A5, A6 and A23 with the
  save's new layout were the one format break);
  the screens have one order and four rules (A11). A26 is closed by measurement
  (2026-12-25: a one-line change to the engine builds the workspace in 17 s, a split would save under a third at best: one crate stays). A25 is closed (2026-12-26): the architecture document says what is true today, its measurements are
  in `Documentation/dev/measurements.md`, and a test finds a name in it that the code no longer has. Mended (2026-12-24): doc comments that carried a neighbour's sentence, the doubled one in the architecture document,
  what the engine's fingerprint counts (`gfx`, the `.ron` files), the test
  `project_files_are_written_whole` with any test module, `Workspace::new_def` marks the project changed itself, `food_tests`
  stands with what it tests, `Models`' maps are private to `loading.rs` (A15), `plugins::install`, `install_from` and `remove`
  live in `crates/content`, the character creator's rules have unit tests (`runtime/creator/tests.rs`), the tests refuse a
  save with fields nothing reads (`RUSTPG_STRICT_SAVES`), and `RUSTPG_OFFSCREEN` runs the editor without a window too. Mended (2026-12-25): `execute` is split by the actions' groups
  (`runtime/execute/`), `Blow::by_player` and `by_npc` are gone; `Game::new` and `Game::update` stay as long as they are (the maintainer's
  decision). Left as
  they are (the maintainer, 2026-12-24): the shaders repeat `VertexOutput`; `StructureDef::capture` and `place` stay in the
  engine. Also noted (the grouping is a proposal):

  *Decided by the maintainer and built (2026-12-26):* `pass_time(hours)`, the music in a save, no proficiencies every hero of the
  example has, the creator's taken picks grey and its unspent points said, Polymorph's beast chosen by the caster, the wizard's gold
  by the SRD, nothing given twice by class and background, picking pockets (Fast Hands, `runtime/pickpocket.rs`), the AI's thieves' tools,
  the tests of every action, function and field in CI. *The maintainer on them (2026-12-25):* the wizard's gold stays the whole kit
  plus 5 gp (or 55 gp alone); Polymorph's window stays the beasts the party knows; whoever catches the hero at their pocket reacts
  and thinks less of the hero (the personal standing falls), witnesses don't count (built 2026-12-25: the line over the head is the
  engine's, the standing is content, `friend_<name>` -15 by the villagers' `pocket_caught()`); foes with class features are an item of 0.46.0.
  *Left open for picking pockets:* shops' goods.
  *The ninth batch of SRD findings (2026-12-26):* line breaths and other areas by their texts, whom and how many a spell takes, *Slow* whole, areas on
  empty ground; content tests compare every library text with its data (`crates/editor-core/tests/content.rs`: areas, creature types, numbers of
  targets), and `AREAS_NOT_BUILT` there lists the areas no action does yet (20 since the tenth batch: death bursts, auras; one since *What happens around a creature*).
  *The tenth batch (2026-12-26):* whom a monster's action takes (enemies, creature types), pushes and the kraken's throw, three missing actions, and twenty
  spells by their whole texts (*Confusion*'s table, higher maximums, escapes, areas that move, grow and hide); two more content tests compare texts and data.
  *The eleventh batch (2026-12-26):* whom a caster sees and *other than you*, areas entered by a push, everything a higher slot changes, kill clauses, the healer
  that walks to whoever is down and the road cleared of a foe that fled; `a_higher_slot_does_what_the_spells_text_says` compares every such text with its data.
  *The twelfth batch (2026-12-26):* the small missing features the maintainer approved that day (*Command*'s words, leaps, later damage, a wall that breaks,
  *Arcane Hand*, curses, legendary spells, *Divine Aid*, rust, ink, whirlwinds) and instant areas on empty ground; swallowing and possession are not built, by
  the maintainer's word, and the areas of `AREAS_NOT_BUILT` (19) wait for 0.46.0.
  *The thirteenth batch (2026-12-27, in 0.46.0):* what the twelfth left as rule errors is mended: castings that add up and reasserting, *Remove Curse* on curses
  that are spells or touches, the way of a readied spell and of a wand, *Hex*'s ability, a *Wall of Ice* against spells and the AI, *Command*'s window, the
  AI's *Bless*, *Sanctuary* and *Invisibility*, the flight of a leap. *Open:* an aboleth's mucus and lycanthropy are text; *Sanctuary* asks no save of a
  spell aimed at its bearer; *Hex* can't be moved to a new creature when its target falls; readying a spell doesn't count as the turn's one slot.
  *Built on the maintainer's request of 2026-12-25:* a kill by the party lowers the standing with the victim's faction by 1, by 5 with a
  witness (`Game::kill_costs_standing`, `ProjectConfig::kill_standing` and `kill_standing_seen`); *the maintainer on it (2026-12-25):* approved, with a switch per faction
  (`Faction::kills_dont_matter`, on for the example's `wild` and `monsters`), and nothing said at -100, where nothing more is lost.

  *Moved (the maintainer, 2026-12-24):* `scripts/art/kit/kitlib.py` still says "rustpg2d figure kit", and 853 built models
  carry it: the name changes with the kit's full build, which is an item of 0.46.0 (after the cloth). The review of the
  kit's build system was done in this release (2026-12-24: a report at a build's end, `--jobs`, a failing worker ends the
  build and is named, two holes in the manifest closed; a full build takes about 28 minutes).

  *Choices for the maintainer:*
  - The ground materials' pictures are decoded at every start.

  *The first ten of the coverage map's twenty tests are written (2026-12-25;* `Documentation/dev/test-coverage.md` *names
  them).* Nothing used, before and after: script functions 120 and 0 of 312, `status` fields 68 and 0 of 220, actions 37
  and 0 of 120, conditions 13 (still) of 31, triggers 4 and 3 of 21; files of 200 and more lines nothing names 10 and 3.
  The two faults they found are mended (*Weak spots*, 2026-12-25): the quest marker beside its target, the spell of a round
  that held a round too long.

## 0.46.0 — More beautiful

What the player looks at longest, made more beautiful (the maintainer's request of 2026-12-24, in their words: "I want
to make things more beautiful. The robes, skirts, cloaks and dresses still look strange when people move. The cloth
simulation has to get much better. Buildings revised: The buildings in the game are too straight and sterile. I'd like
more variety on wall textures and a more natural look to the buildings. The fantasy look isn't distinctive enough yet").
*Learning* moved from 0.46.0 to 0.47.0 and *Shipping* from 0.47.0 to 0.48.0 for it, so the tutorials' pictures show the
look that stays.

**Compatibility:** not kept (*Compatibility until 1.0.0*): formats, settings and looks may change; what breaks is a **Breaking:** line in the CHANGELOG.

**How this release works.** Each item begins with a look study the maintainer sees and chooses from (pictures and short
clips of the same figures and the same street, before and after, two or three ways side by side); its *Design* block is
filled in from that choice, and only then is it built.

- [x] Cloth that moves well — `feature/cloth` (2026-12-26)

  The maintainer chose way B of the look study: skirts and cloaks are simulated as sheets of points laid over the mesh when a
  model loads (`render/cloth.rs`), and every figure is drawn smoothly between its 12 poses a second (`render/moving.rs`); how both work is in
  `Documentation/architecture.md`, how a creator's own model takes part in the manual's `06-characters.md`. Mended against the study's B: the
  bulge under the belt, hems riding up in blows, the boot through a running cloak, inward normals (turned round when a skirt loads).

  What it left for the kit's rebuild (whole thighs under the skirts, the belt over the skirt, the cloak's shoulder piece) is built there.
  **Mended after the rebuild (2026-12-26):** a robe divided between the legs from the front (the sheet's colliders were half as thick
  as the new thighs, and nothing spanned the gap), and a runner's elbow or a bent archer's seat came through a cloak.
  **Still to be seen:** a runner's heel through the lower cloak or robe for a moment; now and then a little of the sleeve at a
  running woman's or dwarf's shoulder.

- [x] The figure kit built again — `feature/kit-rebuild` (after *Cloth that moves well*)

  **Built (2026-12-26).** One full build and apply. Long skirts keep whole legs (thighs in the skirt's colour, drawn in
  within the cloth's rods), the belt is a band of its own over the skirt, the cap of a cloak's shoulders follows the arm;
  the inward normals of skirts are turned in the kit; the smoothing key has the file's name (`brute.glb` no longer says
  `troll`), one `maker.py`, cache keys from what the scripts import, files written whole, the tools' versions in
  `manifest.json`, `build.py --check` in the runbook for releases, `bodystudy/` removed. Not done: a cache for the mesh
  bodies (nothing cheap rules out a stale figure); the orc heads' and voxel study's scripts stay, since they are used.
  What was still to be seen then, an arm through a cloak and a robe dividing between the legs, is mended in the engine
  (*Cloth that moves well*, above).

  **Goal.** Every figure, garment and clip of the kit built again in one run, once the cloth work has changed what the
  kit makes (the maintainer's decision of 2026-12-24: one full build, after the cloth, not one for the name alone).

  **Design.**
  - **Before it:** the review of the kit's build system (0.45.0) is done and its improvements are in: what makes a
    rebuild repeatable, what is rebuilt, one command with a report at its end, the runbook.
  - **With it:** the changes the review kept for a full build, the maker's note in the built models ("rustpg2d figure
    kit" becomes the present name), and whatever the cloth item needs built into the models and clips.
  - **Kept for it by the review (2026-12-24),** since each changes built bytes or cache keys: the smoothing's cache key
    with the file's name in it (`brute.glb` is a stale file today: its node is still named `troll`); one maker constant
    in a module of its own, the rig's note changed with it; the cache keys' source lists taken from what a script
    imports (`bodies.py`, `clips.py`, `creatures.py`, `face.py`, `figure.py` and numpy's version are missing from one or
    both today); `kitlib`'s files written whole; Blender's version out of the smoothed files' own note.
  - **To decide when it starts:** a cache for the mesh bodies (27 of the build's 28 minutes, no cache today; the risk is
    a stale figure); building only the bodies named; Blender's and numpy's versions in the manifest; `build.py --check`
    as a step of every release (the test never checks that the sources make the files); the orc-head and voxel-study
    code and `bodystudy/` retired.
  - **After it:** the dry run says no asset differs, the kit's test passes, contact sheets of every figure before and
    after looked at, the example's list and the starter library's history written again.

  **Engine.** None expected (scripts in `scripts/art/kit/`).

  **Verify.** The runbook's checks; the playthrough; the pictures the maintainer has seen.

- [x] Buildings revised — `feature/buildings-revised` (a look study first)

  **The maintainer chose (2026-12-26):** walls and roofs uneven as the study's *strong* walls are (the maintainer's second
  word, after *just a bit*: as in the study's pictures of the strong mixed materials); **two styles, A and C, both in the engine and the starter library, and the creator
  chooses** (the maintainer, on second thought: A's crooked overhanging storeys and dormers, C's heavy stone and timber with
  turrets; a building's definition names its style, so a place can be all of one or mixed; B's swept roofs are not taken);
  both with the study's 34 materials mixed strongly on the walls; the example shows them: **A in the village (Emberbrook),
  C in the port town (Brindle Cove)**;
  materials painted into the walls' pictures; higher walls, with the second storeys they need to hold up; scatter (ivy, stains, clutter) by a rule;
  the six to eight optional models are made.

  **The study (2026-12-26).** Why it reads as sterile: every building is a box of
  flat faces with straight edges, a wall has one clean picture, the timber is painted on, and copies of a house are the
  same model. Prototyped in the game's own drawing (the branch `worktree-agent-a9415ae68cfcfcd3f`, not merged; off unless
  `RUSTPG_STUDY` names a file): natural walls subtle (hardly seen) and strong (old houses, no two alike), strong with 34
  script-painted materials mixed on a wall (the largest step among the walls), and three directions: A crooked overhanging
  storeys with dormers, B swept roofs with crossed gables, C heavy stone and timber with turrets (dark at night). Higher
  walls alone look worse (more bare wall); they pay with a second storey. The study recommends natural walls with mixed
  materials everywhere and the directions as styles of places (Emberbrook A, the elves B, single pieces of C). What it
  costs is entering a town, not drawing it: with a model and pictures per house Brindle Cove's longest frame on entering
  went from 92 ms to 0.7 to 1 s and its models' graphics memory from 293 MB to about 800: a real build shares pictures
  between houses and makes shapes on the loading threads (an estimate, not tried). To choose: how uneven; which direction
  or a style per place; the materials as painted or a second pass; higher walls only with second storeys; things before
  walls by a scatter rule or by hand; six to eight optional models (credits only on the maintainer's word). Sheets and the
  two documents: `target/kept-pictures/buildings-study/` (on the maintainer's machine, not in git).

  **Built (2026-12-26).** Natural walls for every building (a house without a style too; *How uneven* 0 keeps it straight), a
  model for each place, made on the loading threads; styles as definitions (`defs/building_styles.ron`) with *Crooked storeys*
  (Emberbrook) and *Heavy stone and timber* (Brindle Cove) in the library; 30 of the study's 34 painted materials (the four
  painted sign boards belonged to B); scatter sets that stand against walls; bay windows, dormers, turrets, porches,
  buttresses, shutters and crooked chimneys as shapes the engine builds, a lean-to as a building prop. No model was
  generated.

  **Goal.** Buildings that look built by hand in a fantasy world, not drawn with a ruler: walls that are not perfectly
  straight and clean, many more wall surfaces, and shapes and details that make a village, a port and a tower
  unmistakably this world's.

  **Design.** After the study. What it has to look at:
  - **What is there:** how walls, roofs, doors and windows are made today (`render/scene3d/`, the building shapes, the
    materials), and why they read as sterile: flat faces, one texture per wall repeated, right angles everywhere, no
    wear.
  - **More natural walls:** slight leaning and bulging, uneven edges and corners, timber frames that are not parallel,
    stones standing out of plaster, sagging roof ridges, foundations of rough stone, each varied per building from its
    place so that two houses of one kind differ and a house looks the same every time it is drawn.
  - **More wall textures:** a list of new materials (several plasters and limewashes, timber frame with different
    infills, brick, rough and cut stone, wood boards and shingles, daub, weathered and mossy and soot-stained variants)
    and how one wall mixes them (a stone base under plaster, patches, stains under windows and eaves).
  - **A distinctive fantasy look:** two or three directions shown on the same street, with reference boards made by us
    (no existing game's buildings copied): for example crooked and overhanging storeys, steep and curved roofs, carved
    beams and painted signs, towers and chimneys out of true, a style per place (Emberbrook, Brindle Cove, the wizard's
    tower, the elves').
  - **Details that break the lines:** ivy and vines, lean-tos, buttresses, dormers, shutters, lanterns, wood piles,
    barrels under the eaves, as parts of a building's definition or as props placed by a scatter rule.
  - **Where the art comes from:** what the engine can vary by itself, what needs new painted materials, what needs
    models (Meshy stays a tool with the maintainer's word on the credits).
  - **The editor:** how a creator chooses a style and how much unevenness, with a preview, and what happens to
    buildings already on maps.

  **Engine.** Named by the study (building shapes and materials in `render/scene3d/` and the definitions; approved in
  direction with this item, the details with the study's choice).

  **Verify.** The example's places before and after, by day and at night, in pictures the maintainer has seen;
  interiors and their walls still fit their outsides, doors and windows still sit in their walls, mounted signs and
  lamps still hang right; the walk through every map of the playthrough passes; frame and loading times before and
  after; the kept pictures blessed only after the maintainer has seen them.

- [x] Left from *A firm base* — `feature/firm-base-rest` (the maintainer, 2026-12-24: into this version, not the backlog)

  **Goal.** The things 0.45.0 decided but did not build.

  **Design.**
  - **The ground materials' pictures are decoded once, not at every start** (about 125 ms of the 1.9 s to the first
    frame on the example, measured 2026-12-24): kept decoded beside the other pictures the game keeps between starts,
    made again when a material's file changes. Done together with whatever loading work the buildings' new materials
    bring (*Buildings revised* adds many).
  - **The other ten tests of the coverage map** (`Documentation/dev/test-coverage.md` proposes twenty, ordered by how
    much untested code each reaches; 0.45.0 wrote the first ten, 2026-12-25): numbers 11 to 20, and the map made again
    (`scripts/coverage/map.py`).
  - **Foes with class features** (the maintainer, 2026-12-25): a character who is no party member can be given a
    class's features (a bandit rogue with Cunning Action and Fast Hands, a hostile cleric who turns undead), and the
    fights' AI uses them as it uses a monster's actions. Today only party members have a class's features; a monster's
    stat block names its own actions. The difficulty the editor says for an encounter counts them.

  **Engine.** The materials' cache (`render/`, approved with this item); the class features of a character outside the
  party (`runtime/turns/features.rs`, the AI's choice of them; approved with this item); the tests change nothing.

  **Verify.** Loading times before and after with `scripts/perf/measure.sh` on the example and the stress project, cold
  and warm; the new tests pass and the coverage map names what they reach; a fight against a foe with a class, played by the AI, in a play test (it uses
  its features, the log names them).

  **Built (2026-12-27).**
  - *The ground materials:* what the game keeps is each picture's average colour, not the decoded picture (`render/keptground.rs`): the
    pictures were decoded at a start for nothing else, the atlas of the map that is entered reads the few it needs. Kept decoded they
    would take 60 to 160 MB on disk. A picture that is new or whose file changed is decoded again. The step takes 1 ms instead of 168 on the example and 204 on the
    stress project, from the second start on (`Documentation/dev/measurements.md`).
  - *The second ten tests* are written (the list in `Documentation/dev/test-coverage.md` names each) and the map is made again. What they
    found is mended: a table was refused right below the feet and beside another piece, two things placed within a second were one step
    of the history, a room of thick walls set to *Closed* kept its doorway.
  - *Foes with a class:* a character outside the party with a **Class** and a **Level** has that class's features, uses and spells,
    and the AI plays them beside its stat block's actions; armour class, hit points, saves and attacks stay the stat block's. The difficulty
    counts the class as a creature of a challenge rating of a quarter of its level. Left to party members: class actions
    made by a script, *Wild Shape*, and picking pockets; a foe has no racial traits. No foe of the example has a class yet (the maintainer's choice, since it makes that fight harder), and the experience
    a foe gives is its stat block's alone.
  - *Beside them:* five places of the editor that took a file written again at once with as many bytes for unchanged look closer now
    (`editor-core/src/filestamp.rs`).

- [x] Everyone can fight or flee — `feature/commoners` (the maintainer, 2026-12-25)

  **Goal.** Every person of the game is somebody by the rules: an average commoner with a stat block and hit points
  unless their definition says more. Whoever turns hostile to the heroes (a faction's standing fallen, a pocket picked once
  too often, a script) fights or flees, instead of standing there.

  **Design.**
  - **A stat block for everyone:** a character without one gets the SRD 5.2.1 *Commoner*'s (10 in every ability, 4 hit
    points, a club), in the library and the example as content; the editor's check names a character that has none, and
    a new character starts with the commoner's. Six of the example's 85 characters have none today (2026-12-25).
  - **Fight or flee:** a person's definition says which (*Fights*, *Flees*, *Flees when hurt*; a commoner flees by
    default, a guard fights). One who flees runs from the heroes by the fight's rules (Dash, Disengage when beside one),
    leaves the map at an exit or its edge when it gets there, and is back later, still hostile or calmed down as the
    standing says. One who fights uses what the stat block gives.
  - **Never by accident** (the maintainer, 2026-12-25): a friendly being is attacked only when the player chooses it
    on purpose (an attack of its own in the right-click menu, or a held key, with a question the first time: *Attack
    Tomas? The village will not forgive it.*), never by a plain click, a spell's area laid over friends without a
    warning, or a companion's AI. The other way is the being's own: it attacks by itself when the standing has fallen far
    enough, or a script says so.
  - **What follows it:** a killed villager stays dead (their shop closes), the faction's standing falls as the kills
    rule of 0.45.0 says, and the watch comes when one of its own faction calls. **A quest whose giver dies is
    cancelled** (the maintainer, 2026-12-25): it leaves the journal's open quests with a line saying why, its steps no
    longer count, and a quest that needs it cannot be begun; the editor's check tells a creator which quests hang on
    someone who can die (a quest may be marked to go on without its giver).
  - First: look what the fights' AI does today with a hostile character that has no stat block or no attack, and what
    *Morale* / fleeing the engine already has.

  **Engine.** The fleeing choice of the fights' AI and a definition's field for it (approved with this item); the stat
  blocks are content.

  **Verify.** A play test: a villager turned hostile flees to the map's edge and is gone, a guard fights, both have hit
  points and can be killed; a plain click on a friend never attacks, the chosen attack asks first; a quest is cancelled
  when its giver dies and the journal says so; the library's and the example's check that every character has a stat block; a scripted run
  in the village with a picture.

  **Decided while building** (2026-12-26). `CharacterDef::nerve` (*When it turns hostile*) is *Fights*, *Flees* or *Flees when hurt*;
  an older definition fights, a new character flees. Attacked or turned by an event, one is hostile for 24 hours of the world, then the
  standing decides again; one who fled is back after 8 hours, out of the party's sight. The key T asks about the friend pointed at or faced; in a
  fight every attack, spell, class action or area of the player's that would strike a friend asks. One who would run and has no quarrel
  with the party stays outside fights as the bystanders of 0.45.0 did. A cancelled quest stays in the journal, faded, with the reason;
  `QuestDef::goes_on_without_giver` keeps one open. Children and the farm's animals have a stat block but take no part in
  fights: nothing harms them (the maintainer may want it otherwise).

- [x] What happens around a creature — `feature/bursts-and-auras` (the maintainer, 2026-12-26; built 2026-12-27)

  **Goal.** The SRD 5.2.1 traits that act on whoever is near a creature, which the batches of 0.45.0 left as one piece of
  engine work: death bursts (the four mephits, the magmin, the balor's *Death Throes*), auras and stenches, and the other
  areas the content test lists by name in `AREAS_NOT_BUILT` (20 on 2026-12-26).

  **Design.** A trait of a stat block with an area and what it does (a save, damage, a condition), and when: as the
  creature dies, at the start or end of a turn of whoever is in it, or as someone enters it. Set in the library as content;
  the editor's form shows it like an action. The fights' AI knows its own aura (it goes near) and a foe's (the party's AI
  keeps the weak away). Not part of it (the maintainer, 2026-12-26): swallowing and real possession are not built.

  **Engine.** The trait and its three moments in `runtime/turns/` (approved with this item).

  **Verify.** `AREAS_NOT_BUILT` is empty or names only what is not a trait of this kind; a play test per moment (a mephit
  bursts, a stench at a turn's start, an aura entered); a picture of each in a fight.

  **Built** (2026-12-27). `StatBlock::auras` (*Bursts and auras*): when it acts (`AuraWhen`: it dies, its own turn ends, another's turn starts or ends
  there, another comes in), what it does (a `StatAction`), and four marks (not while incapacitated, its Reaction, difficult ground, gives allies
  heart); `runtime/turns/auras.rs`. Twenty on eighteen creatures of the starter library, compared with their texts by the test
  `what_happens_around_a_creature_is_as_its_text_says`; also a darkmantle's darkness, a tarrasque's shaking and the legendary actions it lacked.
  Auras act in fights only; a creature on the party's side acts by its text like a monster's; the 24 hours of immunity are the fight.
  *Not built:* swallowing and possession (decided); a rust monster's *Destroy Metal* (a thing nobody holds; the one left in `AREAS_NOT_BUILT`); what starts
  burning (the engine has no *Burning* hazard), a fire elemental's *Fire Form*, a shrieker's *Shriek*, an aboleth's victim drying out.

- [x] The spells the library lacks — `feature/missing-spells` (the maintainer, 2026-12-26)

  *Mending*, and the spells monsters cast that the starter library has no definition for (Thaumaturgy, Disguise Self, Geas
  and the others the twelfth SRD batch listed), built as content by the SRD 5.2.1's texts; what a spell needs that the
  engine can't do is proposed first.

  **Built (2026-12-27).** All of the SRD's 104 spells without a definition were looked at, not only those a stat block names: 54 are in the library and the example (289 of
  339), most by a function in `library.rhai`; icons and looks by `scripts/art/spells/make.py`; monsters, classes, traits and magic items that name one cast it.
  Small engine pieces: the spell part `Mend`, a check on `Repeat`, creature types on `Shape`, nine buffs, *Use a thing from afar*, `near`, `use_thing`, `reveal_map`, `spell_dc`.
  *Not built:* 50, with the reason for each in the manual's `19-srd-rules.md` (water, a map changed in play, wards that wait, other planes, second bodies, riding).

- [x] The playtest's three additions, and the thirteenth SRD batch — `feature/srd-batch-13` (2026-12-27)

  *Cannot die* on a character with the event *Would have died* (`runtime/undying.rs`) and *Send home* (`runtime/waiting.rs`), on which the example's elder is built
  again; the bed's and *Make camp*'s question when no long rest is possible (`Game::ask_sleep`); a building's doors set into its wall with a reveal
  (`building/doorway.rs`), the *Arched front door* made to match. The rules of the batch: 0.45.0's list above.

- [x] Buildings: roofs of their own and signs — `bugfix/building-roofs` (the maintainer's choices, 2026-12-26)

  A building keeps the roof its definition names and the style picks one only where none is named (*Red-roofed house* red
  again, the chapel's slate); shop signs hang at the edge of an overhanging storey, not under it. Kept as they are: a
  building without a style is uneven (*How uneven* 0 is the straight box); the script-made turret, lean-to and ivy (no
  Meshy credits until the maintainer has seen them in play). Cloth, kept: the hero and the 10 nearest move finely; a
  sitter's lap waits for the playtest.

  **Built (2026-12-26).** A building's *Roof* picture wins over its style's roofs, an empty one takes them (*Leaves out of its
  style* lost *Roof*, which this makes needless); red clay on the red houses and cottage, the port's inn and villa,
  slate on the chapel, the tavern's hall, the blue town house, the towers, the lighthouse and the port's temple, guild hall and
  harbour office, shingles on the chandlery and the shipwright's, thatch on the thatched ones and the dock tavern; the stone houses,
  the brick shop and the port's rows name none and take the style's mix. What hangs on a house is drawn as far out as the
  wall stands there (`building/hung.rs`, `Assets::hung_feet`), its place on the map unchanged. Halvar's house shows one door (the
  playtest's finding): its lock is the new library prop *Arched front door* (`scripts/art/props/house_doors.py`), which covers the
  door the house draws.

- [x] The fifteenth SRD batch — `feature/srd-batch-15` (the maintainer's choices, 2026-12-27)

  Freed undead turn on their maker, *Banishment* takes its target out of the world, *Hunter's Mark* moves on, what the ring, the cloak and the dust of
  invisibility say, readying as casting, the experience of a foe with a class, whom an aura spares, the *Burning* hazard, a bolt's number at its landing;
  a drawn *Wall of Ice*, a foe with a class and a creature with an aura in the example.

  **Built (2026-12-27).** `Buff::Burning` and `Buff::Quarry`, the spell part `NoReturn`, `Again.same_turn`, five fields of `MagicItem` (`use_minutes`, `use_feet`,
  `use_charges`, `use_worn`, `use_ends_free`); `Game::xp_of` and the difficulty share `encounter::class_part`; what a bolt does to its target is held until it lands
  (`combat.rs` `shot_lands`). The auras' data did not change: each spares whom its text spares, and a text that says *each creature* takes the party too.
  *Not built:* burning objects (only creatures burn), Counterspell against a spell being readied.

## 0.47.0 — Creators' tools

What a creator needs to make creatures and buildings of their own inside the editor, without Blender and without the
figure kit's scripts (the maintainer's request of 2026-12-28, in their words: "Creature studio in the editor: I want to
implement a workflow to import, edit and animate rigged meshes and kit figures (and their parts) in the editor with a
comprehensive 3D editor and an animation editor to create new animations. Non rectangular houses and house improvements:
the creation and editing of houses revamped to be easier and allow houses that are not rectangular. New building props
like castle ruins"). *Learning* moved from 0.47.0 to 0.98.0 and *Shipping* from 0.48.0 to 0.99.0 for it: they are the
last two steps before 1.0.0, and the numbers between are free for what comes before them.

**Compatibility:** not kept (*Compatibility until 1.0.0*): formats, settings and looks may change; what breaks is a **Breaking:** line in the CHANGELOG.

**How this release works.** Each item begins with a short plan the maintainer sees (what the editor has today, what is
missing, the screens as sketches, the engine and format changes), and nothing in `crates/` changes before their word.

**The order** (the maintainer, 2026-12-28): the creature studio's animation editor first (it works on today's models and
its 3D view is the base of the rest), then the rest of the studio and the prop workshop on the same view, then
the ruins. (*Houses of any outline* moved to 0.49.0 on 2026-12-28.) The studio's remaining parts in this order (the maintainer,
2026-12-29): parts moved and turned on their bone, proportions by bone, the kit's figures opened in the workshop, clips
carried over from a library asset or a file.

- [x] Creature studio — `feature/creature-studio` (the animation editor's plan agreed 2026-12-28; built 2026-12-28 and 29)

  **Goal.** One workshop in the editor where a creature is brought in, looked at from every side, changed and animated: a
  rigged mesh from a file (glTF / GLB, Meshy's exports) and the kit's figures and their parts alike. A creator makes a
  new animation there and sees it on the model as the game draws it.

  **Design (to be settled in the plan).**
  - **Import:** a rigged mesh with its skeleton and clips, compacted as today; what the file lacks (a clip the game asks
    for, a bone a held item hangs on) is said plainly with the way to add it.
  - **A 3D view:** the model turned and zoomed freely, its skeleton shown, bones picked by a click; parts (hair, outfit,
    headwear, held things) put on and taken off; sizes, the standing height, the grip and the colours set on the model.
  - **Editing:** what can be changed without a modelling program: scale and proportions by bone, parts moved and turned
    on their bone, colours and textures, which piece shows with which equipment. **No vertex editing** (moving vertices,
    cutting, joining) in this release: the maintainer's decision of 2026-12-28; a modelling program stays the place for that.
  - **An animation editor, built first:** poses set bone by bone on a time strip (keys, copy and mirror a pose, loop, the
    speed), on today's models as they are.
  - **Retargeting:** a clip carried from one skeleton to another (the kit's clips onto an imported model, one import's onto
    another), the commonest gap of imported models (the wolf and the cat came without an attack).
  - **What this model still lacks:** a list in the studio of the clips the game asks for (walk, idle, attack, hurt, die, the
    weapon and work animations) and the bones held items hang on, each with a button to make it, map it or carry it over.
  - **The kit:** the figures and parts the kit's scripts build today (`scripts/art/kit/`) opened and changed in the same
    workshop. **The scripts stay the source** (the maintainer's decision of 2026-12-28): what the editor changes on a kit
    figure is kept beside it and laid over what the scripts build, so a kit rebuild loses nothing.

  **Engine.** To be named in the plan: writing models and clips (today the engine only reads them), the editor's 3D view
  with its own camera, picking bones. The game's drawing of figures should not change.

  **The animation editor as agreed** (the maintainer, 2026-12-28):
  - *The screen:* a 3D view of the model drawn by the game's own pass (drag turns, the wheel zooms, a button shows it as
    the game sees it), the skeleton over it, a click picks the nearest bone; beside it the picked bone (turned by dragging or
    by three numbers, the hips also moved; *Key*, *Remove key*, *Copy pose*, *Paste*, *Paste mirrored*: left and right bones
    swapped by name); under it the time strip: a row per bone that has keys, keys dragged, copied and deleted, a playhead,
    *Play*, *Loop*, the speed (fps) and the length.
  - *A clip starts* empty from the idle pose or as a copy of any clip the model has. **An existing clip is never changed in
    place**: changing one makes a copy under its own name and the mapping points at it, so bought and kit clips stay as they are.
  - *Where clips are kept:* **one clips-only file beside the model**, which the model's definition lists as an extra clip
    file (`ModelDef::clip_files`); the game plays it as any other clip. A kit figure's file lies beside it too, so a kit
    rebuild never touches it.
  - *Engine additions (agreed):* a writer for clips (a new animation into a clips-only GLB, one replaced, one removed); a
    public call that poses a model from a clip held in memory and gives the posed joints' places; a free orbit camera for one
    model (orthographic, as the game's); saving a clip file as one step of the history, the file written back on undo. No
    format number is raised and no existing model changes.
  - *Build order:* 1. the view (turn, zoom, skeleton, picking, any clip played from any side); 2. keys, the time strip,
    saving, mapping, undo, a clip made by keys played by a character in the game; 3. copy, mirror, script words, agent tools,
    UI tests, the editor walk's stage, the manual; 4. hands and feet that follow a drag (two-bone IK), left out of the first
    version by agreement.

  **Decided while building** (the maintainer, 2026-12-28): steps 1 to 4 are built (the fourth, hands, feet and paws that
  follow a drag, too). The view also pans (right or middle button) and has *Centre on the bone*. **Keep as made:** a switch
  on a mapped clip (`ClipMap`) that stops the game turning it to the front, on by default for clips made in the editor (a
  figure lying on its side was turned unpredictably without it). **Next, agreed:** the list *What this model still lacks*
  first, then retargeting through a bone map (one engine addition: carrying a clip between skeletons whose bones are named
  differently), which hangs on the list's *Carry over* button; after those parts on their bone, proportions, the kit's figures.
  **Built since** (2026-12-28): *Keep as made*, the list *What this model still lacks*, and clips carried between skeletons
  through a bone map (the window *Carry clips over*, the agents' `carry_clips`). On 2026-12-29: the clip tools' mends (held
  items in a clip, numbers read and nudged, whole clips), the gaps of 64 models of the example and the library closed with the
  tools themselves (no figure lacks an animation), a gimbal on the picked bone in place of the dot and circle (the maintainer's
  wish: arrows and rings on the local x, y, z; any bone can be moved), and pieces fitted on their bone (`ModelPart::fitted`: moved,
  turned and sized, for every figure or for one; the editor walk's stage 14), proportions by bone (bars for width and depth,
  *Mirror*, *Save as a new build…*, offered in the character creator by a checkbox; stage 15), the made clips listed on every
  model of the same body (81 more), and the kit's figures guarded: what a creator made by hand on one (clips, fits, a build) is
  kept by a kit build (`scripts/art/kit/byhand.py`, `built.json`), the block *Made by the figure kit* puts it back as built.
  Tests keep their files in `paths::test_scratch`. Clips are carried from the library or a file too, and a full kit
  build (2026-12-29) confirmed the guard: nothing made by hand was lost.

  **Verify.** A rigged file imported, a part put on, a new clip made by keys and played by a character in the game; a kit
  figure changed and still drawn as before where it was not touched; UI tests for the workshop, the editor walk's stage.

- [x] Prop workshop on the 3D view (built 2026-12-29: marks dragged on the model from any side; the editor walk's stage 16)

  **Goal.** A prop's hitbox, use spot, light and anchor set on its model by dragging, in the studio's 3D view, instead of
  numbers in a form: for the castle ruins and every other prop.

  **Engine.** None expected beyond the view the creature studio brings.

  **Verify.** A prop's parts dragged in the window and found so in the game (where the hero stands to use it, what blocks);
  UI tests; the editor walk's stage.

- [x] Balance view (the maintainer, 2026-12-28; built 2026-12-29: the tab *Balance*, a map's *Meant for level*; stage 18)

  **Goal.** One page of the editor that shows every fight of a game against the party it is for: the placed foes and
  encounter zones of each map, their XP and difficulty for the expected level and party size (and for a lone hero), so a
  fight that is Deadly where it should be Low is seen without playing there (the cutpurse at the flour cart was one).

  **Design.** On the encounter difficulty the editor has (`srd::encounter`): a table by map and place, the level a creator
  expects the party to have there (a number per map, or per zone), a mark where a fight is above what they chose, a click
  goes to the place. **Engine.** None expected (a field for the expected level). **Verify.** The example's fights listed,
  one made too hard and marked; UI tests; the editor walk's stage.

- [x] Debug overlay in the Play tab (the maintainer, 2026-12-28; built 2026-12-29: the panel *Debug*, no hearing ranges as the engine has none; stage 17)

  **Goal.** While a game plays in the editor, flags, variables, quest steps and running events are seen changing live,
  and the last event can be looked at step by step.

  **Design.** Beside the Play tab's panels: what changed in the last seconds, marked; the event that changed it, with a
  click to its place in the editor; a list of the last events with their actions and what each did. Stepping *back*
  through an event is only looking at what was recorded, not undoing the game. **Engine.** A record of what events did
  (kept only in editor play). **Verify.** A quest step seen changing in the Play tab; UI tests; the editor walk's stage.

- [x] New building props (2026-12-29: the castle ruins in two looks, 58 props, six structures, a statue and a fallen head from Meshy (66 credits), a watchtower in the example's wilds)

  **Goal.** More to build places with: castle ruins (broken walls and towers, a fallen arch, rubble, a stair that ends in
  the air), and what the study finds missing beside them.

  **Design.** Made by scripts first (as the buildings' and the kit's shapes are); Meshy only for what scripts make poorly,
  within what the maintainer allows. Built on today's walls (*Houses of any outline* moved to 0.49.0, 2026-12-28; what must fit its new walls or its *Ruined* setting is made with it): pieces that fit each other, and
  that cover what a building's *Ruined* setting can't do (arches, fallen towers, stairs that end in the air). Into the starter library, and a ruin in the example where the story can use one.

  **Decided** (the maintainer, 2026-12-29): the ruins are built now, in this release, not with 0.49.0's houses; up to 300 Meshy
  credits are allowed for this release.

  **Engine.** None expected.

  **Verify.** Pictures of each piece and of a ruin put together; walked through in the game (collision, what hides).

## 0.48.0 — The rules completed

What the SRD still asks for and the engine lacks, as far as it can be built without making the engine much more
complicated (the maintainer, 2026-12-28: "I'd like to implement as much as possible without driving complexity too much").
Each item starts with a list: what is missing, what one piece each needs, and what is left out with its reason.

**Compatibility:** not kept (*Compatibility until 1.0.0*): formats, settings and looks may change; what breaks is a **Breaking:** line in the CHANGELOG.

- [ ] Waiting wards — `feature/waiting-wards` (a plan first; its first design is in the backlog entry of 2026-12-27, which this item takes over)

  **Goal.** Something the hero lays on a place, a thing or a creature, which waits and acts when its condition is met:
  *Alarm*, *Magic Mouth*, *Glyph of Warding* first (they show whether the design holds), then *Symbol*, *Programmed Illusion*,
  *Contingency*, *Private Sanctum*, *Forbiddance*, *Hallow*, *Guards and Wards*, *Antipathy/Sympathy*.

  **Plan (agreed 2026-12-30).** A ward is a saved thing of a map (`MapsState`): it lies on tiles or on a placed thing, goes off
  when someone enters or uses it (anyone, not the party, the party, chosen types), and then gives a blow (a trap's), casts a
  stored spell at the DC it was laid with, calls a script function or holds a lasting area; it ends by the game's clock or by
  *Dispel Magic* only. Laid from a spell's *Script* part (no new casting window) and by an action / script function for creators.
  Pieces in order: the ward saved and drawn; tripping (exploring, fights, pushes, using a thing); *Lay ward* / *End ward* and the
  script functions (*Alarm*, *Magic Mouth* work here); the blow and the stored spell; finding, *Detect Magic*, dispelling one
  (*Glyph of Warding*: stop and judge the design); areas that outlive a map change, keep-out outside fights, no teleporting in
  (*Private Sanctum*, *Forbiddance*, *Hallow*, *Antipathy/Sympathy*); *Contingency* as an effect on the caster (below half, or at 0).
  **Decided:** a stored spell costs its own slot; foes do not notice or walk round the party's wards; *Guards and Wards* is left
  out; a tripped glyph starts a fight when it harms a hostile creature that can reach the party. The party never trips its own.

- [ ] The spells left out — `feature/remaining-spells` (a list first)

  **State (2026-12-30).** On `develop`: the eight content spells and P1 to P3 (*Phantom Steed*, *Meld into Stone*,
  *Imprisonment*, *Gentle Repose*): 301 of 339. On `feature/rules-completed` (HEAD after the merges of 2026-12-30), built and merged there but NOT yet
  through the gate, the playthrough and the editor walk, so not on `develop`: P4 (the party's stores with *Secret Chest*, *Demiplane*,
  *Instant Summons*: 304 of 339) and solid walls hiding a place that must be seen. Next: that check run (gate 223, port 7905), then
  `develop`; then P5, P6, P7.

  **Open with the maintainer (asked 2026-12-30).** Sight through windows (a prop field); spells at a creature behind a wall; *Wall
  of Force* is invisible but hides places as *Wall of Stone* does; teleports landing on solid scenery; the stores' sizes (12 and 64
  slots), *Instant Summons* paid in diamonds, the German names *Geheime Truhe*, *Halbebene*, *Augenblickliche Herbeirufung*. Small
  finds not mended: choice options pushed as plain strings in `library.rhai` stay English (wrap them in `text(...)`),
  `item_count(item, "#uid")` gives -1 for party members.

  **Goal.** Of the spells the manual's `19-srd-rules.md` lists as left out, every one that needs only a small piece gets
  it; the others stay out with their reason. The list sorts them by the piece they need, so one piece brings several spells.

  **The list (agreed 2026-12-30).** 50 are missing: 11 are the waiting wards, *Magic Jar* is possession (left out). Of the other 38:
  - *Content only (8, first):* Message, Animal Messenger, Dream, Legend Lore, Creation, Project Image, Hallucinatory Terrain,
    Reincarnate (the species stays: text only). Thin versions are welcome, the simplification said in the manual.
  - *By piece (15):* P1 speed boons count while exploring (Phantom Steed, Meld into Stone; mends Longstrider); P2 gone at once
    (Imprisonment); P3 a body keeps (Gentle Repose); P4 a store opened anywhere, saved (Secret Chest, Demiplane, Instant Summons);
    P5 creatures made or won by script (Planar Ally, Planar Binding, Awaken, Simulacrum: on this map only, as *Animate Dead*;
    coming along to other maps is an item of its own, not this one); P6 an area that opens a wall or parts water (Passwall, Stone
    Shape, Control Water: any wall, never the map's edge, a map setting forbids it); P7 walking on water (Water Walk).
  - *Stay out (15):* Identify, Arcanist's Magic Aura (unidentified items); Illusory Script, Purify Food and Drink, Nondetection,
    Telepathic Bond, Sequester, Find the Path (nothing to act on); Water Breathing (no underwater places); Move Earth, Mirage
    Arcane (the ground's shape); Plane Shift, Gate, Astral Projection (no planes); Clone.

- [x] Swallowing and possession — done 2026-12-30 (swallowing built, possession left out; on `develop`)

  **Goal.** A monster that swallows a creature (it is inside: restrained, blinded, hurt each turn, out when the monster has
  taken enough damage or dies) and one that possesses (a ghost: the body acts for it until it is driven out). The look
  says what each needs on top of what is there (*Apart* for someone out of the world, charm and control for a body that
  acts for another) and whether it is small; built only if it is.

  **The look (agreed 2026-12-30).** *Swallowing* is built (medium): giant frog, giant toad, behir, purple worm, remorhaz,
  tarrasque, kraken. The swallowed one is apart from all but the swallower, moves with it, is not drawn, may attack or cast on
  the swallower only (blinded, restrained), and is thrown up after enough damage from inside or when the swallower dies; a
  teleport gets out. The cube's and the mound's Engulf stay. *Possession* is left out (one monster, and a fighter cannot change
  side today; *Dominate* needs the same piece: an item of its own if ever wanted); the ghost only goes *Apart* into its victim.

- [x] Doors in a monster's way — done 2026-12-30 (on `develop`; doors are opened by Intelligence 7 or more, broken by Strength 15 or
  more, undead, constructs and fiends: the maintainer's answers of 2026-12-30)

  **Goal.** A monster that knows an enemy is behind a door attacks the door (the maintainer, 2026-12-28: "Monsters shouldn't
  target chests, but doors if they realize there's an enemy behind it"). Never chests or other things. *Knows* is what the
  engine already has for a monster noticing someone (seen before the door shut, heard in a fight); which monsters do it
  (not beasts without the wits or the strength) is the plan's question.

  **Plan (agreed 2026-12-30).** A monster that knows a foe and has no way to it (or one more than 6 steps longer than through
  the door) goes to the first shut door on the way: with wits (Intelligence 5+, not Tiny, no beast, ooze, plant or swarm) it
  opens an unlocked one and attacks a locked one; strong (Strength 15+) or undead or construct it attacks; the rest do nothing.
  Never a chest, another thing or a way out of the map. A fight may start and go on through such a door; a broken door stays
  open. With it: a melee reach no longer strikes through a shut door or a wall. After it, a small item: the party opens and
  shuts doors in a fight.

## 0.49.0 — Places with depth

- [ ] Houses of any outline — `feature/free-houses` (a plan first; moved here from 0.47.0 by the maintainer, 2026-12-28: it suits *Places with depth* better)

  **Goal.** Making and changing a house is easy, and a house need not be a rectangle: an L, a T, a U around a yard, a
  wing added later, a bay, a tower set into a corner, with roofs that join properly.

  **Design (to be settled in the plan).**
  - **The outline is drawn** on the map: rooms as shapes that join into one building; a wall dragged to make a room
    larger; a wing added to a standing house without building it again.
  - **Roofs follow** the outline (valleys and hips where wings meet, a lower roof for a wing); storeys, the styles of
    0.46.0 (*Buildings revised*) and the natural walls keep working on every outline.
  - **Doors, windows, chimneys and signs** are put on a wall by a click and moved along it; the interior of a house (its
    own map) is made from the same outline, so inside and outside agree.
  - **Ruined** as a setting of a building: its walls broken down to a height, no roof, rubble at its foot, so a ruin of
    any outline and in every style is a house with that setting (the ruin props below are for what this can't do).
  - Interiors with levels (an upper floor, a cellar) are an item of their own: *Stacked interiors* below, built after this one.
  - **The example** gets a few such houses where they make the village and the port more believable.

  **Engine.** To be named in the plan: the building's shape as an outline instead of a width and a depth, roofs over it,
  collision and what hides when the hero walks behind it.

  **Verify.** An L-shaped and a U-shaped house built in the window, entered, seen from all sides in pictures; the houses of
  the example unchanged where they were not touched; UI tests; the editor walk's stage.

- [ ] Stacked interiors — `feature/stacked-interiors` (a plan first; the maintainer, 2026-12-28: "a real alternative to multiple maps per place, we should do that")

  **Goal.** A place has levels: an upper floor, a cellar, a tower's storeys, reached by stairs and ladders without a
  map change, one level shown at a time with the others hidden or faint. A creator makes them as floors of one map in the
  editor.

  **Design (to be settled in the plan).** Levels as layers of a map (ground, things, zones and light per level); stairs
  that move a creature between levels; what a fight does across levels (who sees and reaches whom); the map screen and
  the minimap per level; how the houses of any outline (above) give their interior its floors. **Engine.** The map's format and what
  draws, collides and finds ways on it: the plan names the parts. **Verify.** A house with a cellar and an upper floor in
  the example, a fight that goes up the stairs, saved and loaded on a level.

- [ ] Dungeons put together — `feature/assembled-dungeons` (a plan first; the maintainer, 2026-12-28)

  **Goal.** A dungeon made from rooms by rules: a creator makes rooms and corridors as structures with marked doorways,
  says how many, which must come (an entrance, a boss room, a treasure), and the engine joins them, the same for a seed, new
  for a new game if the creator wants.

  **Design (to be settled in the plan).** Made when the place is first entered and kept in the save; foes and loot by the
  party's level from tables the creator fills; with *Stacked interiors*, levels going down. **Verify.** A small dungeon in
  the example made twice from two seeds, each walked through by the playthrough.

## 0.50.0 — For every player

- [ ] Difficulty for players — `feature/difficulty` (the concept below is agreed, 2026-12-28; a short plan of the code first)

  **Goal.** A player chooses how hard fights are, without the creator building every fight again.

  **The concept (the maintainer agreed, 2026-12-28).** The dice and the rules shown never lie: a step changes the situation
  the rules run on, not the rolls.
  - **Four steps,** chosen at a game's start and changed in Options at any time, but not during a fight:

    | Step | Foes' hit points | Foes' damage | How the computer plays |
    |---|---|---|---|
    | Story | 60 % | 60 % | spreads its attacks, doesn't finish the fallen |
    | Easy | 80 % | 80 % | as Normal |
    | Normal | as written | as written | as today |
    | Hard | 125 % | as written | goes for the weakest, uses every ability |

  - **Only numbers:** Story lowers them and bends no rule (no stabilising by itself; death saves and 0 hit points are the
    rules' on every step). Armor class, save DCs and attack bonuses stay as written, so every roll line is the SRD's;
    damage is scaled after the roll and the log says it ("7, eased to 5"). Hard has no more damage (it would kill a level 1
    party in a round): longer fights and cleverer foes.
  - **Experience is the same on every step.** Outside fights nothing changes (check DCs, traps, prices, loot are the creator's).
  - **For creators** (the Rules page): the choice switched off (one fixed step) or limited (no Story); each step's
    percentages changed; a script function reads the step (an extra potion on Story, an achievement "finished on Hard":
    nothing more is built for achievements). The balance view (0.47.0) rates each fight for the step chosen there.

  **Engine.** The step in the save and in Options, foes' hit points and damage through it, the computer's two manners of
  play, the script function, the project's settings. **Verify.** The same fight on the four steps by the seeded AI, the
  numbers as the table says; a change in Options refused during a fight; a creator's fixed step; nine languages.

- [ ] A colour-blind option — `feature/colour-blind` (a study first; wanted before 1.0.0, the maintainer, 2026-12-28)

  **Goal.** With the option on nothing in the game is said by colour alone, and a player picks a palette that suits their eyes.

  **Design.**
  - **The study finds every place** the game speaks by colour alone: sides in a fight, the outlines, movement and range
    tiles, hit point bars, damage kinds, quest markers, the minimap; the editor's own screens the same way.
  - **Shape first, palette second.** Where colour is the only sign a second one is added (a pattern on range tiles, another
    outline for foes, a small mark on bars): **all of them only behind the option** (the maintainer, 2026-12-28): with it off
    the game looks as it does today.
  - **One setting** in Options › Accessibility with palettes for what remains: the common red-green forms and the rarer
    blue-yellow one.

  **Engine.** The skin's and the fight's colours through the chosen palette. **Verify.** Pictures of a fight, the map and
  the HUD under each palette and through a colour-blindness filter; the kept pictures unchanged with the option off.

- [ ] Voiced lines — `feature/voiced-lines` (a plan first; the maintainer, 2026-12-28: built although they can't make voices themselves)

  **Goal.** A sound for a dialog line, played with its text: per language, stopped when the player goes on, with its
  own volume in Options and captions as today.

  **Design (to be settled in the plan).** Files found by the line (a folder per language, named by the line's key, so
  nothing has to be linked by hand), a column in the translation table showing which lines have a voice, a line played
  from the conversation editor; the example ships a handful of lines as a sample only if the maintainer provides them.

  **The first sample (the maintainer, 2026-12-30).** `assets/voice_samples/Elder_first_greeting.mp3` (copied from their Downloads; their own AI-made voice, 3 s, mono,
  24 kHz): the elder's first greeting in the strange lights quest, "Ah, a traveller! Welcome to Emberbrook." The line in the
  game ends ", {speaker}." (the hero's name), which a recorded voice cannot say: the plan must say how a line with a placeholder
  is voiced (the voice says the line without it, the text shows it). Converted to Ogg when the item is built (the engine plays
  `.wav` and `.ogg`); the file is the maintainer's and is only read.

- [ ] A wider bestiary — `feature/wider-bestiary` (a plan first; the maintainer, 2026-12-28)

  **Goal.** The journal's bestiary keeps what the party has learned, not only whom it has defeated: what a fight showed of
  a creature (a resistance or an immunity seen, a save it failed or passed, an attack it used), filled in as it happens,
  and pages for the places and the people the party has met.

  **Design (to be settled in the plan).** What counts as learned (seen in a fight, told in a dialog, read: a creator can
  give knowledge by an action or a script function); an entry shows only what is known, the rest as blanks; places and
  people from what the game already keeps (the maps entered, the friends page), with a text a creator writes. **Engine.**
  What was learned kept in the save; the journal's pages. **Verify.** A creature's entry growing over two fights; a person
  and a place appearing when met; saved and loaded.

## 0.51.0 — Mounts and scenes

Later, before *Learning* (the maintainer, 2026-12-28).

- [ ] Mounts and mounted combat — `feature/mounts` (a plan first)

  **Goal.** The SRD's rules: a creature ridden (mounting and dismounting, a controlled mount and one that acts by itself,
  falling off), in fights and on the way; riding on the world map beside the vehicles there are.

- [ ] Cut-scenes directed — `feature/directed-scenes` (a plan first; late on purpose)

  **Goal.** The timeline as a directing tool: the camera moved and zoomed along it, bars above and below, a figure's
  look and animation on a mark, a scene tried from any moment.

## 0.52.0 — Better figures

After *Mounts and scenes*, before *Learning* (the maintainer, 2026-12-30: with the creature studio's tools the humanoid
figures turned out too rough still, the hands most of all).

- [ ] The humanoid figures on a better base mesh — `feature/better-figures` (a look study and a plan first)

  **Goal.** The characters reworked: a better base mesh with rigged fingers, so hands look right and can be posed (a
  grip on a weapon, an open hand, a pointing one), and a more versatile morphing system for it: the body's shape and
  features such as pointed ears as morph targets of the one mesh, in place of builds and parts made as meshes of
  their own.

  **To settle in the plan.** Where the base mesh comes from (the kit's scripts stay the source: the maintainer's word
  of 2026-12-28); which morph targets (builds, species' features, faces); what the finger bones cost in the skinning
  and how hand poses join the clips there are; what becomes of the present figures, their clothes and armour fitted
  to the old mesh, and of the creature studio's tools for kit figures; how the character creator offers the shapes.

## 0.98.0 — Learning

A way in for new creators: tutorials and small games to learn from (moved from 0.35.0 on
2026-11-23, behind *The Studio* on 2026-11-26, so that they teach the new editor, behind
*A world to explore* (0.38.0) on 2026-12-01, behind *Finer shapes* the same day and behind
*A world more beautiful* on 2026-12-08: it was 0.41.0 until then; behind *Engine optimization* on
2026-12-10: it was 0.42.0 until then; behind *More depth to the world* on 2026-12-14: it was 0.43.0
until then; behind *A party* on 2026-12-17: it was 0.44.0 until then; behind *A firm base* on 2026-12-22: it was
0.45.0 until then; behind *More beautiful* on 2026-12-24: it was 0.46.0 until then; on 2026-12-28 it became 0.98.0, the step
before *Shipping*, when *Creators' tools* took 0.47.0).

**Compatibility:** not kept (*Compatibility until 1.0.0*): formats, settings and looks may change; what breaks is a **Breaking:** line in the CHANGELOG.

- [ ] Tutorials — `feature/tutorials`

  **Goal.** A learning path.

  **Design.**
  - **Step-by-step manual chapters** with screenshots: "Your first quest", "Your first dungeon"
    and "Your first encounter" (an SRD fight: monsters, an encounter zone, the rewards).
  - **"Coming from another maker":** the terms side by side:
    - switches → flags;
    - self switches → prop states;
    - common events → common events;
    - plugins → plugins;
    - parallel processes → parallel common events;
    - a JRPG battle system → SRD turn-based combat.
  - **Guided tours:** each tutorial is also a tour inside the editor (`editor-core/src/tours.rs`:
    steps kept as data, each pointing at its control and ticked when done), opened from Home ›
    *Learn* and from its chapter.
  - **README:** links to them.
  - **The order:** the ten tasks a new creator does, counted in the window in 0.36.2
    (`Documentation/architecture.md` §5, *The ten tasks*), the longest first.

  **Engine.** None (docs and tour data). The screenshots are taken with editor and autoplay
  scripts.

  **Verify.** Follow each tutorial on a fresh project and fix every step that doesn't match; each
  tour run by the editor's UI tests.

- [ ] Sample projects — `feature/sample-projects`

  **Goal.** Small games to learn from, besides Emberbrook.

  **Design.**
  - **The samples:**
    - an SRD adventure for a party of four level-1 characters: a village, a dungeon and its boss;
    - a short dungeon crawl.
  - **Where:** offered on the welcome screen like the example, and packed the same way
    (`files.rs`, the bundled example).
  - **Library:** their new assets go to the starter library.

  **Engine.** None (content); a list of samples for the welcome screen.

  **Verify.** Each sample played through in autoplay; the problems list is empty for both.

- [ ] A community place — ask the user

  **Goal.** Somewhere for creators to meet, show their games and share assets.

  **Design.** GitHub Discussions, a showcase page, issue templates (some exist), and a curated
  index of community packs: a pack source (an `index.ron` the editor reads, as it reads the official
  one: `Documentation/architecture.md` §2, *Packs*) kept in a repository,
  preset in the editor beside the official one, with the rules for getting a pack listed.

  **Engine.** None. These are the user's settings and decisions.

  **Verify.** None.

## 0.99.0 — Shipping

(0.48.0 until 2026-12-28: the last step before 1.0.0, behind *Learning*, 0.98.0.)

Steam and signed downloads (called *Everywhere* until 2026-12-01: touch controls, phones in the
browser and Android were dropped then, the user's decision: the engine is mouse and keyboard only;
the web game left on 2026-12-10, the CHANGELOG's *No export for the browser*).

**Compatibility:** not kept (*Compatibility until 1.0.0*): formats, settings and looks may change; what breaks is a **Breaking:** line in the CHANGELOG.

- [ ] Steamworks — `feature/steamworks`

  **Goal.** Games released on Steam use its achievements, cloud saves and rich presence.

  **Design.**
  - **Export:** a *Steam* option in the export dialog, with the App ID.
  - **Features:**
    - achievements unlock through Steam (the engine's ids map one to one);
    - cloud saves: Steam Auto-Cloud on the save folder, documented, or the remote storage API;
    - rich presence shows the map's title;
    - the overlay.
  - **Runner:** a separate variant, `rustpg2d-game-steam` (cargo feature `steam`, the
    `steamworks` crate, with the redistributable `steam_api` library beside the exe), so other
    exports don't carry it.
  - **Not set up:** controller support, Steam Input and the Steam Deck: the engine is mouse and
    keyboard only, the Deck counts as a console (the user, 2026-12-01).

  **Engine.** Needs the user's go-ahead for the dependency. Test with Steam's development app
  (480); test exports on Linux and Windows.

  **Verify.** An achievement unlocks in Steam's overlay with app 480; the export contains the
  library.

- [ ] Signed builds — `feature/signed-builds` (moved from the backlog)

  **Goal.** Downloads that don't scare players: Windows today is unsigned, macOS only ad-hoc
  signed.

  **Design.**
  - **Exports:** Windows exports are signed with the creator's certificate (`osslsigncode` on
    Linux, set up in the export dialog). macOS exports are signed with a Developer ID and
    notarized (`rcodesign` can do both from Linux with an App Store Connect API key).
  - **R(ust)PG2D's own downloads:** signed the same way in CI.

  **Engine.** Packaging only. Needs the user's certificates and accounts; ask first.

  **Verify.** `osslsigncode verify`; `spctl -a -vv` on the test Mac.

## 1.0.0 — Stable

The promise creators need for a commercial release: what works with 1.0 keeps working through
1.x.

- [ ] Format review and the migration chain — `feature/format-freeze`

  **Goal.** Every format is versioned, and every change from here on comes with a migration.

  **Design.**
  - **Versions:** every file format gets a version number: `project.ron` (`format`), the defs
    files, maps (`FORMAT_VERSION` exists) and saves (`WorldState.version` exists).
  - **Migration chain:** a migration module (`migrate.rs`, the name 0.35's 16 px migration had)
    gets one step per format change (N → N+1), run on open with a backup and a report. Save games
    get their own chain at load.
  - **Review before freezing:** every format is reviewed once. Pre-1.0 leftovers kept only for
    compatibility (`OnUnlock::Open`, `PropDef::state_of_offset` for saves from before named
    states, `races::adopt_old_speeds`, the fields read and dropped since 0.36) become migration
    steps where a conversion can replace them.
  - **Old versions:** decide which pre-1.0 versions 1.0 still opens. The default is: projects of
    0.36 and later through the migration chain (0.36 removed every older converter and opens 0.35
    projects as they are, with no conversion). Confirm with the user.
  - **Fixtures:** 1.0.0 files of every format.

  **Engine.** `migrate.rs`, the version fields, the compat fixtures and tests.

  **Verify.** Every fixture of every earlier version opens (or is refused with a clear message,
  as decided). A 0.36.0 project migrates and plays.

- [ ] The stability promise — `feature/stability-promise`

  **Goal.** Creators know what 1.x guarantees.

  **Design.**
  - **Manual:** a new *Compatibility* page.
    - What 1.x keeps: projects, maps, definitions, save games (exported games' saves too) and
      the script API.
    - What may change: the default look of the built-in UI and default balance values.
    - How deprecation works.
  - **Rules:** AGENTS.md and CLAUDE.md switch back to hard compatibility, with migrations.
  - **This file:** *Compatibility until 1.0.0* is removed.

  **Engine.** None (docs and rules).

  **Verify.** None (docs).

- [ ] Release candidates — `release/1.0.0-rc.N`

  **Goal.** 1.0.0 ships without known blocking bugs.

  **Design.** A bug bash:
  - the example and the samples played through on every platform: Linux (AppImage, Flatpak),
    Windows, macOS;
  - performance on big maps;
  - the manual read through, with every screenshot current;
  - the problems list empty for the example and the samples.

  Release candidates (`1.0.0-rc.N`) follow until nothing blocks; then 1.0.0.

  **Engine.** Fixes only.

  **Verify.** The checklist above, recorded in the release pull request.

## Backlog (unscheduled ideas)

- **Decided on 2026-12-28 (the maintainer), so nobody plans them by mistake:** *Hirelings* (below) come after 1.0.0. Water stays as it
  is until 1.0.0 (no swimming, no underwater places; the water creatures stay switched off). Fires don't spread by themselves ("too much
  problems with that for now"). *New Game Plus* is not for 1.0.0.
- **A party carried over** into another game (the maintainer, 2026-12-28: "could be interesting"): the party of a finished game written to a
  file another game's start can take (levels, things, what a creator lets through), for sequels and campaigns in parts.
- **New music** (the maintainer, 2026-12-26; moved here on 2026-12-28): the maintainer makes new music for the game later. **When the tracks are there:**
  convert them, put them on the places and fights they are for, and send them to the starter library. The example holds no unused track any more
  (`music_battle`, `music_forest` and `music_travel`, which nothing played, left it on 2026-12-28; the starter library keeps them).
- **Waiting wards** (the maintainer, 2026-12-27; planned for 0.48.0 on 2026-12-28, this is its first design): eleven of the 50 spells the starter library lacks need one thing the engine has not: something the hero lays on
  a place, a thing or a creature, which waits and acts when its condition is met. *Alarm*, *Magic Mouth*, *Glyph of Warding*, *Symbol*, *Programmed
  Illusion*, *Contingency*, *Private Sanctum*, *Forbiddance*, *Hallow*, *Guards and Wards*, *Antipathy/Sympathy*. Its design as a first sketch:
  - **A ward** is kept in the saved world: its map and tiles (or the thing or creature it hangs on), who laid it, until when (or until dispelled), its condition
    and what it does. It lives on while the party is on another map and is drawn faintly for whoever laid it.
  - **Conditions,** chosen from a list as the spell is cast, never typed: somebody comes in (anyone, foes, a creature type, all but those named as it is laid), a thing is
    opened or taken, the bearer drops below half its hit points or to 0.
  - **What it does:** a stored spell goes off at who set it off (*Glyph of Warding*, *Contingency*), one of its own effects (*Symbol*), a line and a sound (*Alarm*,
    *Magic Mouth*, *Programmed Illusion*), or a rule that holds in the place while it lasts (*Private Sanctum*, *Forbiddance*, *Hallow*, *Guards and Wards*; *Antipathy/Sympathy* around its target).
  - **Found and undone** as the traps are: Perception or Investigation against the spell's save DC, *Detect Magic*, *Dispel Magic*. Foes notice the hero's wards so too.
  - **Engine:** a spell part *Ward* on top of the traps there are (`runtime/traps.rs`, `srd/traps.rs`), a field in the save, the casting window's choice of the condition;
    it needs the maintainer's word before it is built. **Library:** the eleven spells, in the order above (the first three show whether it holds).
  - **Verify:** a play test per condition; a glyph laid, the map left, saved and loaded, set off by a foe; the manual's list in `19-srd-rules.md` loses its line.

- **Hirelings** (the maintainer, 2026-12-17; first part of the party system's design, then taken out of 0.44.0 *A party*
  into the backlog): a tavern NPC offers random hirelings of the hero's level, one below and one above, who can join the
  party. Decided so far: they gain no experience and never adapt to the hero's level (neither on joining nor when the
  hero levels up); they disappear when removed from the party; they cost 50 gp at level 1. *Not agreed:* the price above
  level 1 (a proposal on the table: 50 gp x level x tier, the tiers being levels 1 to 4, 5 to 10, 11 to 16 and 17 to
  20, as a project setting).

- **Buildings under *Half* and *Quarter* texture detail** (from 0.42.0's item 4; the user, 2026-12-16: "move it to the
  backlog"): buildings keep full detail in those modes (their atlases: 73 MB in the village, 159 MB in the harbour at
  720p); *Automatic* could gain nothing (about one texel a screen pixel already), and a finer plan would have to build
  every building of the map again from its files.

- **Higher walls** (the user, 2026-12-15, seen with the hanging shop signs: "we should make the walls a bit higher
  in a future update to make buildings look a bit more realistic overall"): a building's walls are 64 px (two
  tiles) and a figure 41 px, so a door's head, a window and the eave crowd each other and only 18 px lie between
  a head and the eave. Raise the building default; look study first (doors, windows, roofs' pitch, what a taller
  house hides behind it, the cut-away in front of the hero, interiors' low walls), then the example's structures.

- **The rest of the new look** (set aside on 2026-12-01 after the look study, until their source
  and cost are settled; the voxel and pixel art stays as placeholders meanwhile): realistic
  characters, people and creatures (Meshy figures fit the genre: about 10,000 credits for the
  cast, worn equipment needs fitted pieces, colours need masks; no realistic openly licensed
  cast was found; the stylised open packs are another look, or, as Quaternius' licence of
  2026-08-28, may not be passed on inside a library of assets); models for held and worn items
  (about 6,000 credits); props (about 2,200); painted icons (600 to 3,600) and effects (up to
  720); and then what leaves with the pixel look (the voxel kit, the pixel editor, the pixel
  fonts monogram and Fusion Pixel for Korean and Traditional Chinese, the pixel skins *Wood* and
  *Stone*; the 32-colour reduction went in 0.37), listed for the user's OK first. Ways to
  bring the cost down: the example's cast first, one model per creature family, fewer items that
  show. What the look study (2026-12-01) found the art needs at the view's scale: 512-pixel
  textures for props, 1024 for figures, 4 texels a world pixel for the ground; Meshy's prices
  then: a model 30 credits, a picture 6, a rig 5, a clip 3 (a rig lives three days). The
  full-quality originals of the earlier Meshy art, the look study's models and the painted world
  art are kept in the maintainer's `~/Documents/Meshy/` (the checkout's `scripts/art/meshy/work/`
  is git-ignored).
- **A view that turns** ("Maybe later, not in 0.39.0", the user, 2026-12-06, answering the 3D
  study): the camera turned in steps of 90° (or freely). The scene's camera is one matrix with
  one turn (`ISO_TURN`) and meshes turn without work; what doesn't: the cards (the props that stayed
  pictures: trees and a few plants) and the walls cut away by `iso::hides`, which would need the
  view's direction. Cheaper since 0.39.0: figures, most props and the ground are meshes.
- **Between adventures** (moved from 0.32.0 on 2026-11-20, for later consideration): the SRD's
  *Between Adventures* chapter and the remaining character rules. Its design as planned:
  - **Lifestyle expenses** (wretched to aristocratic, per day) and services (inns, food, a
    messenger), from the SRD's prices.
  - **Downtime activities:** crafting by the SRD's rule (5 gp of progress a day, half the price in
    materials; the existing crafting stays for recipes), practicing a profession, recuperating
    (ends a disease or poison), researching, training (a new language or tool proficiency in 250
    days and 1 gp a day). A *Downtime* window spends days.
  - **Selling treasure:** gear at half price, art and gems at full (shops' sell rates).
  - **Inspiration:** granted by events and scripts, spent for advantage on one roll; the sheet
    shows it.
  - **Personality:** the background's personality traits, ideals, bonds and flaws (from the import)
    on the sheet and the creator, readable by conditions and scripts (a bond's quest); the hero's
    alignment on the sheet.
  - **Feats:** the feat choice instead of an ability score improvement exists (Grappler, the SRD's
    one); more feats would be the project's own.
  - **Multiclassing** by the SRD's rules (prerequisites, proficiencies, spell slots;
    `ClassDef.multiclass` already holds the prerequisites).
  - **Lore data:** the SRD's pantheons (a cleric's deity) and the planes, as reference data for
    texts and choices.
  - **Engine:** the downtime window, lifestyle costs per day, inspiration on `WorldState`, the
    personality fields of backgrounds and the hero. **Example:** the inn charges by lifestyle;
    Brom teaches smith's tools over downtime; the elder grants inspiration for a kind deed.
    **Verify:** autoplay spends downtime training a tool and crafting an item (days and gold in
    `status`), gains and spends inspiration on a check (`rolls=` with advantage).
- **Magic items, the rest** (left out of 0.31's magic items, for later consideration):
  - charges spent on a hit for more damage (a Staff of Striking's 1d6 force per charge);
  - items' reactions with charges (a Ring of Evasion: a failed DEX save succeeds, 3 charges; it gives
    plain Evasion now);
  - more damage against creature types (Dragon Slayer, Giant Slayer, Mace of Disruption, Holy
    Avenger: only their +N now; needs riders that check the target's type);
  - the fight AI casting from wands and staffs and drinking potions other than healing;
  - the story items' effects as engine features where several items share one (flying, invisibility
    at will, teleporting, summoning).
- **Right-to-left text** (Arabic, Hebrew): shaping and bidirectional runs in `runtime/text.rs`,
  after 0.24's fonts.
- **RPG Maker MV / MZ importer** (moved from 0.32, 2026-11-16: R(ust)PG2D follows the SRD rules,
  not the JRPG model): maps and art (the design took them through 0.35's tile converter, which
  is gone since 0.36: maps are painted ground now), the database mapped onto SRD
  definitions where it fits, events onto triggers; the RTP's files skipped (licensed for RPG
  Maker only). The full design block is in git history (ROADMAP.md, 0.32.0).
- **Airships and flying mounts** over the world map (it has mounts, boats and ships since 0.38:
  `Documentation/architecture.md` §4, *Mounts and vehicles*); a world-map mode with a smaller
  character walking it at a different scale.
- **An assistant inside the editor** (left out of 0.36): a chat panel that works on the project
  through the agent tools. Needs a decision on whose account and key it uses; the agent server
  for outside agents exists.
- **Linked structures** (left out of 0.36): placed copies of a structure that follow when the
  structure changes. Structures are stamps today; this needs the map to remember what was placed.
- **World units in tiles or feet:** not done: sizes stay in world pixels (the maintainer, 2026-12-24). It was a proposal of
  0.37's smooth renderer.
- **Consoles:** not supported (the Steam Deck counts as one): the engine is mouse and keyboard only (the user, 2026-12-01).
- **Visible quivers** (what is left of *Visible helmets, hats, backpacks and quivers*, moved from
  0.20.0): helmets, hats and armour show as the figure's pieces (`ItemDef.wear`), backpacks on the
  back (`HoldStyle::Back`); equipped ammunition isn't shown.
- **Dungeons generated from structures** (a theme for a later release): a dungeon map kind that
  stitches captured rooms and corridors (`structure.rs`) into a new layout per visit, with
  enemies, chests and loot from tables.
- **Mounts:** riding a horse (two models in one pose: the rider seated on the mount's back bone),
  faster on roads; with them the SRD's **mounted combat** (moved from 0.32.0 on 2026-11-20:
  mounting and dismounting, controlled and independent mounts, falling off, the lance's two hands
  unless mounted).
- **New Game+:** start again from a finished save, keeping level and items.
- **Seasons** (moved from 0.20.0):
  - a year of N days;
  - ground material variants per season (autumn / winter ground without repainting);
  - crops by season and snow in winter;
  - a *Season is* condition and `season()` (the example's calendar plugin already names seasons
    and weekdays under the clock, as text only);
  - the full design block is in git history (ROADMAP.md, 0.20.0).
- **Figures after 0.41.0** (what the base-mesh work left; the user closed the rest on 2026-12-14): *the creatures*, deferred by the
  maintainer on 2026-12-12 ("We'll do the creatures later. Let's concentrate on the playable races first": the look of the old
  creatures, goblins, troll, ogre, herb woman, tiger, snake; the orcs stay the Meshy models they are); the sculpted voxels that are
  no light meshes (the centaur and the drider, whose upper body is a humanoid's; the earth elemental, the worm, the tiger, the
  snake and the cobra, whose light versions were no better; the kit's own heads of the goblin, goblin scout, brute, skeletons,
  giant, fiend, imp and kobold, whose faces are painted in the smoothing); Hezrou, Nalfeshnee and the ogre zombie keep the brute
  until the user supplies models; the light quadrupeds' bodies are rather tube-like from the side (the horse most) and the wolf's
  muzzle long, and the engine weighs the skin itself (the nearest bones), so a joint's weights can't be set where the mesh is made
  (a field in the model: a proposal, not made); the hats (straw, chef, wizard) are still the kit's scripted pieces; more builds
  for the playable bodies than the three, children's and old people's bodies for the cast.
- **Round buildings, what they leave out** (0.40.0): free rotation of props (a torch on a curved wall turns to the nearest quarter),
  round stairs, string courses and bands along the curve, and collision of a round building placed as an object (it keeps its box).
- **The example's tavern** (content, found while 0.36.1 was finished): its two floors don't line
  up (the stairs up stand at the ground floor's north wall, 14,2-14,3, the stairwell down on
  `tavern_upper` at 14,11 near its south side): moving the stairwell means moving its portal and
  spawn.

- **Memory and size, ideas left** (from 0.42.0; the numbers are in `Documentation/dev/measurements.md` and the CHANGELOG):
  - the gapless loops prepared at the start for the five ambiences (13 to 16 MB) could go, since the mixer loops any length;
  - one texture on the card for models that share a picture unchanged (41 MB at the start, 59 MB after a second map);
  - pictures kept compressed on the card; a ground atlas kept on disk (not needed at today's map-change times);
  - compression of the asset library and of models' textures (*Body types* added about 190 MB, accepted by the maintainer,
    2026-12-12), measured against what a compressed texture costs on the card;
  - an exported game stored compressed (the user, 2026-12-13: the example exported for macOS is 539 MB, the zip barely shrinks
    model files and pictures; lz4_flex is there; an engine change in the export and the loader, a short plan first);
  - one texture shared between a piece's files for different heads (the Meshy hair, beards and helmet are fitted to 18 heads,
    each file carries its own copy);
  - what still runs on the main thread and could run beside it: to be listed by measuring a session on the stress project and
    on the Wilds, not guessed.
- **Tidying left** (from 0.42.0's refactorings; none urgent, no change a player sees): the Hide check in three places (the third
  copy has another rule) and `setupwin.rs`'s `named` (it says the control's enabled state, the others don't); the device's limits
  (`downlevel_defaults` against the adapter's own), 32-bit indices for models above 65,535 vertices, the ground's material table
  as a buffer, the frame loop as a future (for the user to weigh); the editor's tests on Windows still compile DX12 / GLES
  through egui_kittest's `wgpu` feature (a dev-dependency; their instance is Vulkan's); the first frame on the Wilds is 15 to
  25 ms slower since the water field's detail is built later; a piece with sway chains whose `sway` definition is removed
  stands up off the head in the sit clip; the play test `bad_data::spoiled_projects_start_and_play_without_panicking` is
  timing-dependent under a full parallel run; the game's `status` field `held=` lists nothing for the hero with a weapon
  equipped; `scripts/art/kit/apply.py --mesh` fails when the editor was started with a relative project path unless it is run
  from the repository's root; the `model_sheet` tool draws no colour features or sway on pieces (the `figure_sheet` tool does).
- **Leaner tests, what is left** (from 0.42.0; the user, 2026-12-14: "streamline smoke tests"): `package-smoke.sh` runs the same
  game, editor and agent server checks per platform, its game title and map could be one start as in `smoke.sh`; whether a
  release pull request runs all the play tests once (`PLAY_TESTS=all`); the play tests themselves the same way (which need the
  whole example and which a map of a few tiles, games sharing one process and one loaded project where a test changes
  nothing); *New fixtures* after the SRD parts (`feature/fixtures-042`: a project, a map and a save of today's state, so a format
  that breaks by accident is still caught; fixtures change only with the user's word).
- **No 2D things left, what is left** (from 0.42.0): the inventory that was to come first was never made (every definition kind
  that shows an icon, every sheet and what still reads it, every item and prop still drawn as a 2D picture or a flat card);
  the two willows and the four palms stay pictures (the maintainer, 2026-12-17: "convert only what holds up"; the willow's
  hanging curtains and the palms' fronds would need hand work: strip cards, frond cards), and so does the tumbleweed; crop stages,
  skins, emotions and the spells' `fx*` sheets stay sheets; a model-drawn prop shows a grey box of its hitbox when its model
  fails.
- **Water, what is left** (from 0.42.0 and 0.43.0; the user asked for "waterfalls and glaciers" with the land that rises and
  falls, which went with walkable height on 2026-12-18): a waterfall or a weir; a ship or a pier rocked or washed round by the
  swell (the ship does not bob: no engine addition was made); a river's course painted as a line (a wide river running, a
  bend's outside faster) instead of the one way per body of water the Terrain tool's *Water's way* sets.
- **SRD 5.2.1, what is left** (from 0.42.0; the rules left as text are listed in the manual's `19-srd-rules.md`): a cleric
  serving a whole pantheon, a cosmic force or a philosophy instead of a god; a choice's options carry no condition of their own
  (a choice per case inside an *If*, or a script, as Brother Ansel's); a companion's own alignment is its stat block's, not
  shown on its sheet; *Influence* and *Study* are no actions of their own (the game has no attitude model for them); no feat
  gives weapon mastery (the Weapon Master feat is not in the SRD 5.2.1); a lone hero loses most Low fights of many creatures
  (the SRD's budget for one character still allows four rats), which 0.44.0's difficulty tool is to show.
- **Rough spots of finished windows and tools** (from 0.42.0): the lock menu's and the pointer's outline goes through walls and
  other things in front, flat things in the editor (a rug, a floor sign) keep their frame, a creature's outline in a fight
  follows the turn's cursor; the bookshelf's hitbox is 32 x 32 where its model is 16 deep (a tighter box would need every
  placed one and the starter library's structures moved by 8 px), and structures are still placed unturned; in the subclass
  editor *Edit* in place works only in the subclass table, a feature form opened in place doesn't show the project check's
  problems at its fields, and a list entry's plain text field (a *Resistance*'s type) has no name for `clickon`; long
  descriptions scroll in the character, companion, loot, shop, crafting, spell and level-up windows but not in the journal's
  quest text, the bestiary's description, the Sheet's languages and proficiencies lists (cut at three and six lines) or the
  fight's choice window, and at 1280 x 720 the details panel has room for one line at the usual size.
