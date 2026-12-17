# 19. The SRD 5.2.1 rules

R(ust)PG plays by the **System Reference Document 5.2.1** (SRD 5.2.1; until 0.41 it played by the SRD 5.1),
released under the Creative Commons Attribution 4.0 licence. This chapter sums up how the engine
uses it, what is still simplified, and what the licence asks of your game. The details are in the chapters the sections link to.

## How the rules work in the engine

| Rule | In the engine | More |
|---|---|---|
| **Ability scores** | Six scores (1-30) with modifiers; the character creator sets them by standard array, point buy or 4d6 | [Gameplay › Rules](09-gameplay.md#rules-srd-521) |
| **Proficiency** | The bonus by level (+2 to +6) on skills, tools and saving throws the hero is proficient in | [Gameplay › Rules](09-gameplay.md#rules-srd-521) |
| **Checks and saving throws** | A d20 + modifier (+ proficiency) against a DC, with advantage and disadvantage; events, scripts, locks and crafting roll them; every roll goes into the journal's *Rolls* page | [Events](07-events.md#actions), [Scripting](08-scripting.md#rules-srd-521-dice-abilities-and-checks) |
| **Species and backgrounds** | The SRD 5.2.1's nine species (the game says *race*: dragonborn, dwarf, elf, gnome, goliath, halfling, human, orc, tiefling) with their traits, lineages and choices; the backgrounds Acolyte, Criminal, Sage and Soldier, each raising three ability scores (+2 / +1 or +1 each, at most 20) with an Origin feat, two skills, a tool and equipment or 50 GP; Common and two languages of the player's choice. What stays text is listed under the link | [Characters › Races](06-characters.md#races) |
| **Levels and hit points** | The SRD's XP table up to level 20, split among the classed party; HP from the class's hit die (average or rolled) + CON | [Gameplay › Experience and levels](09-gameplay.md#experience-and-levels) |
| **Classes** | The twelve classes with their subclass, proficiencies, starting equipment and features to level 20; the level-up window's choices (subclass, feats at Ability Score Improvement, Fighting Style and Epic Boon, expertise); the features that work by themselves act, class actions (Rage, Second Wind, Action Surge, Flurry of Blows, Lay on Hands, Turn Undead…) in the fight's action bar with uses back after rests, riders and reactions (Sneak Attack, Stunning Strike, Uncanny Dodge…); party members have classes and level too and use their class actions | [Gameplay › Classes and levels](09-gameplay.md#classes-and-levels) |
| **Armor class** | The body armor's (10 + DEX without, the DEX it allows), a shield's bonus, the class's unarmored defense; a character's from its stat block | [Gameplay › Rules](09-gameplay.md#rules-srd-521) |
| **Conditions** | The 15 conditions with the SRD 5.2.1's meaning (exhaustion: −2 on every d20 test and −5 ft speed a level, death at 6); saving throws keep them off; damage or healing per round of 6 seconds | [Gameplay › Conditions and damage](09-gameplay.md#conditions-and-damage) |
| **Damage types** | 13 types; resistance halves, immunity stops, vulnerability doubles | [Gameplay › Conditions and damage](09-gameplay.md#conditions-and-damage) |
| **Rests** | Short rests spend hit dice; long rests (a night's sleep) restore HP and all hit dice and lower exhaustion by one level | [Gameplay › Rests](09-gameplay.md#rests) |
| **Poisons** | The SRD 5.2.1's fifteen poisons and the Potion of Poison as items, with their kind, save DC, damage, conditions and price; an injury poison coats a weapon or ammunition as a Bonus Action in fights | [Gameplay › Poisons](09-gameplay.md#poisons) |
| **Magical contagions** | Cackle Fever, Sewer Plague and Sight Rot: catching them by a save, their onset, exhaustion, healing, the fit when hurt, saves after long rests or at dawn, their end and Cackle Fever's year of immunity | [Gameplay › Magical contagions](09-gameplay.md#magical-contagions) |
| **Curses** | A curse is a lasting condition that *Remove Curse* or *Greater Restoration* ends; a cursed magic item binds the hero who attunes to it until then | [Gameplay › Curses](09-gameplay.md#curses) |
| **Traps and hazards** | The eight sample traps (nuisance or deadly) with their DCs and damage scaled by the hero's level; falling (1d6 per 10 ft, prone when it hurt), burning, dehydration and malnutrition | [Gameplay › Traps](09-gameplay.md#traps) |
| **Monsters** | The SRD 5.2.1's 330 monsters as library characters with their stat blocks (since 0.42: names, numbers, initiative, traits and actions of 5.2.1; renamed ones under their new ids); encounter zones size groups for the party | [Characters › Monsters](06-characters.md#monsters), [Encounters](04-objects-and-zones.md#encounters) |
| **Stat blocks** | Any character can have one, from the SRD 5.2.1's 26 humanoid templates (commoner, guard, bandit, tough, warrior veteran…) or by hand, with its attacks and Multiattack | [Characters › Stat blocks](06-characters.md#stat-blocks) |
| **Combat** | Turn-based on the map's tiles (5 ft): initiative (by the SRD 5.2.1: surprise is disadvantage on it), surprise, movement with difficult terrain, the action economy and the SRD 5.2.1's actions (Magic, Utilize, Hide against DC 15, Search by Wisdom (Perception); one spell with a slot a turn), attack rolls against AC with advantage and disadvantage, critical hits, cover, opportunity attacks, two-weapon fighting, grapple and shove as the Unarmed Strike's options (a STR or DEX save against 8 + STR + proficiency, size limits, dragging, escaping by a check against that DC), surprise by Stealth against passive Perception, Ready (an attack or a spell), cover on DEX saves, opportunity attacks at a weapon's reach, ammunition found again after a fight, the net and the lance, the free object interaction, creature space (2×2 to 4×4, squeezing, moving through others), lightly and heavily obscured areas from light, fog and foliage, darkvision, blindsight, tremorsense and truesight, unseen attackers and targets, death saving throws (also outside fights, since 0.42), stabilizing (first aid, a healer's kit, *Spare the Dying*), massive damage, knocking out (1 HP, unconscious, awake after an hour), a stable creature coming to after 1d4 hours, Heroic Inspiration, monsters' extra damage and effects on a hit, magic and silvered weapons against resistances | [Gameplay › Health and combat](09-gameplay.md#health-and-combat) |

The SRD's own words (conditions, damage types, languages, alignments, abilities and skills) are
built into the engine; the editor shows them as hover texts.

## What is simplified

- **Classes:** see [Classes](#classes) below for what of the SRD 5.2.1's class features is text.
  Wild Shape knows the beasts in the bestiary and on the map, not every beast the hero has seen;
  worn equipment merges into the shape. A summoned creature stays on its map. Of the reactions,
  Shield, Hellish Rebuke, Uncanny Dodge, Deflect Attacks and a monster's Parry are asked or taken by
  rule (Options › Gameplay › Reactions); Retaliation and Indomitable are taken as soon as they fit.
  *Stunning Strike* spends its Focus Point on the first melee hit of a turn, *Open Hand Technique*
  always topples, a turned undead is frightened (and so runs), *Lay On Hands* heals all a creature
  lacks (as far as the pool goes), *Quivering Palm* lands at once. Multiclassing: see [below](#multiclassing). The SRD 5.2.1's 17 feats are definitions ([Gameplay ›
  Feats](09-gameplay.md#feats) says what of each is played). Heroes without a class (projects
  without classes) have a d10 hit die. In a fight spells are cast from the action bar
  ([Spellcasting](09-gameplay.md#spellcasting)).
- **Spells:** the starter library has 160 of the SRD's spells that act in play, each with the SRD 5.2.1's
  name, level, school, casting time, range, components, duration, class lists, dice and text (English and
  German; since 0.42: *Branding Smite* is *Shining Smite*, *Feeblemind* is *Befuddlement*); the story-only
  ones (their text only) and some of little use in this kind of game are left out. Material components need
  a component pouch or any focus (the SRD ties each focus to its classes); a component worth 10 gp or more
  is an item the spell uses up. Areas hit everyone on their tiles. What the engine plays of each spell is
  in [Gameplay › Spellcasting](09-gameplay.md#spellcasting); what stays text: *Eldritch Blast*'s extra
  beams at levels 5, 11 and 17 (one beam), *Command*'s commands other than *Grovel* (prone), *Jump*'s
  distance (jumps are three times as long), *Hunter's Mark* moved to a new quarry, *Magic Weapon*'s +2 and
  +3 at higher slots (+1), *Moonbeam*, *Cloudkill* and *Incendiary Cloud* moved on later turns, *Fear*'s
  dropped weapons and running away, *Befuddlement*'s ban on casting, *Harm*'s lower hit point maximum,
  *Regenerate*'s hit point a turn, *Prismatic Spray*'s seven rays (12d6 of one kind), *Contagion*'s three
  successes or failures (a save each turn), *Power Word Stun*'s 150 hit points (any target is stunned),
  *Sunbeam*'s and *Color Spray*'s blindness for a round (a save each turn ends it), the light a smite or a
  sun spell sheds, choices of a damage type (*Resistance*, *Protection from Energy*: the first of the
  list), *Misty Step*'s range (Self in the text, 30 ft to the aimed tile here). The rituals of the SRD
  are all story spells. A cantrip on a scroll is cast, not learned.
- **Weapon mastery:** the hero's choices are made on the character sheet whenever there are free
  places (and places not chosen follow the weapons in hand); the SRD has them practised during a
  long rest. Tactical Master's Push, Sap or Slow is chosen once in that list and used for every
  attack with a mastered weapon until changed, not asked at each attack. Push moves a foe tile by
  tile and stops at whatever is in the way; Cleave's second foe is the nearest one beside the first.
  Party members don't choose: they use the property of the weapon they hold.
- **Equipment:** a stat block's thrown weapon counts as one (the SRD's monsters carry several: here
  the attack is gone until the weapon is picked up again), and picking up is a step onto it; a lance needs both hands (there are no mounts); a net is thrown instead of an attack, its save is
  rolled at once; helmets give no armor
  class; mounts and vehicles are items (riding is later), and so are trade goods; carrying capacity is
  the SRD 5.2.1's (Strength x 15 lb, dragging up to twice that at 5 ft; the SRD 5.1's variant
  encumbrance went in 0.42, 5.2.1 has none); paying takes the smallest coins first,
  and change comes in gold, silver and copper. A character's armor class is its stat block's (what
  it wears is its look).
- **Monsters:** their attacks act, and since 0.32 so do special actions with recharge, legendary
  actions and traits such as Pack Tactics or Regeneration. Since 0.42 their blocks are the SRD
  5.2.1's: what the stat block's fields hold acts (attacks with their riders, save actions,
  legendary actions, innate spells the library has, initiative); the rest of 5.2.1's traits and
  actions (expertise, conditional extra damage, size limits of a rider, a spell the library lacks)
  is the block's text. Large and bigger creatures take their
  space in fights (2 x 2 tiles for Large, 3 x 3 Huge, 4 x 4 Gargantuan).
  Every character that takes part in fights has a stat block (since 0.42 the values of the
  real-time fights are gone: hit points, damage, defense, a character's own weapon, touch effect,
  wind-up); one without fights as the SRD's commoner. A stat block without attacks attacks with the
  weapon in hand, else unarmed (1d4 + STR, bludgeoning: see below), with its proficiency bonus.
- **Poisons, contagions, curses, traps:** repeated saves of poisons are fixed durations (Crawler
  Mucus 2 rounds, Burnt Othur Fumes 3 rounds, Torpor 14 hours), harvesting poison is not in the
  game; contagions are caught only by the hero and don't spread, Sight Rot's ointment and Cackle
  Fever's laughter ending early are text; what a curse does beyond binding the hero to a cursed item
  is the game's events (a monster's curse, demonic possession: text); traps are disarmed with
  Thieves' Tools (the SRD's Sleight of Hand for the needle and the statue), and those made safe by a
  spike or by leaving them alone need no check once found. Extreme cold and heat, frigid water,
  heavy precipitation, high altitude, slippery and thin ice and strong wind are not in the game;
  suffocation and swimming come with 0.43.0.
- **Lycanthropes** have two forms in the starter library, their SRD 5.2.1 block (`werewolf`) and
  the animal (`werewolf-wolf`; the hybrid forms were retired in 0.35): they change by themselves at dusk and dawn and when a fight starts or ends
  ([Events › Shapes](07-events.md#shapes)), not by spending an action.
- **Encounter budgets** are the SRD 5.2.1's *XP Budget per Character* table (Low, Moderate, High) times the party,
  each companion counted at the hero's level (since 0.42; before, a formula of the engine's own).
- **Difficult terrain** comes from the painted ground's materials and from props marked *Difficult
  terrain* (scenery or placed); weapons with the *Reach* property reach 10 ft.
- **Areas on the grid:** a cone covers about as many tiles in every direction, a line every tile
  its middle passes through ([Gameplay › Spellcasting](09-gameplay.md#spellcasting)).

## Deliberate differences

Where the game plays otherwise than the SRD 5.2.1 on purpose (since 0.42, after the engine was
checked against it rule by rule), in one place:

1. **The grid:** a tile is 5 ft (shown as 1.5 m in every language but English: 30 ft = 9 m); a
   diagonal step costs one tile like any other, and a diagonal step past the corner of a wall is
   allowed unless both tiles beside it are closed (the SRD 5.2.1 counts no corners).
2. **Turn order:** shown as a strip at the top; a tie in initiative goes to the higher Dexterity
   (the SRD leaves ties to the Game Master).
3. **Time:** a round is 6 seconds of the world's clock; the world outside the fight waits and
   catches up when it ends.
4. **Foes at 0 HP** die, or are knocked out when the attacker chooses so (no death saving throws
   for them); the hero and the companions roll death saving throws, in fights and since 0.42
   outside them too.
5. **A knocked-out foe** comes to after an hour of the world's clock (the SRD 5.2.1's Short Rest),
   or sooner when healed; nobody gives it first aid outside a fight.
6. **Rests** are not interrupted; there is no rest with foes near; one Long Rest a day by the clock;
   food and water count only with the project's survival rules on.
7. **Reactions** are asked or taken by themselves (Options › Gameplay › Reactions).
8. **The computer plays the foes:** they flee below a share of their hit points, drink a potion when
   badly hurt (a Bonus Action), lure and keep to their ground; they don't use every legendary action
   or reaction a block has.
9. **Spellcasting focuses:** any focus serves any caster; a component worth 10 gp or more is an item
   the spell uses up.
10. **Coins** weigh nothing; change comes in gold, silver and copper.
11. **Thrown weapons** of a stat block are one weapon, picked up again by stepping onto it; summoned
    creatures stay on their map.
12. **Crafting is instant** (the SRD 5.2.1 takes days of work and the cost); farming, housing, work,
    vehicles' upkeep, weather and needs are the game's own systems.
13. **Suffocation, holding breath and swimming** wait for 0.43.0's water; extreme cold and heat,
    frigid water, heavy precipitation, high altitude, ice and strong wind are not in the game.
14. **Group checks and contests** of the editor's events and scripts are the game's own tools (the
    SRD 5.2.1 keeps contests only inside its rules, as grapple escapes).
15. **Help:** outside fights a companion near who is proficient helps the hero's checks by itself; in
    fights the Help action helps an ally's attack or gives first aid, not a check. A tool and a skill
    together give no advantage; nobody chooses to fail a saving throw.
16. **Alignment and gods** (since 0.42): the hero's alignment is the SRD 5.2.1's nine (two axes), asked
    in the creator, and no class restricts it. The SRD 5.2.1 has no gods and no pantheons: the engine's
    gods are a project's own definitions, chosen in the creator (a cleric must choose one, others may),
    with no rule effect; a cleric's domain doesn't depend on them ([Gameplay › Alignment and gods](09-gameplay.md#alignment-and-gods)).
17. **Bystanders and walking pace** (since 0.42): a character that doesn't *take part in fights* (a
    villager, an animal) is a bystander nothing harms, whatever its stat block says; outside fights
    characters walk at a pace of their own in pixels a second (fights move them by the stat block's
    feet); a weapon's *Long* look and a swing at a tree outside fights are the game's own.
18. **The unarmed strike** deals 1d4 + STR bludgeoning where the SRD says 1 + STR (a monk's Martial
    Arts die replaces it as the SRD says).

## Classes

The twelve classes follow the SRD 5.2.1's class tables, each with its one subclass of the document
(Path of the Berserker, College of Lore, Life Domain, Circle of the Land, Champion, Warrior of the
Open Hand, Oath of Devotion, Hunter, Thief, Draconic Sorcery, Fiend Patron, Evoker), taken at
level 3. What acts is in [Gameplay › Classes and levels](09-gameplay.md#classes-and-levels). These
features are their text only (the sheet marks them *(Text.)*); a feature whose text says *(Text.)*
about one of its parts plays the rest:

- Barbarian: Instinctive Pounce, Brutal Strike and Improved Brutal Strike, Indomitable Might.
- Bard: Countercharm, Magical Secrets (the bard list only), Superior Inspiration, Words of Creation
  (its spells aren't in the library), Cutting Words, Peerless Skill.
- Cleric: Thaumaturge, Sear Undead, Potent Spellcasting, Divine Intervention, Improved Blessed
  Strikes (the 2d8 of Divine Strike act), Greater Divine Intervention, Disciple of Life, Blessed
  Healer, Supreme Healing.
- Druid: Druidic (Speak with Animals isn't in the library), Magician, Wild Companion, Wild
  Resurgence, Potent Spellcasting, Improved Elemental Fury (the 2d8 of Primal Strike act), Beast
  Spells, Archdruid, Nature's Sanctuary.
- Fighter: Tactical Mind, Tactical Shift, Studied Attacks, Heroic Warrior.
- Monk: Uncanny Metabolism, Slow Fall, Empowered Strikes, Acrobatic Movement, Heightened Focus,
  Self-Restoration, Deflect Energy, Perfect Focus, Superior Defense, Fleet Step.
- Paladin: Faithful Steed (Find Steed isn't in the library), Restoring Touch, Smite of Protection,
  Holy Nimbus; the *Blessed Warrior* fighting-style option isn't offered.
- Ranger: Relentless Hunter, Nature's Veil, Precise Hunter, Foe Slayer, Hunter's Lore, Horde
  Breaker, Multiattack Defense, Superior Hunter's Prey; the *Druidic Warrior* option isn't offered.
- Rogue: Thieves' Cant, Steady Aim, Cunning Strike, Improved Cunning Strike, Devious Strikes,
  Elusive, Stroke of Luck, Fast Hands, Second-Story Work, Supreme Sneak, Use Magic Device, Thief's
  Reflexes.
- Sorcerer: Innate Sorcery, Sorcerous Restoration, Sorcery Incarnate, Arcane Apotheosis, Dragon
  Wings, Dragon Companion, and the Metamagic options but Quickened Spell.
- Warlock: Magical Cunning, Contact Patron (its spell isn't in the library), Mystic Arcanum,
  Eldritch Master, Dark One's Own Luck, Fiendish Resilience, Hurl Through Hell, and the invocations
  Ascendant Step, Eldritch Mind, Eldritch Spear, Gaze of Two Minds, Gift of the Depths, Lessons of
  the First Ones, Mask of Many Faces, Master of Myriad Forms, Misty Visions, One with Shadows, Pact
  of the Tome, Repelling Blast, Eldritch Smite, Investment of the Chain Master, Devouring Blade,
  Visions of Distant Realms, Whispers of the Grave (some cast spells the library doesn't have yet).
- Wizard: Memorize Spell, Spell Mastery, Signature Spells, Evocation Savant, Overchannel.

### Multiclassing

Multiclassing follows the SRD 5.2.1 ([Gameplay › Multiclassing](09-gameplay.md#multiclassing)):
the prerequisites (13 in the primary abilities, a class's *Multiclassing* section), the character
level for experience and the proficiency bonus, each class's level for its features, hit dice by
their sides, the proficiencies of *As a Multiclass Character*, Extra Attack not adding up, the
Multiclass Spellcaster table and Pact Magic apart. Where the game decides:

- A spell on two of the hero's class lists is prepared for the first of them with room left; a
  cantrip is cast with the ability of the first class whose list has it.
- *Channel Divinity* (and any resource two classes give under one id) has the uses of the class
  that gives more; the SRD 5.2.1 says nothing of it, the 5.1 did.
- Of several armor class formulas the best counts (the SRD: one at a time).
- A bard's musical instrument of *As a Multiclass Character* isn't given (the game has no
  instrument proficiencies).

## The licence: what your game needs

The SRD 5.2.1 is free to use under **CC BY 4.0**: a game that uses its material must credit it,
with the statement below and with no other credit to the SRD's publisher.

- **Exports** always contain `SRD-5.2.1-ATTRIBUTION.txt` beside the engine's licence, because the
  game runner's rules include SRD text.
- **The credits:** *The SRD's content in the game* on the *Rules* page (on in the example, in the starter
  library and in new projects that start from it) ends the *Credits* page with the attribution.
  `srd_attribution()` returns it for credits a script rolls; the example's ending credits show it.
- **The project check** (Problems) warns when a project has SRD races, backgrounds or stat blocks but the
  setting is off.
- **Trademarks:** the SRD's licence covers no trademarks. Don't call your game a "Dungeons &
  Dragons" or "D&D" game; "uses the SRD 5.2.1", "compatible with fifth edition" or "5E compatible"
  is fine.

The attribution, as the SRD 5.2.1 asks for it (its *Legal Information*):

> This work includes material from the System Reference Document 5.2.1 (“SRD 5.2.1”) by Wizards of the
> Coast LLC, available at https://www.dndbeyond.com/srd. The SRD 5.2.1 is licensed under the Creative
> Commons Attribution 4.0 International License, available at
> https://creativecommons.org/licenses/by/4.0/legalcode.

Part of the SRD's data was taken from [5e-bits/5e-database](https://github.com/5e-bits/5e-database)
(MIT License) by the repository's old import tool, which read the SRD 5.1; what changed with the SRD
5.2.1 was written from the document itself ([The asset library › The SRD 5.2.1
data](11-asset-library.md#the-srd-521-data)).
