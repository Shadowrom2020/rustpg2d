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
| **Monsters** | The SRD 5.2.1's 330 monsters as library characters with their stat blocks, but for ten that only swim ([below](#what-the-library-still-lacks)) (since 0.42: names, numbers, initiative, traits and actions of 5.2.1; renamed ones under their new ids); encounter zones size groups for the party | [Characters › Monsters](06-characters.md#monsters), [Encounters](04-objects-and-zones.md#encounters) |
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
  always topples, *Abjure Foes* takes the nearest foes, *Lay On Hands* heals all a creature
  lacks (as far as the pool goes), *Quivering Palm* lands at once. Multiclassing: see [below](#multiclassing). The SRD 5.2.1's 17 feats are definitions ([Gameplay ›
  Feats](09-gameplay.md#feats) says what of each is played). Heroes without a class (projects
  without classes) have a d10 hit die. In a fight spells are cast from the action bar
  ([Spellcasting](09-gameplay.md#spellcasting)).
- **Spells:** the starter library has 304 of the SRD's 339 spells (those that act in play; 235 until 0.46 added 54, from *Mending* to *Wish*, and 0.48 fifteen more, from *Message* to *Instant Summons*: [the rest](#what-the-library-still-lacks)), each with the SRD 5.2.1's
  name, level, school, casting time, range, components, duration, class lists, dice and text (English and
  German; since 0.42: *Branding Smite* is *Shining Smite*, *Feeblemind* is *Befuddlement*); the story-only
  ones (their text only) and some of little use in this kind of game are left out. Material components need
  a component pouch or any focus (the SRD ties each focus to its classes); a component worth 10 gp or more
  is an item the spell uses up. Areas hit everyone on their tiles. What the engine plays of each spell is
  in [Gameplay › Spellcasting](09-gameplay.md#spellcasting); what stays text: *Eldritch Blast*'s extra
  beams at levels 5, 11 and 17 (one beam), *Jump*'s
  distance (jumps are three times as long), *Hunter's Mark*'s Advantage on Survival checks (nobody rolls one to find a creature; Perception and the new quarry act since 0.46), *Fear*'s
  dropped weapons and running away, *Befuddlement*'s ban on casting,
  *Regenerate*'s hit point a turn, *Prismatic Spray*'s seven rays (12d6 of one kind), *Contagion*'s chosen
  ability and its save against a cure, *Heat Metal*'s choice of the object (metal armor when the target wears it, else
  the weapon in its hand), *Flaming Sphere* rolled over barriers and pits and what it sets alight, *Starry Wisp*'s and the light a smite or a
  sun spell sheds, choices of a damage type (*Resistance*, *Protection from Energy*, *Chromatic Orb*, *Sorcerous Burst*: the first of the
  list, fire for the last two), the pushes and the choice of a mode of the 36 spells added in part 10 (below), *Misty Step*'s range (Self in the text, 30 ft to the aimed tile here). A cantrip on a scroll is cast, not learned.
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
- **Alchemist's fire, acid and holy water depart from the SRD on purpose** (a house rule of this game). The SRD 5.2.1 has the target of each of the three make only a Dexterity saving throw; here the thrower
  makes a ranged attack roll, and a creature that is hit makes the save (the SRD's DC, 8 + Dexterity modifier + proficiency bonus): failed, 1d4 fire damage and it
  burns (acid: 2d6 acid damage; holy water: 2d8 radiant damage, a Fiend or an Undead only); passed, half the damage and no burning. A miss does nothing. An object that is hit makes no
  save. Holy water does nothing to any other creature or to an object, as in the SRD, and they make no save against it.
- **Burning objects:** cloth and wood burn, by the object's material; what has a damage threshold of 5 or more doesn't, as 1d4 could never harm it. An object has no turn: it
  burns at the end of the round. Rainy weather puts out the fires on creatures and objects after a round (the SRD says only *doused*). A *Web* doesn't burn away, and the computer's monsters never aim fire at objects (a devil's *Hurl Flame*, a magmin's *Touch*).
- **Monsters:** their attacks act, and since 0.32 so do special actions with recharge, legendary
  actions and traits such as Pack Tactics or Regeneration. Since 0.42 their blocks are the SRD
  5.2.1's: what the stat block's fields hold acts (attacks with their riders, save actions,
  legendary actions, innate spells the library has, initiative); the rest of 5.2.1's traits and
  actions (expertise, a spell the library lacks; since 0.46 they name 54 spells fewer that it lacks)
  is the block's text. Death bursts, auras and stenches act since 0.46; what they leave out: a balor killed in the Abyss is dead like another, and 24 hours of immunity are the rest of the fight.
  Swallowing acts since 0.48 (seven monsters); left out: crawling out of a dead one costs no movement, a teleport gets out of the tarrasque too, and two in the same creature don't reach each other.
  Text too: a shrieker's *Shriek*, a fire elemental's *Fire Form* (walking through others), an aboleth's victim that dries out (acid every 10 minutes); the body a ghost possesses (it is only Incapacitated, and the ghost gone meanwhile, since 0.48), a gelatinous cube's victim moving
  with it, what rises from the drained (a wight's zombie, a vampire's spawn), a vampire turning itself into a bat or mist in a fight (the forms are characters of their own), a rust monster's *Destroy Metal* (its *Antennae* act since 0.45; *Mending* takes the rust off since 0.46), a roper's tentacle cut through (it can be escaped from), a mummy's victim turned to dust, and a night hag's *Nightmare Haunting* (*Dream* is there since 0.48, but the haunting is not played). An otyugh's and a death
  dog's poison takes hit points off the maximum at each long rest; the death dog's save every 24 hours is made then too. Large and bigger creatures take their
  space in fights (2 x 2 tiles for Large, 3 x 3 Huge, 4 x 4 Gargantuan).
  Every character that takes part in fights has a stat block (since 0.42 the values of the
  real-time fights are gone: hit points, damage, defense, a character's own weapon, touch effect,
  wind-up); one without fights as the SRD's commoner. A stat block without attacks attacks with the
  weapon in hand, else unarmed (1 + STR, bludgeoning, as the SRD's Unarmed Strike), with its proficiency bonus.
- **Poisons, contagions, curses, traps:** repeated saves of poisons are fixed durations (Crawler
  Mucus 2 rounds, Burnt Othur Fumes 3 rounds, Torpor 14 hours), harvesting poison is not in the
  game; contagions are caught only by the hero and the party members and don't spread, Sight Rot's ointment and Cackle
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

## What the library still lacks

The SRD 5.2.1 has 339 spells; the starter library has 304 (part 10 of 0.42 added 36 to the 160 that were there: *Aura of Life*, *Sorcerous Burst*, *Starry Wisp*, *Chromatic Orb*, *Dissonant Whispers*, *Divine Smite*, *Ensnaring Strike*, *Hex*, *Ray of Sickness*, *Faerie Fire*, *Expeditious Retreat*, *Comprehend Languages*, *Calm Emotions*, *Dragon's Breath*, *Flame Blade*, *Mind Spike*, *Bestow Curse*, *Tongues*, *Animate Dead*, *Charm Monster*, *Conjure Woodland Beings*, *Vitriolic Sphere*, *Arcane Hand*, *Mass Suggestion*, *Create Undead*, *Flesh to Stone*, *Conjure Celestial*, *Dominate Monster*, *Earthquake*, *Power Word Heal*, *Weird*, *True Resurrection*, *Goodberry*, *Create Food and Water*, *Heroes' Feast* and *Animal Shapes*; the monsters and subclasses that named one of them as text now cast it or have it prepared; the engine's pieces for the later spells, also in 0.42, added 15 more: *Gust of Wind*, *Compulsion*, *Irresistible Dance*, *Telekinesis*, *Enlarge/Reduce*, *Eyebite*, *Conjure Minor Elementals*, *Animal Friendship*, *Dispel Evil and Good*, *Power Word Kill*, *Divine Word*, *Detect Evil and Good*, *Detect Poison and Disease*, *Searing Smite* and *Fire Shield*, and *Thunderwave* pushes, *Chromatic Orb* asks for its damage type and *Divine Smite* deals its 1d8 more to Fiends and Undead; their second part added 16: *Teleport*, *Teleportation Circle*, *Word of Recall*, *Transport via Plants*, *Tree Stride*, *Find Steed*, *Giant Insect*, *Summon Dragon*, *Animate Objects*, *Conjure Elemental*, *Conjure Fey*, *Holy Aura*, *Globe of Invulnerability*, *Antimagic Field*, *Antilife Shell* and *Foresight*; their third part added the last 8: *Ice Knife*, *Levitate*, *Magic Circle*, *Forcecage*, *Prismatic Wall*, *Reverse Gravity*, *Time Stop* and *Tsunami*). 0.46 added 54, listed [below](#the-54-spells-of-046), and 0.48 [fifteen more](#the-15-spells-of-048). 35 are not in the game.

**Simplified in the 36 that are:** *Aura of Life* gives resistance to necrotic damage to the creatures it is cast on, any number (the caster and the allies within 30 ft) and does not follow them (the 1 Hit Point at 0 is text); *Sorcerous Burst* deals fire (the choice of a damage type is not asked, as for *Protection from Energy* and *Dragon's Breath*); *Dissonant Whispers* does not make the target run; *Hex* gives the extra necrotic damage (the chosen ability's disadvantage is text); *Dragon's Breath* breathes fire; *Starry Wisp* does not light the target or end its invisibility; *Faerie Fire* gives the target Advantage against it through the *Exposed* effect and does not light objects; *Calm Emotions* does the same to every Humanoid in the sphere that fails its save (the choice is made once, not for each creature), and the indifferent are so to all their foes; *Conjure Woodland Beings* and *Conjure Celestial* repeat their damage on the foes who stay in them (*Conjure Celestial*'s healing light is text); *Arcane Hand* stands nowhere (no armor class and hit points of its own, no Difficult Terrain beside the *Interposing Hand*), and each of its uses reaches 120 ft from the caster; *Earthquake*'s fissures and structures are text; *Animate Dead* and *Create Undead* raise the undead chosen beside the caster (the stat blocks of the library, all of one kind; no corpse is needed, *Create Undead* has no black onyx to use up because the library has none); *Power Word Heal* heals everything and ends the five conditions; *True Resurrection* uses up one *Flawless Diamond* (25,000 gp, an item of the library: 250 ordinary diamonds would not fit a bag); *Goodberry* puts ten *Goodberry* items into the bag (each feeds a day and heals 1 Hit Point), *Create Food and Water* ten day-rations and ten waterskins (the library's items), *Heroes' Feast* gives up to twelve creatures resistance to poison damage, immunity to Poisoned and Frightened (ending both when they have them) and a Hit Point maximum 2d10 higher for 24 hours (it uses up ten diamonds), and *Animal Shapes* turns up to six creatures into beasts of Challenge 4 or less (the hero chooses among the beasts he knows, as for *Polymorph*) for 24 hours. Areas hit everyone in them, the caster and the companions too (an Evoker's *Sculpt Spells* spares 1 + the spell's level of the allies in its Evocation spells with a saving throw: the game chooses those nearest to the caster, and they take nothing).

**Simplified in the 15 of the engine's pieces:** *Gust of Wind*'s Line stays where it was cast (turning it with a Bonus Action, the gas and the flames are text); *Compulsion*'s direction is away from the caster or toward it, chosen when it is cast (no Bonus Action to choose another); *Irresistible Dance* does nothing on a successful save (the dance until the end of the target's next turn is text), its Disadvantage on Dexterity saves and attack rolls is text, and the target repeats its save at the end of its turns, not with an action; *Telekinesis* moves creatures only (objects and the fine control are text), straight away from the caster or toward it, and holds them Restrained until the end of the caster's next turn (lifting into the air is text); *Enlarge/Reduce* acts on creatures only and changes no size: *Enlarge* gives 1d4 more weapon damage and Advantage on Strength checks, *Reduce* (a Constitution save) 1d4 less (the Strength saving throws and *Reduce*'s Disadvantage are text); *Eyebite*'s panicked target walks away from the caster on each of its turns (the Dash and the end at 60 ft out of sight are text), and a creature that saved can be chosen again; *Conjure Minor Elementals* adds its 2d8 to every weapon hit, of the damage type chosen when it is cast (not at each attack; the limit to creatures inside the Emanation is text), and makes the ground around the caster Difficult Terrain for foes; *Animal Friendship*'s charm does not end when the beast is hurt; *Dispel Evil and Good*'s *Break Enchantment* and *Dismissal* are text; *Divine Word*'s banishing of Celestials, Elementals, Fey and Fiends is text; *Detect Poison and Disease* senses poisons and poisonous creatures (magical contagions are text); *Thunderwave*'s push of unsecured objects and its boom are text.

**Simplified in the 16 of the pieces' second part:** *Teleport*, *Teleportation Circle* and *Transport via Plants* take the party to a place of the world maps it has found (the window asks which); in a fight, *Teleport*, *Transport via Plants* and *Word of Recall*'s return (a casting time of one action) move the caster to a free square of the map instead, within the spell's range (shown on the grid; *Teleport*'s 10 ft: the SRD's range is whom it takes along, the game reads it as how far it goes), or anywhere for a range of Self, as *Misty Step* does, and a monster with such a spell hops toward its target, or away from melee when it is hurt (spells of a minute or more stay out of fights): the familiarity table and its mishaps, the sigil sequences and the plants are text, and *Teleportation Circle* is cast in 1 minute and uses up five bottles of ink (50 gp) with the portal open at once; *Word of Recall* has two ways, *Make this place the sanctuary* (a cast marks where the caster stands) and *Return to the sanctuary* (the party goes back to that spot); *Tree Stride* is one step to a tile within 500 ft on the same map, once per casting (no trees needed: the map has no kinds of tree); *Find Steed*, *Giant Insect*, *Summon Dragon* and *Animate Objects* summon creatures whose Armor Class, Hit Points, damage and number of attacks grow with the slot, with the caster's spell attack bonus and save DC: riding the steed, its Life Bond and its bonus actions, the insects' and the dragon's chosen resistances and *Animate Objects*' Large and Huge objects are text, and *Animate Objects* animates as many Medium objects as the caster's spellcasting modifier; *Conjure Elemental*'s spirit stands on the aimed tile: the foes within 5 ft of it save or take 8d8 and are Restrained, and so does a foe that enters the area or starts its turn there (8d8 each time, not the repeat's 4d8; the limit of one Restrained creature is text); *Conjure Fey*'s spirit is no creature on the map: the caster makes its attack (3d12 + the modifier psychic, Frightened for a round) at once and again as a Bonus Action; *Holy Aura* gives up to twelve creatures within 30 ft (the caster and the allies) Advantage on saves and attackers Disadvantage, and stays on them (it does not follow the caster; the blinding of Fiends and Undead is text); *Globe of Invulnerability* stops spells of level 5 or lower (one more a slot level above 6) cast from outside on anyone inside (areas that reach in are not cut); *Antimagic Field* stops all casting inside it and every spell from outside on those in it (magic items, ongoing spells and portals are text); *Antilife Shell* keeps the caster's foes but Constructs and Undead from moving into it in a fight (reach weapons are text); *Foresight* gives Advantage on every D20 test and attackers Disadvantage for 8 hours.

**Simplified in the 8 of the pieces' third part:** *Ice Knife*'s burst (a Dexterity save round the target, 2d6 cold, 1d6 more a slot level) follows the attack, hit or miss; *Levitate* lifts a foe (a Constitution save) or the caster or an ally: who hangs in the air can't move, isn't reached by melee from the ground and falls when it ends (no falling damage for *Levitate*; moving along a wall or ceiling is text); *Reverse Gravity* lifts everyone in its Cylinder who fails a Dexterity save and drops them for 10d6 when it ends (the objects, the ceiling and the 100 ft are text); *Magic Circle* keeps one kind of creature, chosen when it is cast, out of its Cylinder in a fight (its Disadvantage, the immunity to charm and the inverted circle are text), cast in a minute outside fights, ready for the next one; *Forcecage* is a cage round the aimed tile: the eight tiles round it stop walking both ways (not sight or shots), whoever stands on them is pushed out, and one teleporting out saves on Charisma first (the box form and the Ethereal Plane are text); *Prismatic Wall* is a wall 30 ft long that doesn't block: a foe passing through it saves once on Dexterity against its five layers of 12d6 (fire, acid, lightning, poison, cold; the Indigo and Violet layers, the blinding and the globe form are text); *Time Stop* gives the caster 1d4 + 1 turns in a row, and ends when an attack, a spell or damage of the caster reaches another creature (the 1,000 ft from where it was cast is text); *Tsunami* is a wall of water 60 ft long that strikes those in its line (6d10, a Strength save, half on a success) and moves 50 ft a round straight away from the caster, sweeping those in its way along (each struck again at 6d10: the falling damage and the height that shrinks are text); cast in a minute, it can only open a fight (the casting begun before the foes noticed). The objects stand in the world as props of the library: the cage's bars, the wall's prismatic light, the wave.

### The 54 spells of 0.46

The other 104 spells of the SRD were looked at one by one: 54 do something this game can show, most by a script function of the library's `library.rhai` that travels with the spell
([Scripting](08-scripting.md)). A spell that asks for a place outside a fight waits for a click (*Click a target*); in a fight it is aimed at a tile like any other.

| Spell (level) | What it does here |
|---|---|
| *Druidcraft*, *Elementalism*, *Prestidigitation*, *Thaumaturgy* (0) | What of them does something here: a candle, torch or brazier lit or put out (*Elementalism* only lights), an open door blown shut (*Elementalism*) or a door worked by an unseen hand and a voice that gives Advantage on Intimidation (*Thaumaturgy*), the weather told (*Druidcraft*: the weather there is, the game knows no forecast). Their pure flourishes (a smell, a tremor, sand that dances) are not offered. |
| *Mage Hand* (0), *Unseen Servant* (1) | Use a door, a lever, a chest or an item from afar (30 and 60 ft); what is locked stays shut. *Unseen Servant* lights and puts out fires too. Used again while it lasts (an action; the servant's a bonus action). |
| *Mending* (0) | Takes the rust a rust monster left off one piece of gear a point at a time, or makes a damaged or broken object beside the caster whole: a broken door is shut and can be used again, its lock stays open. What vanished when it broke is gone. |
| *Minor Illusion* (0), *Silent Image* (1), *Major Image* (3) | A crate, a hedge, a boulder that nobody sees through; *Major Image* can be moved. Nobody studies them to see through them, and only what they look like is there. |
| *Create or Destroy Water* (1) | Everyone drinks and the empty waterskins in the bag are full, or a rain puts out the fires around a place; destroying water and fog is text. |
| *Disguise Self* (1), *Seeming* (5) | Whoever is hostile only for a faction's standing or a grudge leaves the party alone, unless its passive Investigation reaches the spell's DC. Creatures that attack everybody still do. |
| *Floating Disk* (1) | 500 lb more to carry for an hour. |
| *Speak with Animals* (1), *Speak with Plants* (3) | The beasts near say who or what is near and where, a hostile one may let itself be talked round (Animal Handling); the plants say who walks over their roots. |
| *Alter Self* (2) | Another face (as *Disguise Self*) or natural weapons of 1d6; the third form needs water to swim in. |
| *Arcane Lock* (2) | Locks a thing that has a lock, for good; *Knock* and its key open it. The gold dust is *Diamond Dust* (25 gp). A door without a lock can't be held. |
| *Augury* (2), *Divination* (4), *Commune*, *Contact Other Plane* (5) | An answer read from the map and the hero's state: one, one, three or five questions (danger, treasure, a quest). Asked again on the same day they may stay silent. *Contact Other Plane* hurts the mind on a failed save. |
| *Detect Thoughts* (2) | Tells the minds near, or reads one that fails its save. |
| *Enthrall* (2) | -10 on Perception for a minute; in a fight Advantage on the save instead of its success. |
| *Locate Animals or Plants*, *Locate Object* (2), *Locate Creature* (4) | The way and the steps to one of the kinds this map has; not beyond it. |
| *Phantasmal Force* (2) | 2d8 psychic at the start of each of the target's turns, until its Investigation check sees through it. |
| *Rope Trick* (2), *Tiny Hut* (3), *Magnificent Mansion* (7) | A short rest, a long rest, a long rest with a meal, wherever one is; not in a fight. |
| *Zone of Truth* (2) | Who fails can't lie: in a contest its Deception fails. |
| *Blink* (3) | On a d6 of 4 or more out of the world until its next turn. |
| *Clairvoyance* (3), *Arcane Eye* (4), *Scrying* (5) | The camera goes to the place or the creature and the map is uncovered there, this map only. The eye goes on for as long as its caster concentrates. |
| *Gaseous Form* (3) | Mist: no attack, no spell, resistance to blows, slow flight. Cast again it ends for free. |
| *Wind Walk* (6) | Takes the party to a place of the world maps it has found, as *Teleport* does; as clouds over one map it is text. |
| *Plant Growth* (3) | Ground that costs double (the SRD: four times); the year of better harvests is text. |
| *Sending* (3) | A party member who waits elsewhere hears it and comes. |
| *Speak with Dead* (3) | Five questions to a corpse within reach, once in ten days. |
| *Fabricate* (4) | Opens the crafting of one of the stations without the station. |
| *Resilient Sphere* (4), *Maze* (8) | One creature out of everybody's reach: a Dexterity save, or none and an Investigation check of 20 to come back. |
| *Commune with Nature* (5) | Uncovers the map around and tells what lives there. |
| *Geas* (5) | Charmed and no longer hostile, for 30 days and longer from higher slots; the 5d10 of disobeying are text. It takes a minute: not in a fight. |
| *Mislead* (5) | Invisible; the double is text. |
| *Modify Memory* (5) | Charmed and Incapacitated until hurt; the new memory is text. |
| *Etherealness* (7) | Out of the world for up to 8 hours: nobody sees, reaches or is reached. Two more creatures a slot level above 7 (the SRD: three). Cast again it ends for free. |
| *Control Weather* (8) | The weather of the map, which stays after the spell. |
| *Glibness* (8) | A Charisma check's d20 counts 15 at the least. |
| *Shapechange*, *True Polymorph* (9) | A shape of the bestiary: any but constructs and undead for the caster, any for a creature. No spells in the shape. |
| *Wish* (9) | Another spell of a list of eight, everybody whole again, a resistance for good, or an object (plate armor, diamonds, gold). No stress and no other wishes. |

What names such a spell now casts it: the monsters' lists, the SRD's classes (always prepared, invocations), species traits and magic items. The computer's
creatures cast in a fight what they can judge (*Modify Memory*, *Maze*, *Resilient Sphere*, *Phantasmal Force*); the rest of their list is for events and scripts.

### The 15 spells of 0.48

Thin versions of spells that looked to have nothing to act on, built as the 54 were (script functions of the library's `library.rhai`, or the engine's pieces).

| Spell (level) | What it does here, and what is simplified |
|---|---|
| *Message* (0) | A click on a character within 120 ft talks to it as if the party stood beside it: its dialog and quest steps run. The reply is that dialog (no whisper back and forth of its own), and walls don't stop it outside fights. A hostile creature does not answer. One of the library's merchants, the innkeeper too, only answers to come to the counter; a merchant of your own, whose shop opens when talked to or through a choice of its talk, opens its shop from afar. Party members and the dead are not taken. |
| *Animal Messenger* (2) | Needs a friendly beast within 30 ft. It reaches only a party member who waits elsewhere (as *Sending*), who comes at once: no travel time, no message of your own words, and no longer duration from higher slots. |
| *Hallucinatory Terrain* (4) | A wood, a field of rocks or a thicket that nobody sees through, on a patch of 30 ft (the SRD: 150 ft) around the caster. Cast in 10 minutes (not in a fight), it is gone when the map is left. Nobody studies it to see through it. |
| *Creation* (5) | A barrier 10 ft long of wooden crates or of boulders, two tiles ahead of the caster, that stops walking and sight for 12 hours (the SRD: 24 hours for vegetable matter) or until the map is left. It is an obstacle, not a thing you can take, sell or use; gems and metals are text. |
| *Dream* (5) | *A message* reaches a party member who waits elsewhere, who comes (as *Sending*). *A nightmare* reaches only a hostile creature of this map (a Wisdom save, else 3d6 psychic); the lost rest, and the caster's choice of who is the messenger, are text. |
| *Legend Lore* (5) | A task of the journal (its goal now), or a chest or creature of this map (where it is, whether it means harm): there is no lore of its own. 250 gp of incense are used up (25 of the library's incense); the four ivory strips are not asked for. |
| *Reincarnate* (5) | Raises a dead companion within 10 days with 1 Hit Point, as *Raise Dead* does. The species stays as it was. The oils are ten diamonds (1,000 gp), used up. |
| *Project Image* (7) | The camera goes to the place clicked and uncovers the map there, this map only (the SRD: 500 miles); somebody who stands there is talked to (as *Message* does, then the double is done with). Otherwise click again to send it on; *Esc* ends it. The double is not seen, takes no damage and casts nothing. |
| *Gentle Repose* (2, ritual) | The body of a dead party member, carried or lying on this map (from several you choose), keeps for 10 days: it doesn't decay, and the days don't count for the time limits of *Revivify*, *Raise Dead* and the others. Other bodies are not taken. Its two copper pieces are text, and "it can't become undead" too. |
| *Phantom Steed* (3, ritual) | No horse is seen and nobody mounts: the creature's own Speed rises by 70 ft for 1 hour (100 ft for one who walks 30; other boons add to it). It ends when the rider takes damage, attacks, deals damage or casts a spell. |
| *Meld into Stone* (3, ritual) | No stone is needed. The caster is out of the world for 8 hours: not seen, not reached, and unable to walk. Cast again it ends for free. Nothing destroys the stone, so nobody is thrown out of it. |
| *Imprisonment* (9) | A Wisdom save, or the creature is gone for good with everything it has (no body, no loot), and counts as defeated. The prisons' kinds, the condition that frees it and the statuette (5,000 gp) are text. Cast in 1 minute, it opens the fight as *Geas* does. A party member can't be imprisoned, nor one who can't die. |
| *Secret Chest* (4) | A store of 12 stacks (the SRD: 12 cubic feet) that lies on no map. The casting opens it and puts a *Chest Replica* into the caster's bag; using the replica opens it again anywhere, in a fight for the action. Cast again, it is the same chest. The chest and the replica of rare materials (5,000 and 50 gp) are text, and so is the chance that the spell ends after 60 days. No figure of the chest is seen. |
| *Demiplane* (8) | A store of 64 stacks: the room behind the door. Nobody goes in, and the door is gone once the window is closed (the SRD: 1 hour), so each look into the room is a casting. It is always the same room; there is only one. |
| *Instant Summons* (6, ritual) | Marks a thing the caster carries that weighs up to 10 lb and leaves a *Summoning Sapphire* in the bag. The sapphire of 1,000 gp is ten diamonds, used up when the thing is marked. Using it, by whoever has it and in a fight for the action, brings the thing into their bag from a store of the party's, an opened container, a corpse or the ground of any map, and the sapphire is gone. When somebody carries the thing the sapphire stays whole (the SRD: it is crushed), and names the bearer if it is one of the party here. Each casting marks one more thing. A mark means the kind of thing: of two equal swords either may come. |

### The 35 spells it lacks

- **Nothing in this game for them to act on:** *Identify* (no unidentified items), *Illusory Script*, *Purify Food and Drink* (no spoiled food),
  *Arcanist's Magic Aura*, *Nondetection*, *Telepathic Bond* (the party always hears each other), *Find the Path* (the journal and the map lead the way), *Sequester*.
- **Water to swim in, walk on or part:** *Water Breathing*, *Water Walk*, *Control Water*.
- **The map changed while it is played** (walls, ground, terrain): *Stone Shape*, *Passwall*, *Move Earth*, *Mirage Arcane*.
- **A ward that waits for somebody** (an event the hero lays): *Alarm*, *Magic Mouth*, *Glyph of Warding*, *Symbol*, *Programmed Illusion*, *Contingency*, *Private Sanctum*, *Forbiddance*, *Hallow*,
  *Guards and Wards*, *Antipathy/Sympathy*.
- **Another plane:** *Plane Shift*, *Gate*, *Astral Projection*.
- **A second body or somebody new for good:** *Clone*, *Simulacrum*, *Magic Jar*, *Awaken*, *Planar Binding*, *Planar Ally*.

**Monsters left out until there is swimming:** the beasts that only swim (a walking speed of 5 or 10 ft beside
their Swim Speed) are not in the starter library since 0.42, because the game has no water to swim in: `octopus`,
`giant-octopus`, `piranha` (the SRD 5.1's quipper), `swarm-of-piranhas`, `seahorse`, `giant-seahorse`, `reef-shark`,
`hunter-shark`, `giant-shark` and `killer-whale`. So no druid is offered one as a Wild Shape, no *Polymorph* or *Animal
Shapes* turns anyone into one, and no encounter or map can place one (a project that took them from an older library keeps them). Their 3D models stay in the library. Beasts that
swim and walk (crocodiles, frogs, crabs, the hippopotamus, the plesiosaurus) stay, as do the monsters of the water that
walk on land (the aboleth, merfolk, the merrow, the sahuagin).

**Magic items:** the SRD 5.2.1 names 16 the library lacked. Built (14): *Bead of Nourishment*, *Cloak of Invisibility*, *Elixir of Health*, *Potion of Invulnerability*, *Potion of Vitality* (the 24 hours of maximum Hit Dice are text), *Quarterstaff of the Acrobat* (+2; the light, the form, the deflection and the throw are text), *Rod of Resurrection* (outside a fight a use casts *Resurrection*, the first of its spells, on a fallen companion; in a fight the cast window offers *Heal*, because *Resurrection* takes an hour to cast), *Sentinel Shield*, *Shield of the Cavalier* (+2 AC; the bash and the field are text) *Thunderous Greatclub* (Strength 20 and 1d8 thunder; the clap and the earthquake are text), *Energy Bow* (+1, its arrows of force made as it is drawn: no ammunition; their light, the *Arrow of Restraint* and the *Arrow of Transport* are text), *Gloves of Thievery* (+5 to Sleight of Hand checks, named in the roll's line), *Hat of Many Spells* (a wizard's spell the wearer doesn't know, once a dawn, with an Arcana check against 10 + the spell's level first; it spends a slot of the spell's level, and a failure picks one of the SRD's mishaps by its weight: the creature, the bats, and the portal are told as text, the gem worth 50 GP is a ruby) and *Weapon of Warning* (Advantage on Initiative for its wearer and the allies within 30 ft; waking the sleeping is text). Not built: *Potion of Longevity* (the hero's age: the game has none) and *Sending Stones* (*Sending* reaches only those of the party).

Since 0.46 the *Hat of Disguise*, *Helm of Telepathy*, *Medallion of Thoughts*, *Crystal Balls*, *Luck Blade*, *Ring of Three Wishes*, *Ring of Animal Influence*, *Oil of Etherealness*, *Staff of the
Woodlands*, *Staff of the Magi*, *Orb of Dragonkind* and the potions of *Clairvoyance*, *Gaseous Form* and *Mind Reading* cast the spells their texts name.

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
    child, an animal), and since 0.46 a villager who would run and has no quarrel with the party, is a bystander nothing harms (a poison neither), whatever its stat block says; outside fights
    characters walk at a pace of their own in pixels a second (fights move them by the stat block's
    feet); a weapon's *Long* look and a swing at a tree outside fights are the game's own.

## Classes

The twelve classes follow the SRD 5.2.1's class tables, each with its one subclass of the document
(Path of the Berserker, College of Lore, Life Domain, Circle of the Land, Champion, Warrior of the
Open Hand, Oath of Devotion, Hunter, Thief, Draconic Sorcery, Fiend Patron, Evoker), taken at
level 3. What acts is in [Gameplay › Classes and levels](09-gameplay.md#classes-and-levels). These
features are their text only: the player reads *Not played out by the game: for the story only.* with them (their
definition is ticked *Text only*, since 0.45); a feature whose text says of one of its parts that it is not played out
by the game plays the rest:

- Barbarian: Instinctive Pounce, Brutal Strike and Improved Brutal Strike, Indomitable Might.
- Bard: Countercharm, Magical Secrets (the bard list only), Superior Inspiration, Words of Creation
  (its spells aren't in the library), Cutting Words, Peerless Skill.
- Cleric: Thaumaturge, Sear Undead, Potent Spellcasting, Divine Intervention, Improved Blessed
  Strikes (the 2d8 of Divine Strike act), Greater Divine Intervention, Disciple of Life, Blessed
  Healer, Supreme Healing.
- Druid: Magician, Wild Companion, Wild
  Resurgence, Potent Spellcasting, Improved Elemental Fury (the 2d8 of Primal Strike act), Beast
  Spells, Archdruid, Nature's Sanctuary.
- Fighter: Tactical Mind, Tactical Shift, Studied Attacks, Heroic Warrior.
- Monk: Uncanny Metabolism, Slow Fall, Empowered Strikes, Acrobatic Movement, Heightened Focus,
  Self-Restoration, Deflect Energy, Perfect Focus, Superior Defense, Fleet Step.
- Paladin: Faithful Steed (Find Steed isn't in the library), Restoring Touch, Smite of Protection,
  Holy Nimbus; the *Blessed Warrior* fighting-style option isn't offered.
- Ranger: Relentless Hunter, Nature's Veil, Precise Hunter, Foe Slayer, Hunter's Lore, Horde
  Breaker, Multiattack Defense, Superior Hunter's Prey; the *Druidic Warrior* option isn't offered.
- Rogue: Thieves' Cant (an event's condition *Has feature* and `has_feature("thieves-cant")` give those who know it a line
  of their own, since 0.45), Cunning Strike, Improved Cunning Strike, Devious Strikes, Elusive, Stroke of Luck, Supreme
  Sneak, Use Magic Device, Thief's Reflexes. *Steady Aim*, *Fast Hands* (but picking a pocket) and *Second-Story Work* act
  since 0.45.
- Sorcerer: Innate Sorcery, Sorcerous Restoration, Sorcery Incarnate, Arcane Apotheosis, Dragon
  Wings, Dragon Companion, and the Metamagic options but Quickened Spell.
- Warlock: Magical Cunning, Mystic Arcanum,
  Eldritch Master, Dark One's Own Luck, Fiendish Resilience, Hurl Through Hell, and the invocations
  Ascendant Step, Eldritch Mind, Eldritch Spear, Gaze of Two Minds, Gift of the Depths, Lessons of
  the First Ones, One with Shadows, Pact
  of the Tome, Repelling Blast, Eldritch Smite, Investment of the Chain Master, Devouring Blade.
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
