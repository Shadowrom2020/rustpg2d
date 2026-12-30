# 9. Gameplay systems

The engine brings the systems of a classic action RPG. You switch on what your game needs and fill
it with content; most systems are set up in definitions and the game's settings and driven by triggers.

## The view

The game shows the world isometrically: from the south-east and 30° from above, a tile of the map
as a 64 × 32 diamond, characters and props standing upright. Maps, collision, paths and the
fight's squares are the same square grid as in the editor; only the drawing turns. The movement
keys follow the screen (up = up the screen, the map's north-west), clicks pick what is drawn under
the cursor, and the map's border fades into its background colour.

Walls and counters stand as solid blocks (props *Drawn as a block*: the starter library's
building and dungeon walls, windows and pillars, 48 pixels high, and its counter, 20). A block
that hides the hero, as the screen shows it (its box covers the hero's figure or the room of about
a tile kept around them: their tile and the one they walk to next), is cut down to a low stub, so
the hero stays visible inside a room or behind a counter; the rest of the wall keeps standing.
The cut takes the next piece of the same straight wall with it, so it ends in a clean step, and a
piece once down comes back up only when the hero is clearly out from behind it, so walking along
a wall doesn't flicker. Wares on a counter lie on its stub; a window on a wall goes with it while
it is cut down. In a fight the one whose turn it is is kept in view the same way. Houses are 3D buildings made
from their measurements (props with a [*Building*](05-database.md#props)): walls, a roof, doors,
windows and chimneys turned with the view like everything else. Rooms have thin walls along their
back (north and west) sides and are open to the front, as in the classic isometric games.
Buildings and other 3D props cast a shadow on the ground, down and to the right, with a soft darker patch right under them, and so do props drawn as pictures (the willows, the palms and some plants): their picture laid along the sun. Props, trees and
buildings that stand in front of the hero, a companion or a foe near the hero turn see-through
while they cover them, and solid again afterwards, so nobody disappears behind a house or a tree. Props also turn
see-through over someone near the hero who has something to say (a quest giver behind a market stall), who can then be
clicked through them.
What counts is where a prop really is on the screen: a 3D prop's whole model, also where it
reaches beyond its hitbox (a market stall's awning over whoever stands behind its counter).

## Health and combat

![A turn-based fight on an open meadow of the Wilds: the turn order, the reachable tiles, the cursor on a wolf with the chance to hit and the action bar](../images/game-combat.webp)

The **status frame** at the top left shows a small portrait of the hero as dressed, the name with the
**armor class** beside it (`AC 16`, counted as the character sheet counts it), the
**HP bar** with the hit points (`34 / 44`), a caster's spell slots (a pip per slot by level), the experience bar and the ammunition of an
equipped bow or crossbow.

Fights follow the SRD 5.2.1's combat rules **in turns**, on the map where they happen; exploring
stays real-time ([Player's guide › Fighting](15-players-guide.md#fighting)). A round is six
seconds of the world's time: the clock stands still during a fight and moves on six seconds a
round ([Time of day](#time-of-day)).

- **A fight starts** when a hostile character notices the player or a companion (within its
  *Sight*; darkness shortens it, and a sneaking hero has to beat its Perception), when the player
  attacks one in sight (Attack, or a click on it), shoots at it, casts a combat spell at it (the
  action bar's *Cast*, the Spells tab), or with the *Start fight* action / `start_combat()`. A fight
  the hero starts keeps their move: when their first turn comes (by initiative, as the SRD has it),
  it is aimed at the enemy it was meant for (the attack, or the spell with its area), one confirm
  away; the spell's slot is spent when it is cast. Every character within 12
  tiles that is hostile to the player **and knows of the party** joins: it is hunting already, or it
  notices the hero or a companion now (within its *Sight*, behind trees and walls only when closer
  than half of it; when the hero strikes first, also those the hero sees). The others go on with
  what they were doing and join when they notice the party. *Start fight* / `start_combat()` takes
  every hostile character near. The companions and characters of factions hostile to the enemies
  (the village guards against bandits) fight on the player's side. **Every party member on the map**
  who is up joins the hero's fight, however far it stands, also one told to *Stay* (since 0.44: the
  party tells each other as a free action); it rolls initiative as the others and walks towards the
  fight on its turn (the camera goes to it). Summoned creatures and the characters of friendly
  factions join only within the 12 tiles. A far member is judged for **surprise** as the rule judges
  every member: when monsters ambush the party, one that can't see any of them is surprised.
- **Surprise** (the SRD's rule: a creature that notices no threat): when the player strikes first
  **while sneaking**, the hero's Stealth roll (made when the sneaking began) and the companions'
  count, and each enemy whose passive Perception is below every roll is surprised: it rolls its
  initiative with **disadvantage** (the SRD 5.2.1; it no longer loses the first round). When none noticed them, the hero is still **hidden**: their first attack has
  advantage. Striking first **without sneaking** (a shot or a spell from afar, at night, from behind
  a corner), the enemies that hadn't noticed the hero (not hunting, the hero beyond their sight)
  are surprised; those that see them aren't (*Unnoticed* in the fight log).
  The other way round, when monsters start a fight while the hero can't see any of them (behind
  walls or trees), they roll Stealth against each party member's passive Perception. The fight log
  shows the lowest roll and who is surprised.
- **Initiative:** everyone rolls d20 + DEX (a monster its stat block's *Initiative*, SRD 5.2.1: the
  werewolf +4, an ancient red dragon +14); with **disadvantage** when surprised or incapacitated,
  with **advantage** when invisible or hidden (and with *Feral Instinct*); exhaustion lowers it like
  every d20 test. The turn order bar at the top shows it with everyone's
  hit points, right of the hero's status frame: with many fighters its boxes narrow, then go on in a
  second row (and more) below the first. A companion placed with a name of its own goes by it there,
  in the fight's log and in its windows (`dagny`: *Dagny*); others by their definition's name. Everyone steps onto the middle of their tile (a tile is 5 ft).
- **A turn:** moving up to the speed (30 ft = 6 tiles; the race's speed; conditions slow it),
  **one action**, **one bonus action** and **one reaction** a round. Diagonal steps cost 5 ft like
  straight ones, also past a wall's corner or a creature (only two walls touching at a corner can't
  be squeezed through); **difficult terrain** (materials with *Difficult terrain*, e.g. mud, deep snow;
  for a big creature also a narrow opening sized for one a size smaller, *Space* below) costs double. Characters can pass through allies, not through foes.
- **Items on the ground** in a fight: a right-click on them (or E with the cursor there) picks them
  up, from next to them (it walks there first when farther); stepping onto items picks them up too.
  It is free: no action. The hero puts them into the bag, a party member it plays into its own.
- **Actions** (the SRD 5.2.1's names): *Attack* (stat blocks with Multiattack attack several times), *Magic*
  (a spell; the old *Cast a Spell*; `turn action cast` still works), *Dash* (the speed again), *Disengage* (no
  opportunity attacks this turn), *Dodge* (attacks against it have disadvantage when it sees the
  attacker, and its DEX saving throws advantage; lost while it is incapacitated or its speed is 0),
  *Help* (an ally's next attack against a foe next to you has advantage), *Hide* (a DC 15 Stealth
  check, out of sight: hidden on a success, and the total is what a seeker's Wisdom (Perception) has
  to reach; a foe whose passive Perception reaches it finds the hider at the start of its turn;
  unseen until it attacks or casts a spell with words),
  *Ready* (a window: the **attack**, made when a foe comes within reach, or a **spell** that targets
  a creature, cast at the first foe that comes within its range; the spell's slot is spent at once,
  since 0.46 as the turn's one slot and with a costly component the spell uses up, and
  it is held with concentration: a hit that breaks it, or the next turn, loses it; since 0.46 readying is casting: silence, an antimagic
  field, a rage and a beast's shape prevent it, *Slow* may spoil it, and it ends the caster's own *Invisibility* or *Sanctuary*, and a foe with *Counterspell* that sees it may
  counter it then: nothing is held, the action is gone, the slot isn't), *Search* (a
  Wisdom (Perception) check: each hidden foe whose Hide total it reaches is found),
  *Utilize* (an item from the inventory; the old *Use an Object*). *Grapple* and *Shove* are the
  **Unarmed Strike**'s options (SRD 5.2.1): each takes one attack of the Attack action (a fighter with
  several attacks can strike with the others), needs a free hand for a grapple ("No free hand"), and
  the target makes a STR or DEX saving throw (the better of its two) against DC 8 + the attacker's
  STR modifier + its proficiency bonus: on a failure it is grappled, or knocked prone / pushed a
  tile; only a target at most one size larger ("Too big"). *Influence* and *Study* are not actions
  of their own here: dialogs and checks outside fights do that work. A grappler **drags** the grappled creature along when it walks,
  at half speed unless the creature is two or more sizes smaller; *Grapple* on the creature you hold
  lets it go (free). *Help* aimed at an
  ally at 0 HP next to you is **first aid**: a healer's kit in the bag makes it stable at once (one
  of the kit's ten uses), else a Medicine check against DC 10 does. Aimed at an ally whom *Sleep*, *Hypnotic Pattern* or a
  dragon's Sleep Breath holds, it **shakes** them awake or out of it (since 0.45); an ally with a cloaker over its head is
  freed by a Strength (Athletics) check. Allies the AI plays, and foes with some wits, do it by themselves. While a monster's hit holds you
  (grappled or restrained, with an escape DC), or any grapple holds you, *Grapple* becomes
  **Escape** (the action): Athletics or Acrobatics (the better one) against the escape DC, which for
  a grapple by a creature is its grapple DC; held characters the AI plays try it when no foe is in reach. Drawing or
  stowing a weapon (or putting on a ring, a cloak…) in a fight is free once a turn, a second change
  takes the action; a shield takes the action, and body armor, clothing and helmets can't be changed
  in a fight. The **bonus action**
  is the off-hand attack (two-weapon fighting): with a light weapon in each hand, the left hand's
  attacks after the Attack action, without the ability modifier on its damage (a negative one
  counts; the fighting style *Two-Weapon Fighting* adds it). Both weapons must be *light* (the
  action bar says so when they aren't); a thrown one (a dagger, a handaxe) may be thrown instead of
  striking, and lands like any thrown weapon (picked up again, it goes back into the left hand).
  Characters the AI plays use it too when they hold two light weapons.
- **Attacks** roll d20 + the ability modifier (STR for melee, DEX for ranged; a *finesse* weapon
  the better of both) + the proficiency bonus (only with a weapon the attacker is proficient with,
  see [Equipment and money](#equipment-and-money)) against the target's **armor class**. A natural 20 always hits and is a **critical hit**
  (the damage dice twice; a *keen* weapon on 19 or 20 too), a natural 1 always misses. Damage is
  the weapon's **dice** (*Damage dice* on the item form) + the modifier, of its damage type through
  the target's resistances. Characters attack with their stat block's attacks; without them with
  their weapon or *Damage* (1 = 1d4 … 5 = 1d12, +2 to hit).
- **Shots in flight:** an arrow, a bolt, a thrown weapon or a spell's bolt (its *projectile*) flies
  in a straight line from the hand that shoots, throws or casts to the target's **chest**, at any
  height: from a pier down to the quay, up to a troll's chest or down to a halfling's. A miss flies
  past the target by its shoulder and on for two tiles. A creature without hands (a rat, a spider)
  shoots or breathes from the front of its body at its chest's height, and one without a spine in its
  model is aimed at the middle of its body. A spell cast at a spot or an area flies to the ground there
  (onto a deck's top). Only the look: the roll decides as before, at the same moment. The damage number, the flash and the fall show
  when the shot arrives, a spell's bolt's too (since 0.46).
- **Monster attacks in full:** a stat block's attack can do more damage of other types (a red
  dragon's bite: piercing plus 2d6 fire, each part through the target's resistances) and something
  on a hit: a saving throw against a condition (a wolf's bite: DC 11 STR or prone; a ghoul's claws:
  DC 10 CON or paralyzed for a minute) or against more damage (a giant spider's bite: 2d8 poison, half
  on a success), or a grapple with its escape DC (a constrictor snake). The SRD import gives the
  monsters theirs (67 attacks with more damage, 85 effects on a hit in 65 attacks); the stat block
  form edits them (*on a hit*).
- **Magic and silvered weapons:** a resistance or immunity "from nonmagical attacks" (a ghost's,
  a werewolf's) doesn't cover a hit with a magic weapon or magic ammunition (+1 Arrows), a spell or
  a monster with the *Magic Weapons* trait; one "that aren't silvered" doesn't cover a silvered
  weapon or silvered ammunition either (the item form's *Silvered*; the library has a Silvered Dagger
  and Silvered Arrows).
- **Advantage and disadvantage** come from the SRD 5.2.1's sources: the attacker's conditions
  (poisoned, prone, restrained, blinded, frightened; grappled, against anyone but the grappler), the
  target's (prone: advantage from within 5 ft, a shot too, disadvantage from farther; restrained,
  paralyzed, stunned, unconscious, blinded: advantage; invisible: disadvantage), Dodge, Help, a hidden attacker, and for ranged attacks a foe
  next to the shooter or a target beyond the normal range (up to the long range: *Long range* on
  the weapon). Paralyzed or unconscious targets within 5 ft take critical hits. **Exhaustion** gives
  no disadvantage any more: each level takes 2 off every d20 test (attack rolls, checks, saving
  throws, initiative, death saves).
- **Heroic Inspiration** ([below](#heroic-inspiration)) rerolls the hero's first failed d20 test.
- **Space:** a Large creature takes 2×2 tiles, a Huge one 3×3, a Gargantuan one 4×4 (its stat
  block's size); reach, ranges, areas and cover count from its whole square, and its ring in the
  fight shows it. It fits through a **narrow opening** sized for a creature one size smaller (a
  Large troll in a one-tile corridor): there the opening is difficult terrain for it, every step
  costs double, and nothing else changes (SRD 5.2.1, *Difficult Terrain*; until 0.42 the SRD 5.1's
  squeezing also gave it disadvantage on attacks and DEX saves). Anyone can move through an ally's space
  at no extra cost, and through a foe's when it is Tiny (no extra cost either), incapacitated, or one of the two is two sizes
  larger or more (difficult terrain: double; SRD 5.2.1, since 0.47); nobody ends a move there.
- **Seeing:** dim light (night outdoors, a lamp's edge), the weather's fog a few tiles away and
  foliage (bushes, tall grass: props marked *Obscures*) **lightly obscure**; darkness (caves, dark
  rooms without lights) and dense fog farther away **heavily obscure**. Darkvision sees darkness
  within its range as dim light and dim light as bright. A creature in a heavily obscured spot, or an
  invisible one, can't be seen: attacks at it have disadvantage, its own attacks advantage. Blindsight,
  tremorsense and truesight (from a stat block's senses) see within their range regardless
  (truesight and blindsight invisible creatures too). Foes the one whose turn it is can't see are drawn faded with a
  "?" over them ([whose eyes](#whose-eyes-the-screen-shows)). *Hide* works only out of plain sight: obscured, or behind three-quarters cover from
  every foe; and a dim view of a hider lowers the seeker's passive Perception by 5 for surprise.
- **Difficult terrain** comes from the painted ground's materials and from props marked *Difficult
  terrain*, as decorations or placed (undergrowth; the library's herb and feverleaf bushes).
- **Cover:** walls, tall props, trees and other creatures between the attacker and the target give
  **half cover** (+2 AC) or **three-quarters cover** (+5 AC); behind full cover it can't be
  targeted. Cover counts for **DEX saving throws** too (+2 / +5), from where the effect comes: a
  Fireball's point, the caster of a cone, a line or a targeted spell; full cover keeps a creature
  out of an area. Shots fly over low obstacles (fences, rocks, water) ([Maps › Low and high
  obstacles](03-maps.md#low-and-high-obstacles)).
- **Opportunity attacks:** leaving a foe's reach without *Disengage* gives it a melee attack (its
  reaction), also by a single step away; a step that stays within its reach doesn't. Reach is the
  foe's melee reach: two tiles for a glaive or a reach monster. A long reach goes over low things (a table, a fence), but
  through no wall, no shut door and nothing else that stops a shot. The move overlay
  shows the reachable tiles that would leave a foe's reach in red, and the path in red when it
  provokes. In the dark the overlay keeps its colours, and so does the gold ring
  of the fighter whose turn it is: only the world, its figures and the other fighters' rings are dimmed.
- **0 hit points:** characters die (their *Defeated* triggers run) and stay where they fell as a
  [corpse](#corpses-and-loot) holding their loot and gear: a figure whose model has a *die* clip
  falls in it and lies in its last frame, one without vanishes in a white burst and lies as its
  standing pose on its side ([Characters › How characters look](06-characters.md#how-characters-look));
  the fight waits for the fall, at most 1.5 seconds. **Knocking out:** when a melee hit of the hero (or of a companion the player plays) would
  drop a foe to 0 HP, the game asks **Kill or knock out?**. A knocked-out foe is left with **1 HP** and
  unconscious (SRD 5.2.1), counts as defeated
  (experience, loot, *Defeated* triggers) and lies where it fell (in its *die* clip's
  last frame, as the hero and companions down). It starts a short rest: after **an hour** of the world's
  clock (since 0.42; sooner when it is healed) it **comes to** on its 1 HP where it lay, hostile again if
  it was ("Bandit comes to"). Leaving the map before then, it stays gone like a defeated one. The
  condition *Was knocked out* and the script
  function `knocked_out(name)` tell it apart (a bandit to bring in alive); `status` prints
  `out_cold=Bandit:0.6h` for those lying on the map and the hours until they wake. The hero and companions
  fall **unconscious** and roll a **death saving throw** on each of
  their turns: 10 or more is a success, three successes and they are stable, three failures and
  they die; a natural 20 brings them back with 1 HP, a natural 1 counts twice. Damage while down is
  a failure (a critical hit two; since 0.45 only when damage is taken: not from a miss, nor from a hit they are immune to); any healing brings them back up. **Massive damage** kills at once:
  damage that leaves at least the hit point maximum after dropping to 0 (a 12-HP hero at 6 HP taking
  18), or as much as the maximum while down. A **stable** creature (three successes, first aid, the
  cantrip *Spare the Dying*) rolls no more death saves; when the fight ends it **comes to after 1d4
  hours** with 1 HP (SRD 5.2.1; when a friend still stood or no foe is left: see below for a lost fight): for the hero the hours pass at once ("You come to after 3 hours."), a
  companion lies there until the world's clock reaches them. Exhaustion lowers death saves too.
  **Outside a fight** the same rules hold (since 0.42; before, 0 HP from a trap was game over at
  once): a trap, a fall, a poison or a contagion, damage every round (a burn, a condition's; since
  0.45, until then that was the end at once), a script's damage that drops the hero (or a
  companion) to 0 HP starts **no fight**: whoever fell lies there unconscious and rolls a death saving
  throw every round (six seconds; faster when nobody of the party can help), said in a toast and in the
  roll log. The others stay free to act: with the hero down the nearest companion is walked (the whole
  party again once the hero is up). Any healing (a potion, a spell, a script's `heal`) brings the fallen up,
  and whoever of the party stands next to them gives **first aid** each round by itself (a healer's kit, else a DC 10
  Medicine check). Who is **stable** comes to after 1d4 hours, which pass at once for the hero as soon as
  nobody is dying any more; for the hero the third failure is **game over**, as in a fight. Damage while down is a
  failed save; massive damage kills at once. (Dead at once, without saves: exhaustion's sixth level, a
  contagion that took the whole hit point maximum, a deadly chasm.) Meanwhile the party can't rest and the game can't be
  saved. Foes that notice the party start a fight, the fallen lying in it with the saves rolled so far. What a trap
  guards stays shut when the trap fells the one who opened it.
  Enemies leave the unconscious
  alone, except those with Multiattack. When nobody of the party stands any more and those down are
  stable (or dead), the fight is lost: the *defeated* menu, also when a venom that leaves its victim stable dropped a lone hero
  (a phase spider's, a vampire familiar's). A party member that dies is dead by the
  rules (since 0.44 the only way; the setting *Companions at 0 HP* is gone): see
  [Death in the party](#death-in-the-party).
- **Conditions in full:** a frightened creature can't move closer to the source of its fear while
  it can see it (the move overlay leaves those tiles out), and its disadvantage counts only then; a
  charmed one can't attack its charmer or aim a harmful spell at it; a caster that can't act
  (incapacitated, stunned, paralyzed, unconscious) loses its concentration. A **stunned** fighter
  the player plays can still walk (SRD 5.2.1), though it takes no action.
- **The party:** the player plays the hero's and every party member's turns (since 0.44 always: the
  orders *AI fights* / *I command* are gone). On a member's turn the camera glides to it and follows it,
  its row under the hero's frame is lit, the line above the action bar starts with its name and its box
  in the turn order is marked; the screen shows what it sees ([below](#whose-eyes-the-screen-shows): one in the dark beyond its darkvision is
  faded with a "?"); its items are used from its own bag (C / I or a click on its row opens its window in a fight:
  double-click or Enter uses one, a potion as its Bonus Action, a scroll aimed as its spell, anything else
  its Utilize action; first aid with Help uses a healer's kit it carries). After the fight the camera is
  back on the hero. A member who is down rolls its death saves as the hero does. What the hero has a member
  has of its own (since 0.44): its **reactions** ask the player as the hero's do, the window titled with its
  name ([Reactions](#reactions)); its bow shoots **its own ammunition** (its Ammunition slot's, then its bag's,
  as the hero's rule) and refuses without; its **race's traits** are its definition's race's (darkvision, size,
  speed, resistances, skills, Breath Weapon and the other racial actions in its Class window, a dragonborn's
  ancestry chosen among its class choices); it holds its own **Heroic Inspiration** and a fighter its own
  **Tactical Master** property (a row of its Class window: each pick the next one); a druid takes a beast's
  shape by its own **Wild Shape** ([Shapes and summons](#shapes-and-summons)). Summoned creatures and
  characters on the player's side that aren't companions (the guards) fight on their own.
- **The AI** (enemies, summoned creatures, other allies) goes for the nearest foe it can reach (those with Multiattack for the most hurt),
  walks into reach or, with a ranged attack, to a spot within its range with a line to its target,
  and attacks. A monster's Multiattack holds what its text names (since 0.45): two strikes and a *Bite*, a *Shield Bash* in one attack's
  place, a roper's two *Tentacles*, its *Reel* and two *Bites*. Whatever it doesn't name takes the whole action: no Dodge, no spell and no other action between or after its attacks.
  Among attacks that hurt about as much (at least three quarters of the hardest) the dice choose: a tarrasque strikes with *Claw* and *Tail*. A weapon that can be thrown too (a guard's spear, a javelin, a dagger) is thrown
  only when no foe can be reached in melee this turn; otherwise it walks up and strikes. A throw
  shows the weapon flying (its icon) and leaves it on the ground: the AI fights on with its other
  attacks (else an unarmed strike) and walks to its weapon to pick it up when it can. Fighters walk through their allies' tiles, and round trees and walls by the
  walking distance to their foe (not into dead ends). Below its *Flee below* share of HP (or frightened) it dashes away and leaves the
  fight 15 tiles away. Below **a third of its hit points** it drinks a **healing potion** it carries (its Bonus
  Action; also one whose healing is in the item's magic parts, as the Potion of Healing's), and the fight's log
  says so (*Dagny drinks Potion of Healing.*); when critical, or troubled by a condition, it uses something else it
  carries that helps. An ally at 0 HP next to it gets a **healing potion** it carries first (since 0.42; the dying
  before the stable). It doesn't walk across the map for either. A **caster that knows healing** does (since 0.45): for an ally at 0 HP it casts
  *Healing Word* from where it stands, else walks up when *Cure Wounds* reaches them this turn, else makes them stable with *Spare the Dying*.
- **Giving a potion** (since 0.42): the hero, or a companion the player plays, gives a healing potion
  to an ally at **0 HP** next to it by clicking that ally (*Not an ally at 0 HP*, *No healing potion*,
  *Too far away* say why not). It is the giver's **Bonus Action** (SRD 5.2.1, *Potion of Healing*:
  drunk or given to another creature within 5 feet); outside a fight *Use* on the potion does it;
  the hero's potion comes from the bag, a companion's from what it carries itself (give it potions in
  its window). The ally gets up healed. *Use* on a potion asks whom to heal, the hero and (since 0.45) a member alike.
- **Fliers** (a fly speed in the stat block) cross pits, water and low obstacles in fights; walls
  and tall props still stop them. Those that end a fight over one land on the nearest walkable tile.
  The hero falls, jumps and climbs outside fights ([Maps › Climbing, jumping and
  falling](03-maps.md#climbing-jumping-and-falling)). In a fight walkers never step into a drop,
  but they **long-jump** one as part of their move: up to their Strength score in feet when the
  two tiles before the gap are walked straight at it this turn, half from standing, each foot
  jumped costing a foot of movement, the landing tile included (a crack two tiles wide: 15 ft; the log says
  "jumps across"). A move past the gap walks the run-up by itself, going back a tile or two for it when
  the movement allows; an attack in between ends a run-up. The move overlay shows the tiles reached by a jump in **green**, the
  landings framed; right at the edge of a crack two tiles wide the run-up there and back takes 20 ft and the jump 15: more than
  a move of 30 ft, so start farther back or Dash. Monsters jump too, with their stat block's Strength:
  one that can't get across this turn walks to where its run-up begins and jumps on the next (since 0.47). A Thief's *Second-Story Work* counts its Dexterity
  when that is higher (since 0.45, everywhere it jumps). A chasm is such a gap, but
  whoever the player plays is asked first ([Chasms and ravines](#chasms-and-ravines)).
- **Getting away:** at the start of a new round the fight ends when every foe is 15 tiles or more
  from the whole party ("You got away."), or when no foe can get at the party any more: none can
  walk to it, fly or shoot ("Your foes can't reach you.": across a chasm too wide for them to jump
  in one turn's movement, or behind a door none of them opens or breaks). A
  monster that notices the hero across such a gap or behind such a door doesn't start a fight at all, and none starts
  while the hero is in the air over one: it starts when they land.
- **The AI's spells:** a party member with a casting class handed to the AI and a monster with
  *Spellcasting* in its stat block choose a spell before attacking: **healing** first when an ally
  in range (itself too) is down or below a third of its hit points (the strongest heal, at its
  lowest slot); then an **area** that catches two foes or more and none of its side; then a
  **condition** that takes a foe out of the fight (paralyzed, stunned, restrained, frightened… not
  a mere prone) on the strongest foe in range that hasn't got it; then **damage** on the most hurt
  foe: a cantrip, or a slot spell when the foe has at least twice the cantrip's damage left. It
  casts only at foes it sees and has a line to, starts no concentration spell while it
  concentrates, and keeps its distance like an archer. A monster's slots and innate uses per day
  come back at dawn.
- **The AI's other actions:** a fighter that only shoots, with a foe next to it, *Disengages*
  first (with *Nimble Escape*, the goblin's trait, as the bonus action, and still shoots) and
  steps away; *Nimble Escape* also lets it *Hide* after attacking when it is obscured or behind
  three-quarters cover. When every foe it knows of is hidden, it *Searches*. Before a melee attack
  it **shoves** its target prone when an ally of its side stands next to the target too (their
  attacks get advantage), or **grapples** a caster or a shooter with a free hand, when its
  grapple DC is at least 11 + the target's better STR or DEX save bonus (once per target and
  round). A fighter without any attack *Helps* an ally next to the same foe.
- **The end:** when no enemy is left fighting. A foe that stops being hostile (spared and given a
  friendly faction with *Set faction*, like the example's deserter) leaves the fight at once. Companions still down get up with 1 HP, the
  experience of the defeated is gained, the game autosaves. Saving is refused during a fight (the
  autosave waits). Leaving the map ends a fight.
- **Kills and factions** (0.45): a kill by the party lowers the standing with the victim's faction by 1, or by 5 when
  another of that faction sees who did it; the fight log says so. Knocking out costs nothing, and
  neither does a kill of a faction whose *Kills don't matter*
  ([Characters › Factions](06-characters.md#factions)).
- **Conditions** run by rounds in a fight: damage and healing per round fall on each fighter's
  turn ([Conditions and damage](#conditions-and-damage)).
- **Feedback:** every roll goes into the **fight log** at the bottom left and the journal's
  *Rolls* page. The damage it names is what was taken (since 0.45): after resistances, a made save's half, *Uncanny Dodge* and a cloaker's half; what
  temporary hit points took of it stands behind: `hit, 9 (temporary HP 4)`. Damage numbers rise from those hit (white for the player's hits, big and yellow
  for critical hits, red when the player or a companion is hurt, *miss* for a miss; *Options ›
  Gameplay › Damage numbers*); hit characters flash white and show a **health bar** for three
  seconds. When the player is hurt the screen shakes briefly and flashes red (*Options › Graphics
  › Shake & flash*).
- **What they hold shows how they fight**: characters play the animations of their weapon and
  shield ([Characters › Weapon animations](06-characters.md#weapon-animations)) when they attack.
- **Battle stance and battle music**: those in a fight take their weapon's stance with a
  one-handed weapon in the hand; out of fights it hangs at the left hip, and a two-handed one (a greatsword, a
  greataxe, a maul) is slung across the back (ranged and
  long weapons such as spears, shields and tools stay in the hands). A fight crossfades the music to the **battle
  music** (the *Sound* page's *Battle music*; a map can choose another track or
  none in its properties) and back when it is over, with the *Victory* fanfare when enemies were
  defeated. The example plays *Clash of Silk* (`music_clash_of_silk`, in the starter library).
- **Sneaking** (Left Ctrl / V): the player walks at half speed and
  quietly, and starting to sneak rolls their **Stealth** once (a roll line, no DC). A hostile
  character sees the player within its *Sight*, times 0.4 (dark) to 1 (lit) by the light at the
  player: the map's lighting by the clock plus the light sources around them, their own lantern
  included (at night everyone is harder to see); behind walls the usual half of that. A sneaking
  player it notices there only when its **passive Perception** reaches the Stealth roll, so a good
  roll lets them walk right up to an enemy; within three quarters of a tile (bumping into it), or
  within its blindsight or tremorsense, it always does. An enemy that notices none of the party
  when they attack while sneaking is **surprised** (see *Surprise* above). Models play their **sneak** clip
  while sneaking (*Art & sound › 3D models*; every playable model of the example has a creeping walk),
  others their walk, slowed. Scripts ask `is_sneaking()`; `status` prints
  `sneak=on|off:light…:sight10=…[:stealth=ROLL]`. In the example a sign on the way to the bandits' camp in
  Whisperwood hints at a night approach.
- **Outside fights** the Attack key swings at trees and ore veins in front ([Gathering and
  mining](#gathering-and-mining)); scripted damage (traps, *Damage area*) is the damage rolled, after
  resistances, as in a fight (since 0.42 no *Defense* comes off). The player's attacks only start fights with hostile characters; make a
  huntable animal *hostile* and *Takes part in fights*. A swing at a tree takes as long as the
  weapon's kind (a light one 0.35 s, a heavy one 0.6 s, a loading one 0.9 s, others 0.45 s) and
  reaches a tile in front (two with *Reach*).
- **Someone friendly** is attacked only by the player's choice ([below](#attacking-someone-friendly), since 0.46).
- **Scripts and events:** *Fight starts* and *Fight ends* triggers (map triggers, and a
  character's own when it fights: a boss's words), the *Start fight* action, `start_combat()`,
  `in_combat()`, `combat_round()` ([Scripting](08-scripting.md)). `status` prints `combat=` and
  `death_saves=` ([Testing](17-testing.md)).
- A defeated **player** falls (the hero's *die* clip, at most 2.5 seconds), then gets a menu: *Continue from last save* (the newest, autosave included),
  *Start over* (a new game as the same hero) or *Quit to main menu*.

### Whose eyes the screen shows

In a fight the picture is what the one of the party sees whose turn it is (since 0.48): with darkvision the cave is dim, without it dark; the faded foes
with a "?" are those it can't see; inside a building the light is that of the room it stands in,
and the walls are cut away for it: those before its room and before itself are low, the inner walls of the other rooms stand whole. The picture goes over from one to the next in a third of
a second. While foes and companions the computer plays have their turns it stays as the one who acted last sees.

A **blinded** one sees only a small circle, and the screen is dark around it on its own turn alone: with the hero blind, or swallowed by a purple worm,
the others' turns are played as they see. Outside fights the screen shows what the one you walk sees: the hero, the member who leads or the one walked alone.

`status` prints `eyes=NAME[:darkvision][:blind]`.

### Attacking someone friendly

*Since 0.46.* A friendly being is never attacked by accident: a click talks to it, the Attack key and a companion's own choice
in a fight pass it by. The player chooses it in one of three ways, and each asks first, with *Leave it* chosen already
(Enter, Esc, a right-click and *Leave it* all leave everyone in peace, and nothing is spent):

- **Outside a fight**, *Attack someone friendly* (**T**, *Options › Gameplay › Controls*) asks *Attack Tomas?* about the one the
  pointer is on, else the one in front of or right beside the hero.
- **In a fight**, an attack, a shove, a grapple, a spell or a class action aimed at a friend asks the same.
- **An area** of the party's (a *Fireball*, a wall, a breath) that lies over friends asks *Fireball would hit friends: Tomas,
  Mira*. *Do it anyway* turns all of them hostile, and it hits them as anyone; with *Leave it* the aim goes on, so it can be
  laid elsewhere. An area whose spell takes only the caster's foes, or those the caster chooses, asks nothing.

The question names what a death would cost: the standing with the faction, the open quests that would be cancelled.
After a yes the attacked one is hostile for a day of the world and [fights or runs](06-characters.md#who-fights-and-who-flees); those of
its faction who fight and are near come to its help. Everybody else goes on. What enemies do never harms a villager who
keeps out of fights: their areas, poisons and shoves leave it alone. A killed villager stays dead, the shop with them, and
the [standing](06-characters.md#factions) falls. Party members are no bystanders: an area takes them as the rules say, without a question.

![The question before a friendly being is attacked](../images/attack-friend.webp)

## Experience and levels

Optional: *Experience and levels* (the *Hero & party* page; on in a new project, off in one whose
`project.ron` doesn't say). Defeated characters give the XP set in their
definition, completed quests their *Experience reward*. Levels follow the SRD's experience table, up
to the project's *Highest level* (20 at most):

| Level | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | … | 20 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Total XP | 300 | 900 | 2,700 | 6,500 | 14,000 | 23,000 | 34,000 | 48,000 | 64,000 | 85,000 | 100,000 | … | 355,000 |

Each level adds **hit points** (and heals as many), a **hit die**, a caster's spell slots, and the
proficiency bonus grows with it ([Rules](#rules-srd-521)). The SRD
gives XP by challenge: a commoner is worth 10, a bandit or guard 25, a goblin 50, an orc 100, a
bandit captain 450, a veteran 700, an adult red dragon 18,000 (the library's monsters carry theirs);
a foe with a **class** gives as much more as it adds to its encounter's difficulty (since 0.46: the XP of a challenge rating of a quarter of its
level, 50 at level 1, 200 at 4, 450 at 8);
quests give what their *Experience reward* says. The XP is **split** equally between the hero and
the party members on the map that have a [class](#classes-and-levels) (they level too); companions
without a class leave the hero all of it.

**Hit points** follow the SRD and the hero's **class** hit die (a wizard's d6, a fighter's d10, a
barbarian's d12; a hero without a class, as in projects without classes and saves of 0.29 and
older, has a d10):

- **Level 1**: the die's maximum + the CON modifier.
- **Every further level**: the die's average (d6: 4, d8: 5, d10: 6, d12: 7) + CON, or with *Hit
  points per level: Rolled* a roll of the die + CON (into the roll log); at least 1 per level.
- Plus what the race adds (the dwarf's *Dwarven Toughness*: +1 per level) and the class (the
  draconic sorcerer's *Draconic Resilience*: +1 per level).

The max HP follows the CON score: a potion or script that raises CON raises it at once. A save of an
older version counts its levels as averages.

The status frame shows `Lv N` with a gold XP bar, the character sheet *Level N* and *XP a / b*, and a
message announces every level, with the project's *Level up* fanfare (*Game sounds*) if it has one. Triggers use the *Give experience* action and the *Player level*
condition; scripts `give_xp(n)`, `xp()` and `level()`.

## Classes and levels

The SRD's twelve **classes** (barbarian, bard, cleric, druid, fighter, monk, paladin, ranger, rogue,
sorcerer, warlock, wizard) are definitions (*Characters › Classes*,
[Characters › Classes](06-characters.md#classes)) with their subclass, hit die, saving throws,
proficiencies, skills to choose, starting equipment and their features from level 1 to 20. The
character creator offers them on its *Class* step (with level 1's choices and spells, and the
starter store's gear instead of the starting equipment when the project has one); the hero then is
a class at their level, and
*Set class* / `set_class()` give or change one in play. With the creator off, a new game takes the
hero's race, class (subclass and choices), level, the stat block's scores, hit points, speed,
senses, languages and defenses, and the equipment from the player character's form, and the hero
is an ordinary SRD character from then on *(since 0.36.2;
[Characters › The player character](06-characters.md#the-player-character-and-the-character-creator))*.

The classes follow the **SRD 5.2.1**: every class takes its **subclass at level 3**,
every caster **prepares** its spells by its class table, and the paladin and ranger cast from
level 1. The features the game can't play yet are named features with their text; the creator, the
level-up window and the sheet say of each *Not played out by the game: for the story only.* (since 0.45; the list is in [The SRD 5.2.1 rules](19-srd-rules.md#classes)).

- **Starting**: the class's saving throws and armor, weapon and tool proficiencies, the skills
  picked in the creator and its starting equipment (the SRD's option A, mapped to the library's
  items: a fighter's greatsword, chain mail, flail, javelins and dungeoneer's pack). Armor, a
  weapon and a shield beside a one-handed weapon are put on at once, also what was bought in the
  creator's store. With a starter store, the class's **starting gold** (the SRD's option of gold instead of
  equipment: 155 gp for a fighter) or the equipment's price, whichever is more, is the budget there: the cart starts
  with option A, the player swaps what they like, and the rest stays in the purse; level 1's
  choices and spells are picked in the creator too.
- **Levelling**: every level the hit die adds hit points. When a level brings **choices**, the
  **level-up window** opens as soon as nothing else is going on (no fight, dialog or cut-scene):
  the **subclass** at level 3, a **feat** where the class gives *Ability Score Improvement* (the
  feat of that name: +1 to two abilities or +2 to one; or another feat the hero qualifies for, such
  as **Grappler**), a **fighting style** feat, an **epic boon** at level 19 ([Feats](#feats)),
  **expertise**, a cleric's *Divine Order* and a druid's *Primal Order*, **Metamagic** options,
  **Eldritch Invocations** (offered from their level and once the invocation they need is taken:
  *Thirsting Blade* after *Pact of the Blade*; one taken is not offered again), and spells a feature
  teaches (the Lore bard's *Magical Discoveries*: always prepared). Levels with new features but no
  choice show them in the window too. The hero's level-ups come first, then the party's.
![The level-up window: a rogue's ability score improvement at level 4](../images/game-levelup.webp)

- **Multiclassing**: see [Multiclassing](#multiclassing) below.
- **Prepared spells**: every caster prepares as many level 1+ spells as its class table's
  *Prepared Spells* says (the spellbook's *Spells* tab; `prepare_max=` in `status`), from its class
  list (a wizard from its spellbook); spells a feature keeps prepared (*Life Domain Spells*, *Oath
  of Devotion Spells*, *Favored Enemy*'s Hunter's Mark) don't count and come once the caster has
  slots of their level. Filling a free place is always allowed; taking a spell off the list is a
  **change**: clerics, druids and wizards change any after a long rest, paladins and rangers one
  after a long rest, bards, sorcerers and warlocks one at each level gained (a new hero chooses
  freely until its first long rest). **Rituals**: a prepared spell with the ritual tag is cast as
  a ritual (no slot, ten minutes longer); a wizard's *Ritual Adept* casts one of its spellbook
  without preparing it.
- **Features** that work by themselves act in play: *Unarmored Defense* (barbarian 10 + DEX + CON,
  monk 10 + DEX + WIS, the draconic sorcerer 10 + DEX + CHA), the fighting style feats, *Extra
  Attack* (two to four attacks; the warlock's *Thirsting Blade*), *Improved* / *Superior Critical*,
  *Fast Movement*, *Roving* and *Unarmored Movement*, *Martial Arts* (DEX and the martial arts die,
  d6 to d12), *Expertise*, *Jack of All Trades*, *Remarkable Athlete* (advantage on initiative and
  Athletics), *Reliable Talent*, *Danger Sense*, *Feral Instinct*, *Evasion*, *Persistent Rage*,
  the paladin's auras (*Aura of Protection*, *Aura of Courage*, *Aura of Devotion*, *Aura
  Expansion*), *Radiant Strikes*, *Disciplined Survivor*, *Slippery Mind*, *Feral Senses*
  (blindsight 30 ft), *Nature's Ward*, *Primal Champion* and *Body and Mind* (+4, to 25).
- **Class actions** are used in fights with the action bar's **Class** entry (3): a window lists
  them with their cost and uses left (those that can't be used now greyed, with why); the one
  picked is aimed, and E / Enter or a click uses it: on the hero, on the ally or foe under the
  cursor, or on the tile picked (a teleport: *Misty Step* of a feat, a goliath's *Cloud's Jaunt*).
  They cost an action, a bonus action or nothing, and many spend a **resource** that a rest gives
  back. *Rage*, *Second Wind*, *Channel Divinity* and *Wild Shape* get **one use back after a short
  rest** and all after a long one; *Action Surge* and the monk's **Focus Points** all after a short
  rest; *Bardic Inspiration* after a long rest (a short one from *Font of Inspiration*):
  - barbarian: *Rage* (bonus action: resistance to bludgeoning, piercing and slashing damage, the
    rage damage on Strength hits, advantage on Strength checks and saves; up to ten minutes; it lasts
    until the end of the next turn, and goes on for another when in that turn the barbarian attacks a foe, makes one roll a
    saving throw (a shove, a grapple, *Topple*) or extends it with a bonus action: *Rage* used again, which spends none of its
    uses; party members played by the AI do that by themselves; it ends at once when the barbarian can't act (incapacitated) or
    puts on heavy armor, in which no rage begins; since 0.45 a rage ends the barbarian's concentration, and while it lasts there are no
    spells, not from scrolls or items either: *Magic* is grey, *No spells while raging*; the Berserker's *Mindless Rage* ends charm and fear
    as the rage begins and keeps them off while it lasts; *Persistent Rage* gives all uses back when initiative is rolled, once per
    long rest: the game does it when half of them or more are spent), *Reckless Attack*, the Berserker's *Frenzy* (while raging and
    reckless, the first Strength hit of a turn deals as many d6 more as the rage damage), and
    *Intimidating Presence* (bonus action, once a long rest, then for a use of *Rage* each time: every foe within 30 ft is
    frightened for a minute on a failed WIS save, which it repeats at the end of each of its turns);
  - fighter: *Second Wind* (bonus action: 1d10 + level hit points; 2 to 4 uses), *Action Surge*;
  - monk: *Martial Arts*' bonus strike, *Flurry of Blows* (1 Focus Point, two unarmed strikes),
    *Patient Defense* (Disengage free, or Disengage and Dodge for 1 point), *Step of the Wind* (Dash
    free, or Disengage and Dash for 1 point), the Open Hand's *Wholeness of Body* (bonus action: the
    martial arts die + WIS) and *Quivering Palm* (4 points: 10d12 force, a CON save halves);
  - rogue: *Cunning Action* (Dash, Disengage or Hide as a bonus action), *Steady Aim* (since 0.45, bonus action: advantage on
    the next attack roll of the turn; only before moving, and the speed is 0 until the turn ends; party members played by
    the AI take it when they attack from where they stand), and the Thief's *Fast Hands*
    (since 0.45, bonus action): *Fast Hands: Thieves' Tools* disarms a found trap or picks a lock within 5 ft (aimed at its
    square, a trap first; the check of outside a fight, with thieves' tools), *Fast Hands: Pick a pocket* tries the pocket of a foe
    beside the thief ([Picking pockets](#picking-pockets)), and **using an item** or casting from a wand or
    staff takes the bonus action while it is free, else the action (a scroll takes the action). A party member the AI plays
    takes out the thieves' tools with a bonus action it has left at the end of its turn, when its average roll does it: for a
    found trap in reach, or, when it could attack nobody, for the lock of a door or gate beside it;
  - paladin: *Lay On Hands* (bonus action: heals from a pool of 5 × level), *Divine Sense* and
    *Abjure Foes* (Channel Divinity: the nearest foes within 60 ft, as many as the Charisma modifier, at least one,
    are frightened for a minute or until they take damage, and do only one thing on each of their turns: move, act or take a
    bonus action; badge `ONE`), Devotion's *Sacred Weapon* (CHA to attack rolls, 10 minutes);
  - ranger: *Favored Enemy* (Hunter's Mark without a slot, 2 to 6 times a long rest), *Tireless*
    (temporary hit points);
  - cleric: *Divine Spark* (Channel Divinity: 1d8 to 4d8 + WIS healing for an ally, or radiant
    damage a CON save halves), *Turn Undead* (the undead within 30 ft are frightened and incapacitated for a minute
    and walk away; it ends when one takes damage, or for all when the cleric is incapacitated or falls), the Life domain's *Preserve Life*;
  - druid: *Wild Shape* (bonus action, 2 to 4 uses: see *Shapes and summons*), the Land circle's
    *Land's Aid* (a use of Wild Shape: necrotic damage a CON save halves);
  - bard: *Bardic Inspiration* (an ally within 60 ft gets the die for an attack roll or save that
    would fail);
  - sorcerer: *Create Spell Slot* and *Convert Spell Slot* (*Font of Magic*), the Metamagic option
    *Quickened Spell* (2 points: the next spell of an action takes the bonus action);
  - warlock: the invocations that cast a spell without a slot (*Armor of Shadows*: Mage Armor,
    *Fiendish Vigor*: False Life, *Otherworldly Leap*: Jump).

  ![A barbarian's turn with two wolves closing in: the Class entry chosen, Rage (a bonus action, 3 of 3 rages left) and Reckless Attack above the action bar](../images/game-class-actions.webp)

- **Divine Smite** (*Paladin's Smite*, from level 2, SRD 5.2.1): the spell *Divine Smite* is always
  prepared, and once a long rest it is cast **without a spell slot**. After a melee weapon hit the
  Reaction window offers it once: *Divine Smite (no slot)* while the free casting is left, else
  *Divine Smite (slot N)* with the lowest slot (2d8 radiant, 1d8 more a slot level above 1st, doubled
  on a critical hit; the bonus action is spent). It is no class action of its own. With *Options ›
  Reactions: Auto*, and for party members, critical hits are smitten. (The spell's 1d8 more against
  Fiends and Undead is its text: the library's spell doesn't roll it.)
- **Spell features**: *Arcane Recovery* / *Natural Recovery* (a short rest gives back spent slots
  worth half the level, rounded up, none of 6th level or higher; once a long rest; party members too since 0.45); *Agonizing
  Blast* (CHA on Eldritch Blast's damage), *Devil's Sight* (darkvision 120 ft), *Witch Sight*
  (truesight 30 ft), *Pact of the Chain* (Find Familiar always prepared), *Empowered Evocation*,
  *Sculpt Spells* (up to 1 + the spell's level of the allies in its area, the nearest to the caster: they take
  nothing and say `Sculpt Spells` in the log), *Potent Cantrip*. Warlock **Pact Magic**: few slots, all of the table's slot
  level, back after a short rest.
- **Riders and reactions** work by themselves: *Sneak Attack*, *Colossus Slayer*, *Divine Strike*
  and *Primal Strike* (extra dice once a turn), *Stunning Strike* (1 Focus Point on a hit: a CON
  save or stunned until the monk's next turn begins; one that makes it has half its speed until then, and the next attack
  against it advantage), *Open Hand Technique* (Flurry's strikes knock prone on a failed DEX save),
  *Uncanny Dodge* (the reaction halves all of a hit's damage), *Superior Hunter's Defense* (the reaction gives resistance to
  a type of the damage until the turn ends), *Deflect
  Attacks* (the reaction lowers a ranged attack's damage by 1d10 + DEX + level), *Relentless
  Rage*, *Retaliation*, *Survivor*, *Indomitable*, *Lifedrinker*, *Dark One's Blessing*.
- Party members with a class use theirs on their AI turns: *Rage* when foes are near, *Second
  Wind* (and other heals) below half their hit points, *Action Surge* when their attacks are spent,
  the monk's strikes after attacking, their spells (see *The AI's spells*). Wild Shape is the
  hero's (see *Shapes and summons*).
- **Anyone outside the party can have a class too** *(since 0.46)*: a bandit who is a rogue, a hostile cleric (*Class* and *Level* in
  the character's form, [Characters](06-characters.md#a-class-for-a-foe)). On their turns they use it as a monster uses its actions: a
  rogue hides, dashes or disengages as a bonus action, strikes with *Sneak Attack* and runs back out of reach; a cleric turns the
  undead among their enemies, heals their own side and casts; a fighter takes *Second Wind* and *Action Surge*, a barbarian rages.
  The fight's log names what they use. Their uses and spell slots are whole again in every fight.
- The **character sheet** (K) shows the class, subclass and level, the hit dice by the class's
  die, the initiative bonus (with *Alert*'s proficiency), and the class's features first in
  *Features and traits* (their text below the list), those with uses with the uses left (*Rage
  2/3*), then the race's traits the hero has and the feats taken (the background's Origin feat, a
  human's *Versatile* one, those of level-ups, fighting styles).

**The party** is the hero and the companions who joined (summoned creatures are no members). How many
it holds at most, the hero included, is the game's setting *The party's size* on the *Hero & party* page (4 by
default: the hero and three others; 1: nobody can join). A character asked to join a full party doesn't: nothing
changes and the game says "The party is full: … can't join." A script asks first with `party_full()`, and reads
`party_size()` and `party_max()` ([Scripting](08-scripting.md)). **Joining at the hero's level** (since 0.44): with
experience and levels on, a member with a class who joins below the hero's level is given exactly the least experience
of the hero's level, not more, before its *Joined the party* event runs; the levels this gives wait in the level-up
window as any member's. A member at or above the hero's level keeps what it has. A character whose schedule brought it
to another map (one in the tavern in the morning) joins there too, getting up at once from the seat or bed it
uses there or leaving its work; when it leaves the party it goes on with its day from
where it stands, or goes home and turns up at its schedule's stops again.

**The leader** (since 0.44): the hero leads the party unless the player chooses another member: *Make leader* in the
member's window (right-click its row on the HUD, or *Gear* in the orders menu); *Take the lead back* in the same window
gives the lead to the hero again. The leader matters outside fights (in fights every member acts on its own turn): it
walks in front, and **the checks nobody in particular makes are the leader's**, with its stat block, and the *Rolls*
page names it ("Dagny: Athletics"): the *Ability check* action and `check()`, contests and passive checks asked by a
condition or a script (a dialog's, an event's). **What someone does is rolled by the one who does it** (since 0.44):
the one who acts — the member walked alone, else the leader, who walks in front — climbs (a wall's hold, out of a
chasm), picks and forces locks, disarms and notices traps, searches (the action bar's Search) and hides (*Sneak*'s
Stealth roll) with its own stat block, by the light where it stands and seen with its own eyes (darkvision); party
members within 6 tiles of it who know the skill help, the hero among them. So while the whole party walks, the leader
does all of these; while one of the party walks alone, that one does. What stays everyone's own: saving throws (a
trap's, a disease's, a chasm's edge), crafting and group checks (everyone rolls). A member who leads and leaves the party, dies or goes down hands the lead back to
the hero. Dialogs may name the leader with `{leader}` (as a speaker, it shows the leader's portrait); `{player}` stays
the hero. Scripts read and set it with `leader()` and `set_leader()`; `status` prints `leader=`.

**Walking alone** (since 0.44): outside fights the player can walk one party member alone, to scout ahead, fetch
something or open a door while the others wait. A **left click** on a member's row on the HUD picks it (the hero has a
row of their own above the members', shown while the party has members; clicking it walks the hero alone), or the key
**Z** (*Walk alone: next*) steps through the members and then the hero. The walked one's row is lit and the others,
the hero included, stay where they are (a member told to stay keeps its post). Clicking the walked one's row again, or
**R** (*Walk as a party*), brings back the whole party: the members follow again. Both keys can be changed on the
Options key page. The walked one moves by the keys and by clicks as the hero does, at its own speed and load, opening
doors on the way, and the camera, the light and what is seen follow it. It is the one who acts: E and right clicks
talk with characters, open doors, chests and corpses (their window shows its own bag beside them, what is taken goes
into it), pick up what lies about, step into zones, spring traps (it is their victim and makes their saves) and
falls into drops. It does in the world what the hero does: it climbs ladders, ropes and walls (a wall's hold is its own
Athletics), jumps pits and chasms by its own Strength (a running jump; the jump offered when a click's only way is
across), sits on chairs and benches, stands at counters and lies down in beds (a bed's sleep is the party's night, as
the hero's; a movement key, E or an attack gets it up again), chops and mines with its own tool into its own bag (E, a
swing or a right click; the hero's tool doesn't help it), plants its own seeds and harvests into its own bag, and
fishes with its own rod (put into its Tool slot from its bag; the catch is its). Locks and traps take its own key and
thieves' tools (the hero's stay with the hero: give them over in the member's window), and it rolls the checks itself
(see *The leader* above). Its torch or lantern lights as the hero's does, and the darkness is seen with its eyes: a
hero's darkvision doesn't brighten the scene while a member without it walks alone, and a blinded hero's darkness isn't over it. It coats its own weapon with an
injury poison of its bag. Messages name it ("Milo picks the lock.", "Milo spots a trap.", "Milo climbs out."), and
its axe or pick is in its hand while it strikes. Sneaking is still the whole party's (*Sneak* on or off for everyone; the Stealth roll is
the one who acts', and enemies notice the walked member by the light where it stands, as the hero); a shop it opens
trades from its own bag with the party's purse, and it crafts from its own bag (below). The walked one is also **the one who acts** with spells and items (since
0.44; so is a member who leads the party's walk): the action bar's *Cast*, *Class* and *Use* lists are its own spells,
class features and bag, and the character window's *Sheet* and *Spells* tabs show its own sheet, spells, slots and
prepared spells (its name heads the Spells tab); a spell it casts spends its own slot, its Light glows around it, and a
healing spell or item asks whom to heal with the hero among them. A **map exit** brings
the whole party along and ends walking alone; a fight starts as any fight (every member joins) and walking alone goes
on after it; a walked member who goes down or dies hands it back to the party. Walking alone is never saved: a game
loaded walks as the whole party.

**Whoever speaks** (since 0.44): a talk, a zone, a chest or an item's use is the business of the one who set it off,
the walked member or the leader (so with a member made leader and the whole party walking, the leader speaks). A
dialog's conditions read the speaker (its bag, class, spells, level, alignment, hit points), what the dialog gives or
takes goes into or out of its bag, its *Ability check* is the speaker's roll, and a member who answers a question is
named before the answers ("Fenwick:"). The party's money, quests, flags and reputation stay the party's. So a quest item
in the hero's bag counts when the hero (or the party with the hero leading) talks, not when a member talks alone: give
it over in the member's window first ([Events › Whoever speaks](07-events.md#whoever-speaks)).

Scripts use `walk_alone(target)`, `walk_together()` and `walking()`
([Scripting](08-scripting.md)); `status` prints `walking=`.

**Formations** (since 0.44): while the whole party walks outside fights, the members walk in a formation behind the
leader, who walks in front: **Two columns** (the default), a **Wedge** (a V with the leader at its tip), a **Single
file** or a **Diamond**, each laid out for every size of party, and two **own formations** of the player's. The key
**Y** (*Next formation*, changeable on the Options key page) steps to the next one and says its name. The order is the
party's: the leader first, then the hero unless a member leads, then the members in the order they joined (summoned
creatures last). The formation turns with the way the leader walks (eight ways: once it has walked about two tiles in
a new direction, so it doesn't swing round at every small turn; standing still keeps it), one tile from slot to slot.
Each member keeps its own speed and load, hurrying when it has fallen behind. In **narrow places** (a door, a
corridor, a pier one tile wide) a member whose slot is behind a wall, or the straight way to it from the leader is, files in
behind the leader along the tiles the leader walked, everyone after it in the order too, and they spread into the
formation again once there is room; one that finds no way to its slot files in for a moment as well. The party walks
through one another (and through the hero), so nobody blocks the leader's way back through a passage. Arriving on a
map, after a fall or a portal on the same map, the party stands in its formation where the ground is free. The
formation only sets the walking order: a **fight** starts where everyone stands, and afterwards the party walks on and
falls into its formation by walking. A member told to stay, or down, keeps no slot. When a **member leads** (see *The
leader*), it is that member the keys and clicks move while the whole party walks: it walks in front, the camera is on
it, it acts (talking, doors, chests: into its own bag, as when it walks alone), its zones, traps and map exits count
for the party, and the hero follows in its slot like any member; ladders, jumps and furniture are left to the hero
then too. Choosing another leader re-forms the party behind it. Scripts use `set_formation()`, `formation()` and
`set_own_formation()` ([Scripting](08-scripting.md)); `status` prints `formation=`.

**The formation window** (since 0.44; the key **G**, *Formation window* on the Options key page, or *Formation...* in
the orders menu; outside fights) chooses the formation and edits the own two. At the top a row of six buttons, one per
formation, each drawn as a small pattern of dots for the party's size (the leader's dot bright; the two own ones carry
their numbers; pointing at one shows its name); a click chooses it, as `set_formation()` does. Below, the grid of
tiles a formation stands on (seven columns, −3 to 3 across the way the party walks, eight rows back from the front,
the front at the top under an arrow) with every party member's portrait on its slot, in the party's order (the leader
on slot 0, its tile framed brightly); beside it the formation's name, the party in its order and, for an own
formation, *Reset*. The **predefined** formations are shown as they are and can't be dragged. An **own** formation is
edited by dragging: a portrait dropped on a free tile moves that member's slot, one dropped on another portrait swaps
the two slots; a move that would put one of the party in front of the leader's row is refused (*Nobody may stand in
front of the leader.*), and the tile under a dragged portrait is framed bright where it may go, red where it may not.
An own formation keeps a slot for each of up to eight characters: with a smaller party the slots past it are kept
(not shown; one in front of the leader's row after a move is put behind it). *Reset* gives an own formation its first
shape back (two columns, the wedge). Changes count at once and are saved with the game. The window pauses the game
as a member's window does; Tab or the arrow keys step through the formations; Esc, G, the close button or a click
outside close it. `status` prints `formwin=` (the testing chapter).

**Each member's own inventory** (since 0.44): every party member carries its own bag and gear, which count for its
own load (see *Carrying* under *Survival and travel*). Its window (right-click its row on the HUD, or *Gear* in the orders
menu) is the hero's inventory window opened for it: the same sheet with its gear around its figure, its bag and, on the right, the hero's inventory; dragging a stack of its bag to the right hands it
over (a right-click: one of it), a click on a stack on the right takes it, dragging onto the gear puts it into a slot. With a third member in the party a row of names above the right-hand panel
switches that panel to another member's bag (Tab steps through the names too), so an item goes from one member to
another directly, without passing through the hero's bag. A full bag refuses with "Fenwick's bag is full." (the hero's:
"Inventory full"). As in the hero's window, a double-click takes a worn thing off, G (or dragging a stack out of the window) drops it at the member's feet, T
attunes it to the selected magic item and Shift with Enter or a double-click holds a light weapon in the left hand (since 0.45). A member is a character of its own: **a double-click or Enter on an item of its bag uses it** as the hero uses the
inventory (outside fights too, since 0.44; a click on its bag only chooses the item): a pack (the starter kits) unpacks into its own bag (what doesn't fit is
lost, as from the hero's), a potion or a healer's item asks whom to heal (the hero among them) and comes out of its own
bag, a scroll or a spell book is read, a wand's or a staff's spell is cast with its charges, a key opens the lock in
front of it while it is walked alone (or locks it again), furniture is placed in front of it in a home, a poison coats its own weapon, food and drink feed it (not the hero), and gear is put on. The
sheet has the **back** (a backpack) and the **ammunition** slot: a member's bag is as big as the hero's base
inventory (the project's *Inventory size*), and a backpack it wears adds its slots, as the hero's does; taking it off
(or swapping it for a smaller one) while its slots hold things is refused ("Make room first"). In a fight a member changes its gear on its own turn as the hero does: a weapon drawn or put away once a turn for nothing, the next, or a shield, for its action, armor not at all (since 0.45). Items given by an item a
member uses (*Give item*, *Take item*, the *Has item* condition of its triggers) mean that member's bag. The row offers the hero and every other member with the party; a member who is down can still be
handed to (its pack is reached), a dead one is not (taking from a fallen member's body is a later part). Scripts move
items with `take_item_from` and `give_item_to`, and read `item_count(item, who)`, `carried_weight(who)` and
`carrying_capacity(who)` ([Scripting](08-scripting.md)); `status` prints `loads=`.

**Party members** have a class too: a character's *Class* and *level* in its form, or given when it joins (*Set class*, `set_class("finn", "ranger", level())`). A party
member with a class fights with a stat block made from it: its ability scores, the class's hit
points at its level, armor class from its equipment or the class's unarmored defense, attacks with
its weapon (proficiency + modifier, its fighting style, extra attacks). It gets its share of the XP,
levels with its own hit point rolls, and its choices open the level-up window in turn. The
example has nobody to take along yet (Dagny, Old Finn and the gate guard only talk; its party members come in a later part).


### Building the party

*Settings › Hero & party › Building the party* (since 0.44, off by default) adds the step **Your party** after the
character creator (or, without the creator, after *New game*). It shows only when the party holds more than the hero
(*The party's size*) and there is something to choose: a ready-made character, or members the player makes.

- **Ready-made characters offered** lists characters by id. Each must be placed on exactly one map (the project check
  says when one is placed nowhere or more than once). The page shows each as a card: its portrait (else its figure),
  name, race, class and level, and its description (as much as fits). A click or Enter picks a card and drops it
  again. A character the player doesn't pick stays where it is placed and can still be asked to join in play.
- **Players make their own members** (off by default) adds *Create a member*: the character creator again, for the
  new member, with every step the hero gets (since 0.44.0 also *Alignment and god* and *Starting equipment*): the
  member keeps all of it as the hero does, its background, alignment and god, its feats with what they give, the
  cantrips and spells it picked, and what its starting store bought goes into its own bag (its class's starting gold
  is its budget there; what it doesn't spend, and its background's gold when taken instead of the equipment, goes into
  the hero's purse, the party's: a member has no purse of its own). *Add to the party* on its last step brings it back
  to the page; Esc on its first step returns without a member. A member made this way needs a name no other member or
  character of the party has, and *Remove* takes it off the page again.

The player picks up to the party's size, the hero included: fewer, mixed, or nobody (*Begin* alone). *Back* returns
to the creator's last step. When the game begins, each picked character joins from wherever it is placed, on any map:
its placement stays away while it is in the party, it joins at the hero's level, stands in the formation beside the
hero and its *Joined the party* event runs. These joins at the start are **quiet** (since 0.44.0): no "joins you"
toasts and no other notices of the game; the *Joined the party* events and the hook `party_join` still run, the hook
with `start` true, so a script can stay quiet too (the example's party says its join line only when `start` is
false). A join later in play shows its toast as ever. A member the player made has no placement: the game keeps it in
the save as a character of its own, which fights, levels, carries its bag and is shown in every party window as any
other.

**Spells of a ready-made member.** A character's *Class* names the spells it starts with in its *Picks*: `cantrips`
and `spells` (since 0.44.0, as the player character's do with the creator off). It gets them quietly when it joins:
the cantrips, and the spells of a class that learns them (a wizard's spellbook), are known; a class that prepares its
spells (bard, cleric, druid, paladin, ranger, sorcerer, warlock) has the others prepared, as many as it prepares at
its level. A spell its class's list lacks, one of a level it has no slots for yet, or one more than it prepares is
left out (the game's log says so). The level-up window then asks no spells for the levels it joins at.

**Waiting.** A member who leaves the party waits somewhere. A ready-made one goes home (to its placement or its
schedule) unless a script says otherwise; a member the player made waits where it left (the save keeps the spot).
`wait_at(name, map, spawn)` sends anyone who isn't in the party to wait at a spawn point, e.g. in its *Left the party*
event, and `join_party(name)` asks a waiting or placed character from any map ([Scripting](08-scripting.md)). Talked
to while waiting, a character without talk of its own asks "Shall I join you again?". Members the player made have
no events of their own: the script hooks `party_join`, `party_leave` and `waiting_talk` (*Scripts & plugins*) are
called for every member, with `own` saying whether the player made it; `is_own_member(name)` and
`waiting_members()` read them. `status` prints `waiting=`.

**The example's party.** The example game shows how to use all of it (it is not library content: the twelve are the
example's own, and the starter library has none of them). *Building the party* is on, with members of the player's own
allowed and the party's size at 4. The step offers **twelve ready-made characters, one per class**, each a level 1
character with the class's standard gear worn and carried, its level 1 choices already made in its definition (so no
level-up window opens when it joins at level 1) and a look of its own: Urzha (orc barbarian), Corwin (human bard),
Edda (dwarf cleric of Brookwen), Linden (elf druid), Gunnar (human fighter), Suri (human monk), Aldric (dragonborn
paladin), Tess (elf ranger), Milo (halfling rogue), Zara (tiefling sorcerer), Morrow (human warlock) and Fenwick (gnome
wizard). Six stand in the Copper Kettle (Emberbrook) and six in the Drowned Anchor (Brindle Cove), and a character
not picked can be asked to join by talking to it: it answers in its own voice, and with a full party it says so.
Talking to one in the party asks whether to send it away (*No, stay with us* is the first answer).

A member who leaves picks **one of the two taverns at random**, says which ("You will find me at the Copper Kettle
in Emberbrook.") and waits at a free spawn point `wait_1` ... `wait_8` of that tavern's map; asked again there it
joins again. That is a script, not the engine: `scripts/party.rhai` holds it. The placed characters' triggers *Interact*,
*Joined the party* and *Left the party* call `party_talk`, `party_joined` and `party_left`, which find the lines of the
character in `party_voice` by its placed name (`self_name()`), and `party_left` calls `wait_at` with the first
`wait_N` that no entry of `waiting_members()` holds. A caster's cantrips and spells are in its definition (*Class ›
Picks*: `cantrips`, `spells`), given when it joins. Its join line comes from the hook `party_join` (function
`party_join_line`, for the definitions `party_…`), which says nothing for the members picked at the start (`start`);
`party_joined` is left empty for what a member should do when it joins. The hooks `party_leave` and `waiting_talk`
(functions `party_leave_own`, `party_waiting_own`) do for members the player made what `party_left` and `party_talk` do
for the twelve. Copy the file and change what you like:
the taverns, one home for everyone, other lines.


### Multiclassing

By the SRD 5.2.1, a hero (and a party member with a class) may take a new level in **another
class** instead of their current one *(since 0.42)*. The level-up window then has a **Class** row
first: the class the last level went to is chosen already (one key press keeps it), Left / Right
offer the hero's other classes and every class whose **prerequisites** they meet. A class is
offered only when the hero has **13 in the primary ability** of each of their classes and of the
new one (a barbarian STR, a bard CHA, a cleric WIS, a druid WIS, a fighter STR or DEX, a monk DEX
and WIS, a paladin STR and CHA, a ranger DEX and WIS, a rogue DEX, a sorcerer CHA, a warlock CHA, a
wizard INT; the class's *Multiclassing* section in *Characters › Classes*). The rows below follow
the class chosen: its level's features and choices, by the level reached **in that class**.

- **Levels**: the **character level** (all classes together) sets experience, the proficiency
  bonus and cantrips' strength; each **class level** sets that class's features, numbers (rages,
  sneak attack dice, the martial arts die) and resources. The sheet and the window's title show
  both: *Fighter 3 / Wizard 2*.
- **Hit points and hit dice**: a level in a class gives that class's hit die (its average or a
  roll, not the level 1 maximum); the hit dice are kept by their sides (a fighter 3 / wizard 2 has
  three d10 and two d6) and a short rest spends the largest first.
- **Proficiencies**: a class taken later gives only what its *As a Multiclass Character* says
  (a fighter's martial weapons, light and medium armor and shields; a rogue's light armor,
  thieves' tools and one skill; no saving throws), with a **Skill** row in the window where it
  gives a skill.
- **What doesn't add up**: *Extra Attack* from two classes is still two attacks; a resource two
  classes give (*Channel Divinity* of a cleric and a paladin) has the uses of the one that gives
  more; of several ways to count the armor class (*Unarmored Defense*, *Draconic Resilience*) one
  counts at a time, the best.
- **Spellcasting**: each class prepares its own spells by its own table and level, of the spell
  levels it would have alone, and a spell is cast with the spellcasting ability of the class it
  is prepared for (the *Spells* tab marks the class beside *prepared* and shows each class's DC).
  With two or more classes that have *Spellcasting*, the **spell slots** come from the SRD's
  **Multiclass Spellcaster** table by their levels added up (bard, cleric, druid, sorcerer and
  wizard whole, paladin and ranger half, rounded up): a cleric 3 / wizard 2 has the slots of level
  5. A warlock's **Pact Magic** slots stay apart (back after a short rest) and serve the spells of
  every class, as the other slots serve warlock spells; a Pact slot of the level is spent first.
- A project turns multiclassing off on its *Rules* settings page (*Multiclassing*): then every
  level goes to the first class.

## Conditions and damage

![Prone and poisoned: the hero lies on the ground, the conditions' badges under the health bar](../images/game-conditions.webp)

The SRD's **conditions** on the hero and on characters (until 0.27 they were status effects):

| Condition | What it does in the game |
|---|---|
| **Blinded** | Checks that need sight (Perception, Investigation) fail. One of the party sees only a small circle around them, on the screen [on its own turn alone](#whose-eyes-the-screen-shows); a character sees a tile |
| **Charmed** | A charmed character leaves the hero alone; a charmed hero doesn't attack |
| **Deafened** | Checks that need hearing fail |
| **Frightened** | Disadvantage on ability checks; a frightened character runs from the hero |
| **Grappled** | Speed 0; disadvantage on attacks against anyone but the grappler. Ends when the grappler lets go or isn't next to it any more, and when the fight ends |
| **Incapacitated** | No actions, bonus actions or reactions; can't speak; concentration ends; disadvantage on initiative |
| **Invisible** | Drawn faint; enemies notice an invisible hero only up close; advantage on initiative |
| **Paralyzed** | Incapacitated and can't move; STR and DEX saving throws fail; an attack that hits it from within 5 ft is critical (other damage, a trap's or an area's, never) |
| **Petrified** | Like paralyzed, grey, and resistant to all damage |
| **Poisoned** | Disadvantage on attack rolls and ability checks |
| **Prone** | Lies on the ground and crawls at half speed; attacks against it from within 5 ft have advantage, from farther disadvantage. In a fight it stands up at the start of its turn (half its speed); when the fight ends (also by leaving the map), everyone in it stands up |
| **Restrained** | Speed 0; disadvantage on DEX saving throws. A net's or a monster's hold ends when the fight does (a spell's with the spell) |
| **Stunned** | Incapacitated (it can still move, SRD 5.2.1); STR and DEX saving throws fail; attacks against it have advantage |
| **Unconscious** | Lies on the ground, incapacitated; STR and DEX saving throws fail; an attack that hits it from within 5 ft is critical |
| **Exhaustion** | Six levels (SRD 5.2.1): each level takes 2 off every d20 test (attack rolls, ability checks, saving throws, initiative, death saves) and 5 ft off the speed; level 6 is death (also a character's, and a Berserker's Frenzy that brings one there). A long rest takes one level off |

The character window's *Sheet* lists the hero's conditions first under *Features and traits*; the one
selected (Up / Down) shows these words at the bottom, in the game's language.

In fights the conditions give advantage and disadvantage on attack rolls (poisoned, prone,
restrained…; [Health and combat](#health-and-combat)). A condition can come with **damage or
healing every round** (6 seconds while exploring, each fighter's turn in a fight; the first at once):
a poison, a burning oil flask, a stew that heals on. A **saving throw** can keep a
condition off: the cave troll's blow knocks prone only when a STR save against DC 13 fails; characters roll
theirs with their [stat block](06-characters.md#stat-blocks) (the roll log shows them, "Guard: CON
save").

**Where they come from**: weapons **on hit**, hostile characters' melee hits (**On touch**, in their forms), and
potions, traps and scripts with the *Apply condition* / *Remove condition* actions, or
`apply_condition` / `remove_condition`. Applying a running condition keeps the longer duration;
exhaustion adds a level. The status frame shows a badge per condition with the seconds left
(`PSN 9`, from a minute on in minutes and hours, `AID 8h`, `EXH2`; none reads like an ability: *Confusion*'s is `CNF`, since 0.45), and one for a magical contagion once its effects show (`CTG`); characters get badges
over their heads and tints; the character sheet lists them (a curse by its name). The hero's conditions are saved, and a stat block's *Can't get* list keeps a character free
of some.

**Damage types**: the SRD's 13 (acid, bludgeoning, cold, fire, force, lightning, necrotic,
piercing, poison, psychic, radiant, slashing, thunder). A weapon, a spell's bolt or blast, area
damage and damage per round can have one. **Resistance** halves it (rounded down), **immunity**
stops it, **vulnerability** doubles it; outside fights the same (since 0.42 no armour comes off: armour is
the AC an attack roll has to reach). The hero resists what
their race resists (a dwarf's poison) and what their armor names; characters what their stat block
says (an assassin resists poison).

**In the example** the weapons have their types (swords and axes slashing, spears and bows
piercing), the Spark spell is force and the Fire Burst and Fireball fire. The goblin poisoner's blade stings
(CON DC 10 or 1d4 poison damage), Grumbold the cave troll's blows knock the
hero prone (STR DC 13), skeletons restrain, the antidote and the remedy end poison, and food heals
on for a few rounds. The Potion of Hill Giant Strength makes Strength 21 for an hour (an SRD magic
item: [Magic items](#magic-items)), the Swiftness Potion takes off a level of exhaustion and frees you
from a grapple.

### Burning

A creature set alight (since 0.46, SRD 5.2.1's *Burning*) takes 1d4 fire damage at the start of each of its turns until the fire is out; flames stand on
it and its badge is `BRN`. While the hero (or the party member whose turn it is) burns, the *Grapple* button is **Put out**: an action, after which
one lies prone. Water puts it out too, and so does the end of the round when no fight is on. Who is immune to fire doesn't burn, and nobody burns twice
at once. The computer's fighters put it out once they have 8 hit points or fewer. A fire elemental's *Burn* and *Fire Aura*, a magmin's
*Touch* and a thrown flask of alchemist's fire set alight. The rain of *Create or Destroy Water* and a *Sleet Storm* put out who stands in them.
**Rain** does too, on every map it falls on, however light: a fire burns for one round there, does its damage once and is out. Snow and fog put out nothing, and
inside a building no rain falls.

**Alchemist's fire** is a flask that is thrown (up to 20 ft) and shatters, whether it hits or not. The thrower makes a ranged attack roll. A
creature that is hit then makes a Dexterity saving throw against DC 8 + the thrower's Dexterity modifier + proficiency bonus: failed, it takes 1d4 fire damage
and starts burning; passed, it takes half the damage and doesn't burn. An object that is hit makes no save: it takes the damage, and burns if it
can. (The SRD has only the saving throw, no attack roll: [SRD 5.2.1 rules](19-srd-rules.md).) In a fight *Attack* with the flask in hand throws it; outside a
fight X throws it at the object ahead, and keeps it where there is none.

**Acid** (a vial) works the same way since 0.46: only thrown, an attack roll, then the same Dexterity save: failed, 2d6 acid damage; passed, half. It lights nothing.

**Holy water** (a flask) is thrown the same way since 0.46, and harms only Fiends and Undead: one that is hit makes the same Dexterity save: failed, 2d8 radiant
damage; passed, half. Any other creature and any object takes nothing and makes no save (the fight's log says *no effect*), and the flask is gone all the same. The computer's
fighters throw it only at a Fiend or an Undead, and fight the living with bare hands while they hold it. It is also the component *Protection from Evil and Good* uses up.

**Things burn** too (since 0.46): a prop with [object statistics](#objects) of **cloth** or **wood**. Glass, stone, iron, mithral and adamantine don't, nor does wood so thick
that 1d4 can't harm it (a damage threshold of 5 or more: a sturdy door), nor what stands in water.

- A burning thing takes 1d4 fire damage once a round: at the end of the round in a fight, every six seconds outside one, also while the party rests
  or is on another map. At 0 hit points it breaks as from a blow: a burnt chest stands open with its things in it.
- Alchemist's fire sets it alight, a fire elemental's *Fire Aura*, and the spells whose text says so: *Burning Hands*, *Delayed Blast Fireball*,
  *Fire Bolt* (aimed at the thing itself), *Fireball*, *Fire Storm*, *Flaming Sphere* (what it is rolled against) and *Meteor Swarm*, which also damages every object in its area.
- Rain puts it out after one round. So does water at once (*Create or Destroy Water*'s rain, *Sleet Storm*, `douse` of a script), and so does somebody beside it: *Help* aimed at it in a fight (the action), E outside one.
- A fire never goes from one thing to the next, or to a creature, by itself.

`status` prints `burning=` (`name@x,y`).

## Rests

![The short rest's window: spending hit dice](../images/game-rest.webp)

- A **short rest** (R on the character sheet, the *Short rest* action or `short_rest()`) opens a
  window where the party spends **hit dice**: a row for the hero and one for each party member on its feet (since
  0.44), each with its hit points and its hit dice left; Enter or a click on a row spends one of that one's dice, which
  heals its die + its CON modifier (rolled into the roll log, a member's under its name). *Done* lets an hour pass, for
  what lasts too (since 0.45): conditions, spells and the concentration on them, shapes, summons and poison on weapons
  run on by the hour, and what is shorter is over. Not with enemies nearby or in a fight.
- **Hit dice:** one per level, of the class's size (a d10 for a hero without a class); several classes keep theirs
  apart and the largest is spent first. A party member has its own (since 0.44): its class's die for each of its
  levels; a member without a class takes the hit dice of its stat block (`2d8+2`: two d8), else a d8 for each level of
  its definition. Hit points never come back by themselves: only rests, hit dice, healing and magic bring them back
  (party members regained a hit point every 4 seconds with no enemy near, and the hero one every 4 seconds sitting, until
  0.44; neither was an SRD rule).
- A **long rest** is a night's sleep (a bed: 8 hours from lying down, since 0.40; the *Sleep* or *Long rest* action, `long_rest()`): full
  HP and spell slots, all the hit dice back and one level of exhaustion less, as the SRD 5.2.1 says (since 0.42;
  before, half the hit dice). Conditions with a duration run on through the hours rested: those shorter than
  the rest are over, longer ones keep what is left (before 0.42 a long rest ended them all). A lowered hit point maximum is back,
  unless a curse or a poison keeps it away (since 0.45). With *Food and water* on, exhaustion goes down only when the
  hero ate and drank something that day (or the day that just ended, for a sleep past midnight). Every **party
  member** rests the same way (since 0.44): full hit points, all its hit dice back, its temporary hit points gone, one
  level of exhaustion less (after its own food and water that day), its conditions' hours run on. A member down at 0 hit
  points gets nothing from it (a long rest needs a hit point to start), but comes to on its own after its hours.
- **A member's state is kept** (since 0.44): its conditions (poisoned, exhaustion…), its temporary hit points and the
  poison on its weapon stay with it when the party changes maps and in saved games, and their durations go on where
  they were (before, a map change or a loaded game ended them).
- **One long rest in 24 hours** (since 0.32): a long rest that starts less than 16 hours after the
  last one ended passes the time but gives nothing ("You rested less than a day ago."). A bed and *Make camp* say so before
  (since 0.46): how many hours it is until a long rest is possible, and *Sleep anyway*, *Short rest* or *Not now*. Scripts ask with
  `hours_until_long_rest()`. Short rests
  have no limit. Rests are time that passes at once and can't begin with enemies near, so nothing
  interrupts them. `status` prints `rest=closed:long:HOURS` (hours since the last long rest).

## Checks outside fights

The SRD's *Using Ability Scores* away from fights (since 0.32):

- **Light and sight.** Checks that rely on sight (Perception, Investigation) look at the light where
  the hero stands, the same light that hides a sneaking hero: in **dim light** (night outdoors, a
  lamp's edge) they have disadvantage and passive values are 5 lower; in **darkness** (a cave without
  a light) they fail. **Darkvision** (elves, dwarves…) sees darkness as dim light and dim light as
  bright. Saving throws and other skills don't care. Carry a torch or a lantern into the mine.
- **Help.** A companion within 6 tiles who is proficient in a skill or tool helps with the hero's
  checks of it: advantage, and the *Rolls* page says "Survival (Fisher helps)". Party members' skills
  are their stat block's proficiencies. In fights *Help* is an action instead.
- **Passive checks** of any skill: 10 + the bonus, ±5 for advantage / disadvantage (`passive()`, the
  *Passive check* condition). The sheet's passive Perception shows the light too (and −5 while running).
- **Group checks** (*Group check*, `group_check()`): everyone in the party rolls; at least half
  succeeding is a success.
- **Contests** (*Contest*, `contest()`): the hero's check against a character's; the higher total
  wins, a tie keeps things as they are (the hero doesn't win).
- **The leader** (since 0.44): when a party member [leads](#classes-and-levels), these checks are theirs instead of
  the hero's (saving throws stay everyone's own).

`status` prints `senses=light:bright|dim|dark[:darkvision] help:SKILL=NAME,…`.

## Survival and travel

The SRD's *Adventuring* rules for the road (since 0.32). Carrying always counts; food and water and the
forced march are options of the *Rules* page (*Survival and travel*), off in the example.

- **Carrying.** Everything in the bag and everything worn or held weighs what its item form says
  (*Weight*, in pounds; the SRD's items have theirs). The purse weighs nothing: it holds a value, not
  coins. The sheet shows *Carried* `42 / 240 lb`, where 240 is the hero's **capacity**, STR × 15.
  - **Carrying capacity** (SRD 5.2.1): over the capacity, up to twice it (the most the hero can drag,
    lift or push), the hero drags the load at 5 ft; over twice it they can't move ("You carry too much
    to move."). The SRD 5.1's *variant encumbrance* (slower from STR × 5 lb) is gone since 0.42: the
    SRD 5.2.1 has no such rule.
  - The speed counts in fights (the sheet's *Speed*) and outside them (walking slows down the same).
  - **Each party member carries for themselves** (since 0.44): a member's own bag and gear against its own
    capacity, STR × 15 from its stat block (a member with a class: as its levels raised it), by the SRD 5.2.1 half
    for a Tiny creature, twice for Large, four times for Huge, eight times for Gargantuan. Over it the member drags
    its load at 5 ft (in fights its speed; outside them it walks that slowly and stays behind instead of catching up
    by itself), over twice it it can't move ("… carries too much to move."). What a member carries never counts for
    the hero, nor the hero's for a member. The member's window shows *Carried* under its bag and under the
    right-hand panel (the hero's, or the member's shown there), in the sheet's colours (gold once over the
    capacity). Other characters carry without limits.
- **Food and water** (option). Each day the hero, and each party member on its own (since 0.44), needs a day's food
  and a day's water: the *Eat /
  drink* action ([Events](07-events.md)) and `eat(days)` / `drink(days)` count them. In the starter
  library a ration is a day of food, bread, meals and pies half a day, an apple a quarter (soups and
  stews add a quarter day of water); a full *Waterskin* is half a day of water and leaves an *Empty
  waterskin*; using a *Well* or a *Fountain* gives a day's water and fills every empty waterskin
  (`drink_from_well()`, library content). At midnight:
  - **food** (SRD 5.2.1, *Malnutrition*): half a day's food or more is enough; something but less
    calls for a CON saving throw DC 10, a failure adds a level of exhaustion ("You go hungry.");
    nothing at all counts a day without food, and the fifth such day in a row and every one after it
    add a level each (any food ends the count);
  - **water** (*Dehydration*): less than half a day's water adds a level of exhaustion, no saving
    throw ("You are parched."); half a day or more is enough.
  - The sheet shows *Food / water today* (a member's own while it acts); a sleep over several days counts each.
  - **Party members** count their own day: a member eats and drinks what it uses from its own bag (Enter on a ration in
    its window, or the action bar's *Use* while it is the one who acts), goes hungry and thirsty on its own ("Fen goes
    hungry.", "Fen is parched."), makes its own saving throw and gets its own exhaustion. The day it joins counts as fed.
    Nobody shares by themselves: a member without food needs some handed over in its window.
- **Travel pace** (SRD 5.2.1, *Travel Pace*). Running is the *fast* pace: disadvantage on the hero's
  Wisdom (Perception or Survival) and Dexterity (Stealth) checks, so −5 to the passive Perception (the
  sheet, and when monsters jump the hero: [surprise](#health-and-combat)). Walking is the *normal* pace:
  disadvantage on Stealth checks. Sneaking is the *slow* pace: advantage on Perception and Survival
  checks (+5 to the passive Perception), and the one that allows Stealth (*Sneaking* under [Health and
  combat](#health-and-combat)). Standing still is no pace.
- **Forced march** (option). Game hours spent walking (out of fights) since the last long rest count
  as the day's march; past 8 hours each further hour calls for a CON saving throw, DC 10 + 1 per hour
  past 8, and a failure adds a level of exhaustion ("The march wears you out."); each party member saves for itself
  (since 0.44, "The march wears Fen out."). A long rest starts the count again. With a day of 24 minutes (*Day length*) an hour is a minute of walking.

`status` prints `survival=` (`food:1.00 water:0.50 unfed:0 march:3.2h`, the parts whose option is on;
`-` with both off), `membersurvival=` (the same for each party member, `fen:food:1.00 …`) and `load=` (`42/240`, `:dragging`, `:over`).

## Rules (SRD 5.2.1)

![The character sheet: abilities, saving throws, the 18 skills, languages, proficiencies and traits](../images/game-sheet.webp)

R(ust)PG's rules follow the **System Reference Document 5.2.1** (SRD 5.2.1, CC BY 4.0; the SRD 5.1
until 0.41): every roll in the game is an SRD roll. [The SRD 5.2.1 rules](19-srd-rules.md) sums them up,
with what is simplified and what the licence asks of your game.

- **Ability scores**: Strength, Dexterity, Constitution, Intelligence, Wisdom and Charisma, 1 to 30.
  Each gives a **modifier**: (score − 10) / 2, rounded down (8-9 = −1, 10-11 = +0, 14-15 = +2).
- **Proficiency bonus** by level: +2 at levels 1-4, +3 at 5-8, +4 at 9-12, +5 at 13-16, +6 at 17-20.
- **Ability checks**: a d20, plus the ability's modifier, plus the proficiency bonus when the hero is
  proficient in the skill or tool used. The check succeeds when the total meets the **DC** (5 very
  easy, 10 easy, 15 medium, 20 hard, 25 very hard, 30 nearly impossible). A natural 20 or 1 is shown
  but, as in the SRD, doesn't decide a check by itself.
- **Advantage** / **disadvantage**: two d20s, the higher / the lower counts; both at once cancel out.
- **Saving throws**: a d20 plus the ability's modifier, plus the proficiency bonus when the hero is
  proficient in that saving throw.
- **The 18 skills** and their abilities: Acrobatics (DEX), Animal Handling (WIS), Arcana (INT),
  Athletics (STR), Deception (CHA), History (INT), Insight (WIS), Intimidation (CHA), Investigation
  (INT), Medicine (WIS), Nature (INT), Perception (WIS), Performance (CHA), Persuasion (CHA), Religion
  (INT), Sleight of Hand (DEX), Stealth (DEX), Survival (WIS). **Passive Perception** is 10 plus the
  Perception bonus.
- **Tools**: the SRD's tools (Thieves' Tools, Smith's Tools, Alchemist's Supplies, Cook's Utensils,
  Herbalism Kit, instruments…). A check with a tool names its ability: DEX (Thieves' Tools).

**The hero** is made in the [character creator](06-characters.md#the-player-character-and-the-character-creator):
one of the SRD 5.2.1's nine species with its speed, size, darkvision, resistances and traits
([Races](06-characters.md#races)), base scores by the standard array, point buy or 4d6, the race's
choices (a lineage, a size, a skill, a human's Origin feat) and a [background](06-characters.md#backgrounds)
(its ability score increase, Origin feat, skills, tool and equipment or 50 GP; the background and
the scores are one step, so the increase shows beside each score as it is placed), with Common and
two languages of the player's choice. Without the
creator, the scores and proficiencies come from the *Rules* page (the standard array
15 14 13 12 10 8 by default) and the player character's race. Players see them on the **Sheet**
tab of the character window (K), laid out like an SRD character sheet:

- **At the top**: name, race and background, the level, the proficiency bonus and the XP towards the
  next level.
- **Left**: the six scores with their modifiers and saving throws (a dot marks a proficient save),
  then **armor class** (the body armor's, 10 + the DEX modifier without, a shield's bonus, the
  class's unarmored defense), **initiative** (the DEX modifier), **speed** in feet, **hit points**, **hit dice**
  (left / level, d10) and **passive Perception**.
- **Middle**: the 18 skills with their bonuses (a dot marks the proficient ones).
- **Right**: languages, the other proficiencies (tools, weapons, armor) and the **features and
  traits** of the class, the feats and the race (its lineage's, those of the levels reached). Up /
  Down picks one; its rules text shows at the bottom.

- **Speed**: a hero walks at their race's speed / 30 ft (a goliath or a wood elf at 35 ft is a
  sixth faster).
- **Darkvision**: a hero whose race has it sees dark places as dim ones: the night and caves are
  lifted towards a dim grey (the SRD: in darkness only shades of grey), lit places stay as they are.
  It is that of the one you walk, in a fight of the one whose turn it is ([whose eyes](#whose-eyes-the-screen-shows)).

Every check shows a line on screen ("Persuasion: 14 vs DC 13 - success"; *Show check results on
screen* in the project turns it off) and goes into the journal's **Rolls** page: the last 50 checks,
saving throws and dice rolls with their dice, total, DC and result, kept in the save game.

**Events and scripts**: the *Ability check* and *Saving throw* actions roll and run their *On a
success* or *On a failure* actions; the *Check passed* condition asks about the last check later;
*Roll dice* rolls `2d6+STR` into a variable; *Proficient in* and *Set proficiency* ([Events ›
Actions](07-events.md#actions)). Scripts: `check`, `save`, `roll`, `modifier`, `ability`,
`proficiency`, `is_proficient` ([Scripting › Rules](08-scripting.md#rules-srd-521-dice-abilities-and-checks)).
Automated runs make the dice repeat with `seed N` (autoplay) or `RUSTPG_SEED`.

**In the example** the hero has STR 15, DEX 14, CON 13, INT 10, WIS 12 and CHA 8, and is proficient
in Athletics, Perception, Persuasion and Thieves' Tools. They can pick the locked chest by the
river near the farm (DC 12), read the shrine's carvings in Whisperwood (Religion, DC 12: lore and a
little experience) and ask Tilda for a little more after the rat hunt (Persuasion, DC 13).

**Stat blocks**: every character can have an SRD stat block (abilities, armor class, hit points,
speed, proficiencies, challenge and XP), from the SRD 5.2.1's 26 humanoid templates (commoner, guard,
bandit, warrior veteran, priest, tough…) or filled in by hand ([Characters › Stat
blocks](06-characters.md#stat-blocks)). Fights use them ([Health and combat](#health-and-combat)); scripts read them with `npc_stat`, and
automated runs see them in `statblocks=`.

What isn't there yet: classes (0.30) and the SRD's weapons and armor (0.31): [The SRD 5.2.1
rules › What is simplified](19-srd-rules.md#what-is-simplified).

### Heroic Inspiration

The SRD 5.2.1's **Heroic Inspiration** (since 0.42): the hero holds one at a time. It comes from the
story: the *Heroic inspiration* action ([Events](07-events.md#actions)) or the script function
`give_heroic_inspiration()` ([Scripting](08-scripting.md)); `has_heroic_inspiration()` asks for it and
`take_heroic_inspiration()` takes it away. It **rerolls the hero's first failed d20 test**: an ability
check, a saving throw, an attack roll that misses or a death saving throw; the new roll counts ("…
(heroic inspiration)" in the *Rolls* page and the fight log, a toast says so). Each party member holds its
own (since 0.44): a member whose race gives it at a long rest (a human's *Resourceful*) gains it then, and it
rerolls that member's own failed attack roll, check, saving throw or death save; the action and the script
functions give the hero's only.

*Options › Gameplay › Heroic Inspiration*: **Auto** (the default) spends it on the first failed test;
**Keep it** keeps it until the player arms it: in a fight the class window (the action bar's *Class*)
has a row *Heroic Inspiration*, and outside fights (since 0.42) the action bar's *Class* list has it
too (for a check or a saving throw there; *Class* shows while the hero holds one, also without class
actions); the next failed test after that uses it (it stays armed, also after the fight, until it is
spent). The status frame shows the badge `INS` while it is held (`INS*`
armed with *Keep it*), the character window the row *Heroic Inspiration* (No / Yes / Armed). It is
kept in the save game. `status` prints `inspiration=none|held|armed`. With *Keep it* a member's is armed in its
Class window on its turn; `companions=` shows `:inspiration` (held) or `:inspiration_armed`.

### Feats

A **feat** is a talent (SRD 5.2.1, since 0.42; [Definitions › Feats](05-database.md#feats)). The hero
takes one where the class gives *Ability Score Improvement* (a General feat, or any feat it qualifies
for), with a *Fighting Style* feature (a fighter at level 1, a paladin and a ranger at 2, a champion
again at 10: Archery, Defense, Great Weapon Fighting, Two-Weapon Fighting) and at level 19 (an Epic
Boon, or any feat it qualifies for). The level-up window and the creator offer only the feats whose
prerequisite the character meets (a level, an ability score, a feature), each shown with its
category, prerequisite and text; a feat that raises ability scores adds a row a point (*Ability
score*: +1 to one of those it allows, below its maximum), Skilled three rows of *Skill or tool*.
Party members with a class take theirs in the same window. A story can give one outright
(`give_feat`, the action *Give feat*); every hero starts with the background's Origin feat (and a
human with a second, *Versatile*), chosen with its choices in the creator. **Magic Initiate** teaches
two cantrips and a level 1 spell of the cleric, druid or wizard list: they are class actions (in the
action bar, under *Class*, in fights and outside them) and stand on the *Spells* tab, the cantrips at will, the spell once a long rest without a slot
("No uses left" until the next one), cast with the ability picked with the feat. What
they do in play:

| Feat | In play |
|---|---|
| *Alert* | the proficiency bonus is added to initiative (the fight's log: *Initiative proficiency +2*); the swap with an ally is not played |
| *Magic Initiate* | two cantrips and a level 1 spell, cast in fights and outside them |
| *Savage Attacker* | once a turn a weapon's damage is rolled twice and the higher kept (the log shows both) |
| *Skilled* | three skills or tools chosen when taken |
| *Ability Score Improvement* | +2 to one score or +1 to two, at most 20 |
| *Grappler* | +1 Strength or Dexterity; advantage on attacks against the creature the hero grapples (the hit-and-grab and the faster dragging are text) |
| *Archery*, *Defense*, *Great Weapon Fighting*, *Two-Weapon Fighting* | as the fighting styles above |
| *Boon of Combat Prowess* | once a turn a missed attack hits instead (*Peerless Aim* in the log) |
| *Boon of Irresistible Offense* | bludgeoning, piercing and slashing damage ignores resistance (the Overwhelming Strike is text) |
| *Boon of Spell Recall* | a slot of level 1 to 4 is kept when a d4 shows its level (*the spell slot is kept*) |
| *Boon of Truesight* | truesight 60 ft |
| *Boon of Dimensional Travel*, *Boon of Fate*, *Boon of the Night Spirit* | their ability score increase; the rest is text |

The status line's `feats=` says which feats the hero and the party have ([Testing](17-testing.md)).

### Alignment and gods

The hero's **alignment** (since 0.42) is the SRD's two axes: law or chaos (lawful, neutral, chaotic)
and good or evil (good, neutral, evil), so one of nine (*Lawful good*, *Neutral*, *Chaotic evil*…), or
none. The character creator asks for it on its step *Alignment and god* (Neutral at first); a project
switches the question off with *Settings › Hero & party › Character creator › Ask the hero's
alignment*, and its heroes then have none. No class asks for one, and nothing in the rules follows
from it: the story does. The condition *Alignment is…* ([Events](07-events.md#conditions)) and
`alignment_is("any good")` ([Scripting](08-scripting.md#player)) test it whole, by one axis or as a set
("lawful or neutral good", negated "not evil"); the action *Set alignment* and `set_alignment()` change it
(one axis alone too: a dark deed makes the hero evil and leaves the law alone). Stat blocks have an
alignment too (a creature's: *Unaligned* for beasts), shown in the bestiary; a companion's shows
beside its name at the top of its window, as the hero's on the sheet (nothing for an unaligned one).

**Gods** are a project's own (*Characters › Gods*, [Definitions](05-database.md); the SRD 5.2.1 has
none, so the engine has no gods of its own and the starter library brings none): a name, a title, a
description, an alignment, the domains it stands for (words), a holy symbol and its pantheon (a name:
the gods with the same one are a pantheon, listed together). A project with gods asks for one on the
same creator step, the god's holy symbol, title, alignment, domains, pantheon and description beside the
list. The classes of *Classes that must choose a god* (default: the cleric) can't go on without one
("Your class needs a god: choose one."); every other hero may choose one or none. A hero who takes such a
class later by [multiclassing](#multiclassing) without a god is asked for one in the level-up window
(the row *God*). A god changes no rule: a temple's priest, a shrine or a quest asks for it with the
condition *Worships* or `worships("id")`, the action *Set god* or `set_god("id")` makes the hero take
one (a vow), and `god_alignment("id")` lets a priest compare the god's alignment with the hero's.

The character window's *Sheet* shows both: the alignment after the race at the top, the god (with its
title) beside the level. Both are kept in the save game; `status` prints `alignment=lawful-good:LG`
and `god=solenna:LG` ([Testing](17-testing.md)).

The example's chapel has both in play: the gods of *the Ember Court* (Solenna the Hearthkeeper, lawful
good; Ormaric the Ledger-Keeper, lawful neutral; Brookwen the River Daughter, neutral good; Tamsel the
Green Wanderer, neutral; Corvane the Laughing Crow, chaotic neutral; Vauldren the Ash Below, neutral
evil). Emberbrook follows Brookwen: Brother Ansel, her priest (in the chapel in the mornings and evenings, at
the graves in the afternoon; his graves are marked by stelae carved with her three waves), says what he sees in a
hero whose alignment or god differs from Brookwen's, and offers a good hero another answer than an evil one; asked
about her, he offers the vow to a hero without a god. (His answers for a good and for an evil hero are one
*Choice* whose answers have conditions: *Alignment is good*, *Alignment is evil*, [Events](07-events.md#actions).) Brookwen's shrine beside the altar blesses her followers once
a day (up to 20 hit points, only what is missing, and Heroic Inspiration) and stays cold for everyone else.

### Projects of earlier versions

A project made before 0.45.0 (among them those of 0.27 and older, with a skill tree instead of the SRD's
proficiencies) is refused with one message ([Older projects](01-getting-started.md#older-projects)), and so is a
save game of such a version: the game says so instead of loading it.

## Spellcasting

Spells are the **SRD 5.2.1's** (since 0.42; the SRD 5.1's from 0.30): *Rules › Spells*, the starter
library's 289 that act in play, with their texts ([Asset library › The SRD 5.2.1 data](11-asset-library.md#the-srd-521-data);
[The SRD rules](19-srd-rules.md) lists what of them stays text). The
casting classes (bard, cleric, druid, paladin, ranger, sorcerer, warlock, wizard) cast them with
**spell slots** by their class level (the class's table); a spell of level 1 to 9 takes a slot of
its level or higher, a **cantrip** (level 0) none and grows with the caster's level. Mana is gone.

- **Knowing and preparing**: a bard, ranger, sorcerer and warlock **know** the spells their
  level-ups choose; a cleric, druid and paladin **prepare** from their class's whole list (the
  spellcasting modifier + their level, half the level for a paladin); a wizard writes spells into a
  **spellbook** (six at level 1, two each level, more copied from scrolls and books) and prepares
  from it. Cantrips are chosen at level-ups. The [level-up window](#classes-and-levels) asks for
  the new cantrips and spells; a new preparing caster starts with the first spells of its list
  prepared.
- **Save DC and attack**: 8 + proficiency + the spellcasting modifier (INT, WIS or CHA), and
  proficiency + the modifier for spell attacks.
- **Components** (since 0.31): a spell with a material component (*M*) needs a **component pouch**
  or a **spellcasting focus** in the caster's bag or hands (an arcane focus, a holy symbol, a druidic
  focus, a bard's musical instrument; any of them does). The casting classes start with one. Costly
  materials aren't used up yet. A caster in **armor it isn't proficient with** can't cast at all
  ("Untrained armor"). A project without any focus item needs none.
- **Slots come back** after a long rest; a warlock's (pact magic: few slots, all of its highest
  level) after a short rest too. **Rituals**: a bard, cleric, druid or wizard casts a ritual spell
  it knows or prepared without a slot outside fights, and ten minutes pass.
- **In a fight** the action bar's **Cast** entry (2) opens a window with every spell it can cast
  now, a row for each slot level it has left (a higher slot **upcasts** it, more damage or more
  targets), with its range and area; spells it knows but can't cast now are greyed with why (no
  slot left, untrained armor, no focus). **One spell with a slot a turn** (SRD 5.2.1): after a spell
  that spent a slot, another slot spell that turn is refused ("One spell slot a turn"); cantrips,
  scrolls and a monster's innate spells don't count. The spell picked is aimed; E / Enter or a click casts it at
  the creature or tile under the cursor. The line above
  the bar tells the spell, the slot, its area and its save or attack bonus. **Areas** are drawn on
  the grid: spheres and cylinders around the aimed tile (around the caster for a *Self* spell), cubes
  on it, cones and lines from the caster toward it; everyone inside is a target, allies too. A
  cone covers as many tiles in every direction (since 0.36: a 15 ft cone 11 straight ahead, 12
  along a diagonal, a solid wedge the same on both sides of the aim; before, a diagonal one had
  8); a line is as many tiles in every direction (a 15 ft line: 3 tiles
  straight ahead and 3 along a diagonal) and one tile wide, or two when its text says 10 feet (*Gust of Wind*, an ancient black
  dragon's breath; since 0.45). What a big creature breathes starts at the edge of its space (since 0.45), and the tiles a breath
  covered stay marked for a moment. **Of the caster's choice** (since 0.45): *Slow*'s six in its cube, *Sleep* and *Weird* take
  foes only, *Mass Cure Wounds* the hurt of the caster's own side. **What stays at a place** is cast where nobody stands, too
  (*Web*, *Entangle*, *Grease*, *Fog Cloud*, *Darkness*, *Silence*, the walls…; since 0.45), and so is a spell
  that only strikes those in its area, a *Fireball*: it takes its slot and burns nobody (since 0.45). The computer's casters never waste one so.
  **Whom you can see** (since 0.45): a spell on "a creature you can see" (*Hold Person*, *Magic Missile*, *Healing Word*) can't be cast at one who is
  invisible to the caster or behind darkness or fog ("You can't see them"), and an area of such a spell leaves them out. *Entangle* doesn't hold its caster.
  *Misty Step* goes to "an unoccupied space you can see" (since 0.48): not while its caster is blinded, nor into darkness or fog, nor behind a wall,
  a tall prop or a shut door (an open door, a counter or a fence hides nothing); *Dimension Door* asks for no sight.
  So do the spells that name "a point" or "a space you can see": *Arcane Hand* (as it appears), *Black Tentacles*, *Call Lightning* (each bolt), *Conjure
  Animals*, *Conjure Fey*, *Earthquake*, *Faithful Hound*, *Floating Disk*, *Giant Insect*, *Guardian of Faith*, *Magic Circle*, *Major Image*, *Mass Cure
  Wounds*, *Meteor Swarm* and *Summon Dragon*. An area laid where the caster sees takes those in it who are unseen, too. Outside a fight no point is
  picked: they are refused when the caster sees no place around them. A *Fireball* ("a point you choose") needs no sight.
- **What spells do** (their *parts*): a spell attack (the damage on a hit, a critical hit doubles the
  dice) or a saving throw against the DC (damage halved or none on a success, conditions only on a
  failure; Evasion counts), damage, healing, temporary hit points, conditions (paralyzed, prone,
  frightened…), boons and banes (Bless and Bane's d4 on attacks and saves, Shield and Shield of Faith
  on AC, Mage Armor's AC 13 + DEX, Haste, Longstrider, resistances), light, Knock (the lock within
  two tiles opens), a beast's shape (*Polymorph*), summoned creatures (*Find Familiar*), a script function. The fight log tells each target's save and damage. See *Shapes and
  summons*.
- **Speed outside fights** (since 0.48): what a spell does to a creature's Speed counts while you explore too, for the hero and the party's
  members: *Longstrider*'s 10 ft, *Haste*, *Phantom Steed*'s 70 ft, and what slows (*Gaseous Form*). Whoever has a Speed of 0 by a spell
  (*Meld into Stone*) stays where they are, also when the party walks on. In a fight the same feet count once, as before.
- **More spell parts** (0.32):
  - **Teleport**: the caster to the aimed free tile within range (*Misty Step* 30 ft as a bonus
    action, *Dimension Door*); cast outside a fight, as far as the range goes straight ahead.
  - **HP pool**: the dice's total in hit points; the creatures in the area, the fewest hit points
    first, get the condition while the pool covers them (a project's own spell; since 0.42 no
    library spell uses it: *Sleep* and *Color Spray* are saves).
  - **Mark**: a boon on the caster aimed at the target: *Hunter's Mark* (+1d6 on weapon hits against
    it).
  - **Boons**: damage on weapon hits (*Divine Favor* +1d4 radiant), a die on the next ability check (*Guidance*), advantage on checks of the target's
    best ability (*Enhance Ability*), *Beacon of Hope* (advantage on WIS and death saves, healing at
    its most), AC at least 16 (*Barkskin*), *Shillelagh* (the melee weapon's die becomes 1d8, attacks
    and damage use the spellcasting ability, the hits are magical).
- **Spells that work on the world** (since 0.46): *Mage Hand* and *Unseen Servant* use a door, a lever or a chest from afar, *Mending* takes rust off gear or makes a damaged or broken thing beside the caster whole (a broken door is shut again), *Arcane Lock*
  locks what has a lock, the utility cantrips light and put out fires. Divinations answer from what is on the map; *Clairvoyance*, *Arcane Eye* and *Scrying* show a place far off;
  *Rope Trick*, *Tiny Hut* and *Magnificent Mansion* are a rest anywhere. Outside a fight such a spell asks for a place: click it, right-click leaves it. What each of
  the 54 does and leaves out: [the SRD rules](19-srd-rules.md#the-54-spells-of-046).
- **SRD 5.2.1 parts** (since 0.42):
  - **Weapon attack**: the caster attacks with the weapon in hand as part of the spell, with the
    spellcasting ability instead of STR or DEX, the spell's damage added on a hit (*True Strike*:
    1d6 radiant more from level 5, 2d6 from 11, 3d6 from 17).
  - **Saves again each turn** (*Repeat*): a target held by the spell's condition repeats the save at
    the end of each of its turns and is free on a success; *then*, a condition that follows a second
    failure (*Sleep*: incapacitated, then unconscious, a WIS save; elves and those immune to
    exhaustion or to being unconscious succeed: "doesn't sleep"). *Hold Person*, *Hold Monster*, *Blindness/Deafness*,
    *Slow*, *Confusion*, *Hideous Laughter*, *Phantasmal Killer*, *Ray of Enfeeblement*,
    *Sunburst*, *Power Word Stun* and *Contagion* use it. *Slow* (since 0.45 by its whole text): half the speed, 2 less on AC and
    Dexterity saves, no reactions, an action or a bonus action, one attack with the Attack action, and a spell with gestures (S) fails
    one time in four, its slot spent. *Flesh to Stone* and *Contagion* count (since 0.45): three saves
    made end them, three failed turn to stone (or let the contagion last without more saves), in any order. Concentrated on for
    its whole minute, *Flesh to Stone* is for good: until *Greater Restoration* ends it. *Dominate Person*, *Dominate Beast* and
    *Dominate Monster* (since 0.45) let their target save again whenever it takes damage, not at its turns. *Weird* hurts again (5d10) at each
    failed save.
  - **Confusion** (since 0.45) takes the target's bonus actions and reactions and rolls a d10 as its turn starts: 1 it walks off in a random direction, 2 to 6 it does
    nothing, 7 or 8 it strikes at a random creature in reach, 9 or 10 it does as it likes. The log says which.
  - **Breaking free** (since 0.45): *Entangle*, *Web*, *Black Tentacles* and *Ensnaring Strike* hold until the *Escape* action, a Strength (Athletics)
    check against the spell's DC, succeeds. *Ensnaring Strike*'s vines hurt at the start of each turn, without a save.
  - **Who saves how** (since 0.45): a plant always fails against *Blight*, a construct has disadvantage against *Shatter*, a Large or larger creature
    advantage against *Ensnaring Strike*. The caster's friends let *Calm Emotions* happen. *Hypnotic Pattern* does nothing to a creature that can't
    see it, and *Chain Lightning* leaps only within 30 feet of its first target.
  - **A higher maximum** (since 0.45): *Aid* raises the hit point maximum and the hit points by 5 for each slot level above 1, *Heroes' Feast* by 2d10; when it
    ends, what is above the old maximum is gone. *Prayer of Healing* also gives a short rest's benefits (hit dice, what a short rest brings
    back) to each target, once until its next long rest.
  - **What ends it early** (since 0.45): *Sleep*, *Hypnotic Pattern* and *Eyebite*'s sleep are over for a target that takes
    damage or whom another creature shakes out of it with its action (*Help*). Who is held by the pattern has a speed of 0.
  - **On a successful save** (since 0.45): what follows this part is for those who made the save (*Flesh to Stone*: can't
    move for a round; *Ray of Enfeeblement*: disadvantage on the next attack). **Only** with *more than* so many hit points
    is the same for the healthy (*Power Word Stun*: above 150 it only stops them for a round).
  - **Again on later turns** (*Again*): while the spell lasts, the caster uses it again without a
    slot, as an action or a bonus action (*Spiritual Weapon*, *Flaming Sphere*, *Call Lightning*,
    *Heat Metal*, *Arcane Sword*, *Sunbeam*, *Vampiric Touch*, *Produce Flame*'s thrown flame): the
    Cast window lists it as a row *again*. With **At once** it acts in the turn it is cast too (*Sunbeam*'s first beam, *Call
    Lightning*'s first bolt, *Heat Metal*'s first damage); without, casting only begins it (*Flame Blade*, *Dragon's Breath*,
    *Produce Flame*).
    *Heat Metal*'s damage, each time, asks for a CON save (since 0.45): who fails drops the metal weapon in its hand, beside it, and fights on
    without it until it steps there and picks it up; one in Medium or Heavy metal armor, or without such a weapon, has disadvantage on attacks and
    ability checks until the caster's next turn. Who dropped it isn't burnt again (*It dropped the metal*).
  - **Drain**: the caster heals half the damage dealt (*Vampiric Touch*).
  - **After a melee hit**: a smite (*Divine Smite*, *Shining Smite*, which was *Branding Smite*) is cast
    as a bonus action right after the caster hits with a melee weapon: the Reaction window offers each
    smite spell once, with its slot (`Shining Smite (slot 2)`; a feature's casting without a slot first,
    `Divine Smite (no slot)`): its damage joins the hit, the slot (or the feature's use) and the bonus
    action are spent; cast by itself it is refused ("Cast it right after a melee hit").
  - New boons and banes: **No healing** (*Chill Touch*: the target can't regain hit points until
    the caster's next turn), **Exposed** (*Guiding Bolt*: the next attack against the target has
    advantage; *Shining Smite*: every attack against it while the spell lasts), **a die to damage
    rolls** (*Ray of Enfeeblement*: 1d8 less on the target's weapon damage).
    Since 0.45: **a speed times a number** (0: it can't move), **disadvantage** on attacks, ability checks or saves, all of
    them, those with one ability or only the next one (*Vicious Mockery*: the next attack; *Heat Metal*: attacks and checks
    until the caster's next turn), **no opportunity attacks** (*Shocking Grasp*), **glowing** (*Faerie Fire*, *Starry Wisp*,
    *Shining Smite*: neither invisible nor hidden by darkness).
  - **A choice when cast** (*Mode*, since 0.42): a spell with modes asks which after it is picked: the
    Cast window shows a window with the spell's name and the question (*Chromatic Orb: Which kind of damage?*, *Command: What do you command?*, since 0.46;
    before, always *Which way?*), a row a mode and what it does, the action bar's list
    the same, and so do a spell being readied, a wand, a staff and a scroll (since 0.46; a readied one goes off in the way chosen then) (*Chromatic Orb*'s Acid, Cold, Fire, Lightning, Poison or Thunder, *Enlarge/Reduce*,
    *Eyebite*'s Asleep, Panicked or Sickened, *Telekinesis* away from or toward the caster,
    *Compulsion*, *Conjure Minor Elementals*' damage type, *Fire Shield*'s warm or chill shield); the
    fight log names it (`Chromatic Orb [Cold]`). The computer's casters take the first, and of *Command*'s words the one that serves.
    A mode for higher slots alone is grey below them ("A higher spell slot is needed": *Create Undead*'s Ghasts, Wights and Mummies).
  - ***Command*'s words** (since 0.45): on its next turn the creature does what it was told, and the turn is over: it comes up to the caster
    (*Approach*), lets what it holds fall (*Drop*), runs away (*Flee*), falls prone (*Grovel*) or stands there (*Halt*). The window says so
    beside each word (since 0.46).
  - **Leaps** (since 0.45): when two of the dice of *Chromatic Orb* show the same number it leaps to the nearest other foe within 30 ft of the one it hit,
    with a new attack roll and new damage: as many leaps as the slot's level, nobody twice. The orb is seen flying, and each leap from the one it
    hit to the next, whose damage shows as the orb lands (since 0.46).
  - **Later damage** (since 0.45): *Acid Arrow* and *Vitriolic Sphere* burn once more at the end of the target's next turn; an *Acid Arrow* that misses still
    splashes for half of its first damage.
  - ***Arcane Hand*** (since 0.45) does one of five things, chosen when it is cast and each time it is used again (a bonus action): *Clenched Fist* strikes,
    *Forceful Hand* pushes, *Grasping Hand* grapples (escape with the *Escape* action), *Grasping Hand: crush* hurts the one it holds, *Interposing
    Hand* gives the caster half cover against the foe aimed at. It does one at a time: doing something else lets go of whom it held.
  - ***Hex*** asks for an ability (since 0.46): the target has disadvantage on checks made with it, besides the caster's 1d6 more necrotic damage.
    The computer's casters choose Dexterity against one that is hidden or nimbler than strong, else Strength. Once its target has dropped to 0
    hit points, the Cast window has it a second time from the next turn on (*again*): a bonus action curses a new creature, without a slot, with the same
    ability and for the time the spell has left. The computer's casters do so too.
  - ***Hunter's Mark*** goes on to a new quarry the same way (since 0.46), already in the turn its target fell. Until then the ranger has Advantage on the
    *Search* action's Perception check for the marked foe when it hides, and 5 more on the passive Perception that finds it. Hiding alone calls for it:
    nobody rolls Survival to find a creature in the game.
  - ***Banishment*** (since 0.46) takes whoever fails its Charisma save out of the world: it can't act, and nothing reaches it, until the spell ends. Then it
    stands where it stood, or in the nearest free place when somebody stands there. An aberration, a celestial, an elemental, a fey or a fiend
    is gone for good when the caster concentrated for the whole minute: it counts as defeated, without a body. A party member always comes back.
  - ***Animate Dead*** and ***Create Undead*** (since 0.46): the undead of several castings add up, each obeys for 24 hours. Then it stops obeying and
    turns on whoever made it and their party (it is worth no XP and leaves no body: they made it). The
    way *Keep control* makes none and gives those there 24 hours more: four with *Animate Dead* (two more a slot level above 3), three with *Create
    Undead* (one more a level above 6), those whose time runs out first. They stay behind when the party leaves the map, as every summoned creature does.
  - ***Invisibility*** ends when its bearer makes an attack roll, deals damage or casts a spell, and so does *Sanctuary* on its bearer
    (since 0.46); *Greater Invisibility* doesn't. A *Potion of Invisibility* ends the same way, and *Dust of Disappearance* for each it hides; a
    *Ring* and a *Cloak of Invisibility* go on ([Magic items](#magic-items)).
  - ***Bestow Curse*** (since 0.45) asks which curse: disadvantage on the checks and saves of one ability, on attacks against the caster, a Wisdom save at the
    start of each turn or only the Dodge action, or 1d8 more necrotic damage from the caster.
  - ***Calm Emotions*** (since 0.45) asks too: immune to Charmed and Frightened, or **indifferent**: such a foe takes no part in the fight until it, or
    one of its own side in its sight, is hurt. One choice for the whole casting.
  - **Forced movement** (*Push*): a target that failed its save (or was hit) is pushed straight away
    from where the spell comes from, or pulled toward it, tile by tile as far as the way is free: a
    wall, a drop or another creature stops it, and it provokes no opportunity attack (*Thunderwave*
    10 ft, *Gust of Wind* 15 ft, *Telekinesis* 30 ft). The log says `pushed 10 ft`.
  - **Compelled** (a boon of the spell on the target): on each of its turns it first spends its
    movement walking straight away from the caster or toward it (*Compulsion*, *Eyebite*'s panic), or
    dancing where it stands (*Irresistible Dance*), then repeats its save when the spell lets it.
  - **Only on some creatures** (*Only*): a spell that works on some creature types only (*Animal
    Friendship* on beasts: aimed at another, "Not a creature this spell works on", and its area leaves
    them out) or a part of it that acts only on some (*Divine Smite*'s 1d8 more against Fiends and
    Undead) or only at a number of hit points or fewer (*Divine Word*'s bands).
  - **Kill** at a number of hit points or fewer: the target dies at once, with no save of its own
    (*Power Word Kill* at 100, else 12d12 psychic; *Divine Word* at 20 after a failed save).
  - **On the caster** (a boon's *on caster*): an area spell whose boon is the caster's alone
    (*Detect Magic*, *Detect Evil and Good*, *Detect Poison and Disease*: what they sense glows within
    30 ft, `detect=`; the creatures around are not touched, and none of them starts a fight).
  - **At the start of its turns** (*Repeat*'s *start*): the target takes the spell's damage first, then
    saves, and a success ends it (*Searing Smite*'s burning: `Searing Smite 4`, `Searing Smite holds`).
  - **Hitting back** (*Retaliate*): a creature within 5 ft that hits the one with the boon in melee
    takes its damage (*Fire Shield*: 2d8 fire or cold; the log says `Wolf: Fire Shield 5`).
  - **Travel** (since 0.42): the party goes to another map as through a portal, with the fade, the
    companions and the autosave of a map change. In a fight a travel spell with a casting time of one
    action (*Teleport*, *Transport via Plants*, *Word of Recall*'s return) moves the caster to a free,
    walkable square of the map instead, as *Misty Step* does: within the spell's range (the squares
    it reaches are shown on the grid; one further is refused with `Out of range`, one taken or
    blocked with `Not a free square`), anywhere for a range of Self or Sight; a monster with such a
    spell hops toward its target when no foe is in reach, or away from melee when it is hurt.
    Spells of a minute or more stay out of fights. Outside fights the action bar's list asks
    where, a row a place of
    the world maps the party has found (not those on the map it stands on), or the places the spell
    names itself (a map and a spawn point, with a name). A travel spell may also *mark* where the
    caster stands, and another way of it goes back to that spot (*Word of Recall*'s sanctuary;
    `spell_marks=`, kept in the save). Only the hero's casting moves the party. *Teleport*,
    *Teleportation Circle* and *Transport via Plants* take the party to a found place, *Word of
    Recall* to its sanctuary; *Tree Stride* is a step within 500 ft (as *Misty Step*). Nowhere to
    go: `Nowhere to go`.
  - **Wards** (a lasting area's *ward*, *antimagic* and *keep out*, since 0.42): a spell of the
    ward's level or lower (one more for each slot level it was cast above its own) cast from outside
    the area has no effect on anyone inside (*Globe of Invulnerability*, level 5; the log says
    `Goblin Archer: no effect (Globe of Invulnerability)`); in *antimagic* no one inside casts at all (`Antimagic: no
    magic works here`) and nothing from outside reaches in (*Antimagic Field*); *keep out* stops the
    creatures the spell hinders from walking into it in a fight (*Antilife Shell*: the caster's foes
    but Constructs and Undead). The areas are drawn in pale violet.
  - **Advantage and guarding** (the boons *Advantage* and *Guarded*, since 0.42): advantage on the
    saves, attack rolls or checks the boon names (*Holy Aura*: saves; *Foresight*: every D20 test),
    and Disadvantage for whoever attacks the one who has it (*Holy Aura*, *Foresight*). Badges `ADV`
    and `GRD`.
  - **Two rolls** (*Burst*, since 0.42): after the spell's attack, hit or miss, it bursts round its
    target: the target and the creatures within the burst's feet save (*Ice Knife*: 5 ft, Dexterity,
    2d6 cold, 1d6 more a slot level). The log shows the attack roll, then each save.
  - **Turns in a row** (*Extra turns*, since 0.42): the caster plays the next turns too, no one else
    acting meanwhile (*Time Stop*: 1d4 + 1); the order strip shows `+2 turns` under the caster, the log
    `another turn, time stopped`, and an attack, a spell or damage of the caster that reaches another
    creature ends it (`time flows again`).
  - **Hanging in the air** (the boon *Levitated*, since 0.42): the target rises off the ground (drawn
    a tile and a half up, badge `LEV`), can't move, and no melee attack from the ground reaches it or
    it them (`Out of reach: it hangs in the air`); when the spell ends it falls, with the boon's falling
    damage (*Levitate*: a foe after a failed Constitution save, or the caster or an ally; *Reverse
    Gravity*: everyone in the Cylinder who fails a Dexterity save, 10d6 when they fall; a warlock's
    *Ascendant Step* lifts the warlock for 10 minutes).
  - **Spell-made objects** (a lasting area's *object*, *cage*, *passable* and *moves*, since 0.42): a
    prop of the project stands on each tile of the area while it lasts. A *cage* closes the eight
    tiles round the aimed one for walking both ways (*Forcecage*: those standing there are pushed out,
    and one teleporting out of it saves on Charisma first). A *passable* wall stops no one but harms
    the foes who pass through it (*Prismatic Wall*). A moving wall goes its feet straight away from the
    caster at the start of the caster's turns, or every six seconds outside fights, and sweeps the
    creatures in its way along to its far side, where its parts strike them again (*Tsunami*: 50 ft
    a round). `areas=` adds the decorations: `forcecage:8:600s+8cage@14,6`.
  - **A minute's spell to open a fight**: a spell with a casting time of a minute or more that is
    aimed at foes (*Tsunami*) is cast from the action bar as a fight's opening: the casting began
    before they noticed, so the hero's first turn casts it.
  - Spells that hurl several darts or rays without a save (*Magic Missile*: three darts of 1d4 + 1,
    one more each slot level; *Scorching Ray*: three rays, each with its own attack roll) send them
    all at the aimed creature, each with its own damage roll; damage of several parts is rolled part
    by part.
- **Defences** (boons): *Blur* (attackers that rely on sight have disadvantage), *Mirror Image*
  (three images: an attack hits one on a d20 of 6, 8 or 11+ by how many are left, and a hit on it
  against AC 10 + DEX ends it), *Sanctuary* (an attacker makes a WIS save against the caster's DC
  or loses the attack; since 0.46 so does whoever casts a damaging spell at its bearer, one save for the spell, but not for an area that reaches it;
  attacking ends it), *Protection from Evil and Good* (aberrations,
  celestials, elementals, fey, fiends and undead attack with disadvantage), *Protection from Energy*
  (resistance to fire), *Death Ward* (the first drop to 0 HP leaves 1), *Warding Bond* (+1 AC and
  saves, resistance to all damage; the caster takes the same damage, outside fights too since 0.45; the bond ends when its caster is at 0 hit points, when the
  two are more than 60 ft apart, or when it is cast again on either of them), *Freedom of Movement* and
  *Mind Blank* (immunity to conditions: paralyzed and restrained, charmed).
- **Ending spells**: *Greater Restoration* (charmed, petrified, a level of exhaustion, curses, what was taken off the hit point maximum; a *Cure*
  part's switches), **Dispel** (*Dispel Magic*: the spells on the target, or a lasting area at
  the aimed tile, end; up to the slot's level at once, a higher one with a check of the caster's
  spellcasting ability against DC 10 + its level; a spell its caster concentrates on ends for
  everyone) and **Counter** (*Counterspell*, a reaction: when a foe within 60 ft casts a spell, the
  foe makes a CON save against the countering caster's DC; on a failure the spell is lost ("is
  countered") and the foe keeps its slot, on a success it goes on (since 0.42; before, a check by the
  slot's level); the hero is asked in the Reaction window, monsters with it in their spells
  counter a spell of 1st level or higher).
- **Life and death** (a spell part *Revive*, since 0.44 on a body): in a fight it is cast at the square
  where a dead party member's body lies (or one next to it); outside fights it takes the body nearest
  the caster (within two tiles), else a body the caster carries in its bag. A member only down there
  gets up instead. The dead one comes back if it died at most the spell's time ago: *Revivify* a
  minute (with 1 hit point; a minute of **real play**: 60 seconds outside fights (not counting
  those with a window open), ten rounds in one, whatever the clock does: every limit of a minute or less counts so), *Raise Dead* ten days (1 hit
  point), *Resurrection* a century (all hit points), each in game time. A spell part with **Works
  without the body** (*True Resurrection*) needs none: with no body at hand the caster chooses among
  the dead party members, and the one chosen stands beside them. In a fight it is back in the order
  ([Death in the party](#death-in-the-party)).
- **Costly components**: a spell whose material component is worth 10 gp or more needs it as items
  in the caster's bag or hand (since 0.46 also in hand: a flask of holy water), and casting uses them up (the definition's *costly* items; cheaper
  components are the component pouch's or the focus's): *Revivify* 3 diamonds, *Raise Dead* 5,
  *Resurrection* 10, *Greater Restoration* and *Stoneskin* 4 diamond dust, *Continual Flame* ruby
  dust, *Warding Bond* 2 platinum rings, *Find Familiar* charcoal, incense and herbs, *True Seeing*
  an eye ointment, *Magic Circle* silver salt, *Protection from Evil and Good* a flask of holy water, *Divination* and *Legend Lore*
  incense, *Forcecage* ruby dust, *Heroes' Feast* and *Reincarnate* diamonds, *True Resurrection* a flawless diamond, *Teleportation
  Circle* ink, *Arcane Lock* diamond dust (library items; the example's dwarf merchant sells diamonds).
  Scrolls and monsters' spells need none.
- **Exploring** (boons, and a *Find traps* part): *Feather Fall* (no falling damage, not prone),
  *Jump* (long jumps three times as far), *Spider Climb* (climbable walls without a check), *Fly*
  (60 ft flying speed: over drops while exploring, over drops and water in fights), *Comprehend
  Languages* and *Tongues* (`knows_language` is true for every language), *Pass without Trace*
  (+10 to Stealth checks for up to six), *Detect Magic* (what it senses within 30 ft glows: magic items lying there, carried or in a
  container), *Detect Poison and Disease* and *Detect Evil and Good* (the same glow for poisons and
  poisonous creatures, or for creature types; `status` prints `detect=`), *Find
  Traps* (the armed traps within its range are found and shown). The library has no *Identify*
  (there are no unidentified items) and no *Water Breathing* or *Water Walk*.
- **Lasting areas** (a spell part *Lasting area*): the spell's area stays on the map for its
  duration, in fights by rounds and while exploring (every six seconds), drawn as a tint (fog grey,
  darkness black, walls stone). What it does, by its switches:
  - **fog** / **darkness**: who stands inside can't be seen (*Fog Cloud*, *Cloudkill*, *Stinking
    Cloud*; *Darkness* also against darkvision; blindsight and truesight still see);
  - **difficult**: moving through costs double (*Spike Growth*, *Web*, *Entangle*, *Grease*,
    *Black Tentacles*, *Sleet Storm*), for the caster's foes only with **foes only**;
  - **acts again**: the spell's save, damage and condition hit a creature that starts its turn
    inside or enters it (once a turn), with **per tile moved** on every tile (*Spike Growth*'s 2d4
    piercing); **not when cast**: only then (*Spirit Guardians*, *Spike Growth*); *Moonbeam*,
    *Cloudkill*, *Wall of Fire*, *Insect Plague*, *Blade Barrier* and others hit again;
  - **moves with the caster** and a radius in feet (*Spirit Guardians*: 15 ft around the cleric,
    3d8 radiant, WIS save for half, foes only, their speed halved);
  - **silence**: no spell with a verbal component is cast inside (*Silence*);
  - **moved and drifting** (since 0.45): *Moonbeam* is moved up to 60 ft with an action on later turns (its row *again*), and burns whom it comes
    over; *Gust of Wind* is turned with a bonus action; *Cloudkill* and *Incendiary Cloud* drift 10 ft away from the caster at the start of
    each of its turns;
  - **nobody sees through it** (since 0.45): *Wall of Fire*, *Wall of Thorns* and *Prismatic Wall* hide who is behind them; blindsight and tremorsense find them;
  - **larger from a higher slot** (since 0.45): *Fog Cloud* 20 ft, *Confusion* 5 ft a level; *Guardian of Faith* is gone when it has dealt 60 damage;
  - **pushed in is entered** (since 0.45): whoever is pushed, pulled, thrown, dragged or teleported into a spell's area enters it as if they had walked, once a turn;
    not where the text says *moves into* (*Spike Growth*, *Guardian of Faith*, *Prismatic Wall*);
  - **longer from a higher slot** (since 0.45): *Hex*, *Hunter's Mark*, the *Dominate* spells, *Bestow Curse*, *Mass Suggestion* and *Magic Circle*;
    *Magic Weapon* gives +2 from slot 3 and +3 from slot 6, *Conjure Minor Elementals* 1d8 more a level, *Animate Dead* and *Create Undead* raise more;
  - **an area that goes with its caster** acts on those it comes over, once a turn (since 0.45): *Spirit Guardians* walked up to a foe;
  - where the text says *ends its turn there*, the area acts at the end of a turn and on whoever enters it, once a turn (since 0.45);
  - **acts at the end of a turn** and **rolls** (since 0.45): *Flaming Sphere* appears on a free tile you aim at, burns
    whoever ends its turn within 5 ft of it, and sheds light. Its row *again* (a bonus action) rolls it up to 30 ft: into a
    creature's space, which makes the save, and there it stops;
  - **wall**: a wall across the aimed tile, its length in feet, stops walking and sight (*Wall of
    Stone*, *Wall of Force*, *Wall of Ice*; cast outside a fight two tiles ahead). With **can be passed** it doesn't stop anybody: *Wall of Fire*,
    *Wall of Thorns*, *Blade Barrier* and *Wind Wall* stand across the aimed place (since 0.45; before, a line from the caster) and act on
    those they appear on. Cast again, also on the tiles of the caster's own earlier wall, the old one goes and the new one stands (since 0.48).
    *Wall of Ice* breaks (since 0.45): attack it like a creature (Attack, then a click on the wall): AC 12, 30 hit points for each ten feet, immune to cold,
    poison and psychic, twice as much from fire. A broken section is open again and leaves frigid air, 5d6 cold (CON for half) once a turn for whoever moves
    through. Weapons and fists break it, and since 0.46 spells too: a spell attack aimed at the wall (*Fire Bolt*) rolls against its AC, and an area's
    damage (*Fireball*) takes hold of every section it touches, whole, for a wall makes no saves. The computer's creatures walk round it, and strike
    their way through it where that is much longer or there is no way round (since 0.46).
  The areas end with the spell's duration or concentration and when the hero leaves the map; they
  aren't saved. `status` prints `areas=` (`spirit-guardians:49:600s`: tiles and seconds left).
- **Concentration**: a concentration spell lasts while the caster keeps it: one at a time (a new one
  ends the old), and damage asks for a CON save (DC 10 or half the damage, at most 30), in a fight and outside one
  (since 0.45), also when temporary hit points take it; a failure, falling to 0 hit points or being incapacitated,
  if only for a moment (stunned, or passed out from a poison), ends what the spell gave everyone. Casting for a minute
  or longer, as a ritual is, takes concentration too: it ends the spell held before. In a fight a spell that holds nobody any more
  is over (since 0.45): when the only target of *Hold Person* made its save, or the last of several is free or dead, its caster
  concentrates no longer. One that also holds an area, a light or a summoned creature goes on.
- **More creatures from a higher slot** (since 0.45 for all whose text says so): *Charm Person*, *Command*, *Enhance Ability*, *Fly*,
  *Freedom of Movement*, *Invisibility*, *Jump*, *Longstrider* and *Spider Climb* take one more for each level of the slot above their own,
  as *Hold Person*, *Bless* and *Bane* did. You aim at one; the others are those nearest to it. Outside a fight the nearest of the party
  (within 30 feet) share such a spell, *Bless* and *Heroism* too.
- **As many as the text says** (since 0.45): *Aid* takes three, *Feather Fall* five, *Beacon of Hope*, *Holy Aura*, *Aura of Life*, *Pass
  without Trace*, *Animal Shapes*, *Compulsion* and *Divine Word* everyone in range. *Mass Heal*'s 700 hit points are one amount for all: who
  lacks the most is healed first, and the healed are no longer blinded, deafened or poisoned. *Hold Person* and *Calm Emotions* work on
  humanoids only.
- **How long a spell lasts** (SRD 5.2.1): in a fight its rounds are counted as its caster's turns begin, whoever has the
  effect: a minute is ten rounds. What lasts one round ends as its text says: *until the start of your next turn* (*Shield*,
  *Ray of Frost*'s slowness, *Sunbeam*'s blindness, *Conjure Fey*'s fear) as the caster's next turn begins, *until the end of
  your next turn* (*Color Spray*, *Guiding Bolt*, *Chill Touch*, *Ray of Sickness*) when that turn is over. The same holds for
  class features (*Stunning Strike* ends as the monk's next turn begins, *Turn Undead*'s minute is ten of the cleric's turns)
  and for what monsters do, where the text may name the target's own next turn instead (a ghoul's claw). What a spell of an
  instant leaves on the ground (*Ice Storm*'s hail: difficult terrain) lies until the end of the caster's next turn. It lasts its time
  also when the one who did it is dead. For creators: **Until** beside a part's rounds
  ([Database › Spells](05-database.md#spells-recipes-and-achievements)). Outside fights a round is six seconds.
- **Outside fights** the **Spells** tab (L) is the spellbook: the known and preparable spells by
  level, the slots, the DC, P prepares or unprepares, ←/→ choose the slot, Enter casts (healing,
  boons, light, Knock; spells that attack wait for a fight). A heal
  with companions around asks whom to heal.
- **Scrolls and books** (items with *Teaches spell*), as the SRD has it: a wizard copies the spell
  into the spellbook (a spell of a level it has slots of); another caster whose class lists the spell
  reads a scroll to cast it once without a slot; nobody else can use them. A book only teaches wizards.

![The spellbook: a wizard's cantrips and spells, the slots, the DC and spell attack, Mage Armor's text](../images/game-spells.webp)

![A Fireball aimed at two wolves: its 20 ft sphere on the grid, the slot, the DEX DC](../images/game-spell-area.webp)

**The 289 spells** of the starter library all act by their parts (the SRD data's attack, save,
damage and healing, plus a table in the import for conditions, boons, light, Knock, shapes,
summons, teleports and the rest below). The 50 the game has no system for are left out ([the list](19-srd-rules.md#what-the-library-still-lacks)); a
project's own spell can still be *Story only* (its text shown, cast by events and scripts: *Cast
spell*, `cast_spell`). The example has every one of them; Wren the herbalist sells scrolls of Cure Wounds, Light, Fire Bolt, Burning Hands, Magic
Missile, Fireball, Misty Step and Sleep. Every spell of the starter library and the example has a
**look** of its own (*Look* in the spell's form): an animated impact where it lands (an area's
the size of the area; after a flying effect, when it gets there), a flying effect (a sprite sheet's frames) for the bolts and rays (Fire Bolt, Ray of Frost, Magic
Missile, Eldritch Blast…) and for some a sound; Fireball keeps its hand-made sprite sheets for its flight and explosion.
Fire Bolt, Ray of Frost, Cure Wounds, Shocking Grasp and Heroism play
[animations](05-database.md#animations) built on their sprite sheets (with particles, a flash of the
target and their sound); slashing weapons play a slash on the creature they hit.
Every spell also has an **icon** (a picture file, `icons/spells/<id>.png`: a badge in its school's
colour, a glyph for what it does, its level as pips) in the Spells tab, the cast lists and the action bar.
**Brother Ansel** is a cleric of the Life domain who heals a hurt hero with Cure Wounds once a day.

Conditions: *Knows spell*. Actions: *Learn spell*, *Cast spell*, *Damage around player*, *Light
around player*. Party members with a casting class cast in fights, on the player's turns for them
or on their own when handed to the AI (*The AI's spells* above); a scroll handed to one teaches it
the spell when its class lists it.

## Equipment and money

Weapons, armor, tools and coins are the **SRD 5.2.1's** (since 0.42; the SRD 5.1's from 0.31): of the 207 items of its
equipment chapter (38 weapons, 12 armors and the shield, 37 tools with every gaming set and instrument, 94 pieces of
adventuring gear with each kind of ammunition, focus and holy symbol, 8 mounts, 10 pieces of tack and drawn vehicles,
7 ships) the starter library has 201, all but the map, the airship, the dragonchess and three-dragon ante sets and the
two plain spell scrolls (the library's scrolls hold one spell each); it also keeps 40 items of the SRD 5.1's list that
5.2.1 no longer has (barding for each armor, the abacus, the hourglass…). See [Asset library › The SRD 5.2.1
data](11-asset-library.md#the-srd-521-data). They come with their costs, weights and rules, and the item form edits them ([Definitions ›
Items](05-database.md#items)).

- **Weapons** are *simple* or *martial*; a hero proficient with the category (*simple-weapons*,
  *martial-weapons*: the class's proficiencies) or with the weapon by name (*longswords*,
  *hand-crossbows*: an elf's, a dwarf's) adds the proficiency bonus to the attack roll, others not.
  Their **properties**:

  | Property | In play |
  |---|---|
  | Finesse | The better of STR and DEX for the attack and damage; Sneak Attack works with it (and with ranged weapons). |
  | Versatile | With the left hand free it rolls its two-handed dice (a longsword 1d10 instead of 1d8). |
  | Light | Two light weapons, one in each hand, make the off-hand attack; only a light melee weapon goes into the left hand. |
  | Heavy | Disadvantage on the attack rolls of an attacker without Strength 13 (a melee weapon) or Dexterity 13 (a ranged one) (SRD 5.2.1). |
  | Two-handed | Nothing can be held in the left hand (a lance too: there are no mounts). |
  | Reach | Reaches 10 ft (two tiles). |
  | Thrown | *Attack* asks: **Strike** or **Throw** (a ranged attack with the same ability, at its thrown range). A click on a foe always strikes. The thrown weapon lands next to the target: the hand is empty (bare hands, or draw another weapon) until the thrower steps onto it again, which picks it up (free in a fight); after the fight the other characters take theirs back, the hero's lies there. |
  | Ammunition | Each shot uses one piece of ammunition of the weapon's kind (arrows, bolts, sling bullets, needles, firearm bullets): +1 Arrows are arrows too. It takes the stack in the **Ammunition** slot when that fits the weapon, else ammunition from the bag (the weapon's own first, plain before magic). |
  | Loading | One attack with it per action, however many attacks the hero has. |
  | Net | Gear, not a weapon (SRD 5.2.1): with a net in hand the Attack action throws it instead of one attack, at a creature within 15 ft: a Dexterity save (DC 8 + DEX modifier + proficiency bonus) or it is restrained (no damage); Huge and larger creatures succeed by themselves. It escapes with a check against DC 10. |

- **Weapon mastery** (SRD 5.2.1): every simple and martial weapon has a **mastery property** (the
  item form's *Mastery*; the musket Slow, the pistol Vex, a longsword Sap…). A character with the
  *Weapon Mastery* class feature (barbarian, fighter, paladin, ranger and rogue) uses the properties
  of as many kinds of weapons as its class table says (a fighter three, four from level 4, five from
  10, six from 16); a kind is the weapon's SRD item, so a +1 longsword is a longsword. The hero
  chooses them on the character sheet (**K**, then **M** or the *Weapon mastery (M)* button): the
  list shows every kind the hero may take (a barbarian's only melee weapons, the others' those they
  are proficient with); places not chosen follow the weapons in hand, so a new hero's masteries work
  from the first fight. After a long rest a barbarian or a fighter can give up one chosen kind, a
  paladin, ranger or rogue all of them. Party members with such a class choose the same way on their own sheet, and change
  as many after a long rest (since 0.45); monsters use none. A fighter's **Tactical Master** (level 9) chooses Push, Sap or
  Slow in the same list: every attack with a weapon it masters uses that property instead (a party member's,
  since 0.44, in its Class window on its turn: the row *Tactical Master* picks the next property, or the
  weapon's own again). The fight
  log says each time a property acts:

  | Property | In a fight |
  |---|---|
  | Cleave | A melee hit lets it attack a second foe within 5 ft of the first and in its reach, the damage without the ability modifier; once a turn. |
  | Graze | A miss still deals the attack's ability modifier as damage of the weapon's type. |
  | Nick | The left hand's attack of two light weapons comes with the Attack action, not the bonus action (once a turn). |
  | Push | A hit drives a Large or smaller foe up to 10 ft straight away. |
  | Sap | A hit gives the foe disadvantage on its next attack roll before the attacker's next turn. |
  | Slow | A hit that deals damage takes 10 ft off the foe's speed until the attacker's next turn. |
  | Topple | A hit makes the foe save with Constitution (DC 8 + the ability modifier + proficiency bonus) or fall prone. |
  | Vex | A hit that deals damage gives the attacker advantage on its next attack roll on that foe before the end of its next turn. |

  **Half the ammunition shot is found again** after a fight (the SRD's minute of searching): it goes
  back into the bag ("Recovered 4 Arrows"). Monsters' attacks with a versatile weapon use its
  two-handed damage when the character visibly holds it with nothing in the left hand.

- **Armor** is *light*, *medium* or *heavy* body armor, a *shield*, or *clothing* (helmets, outfits,
  backpacks, lights: no armor class). The **armor class** is the body armor's (leather 11, chain
  mail 16, plate 18) plus DEX: all of it with light armor, up to +2 with medium, none with heavy;
  without body armor 10 + DEX (or the class's unarmored defense); a shield adds +2. Heavy armor
  with a **Strength** below its minimum makes the hero **10 ft slower** (dwarves aren't); armor
  with *Stealth disadvantage* makes Stealth checks and sneaking harder. Armor without its
  proficiency (*light-armor*, *medium-armor*, *heavy-armor*, *shields*) gives **disadvantage** on
  STR and DEX checks, saves and attacks, and no spells can be cast in it.
- **Tools**: picking a lock needs **thieves' tools** in the bag ([Lockpicking](#lockpicking)); a
  caster's material components need a component pouch or a focus ([Spellcasting](#spellcasting)).
  Other tools, instruments and gaming sets are items for proficiencies and the story.
- **Packs** (Burglar's, Explorer's, Priest's…) unpack when used: their contents go into the bag.
  The classes start with the SRD's starting equipment.
- **Money** is the SRD's five coins: **copper** (cp), **silver** (sp = 10 cp), **electrum** (ep = 5
  sp), **gold** (gp = 10 sp) and **platinum** (pp = 10 gp), items with a *Coin worth*. The hero
  keeps no coins in the bag: money is a **purse**, a value in copper pieces shown on the character
  sheet (*Money* on the Character and the Sheet tab: `12 gp 3 sp`). Coins that reach the hero (a
  monster's dropped coins picked up, a chest's, a quest's *Give item: coin*) go into it at once;
  coins in the bag of an older save do so when it loads. A shop whose currency is a coin is paid
  from the purse and pays into it: prices read `15 gp`, `1 gp 5 sp`, `4 cp`. Monsters, chests and
  companions still hold coins as items. A shop line's price counts in its currency (a price of 3 with gold as
  the currency: 3 gp); without one an item costs its *Cost* in coins, else its *Value* in the
  currency. Shops of projects of 0.30 and older, whose currency item has no coin worth, count that
  one item as before. Each list of the trade window has **filter tabs** (*All*, *Weapons* with
  ammunition, *Armor* with shields, *Tools*, *Gear* (adventuring gear, food, a project's own
  things), *Magic*), worked out from what the items are (the SRD categories the editor's item
  lists filter by); a list whose items all fall under one tab has none. **Whose bag** (since 0.44): the shop trades
  from the bag of the one who opened it, the member walked alone or leading included (the right-hand list says whose:
  *Your items*, *Fenwick's items*), and the party's purse pays and is paid; a click on that title passes the trading to
  the next of the party standing within 6 tiles of the merchant (the hero among them). What a member buys must fit in
  its bag. Condition: *Has money*; actions: *Give money*, *Take money*; scripts:
  `money()`, `give_money`, `take_money`, `format_money`; developer console: `money CP`, `pay CP`.

![Tilda's shop: prices in gold, silver and copper, a mortar and pestle selected, the purse at the bottom right](../images/game-shop-coins.webp)

In the example the **coin is the gold piece** (its id stays `coin`, so quests and saves keep their
gold), and the copper, silver, electrum and platinum pieces are new; everyday goods cost silver
and copper (bread 6 sp, an apple 3 sp), weapons and armor the SRD's prices (an iron sword, a
longsword, 15 gp). **Tilda** sells thieves' tools, daggers, quarterstaffs (carried like a spear) and a component pouch; Greta rents a
room for 5 sp and the stone house costs 100 gp, paid from any coins.

## Magic items

The SRD 5.2.1's **magic items** (since 0.42; the SRD 5.1's from 0.31) are items with a *Magic item* section ([Definitions ›
Items](05-database.md#items)). The starter library has all of them
([Asset library › The SRD 5.2.1 data](11-asset-library.md#the-srd-521-data)); about half work by the
rules, the others (a flying carpet, the Deck of Many Things) are **story items** whose effect is
up to triggers and scripts.

- **Worn items** go into seven slots of their own in the character window, a row under the figure:
  **Neck** (amulets, brooches), **Cloak**, **Belt**, **Feet** (boots), **Hands** (gloves,
  gauntlets, bracers) and two **Rings**. They aren't drawn on the character. Magic helmets,
  headbands and goggles go on the head, magic weapons and armor where any weapon and armor go, and
  party members have the same slots in their window.
- **Attunement**: an item that requires it works only while its wearer is attuned to it. Select it
  in the character window and press **T** (*Take all*'s key): attuning
  takes an hour (the SRD's short rest with the item; conditions and spells run on by it), only outside fights, at most **three** items
  at a time, and only for those the item names (*by a wizard*, *by a spellcaster*, *by a dwarf*). T again ends
  it at once. A party member attunes the same way: T on its gear in its own window. Attuned items have a gold dot; the Sheet tab lists the magic items at work.
- **What they do**, while worn or held (and attuned when they need it):
  - a **+1 to +3** on attack and damage rolls (weapons, the ammunition a shot takes: put magic
    arrows into the *Ammunition* slot to shoot them) or on armor class
    (armor, shields);
  - bonuses to AC, saving throws, spell attacks or the spell save DC (a Ring of Protection: +1 AC
    and saves);
  - an ability score of at least a value (Belt of Giant Strength STR 21, Amulet of Health CON 19);
  - resistances, darkvision, advantage on a skill (Boots of Elvenkind: Stealth), an armor class
    without armor (Bracers of Defense), extra damage on hits (Flame Tongue 2d6 fire), and whatever
    else class features can do;
  - a bonus to one skill's checks (*Check bonus*, since 0.42: Gloves of Thievery +5 to Sleight of
    Hand), named in the roll's line: `Sleight of Hand (+5 Gloves of Thievery): 20 vs DC 13 - success`;
  - Advantage on Initiative for the wearer and the allies within its feet (*Warning*, since 0.42:
    Weapon of Warning, 30 ft), said in the fight log (`Warned, advantage on Initiative: Alex`);
  - a ranged weapon without ammunition makes its own shots (Energy Bow: force arrows, no arrows
    needed).
- **A spell the wearer doesn't know** (an item spell's *list*, since 0.42): the Hat of Many Spells
  offers every wizard spell the hero doesn't know in the Cast window, once a dawn; an Arcana check
  against 10 + the spell's level comes first (`Hat of Many Spells: Arcana 22/13 success`), a slot of
  the spell's level is spent either way, and a failure picks one of the item's mishaps by its weight
  (a spell, a condition on the wearer, an item that falls out of the hat, or a line of text).
- **Using** a potion drinks it: its effect works like a spell's parts on the hero, or on whom the
  "heal whom?" choice picks (Potion of Healing 2d4 + 2, Greater 4d4 + 4; Giant Strength, Heroism,
  Speed, Invisibility and the potions of resistance last their time). In a fight it is a **Bonus
  Action** (SRD 5.2.1, *Using a Potion*; since 0.42: potions, elixirs, philters and antitoxin, by
  their SRD id; the AI's characters drink theirs as one too); other items take the action.
- **Worn items that are used** (since 0.46): a *Ring of Invisibility* and a *Cloak of Invisibility* are rows of the Cast window (*Magic*) while they are worn, and
  *Use* in the inventory works them too: an action makes the wearer invisible, the cloak for a charge and an hour, the ring until it comes
  off. Neither needs concentration or ends with an attack or a spell. The same row ends it: a bonus action for the ring, nothing for the
  cloak's hood. Taking the item off ends it as well.
- ***Dust of Disappearance*** (since 0.46) makes its user and every creature within 10 feet, friend or foe, invisible for 2d4 minutes; each is seen again
  once it attacks, deals damage or casts a spell. (The objects near stay visible.)
- **Charges**: a wand or staff has charges (*5/7 charges* in its details) that it spends on the
  spells it casts. **Outside fights** *Use* casts its first spell that works there (Cure Wounds
  from a Staff of Healing); **in a fight** the **Cast** window lists the items' spells next to the
  hero's own, one row per slot level the charges allow (a Wand of Magic Missiles: slot 1 for one
  charge, slot 2 for two…). Casting from an item is the action and needs no spell slot; a wand
  with its own DC (Wand of Fireballs: 15) uses it. Charges come back **at dawn** (when the clock
  passes 6:00, and after a long rest) by the item's dice (1d6 + 1); spending a wand's last charge
  may make it crumble (a d20 roll of 1). An item keeps its charges in the bag, in chests and on
  the ground.
- A staff is also a weapon: drag it into the right hand to fight with it (*Use* casts).

Condition: *Is attuned*; scripts: `attuned`, `attune`, `end_attunement`, `item_charges`,
`set_item_charges`; developer console: `charges ITEM N`.

In the example the red **Potion of Healing** (2d4 + 2) and the **Potion of Hill Giant Strength**
(STR 21 for an hour) are the SRD's, the locked chest on
the farm holds a **Ring of Protection** and **Gloves of Thievery** (Mira asks for a Sleight of Hand
trick once the lost cat is home), the hidden hoard in the mine a **+1 Longsword**, a **Wand of Magic
Missiles**, a **Weapon of Warning** and an **Energy Bow**, and the spiders' hoard in the mine's depths
a **Hat of Many Spells**.

## The action bar

One bar at the bottom of the screen for everything the hero does (since 0.32; it replaced the quick
bar). **In a fight** it is the turn's bar ([Health and combat](#health-and-combat)). **Outside fights**
it shows the project's entries (the *Title & menus* page's *Action bar*; built in:
Use, Cast, Class, Search, Rest, Sneak, Party):

- **Use**: the usable items in the bag (consumables, items with *Use* triggers, scrolls, items that
  cast spells); **Cast**: the spells castable now (the lowest slot is spent; a combat spell starts a
  fight with an enemy in sight, greyed *No enemy in sight* without one); **Class**: the hero's class actions that work outside fights (Second Wind, Lay on
  Hands with *Heal whom?* when companions are hurt, Preserve Life, script actions, the spells of a feat or a race; the others greyed:
  *Only in a fight*; a use of the resource, no action).
- **Search**: the hero rolls Perception (dim light, darkness and a helping companion count) and a
  minute passes; the *Searched* triggers of the zones they stand in and of the props and characters
  within 2 tiles run, and *Search found* compares the roll with their DC ([Events](07-events.md)):
  hidden doors, stashes, clues. "You find nothing." otherwise. `status` prints `search=` (the last
  total). In the example a night search can still find the lost coins by the forest plaza, and the
  mine's lower chamber hides a stash (DC 15).
- **Rest**: *Short rest* (the hit dice window) or **Make camp**: a long rest anywhere, the night's
  sleep of 8 hours, with the **camp item** in the bag of anyone in the party (since 0.44; the *Rules* page's *Camp item*, the
  SRD's `bedroll` by default, by item id or SRD id; empty = nothing needed), no enemies near and no
  fight. The long rest's rules apply (one in 24 hours, food and water), and the map's *Woke up*
  triggers fire as after a bed.
- **Sneak** (on / off) and **Party** (the companions' orders; only with companions) act at once;
  Cast and Class show only when the hero has something there.
- **Custom entries** run a script function (a plugin's "Pray", a camp of the game's own).

A list pauses the world like the inventory; greyed rows say why. **F** focuses
the bar: Left / Right choose, Confirm opens, Cancel leaves. The quick bar of 0.31 and older is gone
(old saves load without it): items are used from the bar's *Use* or the inventory, spells from
*Cast* or the Spells tab.

## Inventory and containers

![The character window](../images/game-character.webp)

- The **inventory** has as many slots as *Inventory slots* on the *Hero & party* page says; each item has
  a stack size. The character window (C or I) shows it next to the character sheet: the player's
  figure in the current gear with the equipment slots around it where things are worn (head, body
  armor, right hand and tool on the left, as the figure faces you; backpack, clothing and left hand
  on the right; a two-handed weapon shows faded in the left hand too), and live stats below, the
  SRD's (since 0.42): **Health**, **Attack** (the weapon's attack bonus and damage, `+5, 1d8+3`;
  bare hands an unarmed strike), **Armor class**, **Speed** in feet (metres in every language but
  English), **Reach** of the weapon (5 ft, 10 ft with *Reach*) or its **Range** (`80/320 ft`) and
  the money. A
  selected or hovered slot's item is described in the line at the bottom.
- **Two weapons**: a light melee weapon (a dagger, a shortsword, a handaxe, a scimitar…) also goes
  into the *Left hand* slot: drag it there, or select it and hold Shift with Enter / E, U, a
  double-click or a right-click (*Hold in the left hand*). Any other weapon
  is refused with the reason (*The left hand takes only a light melee weapon*, *The Greataxe needs
  both hands*); a two-handed weapon puts away what the left hand holds and the other way round, and
  a shield and a second weapon take each other's place (they share the slot). The left hand's
  weapon gives no armor class (unarmored defense still works with it), a magic one's +N counts for
  its own attacks. The figure holds one in each
  hand; out of fights both hang at the hips, the second at the right one. Companions take a second
  weapon the same way in their window (drag it onto *Left hand*, or Shift with Enter), characters
  by their definition's *Equipment* (*Left hand*: the character workshop offers light weapons
  there), so an enemy can fight with two daggers. In the example the Outfitter, the character
  creator's starter store, sells daggers and shortswords.
- **Backpacks** go into the *Backpack* slot and show on the character's back; while worn the
  inventory has the backpack's extra slots (*Extra inventory slots* on the item). Taking one off, or
  changing it for a smaller one, moves what lies in the slots that go away into free slots; when
  they don't fit it stays on (*Make room first*). In the example Tilda sells a **Small Backpack**
  (+6) and a **Traveller's Pack** (+12), and the bandit chief carries a **Magic Backpack** (+24);
  all three are in the starter library.
- **Dropping**: G drops the selected stack (Shift+G one item), or drag it out of the window. Dropped
  items land on the tile in front (on a free one beside, when that is taken) and stay where they are, also across map
  changes and in save games. What lies on the ground
  (dropped, a defeated foe's loot, placed on the map) is drawn from the item's 3D model, lying as
  such a thing lies (a sword flat, a potion standing; [Database › Items](05-database.md#items));
  the frame under the pointer shows on it, a click or E picks it up.
- **Containers** (chests, barrels: *Lootable container* props) open a window next to the inventory:
  take what you want, or store things. Their contents are saved.
- **Stores** (since 0.48) are bags that belong to the party and lie on no map: a script opens one wherever the party
  stands (`open_store(name, title, slots)`, 1 to 64 slots, see [Scripting](08-scripting.md)), in the same window beside the
  inventory. What lies in one is saved with the game and is the same on every map; a full one takes nothing more. The
  library's *Secret Chest* (12 slots) and *Demiplane* (64) are made with them ([SRD rules](19-srd-rules.md)).

## Death in the party

Since 0.44 a party member dies by the rules, as the hero does: three failed death saves (damage while
down counts as a failure), massive damage, a deadly fall, *Power Word Kill*. A member who is down but
not dead is stable or gets up as before ([Health and combat](#health-and-combat)). The dead hero is game
over, as ever.

- **Dead** it is no party member any more: it doesn't count for the party's size, shares no experience,
  can't lead (the hero leads again) and is not sent home by a map change. Who it was is kept in the save
  (its class, level, experience and choices, its spells), for the magic that brings it back.
- **Its body** lies where it died as a [corpse](#corpses-and-loot) holding its bag, its gear and the body
  itself. Its things are looted as any corpse's. The body is a slot of its own in the loot window
  (*Take all* leaves it): taken, it goes into the hero's bag as **NAME's body** (with an icon of a shrouded body; NAME as players read it), an item that weighs
  what the character weighs (its definition's *Body weight*, else by its size: Tiny 8 lb, Small 60, Medium
  150, Large 500, Huge 4,000, Gargantuan 20,000) and what the body still holds. It counts in the load of
  whoever carries it, goes from member to member in their windows, is never sold, and doesn't decay.
  Dropped from the bag it lies there again as the body, on any map, with what it held.
- **A body that lies decays** as any corpse: when the hero leaves its map, or after *Corpses lie for*
  of game time (counted only while it lies). What it still held then lies on the ground; the member stays
  dead, its body lost.
- **A body that keeps** (since 0.48): *Gentle Repose* on a carried body or one lying on this map lets it keep for ten days. It
  doesn't decay in that time, also on a map the hero has left, and the ten days don't count for the time limits of the spells that bring back the dead.
- **Brought back** by a spell on its body ([Spellcasting](#spellcasting), *Life and death*), or without one by *True
  Resurrection* or a script's `revive(name)` (a temple's service): with its level, experience and choices;
  what the body still held is its own again (what it wore, worn), what was taken stays with whoever has it.
  It joins the party again if there is room; in a full party it stays where it stands on its own map, or
  heads home from elsewhere, and can be asked to join as before.
- **Scripts:** `is_dead(name)`, `dead_members()`, `revive(name[, hp])`, `has_body(name)` and `keep_body(name, days)`
  ([Scripting](08-scripting.md)); `status` prints `dead=` ([Testing](17-testing.md)).
- **Temples** (example content, not engine rules): in the example, **Brother Ansel** in Emberbrook's chapel
  and **Sister Nerys** in Brindle Cove's *Temple of the Tide Mother* (its door on the harbour map, the interior
  the map `tide_temple`) raise a fallen member for **600 gp**. Their talk offers it only while someone is dead
  (*A companion of mine has fallen.*): the priest names the fee, asks whom when several are dead, takes the
  coins and calls the member back at full health; the party must **bring the body**, carried by someone of the
  party or laid down on the priest's map. Without it the priest says he can do nothing and that only the
  mightiest magic could, and with too little money he asks to be paid first. A creator scripts such a
  service on any priest with the same few functions; both example priests share one script, `raise_fallen(priest)`
  in `scripts/faith.rhai`, of which this is the short form (money is counted in copper):

```rust
fn raise_service(priest) {
    let fallen = dead_members();
    if fallen.len() == 0 { return; }
    let name = fallen[0];
    if !has_body(name) {
        say(priest, "Bring me the body, and I can help.");
    } else if take_money(60000) {          // 600 gp, in copper
        play_sound("magic_heal");
        revive(name, 0);                   // 0 = all hit points
        say(priest, "It is done.");
    } else {
        say(priest, "The offering is 600 gold pieces.");
    }
}
```

## Corpses and loot

A defeated character stays where it fell and holds its loot; nothing is scattered on the ground
at once (since 0.38).

- **The corpse** holds what the character drops: its loot table rolled once, and everything it
  wore and carried. It lies on (in its *die* clip's last frame, or as its standing pose on its side)
  and works as a container: the pointer frames it, E or a right-click opens its loot window (*Take
  all* or item by item, as a chest's), and what it still wears shows on it until taken. An emptied
  corpse isn't framed any more; one of a creature that had nothing (no loot table, nothing carried)
  is only its body.
- **It goes** when the player leaves its map, or after a while of game time: *Corpses lie for* on
  the *World* page of the game's settings (90 minutes by default; 0 = no corpses, the loot falls to
  the ground at once as before 0.38). What it still holds then lies on the ground where it lay.
- **Loot left on the ground goes too**, a day of game time later (*Loot on the ground lasts*, 24
  hours; 0 = it stays), except **quest items** (*Quest item* on the item's form), which stay until
  taken. Items the player dropped or a creator placed on a map are never touched. A knocked-out
  foe is no corpse: its loot falls to the ground beside it, left behind as a corpse's is.
- **Not corpses:** a knocked-out creature, a downed companion, a summoned creature (it vanishes). A
  party member who died is one, and holds its body too ([Death in the party](#death-in-the-party)).
- **Saved** with the map: corpses, what they hold and the time they have left. A player who comes
  back after the time finds the loot on the ground, a day later only the quest items.
- **Events and scripts:** a character's *Looted* trigger (its definition's or the placed one's)
  runs when the hero closes its corpse's window having taken something
  ([Events](07-events.md#the-events)); `corpses()` and `loot_left(uid)` tell scripts which
  corpses lie on the map and what each still holds ([Scripting](08-scripting.md#maps-and-entities)).
- **In the example** the forest's and the mine's giant rats may hold
  a piece of cheese or a coin or two, the wolf spider in the mine's depths the coins, rope and
  silver ore of those it caught, the cave troll its hoard. The **wolf pelt** the Wilds' wolves drop
  is a quest item (the elven herbalist's *two pelts*): left on the ground, it stays there. These
  creature definitions come with the starter library.

![Things lying on the market square: a sword, a potion, a helmet, bread, a lantern, a book, a bedroll, cheese](../images/game-items.webp)

## Villagers who produce

What villagers do can yield goods for sale. The **Shop stock** action adds items to a merchant's
stock (or sets how many it has; 0 removes the item), and the scripts `add_stock`, `set_stock`,
`stock_of` and `day()` do the same with a count of in-game days. The example's fisher and baker
definitions have an *Interact* trigger that runs a small library script before their shop opens:
for every day since the last restock it adds what they made (Finn's trout from the pond, Bram's
apple pies from the oven), up to a limit. So Finn's catch is at his stall the next morning, even if
the player was elsewhere at dawn, and while he fishes he tells you so. The script
(`restock_from_activity` in the [scripting chapter](08-scripting.md#a-stall-that-sells-what-was-made))
comes along when you add the fisher or the baker from the asset library.

## Crafting, cooking and blacksmithing

![The crafting window at an alchemy table](../images/game-crafting.webp)

**Recipes** (*Items › Recipes*) turn ingredients into an item:

| Setting | Meaning |
|---|---|
| **Makes** | The result and how many |
| **Ingredients** | Items used up (they can be equipped items, so a recipe can upgrade the sword in hand) |
| **Station** | A name such as `alchemy`, `anvil` or `oven`; a station shows only its recipes |
| **Tool or skill** | The proficiency the recipe is about: a tool (Smith's Tools, Alchemist's Supplies) or an SRD skill; *proficiency needed* lets only proficient heroes make it |
| **Tools** | Tool kinds needed but not used up (an item with that *Tool kind* equipped, held or carried) |
| **Station state** | The station prop must be in a state, e.g. a campfire *lit* |
| **Better results** | Making it rolls a check (Intelligence with the tool, or the skill's ability); the best result whose DC the roll meets is made instead (a *Fine Iron Sword* at DC 12). A failed roll still makes the plain item |

The **Open crafting** action (station, window title), typically on a workbench prop's *Interact*
trigger, or `open_crafting(station)` opens the crafting window with that station's recipes. It lists
each recipe with its ingredients and what the player has of each (red where short) and a *Make*
button; two recipes that make the same thing also say from what ("Iron Sword from Iron Ingot"). Since 0.44 the one who opened it crafts (a member walked alone or leading the party's walk: its name heads the
window): the ingredients and tools come from its bag and what it wears, its proficiency and check count, and what it
makes goes into its bag.

The example has an alchemy table (potions, the herbal remedy; needs a mortar), a smelter (ingots;
needs tongs), an anvil (swords, helmets, chainmail, arrows, the woodcutter's axe; needs a hammer and
tongs), a sawhorse by the mill (planks from logs, a wooden shield, a fishing rod), a kitchen
hearth and a bread oven that cook while lit, and a campfire by the forest path.

**Cooking fires burn wood.** The library's campfire, kitchen hearth, bread oven and fireplace are lit
by using a **Log** on them (one log is used; on a fire that already burns, nothing is used). A
campfire burns for four in-game hours and then goes out; while it is cold, E on it says what it
needs instead of opening the cooking window. The hearth, oven and fireplace start lit and stay lit:
their owners tend them. The forge and the smelter keep burning coal. In the example a cold campfire
with three logs beside it waits by the forest path.

![The tavern in the evening: the kitchen hearth lit against its back wall, the stairs up beside it](../images/game-hearth.webp)

The kitchen hearth and the fireplace are 3D models (since 0.36.1): lit, the fire burns and its light
falls into the room; out, the same hearth or fireplace shows cold ash (a second model, its *out*
state's).

## Gathering and mining

A prop can be **gathered** (a prop's *Gathering*): with a tool kind (e.g. `pickaxe`, or bare
hands) the player presses E or swings at it. After its number of hits (a progress bar shows it, chips
fly) its loot table rolls and it switches to its *used up* state. The hero turns to the prop and each hit
plays a stroke with the tool in hand: a pick's kind (`pickaxe`, `pick`, a kind named for mining) the
figure's `mine` clip, an axe's kind (`axe`, `hatchet`, a kind named for chopping or felling) its `chop` clip;
a model without that clip, another kind or bare hands play nothing of their own (a swing at it shows the
weapon's swing). **Regrows** turns the state back after some in-game hours, also while the
player is elsewhere, so a mined-out vein refills and a picked bush grows back.

The example's old mine has copper, iron, silver, gem and coal veins that refill after three days, a
crate with a pickaxe.

### Woodcutting

Trees are gathered the same way, with an axe: the starter library's **Woodcutter's Axe** (tool kind
`axe`; the *Battle Axe* is a weapon and doesn't chop) fells the **Big Oak** and **Big Pine** in five
strokes (2 to 4 **Logs**, sometimes an apple from the oak) and the smaller **Young Oak** and **Young
Pine** in three (1 or 2 logs). A felled tree leaves a stump you can walk over, which grows back into
a tree after four days (three for the young ones). The other trees of the starter library are felled the
same way: each shape variant of an oak or pine (slim, broad, tall, lopsided, crooked, dense, small) like the tree it comes from, and the
birches, willows, spruces, the autumn oak and the dead trees like the oak or pine they resemble (a dead tree gives one to three logs). At a **Sawhorse** (a crafting station) two logs make three **Planks**, and planks make a
wooden shield, a fishing rod and, at the anvil with an iron ingot, a new woodcutter's axe. All of it
is library content: give your own tree props a *Gathering* section with the tool kind `axe` and a
*stump* state to make them choppable.

In the example, a woodcutter's axe lies in the mill, Brom the blacksmith stocks two, young trees
grow by the mill and along the forest path, and the sawhorse stands next to the mill's door. Trees
drawn as map tiles can't be felled: only tree props can.

## Farming

A prop marked **Farm plot** (a prop's form) takes seeds: items with a **Seed** section (growth
stages with a texture and in-game hours each, the last one ripe, and the harvest). E on an empty plot
plants the first seed the player carries (or use a seed while facing a plot); E on a growing crop
says how long it still needs; E on a ripe one harvests it. Crops grow while the player is away too,
half again as fast while it rains on their map.

## Fishing

A **Fishing spot** zone covers the water where the fish are. In the Inspector: the item needed
(e.g. a fishing rod) and the **catch** table (chances are weights; every fish landed gives one
entry). Fish shadows glide through the zone now and then, also in the editor, so players see where to
fish.

Facing the spot from the shore (up to three tiles away), the player presses E to cast; the rod moves
into the tool slot by itself. Wait until the bobber dips, strike in time, then hold E to reel in,
letting go before the tension turns red, or the line snaps.

## Objects

Props with object statistics (a prop's *Object*, since 0.32: the starter library's doors,
chests and crates) are the SRD's objects:

- **Breaking**: Attack (X) outside fights swings at the one in front: the hero's melee attack roll
  against its armor class (both rolls in the journal's *Rolls* page), then the damage; a hit below
  its damage threshold does nothing, and poison and psychic never hurt objects. At 0 hit points it
  breaks ("The door breaks."): its lock is gone (a container stays lootable), it disappears or
  takes its broken state (a door stands open, a crate lies in pieces), and its *Defeated* triggers
  fire. Damaged ones keep their hit points in save games.
- **In a fight** (since 0.46) *Attack*, chosen in the bar, then the object: an attack roll against its armor class with the weapon in hand, or thrown with *Attack › Throw*. A
  click without *Attack* chosen only walks. The computer's fighters leave objects alone, all but a
  [door in a monster's way](#doors-in-a-monsters-way).
- **Burning**: those of cloth and wood can be [set on fire](#burning).
- **Forcing**: E on a locked one whose key the hero hasn't got and that they can't pick (no
  thieves' tools, or no pick DC) tries to force it with Strength (Athletics) against its *Force DC*:
  "You force it open." opens it as the key would, "It won't budge." waits ten minutes of game time.
- In the example the stone house's door (wood, 18 hit points, threshold 5, force DC 15) can be
  broken or forced; breaking in sets the flag `broke_into_stone_house`.

`status` prints `objects=` (`name:hp/max@x,y` for damaged or broken props).

## Chasms and ravines

Since 0.43 a ground material with a **Chasm depth** ([Database › Materials](05-database.md)) is a
hole in the ground, and it plays by these rules (SRD 5.2.1 where it has one; the starter library's chasm materials and how to lay out a chasm with a bridge are in [Maps › Chasms and ravines](03-maps.md#chasms-and-ravines)):

- **Nobody walks in.** A click or a route never leads over the edge; a chasm is seen and shot
  across. A bridge (a prop walked on: its deck carries walkers over the chasm's tiles under it, with
  no collision paint) is crossed as ground, and nobody falls from it; a tile the collision layer
  paints *Walkable* is ground too, one painted *Solid* is still the chasm's (nobody walks in, a push
  over it drops). A tile is the chasm's when at least half of it is (as the fight's grid shows it): one
  placed or standing on a rim tile the chasm's edge only reaches into stands on the rim, drawn at
  the rim's height. Props and items lying on a chasm's tile stay where they were placed, at the
  ground's height.
- **Bystanders are spared.** A character that is no combatant (*Combatant* off: a bystander
  nothing harms), or a villager who keeps out of fights (since 0.46), is never pushed, shoved or swept toward a chasm, never falls in, and no fall or
  lava hurts it.
- **Pushed in.** A creature moved toward a chasm against its will (a shove, the *Push* mastery, a
  spell that pushes such as *Thunderwave*, a wave, a cage's push) stops on the last square before
  the edge and makes a **Dexterity saving throw to catch the edge**: against the effect's DC (the
  caster's spell save DC; a shove: the shover's DC, 8 + Strength + proficiency), else the
  material's *Save DC to catch the edge* (the *Push* mastery, *Forcecage*). A success leaves it
  **Prone** on that square ("catches the edge"); a failure and it falls. One that can't act (stunned,
  paralysed, unconscious) gets no save; one that flies is not pulled in at all. *Compulsion* never
  marches anyone over an edge (an obviously deadly hazard).
- **A deep chasm** (*A fall kills*) is the end: the creature is gone, with no corpse and nothing to
  loot. It still counts as defeated (quests, *Defeat* triggers, experience); a fight ends as usual
  when the last foe is lost. The hero who falls in dies (the game's death: the *defeated* menu). A
  companion falls as one knocked out.
- **A shallow one** deals **falling damage** by its depth: 1d6 bludgeoning for every 10 feet (a tile,
  32 px of depth, is 5 ft), at most 20d6; under 10 ft none. One who took damage lands **Prone**.
  A *Lava* floor adds **10d10 fire** on landing and at the start of each of the creature's turns
  (outside fights every six seconds) while it lies there: SRD 5.2.1 has no rule for lava, so the
  engine takes the deadly figure of the classic rules for wading in lava. A *Water* floor softens
  the fall as the SRD's *Falling* says: a Strength (Athletics) or Dexterity (Acrobatics) check,
  DC 15 (the better of the two), halves the damage. *Feather Fall* (falling slowly) takes no damage.
- **At the bottom** the creature is drawn sunk at the foot of the wall, below the spot it fell from,
  with its health bar, its conditions, its damage numbers and its ring in a fight down there too; the
  view looks halfway down at the hero lying there, so the chasm's opening stays in sight.
  It can't walk, and nobody on the rim fights it hand to hand (no melee attacks either way, no
  opportunity attacks; a flier can); bows, thrown weapons and spells reach it as usual. Two who
  fall at the same spot lie side by side. A corpse there (a fall or the lava killed it) lies
  down there too, out of reach.
- **Climbing out** takes the creature's whole movement in a fight (*Climb out (DC 10)* offered at
  the start of the hero's turn, or *Move* on the hero), and outside a fight a few seconds (offered
  as soon as the hero lands, again after a slip and after loading a game saved down there; after
  *Stay* or Esc it waits until the hero clicks anywhere or presses E). It is a Strength (Athletics) check, **DC 10** up to 20 ft deep,
  **DC 15** deeper; a climbing speed (a Thief's *Second-Story Work* too, since 0.45; or *Spider Climb*) or flying needs no roll. A success stands it
  on the rim square it fell from (or the nearest free one); a failure leaves it down there, unhurt
  ("slips back"), to try again next turn. Monsters and AI companions try on each of their turns,
  and outside a fight every six seconds.
- **A comrade's rope** (0.44): while someone of the party stands above within 30 ft (9 m, six tiles), able to act, with a **rope** in
  its own bag,
  the hero or a party member climbing out rolls the check **with advantage** (the menu says *Climb out (DC 10, with
  advantage)*, the log "Lin's rope: advantage"). A rope is any item whose SRD index (the definition's *SRD* field) is
  `rope`, `rope-hempen-50-feet`, `rope-silk-50-feet` or `rope-of-climbing`. The climber's own rope doesn't help (nobody
  above fastens it), so a lone hero gets nothing from it, nor do monsters. In the example, Tilda's shop in the village
  sells hempen rope.
- **Jumping across** is the hero's choice: a click (left or right) on the far side of a narrow chasm,
  when there is no way round or the way round is at least twice as long and five tiles longer, opens
  a small menu beside the hero, clear of the landing spot and of the HUD (the minimap, the hero's
  panel; the climb's menu too): **Jump across (10 ft)** or **Stay** (arrows and Enter, or a click,
  like the lock menu). A jump clears the hero's Strength score in feet after two tiles walked straight
  at the edge (the hero walks the run-up first), half from standing, three times as far under *Jump*;
  a chasm wider than that is "Too far to jump." and is not offered. In a fight the same menu opens
  when the move of a fighter the player plays would leap a chasm (*Move* then a green square past it): the run-up and the jump
  cost their movement, as over any gap. Walking never jumps on its own. Monsters jump
  across in fights where they would jump any gap: a melee walker whose route leads over a chasm
  narrow enough for its Strength goes to where its run-up begins and leaps it, on a later turn when this one's movement is too short;
  nobody else jumps.
- **Fliers** cross a chasm and are never pushed in. In a fight a flier may end its move over one
  (hovering, as over water) and lands on the nearest walkable tile when the fight ends. The hero
  flying (*Fly*) walks over chasms outside fights too; other fliers go round outside fights. One who
  stops flying over a chasm (the spell ends) falls, without a save.
- Scripts: `in_chasm(who)`, `is_chasm(x, y)`, `climb_out(who)`; the event *Fell into a chasm* and
  the action *Climb out* ([Events](07-events.md)). A creature at the bottom stays there in a saved
  game.

## Traps

Trap zones (the Zones tool's *Trap*) and trapped props (a prop's *Trap*) are the SRD's traps
(since 0.32; the SRD 5.2.1's since 0.42):

- **Noticing**: within 2 tiles the hero notices a trap when their passive Perception (10 + the
  bonus), or passive Investigation for one found by studying it (a pit's lid), reaches its DC:
  "You spot a trap.", a red outline on the zone or a red mark over the prop. Both count as sight:
  dim light gives −5, darkness hides the trap. A **Search** on the action bar rolls Perception, and
  Investigation when such a trap is near, against the traps within 2 tiles.
- **Disarming**: E standing in or beside a found trap zone, or on a found trapped prop, rolls DEX
  with Thieves' Tools against its disarm DC (the proficiency adds the bonus; without the tools:
  "You need thieves' tools to disarm it."). A success disarms it for good; a failure by 5 or more
  springs it; a smaller one waits ten minutes of game time. A disarm DC of 1 needs no check and no
  tools: once found, the trap is made safe (an iron spike wedged under a pit's lid or a pressure
  plate, a net's trip wire cut, a roof's supports left alone). A pit with DC 0 can't be disarmed:
  go around it.
- **Springing**: walking into an armed trap zone, found or not, or using an armed trapped prop
  that wasn't found. An attack roll against the hero's armor class or a saving throw, the damage
  (half or none on a successful save), rolled several times when the trap says so (the darts:
  1d3 darts), a second save after a hit, a condition (a net's *restrained*, a needle's *poisoned*
  for an hour, the rolling stone's *prone*), a fall (1d6 per 10 ft, prone when it hurt: SRD 5.2.1
  *Falling*). The rolls go into the journal's *Rolls* page. A trap set to be armed again springs
  again: after some hours, or at the next turn (a round, six seconds of game time, later) until it
  sprang so many times in all (the darts three times, the statue every time); the others are spent. Companions and other characters don't spring traps, and
  nothing springs in a fight.
- **The SRD 5.2.1's sample traps** are the presets, as written for levels 1-4 (the rolling stone
  for 11-16), *nuisance* or *deadly*:

  | Preset | Kind | Found by | Disarm | Save | Damage, effect |
  |---|---|---|---|---|---|
  | Collapsing roof | deadly | Perception 11 | made safe | DEX 13, half | 2d10 bludgeoning |
  | Falling net | nuisance | Perception 11 | made safe | DEX 10 | restrained |
  | Fire-casting statue | deadly | Perception 15 | DEX 15 | DEX 15, half | 2d10 fire, every time it is walked on |
  | Hidden pit | nuisance | Investigation 15 | made safe | – | a 10 ft fall |
  | Poisoned darts | deadly | Perception 15 | made safe | DEX 13 | 1d3 darts of 1d6 poison; springs 3 times in all |
  | Poisoned needle | nuisance | Perception 15 | DEX 15 | CON 11, half | 1d10 poison, poisoned 1 hour |
  | Rolling stone | deadly (11-16) | Perception 15 | made safe | DEX 15 | 10d10 bludgeoning, prone |
  | Spiked pit | deadly | Investigation 15 | made safe | – | a 10 ft fall + 2d8 piercing |

- **At higher levels**: a preset trap with *Scales with level* (`scales`) springs as the SRD's
  table for the hero's level says (5-10, 11-16, 17-20): the collapsing roof 4d10 / 10d10 / 18d10 at
  DEX 15 / 17 / 19, the falling net DEX 12 / 14 / 16, the statue 4d10 / 10d10 / 18d10, the pits 30 /
  60 / 120 ft (the spiked one's spikes 3d8 / 8d8 / 13d8), the darts 2d6 / 4d6 / 7d6 a dart, the
  needle 2d10 / 4d10 / 10d10 at CON 13 / 15 / 17. A trap made by hand stays as written.
- Found, disarmed and sprung traps are kept in save games. *Trap sprung* and *Trap disarmed*
  triggers react to them; `trap_state("name")` and `disarm_trap("name")` in scripts, *Disarm trap*
  as an action.
- In the example the mine has three: a hidden pit in the gallery north of the entrance hall
  (Investigation 15), a pressure plate in the east gallery before Grumbold's lair that fires poisoned darts from the walls
  (Perception 15; it springs three times in all) and an old chest with a poisoned needle in the chamber under the shaft
  (Perception 15, disarmed with DEX 15). All three
  scale with the hero's level.
- **The world's other hazards** (SRD 5.2.1, *Environmental effects*): falling as above, burning
  ([below](#burning)) and
  dehydration and malnutrition (hunger and thirst,
  [Survival](#survival-and-travel)) are the SRD's. Extreme cold and heat, frigid water, heavy
  precipitation, high altitude, slippery and thin ice and strong wind are not in the game; a game
  can build one from a zone's events (a *Saving throw* and *Apply effect*). Suffocation and
  swimming come with 0.43.0's water and height.

`status` prints `traps=` (`name:armed|found|disarmed|sprung@x,y`, the traps on the map).

## Poisons

Items with a *Poison* section (an item's form, since 0.32) are the SRD's poisons; the starter
library has the SRD 5.2.1's fifteen and the Potion of Poison (prices in gold pieces):

| Poison | Kind | Save | On a failed save |
|---|---|---|---|
| Assassin's Blood (150) | ingested | CON 10 | 1d12 poison (half on a success), poisoned 24 hours |
| Basic Poison (100) | injury | none | 1d4 poison; one vial coats a weapon or three pieces of ammunition, for a minute |
| Burnt Othur Fumes (500) | inhaled | CON 13 | 3d6 poison, then 1d6 poison a turn for 3 rounds |
| Crawler Mucus (200) | contact | CON 13 | poisoned and paralyzed for 2 rounds |
| Essence of Ether (300) | inhaled | CON 15 | poisoned and unconscious 8 hours |
| Malice (250) | inhaled | CON 15 | poisoned and blinded 1 hour |
| Midnight Tears (1,500) | ingested | CON 17 | 9d6 poison (half on a success) |
| Oil of Taggit (400) | contact | CON 13 | poisoned and unconscious 24 hours |
| Pale Tincture (250) | ingested | CON 16 | 1d6 poison, poisoned 24 hours |
| Purple Worm Poison (2,000) | injury | CON 21 | 10d6 poison (half on a success) |
| Serpent Venom (200) | injury | CON 11 | 3d6 poison (half on a success) |
| Spider's Sting (200) | injury | CON 13 | poisoned 1 hour; by 5 or more also unconscious |
| Torpor (600) | ingested | CON 15 | poisoned 14 hours, speed −15 ft |
| Truth Serum (150) | ingested | CON 11 | poisoned 1 hour |
| Wyvern Poison (1,200) | injury | CON 14 | 7d6 poison (half on a success) |
| Potion of Poison | ingested | CON 13 | 4d6 poison whatever the save, poisoned 1 hour |

- **Coating**: using an injury or contact poison (from the inventory or the action bar's *Use*)
  coats the weapon in hand if it deals piercing or slashing damage, or the ammunition a bow or
  crossbow shoots next ("You coat your Short Sword."). In a fight coating takes the turn's
  **Bonus Action** (SRD 5.2.1; the fight's log: "Hero: Basic Poison (Bonus action)"), so the hero
  can still attack with it in the same turn; a second one that turn is refused ("Bonus action
  used"). The next hit with it delivers the dose; Basic Poison on ammunition lasts for three hits,
  dries after a minute ("The poison on your weapon has dried."), the others last until delivered.
- **Exposure**: the creature makes a Constitution saving throw against the poison's DC: on a
  failure it takes the damage and the conditions (poisoned for an hour, paralyzed, blinded,
  unconscious…), on a success half the damage or none. A poison with no save (Basic Poison) just
  deals its damage. Ingested and inhaled poisons are given by *Expose to poison* (an action or
  `poison()`): a drugged ale, a gas trap. The Potion of Poison poisons whoever drinks it.
- **Asleep**: a creature a poison made unconscious wakes when it takes damage. The hero who passes
  out outside a fight sleeps it off: the hours go by at once ("You pass out and wake 8 hours
  later."), for conditions and spells too ([Time of day](#time-of-day)).
- **Advantage against poison**: Antitoxin (an hour), *Protection from Poison* and a race that
  resists poison (a dwarf's resilience) give advantage on saving throws against
  poison: coatings, *Expose to poison*, monsters' poisonous bites and arrows, poisoned traps.
- **Curing**: *Lesser Restoration* ends poisoned (or blinded, deafened, paralyzed), *Protection
  from Poison* ends it too; the example's antidote and remedies cure it as before.
- Monsters' poisonous attacks are their stat blocks' riders (a giant spider's bite). In the example
  a Goblin Poisoner in the forest camp shoots poisoned arrows and may drop a vial of Basic Poison;
  Wren the herbalist sells Antitoxin and Basic Poison.
- The SRD's repeated saves are durations here: Crawler Mucus paralyzes for 2 rounds, Burnt Othur
  Fumes burns for 3 rounds, Pale Tincture is one dose, Torpor lasts 14 hours (4d6's average);
  Midnight Tears acts at once. Harvesting poison from a creature is not in the game.

`status` prints `coating=` (`POISON>ITEM[xHITS][:SECONDSs]`, the poison on the hero's weapon,
`xHITS` the hits it still poisons when more than one, `-` without).

## Monster abilities

What the SRD's stat blocks do besides their attacks (since 0.32; *Characters › Stat block ›
Special abilities*):

- **Save actions**: a dragon's breath, a wing beat, a gaze. The monster uses one when it catches a
  foe and none of its own side: everyone in the area (a cone or line from it, a sphere at a point
  or around itself) rolls the saving throw against its DC, and takes the damage (half on a success
  when the action says so; damage of two types is one hit) and the condition, for as long as the SRD says (until the start or the end of the monster's next
  turn, or the end of the target's: *Until*). What has no time lasts until it ends: a behir's coils or a giant spider's web
  until the target escapes (the action *Escape* against its DC) or is out of reach, a harpy's song while she concentrates, an
  aboleth's domination until a save made when hurt succeeds or the aboleth falls. Many make the target save again at the end
  of each of its turns, and some have a second stage: a brass dragon's *Sleep Breath* incapacitates, then puts to sleep until
  hurt, a silver dragon's *Paralyzing Breath* paralyzes, a gorgon's turns to stone; a homunculus's bite knocks out who fails
  by 5 or more. After the fight all of it ends but being stone, and a poison that a long rest decides (an otyugh's and a death dog's also
  lower the hit point maximum by 1d10 at each long rest it lasts; the maximum comes back with its end). *Recharge 5-6*: it is spent until a d6 at the start
  of the monster's turn shows 5 or 6 ("Fire Breath recharges (6)"); others have uses a day, and
  one without damage or recharge (Frightful Presence) once a fight.
- **Drained life** (since 0.45): a wraith's, a specter's and a wight's *Life Drain*, a vampire's *Bite*, a succubus's *Draining Kiss* and a clay
  golem's *Slam* lower the target's **hit point maximum** by the damage it took (of the vampire's bite the necrotic part, of the golem's
  fist the acid; what temporary hit points took counts), and so does the spell *Harm*, never below 1. The sheet and the
  health bar show the lowered maximum, the badge *MAX-7* and the sheet's conditions how much is gone. A long rest brings it all back, *Greater
  Restoration* at once; *Aura of Life* keeps it. Whose maximum reaches 0 dies, without death saves.
- **Bites and kisses** (since 0.45): a vampire bites only one that is grappled, restrained or incapacitated (paralyzed, stunned, asleep…), by
  whomever, or willing (its own side, or charmed by it), and regains as many hit points as the target took necrotic damage ("Vampire: +13 HP"). It
  strikes until something holds its target (its own claws grapple), then bites, in the same turn when it can: who gets free (*Escape*) isn't bitten. A succubus kisses only whom she
  charmed herself: she casts *Dominate Person* from afar, then comes near. A vampire has a *Charm* too, its Bonus Action (*Charm Person* for
  24 hours, recharge 5-6): it uses it when it can still bite in that turn, and the bite doesn't end it, its strikes do. A vampire in bat form
  has the Bite and the Charm but no strike: it flies up to whom it can bite, and dodges when there is nobody.
- **A mummy's curse** (since 0.45): who is hit by its *Rotting Fist* regains no hit points, loses 3d6 of the maximum every 24 hours, and a
  long rest doesn't bring the maximum back; the victim of a mummy lord gains nothing at all from a long rest. *Remove Curse* or
  *Greater Restoration* ends it (after *Remove Curse* the next long rest brings the maximum back).
- **Curses of other touches** (since 0.46): a lamia's *Corrupting Touch* charms and poisons for an hour, a rakshasa's *Cursed Touch* takes every benefit
  from short and long rests until it is ended, an incubus's *Restless Touch* that of short rests, for 24 hours or until the incubus is defeated.
  *Remove Curse* ends each with all it brought.
- **What the computer's casters do for their side** (since 0.46): *Bless* in the first two rounds while nobody is badly hurt, on those it helps most;
  *Sanctuary*, a bonus action, on an ally who lies dying or is below a third of its hit points with a foe beside it; *Invisibility* on one in that
  state (itself first) when the caster has no healing; *Hex* on the nearest foe, and on the next once that one is down. Companions played by the computer do the same.
- **Charges** (since 0.45): some hits do more after a straight run of 20 feet at the target in the same turn (10 for the Minotaur of
  Baphomet, 30 for an allosaurus): the target falls prone, most deal more damage, an allosaurus bites as well. Straight means that
  each step brings it nearer and none is more than a tile off the line. The AI charges when it has the room; standing next to such a
  monster keeps it from it.
- **A cloaker** attached to its victim takes half the damage dealt to it, and the victim the same amount: tear it off (*Escape*) first.
- **Legendary actions**: at the end of each other creature's turn a legendary monster takes one,
  an attack in reach or a save action, while its points last (three a round, back at the start of
  its turn; a wing attack costs two). What its text allows only once (a vampire's *Beguile*, a gold dragon's *Banish*) it takes once
  until its next turn, and those it hasn't taken yet this round come first (since 0.45). Since 0.45 the dragons', the lich's and the mummy lord's cast the
  spells of their texts (*Fear*, *Command*, *Scorching Ray*, *Mind Spike*, *Hold Monster*…), at the level the text says.
- **A rust monster's *Antennae*** (since 0.45) eat at nonmagical metal, the armor first, then the weapon in hand: a failed DEX save takes 1 off the armor
  class or the attack rolls it gives, each time more, also as its reaction when a blow hits it. Armor that gives no more than 10 falls to rust, a weapon at -5.
  The rust stays with the thing until *Mending* (since 0.46) takes it off, a point a cast.
- **A djinni's whirlwind** (since 0.45) stays while the djinni concentrates, moves up to 20 ft toward the nearest foe outside it at the start of its turns and
  takes along whom it holds. A **kraken**'s *Toxic Ink* wants water under it, a **sphinx**'s *Weight of Years* gives a level of exhaustion, and a **bulette**
  lands beside the one it leaps at.
- **Divine Aid** (since 0.45): a priest's, a deva's or a planetar's healing and helping spells are cast with the bonus action, so many a day all together.
- **Legendary Resistance**: a failed saving throw becomes a success, so many times a day (in the
  game: a fight).
- **Regeneration**: hit points at the start of its turns, unless it took the damage that stops it
  since its last turn (a troll: fire or acid). A troll at 0 hit points falls, still twitching, and
  gets up on its turn; only fire or acid then lets it die. Alchemist's fire and acid (*Wren* sells
  them in the example) are thrown and shatter, with a Dexterity save for half; the fire [burns](#burning) until it is put out.
- **Death bursts** (since 0.46): the dust, ice, magma and steam mephits, the magmin and the balor burst when they die: everyone in the area,
  friend or foe, makes the save and takes the damage, half on a success. Kill them from afar, or beside their friends: one burst can set off
  another. It bursts outside fights too. Nothing bursts from a creature that fled, was knocked out, fell into a deadly chasm, was
  defeated by a script or an event, or was summoned and vanishes.
- **Auras and stenches** (since 0.46) act in fights, and are drawn on the ground around the creature: red for heat, green for a stench, a gaze or a fear, brown
  for hard ground, gold for a captain's. No wall lets one through. The log names each as it acts ("Ghast: Stench").
  - *Heat* at the end of the creature's own turn: the azer sentinel and the salamander burn whom they choose (their foes), the balor, the fire
    elemental and the remorhaz everyone near.
  - *Stenches, gazes and fears* at the start of your turn near it: the ghast's and the hezrou's *Stench* (poisoned until your next turn), the pit
    fiend's *Fear Aura*, the sea hag's *Vile Appearance* (beasts and humanoids that see her), the chain devil's *Unnerving Gaze* (its
    Reaction, so one creature a round), the gibbering mouther's babble (a d8 says what the turn is: nothing, a walk anywhere, or a blow at
    whoever is near). Who withstood a ghast, a sea hag or a chain devil is safe from it for the rest of the fight.
  - *An aboleth's mucus* at the end of its turn, in the water: who fails is cursed and regains hit points only under water, until *Remove Curse*.
  - *Ground*: ten feet around a gibbering mouther are Difficult Terrain for all who walk but itself.
  - *A hobgoblin captain* gives itself and its allies within ten feet Advantage on attack rolls and saving throws while it can act.
  - A villager who stands by in a fight is touched by none of it, nor by a burst. A creature on your side acts by the same texts: a summoned fire
    elemental burns you too when you stand beside it as its turn ends.
  - Foes the computer plays, and your companions, go round a harmful aura when they can fight as well from elsewhere; none gives up a blow for it.
- **A darkmantle** fills 15 feet around it with magical darkness once a day, while it concentrates; a **tarrasque**'s *World-Shaking Movement*, one of its
  legendary actions, breaks the concentration of everyone within 60 feet and throws the Medium and smaller ones prone.
- **Swallowing** (since 0.48): some creatures swallow whole whom they hold in their grip, see [Swallowed](#swallowed).
- **A ghost's *Possession*** (since 0.48): while the possessed one is Incapacitated by it the ghost is gone, and nothing reaches it. It is back when
  that ends or its victim drops to 0 hit points. The victim is not played by the ghost.
- **Pack Tactics**: advantage on attacks when an ally of the attacker's that can act stands next to
  the target (wolves).
- **Senses** (the stat block's *Senses* text): within its range, **blindsight** and
  **tremorsense** perceive without sight, in darkness, the invisible and the hidden (a hero can't
  hide from them, and a hiding hero is still found); **truesight** sees in darkness and the
  invisible. Outside fights they notice a sneaking or invisible hero within the creature's sight
  whatever the light (the example's bats find a hero sneaking through the dark by blindsight).
- **The hero's senses**: *Darkvision* (60 ft, 8 hours), *See Invisibility* (1 hour: the invisible
  are seen) and *True Seeing* (truesight 120 ft, 1 hour) in the starter library give them as
  boons, magic items with a *Sense* effect while worn (`Sense(sense: Truesight, feet: 120)`), and
  darkvision from the race or Goggles of Night as before.
- Of the starter library's monsters, 119 have actions of their own besides attacks (75 with one that recharges), 31 legendary
  actions, 34 Legendary Resistance, 7 Regeneration and 17 Pack Tactics; 83 have blindsight, 6
  tremorsense and 13 truesight. Still text only: multi-headed
  traits, damage transfer, lair actions; shapes come in the next part. 8 have the *Parry* reaction.
- In the example, the bridge troll in the Wilds regenerates, and the wolves hunt with Pack Tactics.

`status` prints `auras=` (`creature:Name:TILES` for each burst waiting and each aura there now, `-` without) and `monster_fx=` (`name:spent(ACTION)…:legendaryN:resistN:regen[:down][:stopped]`, the
fighters with special abilities).

### Swallowed

Since 0.48 a creature can swallow another whole: in the starter library the giant frog (Small and smaller), the giant toad (Medium and smaller), the
behir, the purple worm, the remorhaz, the tarrasque and the kraken (Large and smaller). It swallows only whom it already holds in its grip, so whoever
gets out of the grapple first is safe.

**Inside**, the swallowed one is carried along and not seen on the map. The grapple is over; it is Restrained, and Blinded too in all but the kraken.
Its row beside the hero's panel says *swallowed*, the hero's own panel *Swallowed by …*, the turn order below the name *swallowed*, and the log who
swallowed whom. The acid (a remorhaz's fire too) hurts it every round: how much and when depends on the creature.

- **What it can do**: on its turn it attacks the creature it is in, or casts at it; click anywhere on that creature. It reaches nobody else, can't walk, and can
  use what works on itself (a potion, a healing spell). It can't summon anything or lay an area that stays outside.
- **What reaches it**: nothing from outside, neither a foe's blow nor a friend's healing, and no area. Two inside the same creature don't reach each other either.
- **At 0 hit points** it rolls its death saves inside, and the acid goes on (each time a failed save).

**Ways out**, each of them leaving it Prone on a free tile beside the creature:

- The creature dies, whoever kills it, or flees the fight. Coming out costs no movement.
- It is thrown up: when *one* swallowed creature deals enough damage in a single turn (behir, purple worm and remorhaz 30, kraken 50, tarrasque 60), the
  creature makes a Constitution save as that turn ends, and on a failure throws up everyone it has inside.
- The giant frog gives up its catch by itself at the end of its next turn, after its acid.
- A teleport of its own takes it out, to where the spell leads: *Dimension Door*, or *Misty Step* for one that isn't Blinded in there (it goes only where its caster can see).
- The fight ends.

A giant frog or toad with its mouth full doesn't bite, but goes on otherwise: it moves toward its other foes, or away when it is afraid, and uses any other attack
it has; without one it makes an Unarmed Strike at a foe beside it (its Strength modifier and Proficiency Bonus to hit, 1 + its Strength modifier in bludgeoning damage). A behir, a frog or a toad has room for one, a remorhaz for two, a purple worm for three, a kraken for four,
a tarrasque for six.

For creators: *Swallows whole* of a [save action](06-characters.md). `status` marks the swallowed one in `combat=` with `<NAME`.

### Reactions

Every fighter has one reaction a round (it comes back at the start of its turn). Besides
opportunity attacks and readied actions, these reactions act in fights:

| Reaction | Who | When | What it does |
|---|---|---|---|
| *Shield* (spell, 1st level) | casters who know or prepared it (wizards, sorcerers, monsters with it in their spells) | an attack hits them, and +5 AC would make it miss | +5 AC until the start of its next turn (a round) or the fight's end: the hit misses; spends a slot |
| *Parry* | monsters whose stat block has the *Parry* reaction (the bandit captain, knight, noble, gladiator, erinyes, marilith) | a melee attack it sees would hit by less than the bonus | +2 (or the text's bonus) AC: the hit misses |
| *Uncanny Dodge* | rogues from level 5 | an attacker it sees hits it with an attack roll, a spell's too | half of the whole hit's damage (since 0.45 also of its fire, poison, sneak attack…), rounded down |
| *Superior Hunter's Defense* | Hunter rangers from level 15 | it takes damage | resistance to that damage's type until the end of the current turn, this damage included (of a hit of several types: the one that does the most). Asked for an attack's hit; for a spell, a trap or a burn it is taken by itself |
| *Deflect Missiles* | monks from level 3 | a ranged weapon hits it | the damage drops by 1d10 + DEX + level |
| *Counterspell* (spell, 3rd level) | casters who know or prepared it | a foe within 60 ft that it sees casts a spell, or readies one (since 0.46) | the spell stops (up to the slot's level, a higher one with a check); spends a slot |
| *Hellish Rebuke* (spell, 1st level) | casters who know it (warlocks) | a creature within 60 ft that it sees hurts it | 2d10 fire (one more d10 per slot level above 1st), DEX save for half; spends a slot |

**The hero is asked.** When one of these reactions is possible for the hero, the fight pauses and
the **Reaction** window opens over the action bar: the reactions that fit (*Shield*: "+5 AC until
your next turn: the hit misses") and *No reaction*. Arrows or the mouse choose, E or a click
takes it; Esc or a click outside is *No reaction*. Shield and Parry are only offered when they
turn the hit into a miss, so the window never asks for nothing; a natural 20 can't be parried.
**Party members are asked too** (since 0.44): a member's reaction opens the same window, titled
*Reaction: NAME*, and spends that member's reaction, slot or use. *Options › Gameplay › Reactions*
switches from *Ask* to *Auto* for the whole party: the game then takes the first
reaction that fits by rule, as it always does for summoned creatures and monsters. While the window is
open, other reactions in the same moment are decided by rule; spell attacks don't wait for an
answer (the rule decides).

The starter library has the spells *Shield* and *Hellish Rebuke*; Parry comes from the stat
blocks' reaction texts (nothing to set up). The window also offers a smite spell after a melee hit
(*Shining Smite*, since 0.42: a bonus action, not a reaction, but asked in the same moment). `status`
prints `react=` (the reactions asked now, `shield|pass`, `smite_spell|pass`, with `@NAME` after them when a party member is asked: `shield|pass@lin`; `-` when none); autoplay `turn menu` reads and `turn pick K` answers the window on any fighter's turn.

### Shapes and summons

**Wild Shape** (the druid's bonus action from level 2: two to four uses by the druid table, one back
after a short rest, all after a long one) turns the
hero into a beast. The window (in a fight: over the action bar; outside: the action bar's list)
shows the beasts the hero knows: those in the bestiary (defeated) and those on the map now, of a
challenge rating up to 1/4 (level 2, no flying speed), 1/2 (level 4, no flying speed)
or 1 (level 8, flying too), with their CR, hit points and AC. In the shape the hero plays the beast's stat
block: its AC, speed (its flying speed when it has one), size, attacks (Multiattack too), senses and
STR, DEX and CON; the hero's own hit points, INT, WIS, CHA, proficiencies and class features stay,
spells don't. By the SRD 5.2.1 taking the shape gives **temporary hit points** equal to the druid
level (since 0.42; before, the beast's hit points stood in for the hero's). It lasts half the druid
level in hours. Using Wild Shape again leaves the shape (a bonus action in a fight); at 0 hit points
the shape ends and the hero falls as in their own. The look is the beast's character's.

A **party member** with Wild Shape takes a shape on its turn the same way (since 0.44): its Class window's
*Wild Shape*, the beasts the party knows, its own uses, its druid level's temporary hit points and hours. It
stays the same member: its place in the turn order, its row, its bag and gear (not shown on the beast), its
leadership; it plays the beast's stat block (attacks, speed, AC, senses, its own INT, WIS and CHA, no spells),
turns back with Wild Shape again (a bonus action), when its time is over (outside fights too) or at 0 hit
points (it falls as itself), and before it leaves the party. Its shape is saved with it and goes along to
other maps. `shape=` lists it as `NAME>wolf:HP/MAX:SECONDSs`.

**Temporary hit points** (SRD 5.2.1; Wild Shape, *Polymorph*, *False Life*, *Heroism*, a feature such as the
ranger's *Tireless*): damage takes them first, the rest goes to the hit points; they don't add up
(gaining more keeps the higher number). Damage they take is damage taken all the same (since 0.45): it asks for the concentration save, a
dominated creature saves again, a sleeper wakes, a charm that ends when hurt ends. Healing doesn't give them back, and a long rest ends them. The
hero keeps theirs between fights (saved with the game); the HUD shows them after the hit points
(`20 / 31 +4`). A party member keeps its own the same way, from map to map too; a foe's last only the fight.

**Polymorph** (a spell part *Shape*: a beast up to a challenge rating, empty = the target's level
or CR): the caster themselves, whoever is on their side in a fight and, outside one, a fellow of the party are willing and
make no saving throw. The caster the player plays chooses the beast in the same window, for themselves, an ally or a foe that
failed its WIS save (since 0.45; before, only for themselves), among the beasts the party knows within the limit; on the hero all six
scores are the beast's. Closed without a choice, the spell on someone else takes the weakest of them for a foe, the strongest for an ally. A
caster the AI plays chooses by itself among all the project's beasts: a foe becomes the weakest it may (an orc warrior an owl), an
ally the strongest (so does the player's spell on someone else while the party knows no beast that fits). By the SRD 5.2.1 the creature keeps its own hit points and gets **temporary hit points**, as many
as the beast has (since 0.45; before, the beast's hit points stood in for its own). The shape lasts while the caster
concentrates and ends early when those temporary hit points are gone: the creature is itself again, the rest of the
damage goes to its own hit points, and the spell is over, in a fight and outside one. A long rest ends it too.

**Summons** (a spell part *Summon*: a character and how many): the creatures appear at the aimed
tile, or next to the caster, on its side. The party's are companions the AI plays (the orders
menu, B, works; their HUD rows show), joining a fight at once with their own initiative; a foe's
fight for it. They stay for the spell's duration or while it is concentrated on, an instantaneous
spell's until they drop to 0 hit points (they vanish, nothing is left) or the hero leaves the map;
they aren't saved. A caster who casts the spell again replaces the creatures of the earlier casting
(one familiar at a time). A summon may grow with the slot (the part's *scale*, since 0.42): the
creature's stat block holds its numbers at the spell's own level, and each slot level above adds the
scale's Armor Class, hit points, damage and dice to every attack (and creatures, when it says so);
its attacks use the caster's spell attack bonus and its save actions the caster's DC, it makes
half the slot level of attacks, or as many creatures come as the caster's spellcasting modifier
(*Find Steed*: a Celestial, Fey or Fiend steed, AC 12 + the slot level above 2, 25 hit points + 10;
*Giant Insect*: a centipede, spider or wasp; *Summon Dragon*: a draconic spirit with a breath;
*Animate Objects*: Medium objects whose Slam gains 1d4 a slot level above 5). `summons=` then adds
its AC and first attack: `giant-insect-spider:30/30:600s:ac15:+9(1d6+7)x2`. In the starter library *Find Familiar* summons an owl (*Conjure Animals* is a
pack of spirits around the caster since 0.42, a lasting area: SRD 5.2.1); the druid's Wild Shape is in the library's and the example's classes.

The hero's shape is saved with the game. `status` prints `shape=` (`player>wolf:11/11:7199s`, a
character's `orc>owl:1/1`; `-`) and `summons=` (`dire-wolf:37/37:3600s`, `owl:1/1:-`).

## Magical contagions

Magical contagions (*Rules › Contagions*, since 0.32 as diseases; the SRD 5.2.1's since 0.42) are
the SRD's; the starter library has its three examples, Cackle Fever, Sewer Plague and Sight Rot,
and the game's own Rat-Bite Fever, which its *Diseased Giant Rat* gives (the SRD 5.2.1's giant rat
with the bite of the SRD 5.1's diseased one: a DC 10 Constitution save; since 0.45):

- **Catching**: a monster's attack with a contagion (a failed save against its bite), *Expose to
  contagion* or `infect()`: a Constitution save against the contagion's DC (or none), then it
  incubates until its onset (Cackle Fever and Sewer Plague 1d4 days, Sight Rot and the rat's at
  once). One immune to it (Cackle Fever: a year after it ended) doesn't catch it. Every member of
  the party catches contagions as the hero does (since 0.44): a bite that hits a member, *Expose
  to contagion* and `infect()` in an event or script a member set off (the one who speaks, see
  *The party*) reach that member, who saves with their own Constitution. Characters outside the
  party don't catch them, and contagions don't spread from one sick character to others.
- **Sick**: "You feel sick: Sewer Plague." ("Edda feels sick: Sewer Plague." for a member). The
  HUD shows the badge `CTG` while it lasts (a member: over their head, and a *Contagion* row in
  their window), and the sheet names it under *Conditions* (since 0.45: "Contagion: Sewer Plague"). Its exhaustion comes (and long rests don't take it
  while it lasts), natural healing stops or halves (no hit points from long rests, half from hit
  dice, or only magic heals), the hit point maximum drops every 24 hours (the rat's: 1d6; at 0 the
  hero dies, a member dies as in a fight), a condition lasts until it ends (Sight Rot: blinded), or hurting the sick one brings a fit
  (Cackle Fever, while the hero has exhaustion: damage other than psychic asks for a CON 13 save,
  else 1d10 psychic and incapacitated for a minute).
- **Fighting it**: a save against its DC after each long rest, or daily at dawn (Sewer Plague),
  each sick member with their own roll (a member away from the party's map catches up when met again).
  Cackle Fever and Rat-Bite Fever end after three successful saves; Sewer Plague gives a level of
  exhaustion on a failure and takes one on a success, and ends when none is left; Sight Rot has no
  saves: magic that ends its blindness (*Heal*, *Lesser Restoration*) ends it.
- **Ends**: "Cackle Fever has ended." *Lesser Restoration* (when the target has none of its
  conditions it ends one contagion), *End contagion* and `cure_disease()`; the condition ends, the
  lost hit point maximum comes back, the exhaustion stays for rests. In the example a diseased
  giant rat lives in the mine's rat nest, and Brother Ansel (the chapel's priest, at the graves in
  the afternoon) offers to heal the sick one who talks to him for 25 gold, after his usual talk.
- Text only: Sight Rot's Herbalism Kit ointment (a game's events can give it), contagions
  spreading by touch, Cackle Fever's laughter ending early on a save (it lasts its minute).

`status` prints `diseases=` (`id:onset@HOURS` while it incubates, `id:sick:DC/SUCCESSES/-HP` when
sick, `-` without), and `memberdiseases=` the same for each member who has one
(`NAME[id:…,…];…`, `-` when none has).

## Curses

A curse (SRD 5.2.1, *Curses* in the Rules Glossary) is a lasting effect that only magic ends
(since 0.42):

- **On the hero**: a curse shows as a condition (the badge *CUR* on the HUD, "Cursed: Hexed Blade" on
  the character sheet's Conditions line, "You are cursed: Hexed Blade.") and lasts until *Remove Curse*, *Greater Restoration* or
  `remove_curse()` ends it ("The curse is lifted."), or for the seconds it was given. What a curse
  does is the game's: its events ask `has_curse("name")` (a *Script* condition) and act.
  `curse(target, name)` in scripts gives one; *Lift curse* is the action that ends them.
- **Cursed magic items**: a magic item marked *Cursed* (*Magic item › Cursed*) curses the hero or the
  party member (since 0.45) who attunes to it, with the item's id as the curse's name. While the curse lasts the attunement can't
  be ended ("A curse binds you to it."); ending the curse ends the attunement too. The starter
  library's cursed items are the SRD's: Armor of Vulnerability, Berserker Axe, Demon Armor and
  Shield of Missile Attraction; what their curses do beyond binding the hero (the berserker's rage,
  the shield's arrows) stays their description's text.
- **Spells**: *Remove Curse* (3rd level, the starter library) ends every curse on the creature
  touched, since 0.46 also those that are spells (*Hex*, *Bestow Curse*: with the caster's extra damage against that one, and the caster's
  concentration) and those of a creature's touch; *Greater Restoration* ends one condition, a level of exhaustion and every curse at once.
- For creators: a spell's or an action's *Curse* boon with **With it** on is what the same spell or action does besides (since 0.46): its
  conditions, banes and extra damage end with the curse. **No short rest** and **No rest** take the benefits of rests.
- Text only: lycanthropy, an aboleth's mucus, demonic possession (what a ghost's *Possession* does is under [Monster abilities](#monster-abilities)).

`status` prints `curses=` (the names of the hero's curses, `-` without).

## Lockpicking

A lock with a **Pick DC** (a prop's *Lockable*, or a placed prop's lock) can be picked:
E on it opens the **lock menu** (below) with *Pick the lock (DC N)*, which rolls a DEX (Thieves'
Tools) check against the DC, proficiency in Thieves' Tools adding the bonus. On a success the lock
opens (a chest then opens too); on a failure the lock jams ("The lock holds.") and can be tried
again after ten minutes of game time ("The lock won't give. Try again later."). A lock without a key
item can only be picked. Picking needs **thieves' tools** in the bag (an item whose *SRD item* is
`thieves-tools`; since 0.31): without them "You need thieves' tools to pick this lock." (A project
without such an item picks with bare hands.) Rogues start with them; Tilda sells them.

The **Pick a lock (DEX check)** action and `lockpick(dc, var)` roll it for any puzzle and put 1
(picked) or 0 into the variable. Until 0.27 lockpicking was a minigame: its difficulty levels
became DCs.

In the example, the **Locked Chest** by the river near the farm (DC 12) holds coins and a potion.

### Picking pockets

*Since 0.45.* E beside someone while **sneaking** (Left Ctrl or V) asks: *Talk*, *Pick the pocket* or *Leave it*. The one who
acts, the hero or the party member walked, makes a DEX (Sleight of Hand) check against the other's **passive Perception** (5
less while it lies asleep). Unnoticed, the thief gets all the **coins** the character carries, else **one of the first
thing**; what it wears or holds can't be taken, nor what it sells or would drop only as loot. Caught, nothing is taken: the
character says so in a line over its head and is on guard against another try until the map is left. It can be tried on every character outside the party that
is no foe (a beast, an ooze or a plant only when it carries something). In a fight a Thief's *Fast Hands* does it to a foe with the
Bonus Action.

By itself the game does nothing more: no standing with a faction falls, who looks on doesn't count (a beast that carries
something has no words either), and whether the watch comes is the project's. A character's (or its definition's) events
**Pocket picked** and **Pocket: caught** run then, with the thief as the one who set them off: a line (a *Bark* there takes the
place of the game's own), *Change standing*, *Start fight*, a flag for the purse missed later.
The starter library's villagers (and the example's) come with such an event: the one who catches the hand
[likes the player less](#friendship-and-gifts), 15 points of friendship; the third time is once too often, and
they turn hostile for a day (since 0.46) and, in the example and the library, the standing with their faction falls by 5, as
for a killing that is seen (`pocket_caught()` calls `change_standing`; a line says so). The action **Pick a pocket (DEX check)** and `pick_pocket(name)` make the same try from
an event or a script, a dialog's choice for one, whether anybody sneaks or not.

### The lock menu (since 0.42)

Using a locked chest, door or gate (E, a click, or a right-click that walks there first) no longer
tries everything by itself: a small menu beside the thing offers only what can work now, each with
its DC, and the lock's own *Locked text* (the definition's or the placed prop's) under its title:

- **Use the KEY** when the key is in the bag;
- **Pick the lock (DC N)** with a pick DC, thieves' tools in the bag and the lock not jammed;
- **Cast Knock** (or *Cast Knock (level N slot)*) when the hero has a spell that unlocks prepared
  and a slot (or the ritual) for it;
- **Force it open (DC N)** when the thing can be forced (an object's *Force DC*) and isn't jammed;
- **Leave it**, which closes the menu, as do Esc and a right-click.

Up / Down and Enter choose, or a click on a row. While a failed try still holds the lock, the menu
says so first (*The lock won't give. Try again later.*), above the lock's own text. When nothing
can work a short popup says why (*Locked: you need the KEY.*, *The lock won't give. Try again
later.*) in the window style, for two and a half seconds: a lock's own *Locked text* is the reason
when the key is missing, and when the reason is another (a jam) it stands under it, smaller; pointing at a locked thing shows *Locked* above it. A lock with neither key
nor pick DC (only a script opens it) shows the popup alone. The padlocks drawn over locked things
before 0.42 are gone: the pointer's outline turns steel blue on a locked thing instead. Using the
key item itself from the bag still unlocks what is in front without the menu. *Unlocked* events
and a lock's *On unlock* run as before, whichever option opened it.

## Doors

Props marked **Door** (a prop's form) open and close with E. A door with a lock stays shut
until it is opened with its key (kept, unless the lock uses it up) or picked
([Lockpicking](#lockpicking)); a picked door then opens and closes freely, and with the key closing it
locks it again ("Locked with the Room Key."). Nobody can be shut in: a door doesn't close on the
player or a character standing in it. A house is left by its door (since 0.41): inside a building the way out is a
door in its wall, and E in front of it (or a right-click on it) goes out, once it is unlocked; walking
up to it no longer leaves. Outside, walking into a house's doorway still goes in, and one arrives
inside in front of the door.

Villagers walking their daily routes (and patrols, companions, hunters) open closed doors on their way
and close them again a moment after passing, when they know how ([below](#who-opens-doors)); a locked door only for those who carry its key in
their inventory (a placed character's items), and it is locked again behind them. The *Set locked*
action and `set_locked(target, locked)` lock a door (closing it) or unlock it (it stays closed);
`is_locked(target)` asks. `status` prints `doors=` (name:open|closed[:locked]@x,y).

### Who opens doors

Since 0.48 a creature's Intelligence says whether it knows how a door works, and nothing else does: with **7 or more** it opens doors, below that it
doesn't. A werewolf does (in its wolf's shape too), a goblin, a bandit and an orc; a wolf, a bear, a rat, a zombie, a skeleton, an ogre and a gnoll don't
(some of them [break it down](#doors-in-a-monsters-way)).
People without a stat block count as commoners and do. It holds in fights and outside them, on the hunt, on a patrol or a daily routine, and for
the party as well: a wolf that travels with you waits behind a shut door until somebody opens it, and says "It doesn't know how doors work." when you
walk it alone or play its turn and try. (Left more than 14 tiles behind it catches up as every companion does.) The hero always knows, but in a beast's shape
whose mind it has taken too (*Polymorph*; a druid's *Wild Shape* keeps its own). Outside fights nobody attacks a door.

A hunter that knows of its prey behind a wall or a shut door (it notices whoever is within half its sight) goes the way round or through the door when it
opens doors; without a way it stays where it is.

### Doors in a monster's way

Since 0.48 a shut door no longer keeps every monster out. In a fight an enemy that knows of someone of the party, and has no way to them or only
one more than six steps longer than through a door, goes for the first shut door on the way (up to 48 steps long):

- **With wits** (Intelligence 7 or more, [see above](#who-opens-doors)) it opens a door that isn't locked as part of its move and walks on ("Goblin
  opens the door"). A locked one whose key it carries it unlocks and opens as its action, and walks on; another locked one it attacks.
- **Strong** (Strength 15 or more), or an undead, a construct or a fiend (not Tiny, no swarm): it attacks the door, locked or not: a bear, an ogre, a zombie,
  a gnoll warrior.
- **All others** (a wolf, a rat) do nothing about a door. Neither does one whose hardest blow stays below the door's damage threshold.

The door is an [object](#objects) with its armor class, hit points and threshold; one without them can't be broken, so a
locked one of those is safe. A monster never goes for a chest or another thing, nor for a door that leads out of the map; one that can shoot or cast at
somebody from where it can walk does that; and one that hides from it draws it to no door. The fight begins and goes on through such a door:
a monster that notices the party next door comes. A door opened in a fight stays open. A monster opens
one door a turn; the next one waits for its next turn. A huge monster breaks a door it is too big to go through.

A **broken** door stays open, also in a save: the pointer doesn't mark it, and E on it says "The door is broken." The spell *Mending*, cast beside it, makes
it whole and shut again; its lock stays open (its key can lock it). An event or a script that shuts or locks it (*Set prop state*, *Set locked*)
makes it a whole door again too.

### Doors in a fight

Since 0.48 whoever you play in a fight opens and shuts doors (the game's rule: one thing used on a turn is free). E, a click or a right-click on a shut
door opens it, a right-click on an open one shuts it; you walk next to it first when it is farther away, and may walk on afterwards. The first
time in a turn it costs nothing; it shares that with drawing or stowing a weapon, and a second door or weapon in the turn takes the action.

- A **locked** door is unlocked and opened in one go by a fighter who carries its key: that takes the action. Without the key it stays shut in a
  fight ("It's locked."): pick it or force it outside fights, or break it (*Attack*, then the door).
- A companion that doesn't know how doors work (a wolf) uses none.
- A door someone stands in can't be shut ("Something is in the way.").
- A door that leads out of the map can't be used in a fight.
- A door shut before foes who neither open nor break it (wolves) ends the fight at the next round: "Your foes can't reach you."
- A companion the computer plays opens a door that keeps it from every foe by the same rules (one a turn, a locked one with its key), and breaks none.

**Doorways and curtains** (since 0.41): two doors without a leaf to work. A *doorway* is a door prop
whose first state is its `open` one: an opening in a wall that bounds a room as a door does, with
nothing to open or close (E passes it by for whatever else is in front). A *curtain* is a door prop
that blocks nothing when shut (*Solid* off) and has an `open` state: whoever walks into it, the
player or anyone on a route, pushes it open, and it falls shut once nobody stands in it any more.
The starter library has both (`doorway`, `curtain`); the example's dock tavern keeps its store room
behind a curtain at the end of the bar.

The example's tavern: Greta hands over a **Room Key** with a paid room (the first guest room
upstairs); stepping onto the landing after the night puts it back on its hook and locks the room.
Greta and Dagny lock their own rooms behind them, and the second guest room needs Greta's key or a
lockpick.

## Furniture: sitting and sleeping

a prop's *Furniture* makes a prop sittable or a bed: a pose (*Sit*, *Lie*, *Stand*), the
spot where the user's feet go (with a preview), the way they face (a chair per direction; for beds
the side the head is on), for beds **Long rest (8 hours)** (on by default) or, with it off, the
hour sleep lasts until (*Sleep until*), a **cover** texture drawn over the user (a blanket, a
chair's backrest), and optional conditions with a refusal text (a paid inn room).
The example's and the starter library's chairs (`chair`, `chair_up`, `chair_left`, `chair_right`)
are drawn for the sitting characters: the seat at the height of their thighs,
the back right behind them (from the side too), and facing up the back drawn over the sitter.

E at the furniture sits the player down (a party member walked alone sits down too). Sitting heals nothing: no rule
of the SRD 5.2.1 does (until 0.44 the hero got a hit point back every 4 seconds; hit points come back by rests, hit dice
and healing only). At a bed
it asks "Sleep for 8 hours, until 22:00?" (lying down at 14:00): the screen fades, 8 hours pass
from the moment the bed asked (the hero wakes at exactly the time the question named, however long it stood open), and the sleep is a [long rest](#rests) (HP and spell slots,
class resources, hit dice, exhaustion, timed conditions), the same one as the *Long rest* action
and `long_rest()`; enemies whose respawn time (minutes of the game's clock) has passed by then return, scheduled villagers are at their new places,
crops, hunger and thirst see the hours pass; then *Woke up* triggers run and the game autosaves.
The hero is told how long they slept ("You slept 8 hours.", then "You feel rested."). The rules'
limit holds as for any long rest: a second sleep within the day still passes its 8 hours but gives
nothing ("You rested less than a day ago."); the bed says so before anybody lies down and offers a short rest instead (since 0.46, see
[Rests](#rests)). A bed with *Long rest* off asks "Sleep until 07:00?"
and sleeps until its hour, a long rest too (since 0.40; before, every bed slept until its hour).
Every bed of the example and the starter library is a long rest of 8 hours. Not with enemies
nearby. A movement key, an attack or E stands up. The **Sleep** action and `sleep(hours)` rest
without a bed (camping, an inn's "Rest").

Villagers use furniture too, through their schedules ([Characters](06-characters.md#daily-schedules)).

## Homes and furniture

A map can be one of the player's **homes**: a quest, a trigger or a script makes it so with
`set_home("stone_house", true)` (`is_home(map)` asks; [Scripting](08-scripting.md)). It is saved with
the game.

Items with **Places prop** set (an item's *Furniture*) are furniture. Used from the
inventory in a home, the item becomes its prop on the free tile next to the player's, the way they face: not on
walls, doors (portals, transitions) or arrival points, not over another entity, the player or a
solid decoration. Props wider or deeper than a tile reach away from the player. Elsewhere the game
says "Furniture goes in your home."

E at placed furniture asks first: **Use** / **Pick up** / **Leave it** for props that do something
(sit on a chair, sleep in a bed, open a chest), **Pick up** / **Leave it** for the others. Picking
it up gives the item back; a chest with something in it has to be emptied first. Placed furniture is
an ordinary prop otherwise: its states, a chest's contents and its triggers work as on a prop placed
in the editor, and it stays where it was put, in save games too. A party
member places furniture of its own bag in front of itself, and picks it up into its bag while it walks alone (since 0.45).

Props that **lie flat on the ground** (rugs, a prop's form) are drawn under everything and are
judged by their picture: a rug may go under a table, a chair or the player, but not onto another
rug; a table or chair may then be placed on it. E takes what stands on a rug before the rug.

In the example, Elder Rowan's quest *A Home in Emberbrook* makes Halvar's old stone house by the
east gate the player's home (its reward runs `own_stone_house()`, which calls `set_home`); the
starter library's furniture items (`furn_chair`, `furn_bed`, `furn_rug`…) are made from planks at
the sawhorse or bought from Tilda.

## Emotions

Characters show how they feel with a small icon over their head
([Events › Emotions over heads](07-events.md#emotions-over-heads)). With *Automatic emotions* on
(the *Look & feel* page, on by default) they also do it by themselves: an enemy shows **surprise** when
it notices you, **confused** when it lost you and **fear** when it flees; villagers asleep in bed
show **sleepy**; a companion who learns a spell shows **joy**. The emotions come from the project's
*Emotions* sprite sheets (the starter library's `emotions`); a project without one shows none.

## Time of day

![Emberbrook's market at night](../images/game-night.webp)

The clock runs on: the *World* page sets the **day length** (real minutes per in-game day,
default 24; 0 stands still) and the hour new games start at. The clock counts days (sleeping and
midnight move it on), and save games keep it. On outdoor maps the game shows the time. The *Set time
of day* action, the *Time of day* condition, the *Time reached* event and the scripts `hour()`,
`is_night()` and `set_hour(h)` use it. How dark night gets is a map setting
([Maps › Lighting](03-maps.md#lighting)).

**Under every window the world waits** (since 0.45): while the inventory, the character window, the journal, the map, a
shop, a workbench, a dialog, a menu or any other window is open, the clock stands still, and with it everything that hangs
on it (hunger, respawns, crops, contagions), the timers of events, the characters' move routes, and the minute of play in
which *Revivify* works. Music, captions and pictures go on. What passes time by itself (sleeping, a journey) still does.
An event begun from a window (a thing used there) plays with the clock running, and the window waits for it.

**Hours that go by at once go by for all that lasts** (since 0.45): a short rest, a night's sleep, attuning to an item, a
ritual's ten minutes, a search's minute, each stretch of a journey, the hours until the hero comes to after a fight or a
poison. The clock moves on, crops grow, and the conditions of the whole party, the spells concentrated on, shapes, summoned creatures,
poison on weapons, lasting areas and a spell's light run down by the same time. Damage or healing every round isn't
dealt for such hours. Events let hours go by the same way with *Let time pass*, scripts with `pass_time(hours)` (since
0.45): the example's signposts do for the way walked. Setting the clock (*Set time of day*, `set_hour(h)`) passes no
time: nothing runs down.

**In a fight the clock follows the rounds**, as the SRD counts them: while a turn-based fight
runs, the clock stands still however long a turn is thought about, and every round that ends
moves it on by **six seconds**; the round the fight ends in counts as a whole one. After the fight
it runs as before. What hangs on the clock follows it: the hour and the light, regrowing props and
crops, hunger and thirst, contagions. The world outside the fight gets the same six seconds a round:
characters not in the fight (on their schedules or patrols) stand still between rounds and walk on
for six seconds after each, timers count down six seconds a round, spawners wait as long, and what
a fight's last rounds gave is taken by timers and spawners when it ends. Under a window it all waits. Durations counted in
rounds (conditions, spells) stay rounds.

## Fast travel by signposts

The starter library's **Signpost** prop is a fast-travel point: coming within 5 tiles of it (or
pressing E at it) marks it found, and the player says so in a speech bubble; pressing E at a
signpost offers the other signposts the player has found, each with the hours the trip takes on the roads
(the clock moves on by that much; *Stay here* cancels). The roads are too dark to travel between
21:00 and 5:00, and a trip that would end after midnight waits for the next day.

Set it up as content, no events needed:

1. Place a *Signpost* prop named `signpost_ID` and a *Spawn* zone of the same name beside it (where
   travellers arrive), and a *Trigger* zone of 11 × 11 tiles centred on the signpost with one *Enter* event (*once*):
   condition *Flag* `signpost_found_ID` **not** set, actions *Set flag* `signpost_found_ID` and *Bark* (target
   `player`, "A signpost! I can travel from here now."). Walking into the zone marks the signpost found. The zone
   knows its signpost by the flag's name; no script and no tile is involved.
2. List it in the script function `signposts()` (the starter library adds it to
   `scripts/library.rhai` with the prop): an `id`, its `name` (in `text("…")`, so it is
   translated), its `map`, the spawn `arrive_at` and `hours`, how far along the roads it lies (a trip takes the
   difference, at least one hour).

The prop's own *Interact* trigger runs `signpost_menu()`; it finds the signpost that was used by the
prop's name on the map (`self_name()`: `signpost_` and the `id`), so moving a signpost does not break
using it, and placed signposts need no triggers of their own. In the example there are
signposts in the village square, the Whisperwood clearing, at the old mine and in the Wilds (two).

## World maps and travel

A **world map** (since 0.38) joins the game's maps into a land: a picture of the region with its
**places** (each a map and the spawn point travellers arrive at) and the **routes** between them.
Travelling one takes the party from place to place without walking every step: the clock moves on
by the route's time, and the land between the places needs no map of its own. A place may be
reachable only this way (the example's harbour).

**Making one.** World maps are definitions (the Project browser's *World* group, *World maps*, or
*New…*). A world map's tab is its picture: the places are put on it and the routes drawn between
them there (*Drawing a world map* below).

**Opening it.** A **World exit** zone ([Objects and zones](04-objects-and-zones.md#zones)) opens the travel screen when the
hero walks in, with the party at the zone's *Place*; the action *Open world map*
([Events](07-events.md)) and `open_world_map(world)` from any event or script. Its *Travel to*
(`travel_to(world, place)`) starts the journey at once, whatever the route needs; without a route
between the places the party is simply there.

**The travel screen.** The world's picture on a sheet of parchment, the known places as rings with
their names (the party's filled), the routes as red ink, dashed when they are closed, the place picked
and its route in strong red. The column beside it names the place, its description, the route's
hours (or days) and terrain, and why the way is closed. Pick a place with the **arrow keys** or a
**click**; **E** (Confirm), the *Travel* button or a second click travels; **Esc** (Cancel) or the
close button leaves the screen without travelling, and the hero stands beside the exit zone (not on
it, so it doesn't open again). The game pauses meanwhile; quick save and quick load work there.

![The travel screen of the Emberbrook region: the harbour picked, the coast road six hours long, Gull Isle beyond it by sea](../images/game-travel.webp)

**The journey.** The party's mark moves along the route while the clock runs (a few seconds for
the whole way; **E**, **Esc** or a click skips to the end), then the place's map is entered at its
spawn point. On the way the hours count as on foot:

- A route in **hours** is walked in one go; the [forced march](#survival-and-travel) counts every
  hour past 8 since the last long rest (when that option is on).
- A route in **days** is walked 8 hours a day (the party's mark stands still while it camps); the
  rest of each day is a camp that ends with a long rest's effects (hit points, spell slots,
  exhaustion down a level, the forced march's hours over).
- With **food and water** on, at each midnight on the road the party eats and drinks from the bag
  what the day lacks (items whose use gives food or water: rations, a full waterskin, bread; what
  their use gives back, the empty waterskin, goes into the bag), before the day's count is made: a
  long road needs provisions. Each party member eats from its own bag (since 0.44); one whose bag has nothing goes
  hungry (give it provisions in its window before setting out).

A game saved during a journey goes on with it when it is loaded.

`status` prints `travel=` (`-`, or `{open world=W at=P pick=P route=R hours=H}` with `closed="why"`
when the route picked is closed), `journey=` (`{route=R from=A to=B progress=0.45 left=3.3h}`),
`world_place=` (`world/place`, where the party was last on a world map) and `places=` (the known
places of each world map, `world:a,b;other:c`). In the example a road sign at the village's south-west
corner, beyond the stables, opens the **Emberbrook region**: the village, the Whisperwood, the old
mine (known once the party has been there) and the port town of **Brindle Cove**, six hours down the
coast road, reached only by travel. Brindle Cove (the map *harbour*) is a walled town of 112 x 76
tiles: the coast road enters by its West Gate (the Hill Gate in the north wall stays barred), the
ship *Grey Heron* lies along the Long Quay, a canal with five bridges runs from the harbour basin
into the town, and a market, a temple, a rich quarter, warehouses, fishers' shacks and a
lighthouse (its door set into the wall on the south side; the keeper's room inside is a map of its own, left by its door) stand inside its walls. Its people keep their days: dock workers carry cargo and drink
at the **Drowned Anchor** (a rough dock tavern with its taproom as a map of its own) in the
evening, a sailor scrubs the deck, a fisher sits on the pier, the harbour master reads his ledger
at the berth, and the watch walks the wall walks (stairs lead up to them from inside the town).

### Drawing a world map

![A world map's tab: the Emberbrook region's picture with its places and routes, the coast road selected with its points, the Outliner and the route's form beside it](../images/editor-world-map.webp)

The tab shows the picture with the **places** (a dot and the name; a ring for a place not known
from the start) and the **routes** as lines in their terrain's colour (a road brown, a river blue,
the sea dark blue; dashed when only boats or ships go there), each named at its middle. The wheel
zooms about the pointer, a drag on the picture (or with the middle button) moves it, *Fit* shows it
whole. Beside it, the **Outliner** lists the places and the routes, and below it the selected one's
**form**; with nothing selected (click beside everything, Esc, or *The world map's own settings*)
the form is the world map's own: its *Name*, the *Picture* (a PNG of the region in any style; the
example's is drawn on parchment), *Width* and *Height* (the size its points are measured in: the
picture's size in pixels or any other measure, the picture is stretched over it), the *Music*
(since 0.48: a sound that fades in when the travel screen opens and plays through the journey; leaving the
screen without travelling brings back what played before, and where the party arrives the map's own music
takes over) and the
*Terrains* with their battle maps. Three tools stand above the picture:

- **Select**: a click picks a place, a route or a point of the selected route; drag a place or a
  point to move it (one step of the history when it is let go: one *Undo* takes the whole drag
  back). A **double click** on the selected route adds a point there; the **right button** on one of
  its points takes it away. A double click on a place opens its map. **Del** removes what is
  selected (a place with its routes), as *Delete* does.
- **Add place**: a click on the picture puts a new place there, selected, its form beside it.
- **Draw route**: click the place it starts at, then the picture for each point it passes (the right
  button takes the last one back, Esc gives the route up), then the place it ends at. A place's form
  has *Draw a route from here* too.

Two routes may join the same places (the example's coast road and the brook, one for walkers and
riders, the other for boats). Where their lines lie together a click picks one and a second click on
the same spot the other (the status bar says which, "1 of 2 lying here"); the Outliner names every
route with its places.

A **place's** form: its *Name* and *Description* (shown when it is picked on the travel screen, both
translated) and *Known*: whether the party knows it from the start. A place not known yet doesn't show;
it becomes known when the party enters its map, travels there, opens the world map there or a script
says so (`know_place`, [Scripting](08-scripting.md#world-maps-and-travel)). *Where it leads*: the *Map*
and the *Spawn* point travellers arrive at (*Open its map* goes there). *On the picture*: its point
(what dragging changes). *Passage and hire*: the vehicles sold there for a journey (*Mounts and
vehicles* below). Its *Id* changes with its routes and passages, but not while a World exit zone, an
action or a script names the place: change those first (the field says which).

A **route's** form: the places it joins (*From*, *To*: it is travelled both ways), its *Time* in
*Hours* or *Days*, its *Terrain* (shown, e.g. "road", "forest track"; it picks the battle map of an
encounter), the vehicles' kinds that may travel it and what it *Needs* (a flag set, an item in the
bag, and the *Text* said when that is missing: "The ferry runs again once the harbourmaster is
paid."; without one: "You need …" or "The way is closed."), its *Encounters* and *Events on the way*
(below) and its points (what drawing and dragging change; none = a straight line).
*Where it arrives* (since 0.43): for each of its two places the route's own arrival point, a *Spawn point* on the place's map or on another *Map*, for a
way that doesn't end where the place's others do: the road comes in at the gate, the ship lands at the quay, a boat at a jetty. Empty = the place's own
(*Where it leads*). The example's Brindle Cove: its place leads inside the West Gate, the sea lane arrives at the Long Quay, the brook at the fishers' jetty.
Where a journey starts is free already: a *World exit* zone or a captain's talk stands anywhere on any map.

![Drawing a route: from the Whisperwood through two points towards a new place, the route dashed while it is drawn](../images/editor-world-map-route.webp)

The project check (*Check the project*) says what a drawn world map gets wrong besides what it
already checked (a place leading to no map, a route to a place that isn't there, a vehicle that
doesn't exist): a place off the picture, two places on one spot, a route with only one end, two
places or routes with one id, and a place no route reaches that no World exit, action or script names
either (the party never gets there). The World view shows each world map as a card with its places,
first, beside the start map (*Tidy* puts it back there), with a line from each place to where the
party arrives on its map, and each World exit zone's way to the place it opens the world map at;
those lines show while the card or their map is under the pointer, or their place or way is picked,
so they don't cross the whole view. A click on a place says where it leads, a double click opens
that map, a click on the card opens the world map's tab.

Agents draw the same way with the agent server's `edit_world_map`
([AI agents](13-ai-agents.md)); the editor's commands `world.place_add`, `world.route_add`,
`world.point_move`… (the command palette) do each change by words.

### Encounters and events on the way

Since 0.38 a journey can be stopped on the way: by monsters (an **encounter**, fought on a battle
map) or by something that happens (an **event**, a common event or a script function).

**Encounters.** A route's *Encounters* list the monsters that may be met there (each a character
and how many of it at most, the same table as an [encounter zone's](04-objects-and-zones.md#zones),
and a *Difficulty*: *Fixed* takes the counts as they are, *Low*, *Moderate* and *High* pick a group within
the SRD 5.2.1's XP budget for the party's level and size, [Encounters](04-objects-and-zones.md#encounters)), how likely they are (*Chance*, in
percent) and per how many hours of the way (*Every*: 24 = a chance per day, 6 = per six hours; a
shorter road rolls its share of it, so a 25 % chance per day is about a 7 % chance on a six-hour
road). A route without monsters of its own takes those of its terrain (below). The dice are rolled
per stretch as the party walks, seeded like every other roll of the game.

**Terrains and their battle maps.** The world map's *Terrains and their battle maps* name, per
terrain (the routes' *Terrain*, e.g. "road"; an empty one is for every terrain without its own),
the **battle map** an encounter there is fought on, the *Spawn* point the party stands at (empty:
the map's first), the zone the monsters stand in (*Foes zone*, "foes" when empty) and the terrain's
own *Encounters*. A battle map is an ordinary map, small and open; give it a **World exit** zone
(its *World* may stay empty there): it is the party's way on and its way out.

When an encounter comes up, the journey stops ("An encounter on the way!"), the party is put on
the battle map with the monsters in their zone and the fight starts as an encounter zone's would.

![A wolf met on the coast road after the storm: the fight on the battle map The Wayside, between the meadow's fence and the beach](../images/game-road-encounter.webp)

- **Won:** when no monster is left (one that ran off is gone: since 0.45), the corpses can be looted first ("The way is clear: leave the battlefield to travel
  on."); walking into the World exit zone brings back the travel screen and the journey goes on
  from where it stopped, the clock on by the hours walked and the fight's time. A battle map
  without a World exit zone goes on at once. Another map entered from the battle map after the win (a
  ship's hold through a hatch) leaves the journey waiting: it goes on when the party is back and takes
  the way out.
- **Fled:** getting away in the fight, or stepping into the World exit zone while monsters still
  stand, takes the party back the way it came to the place it started from ("You flee back the way
  you came."), taking the hours it had walked. Nothing more happens on the way back.
- **Lost:** the party dies as in any fight.

A game is saved on the battle map when the party arrives (the autosave), before the fight starts: loaded, the fight starts
again with the monsters still standing and the journey can be finished. During a fight saving is
refused as always.

**Events on the way.** A route's *Events* happen on a journey along it, each with an id, *When* it
happens, what it runs (a *Common event* or a script *Function*, or both), its *Conditions* (as an
event's: a flag, a variable, an item…) and *Once* (only once in a game; otherwise once per
journey). *When* is one of:

- *At a share of the way*: `0.5` is halfway, whichever way the route is travelled.
- *After hours*: so many hours after setting out.
- *By chance*: a *Chance* in percent per *Every* hours, rolled as encounters are.

While the event runs the journey waits on the travel screen: its dialogs, questions and shops are
shown over it, and the journey goes on when they are closed (saving is refused meanwhile, as in any
running event). What the event changes takes effect then: script functions can delay the journey
(`journey_delay(hours)`: a storm, a broken wheel; the travel screen says "Delayed: 3 hours"), turn it
back (`journey_turn_back()`), make a place known (`know_place`) or end the journey at another place
(`journey_detour(place)`: the party goes there from where it stands, and the place becomes known);
`journey_to()` names where the journey ends ([Scripting](08-scripting.md#world-maps-and-travel)).

![The storm on the coast road: its question over the travel screen, the party's mark halfway down the road](../images/game-travel-event.webp)

The project check says what is missing: a terrain without a battle map, a battle map without the
party's spawn point or the monsters' zone (a warning when it is small or has no World exit), a route
with monsters but no battle map, an event that runs nothing or names a function the scripts lack.

`status` adds to `journey=` what stopped it (`stop=encounter fight=MAP:difficulty:budget[monsters]`,
`clear` once won; `stop=event:ID`), `delay=`, `back` and the chances rolled (`rolls=`), and prints
`road_encounters=` (`rolled`; autoplay `encounters always|never` forces or forbids them,
[Testing](17-testing.md)).

In the example the coast road to Brindle Cove has outlaws, wolves and giant rats on it (25 % a day,
*Low* for the party), fought on the battle map **The Wayside**, a stretch of road between a
meadow and the beach with a way out at each end; halfway down the road a storm comes in from the
sea (once a game, `scripts/roads.rhai`): the party waits it out (three hours later) or takes the
trail inland and ends in **the Wilds**, which then shows on the world map with a forest track from
the village.

### Mounts and vehicles

Since 0.38 a journey can be made on more than foot: on a horse, in a cart, a river boat, a ship.
**Vehicles** are definitions (the Project browser's *World* group, *Vehicles*) and live only on
world maps: they are never ridden on ordinary maps or in fights, and need no 3D model, only a
picture for the travel screen.

![A vehicle's form: the river boat, its kind, speed, price and picture](../images/editor-vehicle.webp)

- *Kind*: `land` (a horse, a cart), `river` (a boat), `sea` (a ship) or any word of your own. A
  route's *Who travels it* lists the kinds that can travel it (`foot` for walking); an empty list is
  a road: on foot and `land`. A sea route says `sea`; a river says `river` (and `foot` when a path
  runs beside it). A route nothing the party has can travel is closed: "Only by ship: you have no
  way to go there."
- *Speed*: the route's time is divided by it (2 = twice as fast as on foot). A route in days is
  still a journey of days, with the camps of a long journey.
- *Seats* (the party it carries: the hero and the companions) and *Load* (the pounds the hero may
  carry along); 0 is any. A way it can't carry is refused ("Too many for the rowing boat.").
- *Price* (in copper pieces): what a shop asks for it.
- *Picture* (a picture file): the party's mark on the travel screen while it travels with
  it, and where the vehicle waits.
- *Its own encounters* and *Its table*: monsters met on journeys made with it (pirates on a ship),
  rolled *Beside* the route's or *Instead* of them; fought on the battle map of the route's terrain.
- *Upkeep*: the money and items it costs a day, and whether it costs that *also while it waits*
  (below).

**Owning one.** The party owns vehicles as it owns items: bought in a shop (a shop's ware may be a
vehicle instead of an item: it costs the vehicle's *Price*, or the ware's own), given by an action
(*Give vehicle*, *Take vehicle*: [Events](07-events.md)) or a script (`give_vehicle`,
`take_vehicle`, `has_vehicle`, `vehicles()`, `vehicle_place`:
[Scripting](08-scripting.md#world-maps-and-travel)). A vehicle **stays where it was left**: one
bought or given on a map waits at that map's place, and a journey made with it leaves it where the
journey ended. The travel screen draws each one waiting at its place; the party can only take one
that waits where it is.

**Passage and hire.** A place's *Passage and hire sold here* lists the vehicles that take the party
from there for a fare, without owning them: a ship's passage, a horse hired at the stables. The
*Fare* is per hour of the route's own time (a day counts 24 hours; at least 1 cp), on the routes
named (empty: every route from the place its kind can travel). *Hired out* only changes the word
("Hire: Horse" instead of "Passage: Ship"): the horse goes back with its owner at the end of the
journey, and the party is on foot again.

**Sold by a person** (since 0.41). A captain or a ferryman can sell the passage in a dialog instead
of the travel screen: `passage_fare(world, place)` and `passage_hours(world, place)` read the fare
and the hours from the world map's own numbers (so the dialog never names a stale price), and
`travel_by(world, place, vehicle)` (the action *Open world map* with *Travel to* and *By*) starts
the journey with that vehicle: the fare is paid ("Paid …"), the vehicle's own encounters apply, and
it fades: the harbour goes black as the ship casts off, the travel screen shows the voyage, and at
its end the screen goes black before the place's map comes in. Every journey with a vehicle ends
with that fade. Too little money or no such passage: only the travel screen's message, nothing is
paid. The example's Brindle Cove sells the passage to Gull Isle so: Captain Isolde Varr on her
ship's deck, at the Long Quay (`captain_talk` in `scripts/harbour.rhai`), sets the ship's sail
(`emit("sail_set")`: the mast's own *Custom event* sets its state, so it needs no name and is nothing to click)
before it casts off and refuses whoever can't pay the fare.
On Gull Isle the ship rides at anchor off the south beach, on the isle's own map: her rowing boat on the sand takes the hero out to the deck
(`row_to_ship`: a fade, the boat on the beach hidden and the one alongside shown with `set_active`, a `teleport` to a spawn point on the deck), where the
captain sells the passage home the same way (`captain_isle_talk`) or has the hero rowed back to the beach. A hero without the fare is offered to work the passage
(`captain_work_answer`: the fare is given and paid at once by the same journey, and the flag `worked_passage` makes the harbour's *Map enter* script give one level of
exhaustion with `apply_condition("player", "exhaustion", 0)`).
Where the party lands in Brindle Cove is the world map's doing (*Where it arrives* below): the coast road at the West Gate, the ship at the Long Quay, a boat down the brook at the fishers' jetty.
The ship's own encounters are fought on the example's map `ship_deck` (the *Terrain* table's battle map for `sea`): a cog
walked on at sea, lit as outdoors (day and night, deck lanterns), with a hatch to its hold `cog_hold`; how it is built:
[Maps › Ships](03-maps.md#ships).

**Choosing the way.** When there is more than walking, the travel screen lists the ways to the
place picked under it: *On foot*, *Yours: …* (each vehicle waiting here), *Hire: …* and
*Passage: …*, each with its hours and what it costs; a way that can't be taken says why. **Tab**
(next tab) or a click picks one; the route's hours, its line on the map and the *Travel* button
follow the way picked. Two places may be joined by more than one route (a road and a river): the
way's kind picks the route. The fare and the upkeep are paid when the party sets out ("Paid 2 sp").

![The travel screen with the horse hired: the coast road four hours instead of six](../images/game-travel-vehicle.webp)

**Upkeep.** With *Upkeep of vehicles* on (*Rules* page of the settings; off by default), a vehicle's
*Upkeep* is paid for each day begun on a journey with it, up front; with *Also while it waits* each
vehicle the party owns also costs its upkeep at each midnight where it waits. What can't be paid
while it waits is owed ("Upkeep unpaid: Rowing boat at Emberbrook (owed)") and is paid with the
next journey made with it, which waits until the party can pay all of it ("Upkeep: 6 cp. You can't
pay it."). Items count from the hero's bag.

`status` prints `vehicles=` (the party's vehicles and where they wait, `boat@region/village`, with
`:owed=2` days owed) and `upkeep=` (`off`, or `on,paid=N`: the copper paid for upkeep in this game);
`travel=` adds the way picked and its cost (`way=own:boat cost=0 ways=foot,own:boat,passage:ship`),
`journey=` the vehicle (`vehicle=horse(passage) paid=200`). Autoplay picks a way with `travelclick
way:ID` ([Testing](17-testing.md)).

The project check says what is wrong: a place selling passage on a route it doesn't have or that
doesn't leave it, passage on a vehicle no route from the place takes, a vehicle without a picture,
speed or kind, a shop's ware or a passage naming a vehicle that doesn't exist. A sea route without
any ship is no problem: the story may bring one.

In the example the village hires out a **horse** (the coast road to Brindle Cove in four hours instead
of six, for 25 cp an hour of the road), Finn the fisher sells a **rowing boat** at his stall (50 gp;
the **brook** takes it from the village down to the harbour in three hours, and back up), and at
Brindle Cove the **ship** sails for **Gull Isle**, out at sea and reached by no other way (50 cp an
hour, the same back from the isle's pier). On the isle Maren, an old herb woman, lives alone beside
the last captain's chest. The ship has its own table: outlaws boarding as pirates and rats from the
hold, met on its deck (the battle map *Ship deck*, the world map's terrain "sea"). The vehicles
are in the starter library, their pictures placeholders drawn in the world map's ink; upkeep is
off in the example (the horse costs 5 cp a day, the boat 2 cp for its mooring, when it is on).

## Friendship and gifts

Villagers like the player more for a chat each day and for gifts. Friendship is the variable
`friend_<name>` of a placed character (0 to 100 points; `friend_tomas` for *tomas*), and the
journal's **People** page shows everyone with friendship points in ten hearts (half hearts from
five points), friendliest first. Any event or script can raise it (`add_var("friend_tomas", 10)`
for a quest well done) or check it in conditions.

The starter library's villagers (and the example's) come with friendship as content:

- **A chat a day**: the first time each day the player talks to them, +2.
- **Gifts**: use an item on them (the action bar's *Use* or the inventory while facing them): a gift they
  love +15, like +8, anything else +3, a gift they dislike -8, each with a reply and an emotion.
  One gift a day: a second one is handed back.
- **A hand in their pocket** (since 0.45): who catches it ([Picking pockets](#picking-pockets)) likes the player less, -15 and
  never under 0, and says so. Only the one whose pocket it was: who looks on doesn't count. A pocket picked unnoticed costs nothing.
- **Five hearts**: they give the player something once ("You're a true friend...").
- **Friends' prices** (the example only): merchants who count the player a friend sell 10 %
  cheaper and pay 10 % more, through the `buy` and `sell` [script hooks](08-scripting.md#script-hooks).

What each villager loves, likes, dislikes and gives back is one list in the script function
`friend_tastes()` (by their names on the map); the villager definitions' *Interact* and *Use item*
triggers run `friend_chat()` and `give_gift()`, their *Pocket: caught* trigger `pocket_caught()`. Characters not in the list take no gifts (their
*Use item* trigger's condition, `friend_takes_gifts()`, says no, so the item isn't used up), and one of them who catches a hand
only says the game's own line. The
scripts use `used_item()`, `self_name()` and `is_consumable(item)`
([Scripting](08-scripting.md)).

## Quests, journal, bestiary and dialog log

The **journal** (J) is a sheet of parchment written in ink, like the map screen (since 0.37): the
paper, the inks and the lettering are the UI skin's map look and the *Map lettering* font
([Definitions › UI skins](05-database.md#ui-skins); without them the game's own parchment, sepia and
red inks and IM FELL English Italic). Its pages are named along its top, the open one in red ink and
underlined; a click on a name, Tab or Left / Right switch them:

![The journal's bestiary page: the wolf drawn in ink in its frame, its numbers in a ruled table](../images/journal-bestiary.webp)

- **Quests**: active quests (newest first) and finished ones (faded; failed and cancelled ones in red ink; a
  **cancelled** one, since 0.46, says why, e.g. that its giver is dead), with
  who gave them, the description, the rewards and the objectives reached so far, each with a ruled
  box (ticked when done, crossed when failed) ([Definitions › Quests](05-database.md#quests)).
- **Bestiary**: every kind of character the player has defeated and how many; the chosen one's page
  has its name, the definition's *Description*, an **ink sketch** of it in a frame, its numbers in a
  ruled table beside it (armour class, hit points, speed, challenge, size, defeated; for a
  character without an SRD stat block its health, damage, defence and experience), its six
  abilities in a ruled row, and its attacks, traits and drops. The sketch is drawn by the game
  from the character's own 3D model the first time its page is shown: its idle pose rendered
  larger than the game draws it, an animal from its side (head to the left, wings and tail in
  view), an upright figure three quarters from the front, with what it holds and wears; then an
  outline, lines where one part stands in front of another and between its colour areas (not
  the stripes and spots of a patterned hide: those are its texture, not its form), the small dark
  marks of a face (eyes, brows, a mouth, nostrils), and hatching in its shadows, in ink only. It
  is fitted to the frame by what it draws (shrunk when larger, at most five times the size the
  game draws it, so a rat stays smaller than a dragon; but even the smallest, a bat or an imp,
  fills at least about 60 % of the frame), standing on a dashed ground line. The *Defeated count* condition and
  `defeated_count("giant-rat")` make "defeat ten giant rats" quests without a script.
- **Dialogs**: the last 1000 lines of every conversation, with the options the player picked (in
  red ink), so nothing said is lost.
- **People**: the characters the player is friends with, each with their portrait in a small frame
  (tinted like an old drawing; found on the current map, else on the project's other maps by their
  name there; nobody found: the name's first letter) and ten hearts in red ink
  ([Friendship and gifts](#friendship-and-gifts)).
- **Rolls**: the last checks, saving throws and dice rolls as ruled lines (failures in red ink).

### Quest markers

A quest stage that leads somewhere (*Story › Quests*, *leads to*) shows the way while it is
current, for every active quest:

- a golden marker bobs over the target (a character's head, a prop, the middle of a zone) when it
  is on screen, and an arrow at the screen's edge points to it when it isn't;
- a target on another map is shown at the exit leading there (a door, a map transition or a map
  edge) on the current map;
- the map screen (M) pins the same spots with the quest's title.

A step that waits for a talk with someone marks that character when it is on the map, but while
the player still has to fetch or make something first (the flour, the festival loaf) the marker
points there instead. A target two or more maps away is shown at the exit on the way to it (from
the bakery, the door to the village for the forest's cart). A character with a quest to offer
right now has a golden **!** over its head (talking to it offers the quest).

Players switch them off in *Options › Gameplay › Quest markers*; they are part of the interface and go with it when it is hidden (H, a script's `hide_ui()`, a cut-scene). In the example every quest stage with one place
to go has a marker: the chest in the elder's house, the shrine, the rat den, Tilda, the mill's cat,
the raided cart, Bram, Wren, Pip, Brom, Halvar's locket and the elven herbalist in the Wilds.

## Achievements

*Story › Achievements*: a name, description, icon, *Hidden* (shown as "???" until unlocked) and
the conditions that unlock it, checked twice a second while playing (quests, flags, variables,
defeated counts, level, items, a script…). Achievements without conditions are unlocked by the
**Unlock achievement** action or `unlock_achievement(id)`. An unlock shows a toast (once an open window or menu is closed).

Achievements belong to the **player, not to a save game**: they are kept next to the game's settings
and listed on the **Achievements** page of the title and pause menus ("N of M unlocked", the date of
each, *Reset achievements*).

## Map changes

Going to another map (a door, a map's edge, a portal, *Teleport*) fades the screen to black and
in again on the new map; what the new map needs (its ground, its models) is made ready during the
fade-out, and the screen stays black up to a second longer when that isn't done yet. When it stays
black longer than half a second, a small **sign** fades in on the black: the name of the map being
entered (its title, translated) and three dots lit in turn; it fades out with the black. The
*Look & feel* page's **Sign on a long map change** turns it off or sets after how many seconds of
black it shows (since 0.41). The HUD (the portrait, the clock and date, the action bar, the
buttons, the minimap) fades out with the screen and in again with the new map, so the black shows
nothing but the sign, and the minimap never the map being left (since 0.41; a fade a script makes
over the screen leaves the HUD as it is).

## Saving

- **Autosave** after every map change (once the new map's events are done), plus the *Autosave*
  action and `autosave()`.
- **Quick save / load**: F5 / F9. A save asked for while a loaded game fades in (or a new game
  fades to its first map) waits for the map and is written as it is entered *(since 0.36.2;
  before, it named no map and could not be loaded)*; *Save and exit* then quits once it is written.
- **Named saves** from the pause menu, each with a picture of the world, the map, the play time and
  its age.
- Save games keep the world: flags, variables, inventories, quests, every entity's state, containers,
  shops, dropped items, companions, explored areas, the time and the weather.

## Photo mode

P (or *Photo mode* in the pause menu) freezes the world and hides the HUD; the player moves the
camera, zooms (0.5× to 3×), may hide themselves and show another hour's light, and takes pictures
of the world alone (PNG, into the Pictures folder). The controls are in
the [Player's guide](15-players-guide.md#photo-mode). Not during cut-scenes, dialogs, open windows
or on the title screen.

## The map screen

M (or the map button) shows the current map drawn in ink on parchment (since 0.37): the ground,
buildings, walls and symbols for trees, rocks and the like, the player as a red pin, the active
quests as red flags with their titles, the doors and ways out named after the maps they lead to
(map settings, [Maps](03-maps.md)), the map's title in a cartouche and a compass rose. Under the
cartouche a **legend** (since 0.39) names the symbols this map shows where it is explored (trees,
conifers, bushes, rocks, wells, signposts, landmarks, graves, towers (round buildings too), windmills, campfires, market
stalls, caves), the player's pin and, when a quest leads somewhere here, its flag; it is left out
where it would crowd the map (a view too low or too narrow for it). Names keep off each other and
off the legend; one without room shows under the pointer. The game pauses meanwhile. Large maps
scroll and zoom; the map opens whole and as large as it fits on the sheet (a room large, a very large map at the smallest zoom, scrolling), its names small and kept off each other and off the roofs. On maps with **fog of war** only the explored
parts show, the rest is blank parchment ([Maps › Map screen and fog of
war](03-maps.md#map-screen-and-fog-of-war)).

The **minimap** (the starter library's *Minimap* plugin, or a script's `hud_minimap`) is the same
drawing, simplified for its size (thicker lines, no dotting, small things left out) in a frame of
paper: the map around the player, or a small map whole and as large as it fits. **N**, the
plugin's own key, hides and shows it (Options › Controls, under *Minimap*; kept in the save as the
flag `minimap_hidden`).

![The map screen](../images/game-map.webp)
