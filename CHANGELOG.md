# Changelog

All notable changes to R(ust)PG (formerly R(ust)PG2D, before that rust2d) (engine, game runner and editor). Versions follow
`MAJOR.MINOR.PATCH`; see AGENTS.md for how releases are made.

## Unreleased

### Added
- **Swallowed whole:** the giant frog, giant toad, behir, purple worm, remorhaz, tarrasque and kraken of the starter library swallow whom they hold in
  their grip ([Gameplay › Swallowed](Documentation/manual/09-gameplay.md#swallowed)). Whoever is inside is carried along, hurt by the acid, reached by
  nobody and reaches only the creature; it gets out when the creature dies or, hurt enough from inside, throws it up, by a teleport, or as the fight ends.
  The party's rows, the turn order and the log say so. A frog or toad with its mouth full doesn't bite. For creators: *Swallows whole* of a save action.
  A ghost is gone while its *Possession* holds somebody (*Gone while it holds one*).
- **Eight spells** in the starter library, as content: *Message*, *Animal Messenger*, *Hallucinatory Terrain*, *Creation*, *Dream*, *Legend
  Lore*, *Reincarnate* and *Project Image*, in thin versions ([what each does](Documentation/manual/19-srd-rules.md#the-15-spells-of-048)). The sorcerer's Draconic Spells now include *Legend Lore*.
- **Four more spells** in the starter library: *Phantom Steed*, *Meld into Stone*, *Gentle Repose* and *Imprisonment*
  ([what each does](Documentation/manual/19-srd-rules.md#the-15-spells-of-048)).
  - The spell part *No return* has *At once*: whoever fails the save is gone for good there and then.
  - The script function `keep_body(name, days)`: a dead party member's body keeps, and the time doesn't count for the magic that brings it back.
- **Stores of the party's:** a bag that lies on no map, opened from anywhere in a chest's window and saved with the game, with a limit of 1 to 64
  stacks: the script functions `open_store(name, title, slots)` and `has_store(name)`. `fetch_item(item)` brings a thing from wherever it lies, and
  `carried_items()`, `item_title(item)` and `item_weight(item)` tell what somebody carries. `status` prints `stores=`.
- **Three more spells** in the starter library, built on them: *Secret Chest* (a chest called with its replica), *Demiplane* (a room of the party's own)
  and *Instant Summons* (a marked thing comes to the hand when a sapphire is crushed)
  ([what each does](Documentation/manual/19-srd-rules.md#the-15-spells-of-048)): 304 of the SRD's 339.
- **Music of a world map:** a world map names its *Music* (*Sound* in its form): it fades in when the travel screen opens and plays through the
  journey. Leaving the screen without travelling brings back what played before; where the party arrives, the map's own music takes over.
  - A new piece in the starter library, *Beyond the Ancient Ridge* (`music_beyond_the_ancient_ridge`, 2:57, AI generated, CC0 1.0): the
    example plays it on the Emberbrook region's travel screen and names it in its credits.
- **What events did, in the Play tab:** the *Debug* panel lists the events of the running game with what each action changed (a flag from off to
  on, a variable, a quest's step, an item), marks the flags, variables and quests changed in the last seconds with the event that did it, and
  shows an event action by action, back and forward; a click goes to where the event is written. Five switches draw over the game: zones and
  events with their names, hitboxes and blocked tiles, use spots, the ways characters walk, sight and senses. For scripts: `playdebug`.
  Nothing of it is in a game played by itself or exported.
- **Castle ruins** in the starter library: 29 building props in each of two looks (grey ashlar with moss, sandstone): walls whole,
  overgrown, broken and low, corners, a window wall, a gate arch and a doorway walked through (two solid sides and a top that doesn't
  block), a chimney stump, a round tower and its stump, a stair (solid), pillars, rubble and fallen blocks; and the structures
  *Ruined gate*, *Ruined wall with tower* and *Ruined keep* in both looks; two grey pieces generated with Meshy, a headless knight's
  statue and a fallen king's head. The example has a ruined watchtower with the statue in the wilds.
- **A 3D model seen from every side:** the model workshop has a 3D view, drawn as the game draws the model: a drag turns it, one with the
  right or middle button moves it, the wheel zooms, *Centre on the bone* looks at the picked bone, *As the game sees it* goes back to the game's view. Its skeleton lies over it in the pose shown, a click picks the nearest bone and
  names it, and any clip the model's files hold (not only those its animations play) can be played, looped and stopped at a moment.
  For scripts: `model turn`, `zoom`, `pan`, `centre`, `bone`, `boneat`, `bones`, `clip`, `time`, `play`, `pause` and `loop`.
- **A prop's numbers dragged on its model:** a prop's workshop shows it from any side on a ground of tiles, with the hitbox's sides and corners, the use spot,
  the work spot, the light with its reach and glow, and the model's height as marks to drag, the same numbers beside the picture, and its states to step
  through. The anchor and the places a chest is used from are shown where the engine derives them. *In the game* goes back to the picture as it was; buildings open there. For scripts:
  `prop view any|game`, `turn`, `zoom`, `hitbox`, `usespot`, `workspot`, `light`, `anchor`, `height`, `state` and `drag`.
- **Clips made in the editor:** in the model workshop's 3D view *New clip* starts an animation from the standing pose and *Copy of …*
  from any clip of the model. A picked bone is turned and moved by a gimbal or by numbers, and *Key* keeps the pose at
  the playhead; a strip of time shows a row of keys for each bone, which are clicked, dragged and removed. *Save clip* writes it into one
  file beside the model (`models/<file>_made.glb`), a step of the history that *Undo* takes back, and *Plays* gives it to an animation of the
  game. The clips a model came with are never changed. For scripts: `model newclip`, `copyclip`, `editclip`, `deleteclip`, `pose`, `move`,
  `key`, `unkey`, `movekey`, `keyat`, `length`, `clipfps`, `plays`, `saveclip` and `discardclip`.
  - The **gimbal** on the picked bone: three rings turn it about its own X, Y or Z, three arrows move it along them, each with its letter; as large at every zoom, the
    angle or the way shown beside the pointer, finely with Shift, in steps with Ctrl. *Local* follows the bone's axes, *Parent* those of the bone it hangs on. Any bone can be
    moved now, not only the hips; a hand, a foot or a paw takes its limb along. Words: `model gimbal turn|move x|y|z AMOUNT`, `model axes local|parent`.
  - *Copy pose* takes a pose out of any clip shown, *Paste* sets it as keys, *Paste mirrored* with left and right changed over (a raised right arm
    is the same raised left arm, on people and animals); *Mirror the clip* does it to the whole clip. Words: `copypose`, `paste`, `pastemirrored`, `mirrorclip`.
  - *Undo* and *Redo* for single changes of a clip, also Ctrl+Z and Ctrl+Y while the pointer is over the 3D view (`model undo`, `model redo`).
  - A hand, a foot or a paw is dragged by the square on it and the two bones above it follow, elbow and knee bent the way they are; or its *Place* is
    typed in numbers. A whole drag is one step, one *Key* keeps the limb. Word: `model reach X Y Z`; for agents `reach` in `clip_key`.
  - AI agents make clips without a window: `clip_edit` (begin, copy, save, map, undo…) and `clip_key` (a pose for several bones at a moment, pasted, mirrored,
    moved, removed); `model_sheet` shows one clip at chosen moments from any side, saved or not, and `model_info` lists the bones.
  - **Keep as made:** the game turns the clips of people as a whole so that they face the front; one made in the editor is shown as it was made, and the
    animation that plays it keeps it so (a figure laid on its side stays as it was laid). A checkbox in the animation's row, off for all clips there were
    before: they look as they did. In the file `as_made: true` beside the clip; word: `model asmade ANIM on|off`.
  - *Holds* puts an item of the project into the figure's hand, on its arm or its back while a clip is made (word: `model holds ITEM`), and the agents' `model_sheet` shows
    a clip by its name with `weapon`, `offhand`, `back` and `worn` as it does an animation.
  - *Apply to all keys* gives what was changed at one moment to every key of the bone, as one step: for clips with a key in every frame. Word: `model keyall`; for agents `whole` in `clip_key`.
  - For agents `model_info` with `clip` and `at` says how every bone is turned and where hands, feet and hips are at that moment, and `clip_key` goes on from there with `turn_by`, `move_by` and `reach_by`.
  - The manual's *Making an animation* (chapter 6) goes through it step by step.
- **Clips carried over between different skeletons:** *Carry clips over…* in the model workshop gives a model clips of another one whose bones have other
  names and rest another way: a wolf's attack for a cow, a figure's walk for one from another program. Which bone is which is guessed (equal names, names alike,
  the shape of the skeletons) and shown as a table to correct by hand, beside both models in the same moment of the clip. The clips become the model's own made
  clips, one step of the history. Models drawn from one file share them: a clip that is there already is mapped, not written again. A table corrected by hand is kept in the editor's data of the project. For scripts: `model carryfrom`, `bonemap`, `carryclip`, `carryturn`, `carrytick`,
  `carryreplace`, `carryover`, `carryclose`; for agents the tool `carry_clips`. In the engine: `Model::clip_carried`.
  - The clips can also come from a model of the asset library, picked from cards with their pictures, or from a `.glb` file anywhere on the disk (a Mixamo or Meshy animation, with or
    without its figure): neither is taken into the project, only the clips carried over are. Words: `model carryfrom library ID`, `model carryfrom file PATH`; for agents `from_library` or
    `from_file` in place of `from`.
- **What this model still lacks:** the model workshop lists the animations this project asks of a figure's model and it hasn't got (the five every
  figure plays, those of the weapons its characters hold, their work, seats and beds) with who asks for each and what the game does meanwhile, and the bones held
  things hang on. *Make it* starts a new clip that the animation plays once it is saved, *Use …* and *Map a clip* give it one of the model's files,
  *Carry over…* opens other models' clips. For agents it is in `model_check`; words: `model lacks`, `make`, `carry`, and `lacks=` in the status.

- **Pieces moved on their bone:** a helmet, a beard or a cloak that doesn't sit right is put right in the piece's tab, on any figure it fits: the gimbal moves and turns it on its bone, *Moved*, *Turned*
  and *Size* take numbers, for every figure or for the one seen alone, *Reset* puts it back. The game and every picture draw it so in every clip, cloth swings on from there, and the piece's file stays as it is.
  In the file `part: (fitted: [(body, bone, offset, turn, scale)])`, nothing for a piece that sits as built. Words: `model fit body`, `move`, `turn`, `size`, `only`, `every`, `reset`; for agents
  `upsert_def` carries it, `model_info` says it and `model_sheet` shows it.
- **Builds made by hand:** in a figure's tab the picked bone has two bars across it, *W* for its width and *D* for its depth: dragged, or typed under *Proportions*, they make the flesh round that bone wider
  or narrower, the other side of the body with it (*Mirror to the other side*), the joints where they are, so every clip fits and what is worn follows. *Save as a new build…* makes a model of its own out
  of it on the same file; the pieces that fit the first fit it too, the character creator offers it where it offers the first (or not: *Offer it in the character creator*), and the first is left as it was. No format change (`bone_scales`). Words:
  `model build width`, `depth`, `mirror`, `reset`, `offer`, `leave`, `save`; for agents `model_info` says a figure's build.
- **The figure kit's models changed by hand:** in the tab of a figure or piece the kit's scripts made, *Made by the figure kit* says what was changed on it in the editor (clips, pieces moved on their bone,
  proportions), each with *Put back as built*. A rebuild of the kit keeps these changes, the files of made clips, and the builds saved as models of their own with their places in the races and the pieces;
  before, applying a build wrote every definition whole and dropped them. `scripts/art/kit/built.json` says what the kit built last, `byhand.py --list` what was changed since; `sync.py` lists it and stops
  when a build would lose some of it. Words: `model kit`, `model kit putback clips|fits|build`; for agents a line of `model_info`.
- **Balance**, a page of the editor (*World* in the Project browser): every fight of the game, by map and place, with its XP, its difficulty by the
  SRD 5.2.1's budget for the party and for a lone hero, and about how many rounds it takes. Placed foes near each other or beside an encounter zone
  count as one fight. A fight harder than what you call acceptable is marked *Too hard*, a click goes there. Two more tables compare the creatures
  (challenge, XP, hit points, armour class, damage a round, where they stand) and the items (price, weight, damage, armour class, rarity).
  Script word: `balance`.
  - A map can say the level the party is **meant** to have there (*Meant for level* in the map's settings, `party_level`); an encounter zone
    that says none of its own is rated by it. The example's Whisperwood says 1, the mine and its depths 2, the Wilds 3.
- **No creature lacks an animation:** every figure of the example and the starter library now has what the game asks of it. People stand ready
  with a bow or a spear and aim a crossbow level; orcs, goblins, trolls and brutes also sleep, mine and run; guards stand with their spears;
  cows butt and flinch; the mannequin, the bird and the dragon rigs have their fall. The clips were made and carried over in the editor
  (`models/*_made.glb`, library content). Every model drawn from a body's file has them (an outlaw, a farmer or an orc chief handed a spear stands
  with it upright too).

- **Who opens doors goes by Intelligence:** a creature with Intelligence 7 or more opens them, any other doesn't, in a fight, on the hunt, on a patrol and in
  the party ([Gameplay › Who opens doors](Documentation/manual/09-gameplay.md#who-opens-doors)): a goblin and a werewolf do, a wolf, a rat, a skeleton or an ogre
  doesn't, and a wolf that travels with you waits behind a shut door. Until now everyone on the hunt or on a route opened them.
- **Doors in a monster's way:** in a fight an enemy that knows of someone behind a shut door goes for it. One that opens doors opens it, a locked one with
  its key as its action, and attacks another locked one; a strong one (Strength 15 or more), an undead and a construct attack it; a wolf or a rat does nothing
  about it, as before. A short way round is walked instead, a chest or another thing is never attacked, nor a door that leads out of the map. A fight begins and
  goes on through such a door, where it ended before ("Your foes can't reach you."). It opens one door a turn.
- **The party opens and shuts doors in a fight:** E, a click or a right-click on a shut door opens it, a right-click on an open one shuts it, walking up to it
  first. One a turn is free, shared with drawing a weapon, the next takes the action. A locked one is unlocked and opened with its key, for the action; without the
  key it stays shut. Nobody shuts a door on someone standing in it. A companion the computer plays opens a door that keeps it from its foes. For scripts: `turn door X Y`.
- ***Mending* mends broken things:** a broken door beside the caster is whole, shut and usable again (its lock stays open).

### Changed
- **In a fight the screen shows what the one whose turn it is sees** ([Gameplay › Whose eyes](Documentation/manual/09-gameplay.md#whose-eyes-the-screen-shows)): the
  dark is lifted on the turn of one with darkvision and not on the others', and a blinded one's darkness is there on its own turn alone (a blinded or swallowed hero
  darkened every turn). On the foes' turns it stays as the one who acted last sees. For scripts: `eyes=` in `status`.
- A broken door is no longer marked as something to use; a script or event that shuts or locks one makes it a whole door again.
- **The example's old mine was drawn anew:** broad caves for a party of four (52 x 32 tiles in place of 28 x 20), with the crack now twelve
  tiles long, so those who can jump it have room to land beside each other, a plank bridge over it for those who cannot (followers walk, they do
  not jump), and a tunnel from the entrance hall to the chamber under the shaft. **Breaking:** a save made inside the old mine puts the party at its old coordinates.
- A model's check in the workshop is kept until its definition or one of its files changes, instead of being made again.
- The model check asks only figures for hands and for walk, idle, attack and hurt: a chest or a tree is no longer told that it lacks them.
- Pictures of a model on a coloured ground (`model_sheet`, the figure sheets) have smooth edges: a thin upright shaft no longer has gaps in it.

### Fixed
- **Pitch black props and walls beside a torch:** on a map without any light of its own (the old mine) whatever stood near a lamp that isn't among the
  eight nearest the middle of the view was drawn black on lit ground, and turned black or bright as the view moved. It is lit as the ground beside it now.
- **The walls inside a building in a fight** were cut away for the hero whoever's turn it was; they are now for the one whose eyes the screen shows
  ([Gameplay › Whose eyes](Documentation/manual/09-gameplay.md#whose-eyes-the-screen-shows)): the member whose turn it is.
- **A giant toad or frog with its mouth full** stood still until its catch was out: now only its Bite is shut. It goes for its other foes as ever,
  uses any other attack it has, and swallows nobody else meanwhile. Without another attack it makes an Unarmed Strike (SRD 5.2.1: any creature can), as
  a creature whose weapons are all thrown does.
- **Misty Step** (and what casts it, a goliath's *Cloud's Jaunt*) was possible while blinded; its text asks for a space the caster can see. It is refused now
  when the caster is blinded or the place lies in darkness or fog to them ("You can't see them"), in a fight and outside, and nothing is paid. *Dimension Door*
  needs no sight, as before. For creators: the spell part *Only at whom the caster sees* counts for a *Teleport*'s place too.
- **"A point you can see":** fifteen more spells asked for no sight and could be cast blinded: *Arcane Hand*, *Black Tentacles*, *Call Lightning*,
  *Conjure Animals*, *Conjure Fey*, *Earthquake*, *Faithful Hound*, *Floating Disk*, *Giant Insect*, *Guardian of Faith*, *Magic Circle*, *Major Image*,
  *Mass Cure Wounds*, *Meteor Swarm* and *Summon Dragon*. They are refused now as *Misty Step* is, in a fight and outside, and nothing is paid; the
  computer's casters don't pick them then. For creators: the new spell part *Only at a place the caster sees*. An opaque wall of magic (*Wall of Fire*) hides
  the place behind it, for *Misty Step* too.
- **A wall hides the place behind it:** *Misty Step* and those fifteen spells went through solid walls. A place with walls, rock, tall props or a shut door
  all the way between it and the caster is refused now ("You can't see them"), in a fight and outside, and nothing is paid; the squares shown for *Misty
  Step* leave such places out, and the computer's casters don't pick them. An open door, a counter or a fence hides nothing.
- **A party member raised on the map it died on, its body taken up before,** could not be hurt until the game was saved and loaded: its old figure still
  stood there unseen and took the damage. It is that figure again now.
- **Gnoll warriors break doors down:** too dull to open one, they left it alone. Fiends without wits attack a door in their way as undead and constructs do
  (in the starter library the lemure and the dretch too).
- *Message* and *Project Image* no longer open the innkeeper's shop from afar: she answers as the other merchants do. In the example, Hask of the Drowned Anchor sells no ale to a voice from afar.
- **The old mine:** the hidden pit lies one tile nearer the west wall, so the way north up the middle and the lane beside it are free.
- **Speed from a spell counts outside fights:** *Longstrider* and *Haste* did nothing for the hero and the members walking along while
  exploring; what a spell adds or takes counts now, for the whole party. A fight counts it once, as before.
- **A wall cast again where the caster's earlier one stands** left no wall at all when the spell needs no concentration; the new one stands now.
- **A long reach went through walls and shut doors:** a melee attack over two tiles or more (a glaive, a giant's arm), an opportunity attack and a readied
  one with it, now stop at what stops a shot; over a table or a fence they reach as before.
- **Someone pressed against a shut door or a thin wall when a fight began stood on both sides of it** and could walk on through it: they now begin on
  the tile beside it on their own side.
- **A hunter pressed against the wall or the door its prey was behind** when it noticed it from near: it goes round or, when it opens doors, through the door;
  without a way it stays where it is.
- **A door broken open could be shut again** (and then never broken any more): it stays open, E says "The door is broken."
- **Jumping pits and chasms in a fight:** the far side was within reach only from a spot already in line with the jump, on even ground, with the
  shortest walk to the edge being the run-up itself; from anywhere else (the crack in the old mine, with its rubble) the move said *Too far*. Now a move past the gap
  walks the run-up as part of the way, also a step back for it and over difficult ground, as long as the movement lasts. The tiles reached by a jump are green, the
  landings framed. Movement along the gap, or before an attack, no longer counts as a run-up, nobody jumps through a thin wall, and *Stay* also drops the attack or the
  picking up the move was for. Monsters jump by the same rules. For scripts: `turn reach X Y`.
- **Monsters plan their way over a gap:** until now a foe jumped a pit or a chasm only when one turn's move took it across, and a fight across a gap ended
  ("Your foes can't reach you.") although a foe could have jumped it. Now it walks to where its run-up begins and jumps on a later turn, the fight goes on while a foe can
  get across, and one that notices the party over such a gap begins a fight. A foe too weak for the jump, or too slow to make it in a turn, does as before.
- **A move past others costs what it says:** the reachable tiles counted an ally's space double, the walk paid the normal cost. By the SRD 5.2.1 an ally's space
  and a Tiny creature's cost nothing extra, another creature's that can be passed is difficult terrain, for the reach and the walk alike; an incapacitated foe can be passed too.
  A creature squeezed into a narrow opening, or with a part of its space on difficult ground, now also pays for it.
- **The marks of a move in the dark:** the reachable tiles, the jumps' landings, the way, a spell's area and the cursor in a fight, and outside fights the way of a click and the
  pointer's tile, were dimmed with the world and hardly seen in an unlit place. They are drawn over the darkness now, in their own colours; the world stays as dark as it was.
- **Whose turn it is in the dark:** the gold ring of the fighter whose turn it is keeps its colour in an unlit place too, so one sees where one's own figure stands. The other
  fighters' rings and all figures stay as dark as the place they are in.
- **A teleport into a zone counts as entering it:** a *Teleport* to a spawn point of the same map (an event, `teleport()`, a portal), a
  fall's landing, a fall into a chasm and the climb out of it now run the *Enter* events of the zones there and the *Leave* events of those left, as walking does, and
  a quest step that asks to reach the zone is done; a trap there springs. A portal, a drop or a way out one is put down in doesn't lead on. Events that
  teleport from zone to zone run each *Enter* and *Leave* once, never for ever. Arriving from another map and loading a save run no *Enter*, as before;
  a save loaded with a party member in front no longer runs the *Enter* of the zone that member stood in.
- A building too small for its room's wall (spoiled or hand-written data) no longer stops the game when its map is entered.
- **A clip made for one model is there for every model of the same file:** *Save clip* put the file of made clips (`models/<file>_made.glb`) only into the list of the
  model it was made on, so a guard and a farmer of one body didn't see each other's clips, and a clip of the same name was refused there without one to be seen. Now the save
  lists it on every model drawn from that model file, in the same step of the history. A model that has a clip of such a name from another file keeps its own and is left out, which the line at the bottom says.
  *Delete clip* is also refused while a model plays the clip that has it as a shared clip or through a rig template.
- **The editor's script says when a control is disabled:** `clickon` on a greyed-out control prints `"NAME" is disabled: not clicked` instead of the line of a click that did nothing.

## 0.46.0-alpha.1 — 2026-12-28

### Added
- **The example's elder can't die:** a hit that would drop Elder Rowan to 0 hit points leaves him alive; he is carried home,
  healed and no longer hostile, his quests stay open, and he takes up his day again the next morning (*Cannot die* and *Send home* below;
  the manual's *Someone who can't die*).
- **A third hand in a villager's pocket** also costs 5 standing with their faction (example and starter library).
- **Everyone can fight or flee:** every person of the starter library and the example has a stat block and hit points. A character's new
  field **When it turns hostile** says what it does then: *Fights*, *Flees* (off the map, back after eight hours of the world) or
  *Flees when hurt*. Villagers flee, smiths, priests and sailors flee when hurt, guards fight. Whoever is attacked calls those of
  its faction near who fight.
  - **A friend is attacked only on purpose:** the new key *Attack someone friendly* (T) asks first, and so does an attack or a
    spell's area in a fight that would hit one; *Leave it* is chosen already. No click and no companion does it by itself.
  - **A quest whose giver dies is cancelled:** the journal says why, and it can't be begun any more. A quest can be marked
    *Goes on when its giver dies*.
  - A pocket caught for the third time makes a villager of the starter library hostile for a day.
  - For creators: the event *Turns hostile*, the action *Turn hostile*, the quest action *cancel* and condition *cancelled*,
    `turn_hostile`, `calm_down`, `cancel_quest`, `quest_cancelled`; a new character starts with the commoner's stat block; the project check names every
    character without one. `status` prints `attack_ask=` and `turned=`, autoplay has `attackanswer`.
- **A foe can have a class:** a character who is no party member and has a **Class** and a **Level** (its definition's fields, until now
  only the party's) uses that class's features, and the fights' AI plays them as it plays a monster's actions: a rogue strikes from behind,
  dashes, disengages and hides as a bonus action; a cleric turns undead, heals with its Channel Divinity and casts. Its armour class, hit points
  and attacks stay its stat block's, its uses are full at every fight's start, and the fight's log names what it uses. The difficulty the
  editor says for an encounter counts the class (*250 XP, 200 of it as a Rogue of level 4*).
- **What happens around a creature:** death bursts, auras and stenches of the SRD 5.2.1 act.
  - The four mephits, the magmin and the balor burst when they die and hurt everyone near, their own friends too. Azer sentinels, balors, fire
    elementals, remorhazes and salamanders burn who is near as their turn ends. A ghast's and a hezrou's stench, a pit fiend's fear, a sea hag's looks,
    a chain devil's gaze and a gibbering mouther's babble take whoever starts a turn near. An aboleth's mucus keeps wounds open out of the water,
    a mouther's ground is hard to cross, a hobgoblin captain gives its allies heart.
  - Auras are drawn on the ground in fights, the log names what acts, the bestiary lists it under *Around it*. The computer keeps
    its creatures out of harmful ones. Villagers who stand by are spared.
  - A darkmantle's *Darkness Aura* and a tarrasque's *World-Shaking Movement* act too, and the tarrasque has its legendary actions.
  - For creators: a stat block's new list **Bursts and auras** (when it acts, and what it does like an action with a save); a save action's *Darkness
    that goes with it* and *Ends concentration*; a curse's *But heals in water*. `status` prints `auras=`.
- **The figures built again** (starter library and example): long skirts have whole legs under them, so a hem that rides up or a
  sitter's knee shows a leg that goes on; the belt is a band over the skirt; the cap of a cloak's shoulders moves with the arm.
- **Buildings that look built by hand:** walls lean and bulge, edges wave, ridges sag, and every placed building is one of
  its own: it looks the same each time it is drawn, and the same house on another place looks another. Walls are weathered
  (damp and green at the foot, dark under the eaves, streaks under windows, moss on roofs). *How uneven* 0 on a building
  keeps it straight.
- **Styles of buildings**, a new kind of definition (*World* › *Building styles*, `defs/building_styles.ron`): which
  pictures walls and roofs mix, an upper storey standing out on beams, timber frames, corner and foot stones, buttresses,
  bare places in the plaster, shutters, ivy, dormers, corner turrets, bay windows, porches, crooked chimneys. A building
  names its style (*Built as* above its picture in the workshop, or in its form) and can leave parts of it out; renames, the library, packs and the agents' tools know it.
  The starter library has two: *Crooked storeys* and *Heavy stone and timber*, and 30 new wall, roof, timber and detail
  pictures. In the example Emberbrook is built in the first, Brindle Cove in the second, with higher walls and upper storeys;
  the timber-framed rooms have crooked beams.
- **A building keeps the roof it names:** a style's roofs go to the buildings that name no roof picture; one that names one shows it
  whatever its style, weathered and uneven like the others. Red-roofed houses are red, the chapel and the temple have slate.
- **Signs and lamps hang on the wall as it stands:** on a house whose upper storey stands over the street a shop sign hangs from that storey's
  wall, not under it, and what hangs on a leaning or bulging wall stays on its face, in the game, on the editor's map and while placing.
- **One door for Halvar's house:** a locked door stood in the doorway of the stone house by Emberbrook's east gate and the house drew its
  own before it. The new library prop *Arched front door* covers the arched stone door houses draw, looks like it, and can be locked, picked and
  opened.
- **Scatter sets against walls:** a set with *Against walls* puts its things only at the foot of buildings' walls, doors
  left free (*Clutter before houses*, *Clutter before quay houses*), and a **Lean-to** to set beside a house.
- **Cloth that moves well:** robes, dresses and cloaks are simulated as whole sheets of cloth instead of a few loose chains.
  Legs stay inside a skirt, the cloth trails behind a walker, swings on after a stop, comes round late in a turn, flies in a wide blow, lies
  over a sitter's lap and on the ground, and stirs in the wind outdoors. Every long garment of the starter library has it, on every build; no model file changed.
  A skirt spans from leg to leg in a stride instead of dividing between the legs like trousers. A runner's elbows lift a cloak instead of
  coming through its shoulders, and one who bends to draw a bow no longer sits through the cloak's back.
  - **Figures move smoothly:** every figure is drawn between its 12 poses a second, and turns and changes of movement flow
    into each other instead of jumping.
  - For creators: a piece of their own takes part by bones named `Sway…` or by the new field **Hangs from** (the bone its cloth hangs
    from, for a file without such bones); **Moves as** chooses between a sheet and chains; a sheet without colliders uses the
    legs, arms and trunk. The model check says what it found. `status` prints `cloth=`.
- **Unknown fields are said:** a field the game doesn't know in `project.ron`, a definitions file or a map (a mistyped
  name, mostly) is a warning in the project check, with the name that may be meant: *items.ron, potion: unknown field
  `max_stak` (did you mean `max_stack`?)*. The agent server's tools name such fields in their reply. The game goes on
  ignoring them.
- **What the game doesn't play out says so:** some class features and racial traits are only told (Thieves' Cant,
  Cunning Strike, a goliath's Large Form). The character creator, the level-up window and the character sheet now say *Not played
  out by the game: for the story only.* with their text, in every built-in language, instead of a bare *(Text.)* or
  nothing; the level-up window also names a level's features of that kind. For creators: the field **Text only** of a
  class feature, a trait and a feat, and *(text only)* beside such a feature in a class's list.
- **A rogue's level 3 is played out** (SRD 5.2.1):
  - **Steady Aim**, a bonus action before moving: advantage on the next attack roll of the turn, no speed until it ends.
    Rogues played by the AI use it when they attack from where they stand.
  - The Thief's **Fast Hands**: *Fast Hands: Thieves' Tools* picks a lock or disarms a found trap in reach during a fight
    with the bonus action, and using an item or casting from a wand or staff takes the bonus action while it is free.
  - The Thief's **Second-Story Work**: climbs walls and out of chasms without a check, and jumps as far as Dexterity
    carries when that is higher than Strength.
  - For creators: the feature effects *Bonus utilize*, *Climb speed* and *Jump by dexterity*, and the class actions
    *Steady aim* and *Tools*, for any class, race, feat or item.
- **Events know who has a feature:** the condition **Has feature** and `has_feature(id)` ask whether the one who set the
  event off has a class feature or racial trait (*thieves-cant*); `has_feature(id, who)` asks for one of the party by name.
  In the example, a rogue who knows Thieves' Cant can put a question of their own to Hask, who
  pours at the Drowned Anchor.

- **The game says why:** what a game finds wrong while it runs (an event that names somebody who isn't there, a journey to an
  unknown world map, a picture that can't be read) was only printed on a terminal, which on Windows a game started by a
  click doesn't have. Now:
  - **Messages** on the Play tab's bar lists them beside the script errors, with the play time, how often each was said, and its place as a
    link: the script function, the character or prop whose event it was, or the map. One kind can be shown alone; the
    log of a game started with *Own window* can be read there too.
  - The game writes them into **`log.txt` beside its save games**, with its version, the graphics card and the message of a
    crash, begun anew at each start: the file to send along with a bug report. `RUSTPG_LOG=0` writes none, `RUSTPG_LOG=PATH`
    another file.
  - For automated runs: the autoplay's `said [KIND]` prints them, and `status` counts them (`said=events:2,travel:1`).
- **Figure cards say their id:** in the character workshop (*Change…*, *Start from…* and the asset library's characters) the
  id stands small under the name, as on the cards of a kind where several have one name: the bodies of the races are all called *Slim*, *Strong* or *Heavy*.
- **The editor runs scripts without a window:** `RUSTPG_OFFSCREEN=WxH` with `RUSTPG_STUDIO_SCRIPT` draws it off screen at
  that size, as the game has done since 0.37: no window opens and no display is needed.
- **Hours go by for a script:** `pass_time(hours)` and the action **Let time pass** let the world's time go by at once, half an hour
  too: everything that lasts runs down, where `set_hour` only turns the clock. The journeys by signpost of the example and the
  starter library use it.
- **Picking pockets:** E beside someone while sneaking asks whether to talk or to pick the pocket: Sleight of Hand against the
  other's passive Perception, for its coins or one thing it carries. One who catches the hand says so and is on guard; a
  villager of the starter library or the example likes the player less for it (15 points of friendship, the script function
  `pocket_caught()`), witnesses don't count. A Thief's *Fast Hands* does it in a fight with the bonus action. For
  creators: the events **Pocket picked** and **Pocket: caught** of a character, the action **Pick a pocket**, `pick_pocket(name)` and
  the class action *Pick pocket*.
- **The AI's rogues use thieves' tools:** a party member with Fast Hands disarms a found trap in reach, or picks the lock of the door
  that shuts it off from its foes, with a bonus action left at the end of its turn.
- **Killing costs standing:** when the party kills a character of a faction, the standing with that faction falls by 1, or by
  5 when another of the faction is near (12 tiles) and sees who did it; the fight log says so. Knocking out costs nothing. For
  creators: *Standing lost for an unseen kill* and *Standing lost for a witnessed kill* on the *World* page (0 = none).
  A faction with **Kills don't matter** (a tick in the factions' table; the example's wild beasts and monsters) loses none.
- **The caster chooses Polymorph's beast** for an ally and a foe too, not only for themselves; the AI's casters choose by
  themselves as before.
- **54 spells the starter library lacked** (289 of the SRD 5.2.1's 339; the example has them all): the utility cantrips from *Mage Hand* to *Thaumaturgy*, *Mending*
  (takes a rust monster's rust off), illusions and disguises, divinations that answer from what is on the map, *Arcane Lock*, *Blink*, *Etherealness*, *Geas*, *Maze*,
  *Modify Memory*, *Shapechange*, *True Polymorph*, *Wish* and more, each with an icon and a look of its own. What names one casts it now: monsters, always prepared
  spells, five warlock invocations and *Contact Patron*, traits of elves, gnomes and tieflings, and magic items such as the *Hat of Disguise* and the *Ring of Three Wishes*.
  What each does and why 50 are still left out: the manual's *SRD 5.2.1 rules*.
  - For creators: the spell part **Mend**, *Skill* and *DC* on **Repeat**, creature types on **Shape**; the buffs *Apart*, *Blinks*, *Harmless*, *Skill advantage*,
    *Check floor*, *Carries*, *Disguised*, *Truthful*, *Natural weapon*; the action **Use a thing from afar**; the script functions `near`, `use_thing`,
    `reveal_map`, `spell_dc`. A script's spell with a range in feet is aimed at a tile in a fight. Autoplay `turn class … mode N`.
- **Someone who can't die:** the new field **Cannot die** of a character: whatever would kill or fell it (a blow, *Power Word Kill*, six levels of
  exhaustion, a deadly chasm, a script's *Defeat enemies*) leaves it on 1 hit point and runs its new event **Would have died**. The question
  before attacking a friend says that it can't be killed, and nobody is asked whether to kill it or knock it out.
- **Send home:** the new action and `send_home(target, map, spot, #{ hour, heal, calm })` take a character out of a fight to a spot, a bed or a
  tile of any map, healed and calm, where it stays until an hour of the clock and then goes on with its day: the same character all the while. The
  elder of the example is built on both.
- **The bed says before that no long rest is possible:** within a day of the last one, a bed and *Make camp* name the hours until the next long rest
  and offer *Sleep anyway*, *Short rest* or *Not now*; before, eight hours passed for nothing. `hours_until_long_rest()` for scripts.
- **Doors sit in their walls:** a house's front door stood as a flat picture some way off an uneven wall. It is set into the wall now, with the
  wall's thickness round it and a threshold before it, and the library's *Arched front door* is as thin and sits in the same place.
- **The computer's casters help their side:** *Bless* as a fight begins, *Sanctuary* on an ally who is going down, *Invisibility* on one nearly beaten,
  *Hex* on the nearest foe. They break through a *Wall of Ice* that shuts them off.

- **Things burn:** a prop with object statistics made of cloth or wood (a crate, a chest) can be set on fire. It takes 1d4 fire damage a round, in a
  fight and outside one (every six seconds), until it breaks or somebody puts it out; flames stand on it and a save keeps it burning. A chest that burns down
  stands open like one that was smashed, with its things in it. A fire doesn't spread to other things or creatures by itself.
  - **What sets things alight:** a flask of alchemist's fire, a fire elemental's *Fire Aura*, and the spells whose SRD text says so: *Burning Hands*,
    *Delayed Blast Fireball*, *Fire Bolt*, *Fireball*, *Fire Storm*, *Flaming Sphere* and *Meteor Swarm* (which also damages every object in its area).
  - **What puts them out:** standing in water, the rain of *Create or Destroy Water*, *Sleet Storm* (both put out burning creatures too), *Help* aimed at the thing by who
    stands beside it (an action), and E outside a fight.
  - **Rain puts out fires** on creatures and things: where it rains, a fire burns for one round. Snow and fog don't, and no rain falls inside a building.
  - **Things can be attacked in a fight:** choose *Attack*, then the crate or the chest. A plain click never does it.
  - For creators: the weapon field **Bursts, saving throw**, the spell part **Ignites**, the action **Put out fires**, `douse(x, y, radius)`. `status` prints
    `burning=`; autoplay's `turn attack X Y` and `turn help X Y` go at things too.

### Fixed
- **A trap that fells someone starts no fight without enemies:** 0 hit points outside a fight (a trap, a fall, a poison, a burn) opened the
  party's turns, the whole fight's screen with nobody to fight. Whoever fell now rolls death saves where they lie, one a round, and the
  others stay free: with the hero down the nearest companion is walked, whoever stands beside the fallen gives first aid, any healing gets
  them up. Foes that come make it a fight. A chest whose trap felled the one who opened it stays shut.
- **A party member who opens a chest or a body gets its window** like the hero, with their own bag beside it; everything in it went into
  their bag at once.
- **The old mine: a way back over the shaft.** Past the shaft two veins and the pit's painted dark closed the way round, and the ledge was
  too short for a run-up. There is a tile more floor, and a way along the wall for who can't jump.
- **A click plans a jump over a pit** where the ground before it has room for the 10-foot run-up (it wanted a tile more), and a standing jump
  half as far where it hasn't. A run-up on foot counts up to the pit's edge.
- A class action or a trait that casts a spell with modes asks for the mode in a fight too.
- A monster whose only far-reaching spell takes a minute to cast (*Geas*) comes near instead of standing off for the whole fight.
- Sending a class, species, feat or item to the library takes along the script functions its actions, potions and mishaps call.
- **The fifteenth batch of SRD 5.2.1 mends:**
  - Undead of *Animate Dead* and *Create Undead* whose 24 hours end without *Keep control* turn on their maker and the maker's side instead of falling apart.
  - *Banishment* takes its target out of the world: nobody sees, reaches or strikes it until the spell ends, then it is back where it stood, or beside it. An
    aberration, celestial, elemental, fey or fiend banished for the whole minute does not come back; it counts as beaten.
  - *Hunter's Mark* moves to a new creature with a bonus action once its target has dropped to 0 hit points, without a slot, in the same turn too. Its caster has
    Advantage on finding the marked creature.
  - A *Ring of Invisibility* hides its wearer for as long as they like and a *Cloak of Invisibility* for an hour a charge, without concentration, through
    attacks and spells, until taken off or ended with a bonus action. *Dust of Disappearance* hides everyone within 10 ft for 2d4 minutes; whoever attacks or casts is seen again.
  - A spell is readied the way it is cast: not in *Silence* or an antimagic field, *Slow* can spoil it, and it ends the caster's own *Invisibility* and *Sanctuary*.
  - A foe with a class gives the experience the encounter's difficulty counts for it: its stat block's and that of a challenge rating of a quarter of its level.
  - *Burning* is a hazard: 1d4 fire damage at the start of each turn until the creature drops prone and rolls on the ground (an action, **Put out** in the fight's bar),
    or something douses it. Alchemist's fire, a fire elemental's *Burn* and *Fire Aura* and a magmin's touch set alight; the computer's creatures put themselves out when they are low.
  - A spell's bolt hurts when it lands: the number, the flash and the fall of its target came at the cast.
  - *Wall of Ice* is a wall of ice columns (the new prop *Ice Wall*), and a broken section is gone.
  - For creators: a spell's *Again* has *In the turn it fell already*, the spell part *No return*, the boons *Burning* and *Quarry*, and a magic item *Use lasts*, *Acts on everyone
    within*, *Charges a use spends*, *Used while worn* and *Ending it is free*.
  - In the starter library and the example: *Outlaw Cutpurse*, an outlaw with a rogue's class, one of the two at the raided flour cart in the forest.
- **The fourteenth batch of SRD 5.2.1 mends:**
  - *Sanctuary* asks for its Wisdom save when a damaging spell is cast at its bearer, not only at an attack (one save for the spell, however many darts; none
    for an area).
  - *Hex* can be laid on a new creature once its target has dropped to 0 hit points: a bonus action on a later turn, without a slot, the same ability,
    for the time it has left. The computer's casters do it too.
  - A spell that is readied counts as the turn's one spell slot and uses up its costly component, as when it is cast (the slot itself was spent already).
  - A *Potion of Invisibility* ends when its drinker attacks, deals damage or casts a spell.
  - The damage of a *Chromatic Orb*'s leap shows when the orb lands, not when it sets off.
  - For creators: a spell's *Again* has *Once its target is down*.
- **A bed declined is forgotten:** after *Not now* the next sleep an event starts was slept in that bed, for that bed's hours.
- **The editor sees a file written again at once:** pictures in lists and tabs, on the home screen and the world document, and a game's icon on the
  Publishing page were kept as they were when a program wrote the file a second time within the same moment.
- **The Play tab's panels keep to their columns:** with *Console*, *Script errors* and *Messages* open beside each other a heading was drawn over the
  console's hint.
- **The thirteenth batch of SRD 5.2.1 mends:**
  - *Animate Dead* and *Create Undead* cast again leave the earlier undead there: each obeys for 24 hours. *Keep control* renews that for up to four
    (three) of them instead of making new ones.
  - *Remove Curse* ends *Bestow Curse*, *Hex* and the curses of creatures' touches with all they brought. A lamia's *Corrupting Touch* charms and
    poisons for an hour; a rakshasa's and an incubus's touches spoil rests.
  - *Hex* asks for the ability whose checks it spoils.
  - A readied spell goes off in the way chosen when it was readied; wands, staffs and scrolls ask for it.
  - *Wall of Ice* is broken by spells too: an attack like *Fire Bolt* against its armor class, an area on every section it touches.
  - The window of a spell with several ways names the spell and asks what is chosen (*Command: What do you command?*), and *Command*'s words say what each does.
  - *Invisibility* and *Sanctuary* end when their bearer attacks, casts a spell or deals damage.
  - *Chromatic Orb* is seen flying, and so is each of its leaps.
  - For creators: *Hours* on a spell's *Summon* part, the part *Reassert*, *Acts* on *Ends*, **With it** and **No short rest** on a *Curse* boon.
- **A table goes on the tile right below the hero, and beside another table:** furniture as wide as its tile was refused there (*There's no
  room there.*), because touching counted as standing in the way.
- **A file changed twice within a moment is seen everywhere in the editor:** a map or a definitions file written again with as many bytes
  as before (within a second for the names offered while typing and the Problems list, within a few milliseconds for the project check, the
  warnings about unknown fields and what an agent is told of changes on disk) was taken for unchanged, so old names, old problems or no
  word of the change stayed until the next one.
- **Each thing placed on a map is one step of the history:** two things placed, or two zones drawn, within a second were one step, and one
  *Undo* took both away.
- **A room's south wall set to *Closed*** is closed with thick walls too; it kept its doorway.
- **What changes on disk while the editor reads the changes** is noticed at the next look instead of never.
- An area of 5 feet around a creature or a point reaches the tiles at its corners too: it left the four diagonal neighbours out.
- A creature killed on its own turn (by an opportunity attack, a burst) no longer holds the fight up: its turn is over.
- **A change made right after the project file was written always reaches it:** a file of the project written again with as
  many bytes within a few milliseconds of being unpacked or packed was taken for unchanged. So the copy of a project file
  could keep its original's id, and with it lose its play-tests' saved games when it was moved or renamed.
- **A disliked gift no longer hands out the five-hearts reward** (the starter library's and the example's `friend_add()`: when a
  script alone had raised a friendship past five hearts, the first gift, even a disliked one, gave the reward). Only a gain earns it now.
- **A long game takes less memory** (Linux): what a map's models and pictures had taken was not given back to the system
  whole when the map was left, so the game grew with every map change; in the example it now holds 300 to 500 MB less
  after half an hour. The editor gives such memory back the same way.
- **Spells last as long as the SRD 5.2.1 says:** every spell with a duration held a round too long in fights: *Shield* was
  still up in the turn after, *Moonbeam* shone eleven rounds. Rounds are now counted on the caster's turns: *Shield* ends
  as the caster's next turn begins, a minute is ten rounds, and what holds *until the end of your next turn* (*Color
  Spray*, *Guiding Bolt*) ends with that turn. Outside fights a minute was 65 seconds.
- **"Until the start" and "until the end" of a turn** (SRD 5.2.1): what a spell, a class feature or a monster does for one
  round now ends on the turn its text names.
  - *Ray of Frost*'s slowness, *Conjure Fey*'s fear and *Sunbeam*'s blindness (for a minute with a save each turn before) end
    as the caster's next turn begins.
  - *Stunning Strike* ends as the monk's next turn begins, and *Turn Undead* and *Abjure Foes* last ten of their user's turns;
    all held a round too long. *Intimidating Presence* frightens for a minute with a save at the end of each of the
    creature's turns, no longer for one turn, and frightens every foe within 30 feet instead of one.
  - A **rage** lasts until the end of the next turn, also without an attack in the turn it began in, and an attack in that
    turn keeps it going, and so do a saving throw it makes a foe roll and a bonus action (*Rage* used again, without spending
    a use); a turn without any ends it at once, not a round later.
  - The monsters' poisons, stuns and breaths (44 kinds: a ghoul's claw to the end of its victim's next turn, a wyvern's sting
    to the start of its own) likewise, also when the monster is dead.
  - *Ice Storm*'s hail is difficult terrain until the end of the caster's next turn.
  - For creators: **Until** (*Source start*, *Source end*, *Target start*, *Target end*) on a spell's condition and boon
    parts, a stat block's save actions and hit effects and the class effects *On hit save* and *Area save*. **Breaking:** a boon of one round on the caster itself now holds through its next turn unless it says *Source
    start*, as *Shield* does.
- **Failed saves do all they should, and end when they should** (SRD 5.2.1):
  - What monsters do without a time ended after a round: a behir's or constrictor snake's coils and a giant spider's web now
    hold until the target escapes, a harpy's song while she concentrates, an aboleth's domination until a save when hurt
    succeeds. A chuul's tentacles, a vrock's spores, a gorgon's and a couatl's effects and others have their minute, their
    repeated saves, their further conditions and their damage a turn.
  - **Second stages**: *Sleep Breath* incapacitates, then puts to sleep; *Paralyzing Breath* paralyzes; a gorgon's breath and a
    cockatrice's bite petrify; a homunculus's bite knocks out who fails by 5 or more.
  - *Turn Undead* also incapacitates and makes the undead walk away; it and *Abjure Foes* end when the target takes damage, and
    *Abjure Foes* reaches as many foes as the Charisma modifier. *Stunning Strike* slows who makes the save.
- **What ends an effect, and whom it takes** (SRD 5.2.1):
  - *Sleep* (from its first stage), *Hypnotic Pattern* and *Eyebite*'s sleep end when the target takes damage; another
    creature's action ends them too, a brass dragon's breath, a pseudodragon's sting, *Essence of Ether* and *Spider's Sting*
    as well: ***Help* on an ally shakes it awake**. Allies played by the AI and foes with some wits do it by themselves.
    *Hypnotic Pattern* also takes the speed.
  - *Flaming Sphere* lies on a tile, sheds light and burns who ends a turn within 5 feet of it; the bonus action rolls it up
    to 30 feet, into a creature's space. It was a bolt thrown again each turn.
  - *Flesh to Stone* and *Contagion* count three saves made or three failed; constructs always succeed against *Flesh to Stone*.
  - A **rage** ends at once when the barbarian is incapacitated or puts on heavy armor, and none begins in it. *Intimidating
    Presence* comes back for a use of *Rage*. Who is frightened by *Abjure Foes* does only one thing a turn: move, act or take a
    bonus action.
  - A basilisk's and a medusa's **Petrifying Gaze** (a bonus action) turns to stone; it was only told. A cloaker and a
    darkmantle blind until they are torn off; an otyugh's and a death dog's poison lasts beyond the fight until a save after a
    long rest; a phase spider's and a vampire familiar's venom paralyzes only whom the hit drops to 0 hit points, who is
    stable. They blinded, poisoned and paralyzed on every hit for a round or for good.
  - A salamander's coils burn too; what a water elemental, an invisible stalker or a gelatinous cube holds is hurt as the
    monster's turn begins. 74 monsters' grapples, holds and knock-downs take only creatures of the size their text names, and
    the chuul's, otyugh's, glabrezu's and kraken's further attacks only whom they grapple.
  - For creators: the spell parts **Ends** and **Spares**, *Repeat*'s count, a lasting area's *Acts at the end of a turn* and
    *Rolls*, the bane **One thing**, new fields of save actions, attack effects and **After**, and a class action's *Used up:
    paid from*.
- **Charges, rages and what is left of a hit** (SRD 5.2.1):
  - **A charge has to be run:** what 17 monsters' hits add after a straight move of 20 feet (10 for the Minotaur of Baphomet, 30
    for an allosaurus) came with every hit, or never. Now a boar, elk, goat, elephant, gorgon, mammoth, rhinoceros, triceratops, warhorse, minotaur
    and the others knock down, and deal their extra damage, only when they ran straight at their target in the same turn; an
    allosaurus then bites too. The AI runs a straight line where it can.
  - **No spells and no concentration while raging**: the rage ends the concentration, *Magic* is greyed (*No spells while
    raging*), scrolls, wands and reactions too. *Mindless Rage* keeps off charm and fear only while raging, and ends them as the rage
    begins (it always did). *Persistent Rage* gives the uses of *Rage* back at initiative, once per long rest, when half
    of them or more are spent.
  - ***Heat Metal*** asks for its Constitution save: who fails drops the metal weapon in its hand, or in metal armor keeps it and has
    the disadvantage; who makes it has none. A weapon on the ground is picked up by stepping there.
  - An attached **cloaker** takes half of what hurts it and its victim the same amount; an **otyugh**'s and a **death dog**'s
    poison lowers the hit point maximum by 1d10 at each long rest it lasts; ***Flesh to Stone*** held for its whole minute is for good
    (until *Greater Restoration*).
  - *Turn Undead* and *Abjure Foes* write each target's saving throw into the fight log.
  - For creators: *After a straight move of* and *Then makes the attack* of an attack's effects, *After a straight move of* and *Largest size* of its extra
    damage, *Failed then: off its maximum HP* and *Shares its damage* of **After**, the spell part **Then a save**, *Repeat*'s *Stays after
    the full duration*, a condition immunity *Only while raging*. A DC can be up to 99 in the forms (40 before).
- **Hit point maximums drop** (SRD 5.2.1), and the log counts what was taken:
  - A wraith's, a specter's and a wight's *Life Drain*, a vampire's and a vampire spawn's *Bite* (which also lacked its necrotic damage), a
    succubus's *Draining Kiss*, a clay golem's *Slam* and the spell ***Harm*** take off the hit point maximum what the target took of their
    damage; it was only told. It holds for everyone in the fight, is kept in a save, stands on the character sheet and beside the
    portrait (*MAX-7*), and comes back with a long rest or *Greater Restoration*. Whose maximum reaches 0 dies.
  - A mummy's and a mummy lord's *Rotting Fist* curses: no hit points come back, 3d6 come off the maximum every 24 hours, and a long
    rest doesn't give it back (a lord's victim gains nothing from the rest). *Remove Curse* ends it.
  - *Aura of Life* also keeps the maximum from being lowered. What can't regain hit points (*Chill Touch* too) regains none by rests and
    hit dice either.
  - The **fight log** says the damage that was taken, no longer what was rolled: after resistances and immunities, a cloaker's half (its
    victim's part has its own line), a script's change; what temporary hit points took of it stands beside it.
  - For creators: *Off the target's maximum HP* of a save action and of an attack's effect, the spell part **Lower max hp**, *Cure*'s *Gives
    back lowered maximum HP*, the boon *Max hp kept*, and what a **Curse** does (*What it does*).
- **A monster's turn holds what its Multiattack names** (SRD 5.2.1): two strikes and a *Bite* for a vampire, three *Rends* or two and a
  *Paralyzing Breath* for a silver dragon; an otyugh's *Tentacle Slam*, which isn't named, takes the whole action. Until now such an action
  came on top of the attacks or in the place of all that were left. A barbed devil, a clay golem, a medusa, a hydra and a roper make as
  many attacks as their texts say. For creators: *Multiattack's parts* of a stat block.
- **Charms and domination** (SRD 5.2.1): *Dominate Person*, *Dominate Beast* and *Dominate Monster* let the target save again whenever it is hurt;
  *Charm Person* and *Charm Monster* end when the caster's side hurts the target. All of them give advantage on the save in a fight with the
  caster, and *Person* means humanoids, *Beast* beasts.
- **Concentration ends with its last target:** when the only target of *Hold Person* saves, or the last of several is free or dead, the caster
  no longer concentrates on nothing (in a fight). A spell with an area, a light or a summoned creature goes on.
- **Damage temporary hit points take is damage taken** (SRD 5.2.1): a dominated creature saves again, a sleeper wakes, a charm that ends when
  hurt ends, *Hellish Rebuke* and *Fire Shield* answer, *Vampiric Touch* heals. Outside a fight too.
- **One more creature for a higher slot:** *Charm Person*, *Command*, *Enhance Ability*, *Fly*, *Freedom of Movement*, *Invisibility*, *Jump*,
  *Longstrider* and *Spider Climb*. Outside a fight a spell on several takes the nearest of the party (*Bless* and *Heroism* too).
- **What monsters do besides striking** (SRD 5.2.1): a roper seizes with its *Tentacles* from 60 feet, *Reels* in and bites; copper dragons'
  ***Slowing Breath*** and gold dragons' ***Weakening Breath***; a clay golem's ***Hasten*** with a third strike; a vampire's legendary
  ***Beguile***. A legendary action its text allows once is taken once a round. Among attacks as good as each other the dice choose: the
  tarrasque uses its *Claw* too.
  - Spells of monsters are cast at the level their text says: an ancient red dragon's *Fireball* at 6, a lich's at 5, an archmage's *Cone of
    Cold* at 9 and 16 more; the ancient black dragon has its *Vitriolic Sphere*.
  - For creators: *Without a saving throw*, *Pulls the target closer*, *As often as it likes*, *Dash and Disengage for itself* and *Attacks more this turn* of
    a save action, *More banes* of what comes *After*, *Creatures it holds at once* of a grapple, *Once until its next turn* of a legendary action, the banes *No reactions* and *One
    action*; the rows of *Multiattack's parts* read *2 x Grave Strike*, *or: 2 x Longbow*.
- **Line breaths are lines** (SRD 5.2.1): the acid, lightning and fire breaths of the black, blue, brass, bronze and copper dragons and of
  the behir hit one creature beside them; now they cover their 15 to 120 feet, 10 feet wide where the text says so. The AI turns a line
  to catch the most foes; what a big creature breathes starts at the edge of its space, and the tiles stay marked for a moment. A djinni's
  *Whirlwind*, a giant ape's *Boulder Toss* and a storm giant's *Lightning Storm* have the area of their text too, as have *Gust of
  Wind*, *Flame Strike*, *Sleet Storm*, *Fire Storm* and *Storm of Vengeance*. For creators: the *Width* of a line.
- **Whom spells take** (SRD 5.2.1): *Hold Person* and *Calm Emotions* work on humanoids only; *Aid* takes three creatures, *Feather Fall* five,
  *Beacon of Hope*, *Holy Aura* and others everyone in range; *Slow*, *Sleep*, *Weird* and *Mass Cure Wounds* those of the caster's choice in their
  area; *Mass Heal* divides its 700 hit points and cures the healed. A kraken flings only whom it has grappled. For creators: a count of 0 of
  *Targets*, *Divided among them* of *Heal*.
- ***Slow* by its whole text:** half the speed, 2 less on AC and Dexterity saves, no reactions, an action or a bonus action, one attack, and
  a spell with gestures fails one time in four. For creators: the buffs *Save bonus*, *One attack* and *Somatic fails*.
- **Spells on empty ground:** what stays at a place (*Web*, *Entangle*, *Fog Cloud*, *Moonbeam*…) is cast where nobody stands. *Wall of Fire*,
  *Wall of Thorns*, *Blade Barrier* and *Wind Wall* stand across the aimed place instead of running from the caster, *Wall of Ice* is a wall, and
  a wall's line is shown while it is aimed; *Guardian of Faith* stays and strikes the foes that come near.
- **Whom a monster's action takes, and what it does** (SRD 5.2.1): the sphinxes' Roars, a rakshasa's *Baleful Command* and a planetar's *Holy
  Burst* take the monster's enemies alone, a harpy's song only humanoids and giants, a lich's *Disrupt Life* no undead, a vrock's screech no
  demons. A silver dragon's *Cold Gale* and a bronze dragon's *Repulsion Breath* push, a kraken throws whom it holds up to 60 feet and hurts whoever
  they come down on, a djinni's *Whirlwind* and a shambling mound's *Engulf* hurt from the target's next turn on, a solar's *Slaying Bow* deals its
  radiant damage too, and only a Large or smaller creature falls under a giant ape's
  boulder. Whoever saved against a mummy's glare, a ghost's visage or a harpy's song is immune to it. The cloaker's *Moan*, the half-dragon's *Dragon's Breath*
  (fire) and the nalfeshnee's *Horror Nimbus* are used in fights. For creators: *Only its enemies*, *Only creature types*, *Not on creature types*,
  *Pushes the target away*, *Condition and push up to size*, *Immune after a save* and *Throws whom it holds* of a save action.
- **More spells by their whole text** (SRD 5.2.1): *Confusion* rolls its d10 each turn; *Aid* and *Heroes' Feast* raise the hit point maximum;
  *Prayer of Healing* gives a short rest's benefits, once until the next long rest; *Entangle*, *Web*, *Black Tentacles* and *Ensnaring Strike* hold
  until a Strength (Athletics) check breaks free; *Moonbeam* and *Gust of Wind* are moved on later turns, *Cloudkill* and *Incendiary Cloud*
  drift; nobody sees through *Wall of Fire*, *Wall of Thorns* and *Prismatic Wall*; *Wall of Fire* and *Freezing Sphere* hurt more and *Fog Cloud* and
  *Confusion* reach farther from a higher slot; *Guardian of Faith* is gone after 60 damage; *Weird* hurts each turn; *Calm Emotions* and *Gust of
  Wind* ask for their save; *Hypnotic Pattern* does nothing to who can't see it; *Chain Lightning* leaps within 30 feet of its first target;
  a plant always fails against *Blight*, a construct has disadvantage against *Shatter*. Areas whose text says *ends its turn there* act then, not as
  a turn starts. For creators: the parts *Area grows*, *Raise max HP*, *Short rest*, *Save of*, *Escape*, *Willing*, *Seen* and *Near first*, the
  buffs *More max HP* and *Confused*, and more of *Repeat* and *Lasting area*.
- **A road fight is won when the last foe ran away:** one that got away still counted, so "The way is clear" never came and the World exit turned
  the party back.
- **The computer's healers go to whoever is down:** a party member it plays, or a monster, casts *Healing Word* at once, walks up to an ally at 0 hit points
  it can touch this turn with *Cure Wounds*, and else makes them stable with *Spare the Dying*. It left them lying when no healing reached from where it stood.
- **"A creature you can see" holds for players too** (SRD 5.2.1): 52 spells refuse a target the caster can't see ("You can't see them") and leave such ones out
  of their areas. *Entangle* no longer catches its own caster, and *Warding Bond* isn't cast on oneself.
- **Pushed into an area is entering it** (SRD 5.2.1): pushed, pulled, thrown, dragged or teleported into *Wall of Fire*, *Moonbeam* or *Web*, a creature
  is struck as if it had walked in, once a turn; not by what says *moves into* (*Spike Growth*).
- **What a higher slot gives** (SRD 5.2.1): *Hex*, *Hunter's Mark*, *Dominate Beast*, *Person* and *Monster*, *Bestow Curse*, *Mass Suggestion* and *Magic Circle*
  last longer, *Magic Weapon* gives +2 and +3, *Conjure Minor Elementals* 1d8 more a level, *Animate Dead* and *Create Undead* raise more.
- **Aid goes to those who lack it**, says no line for nothing, and a weaker casting takes nothing from a stronger one.
- **Four monsters by their whole text** (SRD 5.2.1): a chain devil's chain pulls only a Large or smaller creature, a bulette's leap pushes who saved 5 feet, a
  solar's *Slaying Bow* kills at 100 hit points or fewer, and a sea hag's *Death Glare*, on frightened creatures only, brings one with 20 or fewer to 0. For
  creators: *Pull and push up to size*, *Pushes on a successful save*, *Kills at (hit points)*, *To 0 hit points instead of dead*, the spell parts *Only at whom
  the caster sees*, *Not on the caster* and *Lasts longer from a higher slot*, *Dice by slot level* of a buff and *Acts on whoever comes in* of a lasting area.
- **Areas on empty ground** (SRD 5.2.1): *Fireball* and its kind can be cast where nobody stands, as the rules allow. The computer's casters never waste one so.
- **Spells with a choice have it whole** (SRD 5.2.1): *Command*'s five words, *Arcane Hand*'s five uses, *Bestow Curse*'s curses, the undead of *Animate Dead* and
  *Create Undead*, *Calm Emotions*' indifference; the window *Which way?* asks. *Chromatic Orb* leaps, *Acid Arrow* and *Vitriolic Sphere* burn once more,
  a *Wall of Ice* can be broken and leaves frigid air, *Spare the Dying* reaches further from level 5, 11 and 17.
- **Spirit Guardians act on those they come over**, once a turn, not only on those who walk in.
- **Hellish Rebuke answers spells and breaths too**, not only attacks.
- **The computer's healer takes the cheaper slot** when two spells would bring a fallen ally back this turn.
- **A spell let through by Counterspell keeps its choice:** all of its modes happened at once.
- **Monsters that do more of their texts** (SRD 5.2.1): legendary actions of the dragons, the lich and the mummy lord cast their spells (28), *Divine Aid* is a bonus
  action with shared uses (priests, couatl, deva, planetar, solar), a rust monster's *Antennae* eat armor and weapons, a sphinx's *Weight of Years*, a
  kraken's *Toxic Ink* and *Storm Bolt*, a djinni's whirlwind that wanders and carries its victims, a bulette that lands where it leaps, a brass dragon's
  *Scorching Sands* that slow and a copper dragon's *Giggling Magic*; the giant owl, the planetar and the priest acolyte have the spells of their blocks.
- **Only those still left strike at a leaving:** a creature that one opportunity attack put down got the next foe's too, and died twice for a quest's count.
- **Long effects say hours and minutes:** *Aid*'s badge read `AID 28800`, now `AID 8h`.
- **No badge reads like an ability:** *Confusion*'s said `CON`, now `CNF`; two of the translations' too (Spanish and Portuguese `DES`, German `GES`).
- **The fight log says who saved** against a spell that only gives an effect (*Slow*, *Bane*) or only pushes.
- **The editor's map shows a changed building at once:** the agent server's pictures and the map view kept the old one until the editor was
  started again.
- **Windows under the eaves:** the upper windows of the Drowned Anchor, the chandlery, the cream town house, the villa and the lighthouse in
  Brindle Cove (and the library's brick shop) sit in the wall; the roof cut them.
- **Damage of two types is one hit:** a *Flame Strike* on somebody lying at 0 hit points is one failed death save, and one save for
  concentration, not two. The log says the sum.
- ***Superior Hunter's Defense*** gives resistance to a type of the damage until the end of the turn, instead of halving one hit.
- **Bites, kisses and half a hit** (SRD 5.2.1):
  - A vampire's and a vampire spawn's ***Bite*** takes only a target that is grappled, restrained, incapacitated or willing, and gives the
    vampire the necrotic damage taken as hit points; it bit anyone and regained nothing. The AI's vampires grapple first.
  - A succubus's ***Draining Kiss*** takes only whom she charmed herself, and she casts her *Charm* (*Dominate Person*, at will) for it.
  - A **vampire's *Charm*** acts: *Charm Person* for 24 hours as its Bonus Action, after which its target is willing to be bitten; the bite
    doesn't end it. In bat form it flies to whom it can bite instead of standing still.
  - ***Uncanny Dodge*** halves the whole hit, not only the weapon's own damage, and works against a spell's attack roll too.
  - A hit that does no damage to someone lying at 0 hit points (immune, resisted to nothing) is no failed death save. Temporary
    hit points of someone lying there are lost first.
  - The AI's monsters that concentrate on their only spell come near to fight instead of staying at its range.
  - For creators: *Only on a target that is* and *Regains the damage taken of type* of a save action.
- **`turn attack` says why not:** the autoplay's command answered `ok` when the action was used already.
- **Spells that act as they are cast:** *Sunbeam*, *Call Lightning* and *Heat Metal* did nothing in the turn they were cast.
- **What spells do for a round:** *Heat Metal*'s disadvantage, *Power Word Stun* (more than 150 hit points: no speed instead of
  stunned) and *Flesh to Stone* and *Ray of Enfeeblement* on a successful save, *Vicious Mockery*'s disadvantage on the next
  attack only, *Shocking Grasp*'s ban on opportunity attacks, *Starry Wisp*, *Faerie Fire* and *Shining Smite* against the
  invisible. For creators: the spell part **On save**, *Hp over* of **Only**, the boons *Speed times*, *Disadvantage*, *No
  opportunity* and *Outlined*, and **After**, **Escape DC** and **Concentration** on save actions (**After** on attack effects
  and *Area save* too).
- **Concentration ends when it should:** the hero passed out from a poison outside a fight, or stunned and well again within
  one event, went on concentrating; casting a ritual didn't end the spell held before.
- **A quest's marker hangs over its target:** over a character or prop named as a step's target it hung beside it.
- **What is dropped lands in front:** looking up, it landed on the hero's own tile. When the tile in front is taken it lands
  on a free one beside.
- **Editor:** a definition copied or deleted is a change to save by itself, whatever part of the editor did it.
- **The badges and bars over the heads in a fight** were dulled by the colours of the squares in reach, which lay over them.
- **Texts:** `damage_around` / `damage_area` and their actions hurt hostile characters only, and `walk_to` / *Walk to tile*
  and `approach` / *Walk up to character* go in a straight line, through walls: the manual, the script completion and the forms say so now.
- **Editor scripts:** `windowshot` says that it found no window after five seconds; it waited for ever.
- **The starter store sells every class's kit:** the *Outfitter* (the example's and the starter library's) now sells
  quivers, books and plain robes, so a ranger or rogue made in the character creator has the quiver, a warlock the
  book and a wizard the robes of the class's kit.
- **Standard array by class:** ten of the twelve classes placed it differently from the SRD 5.2.1's *Standard Array by
  Class*; all twelve now follow it (content: the classes' *Ability order*).
- **Manual:** the starting gold of each class is listed (a fighter's is 155 gp, not 125).
- **Warding Bond ends as the SRD 5.2.1 says:** when its caster drops to 0 hit points, when the two are more than 60 feet
  apart, or when it is cast again on either of them, in a fight and outside one; a message says so.
- **Polymorph gives temporary hit points** (SRD 5.2.1): the creature keeps its own hit points and gets the beast's as
  temporary ones; when they are gone it is itself again, the rest of the damage is its own, and the spell is over.
- **The willing make no save against *Polymorph*:** the caster themselves and those on their side in a fight rolled one that
  didn't count (its message said *success*, and they changed all the same), and outside a fight a party member could resist
  the party's own spell. None of them rolls now.
- **The names of class actions can be translated:** *Cunning Action: Dash*, *Turn Undead*, *Breath Weapon (cone)* and the
  others in the menu *Class* were no part of a language's texts and stayed English; the German ones are there.
- **An hour's rest is an hour for what lasts:** a short rest, and attuning to an item, moved the clock on but no condition,
  spell, concentration, shape, summoned creature or poisoned blade. They run on by the hour now.
- **A script's `prepare_spell` counts as the *Spells* tab does:** the spells a class always has prepared (a Life cleric's)
  took up the places, so it said `false` with places free.
- **What the title screen can't play is skipped:** a *Teleport*, a move route waited for, a night's sleep, a fight or a shop
  in a title entry's function held it for ever, and every other entry with it. Such an action is skipped with a message
  now and the function goes on; what an entry starts with *Run alongside* plays. The manual lists the actions skipped.
- **An event of the title screen goes on after a *Wait*:** what a title entry's function had after a *Wait*, a picture or
  *Scroll text* never came, nor did anything another entry asked for later.
- **Typing a save's name replaces the one offered** (*Save 3*), which is marked; it was typed on behind it. Backspace takes
  the marked name away, Right or End keep it to be typed on.
- **An exported game's window has the game's name:** it said *R(ust)PG* when the game's files are in `data.pack`.
- ***Keep* keeps every kind** when library assets that a project or the library has already come in again: materials, fonts,
  models, scatter sets, skins and common events with other content came in beside its own as `name_2`. A font whose file's
  name is taken gets the file under a free name and is shown with it.
- **Nothing half-written is left beside a file:** a save, a map or a project file that couldn't be written left a
  `<name>.tmp`. What a crash leaves is a hidden file that no project file, pack or export takes along.
- **The key of the *Generate art* page** lies in a file only you can read from its first moment on (Linux, macOS); its
  permissions were narrowed just after it was written.
- **A game program built with an older `gfx`, SRD table or built-in language is refused too** by the editor's play-tests and
  exports; until now only a change of the engine's own code and shaders was noticed.
- **Letters look the same in every run:** the picture a font's letters are drawn from was laid out by chance when it grew, so now and
  then the top edge of every letter was drawn slightly otherwise, and the picture took four times the memory it needed.
- **Damage every round (a poison, a burn) outside a fight no longer ends the game at once:** the hero it takes to 0 hit
  points falls unconscious and rolls death saving throws, as with any other damage; so does a party member, who died at
  once. Temporary hit points, a beast's shape, *Death Ward* and *Relentless Endurance* count against it too, and the
  script hook `damage` is asked.
- **Damage outside fights counts what a fight's does:** a party member's resistances from its race, class and items, and
  resistances a spell gives (the hero's too); a member's *Death Ward* and *Relentless Endurance* keep it on 1 hit point,
  its *Wild Shape* ends at 0, and a summoned creature at 0 vanishes.
- **Only an attack is a critical hit on the helpless:** a trap, a fall, a poison, an area's or a script's damage outside a
  fight did twice its damage to a paralyzed or unconscious character. It does it once now, as in a fight (SRD 5.2.1: an
  attack roll that hits from within 5 feet is critical, nothing else). The script hook `damage` gets `crit` true only for
  attacks.
- **Being hurt outside a fight breaks concentration too:** the hero or a party member who takes damage while concentrating
  on a spell (a trap, a fall, a burn, a script) makes the Constitution save, as in a fight: DC 10 or half the damage, at
  most 30. *Warding Bond* shares the damage with its caster there too. In a fight and outside one the damage counts whole,
  also what temporary hit points took of it; at 0 hit points the spell ends without a save, and a *Warding Bond* caster
  who is down takes nothing more.
- **A beast's shape ends at 0 hit points outside a fight too:** a character *Change shape* turned into a
  beast with the beast's hit points died (a party member fell) as the beast when a trap, a burn or a script took them
  outside a fight. It is itself again now and takes the rest of the damage, as in a fight; only the
  damage left over counts as massive damage, in a fight too.
- **The keys that scroll a long item description** (*Page Up / Page Down or wheel: scroll*) no longer lie on the scroll bar
  and the panel's frame: the line ends where the description's lines do.
- **The labels under the equipment slots stay inside their panel:** in a party member's window long ones (*Rechte Hand*,
  *Linke Hand*, *Werkzeug*, *Munition* in German) lay on the panel's frame. They start at their slot's edge now and go
  towards the figure, in both windows and every built-in language, and the hands' labels are no smaller than the others.
- **The editor without a window ends plainly on a project it can't open:** `rustpg-editor --headless PROJECT --mcp PORT`
  said why (made before 0.45.0, no project there) and then crashed (a segmentation fault). It says so and ends with exit
  code 1 now, no server started; a taken port does the same.
- **A party member's rules that only the hero had:**
  - *Arcane Recovery* and *Natural Recovery* give a wizard or druid of the party spent slots back at a short rest, as they
    do the hero; until now its use was never spent and no slot came back.
  - A cursed magic item curses the party member who attunes to it (a message says so) and holds it to the item until the
    curse is lifted, which also ends the attunement; until now it did so to the hero alone.
  - An item only a race may attune to (`attune_by`) is open to a party member of that race; only its class and spells counted.
    Whoever has more than one class attunes to an item for any of them, the hero too, and a script's `attune()` asks `attune_by` as well.
  - A member changes its prepared spells when its class lets it (after a long rest, or a level), not at any time.
  - A member's weapon masteries change after a long rest only, as many as its class allows.
  - An item that falls out when a member's magic item misfires (the *Hat of Many Spells*) goes to that member.
  - A long rest ends the spell a member concentrates on.
  - A key used in front of an open lock locks it again for a member too, and a member places furniture in a home.
  - A member in armor gets nothing from *Mage Armor*; one held in the air outside a fight is hurt when the spell drops it.
  - What a member's class makes it immune to (*Purity of Body*, *Aura of Courage*) and its race's advantage against poison
    count against conditions outside fights as in one, and its saving throw there is its own with its class's proficiencies.
    A poison's damage outside a fight counts a resistance once; it was halved twice for anyone but the hero.
  - A curse that falls on a member or is lifted from it, and a poison dried on its weapon, are said.
- **A party member stays hurt when the map changes:** entering a map or loading a game gave a member with a class back the hit
  points its class gives above its stat block, and one lying at 0 hit points stood up. Hit points stand in one place now.
- **The hero's *Set class* sets hit points and level too**, as a member's does: the action (`set_class`) with a level gives the hero
  that level with its experience, and his hit points follow the new class.
- **Using an item is the same for the hero and a member:** in a fight an item that does nothing costs no action, a healing item
  asks a member too whom to heal, and *Use* says why not in the same words.
- **A party member's bag and gear follow the hero's rules** (both stand in the character's own record now):
  - Ammunition is put on by using it or with Enter, as anything else worn.
  - A full backpack stays on against a script's `unequip` too ("Make room first").
  - The charges used of a wand or staff stay used in a member's bag; they came back when its window was opened again.
  - In a fight a member's gear changes as the hero's does: on its own turn, a weapon drawn or stowed once a turn for
    nothing, the next and a shield for its action, armor not at all ("Takes minutes").
  - What a member puts on, and why it can't, is said as for the hero ("Equipped Longbow", "The Longbow needs both hands: Shield put away").
  - A script's `equip` for something a member doesn't carry gives it one only when its bag has room.
  - Things picked up in a fight, or thrown and taken back, go into a member's bag as far as it has slots; the rest stays
    on the ground.
  - A bag keeps the order of its slots when its window is closed.
- **A party member's things are used with the mouse:** in a member's window a double-click on an item of its bag
  uses it or puts it on, as in the hero's inventory (a starter pack is unpacked, a potion drunk). Until now only Enter
  did, and a click handed the item to the hero at once, so the mouse could never use anything there. A click on the
  member's bag now only chooses; a stack is handed over by dragging it to the right (a right-click hands over one), and
  a click on the right-hand bag still takes. The window's hint says so in every built-in language.
- **A fight goes on after a member was sent away in it:** its turn came round with nobody to play it, and the fight stood
  still. It leaves the fight at once now ("stops fighting").
- **The hero and the party members move and strike by one set of rules:**
  - The hero in the shape of a flying beast crosses a chasm as a member in one does, instead of falling.
  - A member's blow lands, and its shot leaves its hand, at the moment of the swing it is drawn with (a bow's owner striking
    in melee, a thrown weapon).
  - A spell that ends takes its effects from party members on another map too.
- **The world waits under every window:** while the inventory, the journal, the map, a shop, a workbench, a dialog, a
  script's window, the pause menu or any other window is open, timers (*Start timer*), move routes, the world's clock and
  the minute of play in which *Revivify* works stand still. Until now a timer went on under everything but a dialog and
  could run out while the player read the map, and the clock ran on under the inventory and in dialogs. **For creators:** a
  timed puzzle is now paused by the inventory too; patrols and move routes stand (whoever is in the middle of a step or a
  jump ends it), but a *Move route* the running scene started goes on under that scene's own dialogs, so someone can still
  walk while a line is read; and a parallel event's *Wait* doesn't run down under a window.
- **Whoever is on top gets the keys and the mouse:** a number asked, a rest, rolling text or a picture opened by a button of
  a script's window lies over that window and is answered first; until now the window under it took the keys (Up and Down
  moved its choice instead of the number, Esc closed it instead of skipping the credits), and lay over the text and the
  picture. A picture shown by an entry of the title screen lies over the title's menu, not behind it. A dialog
  said by a script window's button lies over the window too, and one said by an entry of the title screen can be read and
  answered there: until now it lay behind the menu and nothing answered it. The dark of a night's
  sleep covers an open window. A journey begun from the inventory closes it.
- **A plugin's keys for exploring don't count while the menu of a chasm is open** (*Jump across*, *Climb out*), as under a lock's
  menu, the orders and *Heal whom?*; a key that counts *Always* still does.
- **The formation window keeps the HUD while the map changes under it**, as the other windows do; and a key pressed in it or
  in a party member's window no longer reaches a workbench's window open under it.
- **An event that moves someone outside the fight no longer holds a fight for ever:** the event waited for the walk, the
  walk for the next round's time, and the round for the event. Whom an event sends now gets there at once.
- **What a fight's rounds give the world is no longer lost under a window:** the six seconds a round gives timers and the
  people outside the fight were used up while a window was open.
- **What a playthrough of the whole example found:**
  - A game saved on a map whose encounters come back on entering (a cleared rat den) no longer starts the fight again
    when it is loaded: those who stood when it was saved are there, a respawn's countdown goes on.
  - Someone to talk to behind a market stall or another prop is seen (it turns see-through) and can be clicked.
  - A party member's chat asks whether to send it away with *No, stay with us* first: E pressed through the
    talk sends nobody away.
  - The spells of a feat or a race (Magic Initiate's Light, Cure Wounds…) are cast outside fights too, from the action
    bar's *Class* and the *Spells* tab, which lists them with their uses.
  - A right-click's order still under way when a fight starts is dropped instead of carried out after it.
  - A click on a small animal reaches it, also when a party member stands beside it or on its spot.
  - Messages at the top of the screen and *Achievement unlocked* wait while a window or the menu is open instead of
    covering its text.
  - Speech bubbles stand beside each other and beside the clock, none over another.
  - The *Show FPS* counter stands below the calendar's date.
  - Key names in the controls list and the hints are translated in every built-in language, and the
    calendar's date changes with the language at once.
  - The achievements page counts the achievements alone ("1-7 of 10").
  - A fight's line of movement, Action, Bonus and Reaction has a backing and is read over bright ground; the level-up
    window's *Done* is a button like the others.
  - Class feature texts no longer end in "(text)"; the village's east gate is called "Gate".
  - Out of fights a two-handed weapon (greatsword, greataxe, maul) is slung across the back; it stuck out
    level ahead of the figure, through what stood there.
  - Magical contagions are met in the example again: one of the rats in the mine's rat nest is diseased (the starter
    library's *Diseased Giant Rat*), and its bite can give Rat-Bite Fever, which Brother Ansel heals for 25 gold.
  - *Overwrite*, *Delete*, *Quit without saving* and the reset of the achievements start on *No* or *Cancel*: a key
    pressed twice loses nothing.
  - An open chest's or body's window closes when the map changes.
  - What lasts until someone's next turn (*Shield*) ends with the fight, also when the party flees.
  - Leaving a fight on the road by the map's edge writes no error about a world map to the log.
  - The deck a sea fight is played on has room for all six of its monsters.
  - The action bar is hidden while the character window lies over it; its buttons stuck out below the window.
  - The sheet names a contagion the hero or a member has ("Contagion: Rat-Bite Fever").
  - A shop's window is titled with the trader's own name ("Beth", not "Farmer (female)"); the harbour's is a *Market Stall*.
  - Two recipes of a station that make the same thing say from what ("Iron Sword from Iron Ingot").
  - Five item descriptions no longer point to pages of the rule book.
  - Someone lying in a bed or on the ground is clicked where they are drawn, before the bed.
  - The party arrives on a map beside those who stand there, not on top of them.
  - The Save page counts the saves alone, without the row *New save*.
  - No speech bubble's tail runs behind another bubble.
- **For scripts and tests:** the script hook `language` (the player chose another language); autoplay `lootslot ITEM`;
  `talkto` says when its click lands on something else, and reaches who lies in a bed; `bar` / `barpick` refuse under
  the pause menu; `lootbody [ITEM]` opens the nearest body; `use` says when the use was refused; the console's
  `infect WHO ID` gives the hero or a member a contagion; `seed N` repeats a whole fight (the AI's choice between
  equally good tiles was different in every run, and loot and wanderers had random numbers of their own).
- **A party member's concentration is kept:** the spell a party member concentrates on is saved with the game. Until now
  loading ended the concentration but not the spell, so the member could hold a second one beside it. When another
  member had left the party, the next map change made the member lose hold of its spell in the same way (or somebody
  else took it over); now each member stays itself on every map. A member who leaves the party ends the spell it
  concentrated on. The game's `status` says it: `:conc=SPELL` in `companions=`.
- **The editor never leaves half a file:** models made smaller, pictures from the pixel editor, icons, scripts, imported
  files, a rename's changes and their undo, and what goes into the asset library are written beside the old file and take
  its place when they are complete. A full disk or a crash leaves the old file as it was; until now it could leave a cut
  one. An undo that can't write a file back says so, and *Store model files tightly* names the model files it could not read.
- **A failed save is said:** when a map, a list of definitions or the project's settings can't be written, the message
  names the file and why, also when a rename, a plugin, a new model or an agent's tool was what saved; until now the
  next message ("Renamed …", "Saved definitions") covered it. What could not be saved stays unsaved, and *Play* and
  the export don't start without it.
- **A transition undone waits no more:** when the first side of a pair of transitions was undone (or deleted, or
  renamed) the editor went on waiting for its other side; a transition then drawn on another map failed and left the
  editor working on the first map behind the tab in front, so the next change went to the map nobody saw. Now the next
  transition drawn is a first side, and two sides that can't be linked change nothing.
- **A call of a function that does not exist is said:** a script that calls a function neither the project's scripts,
  its plugins nor the engine have (`give_itme(…)`) is a problem in its tab at the line, in the project check and for
  agents (`check_script`). Until now it failed only in play.
- **F1 on a settings page is about that page:** *Hero & party*, *Rules*, *World*, *Look & feel*, *Title & menus*,
  *Languages* and *Scripts & plugins* opened the top of the chapter about definitions.
- **An export whose package failed is not called done:** when the AppImage or the Flatpak could not be made, the export
  ends as failed, says first which package and why, and the page scrolls to that line; what was written is listed.
- **The Console's wrapped lines:** with the errors beside it the Play tab's Console spread the words of a long line
  over the whole width.
- **Installing a pack says what was there:** with *Keep* the report counts what the library had already and names what
  it has with other content (it said "0 added, 0 already present").
- **The Project browser's filter:** what fits nothing is said (*Nothing in the project matches …*) instead of a lone
  empty heading; a script's name, *World view* and *Flags and variables* are found on their own too; the field has a
  name for screen readers, as has the filter over a kind's cards.
- **The History names the definition** a tag, a folder, a favourite, notes or a deletion was of (*Potion of Healing:
  tag "walk"*, *Apple: deleted*).
- **The Overview in a narrow window:** what a tour is about goes on in a new line; it was cut off.
- **Cards of the same name:** 3D models called *Slim*, *Strong* or *Heavy* (and anything else several share a name of)
  show their ids under the name.
- **The test setup's party:** a companion nobody on the maps is called is marked in the window.
- **A new game checks clean:** the hero of *Start with the basics* is a level 1 fighter with a stat block, so a game made
  with the home screen's defaults, without the character creator, no longer starts with a warning. (The class comes from
  the asset library with what it gives; change or remove it in the hero's tab.)
- **Whole numbers of a plugin** are written as such on its page (*Days per season* 28, not 28.0).
- **Ctrl+Z in a script** takes back typing also after the cursor was moved about or the find bar was used; it only
  stepped back through the places of the cursor. A click below a script's last line puts the cursor at its end; it
  took the keyboard away from the text.
- **Time that goes by at once goes by for all that lasts:** a ritual, a search, the hours slept off after a poison or
  until the hero comes to after a fight, a night's sleep and a journey moved the clock on, but conditions, spells concentrated
  on, shapes, poisoned blades, lasting areas and lights were left as they were (a night ran down only the resting party's
  conditions, and one too soon for a long rest nothing at all). All of them run down by that time now.
- **A scene's next line no longer waits for a walk it doesn't wait for:** after a *Move route* with *Wait* off the first line
  came at once, but the second only when the walker had arrived.
- **Move routes in a fight:** the waits, jumps and clips of someone who doesn't fight ran on while the player thought about a
  turn, though their steps stood. The whole route takes the rounds' time now.
- **Loading a game in a fight** ended that fight in the loaded one: its clock moved on, by hours when the hero was down, and
  the hero came to with 1 hit point.
- **A new game and a loaded one start clean:** lasting areas on the same map, sneaking, a jammed lock, an open shop, workbench
  or window, an unanswered question, a hidden HUD and events not yet run came along from the game left, and a loaded save showed its
  old rolls again.
- **Leaving a map** leaves its open shop, workbench and lock, damage numbers and an unfinished leap behind; a wall made by a spell
  no longer stands there on coming back.
- **Furniture** can be placed facing up right after a script's `place()`; it said "There's no room there."
- **A saved game remembers the music:** a track an event started plays again after loading, silence stays silent. On a map without
  music of its own a load kept whatever had played before it: the title's music, or the other game's.
- **The quarterstaff's icon** is drawn as strongly as the other weapons': in the lists it was a thin dark line.
- **`scripts/perf/measure.sh`** (developers): the row *map entered* is the whole of it, not the median of its parts, a fight that was
  lost or never came is said and not measured, and the stress project's hero outlasts its thirty rats.

### Changed
- **A drow always has the drow's dark skin:** the elf's lineage choice colours the skin when *Drow* is picked (`colors` of the choice in `races.ron`,
  as a dragonborn's ancestry), and the creator hides only the colour rows the picked option sets: a high elf or wood elf still chooses a skin.
  The lineage is therefore picked on the creator's first step now (the *Ancestry* row, beside the figure it colours), no longer with the background.
- **The example holds no unused music any more:** `music_battle`, `music_forest` and `music_travel`, which nothing played since the new tracks came,
  left it (the starter library keeps them).
- **Alchemist's fire is thrown, and a Dexterity save halves it:** the thrower rolls to hit; a creature that is hit makes a Dexterity saving throw (DC 8 + the
  thrower's Dexterity modifier + proficiency bonus). Failed: 1d4 fire damage and it burns. Passed: half the damage and no burning. An object that is hit makes no save.
  A house rule: the SRD 5.2.1 has only the saving throw. The flask is never swung as a club any more, its damage has no Strength on it, and party members can throw it.
- **Acid works like alchemist's fire:** the vial is thrown, and a creature that is hit makes the same Dexterity save: 2d6 acid damage, or half. An object makes no save.
  The same house rule. It is no longer splashed at arm's length as a melee strike, and has no Strength on its damage.
- **Holy water can be thrown**, as the other two: an attack roll, then the same Dexterity save for a Fiend or an Undead: 2d8 radiant damage, or half. Any other creature
  and any object takes nothing, and the flask is used up all the same. Until now it was only a spell's component, which it still is, now also out of the hand that
  holds it. For creators: a weapon's new field **Harms only creature types** (`harms`). The computer's fighters don't throw it at whom it can't harm.
- **A spell being readied can be countered:** it is cast as it is readied, so a foe with *Counterspell* that sees it may counter it then. Countered, nothing
  is held: the action is gone, the slot isn't, as for any countered spell.
- **An agent's play-test may run up to 15 minutes** (`timeout_secs` up to 900, before 300): on a software renderer a longer script didn't
  finish in five. The smoke run's played game takes that time on CI, where it had stopped short about every second run.
- **The game starts faster:** the ground materials' pictures are read once and what the game needs of them is kept, not
  decoded at every start; a material's changed file is read again. (On the example about 0.17 s of 2.6 on a busy machine.)
- **The character creator gives nothing twice and says what is left:** skills and cantrips the hero has from elsewhere are grey, with
  where they are from, and can't be picked; points and picks not used are said once before going on (missing cantrips and spells were
  refused until now). Of gear the class and the background both give one of (robes, a staff, a book, thieves' tools), the hero gets one.
- **A wizard's starting gold follows the SRD 5.2.1:** the whole equipment and 5 GP, or 55 GP; new for creators: **Equipment gold** of a
  class. A cart that costs more than the gold can't leave the store.
- **The example's heroes** no longer all know Athletics, Perception, Persuasion and Thieves' Tools: class and background give their skills.
- **The script API is version 0.45** (`api_version()`): a plugin that uses a function new in this release can ask for it; until now
  it still said 0.44.
- **The figure kit's build** (developers only): a full build ends with a table of its parts and the files that differ from the
  manifest, `--jobs N` sets how many processes work side by side (the mesh bodies four by default, not one), a mistyped flag is
  refused, a process that dies ends the build instead of leaving it waiting, caches and the manifest are written whole, `--full`
  and `--check` really bake the light meshes and creatures again, and `reshape.py` and `tails.py` are among the sources whose
  change the kit's test notices. The built files are the same.
- **What you save while playing a project in the editor is no longer in the project file:** the Play tab, *Own window* and
  the agents' `play_test` save in a folder of the project's own, `~/.local/share/rustpg/games/<project>/saves` (Windows:
  `%LOCALAPPDATA%\rustpg\games\…`, macOS: `~/Library/Application Support/rustpg/games/…`), with the log of the own window. Until now
  every save had the whole `.rpgproject` file written again, and whoever got the file got the saves. A file that is moved
  or renamed finds its saves again; a copy of it starts without saves, and the original keeps its own. Saves in a file
  are moved to the new place when it is opened, and the status bar says so. The Overview says where they are. New for
  this: `id` in `project.ron` (made by the editor) and the game's option `--saves DIR`. Projects worked on as folders and
  exported games save where they did.
- **The inventory window stays open** after a pack is unpacked or something is eaten from it, for the hero and for a party
  member alike (it used to close for the hero).
- **The title screen's and the dialog box's previews show beside a running game:** they no longer wait until the game in the
  Play tab ends. Each game in the editor has its own skin, fonts, language, keys and dice.
- **Breaking:** projects, project files, maps, save games and packs written before 0.45.0 no longer load: the editor and the game refuse them with
  one message (*This was made with a version of R(ust)PG before 0.45.0, which this version can no longer read.*) and leave
  the file as it is. There is no converter; such a project stays with the version that made it. The formats change once for all of
  0.45.0: a map is format 5 (the angle of a freely turned decoration has its place in it, and there is room for later properties), a
  save game version 4 (the hero's own things together in `hero: (…)`, a party member's in `sheet: (…)`, its hit points among them;
  the rest in parts: `place`, `clock`, `person`, `party`, `story`, `travel`, `maps`, `dice`, `on_screen`), a pack format 3, and
  `project.ron` carries a number (`format: 2`). The names inside the files are the project's of today (`RPGMAP`, `RPGPAK2`, the pack
  `rustpg.starter`), and words older versions wrote in definitions are gone (`max_hp` of a character, `reach` of a weapon, the
  encounter levels Easy to Deadly, an alignment as `"lawful good"`). An asset library is still read: its starter library gets updates as before.
- **A condition that is none of the SRD's is said:** a mistyped name (`Posioned`) still counts as *any condition* in the game,
  which now says so once in its log; the project check and the agent server's tools name it with the one that may be meant.
- **Script functions mean the one who speaks or acts:** in an event a party member set off, `attune`, `end_attunement`,
  `item_charges`, `set_item_charges`, `exhaustion`, `set_exhaustion`, `save`, `hit_dice`, `concentrating`, `has_curse`,
  `has_disease` and the three of Heroic Inspiration mean that member (they meant the hero). The script hook `item_use` gets `user` and
  `level_up` gets `who`: `"player"` or the member's name.
- **The hero's end of the day and march go by the members' rule:** at 0 hit points he neither hungers nor marches, and his saves
  against hunger, the march and conditions count what helps any other saving throw.
- **A party member's window is the hero's inventory, opened for the member:** the same character sheet (the figure with
  the slots around it, the attack with its bonus, speed, reach or range) and the same keys and clicks, with the bag to
  hand things over beside it as before. New in it: G or a drag out of the window drops a stack at the member's feet
  (Shift+G one item); T attunes to an item in its bag too, not only to one it wears; Shift with Enter or a
  double-click holds a light weapon in the left hand; the arrow keys walk around the figure; a worn stack shows its
  count; the details line says which items the member (not the hero) is attuned to. A click on something it wears now
  selects it, as in the hero's window (a double-click, right-click or Enter takes it off), and a double-click on a
  staff casts its spell (drag it into the hand to wield it). The names of what it wears are in the details line. A
  summoned creature, which carries nothing of its own, has no such window.
- **Saving writes only what changed:** the editor leaves the definition files whose content is the same alone, where it
  wrote all 27 lists at each save. Version control and backups see only the files that really changed.
- **For developers: the example keeps its shared files in git once.** 3,115 models, pictures and sounds of `example_project/` are
  the starter library's and are kept there only. The game, the editor, the tests and the scripts put them in place by
  themselves (hard links); `cargo xtask fill-example` does it by hand, and with `--list` brings the list up to date
  (`example_project/.gitignore`). A checkout takes 829 MB where it took 1,318 MB.

## 0.44.0-beta.1 — 2026-12-23

### What players see

#### Game
- **The party's size:** the party holds at most as many characters as the game says, the hero included (4 unless it
  says otherwise). A character asked to join a full party doesn't: nothing changes, and a message says "The party is
  full: … can't join." (in every built-in language).
- **Joining at the hero's level:** with experience and levels on, a party member with a class who joins below the
  hero's level is given exactly the least experience of the hero's level, not more, before its *Joined the party*
  event runs; the levels it gains wait in the level-up window. One at or above the hero's level keeps its own.
- **The leader:** the hero leads the party unless the player chooses another member with *Make leader* in its
  window (*Take the lead back* there gives the lead to the hero again). Outside fights the ability checks made for the
  party are the leader's, with its stat block, and the *Rolls* page names it: the *Ability check* action and `check()`,
  contests, passive checks of conditions and scripts, picking and forcing locks, disarming traps and Search; the hero
  then helps with what they are trained in. Saving throws, climbing, noticing traps while walking, crafting and group
  checks stay as they were. A leader who leaves the party, dies or goes down hands the lead back to the hero.
- **Joining away from home:** a character whose schedule brought it to another map (one in the tavern in the
  morning) can join the party there; 0.43.0 refused it silently, so "Come with me" did nothing in the tavern.
  Leaving the party later, it goes on with its day from where it stands (or home), and is never seen twice.
- **Each party member's own inventory:** a member's bag and gear count for its own load against its own carrying
  capacity (STR × 15 from its stat block, by its size), not the hero's, and the hero's never for a member. Over its
  capacity a member drags along at 5 ft (its speed in fights; outside them it walks that slowly and falls behind),
  over twice it it can't move. The member's window shows *Carried* under its bag and under the right-hand panel, and
  with a third member a row of names above that panel shows another member's bag there: items go from member to
  member in one click (Tab steps through the names). A full bag refuses as before; a dead member isn't offered.
- **The party's messages in every language:** "… joins you.", "… stays here.", "… heads home.", "… is down!", "… is
  dead. …", "… gets back up." and "The party is full" are translated where they are made (the dead one was English
  in every language).
- **Walking alone:** outside fights the player can walk one party member alone: a left click on its row of the HUD
  (the hero has a row of their own above the members' now) or **Z** (the next member, then the hero) picks it, and
  the others, the hero included, stay where they are; a click on the walked one's row again or **R** brings back the
  whole party, which follows as before. The walked one walks by keys and by click as the hero does (its own speed and
  load, doors opened on the way), the camera, light and what is seen are its, and it is the one who acts: talking,
  doors, chests and corpses (what fits goes into its own bag), picking up, zones, traps (it is their victim) and falls.
  Ladders, climbing, jumps, gathering, fishing, farming and furniture stay the hero's (*… can't do that alone.*).
  Sneaking is still the whole party's; checks are still the leader's. A map exit brings the whole party along and
  ends walking alone; a fight sets it aside until the fight is over; a walked member who goes down or dies hands it
  back to the party; it is never saved. A character who joins while its schedule has it sitting, lying or at work gets up at once
  (beside its seat, back from its work spot): one that joined seated stayed in the chair for good, never following. A right click on a row opens that member's window (the hero's: the
  character window), which a left click did before.
- **Party members are full characters:** the one the keys move (a member walked alone, or the member who leads) is
  the one who acts outside fights: the action bar's *Cast* list shows its spells and spends its slots (its prepared
  spells, components, concentration and rituals; a heal spell asks whom to heal, the hero among them), *Class* its
  features (Wild Shape, Second Wind, Lay on Hands…), *Use* the things in its own bag, and the character window's
  *Sheet* and *Spells* tabs show it, its name above them. It reads its scrolls, uses its wands and its keys on the lock
  in front of it, and a light it casts goes with it. In a member's window Enter on a bag item uses it (a starter pack
  unpacks into its bag, a potion asks whom to heal) or puts it on, also outside fights. Its gear has a back slot for a
  backpack and an ammunition slot; its bag is as big as the hero's without a backpack (the project's inventory size)
  and grows with the backpack it wears, which can't be taken off while its extra slots hold something ("Make room
  first"). Before, the cast menu of a member walked alone showed the hero's spells, and members couldn't unpack
  starter packs or carry backpacks. **In the world** a member walked alone now does what the hero does, with its own
  things: it climbs ladders, ropes and walls, jumps pits and chasms by its own Strength, sits, stands at counters and
  lies down in beds, chops and mines with its own tool into its own bag (a swing or E), plants its own seeds, fishes
  with its own rod, and coats its own weapon with poison (all of these used to be refused with "… can't do that
  alone."). Locks and traps take the key and thieves' tools of the one who acts (no longer the hero's from anywhere),
  and what someone does is rolled by the one who does it: climbing, picking and forcing locks, disarming, noticing and
  searching for traps, a search and hiding are the rolls of the one who acts (the member walked alone or the leader,
  who walks in front) with the light where it stands, its darkvision and the members near it helping; a dialog's,
  an event's or a script's check is the speaker's (below), and the leader's when nobody in particular asks. A member's torch or lantern lights, and the scene's darkness is
  seen with the walked member's eyes. A fight a member walked alone starts aims from where it stands, and enemies
  notice it sneaking by its own Stealth roll and the light at it.
  **Their own state and rests:** a member no longer heals by itself (it regained a hit point every 4 seconds with no
  enemy near: no SRD rule). Like the hero it has **hit dice** (its class's die for each level; a member without a class
  those of its stat block, else a d8 a level), which it spends in the **short rest's window**: the window lists the
  hero and every member on its feet, each with its hit points and hit dice, and Enter on a row spends one of that one's
  dice (its die + its CON). A **long rest** gives every member what it gives the hero: full hit points, all the hit dice
  back, one level of exhaustion less, the temporary hit points gone, the conditions' hours run on. A member's
  **conditions** (poisoned, exhaustion…), its **temporary hit points** and the **poison on its weapon** now stay with it
  through a map change and a saved and loaded game, their minutes still running; before, every map change and load ended
  them. With **food and water** counting each member has its own day: it goes hungry and thirsty on its own ("Fen goes
  hungry."), eats and drinks from its own bag (Enter on a ration in its window, or *Use* while it acts), and the sheet
  shows its *Food / water today*; on the road each member eats from its own pack (what one lacks, no one hands over by
  itself: give it in the member's window). The forced march counts for each member too, with its own saves. Messages
  name the member who acted ("Milo picks the lock.", "Milo spots a trap.", "Milo climbs out."), and a member's
  gathering stroke shows the axe or pick in its hand.
  **Whoever speaks:** a talk, a zone, a chest, a search or an item's use is now read as the one who set it off: the
  member walked alone or leading the party's walk, else the hero. A dialog's conditions (*Has item*, *Has class*,
  *Alignment is*, *Knows spell*, *Player level*, *Player HP*, *Is attuned*, *Has feat*, *Player race*, *Player has
  condition*, *Proficient in*, *Passive check*) read that member, *Give item* / *Take item* give into and take from its
  bag, *Heal player*, *Learn spell*, *Cast spell* and *Heroic inspiration* are its, and its *Ability check* and
  *Saving throw* are its own rolls; money, quests, flags, variables, reputation and experience stay the party's. A quest's
  offer and its *Talk* steps (the hand-in's *Has item*, what it takes and gives) are read the same way. A
  member who answers a question is named before the answers in the dialog box ("Fenwick:"), and `{speaker}` in a text
  is its name (`{player}` stays the hero's). **Shops** trade from the bag of the one who opened them with the party's
  purse (*Fenwick's items*; a click on that title passes the trading to the next of the party near the merchant),
  **crafting** takes the ingredients and tools from the crafter's bag and puts the result there, and **Make camp**
  finds the bedroll in anyone's bag. Unpacking a pack is one message ("Fenwick unpacks the Scholar's Pack: 7 items.")
  instead of one an item; a wizard's spellbook spell that isn't prepared says "Not prepared" (it said "No spell slot
  left"); "Inventory full: … lost", "You need a … for the …" and "You need thieves' tools to disarm it." are
  translated and name the member ("Milo needs a pickaxe for the copper vein."); `give_item_to` a member gives only what
  its bag holds and drops the rest at its feet ("Fenwick's bag is full.").
- **Formations:** while the whole party walks outside fights, the members walk in a formation behind the leader:
  two columns (the default), a wedge, a single file, a diamond, or one of two own formations (edited in the formation
  window, or by script); **Y** (*Next formation*) steps through them and says the name. The formation turns
  with the way the leader walks (eight ways, once it has walked about two tiles the new way). At doors, corridors and
  piers one tile wide the members file in behind the leader along its trail and spread again where there is room; the
  party walks through one another, so nobody blocks a passage. Arriving on a map (or after a fall or a portal on the
  same map) the party stands in its formation where it is free; a fight starts where everyone stands. The chosen
  formation and the own ones are saved. Members no longer just trail in a line one tile apart behind the hero.
- **The formation window** (G, or *Formation...* in the orders menu; outside fights): a row of buttons, one per
  formation, each drawn as the formation's dots for the party's size (the own two numbered), and below it the grid the
  party stands on with every member's portrait on its slot, the leader in front. A click chooses a formation; the two
  own formations are edited by dragging a portrait to another tile (onto another portrait: the two swap; nobody may
  stand in front of the leader), *Reset* gives one its first shape back; changes count at once and are saved.
  Autoplay: `formwin open|close|pick ID|drag NAME COL ROW|reset`, `status` `formwin=`.
- **A member who leads walks in front:** while the whole party walks, the keys and clicks move the member who leads
  (the camera on it, its zones, traps and map exits for the party, what it picks up into its own bag) and the hero
  follows in a slot of the formation; choosing another leader re-forms the party behind it.
- **The example's Dagny, Old Finn and the gate guard no longer join the party:** they are ordinary villagers (Dagny's
  and Finn's talk, the guard's talk before, during and after the elder's quest); the example's party members are built
  in a later part.
- **The example's party:** *Your party* is on in the example (*Hero & party › Building the party*, members of the
  player's own allowed, the party's size 4): twelve ready-made level 1 characters, one per class (`party_barbarian` ...
  `party_wizard`: Urzha, Corwin, Edda, Linden, Gunnar, Suri, Aldric, Tess, Milo, Zara, Morrow and Fenwick), each with the
  class's standard gear worn and carried, the standard array with a background's increases, the level 1 choices made
  and a look of their own. Six stand in the Copper Kettle in Emberbrook and six in the Drowned Anchor in Brindle Cove,
  and each tavern map has eight spawn points `wait_1` ... `wait_8` for those who wait there. Talking to one asks them
  along (or they say the party is full); one in the party can be sent away, and one who leaves picks one of the two
  taverns at random, says which and waits there, where they can be asked again. The casters' cantrips and spells are
  in their definitions. The talk, the joining lines (said by the hook `party_join`, not for the members picked at a
  new game's start) and the leaving are the one script `scripts/party.rhai`, to copy for your own game (the hooks
  `party_leave` and `waiting_talk` do the same for members the player made); the twelve are the example's own and
  are not in the starter library. In German as well.
- **All four played in fights:** the player plays every party member's turn in a fight, as the hero's; the orders
  *AI fights* / *I command* are gone from the orders menu (B), and a member no longer drinks a potion or uses anything
  by itself, in a fight or outside one (summoned creatures, guards on the party's side and enemies still do). On a
  member's turn the **camera** glides to it and follows its walk, and back to the hero after the turn and after the
  fight; its **row** under the hero's frame is lit (the button's hot fill and a bright edge), the line above the action
  bar starts with its name and its box in the turn order is marked. Foes are **seen** as the member sees them: one in
  the dark beyond its darkvision is faded with a "?" and not outlined, as for the hero. Its **items** come from its own
  bag: C / I or a click on its row opens its window, where a click chooses and a double-click or Enter uses an item (a
  potion as its Bonus Action, a scroll whose spell is on its class's list aimed as a spell and used up when cast, a
  wand's spells in the Cast window, anything else its Utilize action; the window's hint says so), and first aid with
  *Help* uses a healer's kit it carries. A member's **Breath Weapon** is its own race's, ancestry's and level's (it
  read the hero's).
- **The whole party fights:** when a fight starts, every party member on the map who is up joins it, however far
  from the hero it stands, also one told to *Stay* (only those within 12 tiles did; the others stood beside the fight
  without a turn): it rolls initiative and walks towards the fight on its turn. A character who joins the party during
  a fight joins the fight however far too. Summoned creatures and friendly guards join only near, as before. For
  surprise a far member is judged as every member is (in an ambush, one that sees none of the hidden monsters is
  surprised).
- **What the hero has, each member has of its own:** a member's **reactions** (*Shield*, *Uncanny Dodge*, *Deflect
  Missiles*, *Hellish Rebuke*, *Counterspell*, the smite after its melee hit) ask the player in the Reaction window,
  titled *Reaction: NAME*, as the hero's do, and spend its own reaction, slots and uses (*Options › Gameplay ›
  Reactions: Auto* decides by rule for the whole party; a member took the first reaction by itself before). Its bow
  shoots **its own ammunition** (its Ammunition slot's, then its bag's) and says *Out of ammunition* without (it shot
  for nothing). Its **race** is its definition's: darkvision, size, walking speed, resistances (a dragonborn's
  ancestry's too), skills, hit points per level, and the racial actions and passives (Breath Weapon, Lucky, Brave…) as
  the hero's; a poison save of a dwarf member has advantage. It holds its own **Heroic Inspiration** (a human's at a
  long rest; spent on its own failed attack roll, check, save or death save; armed in its Class window with *Keep
  it*) and a fighter its own **Tactical Master** property (a row of its Class window). A druid member takes a beast's
  shape by its own **Wild Shape** on its turn (the beasts the party knows, its uses, temporary hit points and hours):
  it plays the beast's attacks, speed and senses, stays the same party member (turn, row, bag, gear, leadership), is
  drawn as the beast without its gear, turns back by Wild Shape again, when its time is over or at 0 hit points, and
  before it leaves the party; its shape is saved and goes along to other maps.
- **Death in the party:** a party member dies only by the rules (three failed death saves, or damage that leaves as
  much again past 0 hit points); one at 0 hit points is down as before and gets up when healed. A dead member is no
  member any more (the party's size, experience, the lead) but is remembered: its **body** lies where it fell, a
  corpse holding its bag and gear, and decays as corpses do (the setting *Corpses last*, or leaving the map), its
  things then on the ground. Taken out of its corpse's loot window, the body is an item, *NAME's body* (with an icon of a shrouded body the engine draws), weighing
  what a body of its size does (Medium 150 lb, Small 60 lb…) and the things it still holds; it can't be sold, goes
  from member to member like any item, counts in the carrier's load and doesn't decay while carried; dropped, it lies
  as a body again, on any map. **Revivify**, **Raise Dead**, **Resurrection** act on the body near the caster (in a
  fight on the square chosen), or a carried one; Revivify's minute is a minute of real play (sixty seconds outside
  fights, ten rounds in them), longer limits count the world's clock. **True Resurrection** needs no body: the
  player chooses whom among the dead, who appears beside the caster. The one brought back keeps its level and
  experience and joins the party again if there is room (else it heads home, where it can be asked again); the hero's
  death is still the end of the game. The message for a member who is out cold is translated now.
- **The example's temples raise the dead:** Brother Ansel (the village chapel) and Sister Nerys, priestess of the Tide
  Mother in Brindle Cove's new temple (the map *tide_temple*, entered through the temple's door on the harbour map; the
  character *Tide Priestess* is in the starter library) raise a fallen member for 600 gp (a new answer in Ansel's talk,
  one in Nerys's, both only while someone is dead). The party must bring the body, carried or laid on that map, else
  the priest can do nothing and says that only the mightiest magic could; the same script function
  (`raise_fallen` in `scripts/faith.rhai`) serves both.
- **Building the party:** a game can add the step **Your party** after the character creator (*Hero & party ›
  Building the party*, off by default): the player picks up to the party's size, the hero included, among the
  ready-made characters the game offers (cards with portrait, name, race, class, level and a line of description),
  and, where the game allows it, makes members of their own with the creator again, with every step the hero gets:
  the member keeps its background, alignment and god, its feats with what they give and the cantrips and spells it
  picked, and its own starting store fills its own bag (what it doesn't spend, and its background's gold, goes into
  the hero's purse, the party's). Fewer or nobody is fine. At the start each picked character joins from wherever it
  is placed, on any map, at the hero's level, standing in the formation, quietly: no "joins you" toasts or other
  notices then (a join later in play shows them); one not picked stays where it is and can be asked later. A member the player made is kept in the
  save and is a member like any other; when it leaves it waits where it left, and talking to it asks whether it joins
  again. The page's texts are in every built-in language.
- **A ready-made member's spells come with it:** the spells a character's definition names in its class's choices
  (`cantrips`, `spells`) are given when it joins the party, quietly: cantrips and a wizard's spellbook known, a
  preparing caster's spells prepared (as many as it prepares); one its class can't have at its level is left out. The
  level-up window asks no spells for the levels the definition gives them for.
  The example's wizard carries a component pouch and its druid a wooden staff (neither had a focus for spells with
  material components).
- **The example's fights for a party of four:** the encounters are made for four characters at the level each area
  expects with the experience shared four ways (Whisperwood 1, the mine 2, the Wilds 3) and were measured with
  parties of four the AI played: the rat den has three giant rats (was four), the goblin camp three goblin archers
  (was four), the wolf hollow a dire wolf and three wolves (was two), Grumbold's hall three giant rats (was one), the
  rat nest three rats (was two), the underground lake two giant wolf spiders and six bats, the spider lair two giant
  wolf spiders (was one, now Low), the Wilds' random groups up to four goblins, six giant rats or two dire wolves and
  four wolves, and the orc camp two orcs and two orc women (was one each). A lone hero still meets fewer: the groups
  with a difficulty are picked within the party's budget.
- **The wolf hollow's wolves fight:** the zone reached up onto the cliff, where wolves stood out of reach and the fight
  ended at once ("Your foes can't reach you"); it lies on the hollow's floor now.
- **A rope out of a chasm:** a party member (or the hero) climbing out of a chasm rolls the Strength (Athletics) check
  with advantage while a comrade above carries a rope: the hero or a member within 30 ft (9 m, six tiles), not down there
  too, able to act, with a rope in its own bag (an item whose SRD index is `rope`, `rope-hempen-50-feet`, `rope-silk-50-feet` or
  `rope-of-climbing`). The climber's own rope doesn't count (nobody above fastens it), so a lone hero gets nothing from
  one. The climb's menu says *Climb out (DC 10, with advantage)*, the fight's log and the hero's message name the rope
  ("Lin's rope: advantage"), in every built-in language; `status`'s `chasm=` ends the climb's event with `:rope`
  (`climbed:lin:dc10:rope`) and `chasm_menu=` the offer (`climb:dc10:rope`). In the example Tilda's shop in the
  village sells hempen rope (two), so a party can carry one into Whisperwood's ravine. A creature with a climbing
  speed is offered *Climb out* without a DC, as it climbs without a check.
- **Portraits from the models:** the example's and the starter library's drawn pixel portraits (the elder, the baker,
  the smith, the innkeeper, Tilda, Mira and the others) are gone: dialogs show the speaker's head and shoulders from
  their model, as for everyone else. The elder's *worried* mood is drawn anew on his model's portrait.
- **Fixed: a party member lying stable after a fight stayed down when given a potion.** A potion of healing or a
  healing spell (Cure Wounds, Lay on Hands) used on them outside a fight raised their hit points, but they kept lying
  until their hours were over. They now get up at once, as the stable message says ("or sooner when healed").
- **Fixed:** a game that could not start (a project that doesn't load, `--load` with a save that isn't there) said why
  and then crashed (a segmentation fault) instead of leaving with an error: it left the process while its window and
  graphics device were still open. It now closes them first.
- **Fixed: feet cut off under robes and dresses.** A figure walking in a robe or a long dress showed its back foot (and
  a bit of shin) hanging in the air behind the hem, nothing joining it to the body. The skirt now goes round a leg
  that steps out past it instead of letting it through, and the shins under it are made whole from the knee down
  (the figure kit's robes and dresses of every body and build), so what shows of a leg below the hem joins up.
  Sitting, standing and the lap are as before.
- **Sitting heals nothing** (a rule of the game's own, not the SRD's): until now the hero got back 1 hit point every
  4 seconds on a chair or a bench. Hit points come back by the SRD's ways only: rests, hit dice, magic, potions.
- **Every party member catches contagions:** a bite with a contagion that hits a member, and *Expose to contagion* or
  `infect()` in an event a member set off, reach that member, who saves with their own Constitution. A sick member
  suffers as the hero does (the onset after incubation, exhaustion, halved or stopped healing on rests, the hit point
  maximum dropping a day, a condition, Cackle Fever's fits; at 0 the member dies), rolls their own saves after long
  rests or at dawn, and is cured by *Lesser Restoration* (and *Heal* for Sight Rot) cast on them, *End contagion* or
  `cure_disease()`.
  "Edda feels sick: Sewer Plague." Their window has a *Contagion* row and the `CTG` badge shows over their head. It is
  kept in the save.
- **Greetings name the one who talks:** the example's dialogs, quests and barks greet the party member who talks
  (`{speaker}`), and its words for a man or a woman follow that one (`{speaker:sir|madam}`: the guard says "ma'am" to
  Edda); `{player}` stays where the hero is meant as a person. `{sir|madam}` is still the hero's.
- **Quest steps of conditions count the whole party:** a step done when *these conditions hold* is done when any
  member on the hero's map carries the item (*Has item* adds the party's bags up) or meets *Proficient in*, *Knows
  spell*, *Player level*, *Has class*, *Is attuned*, *Passive check* or *Has feat*: Edda picks up the key, the quest
  moves on.
- **Player sex**, *Has contagion*, *Expose to contagion*, *End contagion* and the scripts `player_sex()`,
  `is_female()`, `is_male()`, `has_disease()`, `infect()` and `cure_disease()` read and change the party member who
  speaks, as the other conditions of *Whoever speaks* already did.
- **Fixed: toasts over an open window looked overlapped.** Toasts stack as before, but at most four show at once (the
  next wait and come when one goes), a toast fades out within 0.3 seconds instead of standing half see-through, and
  their box is nearly opaque, so the window's title under them no longer reads as text through text.

### The editor
- A character has **Sex** (*Basics*; empty = by its look, female when its model is a race's female body or marked
  female): the one `{speaker:sir|madam}` and *Player sex* read when it speaks for the party. The creator sets it for
  the members players make; the example's twelve ready-made characters have theirs.
- *Hero & party* has **Building the party**: the step on or off, the ready-made characters offered, and whether
  players make their own members. The project check says when an offered character is placed nowhere or more than once.
- *Hero & party* has **The party's size**, 1 to 8 characters, 4 by default.
- **How hard an encounter is for the party:** an encounter zone selected on a map shows in the Inspector how hard it
  is for the game's party (its size from *Hero & party*, its level from the zone's new field **Meant for level**):
  Low, Moderate, High, or Deadly past High, by the SRD 5.2.1's XP budget per character times the party's size, with
  the monsters' XP, the three budgets and the group (for a zone with a difficulty the group the game would pick). The
  party's size and level can be changed there to ask *what if*. **Scale to the party** proposes new numbers of the
  zone's own monsters for a difficulty (the mix kept, at least one of each, never other kinds) and *Apply* makes them
  one step of the history. The agent server has the same as `encounter_difficulty` and `scale_encounter`; the script
  word `encounter`.
- **Breaking:** the setting *A companion at 0 hit points* (stays down, gets up, goes home, dead) is gone: a member at
  0 hit points is down until healed, and dies by the rules. A character has **Body weight** (*Rules*; empty = by its
  size), and a spell's *Revive* part *Without a body* (set on True Resurrection in the example and the starter library).
- The agent tool `compact_models` takes `files` (project paths, `models/x.glb`): only those model files are stored
  tightly and share a texture among themselves, the rest of the project is left as it is; without it every model file
  is, as before. The figure kit's `apply.py` gives it the kit's files, so a project's own models are no longer
  rewritten and put back. What `apply.py` keeps of the project (the goliaths' fits, the definitions files the kit
  doesn't write) is written to a file before the build (`target/kit-keep/`), so a run with `--no-build` after a
  broken-off `kit_build` reply puts it back too. `example_project/defs/diseases.ron` lost its last line break, as the
  editor writes it.

### The engine and formats
- Party members' contagions: `Companion` gains `diseases` and `immune_until` (serde defaults); `runtime/diseases.rs`
  works on a `Who` (`expose_disease`, `catch_disease`, `cure_disease`, `cure_one_disease`, `rest_diseases`,
  `disease_fit`, `member_disease_hp_lost`); `Speaker` gains `sex` and `diseases`, read by `Cond::PlayerSex` and
  `Cond::HasDisease`; `Action::ExposeDisease` / `CureDisease` act on the event's subject. `status` gains
  `memberdiseases=`, and `toasts=` says `TEXT@queued` for a toast waiting beyond the four shown. `CharacterDef.sex`
  (`Option<Sex>`, serde default; `Database::character_sex`); `WorldState::expand_text` knows `{speaker:a|b}` (by
  `WorldState::speaker_sex`, never saved). Quest steps of conditions read the party (`Game::party_conditions_met`).
  `Seat::regen` and the sitting regeneration are gone. Autoplay `builder pick NAME` scrolls a card out of view into
  it first (`Game::party_builder_show`).
- Whoever speaks (`runtime/speaker.rs`, `events/speaker.rs`): `ActionCtx::user` became `ActionCtx::subject`
  (`events::runner::Subject`: `Nobody`, `Hero`, `Member(uid)`), set from `Game::actor()` for *Interact*, *Enter*,
  *Leave*, *Unlock*, *Lock*, *Searched*, the trap events and *Looted*, and from the item's user for *Use item*; it
  travels with the actions a choice, an `If` or a script inserts. `ActionHost` gains `give_event_item`,
  `give_to_member`, `take_from_member`, `member_condition` and `event_check`; `events::speaker::Speaker` is a member as
  conditions and scripts read it (`ScriptHost::set_speaker`). `WorldState::check_as`, `passive_as`, `bonus_as`,
  `proficient_as` roll and read any stat block (`lead_check` / `lead_passive` use them); `WorldState::speaker` (not
  saved) is `{speaker}`. New script function `speaker()`; `cast_spell_action` takes its caster. `status` gains
  `dialog_by=`, its `shop=` `bag=` and its `crafting=` ` by=`; autoplay `shop bag`. New runtime texts in the nine
  languages. **Breaking:** conditions, actions and script functions that read or change "the player" now mean whoever
  set the event off: in a talk, a zone, a chest or an item's use by a party member walked alone or leading, *Has item*
  and `has_item()` look into that member's bag (a quest item in the hero's bag is not found then), *Give item* gives
  into it, and so on (see the manual's *Events › Whoever speaks*).
- Encounters for the party: `ZoneKind::Encounter::level` (serde default 0, the level the zone is meant for: the editor
  rates it at that level, the game doesn't read it); `srd::encounter::{budgets, Rating, rate, group_cap, scale_counts}`;
  editor-core `encounter.rs` (`Workspace::encounter_facts`, `encounter_scaling`, `scale_encounter`). `status`
  `encounters=` gains `=XP:low|moderate|high|deadly` after each group (for the party on the map). Autoplay: `turn ai
  player on|off` (the AI plays the hero's turns, a test word: not saved), `waitpeace [SECS]` (until no fight is on),
  `answer` (E only while a dialog shows). `scripts/balance/fights.py` plays the example's fights with parties of four
  whose turns the AI takes (a scratch copy; wins, members down, rounds; `table` writes the Markdown table).
- Party members act outside fights (`runtime/member_use.rs`): `Game::actor()` (who acts: the one whose turn it is in a
  fight, else the member walked alone or leading, else the hero) drives the action bar's lists, casting
  (`cast_out_of_fight_by`, `read_scroll_by`, `cast_from_item_by`), class features (`use_class_act_outside`), the heal
  choice (`HealPick::by`), keys on locks and the Sheet / Spells tabs. `ActionCtx::user` (a member's runtime uid while it
  uses an item): *Give item*, *Take item* and *Has item* go to its bag (`ActionHost::give_to_user`, `take_from_user`,
  `user_item_count`, which default to the hero's). A member's bag holds `inventory_size` slots plus its worn backpack's
  `bag_slots`; the member window's gear gains the back and ammunition slots. `status` gains `actor=` (after `walking=`),
  `memberbags=` (after `loads=`) and `spellbook=` inside `skills={…}`. The world as the one who acts: the walked one
  (`walked_walker`, `Mover::Walked` now climbs) goes through `climbing`, `climb_hold`, `enter_drop` (a member's jump is a
  route hop, `start_route_for`), `plan_leap` / `update_leap`, the chasm climb, furniture (a member's `npc_seat`:
  `seat_member`, `update_member_seat`), gathering (`Stroke::by`), farming, fishing (`Fishing::by`) and poisons
  (`coat_with(who, item)`, `RtEntity::coating`, a member's coated attacks); `Game::actor_check` / `actor_roll_check` /
  `actor_passive` roll what the one who acts does (`who_check` outside fights adds the light, the pace and a helper,
  `WorldState::terms_of`), `actor_darkvision`, `light_at_walked` and `notices_one` look at it. `status` gains
  `actorpose=` (after `pose=`) and `membercoating=` (after `coating=`).
- A member's own state (`runtime/member_state.rs`): `Companion` gains `hit_dice_spent`, `temp_hp`, `effects`,
  `coating` and `survival` (all `#[serde(default)]`: older saves load, their members start with all hit dice, no
  conditions and a fed day). `sync_companion_hp` writes the runtime entity's conditions and coating into the record
  (leaving a map, saving) and `build_companions` puts them back; `temp_hp_of` / `gain_temp_hp` / `soak_temp_hp` keep a
  party member's temporary hit points in its record (also soaked outside fights, `strike_entity`). Companions'
  regeneration (`companion_regen`, `REGEN`) is gone. `member_hit_dice_pool` / `_left` / `member_spend_hit_die`,
  `members_long_rest` (from `long_rest_effects`), `nourish_member` (*Eat / drink* with `ActionCtx::user`),
  `update_members_survival`, `members_march`, `member_meals` (the road's midnight). The short rest's window (`rest.rs`)
  has a row for each of the party (`rest_party`). `Game::actor_said` / `said_of` say a message for the hero or a member.
  `status`: `companions=` gains `:hd=LEFT/ALL` and `:temp=N`, `rest=short:…` ends with `>WHO` (the row chosen),
  `membersurvival=` after `survival=`; `held=` also lists the characters near a member walked alone. Play tests
  `party_state::*`.
- `ProjectConfig::party_size` (default 4). Script functions `join_party(target)` / `leave_party(target)` (the same as
  `follow` / `stop_following`, which stay), `party_size()`, `party_max()`, `party_full()`. `status` gains
  `party=N/MAX` beside `companions=`. The script API's version (`api_version()`) is 0.44.
- `WorldState::leader` (saved; the member's `map:uid`, empty = the hero). Script functions `leader()` and
  `set_leader(target)`; `check()`, `contest()`, `passive()`, `modifier()` (not of saves) and `is_proficient()` (skills and
  tools) are the leader's outside fights, as are the conditions *Passive check* and *Proficient in*. The text
  placeholder `{leader}` (the leader's name; as a dialog speaker, its portrait). `status` gains `leader=` beside
  `party=`; the autoplay word `lead` clicks the companion window's leader button.
- Each member's load: `Link::{carried, capacity, load}` once a frame (`runtime/survival.rs`), its speed in fights
  (`who_speed`) and outside them. `srd::survival::capacity_sized` (STR and size), `Load::within`. Script functions
  `item_count(item, target)`, `carried_weight(target)`, `carrying_capacity()`, `carrying_capacity(target)`. `status`
  gains `loads=` beside `leader=`, `compwin=` gains `>NAME[bag]` for the bag in the right-hand panel; the autoplay
  word `bagtab player|NAME` clicks a name above it.
- Party members in fights: `Game::played_member` / `acting` (whose turn the player plays), the camera's turn glides
  (`runtime/camera.rs`), `Game::member_use_item` (a member's Utilize / potion / scroll / wand from its own bag),
  `carried_ids`, `use_up_scroll`, `scroll_in_fight(who, …)`. **Breaking:** `Companion::ai` is gone from saves (an old
  save's `ai: true` is ignored: the player plays that member again); `turn ai NAME on|off` stays as an autoplay test
  word only (not saved). Autoplay `waitparty [SECS]` (any turn the player plays; `Game::party_turn`), `turn use ITEM`
  and `turn specs` on a member's turn are that member's, `turn cast SPELL …` casts a scroll read with `turn use`, and
  `status` `sight=` / `camera=` follow the member whose turn it is.
- A member's own: `Companion::{shape, inspiration, inspiration_armed, tactical_mastery}` (saved, serde defaults);
  `Game::member_shape` / `shape_member` / `revert_member` / `member_form_block` (a member's Wild Shape is the hero's
  way, the same entity and party member with the beast's block, not a new entity as a character's shape),
  `Game::member_race` (its race and choices: traits in `who_traits`, darkvision, size, speed, resistances, skills
  and hit points in `member_block`), `member_next_ammo` / `member_spend_ammo`, `spend_heroic` / `holds_inspiration`,
  `tactical_of` / `set_tactical`, `reactor` (who the Reaction window asks). A member's defenses in fights are its
  class block's (`who_block`: class, race and items) instead of its definition's stat block's. `status` `react=`
  gains `@NAME` when a member is asked, `shape=` lists a member's Wild Shape (`NAME>wolf:HP/MAX:SECONDSs`),
  `companions=` gains `:inspiration` / `:inspiration_armed`; autoplay `turn menu` reads the Reaction window on any
  turn, `turn inspire` and `mastery tactical …` are the acting member's in a fight. The runtime text "Only the hero
  takes shapes" became "Only the party takes shapes".
- Walking alone (`runtime/walking.rs`): `Game::walking` (not saved), `Mover::Walked`, `WorldState::walk_request`
  (not saved). Script functions `walk_alone(target)`, `walk_together()`, `walking()`; `status` gains `walking=` beside
  `leader=`; the autoplay words `select NAME|player|party` and `partyrow NAME|player [right]`; the keys *Walk as a
  party* (R) and *Walk alone: next* (Z) on the Options key page.
- Formations (`crate::formation`: `PartyFormation`, the predefined slots, `validate`, `turned`; `runtime/formation.rs`:
  the heading, the trail, the order, the hero following a member who leads): `WorldState::formation` (saved: the chosen
  id and the two own formations). Script functions `set_formation(id)`, `formation()`, `set_own_formation(n, slots)`;
  `status` gains `formation=` beside `walking=`; the autoplay word `formation NAME`; the key *Next formation* (Y). While
  the whole party walks, `Game::walked` is the member who leads (so `Mover::Walked` and everything step 1 gave the one
  walked alone are the leader's); party members' `Walker::through_hero` lets them pass the hero's body.
- Death in the party (`runtime/dead_members.rs`): `WorldState::dead` (`DeadMember`: the member's record, when and where
  it died, its body's weight, the things left on it), `WorldState::play_clock` (seconds of play, ten rounds a minute in
  fights), `Corpse::member`; the body item `body:<map>:<uid>` is made by the engine (`state::body_item` / `body_of`).
  `CharacterDef::weight`, `SpellPart::Revive::without_body`, `Size::body_weight`. Script functions `is_dead(name)`,
  `dead_members()`, `revive(name)` / `revive(name, hp)` (as a temple's priests: no body needed) and `has_body(name)`;
  `status` gains `dead=` beside `party=`. **Breaking:** `ProjectConfig::companion_down` and `DownRule` are gone (the line
  in an older `project.ron` is ignored), and `Companion::dead_at` is gone from saves (a member an old save holds as dead
  is down there, until healed).
- Building the party (`runtime/party_builder.rs`, `runtime/waiting.rs`): `ProjectConfig::party_building`
  (`PartyBuilding`: `enabled`, `ready_made`, `own_members`), `WorldState::waiting` (`Waiting`: who waits where away from
  its placement) and `WorldState::own_members` (`OwnMember`: the members the player made, their definitions, placed on
  the map `@own`), both saved with serde defaults. Script functions `wait_at(target, map[, spawn])`,
  `is_own_member(name)`, `waiting_members()`; `join_party(name)` reaches a waiting or placed character on any map. Hooks
  `party_join`, `party_leave` (every member, `own` set for a member the player made, `start` for the members picked
  on *Your party* joining at a new game's start, when the game's own toasts are left out, `def` the member's
  definition) and `waiting_talk`.
  `OwnMember` keeps the member's `background` and `god` (its alignment is its stat block's, the creator's feats are
  among its class's choices as `origin-feat-N`). A party member's spells to start with are its definition's
  `class.picks` `cantrips` / `spells` (`Game::give_defined_spells` when it joins; renames and the library's
  dependencies follow them). `status` gains `waiting=` beside `dead=`, `own=` after it, and `creator=` shows the page *Your party* (`party N/SIZE cards[…] own[…] sel:…`); the
  autoplay word `builder pick|remove|create|begin|back`. Whether a character has an event of a kind
  (`Game::listens`: talk, use) now counts the placed triggers a character away from home carries along too.
- Sway (`render/sway.rs`): a point of a closed skirt (`Sway::closed`) inside a standing collider leaves it outward,
  the way from the skirt's middle at that joint's height (where the body alone carries it) to the point's own place
  round it, keeping how far it lies beside the leg; before, it left on the side its unswung place was on, so a leg
  striding out past the hem came through the cloth. While a collider lies flat (a sitter's thighs, a sleeper) the old
  rule holds for all of them. The figure kit (`garments.py`, `KNEE_CAP`) makes the shins under a long skirt from just
  above the knee down (before: only a stretch above the hem); the robes and dresses of every mesh body and build are
  built again.

## 0.43.0-alpha.1 — 2026-12-21

### What players see

#### Game
- **Chasms and ravines (part 1, the look):** a ground material gets a **Chasm depth** (0 = none) with a **Chasm
  floor** (*Dark*, *Lava*, *Water*), a **Wall picture** (empty: a built-in rock), **A fall kills** and a **Save DC to
  catch the edge** (12; both kept for the falls of a later part). Painted, it cuts the ground out, sinks its floor that
  deep and builds rough rock walls along every curve of the painted edge (smooth at the rim, darker with depth; the
  sun's shadows fall in; a rock face only where a chasm meets the map's edge). Lava glows by day and at night, water
  is drawn as water (without mirroring the sky). A chasm can't be walked whatever its *Walking* says (it counts as
  *Low*: seen and shot across); the map screen and the minimap draw it as a void. The game and the editor's map view
  draw it alike, and a stroke in the editor builds only the walls round it again.
- **Chasms and ravines (part 2, the rules):** nobody walks into a chasm. A creature pushed toward one (a shove, the
  *Push* mastery, *Thunderwave* and the other pushing spells, a wave, *Forcecage*) stops at the edge and makes a
  **Dexterity save to catch the edge** (the spell's save DC, the shover's DC, else the material's *Save DC*): caught,
  it lies Prone on the rim; else it falls (no save for one that can't act, fliers are never pulled in). A **deadly**
  chasm takes the creature with no corpse and no loot (still a defeat for quests and experience; the hero dies). A
  **shallow** one deals SRD falling damage by its depth (1d6 per 10 ft, prone when hurt), a lava floor 10d10 fire on
  landing and on each turn there, a water floor halves the damage with a DC 15 Athletics or Acrobatics check. At the
  bottom nobody fights it hand to hand across the rim (shots and spells reach it), and it **climbs out** with a
  Strength (Athletics) check, DC 10 up to 20 ft deep and 15 deeper, taking its move in a fight (a climber or flier
  needs no roll): *Climb out* is offered to the hero (again after a slip and after loading a game saved down
  there; after *Stay* a click or E asks again), monsters try on their turns; what is drawn over a creature at the
  bottom (its health bar, conditions, damage numbers, its ring in a fight) is drawn down there with it, and the view
  looks halfway down at the hero lying there. **Jumping across** is asked: a click
  on the far side of a narrow chasm, or a move over one in a fight, opens *Jump across (N ft)* / *Stay* (beside the
  hero, clear of the landing spot and the HUD); walking never
  jumps on its own, and a gap wider than the hero's long jump says "Too far to jump.". Monsters leap a chasm in
  fights where they leap any gap. A flying hero crosses chasms; one who stops flying over one falls. A **bystander** (a
  character that is no combatant) is never pushed or dropped into a chasm and no fall or lava hurts it (it took
  falling damage with no hit points and died, the hero gaining its experience). A tile counts as the chasm's only
  when at least half of it is: whoever stands on a rim tile the chasm's outline reaches into stands on the rim, drawn
  at its height (it was drawn at the bottom without having fallen); only a body (a corpse, one dying) lies down
  there without having fallen in. New: the event
  *Fell into a chasm*, the action *Climb out*, the scripts `in_chasm`, `is_chasm`, `climb_out`, the status fields
  `chasm=` and `chasm_menu=`, the autoplay commands `chasm` (`chasm lift NAME`: how high it is drawn) and `chasmmenu`. A creature at the bottom stays there in a
  saved game.
- **Chasms and ravines (part 3, the content):** the starter library has five chasm materials (library content):
  **Deep chasm** (100 ft, a fall kills, dark floor), **Ravine** (10 ft, 1d6 falling damage and a climb, a rocky floor
  of earth), **Lava chasm** (15 ft, lava floor: 10d10 fire on landing and every turn, not deadly by itself so that
  fire resistance or flying still count), **Water gorge** (15 ft, water floor: a DC 15 check halves the fall) and
  **Mine chasm** (150 ft, deadly, the built-in rock walls fading into the dark). Bridges over a chasm are the library's
  *Plank bridge* and *Long plank bridge*: a prop walked on carries walkers over the chasm's tiles under it without any
  collision paint (the creatures' routes, pushes and falls know it; `is_chasm` is false under a bridge). On a chasm's tile
  the collision layer's *Solid* keeps everyone out and the tile stays the chasm's; *Walkable* makes it ground, and the
  project check warns about such a tile no bridge covers. A chasm's walls no longer lean over the hole or stand back
  from its floor (a light lump and a green sliver showed in the forest's ravine), and the hero at the bottom of a chasm
  is no longer hidden by a blink frozen while the climb menu holds the world. In the example, Whisperwood has a **ravine** across its north-west corner with a
  plank bridge, a narrow neck to jump and a chest on the far bank (nothing in the story needs it), and the mine's
  hall a **deep chasm** beside its walkway. The width a creature at the bottom needs to stay in sight (the rim in front
  hides it otherwise) is in the manual's recipe.
- **Water: a set way, still water, the wind and the sea** (the maintainer's decisions of 2026-12-18 after the water
  study): water that reaches no edge of the map (a pond, a lake, a moat) is **still** and no longer circles: only the
  wind moves it. Water that leaves the map runs toward where it leaves, and the map view's Terrain tool has a new mode,
  **Water's way**: a drag along a body of water sets the way it runs (one arrow a body, kept in the map's settings as
  *The water's ways*), a click shows it with *Still*, *Its own way* and *Runs north…* (command `map.water_way X Y
  DEGREES|south…|still|auto`, the agent server's `set_map_settings` `water_ways`). In the example the brook runs
  south through the village and the forest. A map has a **Wind** (*Blows toward*, *Strength*: calm, a breeze by
  default, a storm; a map setting beside the weather): it drifts and ruffles the water (a mirror when calm, white caps
  in a storm), sways the trees and bends them in a storm, slants the rain and drives snow and fog; heavy rain raises it,
  nothing blows indoors or in caves. The *Set wind* action and the scripts `set_wind`, `set_map_wind`, `reset_wind`,
  `wind_toward` and `wind_strength` change and read it in play (kept in save games; the `status` field `wind=`). The
  harbour and Gull Isle are windier. A material drawn as water can be **the sea** (*The sea*: a long swell with the
  wind, waves rolling in toward every shore, a deeper blue far out, a haze at the map's edge) with **surf** (*Surf on
  its shores*, on by default: the waves break white along every shore, run up the sand and leave it wet, by day and
  at night); the starter library's *Sea water* is the sea. Measured at 1280 x 720 (debug, NVIDIA, the frame's median):
  the harbour 1.35 ms before, 1.20 to 1.30 ms after; the village 1.70 to 1.75 ms before, 1.65 to 1.70 ms after.
- **The wizard's tower and the lighthouse: a real doorway:** a round building's door can be **set into the wall**
  (`Opening.depth`, px, the form's *Set into the wall*): the round wall (and its base) is opened over the door's width
  and height, the opening's sides and the underside of its top are lined with the wall, and the door's picture stands
  flat and straight at its back, instead of a picture bent along the curve. The example's wizard's tower and the
  harbour's lighthouse use it (10 px, the plain plank door, 32 x 50 px) on their south side (angle 0, was 45: a door
  facing the grid as the houses' do), with their portal on the doorway (village tiles 40-41, 56-57; harbour 97-98,
  69-70, the doorway's tiles walkable) and the arrival in front (41, 58; 98, 71). Inside, the round room's doorway
  (`wizard_tower_room`, used by both) is as wide and high as a door (32 x 48 px, angle 4.8 so it lies on one tile),
  and a *Front Door* stands in it with the way out left by its door, as in the houses: E in front of it or a
  right-click on it leaves the building. The three props' pictures are drawn again (example and starter library).
- **The wolf is a Meshy model (a pilot of the maintainer's): the wolf, the dire wolf, the winter wolf and the hell hound.** One
  rigged, painted model (10,000 triangles, a 1024-pixel picture, 0.9 MB) replaces the kit's blocky wolf. The wolf is real
  size (24 px, about 0.8 m at the shoulder against a person's 40); the dire wolf is it at 32 px in dark fur, the winter wolf at
  36 px in white, the hell hound at 28 px in red (each kin is a picture of its own on the same mesh: the definition's *Texture*).
  Its clips are Meshy's walk, a calm standing loop made from it, a death, and a lunge and bite and a flinch made for it by
  `scripts/art/kit/meshy_quadruped.py` (also: the model stood on the ground, every clip's feet on it, the walk's pace set to the
  ground speed; the script takes the bone names, so the next animals of Meshy's creature rig use it too). Ids, hitboxes and
  stat blocks are as they were. The kit no longer builds these four (`manifest.json`: `meshy`). **Breaking:** the old wolf's
  colour feature *fur* is gone (the model is painted); the walk plays at twice its pace, the feet still slide by a third
  at the wolf's top speed (Meshy's file has no run).
- **The bat is a Meshy model too: the bat, the giant bat (and the vampire bat, the swarm of bats) and the cloaker.** One painted,
  rigged bat (10,000 triangles thinned from Meshy's 20,318, a 1024-pixel picture, 0.8 MB with 0.08 MB of clips) replaces the kit's
  blocky one. Meshy cannot animate it, so `scripts/art/kit/meshy_flyer.py` makes every clip by turning its bones (the bones' roles
  are found in the script: spine, head, muzzle, ears, each wing's upper arm, forearm and hand, hips, legs, tail): `bat_idle`
  (hovering, wings beating, the body bobbing against the stroke), `bat_fly` (the walk: faster and deeper beats, the body tipped
  forward), `bat_attack` (a lunge and bite, the blow at 0.48), `bat_hurt`, `bat_dead` (the wings fold, it drops and lies on its
  back on the ground) and `bat_sleep` (hanging upright by the feet, head down, the wings wrapped round the belly like a cloak, a slow breath and a tiny sway; its feet hang about a tile (30 px) above the ground; no definition uses it yet: a creator names it as
  an animation with `{anim: "sleep", clip: "bat_sleep"}` in the model definition, or maps it to `idle` for a bat that hangs
  asleep). A bat always flies: idle and walk are at a hovering height, its shadow stays on the ground. `scripts/art/kit/meshy_decimate.py`
  (Blender) does the thinning. Ids, hitboxes and stat blocks are as they were; the giant bat is the same model at 20.5 px, the cloaker
  at 31.5 px in a dark picture of its own. The kit no longer builds the bat file (`MESHY_ANIMALS`). **Breaking:** the old bat's
  colour feature *fur* is gone (the model is painted).
- **The cat is a Meshy model too: the cat and the ginger cat.** One painted, rigged tabby (9,000 triangles thinned from Meshy's 18,432
  with `scripts/art/kit/meshy_decimate.py`, a 1024-pixel picture, 0.7 MB with 0.15 MB of clips) replaces the kit's blocky cat. Its
  clips are Meshy's: `cat_idle` (standing, the tail swaying), `cat_run` as the walk (a trot: the walk clip would slide by half at the cat's
  70 px a second, the run is played at 1.94 times and matches it), `cat_dead` (Meshy's death clip, which fits the cat) and `cat_sleep`
  (curled up asleep; no definition uses it yet: a creator names it as an animation with `{anim: "sleep", clip: "cat_sleep"}` in the
  model definition, or maps it to `idle` for a sleeping cat); and two made for it by `scripts/art/kit/meshy_quadruped.py` (new options
  `--attack pounce`, `--no-stand`, `--rename`, `--max-side`): `cat_attack` (it crouches back on its haunches, springs a third of a tile forward and up and swipes down with
  one outstretched front paw, the blow at 0.46) and `cat_hurt` (a flinch). The ginger cat is the same model with a picture of its own (`scripts/art/kit/meshy_ginger.py`
  turns the tabby's grey-brown to orange; the model `cat_ginger`, the definition's *Texture*). Ids, hitboxes, the 14.5 px height and
  stat blocks are as they were. The kit no longer builds the cat file (`MESHY_ANIMALS`). **Breaking:** the old cat's colour feature
  *fur* is gone (the model is painted); the ginger cat uses the model `cat_ginger`, not `cat`.
- **The ship's deck: a ship you can walk on, at sea, day and night** (the maintainer's decisions of 2026-12-18 after the
  deck study). The example's `ship_deck` (where the ship's encounters are fought) is a 44 x 34 sea map lit as outdoors
  with the new sea and a breeze, and a **cog** stands on it as props walked on (the hull's 8 x 3 tiles of deck painted
  *Walkable*, the bow narrowed so nobody stands in the rail, a mast with its sail furled, barrels, crates and deck
  lanterns that light the planks at night and are mirrored in the water). Its **stern castle** is a deck of its own, 52 px
  up, reached by **stairs**, with the **steering wheel** on it (the helmsman stands astern of it, looking toward the bow),
  its near rail in pieces and windows only on its walls; the main deck stays open for the fight. Its **hatch** (a tile
  square, drawn on the tile it is clicked on) leads to the hold, a map of its own (`cog_hold`) with a ladder back up; it
  stays shut while a fight is on (the hero says *Battened down while there's fighting on deck.*: it said *…while we're at
  sea.*, though after the fight, still at sea, it opens); after the fight the hold is open and
  the journey waits, and the way on is the `stern` exit on the castle. The old
  map (a raft of planks on a black background, bright at every hour) is gone; its spawn (`party`), foe zone (`foes`) and
  exit (`stern`) are the same zones, moved onto the cog.
  The starter library has the pieces: the **cog** (hull, stern castle, stairs, mast, near rails), a **two-master** (a
  16 x 4 tile hull, a walkable **quarterdeck** and **forecastle**, **stairs** as ramp props, two masts, near rails), the
  **ship's wheel**, the **deck hatch** and the **deck lantern** for any ship, with the German names (library content;
  the *Grey Heron* of the harbour is unchanged). A ship's near rail is pieces of its own, so only the piece in front of
  somebody fades and not the whole hull (the manual's *Maps › Ships* explains the recipe, with the rule for the deck's
  walkable tiles that keeps the hero out of the bow's rail). The models are made by
  `scripts/art/props/ship_deck_kit.py` (Blender; `-- --tiles` prints the walkable tiles). The map screen and the minimap
  draw the hulls as ships (below). The ship does not bob. *Breaking:* none (the map's uids are kept).
  The hold and the cabin are to be redesigned later (ROADMAP).
- **Fixed:** in a fight nobody played their attack clip: since the turn-based fights of 0.28 creatures stood idle
  through their attacks and the hero too. Every attack roll in a fight (the hero's, a companion's, a monster's, each
  attack of a multiattack, opportunity attacks, shots and throws, legendary and reaction attacks) now plays the
  attacker's attack clip once, facing the target (the clip chosen by what is held, as outside fights), the whole clip
  with its wind-up. What is seen and heard of the attack comes when the clip's blow lands (its hit share of the clip,
  0.1 to 0.25 s after the roll): the damage number or "miss", the hit sound, the target's white flash, hurt clip and
  health bar, a killing blow's fall or burst and a knockdown's fall; the target stands until then, and the HUD, the
  turn order and the cursor's tooltip show its hit points as they were. A shot or a thrown weapon leaves the hand at
  the blow and what it does shows when it arrives; a thrown weapon is seen in the hand until then and its pile on the
  ground from its arrival (the inventory has it gone from the roll). The rules are not delayed: hit points, conditions,
  death, the log, experience and triggers are decided on the roll as before. A question asked at the roll (Kill or Knock
  out, Divine Smite, the hero's Shield or Parry) opens before the swing: the attacker waits in its stance and the clip
  starts on the answer, the blow landing at its moment; the hero's Hellish Rebuke is asked when the blow that hurt them
  lands. A computer-run fighter's next attack or step waits for its clip to end and for what its
  attack shows (half a second instead of the pause's 0.3; a shot's flight more), `waitturn` too; `turn fast` shows
  everything at once and doesn't wait. A spell's attack plays none (casting has no clip yet) and shows as before.
- **A thrown weapon flies at its own size:** it flew as its icon at full size, a tile long (a dagger as long as a
  wolf); it is drawn at a hand weapon's size now.
- **Fixed:** the hero played no hurt reaction when hit in a fight: they now flash white and play their model's `hurt`
  clip as creatures do (with the red flash and the shake as before), when the blow lands.
- **Fixed:** a hero knocked prone (a wolf's bite) let go of their weapon as they fell: a prone figure (the hero or a
  character, awake) keeps what is in their hands, in the `die` clip's fall and lying on their side; an unconscious or
  dead one still drops it. A corpse without a `die` clip now lies in its clothes. The hero's fall was also cut short
  (their turn began a third of a second in and they stood up at once): the fight now waits for it, and a long `die` clip
  (the figures' "Dead", which staggers a second before falling) is played within a second in a fight, so the hero is
  seen on the ground; standing up at their turn plays the fall back (half a second, `bodies=` `player:rising@P`).
- **Every figure stands up by its fall played back:** characters and monsters knocked prone stood up in one frame; now
  every figure with a `die` clip rises as the hero does (half a second, `bodies=` `NAME:rising@P`), in fights and out
  of them, holding what it held, and a fight waits for the rise before the figure acts. A rise from a long clip (a
  stagger before the fall) no longer ends with a jump out of a crouch: the rest of the clip plays back quickly to its
  first frame, upright.
- **Fixed:** a hero (or anyone) who stood up from prone at the start of their turn kept a crawler's speed: "Move 8/15
  ft" for a speed of 30 (the turn's speed was taken while still prone, halved, and standing up cost half of that).
  Standing up now costs half the speed standing and the bar says so: "Move 15/30 ft".
- **Fixed:** a monster with a blade and a bow (a goblin archer) striking with its blade beside the hero was seen
  drawing its bow point blank (the attack clip was chosen by the bow in its hands): a melee attack made with a ranged
  weapon in hand plays a one-handed swing (`attack_1h`, else the plain `attack`). (By the rules it already chose its
  blade within reach and its bow farther off.)
- **Fixed:** what is drawn over a head on a deck (a damage number, a speech bubble, a quest mark) sat 13 % too high for
  the deck's height (counted without the view's slant, while the figure, its health bar and what it holds count it);
  at the bottom of a chasm all of them already agreed.
- **Fixed:** a bystander (no combatant) saved at the bottom of a chasm by an older build would have lain there for good
  (only fighters climb out): loading it stands it on the rim it fell from.
- **Fixed:** a bat looked as if it sat on the ground in a fight (at the hero's feet): its clips hovered only 0.6 model
  units, so its wings' downstroke swept the ground; the bat's clips (`bat_clips.glb`, library content,
  `scripts/art/kit/meshy_flyer.py`) now hover 1.3 (about three quarters of its height) in every clip, in fights too,
  and its bite lunges forward and a little up from there (it dipped to the target's shins).
- **Fixed:** a poison (the script's `poison()`, the action *Expose to poison*) killed a bystander (a character that
  doesn't take part in fights) and gave the hero its experience; it now leaves bystanders alone: no save, no damage,
  no condition.

- **A guide to dramatic land** (0.43, the manual's *Maps › Laying out dramatic land*, with six pictures): where tall mountains and cliff faces
  belong in the fixed view (the far sides, north and west; never the near ones, where a piece fades as a veil over the hero),
  what ends the near sides, how to run a ravine so its far wall shows, keeping rims in sight before a fight, bridges, a neck
  to jump, telling deadly from shallow, a cliff row's variants, end and corner pillar, mountain borders with a gap, and a checklist.
- **Cliffs and mountain borders** (0.43, library content, no engine change): the starter library has rock to place along
  a line (the new *Along a line* of the Place tool): three **Cliff face** looks of one length (2 tiles, about 3 tiles high) so a row
  never repeats, a **low** face, an **end** that tapers into the ground and a **corner** pillar for the outside of a corner;
  four mountain sides for a map's far borders (**Mountain ridge** A, B, with snow, and a **Mountain peak**, 176 to 238 px
  high, with cone pines on their slopes) and two low grassy **Hills** (about 50 px) for the near sides. They are models
  (`scripts/art/props/cliff_kit.py`, Blender: a density field made a mesh, painted with the Boulder's stone by a bake
  whose texture is laid on by world size, so it is as fine on a steep face as on a ledge), props that turn freely (no *Snap
  to*, no block) whose hitbox's long side is their length, with the German names. Tall pieces belong on the far sides
  (north and west) only: a tall piece on a near side fades as a whole over the hero. The example's Whisperwood has a
  mountain along its north edge behind the mine with a cliff face beside it (the manual's *Maps › Cliffs and mountain borders*). *Breaking:* none.
- **Conditions on a character without a name:** *Apply condition* / *Remove condition* and `apply_condition` / `remove_condition` find a character placed
  without a name by its definition's id (the first one on the map), as `place` already did.
- **The editor's previews:** what is about to be placed (a fence along a line, a tree, a structure, a character) is drawn pale blue and see-through, so it
  is told at a glance from the same thing already standing; a wall drawn as a block now shows its preview too (it showed only the yellow outline).
- **The old ship is gone:** the one-piece *Merchant ship's hull* and *Ship's mast* (with their three models) left the example and the starter library: the cog's
  pieces replaced them. **Breaking:** a map that still has them placed shows nothing there; the *Gangplank* stays.
- **Below deck, and the boat at Gull Isle:** the *Grey Heron*'s cabin and the cog's hold have a ship's sides instead of a house's timber frame (the hold had
  no walls at all): the starter library's new walls *Ship's side (thin)* and *Ship's side with a porthole (thin)*, dark planking between ribs under the
  deck's beam, with wall lanterns on them. Gull Isle's plank landing is gone: the ship rides at anchor off the south beach, her rowing boat on the sand
  takes the hero out to the deck, and the captain there sells the passage home to Brindle Cove or has the hero rowed ashore again; a hero who can't pay the fare may work the passage instead and steps onto the quay six hours later with one level of exhaustion (`row_to_ship`,
  `captain_isle_talk` in the example's `scripts/harbour.rhai`; the isle's map is 14 tiles longer to the south).
- **A route's own arrival points:** a route of a world map can say where the party arrives at each of its two ends (*Where it arrives* in the route's form: a
  spawn point, on the place's map or on another map), instead of the place's one arrival point: the road comes in at the gate, the ship lands at the quay. Empty
  = the place's, as before. The project check names a spawn point the map doesn't have, a renamed map is followed, and the World document's links show the
  route's own end. In the example Brindle Cove's place leads inside its West Gate (the coast road), the sea lane ends at the Long Quay and the brook at the
  fishers' jetty. *Breaking:* none.
- **The example's ships:** the *Grey Heron* at Brindle Cove's quay is the cog the voyage's fights are fought on (hull,
  stern castle with its stairs and the steering wheel, rails, lanterns, the deck's hatch down to the cabin; the old
  one-piece hull had no wheel and no way up), with the gangplank amidships; the captain and her sailor keep their days
  on the new deck. The masts at the quay and at sea are no longer things to click (they had names for the captain's
  script, and a named prop is one to use; the sail is now set and furled by the mast's own *Custom event*s,
  `emit("sail_set")` / `emit("sail_furled")`).

### The editor

- **Place along a line** (0.43, *Cliffs and mountain borders*): the Place tool's **Along a line** places any prop by
  dragging a line, each piece turned so the long side of its hitbox follows the line and its middle stands on it, the
  pieces shown where they will stand while dragging and placed as one step when the button goes up. **Spacing** (tiles,
  0 = each piece's own length) is how far apart they stand at most: the pieces are spread evenly from end to end, so a
  row has no gap at its ends; the ends go on half tiles (Shift: free) so two lines meet at a corner; R turns the pieces
  further. **Corners in one go**: clicks set corner after corner (the line and its pieces shown, a rubber band to the
  pointer), a double click or Enter places the whole line as one step, Backspace takes the last corner back, Esc
  cancels. The pieces in the preview (and a prop about to be placed alone) show their real angle, drawn as the map's
  own. Props that keep quarter turns (with *Snap to*, a block, a door: fences, hedges) are held to rows and columns:
  each part of a slanted line runs along the row or the column it follows most (no staircase of pieces), in the
  window, the command and the agents' tool alike, and the answer says so. The command
  `map.along prop ID X1 Y1 X2 Y2 [X3 Y3 …] [STEP] [turn DEG] [scenery|thing]` places a line with corners in one step
  (at most 500 pieces); agents have it as `place_objects {along, step, turn, things}`; scripts as `mapalong on|off
  [STEP]`, `mapalong done|cancel|back`, `mapdrag … hold` and `maprelease` (a picture while dragging), `mapclick` for
  the corners, and the map view's status says `along=` (with `:cornersN` while corners are set).

### The engine and formats

- **A ship on the map.** Props have the map symbol *Ship* (appended to *On the map*): the map screen and the minimap
  draw the prop's footprint as a hull pointed at its bow (the model's east end, turned with the prop), planks along it.
  The starter library's and the example's hulls (`cog_hull`, `two_master_hull`) have it; the raised decks on a hull are
  left off, the cog's castle astern of it is a *Bridge*.
- **What stands on a deck leaves the sea alone.** The water parts round the feet of decorations standing in it; a prop
  walked on (a hull, a pier's deck) and whatever stands on top of one (barrels, lanterns, rails) no longer count, so
  a ship has no pale blotches beside its hull (a hull's feet are the middle of its footprint's front edge, not where it
  meets the water; the pale spots at the feet of the harbour pier's deck are gone too). Shores and what stands in the
  water off a deck are as before.
- **A journey waits below deck.** Once a journey's fight is won, another map entered from the battle map (a ship's hold, a
  cabin) no longer ends the journey: it waits until the party is back and takes the battle map's way out. With monsters
  still standing it ends as before.
- **The World view follows events that teleport.** A *Teleport* action on something placed on a map, or among the map's
  own events, is a way between maps like a portal (its own colour; "An event of …"), with its problem said when the map
  or the spawn point is missing; a map reached only through a hatch or a ladder no longer counts as unreached.
- **The project check and decks with tiles kept free.** A prop walked on over tiles nobody can walk is a warning only when
  more than half of the tiles under it are such (a pier or a bridge nobody painted *Walkable*); a ship's bow corners and
  the tiles under what stands on a deck are left free on purpose and no longer warned about.

#### Development
- **`turn attack NAME` finds a fighter by the name shown too:** besides its name in `combat=` (a placed name, else the
  definition's id), the name the game shows (a definition's: `turn attack Goblin Archer`, words with spaces) and the
  definition's id, as the `chasm` words do. `bodies=` says `NAME:rising@P` for every figure standing up.
- **A release's notes fit GitHub's limit.** `cargo xtask release-notes` shortens notes longer than 120,000 bytes at a
  line's end and says where the rest is (the tagged `CHANGELOG.md`): GitHub refuses a release text above 125,000
  characters, which stopped the release of 0.42.0-alpha.1 at its last step. The test
  `new_project_files_get_the_extension` compares paths as the system spells them (it failed on Windows runners only,
  whose temp folder has a short name).
- **The Wilds: the old tree tops are gone from the wall.** 150 flat oak crowns of the old 2D tile sheet (the prop
  `oak_crown`, left from the tree line that once bordered the map: 127 of them stood on the rock wall, 23 inside the
  map) and the 64 small pines that stood in the wall's own row are removed; the prop `oak_crown` is gone from the
  example and the starter library (no map used it any more).
- **Autoplay `waitmap NAME [SECS]`** waits until the hero is on that map and the screen has faded in (after a loaded
  save, after a step over a map's edge), keys held with `keydown` staying held. The smoke run's save and map change
  use it: its fixed waits were too short when CI's machine drew 2 to 3 frames a second on its software renderer
  (three FAIL lines on 2026-12-18; measured: the water made no difference, the house, village and forest take as long
  a frame as before it). Tried at 1 to 2 frames a second: the step passes.
  The test `spoiled_projects_start_and_play_without_panicking` waits up to ninety seconds for a map (twenty were too
  few once on a busy machine).

## 0.42.0-alpha.1 — 2026-12-18

What 0.39.0 (*In three dimensions*), 0.40.0 (*Finer shapes*) and 0.41.0 (*A world more beautiful*) bring: 0.39.0 and
0.40.0 have no release of their own; nor has 0.41.0 (the maintainer, 2026-12-14): all are released together with 0.42.0.

### What players see

#### Game
- **The later spells' engine pieces, part 3 (the last 8 spells and 4 magic items: the library has 235 of the SRD's 339
  spells, 104 are text, none later):** the pieces, fields and variants of the forms with their help, and the spells and
  items built on them as content in the starter library and the example (SRD text in English and German, an icon and
  an impact sheet each), each cast or used in play:
  - **Teleport in a fight** (the maintainer's rule): a travel spell of one action (*Teleport*, *Transport via
    Plants*, *Word of Recall*'s return) moves the caster to a free square of the map, as *Misty Step* does, within
    its range (the squares shown on the grid; `Out of range`, `Not a free square`), anywhere for a range of Self or
    Sight; a monster with such a spell (*Misty Step*: the library's mage and archmage, who also has *Teleport*)
    hops toward its target, or away from melee when hurt. Spells of a minute or more stay out of fights, but one
    aimed at foes (*Tsunami*) can open a fight from the action bar: the hero's first turn casts it.
  - *Burst* (an attack, then a save round the target: *Ice Knife*); *Extra turns* (*Time Stop*: 1d4 + 1 turns in a
    row, `+2 turns` in the order strip, ended by touching another creature); the boon *Levitated* (up in the air,
    can't move, out of melee reach, falls when it ends: *Levitate*, *Reverse Gravity*'s 10d6, the warlock's
    *Ascendant Step*, which was text; drawn a tile and a half up, badge `LEV`).
  - Spell-made objects on the lasting areas: a prop of the project on each tile (*object*), a *cage* round the
    aimed tile (*Forcecage*, with 30 Ruby Dust), a *passable* wall that harms who passes (*Prismatic Wall*), a wall
    that *moves* away from the caster and sweeps creatures along (*Tsunami*); *Magic Circle* keeps one creature type
    out (Silver Salt, 100 gp, at the outfitter). Three new props: the force bars, the prismatic light, the wave
    (`scripts/art/props/spell_objects.py`).
  - Magic items: *Check bonus* (*Gloves of Thievery*: +5 to Sleight of Hand, named in the roll's line: `Sleight of
    Hand (+5 Gloves of Thievery)`), *Warning* (*Weapon of Warning*: Advantage on Initiative for its wearer and the
    allies within 30 ft), an item spell from a class's *list* with a *check* first and a slot spent, and *mishaps*
    by weight (*Hat of Many Spells*), a bow without ammunition (*Energy Bow*: force arrows). In the example the
    farm's chest holds the gloves (Mira asks for a Sleight of Hand trick once her cat is home), the mine's hoard
    the bow and the weapon, the spiders' hoard the hat. The Staff of Power casts *Levitate*, Boots of Levitation
    *Levitate*, adult and ancient silver dragons *Ice Knife*.
  - *Wind Walk* went to text (between maps it would be a faster journey, which no spell makes). A hero who arrives
    in the village by a travel spell is no longer walked in by the intro (its two arrival triggers ask
    `intro_due()`: a new game's first hour). Tests: the play tests `spell_pieces::teleport_in_a_fight_moves_the_caster_to_the_chosen_square_within_range_and_refuses_one_outside`,
    `a_monster_hops_with_misty_step_to_reach_the_hero`, `ice_knife_hits_and_bursts_on_the_target_and_its_neighbour`,
    `time_stop_gives_the_caster_turns_in_a_row_until_it_touches_a_foe`,
    `forcecage_holds_the_one_inside_and_pushes_out_who_stands_on_its_bars`, `a_moving_wall_of_water_sweeps_the_foes_along`,
    `a_prismatic_wall_harms_the_foes_who_pass_through_it`,
    `levitate_lifts_a_foe_out_of_reach_and_reverse_gravity_drops_them_when_it_ends`, `magic_circle_keeps_the_chosen_kind_out`,
    `the_weapon_of_warning_and_the_gloves_of_thievery_help_their_wearer`,
    `the_energy_bow_shoots_force_without_arrows_and_the_hat_of_many_spells_tries_an_unknown_spell`, unit tests of the
    parts, the item's check bonus and the mishaps' weights, the spell table's 8 new rows.
- **Four new pieces of music:** *Elden Meadow Theme* plays on the example's title screen and under its credits, *Elden
  Meadow* in the village by day, *Verdant Realm* in Whisperwood and in the Wilds, *Clash of Silk* in fights
  (`music_elden_meadow_theme`, `music_elden_meadow`, `music_verdant_realm`, `music_clash_of_silk`: in the starter
  library too, with their German titles; the harbour and Gull Isle keep *Market Day*).
- **Party members join at the hero's level, by content:** two character events, *Joined the party* and *Left the
  party*, run on the character (its definition's and its placed one's events) however it joins or leaves (the
  *Companion* action, `follow()` / `stop_following()`, the party menu's *Go home*, left behind knocked out), not when
  a save is loaded or a map entered with the party already formed. The script function `give_xp(amount, target)` (the
  amount first, the target last and optional) gives a party member experience, which levels it as the hero's does
  (its choices wait in the level-up window; the toast and a fight's log say *Dagny gains 900 XP.*; a target that is
  no party member does nothing and says so in the log); `xp(target)` and `xp_for_level(level)` read it. The *Give
  XP* action has the same optional target. The example's Dagny uses them: her *Joined the party* event gives her the
  experience she lacks for the hero's level, and she says a line on joining and on parting.
- **Dagny's day:** the old gate guard is up before dawn (the well at half past three, greatsword drill in the
  orchard where nobody watches), breakfasts in the tavern on the same stool every day, walks past Brom's grindstone
  and the east gate, sits on the market square's bench in the afternoon, has an ale in the tavern from five and goes
  to bed at half past seven. What she says follows the place and the hour (gruff at the drill, easier at breakfast,
  sleepy when woken), and she can be asked to come along at every stop (in the tavern she asks to be asked outside);
  after leaving the party she walks back into her day. The guard calls the hours at night instead of her, and her
  night-watch lantern is gone.
- **The library leaves out the ten beasts that only swim** (octopus, giant octopus, piranha, swarm of piranhas,
  seahorse, giant seahorse, reef shark, hunter shark, giant shark, killer whale) until there is swimming: a druid's
  *Wild Shape* no longer offers them. Their models stay in the library. The orphaned
  definition `hero_f` (*Heroine*) left the starter library too (its model `heroine` stays). **Breaking:** a project
  that placed one of them keeps its own copy of the definition.
- **The later spells' engine pieces, part 1 (15 more spells, the library has 211 of the SRD's 339):** seven small
- **The later spells' engine pieces, part 2 (16 more spells, the library has 227 of the SRD's 339):** three small
  generic pieces, fields and variants of the spell form with their help, and the spells built on them as content in
  the starter library and the example (SRD text in English and German, an icon and an impact sheet each), each cast
  in play:
  - *Travel* (the party goes to another map as through a portal: fade, companions, autosave; a fight is left). A
    window asks *Where to?* (the Cast window in a fight, the action bar's list outside; autoplay `turn pick K` /
    `barpick K`): the world maps' places the party has found, or places the spell names (a map, a spawn point, a
    name). It can also *mark* where the caster stands and go back there (kept in the save, `spell_marks=`):
    *Teleport*, *Teleportation Circle* (1 minute, five bottles of ink), *Transport via Plants*, *Word of Recall*
    (make this place the sanctuary / return to it); *Tree Stride* is a 500-ft step on the map.
  - A *Summon* that grows with the slot (its *scale*: AC, hit points, damage, dice and creatures a slot level above
    the spell's, the caster's spell attack bonus and DC, half the slot level of attacks, or as many as the
    spellcasting modifier; `summons=` adds AC and attack): *Find Steed* (Celestial, Fey or Fiend), *Giant Insect*
    (centipede, spider or wasp), *Summon Dragon* (a draconic spirit with a breath), *Animate Objects*; their eight
    creatures are in the library and the example. *Conjure Elemental* (a restraining spirit beside its foe) and
    *Conjure Fey* (an attack now and again as a Bonus Action) are built from parts that were there.
  - Wards on the lasting areas: *ward* (spells of a level or lower cast from outside have no effect inside:
    *Globe of Invulnerability*), *antimagic* (no casting inside, nothing reaches in: *Antimagic Field*), *keep
    out* (the creatures it hinders can't walk into it in a fight: *Antilife Shell*); the boons *Advantage* (on
    saves, attacks or checks) and *Guarded* (attackers have disadvantage): *Holy Aura*, *Foresight*.
  - The paladin's *Faithful Steed* has *Find Steed* prepared, the Temperate Land druid *Tree Stride*, the Draconic
    Sorcerer *Summon Dragon*.
  Left *later*, with the reason in [The SRD rules](Documentation/manual/19-srd-rules.md#what-the-library-still-lacks):
  *Wind Walk* (between maps it would be a faster journey, which `Travel` doesn't make). Tests: the play tests
  `spell_pieces::a_travel_spell_takes_the_party_away_and_word_of_recall_brings_it_back`,
  `a_giant_insect_grows_with_the_slot`, `the_globe_stops_a_spell_from_outside_and_holy_aura_gives_advantage_on_saves`,
  unit tests of the scale and the advantage boon, the spell table's 16 new rows.
- **The later spells' engine pieces, part 1 (15 more spells, the library had 211 of the SRD's 339 then):** seven small
  generic parts, each a field or variant of the spell form with its help, and the spells built on them as content in
  the starter library and the example (SRD text in English and German, an icon and an impact sheet each), each cast
  in play:
  - *Push* (forced movement: pushed away from where the spell comes from or pulled toward it, tile by tile until a
    wall, a drop or a creature stops it, no opportunity attack) and the boon *Compelled* (on its turns it first walks
    away from the caster, toward it, or dances in place): *Thunderwave* now pushes 10 ft, *Gust of Wind*,
    *Telekinesis*, *Compulsion*, *Irresistible Dance*.
  - *Mode* (a choice made when cast: the Cast window and the action bar ask *Which way?*, the log names it,
    `Chromatic Orb [Cold]`; autoplay `turn cast SPELL … mode M`): *Chromatic Orb* now in all six damage types,
    *Enlarge/Reduce*, *Eyebite*, *Conjure Minor Elementals*, and *Fire Shield*'s warm or chill shield.
  - *Only* (creature types and hit points a spell or the parts after it act on: "Not a creature this spell works
    on"): *Animal Friendship* (beasts), *Dispel Evil and Good*; *Divine Smite* deals its 1d8 more to Fiends and
    Undead.
  - *Kill* (dies at a number of hit points or fewer): *Power Word Kill*, *Divine Word* (its four bands).
  - A boon *on the caster* of an area spell (the detection glows; no creature around is touched or starts a fight):
    *Detect Evil and Good*, *Detect Poison and Disease*, and *Detect Magic* mended the same way.
  - *Repeat* at the start of the target's turns (damage, then the save; the spell stays as its own mark):
    *Searing Smite*'s burning.
  - The boon *Retaliate* (a melee attacker within 5 ft takes its damage): *Fire Shield*.
  - Part conditions may last rounds of their own (*Telekinesis*' Restrained until the caster's next turn, *Divine
    Word*'s hour); a target's save is said once in the log however many conditions follow.
  - Small mends on the way: a party member who joins by `follow()` while the fight goes on keeps its name and hit
    points in the turn order bar and the log (it showed *?* and 0/0), and one not yet fighting joins it beside the
    hero; the hero frame's spell slot pips wrap into a second row when they don't fit (a level-20 full caster's
    nine levels); the Evoker's *Sculpt Spells* spares 1 + the spell's level of the allies, the nearest.
  Left *later*, with the reason in [The SRD rules](Documentation/manual/19-srd-rules.md#what-the-library-still-lacks):
  *Reverse Gravity* (no height on the grid to fall up to) and *Magic Circle* (no spell-made zone). Tests: the play
  tests `spell_pieces::*`, unit tests of modes, type filters and the slot pips' rows, the spell
  table's 15 new rows.
- **Birches, dead trees, apple trees and the herb bush are 3D models:** the two birches (*Birch*, *Young Birch*), the three
  dead trees (*Dead Oak*, *Dead Leaf Tree*, *Dead Young Tree*), the four apple trees and the *Herb Bush* are built by
  `scripts/art/props/trees.py` from their paintings the way the oaks are (the painting on half-cards round a trunk, the
  crown as clumps of leaves cut from it; a bare tree is the painting's star and trunk alone; the herb bush a fan of
  cut-out cards), 160 to 224 triangles for a birch or apple tree, 32 for a dead tree, 12 for the bush. Their stumps (a
  birch's, a dead tree's) and the apple trees' and the bush's *picked* look are models of their own; ids, hitboxes, loot,
  felling, regrowth and every placed tree are as before (no map touched), and like the oaks they sway in the wind. The two
  willows and the four palms stay pictures (the maintainer, 2026-12-17: the willow's hanging curtains and the palms'
  fronds did not hold up as models). Content only (the example and the starter library); the ten props' sheets
  (`textures/painted/birch.png` and the like, ten each in the example and the starter library) are gone, their pictures for
  the editor are `icons/props/<id>.png`. **Breaking:** none for saves (props keep their ids and states).
- **Fights fixed by the SRD 5.2.1 (paladin, unarmed strike, HUD, companions):** *Paladin's Smite* keeps the spell
  *Divine Smite* always prepared and casts it once a long rest without a spell slot; after a melee hit the Reaction
  window offers it once (*Divine Smite (no slot)*, else *(slot N)*) instead of a class feature's row beside the spell's,
  and every smite spell gets a row of its own (Shining Smite was hidden behind Divine Smite's lower slot). Content
  and engine: the class's *Paladin's Smite* in the example and the starter library is *Always prepared* + a resource
  + an action casting the spell (no longer the `Smite` effect); an action casting a smite spell is no class action of
  its own. An unarmed strike deals 1 + STR bludgeoning (was 1d4 + STR; a monk's Martial Arts die as before). The
  status frame shows the hero's **armor class** beside the name (`AC 16`, as the sheet counts it), where the old
  *DEF* stood. A companion left to the AI drinks a healing potion it carries below a third of its hit points (its
  Bonus Action; it overlooked potions whose healing is in their magic parts, as the Potion of Healing's), the log says
  *Dagny drinks Potion of Healing.*. The turn order bar stays right of the hero's frame: its boxes narrow with many
  fighters, then wrap into rows. A companion placed with a name of its own (`dagny`) goes by it in the turn order bar,
  the fight's log and its windows (*Dagny*, was *Town Guard (female)*). *Heroes' Feast* ends Poisoned and Frightened
  on those it is cast on (its immunity kept only new ones off). Areas already hit companions in them: a wizard's
  Vitriolic Sphere sparing Dagny is the Evoker's *Sculpt Spells* (level 6), which spares every ally of an Evocation
  spell with a save.
- **Content round (2026-12-17):** *Dagny* is a level 1 human fighter with the fighter's standard kit: her own definition
  `dagny` (the placed Dagny used the town guard's) has the class and level, the creator's kit (chainmail and greatsword
  worn and shown on her model, flail, eight javelins and a dungeoneer's pack in her bag), a level 1 fighter's numbers
  (AC 16, 12 hit points) and her fighting style; she joins at level 1 and levels with the shared experience (the
  script no longer gives her a chain shirt and shield or sets her level). *Brookwen's shrine* heals only what is missing
  (no "+20 HP" at full health; its text says so). The library's *Skeleton* loses the Restrained rider on its shortsword
  (the SRD 5.2.1's has none). The effect pictures of *Haste* (streaks and a double chevron), *Jump* (a slim arc) and
  *Longstrider* (strides) are redrawn without the crossbar look. The harbour's *lighthouse* has its door (34 x 54 px)
  on the side the camera sees (angle 45) and an entrance: the new map `lighthouse` (the keeper's room), reached by
  walking into the door, comes out in front of it. Content only.
  Vitriolic Sphere sparing Dagny is the Evoker's *Sculpt Spells* (level 6), which spares 1 + the spell's level of the
  allies in an Evocation spell with a save (the nearest to the caster; it spared every ally before the later spells'
  pieces below).
- **The wizard's tower: a door that shows and clean floors:** the tower's door now stands on the side the camera
  looks at (angle 45 round the wall, 36 x 58 px instead of 30 x 46 at the edge of its silhouette; the lower window
  that was there is gone), with its portal and the spawn in front of it moved to the south-east of the tower
  (village tiles 42-43, 57 and 43, 58). The three floors' ground (`wizard_tower`, `wizard_tower_upper`,
  `wizard_tower_top`) is painted as a circle that ends inside the wall (an 8 px cell ground: radius 5.75 tiles
  under a ring from 5.5 to 6), so no floor cells stick out under the low near wall as they did; the ground floor
  keeps its doorway strip. Content only (the starter library's *Wizard's tower* has the new door, the example's
  maps the new ground); the other round building, the harbour's lighthouse, stands on a paved quay on purpose and is
  unchanged.
- **The old mine's two hard fights tuned for the party:** replayed by autoplay with the intended party (the hero at
  level 3 with Dagny, fighter and wizard, five dice seeds each), the spider lair (Moderate) was won 2 / 5 by a fighter
  and 1 / 5 by a wizard and the north hall (the mine's High fight: Grumbold, the cultist and the rats) 0 / 5 and 3 / 5.
  Now the lair holds one giant wolf spider beside the lair's own (the two rats are gone) and the lake's bat zone (the
  mine's depths) is narrower and the lair's zone moved east, so the two groups stand more than twelve tiles apart and
  no longer join one fight; the hall's rats are one giant rat (were four) and the rat nest's zone is smaller and
  lies in the corner of the south-west room, out of reach of the hall. Grumbold and the cultist are as they were.
  Content only (`example_project/maps/mine.map`, `mine_depths.map`). The lone hero stays out of the tuning.
- **No cross shapes as religious signs:** the *Defense* feat's icon (a shield with a gold cross, the Cross of
  St George) shows a gold boss instead (`icons/feats/defense.png`, in the example and the starter library); the
  village follows Brookwen, whose sign is three waves, and nothing else of the example or the library bears a cross as
  a sign (plain plus-shaped healing icons and bandages are not meant).
- **The wizard's tower's prop icon shows the new door:** `icons/props/wizard_tower.png` is drawn again from the
  building with the door on the south-east side (example and starter library).
- **The look of pointing and of locks:** what the pointer marks is outlined along its shape instead of framed by a box:
  a coloured line a few pixels wide (3 at 720 lines, wider on taller windows) round its whole silhouette, also where
  something stands in front of it, also turned (free placement), for props, characters, items on the ground and a
  building's doorway; pale gold for what can be used, steel blue for something locked, red for a foe (in a fight, on
  the hero's turn, whoever the turn's cursor is on). The colours come from the skin (`skin::Outline`). The padlocks
  over locked chests and doors are gone: pointing at one shows *Locked* in a small popup over it, and what a lock says
  when nothing can be tried (the key missing, a jammed lock, "The lock holds.") appears there for a moment instead
  of a toast. Using a locked chest, door or gate (E, a click, a right-click walk) no longer tries the key, picking and
  forcing by itself: a **lock menu** beside it offers only what can work now (*Use the KEY*, *Pick the lock (DC N)*
  with thieves' tools, *Cast Knock* when prepared with a slot, *Force it open (DC N)*, *Leave it*), with the lock's
  own *Locked text* under its title; Up / Down and Enter or a click choose, Esc, a right-click or *Leave it* leave it;
  the world waits meanwhile. A failed pick or force jams the lock for a while and leaves it out of the menu. The
  *Unlocked* events and the lock's *On unlock* run as before. Autoplay: `lock key|pick|knock|force|leave|N`; `status`
  prints `outline=`, `lock_menu=` and `lock_note=`. The editor's map view outlines the selection in gold and what a
  click would select in white the same way (flat things, a rug, keep their frame).
- **A jammed lock says so also when it has words of its own:** a lock with a *Locked text* showed that text instead of
  "The lock won't give. Try again later." when a failed pick or force held it, so the player never learned why picking
  and forcing were gone. Now the reason comes first in the popup, the lock's own words under it (smaller), and the lock
  menu, when it opens with something else to try (the key, Knock), says the jam above the lock's words (`lock_note=`
  prints both, `REASON / TEXT`).
- **Autoplay's `turn attack NAME` walks toward a foe beyond this turn's walk** (round walls and fences, by the walking
  distance the computer's characters use) and prints `closer`; before, it printed `ok` and the hero stood still, so a
  scripted melee hero against archers that keep their distance never struck. `turn … nearest` names the nearest foe
  still standing.
- **Slim arrows:** an arrow in flight is a slim shaft with a small head and fletching, 22 x 5 world pixels (a tile is
  32), drawn at that size; a crossbow's bolt is 15 x 5, a dart 12 x 5, a blowgun's needle 10 x 3 and a sling's bullet
  the stone it was. Before, a shot was a 32 x 32 icon of its weapon's ammunition turned along its way. The pictures are
  drawn by `scripts/art/shots.py` (`icons/shots/`, starter library and example), and every ranged weapon of both names
  one; spells' bolts are their own animated sheets as before. `status`'s `shots=` names a weapon's shot by its
  picture (`arrow:…`).
- **Spawners count their *After time* in minutes of the game's clock, and nobody comes back during a fight:** a
  defeated character of a spawner or encounter zone with *After time* used to return after its seconds of real time,
  counted every frame and in a fight by its rounds (a giant rat of the Wilds' 30-second zones was back after five
  rounds, while the fight still ran). The time is now *Minutes* of the game's clock (`Respawn::After { minutes }`, 60
  when left out, the editor's *Back after (minutes of game time)*): the spawners count what the clock moved on, so
  walking around, sleeping, resting, travelling and a fight's rounds count and a paused game (the pause menu, the map
  screen) doesn't; a sleep of eight hours brings back everyone due within them (before, every sleep brought everyone
  back). While a fight runs on the map nobody appears; who is due comes back when it is over, still never within three
  tiles of the hero. Waiting returns are still not saved (the group is full again when the map is entered). Every
  *After time* zone of the example is an hour now: in the Wilds the 30 encounters `spawner_*` that had 30 or 45
  seconds, `practice` (8), `wolves_0` to `wolves_5` (90), the bats' spawners `bats_0` to `bats_3` (60) and
  `orc_camp_m` / `orc_camp_f` (120); in the forest `goblin_camp` (90). The agent server's zone tools take
  `{"After": {"minutes": 60.0}}`.
- **Texture detail follows the view (Options › Graphics › *Texture detail*):** *Automatic* (the default) sends the
  ground's pictures and the 3D models' textures to the graphics card from the mipmap level the window and the *View
  size* can show, never with fewer than one texel to a screen pixel, so the world looks as at *Full*; *Full* keeps
  everything, *Half* and *Quarter* leave out at least one or two levels for cards with little memory. A larger window,
  *Closer* or photo mode's zoom take finer textures at once, a smaller view coarser ones two seconds later or at the
  next map change. What another detail needs is made on threads beside the frame while what was there is drawn: the
  ground's atlas (not at all when it would leave out the same levels), and every model's texture on the card (a model
  that let go of its picture reads it again from its file), sent to the card three a frame; then the textures made for
  the detail before go. The dialog's portrait, the creator's and the character window's figure are drawn at full detail while they show,
  also of a whole model without colour features that let go of its picture once its map texture was made (the example's guard's bust in
  the village's intro was up to 56 of 255 levels softer than at *Full*): its picture is read again beside the frame while the close view
  shows, its full texture (about 5 MB on the card for the guard) let go of two seconds after no close view showed the model. The
  editor, its Play tab and the tests always draw at full detail. Saved with the other settings (`texture_detail`);
  `status` says it as `texture_detail=`, `RUSTPG_TEXTURE_DETAIL` sets it for a run, `RUSTPG_PERF` says each change
  (`[perf] detail plan=…`, `detail step=textures|ground_atlas`) and the plan with every `held_more` line (`detail=`);
  autoplay's `detail auto|full|half|quarter` sets it for a run. Its texts are in all nine languages.
  The painted pictures standing on the map (trees, bushes, rugs, crops: sheets of 2 texels per world pixel and more
  that only props, beds' covers and crops name) follow it too: their textures are the picture made smaller and stand
  for its size, so nothing that draws them changed. The game no longer makes textures for sheets it draws only in rare
  cases: the pictures of buildings' walls, roofs, doors and windows (24 sheets in the example, read from their files
  by the buildings; their textures were never drawn) and the pictures of props drawn as 3D models are made when
  something first draws them. Together, the card's textures in the example (*Automatic*, 720p / 1080p / 1440p):
  village 611 / 655 / 802 MB before, 298 / 341 / 545 after; forest 536 / 570 / 690 before, 222 / 256 / 433 after;
  harbour 755 / 783 / 892 before, 441 / 469 / 635 after (the sheets 393 MB before, 80 / 80 / 136 after). A ground
  atlas made for another plan goes to the card in parts over a few frames (at most 24 MB a frame) instead of at once.
  `texture_detail=` says the sheets (`sheets=N0/N1/N2/N3:later=N`), `RUSTPG_PERF`'s `held` line
  `sheets_map_gpu_mb=` and `sheets_unmade=`, and `detail step=sheets`, `map step=ground_upload`,
  `map step=sheet_on_the_spot` the work.
- **A house's windows follow its lamps inside:** at night a building's windows stay dark outside once the hero has
  left every lamp, candle and hearth inside it out (the map its door leads to), and glow again when a light there is lit;
  a house never entered glows by the hour as before, and *Windows lit at night* off still keeps one dark. Kept in the
  save game (`WorldState::lit_inside`); `status` says it as `lit_windows=GLOWING/ALL,out:MAP`. Scenery with a light
  can't be put out, so the example's houses have their wall torches placed as props now (below) and every house
  can go dark. A house's windows glow while a light burns on any of its floors the hero has seen (its upper floors
  and cellar: the insides the stairs of its door's map lead to; `WorldState::inside_ways`), and lamps whose state
  follows the clock light them outside at their hours at once (`WorldState::lit_hours`), not only as the hero left them.
- **Lights a player can put out and light again (starter library and example content):** the *Candle Stand*, *Wall Torch*,
  *Candles on a table*, *Three candles on a table*, *Fireplace* and *Brazier* take E or a click (an *Interact* event
  toggling their *lit* and *out* states); at the *Kitchen Hearth*, *Bread Oven* and *Forge* E asks to use the fire, put it
  out or leave it, and lights an out fire again. The table candles got an *out* state with models without flames
  (`table_candles_out_3d`, `table_candles_three_out_3d`, made by `scripts/art/props/table_candles.py`). Every wall torch (and the
  chapel's table candles) of the example's interiors, and of the library's `plan_*` floor plans, is a placed prop now (the same
  spot and facing, *Make interactive*), so every house the hero can enter can be put in the dark and its windows follow.
  Lit, the rooms look as before. German texts added.
- **The wall lantern and the candle ledge can be put out too (starter library and example content):** like the other lamps
  they have a *lit* and an *out* state and an *Interact* event, E or a click (right-click walks to the tile in front of
  them first) puts them out and lights them again; out, the lantern's panes are dark and the ledge's candles have no flames,
  and nothing glows or lights. Their out models (`wall_lantern_out_3d`, `candle_ledge_out_3d`) are made from the lit ones
  by `scripts/art/props/lamps_out.py`. A house with one of them inside can go dark outside like the others. (No interior of
  the example holds either of them: the only wall lantern of the example is the mine's scenery; the floor plans use the
  ledge as scenery in dungeon structures.)
- **Floor plans and interiors a walker can get through (content):** every floor tile of the starter library's 28 floor
  plans (`plan_*`, cellars included) and of the example's 21 interior maps was checked with the game's own walking model (a
  new test, `walkable_interiors`: collision, solid props, thin walls' cut edges, `path::reachable` from the doors, stairs and
  spawns). 13 plans and 13 maps had corners, nooks or strips no walker could get to, mostly a candle stand, chair or barrel
  in the one-tile way: they stand in the corner itself or a tile aside now (the same in the library and the example, uids
  kept); in the bakery (and `plan_bakery`) a thin wall piece of the store room is gone and the dough table stands against
  the south wall, in the tavern's upstairs and `plan_inn_rooms` a wall piece beside the bed is gone, the finn cottage's fish rack
  is half a tile along, in `plan_apothecary_b` a wall piece is gone and the potion shelf a tile along.
- **`plan_apothecary_b`:** the workroom's herb rack stands against the north wall, so the strip of floor behind the
  rack and the alchemy table is no longer closed off (the hero could neither get in nor out).
- **Cellar stairs can be clicked:** the stairs of the tavern's and the farmhouse's cellars (and the ways back up) take a click
  as the tavern's upper stair does; before, clicking them did nothing. Greta no longer shuts the tavern's kitchen off from
  the cellar stair (the keg rack stands at the kitchen's east end), and the mill's bedroom door no longer opens onto its exit mat.
- **The travel screen during a paid passage** no longer says `closed="The fare..."` in `status`: on the way it
  shows the journey's route and hours, its fare already paid.
- **Model textures repeat where the model asks for it:** a glTF texture whose sampler says *repeat* (or
  *mirrored repeat*) and whose texture coordinates go past its edges is drawn repeated, as Blender shows it,
  instead of stretching its edge pixels: the example's fence sections, rock cliff and wooden post showed streaks
  and now show their planks and stone. A texture used only inside its edges stays clamped (no seams where the
  filter would blend the opposite edge in); of a dozen models drawn before and after, only those four changed.
- **Companion orders on B:** the companions' orders menu opens with B by default (it was G, which is also
  *Drop item* in the inventory, so the Controls page showed G twice; O, the first choice, is the *Quest
  glance* plugin's key). A key the player bound in Options stays as it is.
- **The Japanese Controls rows read evenly:** *Interact / confirm* showed as 「調べる /決定」 (the half-width
  slash between spaces drawn lopsided among Japanese characters); it and the rows *Back / close*,
  *Sneak (on / off)* and *Minimap (show / hide)* take the full-width slash 「調べる／決定」, as the
  file's other Japanese texts do. The same four rows in Simplified Chinese (「互动 /确认」) take it too:
  「互动／确认」.
- **`place` finds a character by its definition:** `place("giant-rat", 12, 8)` (a script's, the
  developer console's) puts the first character of that definition on the map there when none is
  named so, as a spawner's characters and others placed without a name are.
- **Mouse and keyboard only:** games made with R(ust)PG2D are played with the mouse and the
  keyboard, as the computer role-playing games the engine is made for (the user's decision of
  2026-12-01); controllers, consoles and the Steam Deck are not supported. Every piece of gamepad
  code is gone: the gamepad's buttons, sticks and their bindings, the button pictures in hints
  (hints name the keys), the controller column and the *Button style* option of *Options*, the
  photo mode's controller line, and the `gilrs` dependency with the
  `libudev` it linked on Linux (the packages, CI and building from source no longer need it). A tap
  on a touch screen still counts as a click; nothing more is made for
  touch.
- **Speech bubbles go with the hidden interface:** with the interface hidden by H a character's
  speech bubble stayed on screen; it is hidden now and back when H shows the interface again. A
  script's `hide_ui()` and a cut-scene keep the bubbles: the scene's people still speak (`status`:
  `barks_shown=`).
- **A bed gives a long rest of 8 hours:** lying down in a bed passes 8 hours from that moment,
  whatever the hour, instead of sleeping until 7:00, and it is the same long rest as the *Long rest*
  action and `long_rest()` (hit points, spell slots and class resources, half the hit dice, a level
  of exhaustion less; one in 24 hours as before: a second sleep within the day passes its 8 hours
  without them). The bed asks "Sleep for 8 hours, until 22:00?"; waking, the hero reads how long
  they slept ("You slept 8 hours.", "You feel rested." only when the rest counted). A bed's
  *Furniture* has the switch **Long rest (8 hours)** (`UseSpot::long_rest`, on by default, also for
  beds saved before): off, the bed sleeps until its *Sleep until* hour as before. Every bed of the
  example and the starter library is a long rest.
- **A fallback font no longer redraws the Latin text:** a game that added a CJK font only as a
  fallback (for its Korean, say) drew every text in that font, since it has Latin letters too. A
  role without a font of the project now keeps its built-in font for what that has and takes the
  fallbacks for the rest, before the built-in CJK fonts; a role with its own font is as before.
- **The example's logo redrawn:** *Emberbrook* on the title screen and in the intro is lettered in
  Cinzel, gold over ember with a thin rule, drawn at 800 x 200 and shown at half size (it was a
  pixel sign of 100 x 23 shown four times as big); `scripts/art/ui/emberbrook_logo.py` writes it. The
  starter library's `title_logo` is the same picture.
- **Round trap zones by their round edge:** a trap in a round zone is noticed, searched for and
  disarmed by the tiles of its circle or ellipse (where it springs), no longer by its rectangle's
  corners, and a found one is outlined as its circle or ellipse.
- **A legend on the map screen:** under the title's cartouche it names the symbols the map shows
  where it is explored, the player's pin and a quest's flag, in the game's language (every built-in
  language; the runtime's Japanese and Chinese fonts cut again for its words); it is left out where
  it would crowd the map. `status` prints its rows in `worldmap=` (`key=`).
- **The fight's cursor at the hero's first turn** stays on the hero's tile (or on the target of the
  move that started the fight) while the pointer rests, as at every later turn; it jumped to the
  resting pointer one frame into the first turn.
- **The world map's untested paths played:** the play test `world_paths` meets an encounter by
  plain chance (the example's coast road with seeded dice: none on one seed, the fight on another),
  runs a route event by chance as a common event and a script function that turns the rowing boat
  back (`journey_turn_back`, `journey_vehicle`: the boat ends where it set out), has the boat refuse
  four people and 325 lb, gives and takes vehicles as quests' rewards and asks `has_vehicle`,
  `vehicles`, `vehicle_place` and `journey_vehicle` from a script (nothing changed in the game).
- **Metres and kilograms in every language but English** (the maintainer's decision of 2026-12-06:
  the SRD's metric editions, 5 ft = 1.5 m, 1 lb = 0.5 kg, 1 mile = 1.5 km): the game's own texts
  show lengths, weights and distances in the player's units: the character sheet's speed and
  *Carried*, the fight's movement line, spell ranges and areas, weapon ranges and thrown ranges, the
  creator's walking speed, darkvision and item weights, the bestiary's speeds, spell effects (speed,
  senses, flying), the Ready window and a fall. One formatter does it (`lang::feet`, `pounds`,
  `miles`, with the language's decimal comma); a language file says its units (`units: Metric`, the
  eight built-in languages besides English; a project's file may choose `Imperial`), the words come
  from `unit:` entries. The rules and scripts keep counting in feet and pounds. `status` prints
  `units=`. The spell window's casting time, range and area shape go through the translations too
  (they were always English), and so do the abilities' abbreviations (`STÄ`, `GES` in German), the
  armor class, hit points, challenge and the difficulty class in spell effects, the fight's target
  line and the item stats, and the letter of dice (`1W10`, `3/3 W10` on the sheet). The German of
  the example and the starter library is metric throughout (9 m, 0,5 kg, 4,5 km/h).
- **Hit points come down to a lowered maximum:** a script making the hero a class with a smaller
  hit die (and anything else that lowers the maximum: Constitution, a disease, exhaustion) left
  them above it (`10/6`).
- **Condition badges in the player's language:** the badges over heads and on the HUD (`PSN`,
  `SPD`, `FIR`…) come from the language file (`badge:KEY`, in every built-in language: German
  `GIF`, `TMP`, `FEU`); one cut from a damage type, a skill or a spell takes its translated name's
  first letters.
- **Decimals in the player's language:** the numbers players read with a decimal (the character
  window's attack time and reach, food and water on the sheet, the photo mode's zoom, travel hours)
  take the language's decimal mark through one formatter (`lang::number`): German `0,35s`,
  `0,8 Felder`, `Zoom 1,2x`. `status` keeps the point.
- **One English word, a translation per place:** *None* is said by place (`None (piece)`, `None
  (background)`, `None (conditions)`: German *Ohne*, *Keiner*, *Keine*) through `lang::tr_ui_in`;
  English weapons no longer show *Light (weapon)* for a light weapon. German: the weapon property
  *Reach* is *Weitreichend* (the SRD's word), the attack window's *Strike* *Zuschlagen* beside
  *Werfen*, the view size *Wider* *Weiter weg* (no longer *Weiter*, the word of *Next*).
- **A spell's header line in the player's language:** its components and duration are collected for
  translation and shown translated (the example and the starter library in German: `V, G, M` by the
  German SRD's letters, *Unmittelbar*, *Bis zu 1 Minute*); the list's ritual and concentration marks
  are `R` and `K` in German, and the level-up's spell choice says *Zaubertrick* instead of
  *cantrip*.
- **A game written in German has German menus:** a game played in the language it is written in
  (the Languages page's *written in*, e.g. `de`) showed the runtime's own texts (menus, HUD,
  windows) in English; they now come in that language when the engine has it (or the project's
  file for it has a `ui` part), and the game's own texts stay as written.
- **Clips for what a figure holds:** a figure carrying a prop plays its model's `carry` standing and
  `walk_carry` walking (the arms around the prop instead of swinging beside it), and out of a fight
  with a spear or polearm in hand `rest_spear` and `walk_spear` (the weapon held upright instead of
  level at the hip), where its model maps them; the editor offers the four names under *+ Animation*.
- **Runtime texts that stayed English or read wrong, mended in the built-in languages:** the
  question before leaving downed companions behind and its answers (English in every game until
  now); the fight log's line when a condition ends, one text with its values so a language puts
  the condition where it goes; the Controls page's orders, quick save and quick load rows; and
  words for their place: the Options' switches in Spanish and Italian, an action's *Free* in
  Russian, Japanese and Chinese, a spell's range *Sight* in Polish, Russian, Japanese and Chinese,
  the weapon property *Reach* in Japanese, the tabs in Chinese.
- **Round buildings: towers and round rooms:** a building may be round (`round` in its *Building*
  section: the ellipse inside its hitbox, a circle when square), with a *Cone* or *Dome* roof beside
  Gable, Hip, Shed and Flat (a round building shows a box roof as a cone, a box building shows
  *Cone* and *Dome* as a hip roof) and doors and windows by their *Angle round the wall* (0 = south,
  90 = east). The walls are a ring drawn round, the collision follows the round wall (scenery; a
  round building placed as an object keeps its box), the tower fades when the hero is behind it,
  its windows light at night, and the ink map draws it as a tower (legend *Tower*). With *Round
  room's wall thickness* above 0 the building is an open **round room** without a roof: a ring of
  pieces about a tile of arc each, a doorway a walker passes where it fits (two tiles, 64 px, always),
  windows on its inside, and the pieces in front of the hero go down to a kerb as wall blocks do.
  Rooms stay off the ink map. A narrow doorway that is no tile wide and does not line up with a tile
  column is walked through with the keys, not by a click.
- **A mirrored building's collision turns with it:** the hitbox of a non-square building placed
  mirrored was not mirrored, so the hero could walk into its drawn wall and stood outside a wall
  that was not drawn; it, and the building's outline on the ink map, are swapped about the middle.
- **Nobody is talked to through a wall:** *E* reaches across a counter or a stall (a solid that is
  not marked high) but no longer through a wall; someone behind a round room's wall is reached
  through its doorway.
- **Quest markers go with the interface:** the golden markers over quest targets, the arrows at the
  screen's edge and the **!** over quest givers are no longer drawn while the interface is hidden
  (H, a script's `hide_ui()`, a cut-scene); `status` has `marks_shown=`.
- **Shift+Tab goes to the previous tab:** in the shop, the creator's store, the fight's action bar, travel
  and every window with tabs Shift+Tab stepped on like Tab. Tab with Shift held is now *Previous tab*
  (and not *Next tab*), until the player gives that action a key of its own; the Controls page shows
  it as Shift+Tab.
- **Esc breaks the aim in a fight:** while choosing a target or a tile for an attack, a spell or a class
  action Esc cancels the aim and no longer opens the pause menu on top of it (the aim stayed); Esc with
  nothing aimed opens the menu as before.
- **The fishing window's hint no longer overlaps its bars:** while reeling in, the hint line sat on the
  *Reeled* bar; the panel is laid out from the frame's inset and the hint's measured lines (it grows
  by a line when a translation wraps).
- **A mirrored building's door is picked where it is drawn:** the pointer, a click and the drawing order
  still used the unmirrored shape of a building placed mirrored (its door was found on the wall that
  is no longer there); they, and the window lights hidden behind it, follow the mirror now.
- **A bed wakes the hero at the minute it said:** *Sleep for 8 hours, until 06:10?* and *Sleep until
  07:00?* counted their hours when the question was asked, and the minutes it stood open (the clock
  runs meanwhile) came on top: the hero woke a few minutes late. The wake-up is fixed when the
  bed asks, to the minute the question names.
- **Large grounds without a visible repeat, and shallows** (two new ground material options, both
  optional, a material without them looks as before): a **second texture** mixed into the first in
  soft patches that wander over the ground (*Patch size* in tiles, *Second texture's share*), and a
  grey **detail picture** multiplied over it very large (*Detail size* in tiles; mid grey changes
  nothing); and a **shore fade**: near its border with other ground a material turns toward a
  colour, fading out over a width in tiles (*Strength* at the border), smoothly along the painted
  shoreline, strongest at the border and falling off quickly (a narrow brook keeps a deep middle),
  in the game and the editor's map view while painting. A material that **lies over
  its neighbours** (a deck, a pier, a bridge) is no border for them: the water along a pier stays
  deep. The starter library's and the example's grass, meadow and sand have slightly drier or
  warmer patches and the detail picture (dirt the detail picture), their water lighter and greener
  for two tiles toward the shore, and the plank deck lies over its neighbours.
- **Arrows and spells fly from the hand to the chest:** an arrow, a bolt, a thrown weapon or a spell's
  bolt flies in a straight line from the hand that shoots, throws or casts (a creature without hands:
  the front of its body at its chest's height) to the target's chest, at whatever height each stands
  (a pier's deck, a bridge's top, a troll, a halfling), turned along its way as the screen shows it;
  a miss passes clear of the target as the screen shows it, over its head or beside its shoulder
  (farther from a big creature, nearer a small one), and flies on; a hit that a reaction turns into a
  miss after the shot left (Shield) flies past the same way, and the hero's reaction window holds the
  shot in the air until it is answered. They flew at a fixed height over the ground before, from the
  feet's tile to the target's. A spell at a spot or an area flies to the ground there, and its impact
  shows when the bolt gets there (where the bolt ends when a spell attack misses), no longer at once;
  the dice, the damage and the turns are as before. The sprites a script sends flying leave from the
  hero's hand too. The status field `shots=` lists them.
- **Piers and bridges to stand on:** a prop can be **walked on** (`walk_on` in its definition, *Walked
  on* in its form: a height, a shape along its facing, *Flat*, *Ramp*, *Arch* or *Sag* with a dip,
  and a footstep sound of its own). Whoever stands on its hitbox is drawn standing on its top, with
  their sun shadow on the planks and the deck's shadow on the water under it; so is what stands or
  lies there (dropped things, barrels, lamps and their lights), and the marks drawn on the ground
  rise with it (a fight's tiles, rings and path, the pointer's tile and path, quest markers, health
  bars, barks, damage numbers, areas of spells). The pointer, a click, right-click and a fight's aim
  find the top where it is seen, in the editor's map view too. Only the drawing rises: walking,
  paths, fights and saves stay on the flat map's tiles (nothing new is saved), so a pier over water
  stands on tiles painted *Walkable*. `status` says `deck=` (the height under the hero and how many
  decks the map has). A map without such props draws as before.
- **Two movement keys walk along a row of tiles:** up and right (and the other pairs) walk the map's
  north, east, south or west straight along the diamonds' edges, as the Player's guide says; they
  walked 45° on the screen, which drifts across the rows (from the harbour quay's (19,17) up and
  right for 1.5 s ended at (17,11), now at (19,10)).
- **A bow walks to where it sees the foe:** a click on a foe out of reach in a fight (and autoplay's
  `turn attack`) walks to the nearest tile from which one of the hero's attacks reaches it (a bow:
  in range with a line of sight, the one with less cover first), no longer always up next to it: a
  foe hidden behind the harbour's fish stall was shot from beside it, at disadvantage.
- **A save loaded right after *New game* doesn't play the new game's intro:** loading clears the events
  still waiting to start (the new game's intro among them), so they no longer ran on the loaded game.
- **A move route waits only for someone who can walk:** a route's step that moved a character away, out of
  sight or a prop (which nothing moves) waited for ever, and so did an event waiting for the route; the step
  now ends as a blocked one does.
- **A cut-scene keeps time in a slow frame:** below 20 frames a second, a frame of a cut-scene is played in
  up to four steps of at most 0.05 s, so its moves, waits and camera keep real time (the rest of the game
  still plays a slow frame as one capped step).
- **`--help`, `-h` and `--version`** print the usage or the version and end, for the game and the editor
  (the editor started a window with them; the game read `-h` alone).

#### The rules of play by the SRD 5.2.1
The first part of the move to the SRD 5.2.1 (*The rules move to the SRD 5.2.1*, part 1: the rules of play):
- **One spell with a spell slot a turn:** after a spell that spent a slot (the hero's, a companion's, a monster's),
  another slot spell that turn is refused ("One spell slot a turn"); cantrips, scrolls and a monster's innate
  spells don't count.
- **A long rest gives all hit dice back** (before half), and conditions with a duration run on through the hours
  rested instead of all ending; it still takes one level of exhaustion away.
- **The actions' new names:** *Magic* (was *Cast a Spell*; the autoplay's `turn action cast` still works) and
  *Utilize* (was *Use an Object*). *Influence* and *Study* are not fight actions.
- **Hide and Search:** *Hide* is a DC 15 Stealth check and its total is what a seeker has to reach: *Search* is a
  Wisdom (Perception) check against it, and a foe whose passive Perception reaches it finds the hider at the start
  of its turn. A spell with words (*V*) ends hiding.
- **Surprise is disadvantage on initiative:** a surprised creature no longer loses its first turn. Initiative also
  has disadvantage for the incapacitated and advantage for the invisible and the hidden.
- **Grapple and shove are the Unarmed Strike's options:** each takes one attack of the Attack action (the others
  can still be made), a grapple needs a free hand ("No free hand"), and the target makes a STR or DEX saving throw
  (the better one) against DC 8 + STR modifier + proficiency bonus instead of a contest; escaping is a check
  against that DC. A grappled creature attacks anyone but its grappler with disadvantage.
- **Exhaustion by the SRD 5.2.1:** each level takes 2 off every d20 test (attack rolls, ability checks, saving
  throws, initiative, death saves) and 5 ft off the speed; level 6 is death, for the hero and for characters (a
  disease's symptoms and a Berserker's *Frenzy* too). The old table (disadvantage, half speed, halved hit points,
  speed 0) is gone. `status` prints `exhaustion=LEVEL:d20-N:speed-FEETft` and `hit_dice=LEFT/LEVEL`.
- **Heroic Inspiration:** the hero holds one at a time, given by the new *Heroic inspiration* action or
  `give_heroic_inspiration()` (and `has_heroic_inspiration()`, `take_heroic_inspiration()`); it rerolls the hero's
  first failed d20 test (a check, a save, a missed attack, a death save). *Options › Gameplay › Heroic Inspiration*:
  *Auto* or *Keep it* (armed by hand from the fight's class window; autoplay `turn inspire`). The HUD shows `INS`,
  the character window a row; saved; `status` prints `inspiration=none|held|armed`.
- **Conditions as the SRD 5.2.1 has them:** a stunned fighter can still move; Dodge gives advantage on DEX saving
  throws and counts only against attackers it sees, and is lost at speed 0; a prone target is easier to hit from
  within 5 ft also by a shot, harder from farther; a knocked-out foe lies with 1 HP; a stable hero or companion
  comes to after 1d4 hours (the hero's pass at once); the concentration DC is at most 30; resistance and
  vulnerability together halve first and then double (they no longer cancel out). The character window's *Sheet* lists
  the hero's conditions first among the features, the selected one with its rules, in all ten languages of the runtime.
- **Thirst and hunger by the SRD 5.2.1** (the *Food and water* option): less than half a day's water is a level of
  exhaustion (no save); some food but less than half a day's calls for a DC 10 CON saving throw; a fifth day in a row
  without any food and every one after it is a level.
- **Breaking:** save games keep their exhaustion level, but it now means the 5.2.1's penalties; the *Food and water*
  count of days without food (`unfed`) counts whole days without any food, so a save's half days read as days.

- **Giving a potion to a fallen ally:** the hero or a companion gives a healing potion to an ally at 0 HP next to it,
  as its Bonus Action (SRD 5.2.1, *Potion of Healing*): in a fight and in the party's turns outside one. A click on
  the fallen ally does it in a turn the player plays (the hero's potion from the bag, a companion's from what it
  carries itself); a companion left to the AI does it by itself before anything else, the dying first. Autoplay `turn
  give NAME`. (The hero's "heal whom?" for a potion too far from the ally gave back the action instead of the Bonus
  Action the potion took: fixed.)
- **Narrow openings by the SRD 5.2.1:** a big creature still fits through an opening sized for a creature one size
  smaller, as Difficult Terrain (double the movement), but without the SRD 5.1's squeezing penalties (disadvantage on
  its attacks and Dexterity saves, advantage against it). The manual's deliberate difference *Squeezing* is gone.

#### Feats by the SRD 5.2.1
The second part of the move (*The rules move to the SRD 5.2.1*, part 2: feats):
- **Feats are a kind of definition** (`defs/feats.ron`; *Rules › Feats* in the Project browser): a category (Origin,
  General, Fighting Style, Epic Boon), a description, a prerequisite (a level, an ability score, the Fighting Style or
  Spellcasting feature), *Repeatable*, an ability score increase (points, the abilities they may go to, a maximum), skill
  or tool proficiencies to choose, the effects class features use, and an icon (`icons/feats/<id>.png`). Their form,
  cards, references and renames, the agent server's tools (`list_defs feats`, `def_template feats`…), library send and
  install, exports and the field reference know them.
- **Where feats are taken:** a class's *Ability Score Improvement* offers the *Ability Score Improvement* feat (+2 to
  one score or +1 to two, at most 20) or another feat the character qualifies for (*Grappler*…); *Fighting Style*
  offers the four fighting style feats (Archery, Defense, Great Weapon Fighting, Two-Weapon Fighting); level 19 an
  *Epic Boon* (or another feat). The level-up window and the creator show a feat's category, prerequisite and text,
  offer only what the character qualifies for, and add a row for each point of its increase (and Skilled's three
  proficiencies). Party members with a class take theirs in the same window.
- **The document's 17 feats** in the starter library and the example, with icons and German texts: Alert (proficiency
  on initiative), Magic Initiate, Savage Attacker (the better of two damage rolls once a turn), Skilled, Ability Score
  Improvement, Grappler, the four fighting styles (Great Weapon Fighting now counts a 1 or 2 as a 3), and the seven
  epic boons (Combat Prowess: a miss hits once a turn; Irresistible Offense: physical damage ignores resistance;
  Spell Recall: a slot kept on a d4; Truesight 60 ft; Dimensional Travel, Fate and the Night Spirit give their
  increase, the rest is text). What of each is played: the manual's *Gameplay › Feats*.
- **Given outright:** `give_feat(id)`, `has_feat(id)`, `feats()`, the condition *Has feat* and the action *Give feat*
  (for origin feats until backgrounds give them, rewards, stories). `status` prints `feats=`; the autoplay's
  `levelup FEATURE feat:ID,ability:str,…` picks a feat and its rows.
- **Dueling and Protection are gone** (the SRD 5.2.1 has neither as a fighting style feat), with the Protection reaction.
- **Breaking:** a class's feature choice `AbilityScores` is gone (`Feat(category: General, any: true)` replaces it), and
  the fighting style options are no class features any more: a project's `defs/classes.ron` written before no longer
  loads until those choices are changed (the starter library's and the example's are). Save games with a fighting style
  picked (`fighter-fighting-style-…`) lose it (give it again: `give_feat("defense")`); an old ability score improvement
  keeps its points (`ability:str` without a `feat:` before them) but counts as no feat.

#### Species and backgrounds by the SRD 5.2.1
The third part of the move (*The rules move to the SRD 5.2.1*, part 3: species and backgrounds; players still read
*race*):
- **Backgrounds in the SRD 5.2.1's shape:** three ability scores the background raises (+2 and +1, or +1 to each, never
  above 20), an Origin feat (with what is already chosen for it: the acolyte's cleric list), two skills and a tool,
  languages to choose, and its equipment or 50 GP. Acolyte, Criminal, Sage and Soldier from the document; the game's own
  *Farmhand* (Skilled) and *Wanderer* (Alert, one more language) in the same shape. The free *feature* text is gone.
- **The creator:** the background step places the increase ("Increase: +2 DEX, +1 CON"), takes the equipment or the
  gold and picks the languages (Common for everyone, two more; the wanderer one more); a new *Feats* step shows the
  background's feat and a human's *Versatile* one with their texts and makes their choices (Skilled's skills, Magic
  Initiate's list, ability, cantrips and spell); the abilities step picks the race's choices with the lineage's text
  beside them. `status`'s `creator=` shows `bg:ID(gold)`, `feats[…]` and `langs[…]`.
- **The background and the ability scores are one step of the creator** (the user, 2026-12-16), because the
  background raises the scores: *Background and ability scores* shows the background, the method and, a line an
  ability, the base score, the background's increase beside it, the total and its modifier; the *Increase* row (Left /
  Right) or a click on the *+2* / *+1* / *+0* beside one of the background's three abilities places it (+2 and +1, or
  +1 to each). Picking another background moves the increase to its abilities at once; an increase or a point bought
  that would take a score above 20 is refused, and a line under the step says which ability. Gold or equipment, the
  languages, the race's choices (a lineage, a size, a skill) and a rogue's expertise sit on the right, with what the
  background (its text, feat, skills, tool, equipment) or the selected row gives under them. The creator has one step
  fewer (six at most); a project without backgrounds or without ability methods gets the half it has. `status`'s
  `creator=` names the step `background` (`abilities` is gone); autoplay `increase ABILITY` clicks an increase,
  `clickpx X Y` clicks a screen point.
- **Magic Initiate has its effect:** its two cantrips are class actions at will, its level 1 spell one once a long
  rest without a spell slot (always prepared too), cast with the ability chosen (Intelligence, Wisdom or Charisma).
  A race's or a feat's spell is aimed by the spell: a healing or helping one at the caster or an ally, one of the
  caster's own range on the caster, one that harms at a foe.
- **Nine species with their SRD 5.2.1 traits,** all playable: dragonborn, dwarf, elf, gnome, goliath, halfling,
  human, orc, tiefling (goblins and trolls stay the world's). The human's *Resourceful* (Heroic Inspiration after
  every long rest), *Skillful* and *Versatile*; the elves', gnomes', goliaths' and tieflings' lineages, ancestries
  and legacies chosen in the creator, with their spells as class actions once a long rest from levels 3 and 5; the
  dragonborn's *Breath Weapon* (a cone or a line) and *Draconic Flight*; the dwarf's *Stonecunning*; the orc's
  *Adrenaline Rush* and *Relentless Endurance*; Small or Medium for humans and tieflings. What the game can't play
  stays text (the manual's *Races* lists it). The character sheet lists the hero's race traits and feats.
- **Orcs and goliaths as heroes:** the orc takes the green, tusked builds (the former half-orcs' figures, ids kept),
  the goliath a tall, strong grey human build (`goliath`, `goliath_heavy`, `goliath_f`, `goliath_f_heavy`); both
  wear what the hero wears. The orcs of the Wilds keep their own `orcs` faction.
- **Engine additions:** a race trait's `choice` (`"elven-lineage:drow"`) and `level`; the choice kinds `Feat`, `Size`
  and `Spellcasting`; a resource's `proficiency` (uses = proficiency bonus); the feature effect
  `InspirationOnLongRest`; a breath weapon's `line`, a spell action's `ability`; a feat's `spells` (`FeatSpells`);
  the creation settings' `languages` and `language_choices`.
- **Breaking:** half-elves and half-orcs are gone (their races, models `halfelf*` and the files only they used), and
  with them the SRD 5.1 subraces (hill dwarf, high elf, lightfoot halfling, rock gnome: lineages are choices now); a
  save whose hero is one of them, or names them in `choices`, starts without the race's traits. A race's
  `ability_bonuses` and `languages` are no longer the SRD's (the fields stay for a project's own races).
  `BackgroundDef`'s `feature` and `feature_text` are gone and a background's `ability_scores`, `feat`,
  `feat_picks`, `language_choices` and `gold` are new: a project's `defs/backgrounds.ron` written before still loads
  but gives no feat and no increase until filled in (the starter library's and the example's are).

#### Classes by the SRD 5.2.1
The fourth part of the move (*The rules move to the SRD 5.2.1*, part 4: classes):
- **The twelve classes' features by level from the SRD 5.2.1,** with their 5.2.1 names, texts (English and German) and
  numbers (rages, focus points, the martial arts die, sneak attack dice, channel divinity, wild shape, sorcery points,
  invocations, bardic inspiration's die, weapon mastery's count); every class takes its subclass at level 3 (Path of
  the Berserker, College of Lore, Life Domain, Circle of the Land, Champion, Warrior of the Open Hand, Oath of Devotion,
  Hunter, Thief, Draconic Sorcery, Fiend Patron, Evoker); skills, armour and weapon training, saving throws and starting
  equipment (option A, the main weapon first) by the document, its option B's gold the starter store's budget. What
  the game can't play yet stays text on the sheet (the manual's *SRD rules*, *Classes*, lists it by class).
- **Every caster prepares by its class table:** no more spells known; paladins and rangers cast from level 1; the
  subclass's spells always prepared on top (Domain, Oath, Circle, Patron and Draconic spells, the ranger's Hunter's
  Mark); cantrips by the table; a ritual is cast from what is prepared (a wizard's from the spellbook). Taking a spell
  off the list is a change the class allows: any after a long rest (cleric, druid, wizard), one after a long rest
  (paladin, ranger), one at each level gained (bard, sorcerer, warlock); a new hero chooses freely. `status`'s
  `skills=` shows `prepare_max=` and `swaps=`; autoplay `prepare SPELL` / `unprepare SPELL`.
- **What acts:** rage for up to ten minutes, ended early by a turn without attacking (Persistent Rage: not), one use
  back after a short rest; Frenzy's extra damage while raging and attacking recklessly; Intimidating Presence; Second
  Wind by the fighter's table, one use back after a short rest; the monk's Focus Points with Patient Defense and Step of
  the Wind (free with focus: both actions), Wholeness of Body and Quivering Palm; Channel Divinity's uses (Divine Spark
  heals or harms by its dice, Turn Undead, Divine Sense, Abjure Foes, Sacred Weapon), one back after a short rest; Wild
  Shape as a bonus action with 2 to 4 uses; Land's Aid; the warlock's invocations chosen at the table's levels (an
  option needing another, Thirsting Blade needing Pact of the Blade, is offered only after it); the sorcerer's
  metamagic options (Quickened Spell acts); the warlock's Pact Magic preparing its spells.
- **The class step and the level-up window** offer an option only from its own level and when what it needs is held;
  *Magical Discoveries* and the like choose spells of other lists, always prepared.
- **Fixed:** the sheet's Initiative counts Alert (proficiency bonus) as a fight's roll does (`sheet=`'s `init:`); the
  Fighting Style feats are on the sheet's feature list; a species' or feat's teleport (Misty Step, Cloud's Jaunt) asks
  for the tile instead of staying on the caster's; armour, a shield and a weapon bought in the creator's store are worn
  when their slot is free.
- **Engine additions:** `PrepareSwap` (`Spellcasting::swap`), `WorldState::prepare_swaps`, `ClassFeature::requires`,
  `FeatureChoice::Spells`, `Recharge::OneOnShortRest`, `FeatureEffect::PersistentRage`, `ExtraDamage::reckless`,
  `Act::spend` / `ClassAct::spend`, `ActEffect::Power`, `ActTarget::Tile`, several `Basic` acts joined by commas. The
  editor's class table has a *Prepared spells* column.
- **Breaking:** the classes' feature ids changed with their 5.2.1 names: a save or a character whose `picks` name an old
  feature keeps the pick without its effect, and a classed character of a project needs its picks made again in the
  level-up window (the example's and the starter library's are). `ki_points` is `focus_points`, the monk's resource
  `ki` is `focus`. Spells missing from the library are left out of the subclass lists until part 10 brings them (the
  feature says so).

#### Multiclassing by the SRD 5.2.1
Part 4b of the move to the SRD 5.2.1:
- **A level in another class:** at a level-up the window's first row is *Class* (the class the last level went to
  chosen already, one key press keeps it): the hero, or a party member with a class, may take the level in another of
  its classes or a new one whose prerequisites it meets (13 in the primary abilities of its classes and of the new one;
  the fighter's STR **or** DEX). The rows below follow the class chosen, by the level reached in it.
- **Character level and class levels:** experience, the proficiency bonus and cantrips go by the character level;
  features, class numbers (rages, sneak attack dice, the martial arts die), resources and class actions' per-level
  amounts by each class's own level. The sheet shows *Fighter 3 / Wizard 2*, the level-up window the class level and
  the character level.
- **Hit points and hit dice:** a level gives its class's hit die (average or roll, never the level 1 maximum); the hit
  dice are kept by their sides (the short rest spends the largest first; the sheet and the rest window show
  `d10 2/3, d6 1/2`). A class taken later gives only its *As a Multiclass Character* proficiencies (and a skill for
  the bard, ranger and rogue; no saving throws).
- **What doesn't add up:** Extra Attack (two classes: still two attacks), a resource two classes give (Channel
  Divinity: the uses of the one that gives more), the armor class formulas (the best one at a time).
- **Spellcasting:** each class prepares its own number from its own list, of the spell levels it would have alone, and
  casts with its own ability (the Spells tab shows each class's DC and prepared count, and the class beside a prepared
  spell); the spell slots of two or more Spellcasting classes come from the Multiclass Spellcaster table (full casters
  whole, paladin and ranger half rounded up); Pact Magic's slots stay apart, serve every class's spells and are spent
  first.
- **For creators:** *Multiclassing* on the *Rules* settings page (on by default); a class's *Multiclassing* section
  (prerequisites, *One of them is enough*, the proficiencies and skills a later class gives), filled in for the twelve
  classes of the starter library and the example. Scripts: `classes()`, `class_level(class)` (`class()` and
  `class_level()` keep reading the first class, `level()` the character level); *Has class* checks any of the hero's
  classes at its level. Autoplay: `levelup class wizard`; `status`: `class=fighter:1+wizard:2`,
  `hit_dice=2/2:d10:1/1,d6:1/1`, `pact=`.
- Engine: `WorldState::more_classes`, `levelled_class`, `hit_dice_spent`, `pact_spent` (and a party member's
  `more_classes`, `levelled_class`, `pact_spent`), `HeroClass::level`, `PendingLevel::class`;
  `ClassDef::multiclass_any`, `multiclass_proficiencies`, `multiclass_skills`; `RulesSettings::multiclassing`;
  `ClassTraits::of_classes`; `classes::MULTICLASS_SLOTS`. A save of one class loads as before.
- Autoplay's `levelup FEATURE VALUE …` now takes the first options for the rows of the features it doesn't name too
  (before, naming one feature left the others unchosen).

#### Spells by the SRD 5.2.1
Part 6 of the move to the SRD 5.2.1:
- **The library's 159 spells** (and the example's 85, the same) follow the SRD 5.2.1: name, level, school, casting time,
  range, components and materials, duration, concentration, ritual, class lists, dice and their scaling, saves and
  description, in English and German (67 changed in their numbers, 84 only in their text). Renamed: *Branding Smite* is
  *Shining Smite*, *Feeblemind* is *Befuddlement*.
- **New in play:** *True Strike* is a weapon attack with the spellcasting ability (radiant dice from level 5); *Sleep*
  is a WIS save, incapacitated and then unconscious on a second failure (an elf, or one immune to exhaustion, doesn't
  sleep); *Hold Person*, *Hold Monster*, *Blindness/Deafness*, *Slow*, *Confusion* and eight more give a new save at the
  end of each turn; *Spiritual Weapon*, *Flaming Sphere*, *Call Lightning*, *Heat Metal*, *Arcane Sword*, *Sunbeam*,
  *Vampiric Touch* and *Produce Flame* are used again on later turns without a slot (a row *again* in the Cast window);
  *Vampiric Touch* heals half its damage; *Shining Smite* is cast right after a melee hit (the Reaction window asks) and
  gives advantage against its target; *Chill Touch* stops healing, *Guiding Bolt* exposes its target, *Ray of
  Enfeeblement* takes 1d8 from the target's damage; *Magic Missile* sends three darts of 1d4 + 1, each rolled;
  *Counterspell* is the caster's CON save, and a countered caster keeps its slot. *Protection from Evil and Good* uses
  up a flask of holy water; *Conjure Animals* is a pack of spirits around the caster (3d10 slashing, a DEX save), no longer
  two dire wolves. What stays text is listed in the manual's *The SRD rules*.
- The Spells tab wraps a spell's facts and parts when they are wider than the page (a long duration in German ran past
  its edge).
- Engine: `SpellCast::AfterHit`, `SpellPart::WeaponAttack`, `Repeat`, `Again`, `Drain`; buffs `NoHealing`, `Exposed`,
  `DamageDie`, `Again`; `ActiveCondition::repeat`; the reaction choice `smite_spell`. A test checks every library spell
  against the document's table (`spells_follow_the_srd`).
- **Breaking:** the spell ids `branding-smite` and `feeblemind` are `shining-smite` and `befuddlement` (a save or a
  project naming the old ones loses those spells); *Sleep* and *Color Spray* no longer use a hit point pool; spells that
  changed their numbers (levels, ranges, dice, classes) act by the new ones in old saves too.

#### What the library lacked, by the SRD 5.2.1
Part 10 of the move to the SRD 5.2.1 (content only: starter library and example):
- **36 more spells** (the library had 196 of the SRD's 339 then, 227 with the later spells' pieces above; the example carries all of them): *Aura of Life*, *Sorcerous Burst*,
  *Starry Wisp*, *Chromatic Orb*, *Dissonant Whispers*, *Divine Smite*, *Ensnaring Strike*, *Hex*, *Ray of
  Sickness*, *Faerie Fire*, *Expeditious Retreat*, *Comprehend Languages*, *Calm Emotions*, *Dragon's Breath*, *Flame Blade*,
  *Mind Spike*, *Bestow Curse*, *Tongues*, *Animate Dead*, *Charm Monster*, *Conjure Woodland Beings*, *Vitriolic Sphere*,
  *Arcane Hand*, *Mass Suggestion*, *Create Undead*, *Flesh to Stone*, *Conjure Celestial*, *Dominate Monster*,
  *Earthquake*, *Power Word Heal*, *Weird*, *True Resurrection* (it uses up one new item, the *Flawless Diamond*),
  *Goodberry* and *Create Food and Water* (script spells that put the food into the bag), *Heroes' Feast* and *Animal Shapes*,
  each with the SRD's text in English and German, a pixel icon and a look of its own, and each cast in play. What each plays and
  what stays text is in [The SRD rules](Documentation/manual/19-srd-rules.md#what-the-library-still-lacks); the 112 still left
  out are listed there with the reason (103 text, 9 that need a small generic engine addition each; 31 of the 40 first
  left out came with the later spells' pieces above).
- **Real spells where the text only named one:** the Life domain has *Aura of Life* prepared, the Draconic sorcerer *Chromatic
  Orb*, *Dragon's Breath* and *Charm Monster*; the adult black dragon casts *Vitriolic Sphere*, the copper and green dragons
  *Mind Spike*, the dryad *Charm Monster*, the efreeti *Tongues*, the green hag *Ray of Sickness* and the unicorn *Calm Emotions* (the starter library's monsters).
- **10 more magic items:** *Bead of Nourishment*, *Cloak of Invisibility*, *Elixir of Health*, *Potion of Invulnerability*, *Potion
  of Vitality*, *Quarterstaff of the Acrobat*, *Rod of Resurrection*, *Sentinel Shield*, *Shield of the Cavalier* and
  *Thunderous Greatclub* (six of the SRD's 16 that the library lacked are left, with the reason in the manual).
- **A paladin sees two *Divine Smite* rows** in a fight when the spell is prepared: the class feature's and the spell's.
- Tests: the table of spells in `crates/editor-core/tests/content.rs` has the 36 rows.

#### Weapon mastery and equipment by the SRD 5.2.1
The fifth part of the move (*The rules move to the SRD 5.2.1*, part 5: weapon mastery and equipment):
- **Weapon mastery:** every simple and martial weapon has its mastery property (Cleave, Graze, Nick, Push, Sap, Slow,
  Topple, Vex: the item form's *Mastery*, `Weapon::mastery`). Barbarians, fighters, paladins, rangers and rogues use the
  properties of as many kinds of weapons as their class table says (`FeatureEffect::WeaponMastery`; a barbarian's only
  melee weapons); party members with such a class use their held weapon's, monsters none. In a fight the log says when
  one acts ("Hero: Topple > Rat (DC 15): Prone"): Cleave makes a second attack on a foe beside the first (once a turn,
  without the ability modifier), Graze deals the ability modifier on a miss, Nick makes the left hand's attack part of
  the Attack action (the bonus action stays), Push drives a Large or smaller foe 10 ft away, Sap gives its next attack
  disadvantage, Slow takes 10 ft off its speed, Topple knocks it prone unless it makes a Constitution save (DC 8 + the
  ability modifier + proficiency bonus), Vex gives the next attack on it advantage. A fighter's Tactical Master
  (`FeatureEffect::TacticalMaster`) uses Push, Sap or Slow instead.
- **Choosing them:** the character sheet's *Weapon mastery (M)* (K, then M) lists the kinds the hero may choose, with
  their properties; places not chosen follow the weapons in hand, so a new hero's masteries work at once. After a long
  rest a barbarian or fighter can give up one chosen kind, the others all of them. The sheet's Weapon Mastery feature
  says what is chosen; an item's line in the character window names its mastery. `status` prints `masteries=`; autoplay
  `mastery choose|drop KIND`, `mastery tactical push|sap|slow|off`, `mastery open`; `turn specs` adds `:mastery=`.
- **Equipment by the SRD 5.2.1** (starter library and example): every weapon's mastery; the lance 1d10 and Heavy, the
  trident 1d8 (1d10), the war pick Versatile (1d10), the warhammer 5 lb; the **musket** (1d12, Slow) and the **pistol**
  (1d10, Vex) with **firearm bullets** (new models built by the figure kit, starter library only); the net is gear: the
  Attack action can throw it instead of one attack, 15 ft, a Dexterity save (DC 8 + Dexterity modifier + proficiency
  bonus) or restrained, Huge creatures succeed by themselves; caltrops 1 gp, the priest's pack 33 gp, hempen rope 5 lb.
- **Magic items by the SRD 5.2.1** (starter library): the Arrow of Slaying is the *Ammunition of Slaying*, the Deck of
  Many Things the *Mysterious Deck*, the Iron Bands of Binding the *Iron Bands*, the Orb of Dragonkind the *Dragon Orb*,
  the Glamoured Studded Leather Armor the *Glamoured Studded Leather* (their ids stay); the Potion of Invisibility and
  the Staff of Swarming Insects are rare, the Staff of the Python uncommon; the Restorative Ointment is gone (the
  document has none).
- **Breaking:** *Heavy* now gives disadvantage to an attacker without Strength 13 (melee) or Dexterity 13 (ranged)
  instead of to Small ones; the lance's disadvantage within 5 ft is gone; a net no longer is a weapon that hits (it has
  no category: a project's own nets throw by the new rule); `defs/items.ron` of the example and the starter library
  changed (the Restorative Ointment removed). A save keeps its items; a placed or carried Restorative Ointment of a
  project made from the library stays in that project.

#### Monsters by the SRD 5.2.1
Part 7 of the move to the SRD 5.2.1:
- **The starter library's 330 SRD monsters are the SRD 5.2.1's** (and the example's characters, the same): name,
  size, type, armor class, hit points and dice, speeds, scores, saving throws and skills, resistances, immunities and
  vulnerabilities, condition immunities, senses, languages, challenge and XP, and the 5.2.1 texts of their traits,
  actions, bonus actions, reactions and legendary actions, read from the document by a script. What acts: attacks with
  their reach, range and riders (extra damage, a save against a condition, a grapple's escape DC), save actions with
  their areas and recharge, legendary actions and resistance, regeneration, Pack Tactics, and spellcasting as 5.2.1
  writes it (innate spells at will or a number a day, of the spells the library has: 52 others, named by 43
  monsters, stay in the text).
  The game's people keep their ids and looks and take their template's block (villagers commoners, the guards guards,
  the goblins Goblin Warriors, the orcs Toughs, 5.2.1 having no orc block).
- **Initiative by the stat block:** a monster rolls initiative with its block's *Initiative* (the werewolf +4, an
  ancient red dragon +14) instead of its DEX modifier; *Gear* is shown on its block. Challenge ratings above 20 give
  proficiency +7 to +9.
- **New in the library** (on kit figures of their kind): Allosaurus, Ankylosaurus, Archelon, Bugbear Stalker, Goblin
  Boss, Goblin Minion, Guard Captain, Hippopotamus, Hobgoblin Captain, Incubus, Pirate, Pirate Captain, Pteranodon,
  Sphinx of Wonder, Swarm of Crawling Claws, Tough Boss, Troll Limb, Vampire Familiar.
- The stat block templates (`npcs.ron`) are SRD 5.2.1's 26 humanoids (the goblin, kobold, gnoll and the like are fey
  and fiends in 5.2.1); `rules.ron`'s monster list the 330 ids. The creatures' names and descriptions in German.
- Engine: `StatBlock::initiative`, `StatBlock::gear`, `FeatureKind::BonusAction`; a content test checks every library
  monster against the document's table (`monsters_follow_the_srd`), a play test the initiative (`initiative`).
- **Breaking:** renamed character ids (a save, a map or a project naming the old ones loses them): `acolyte` is
  `priest-acolyte`, `androsphinx` `sphinx-of-valor`, `gynosphinx` `sphinx-of-lore`, `azer` `azer-sentinel`, `bugbear`
  `bugbear-warrior`, `centaur` `centaur-trooper`, `cult-fanatic` `cultist-fanatic`, `flying-sword`
  `animated-flying-sword`, `rug-of-smothering` `animated-rug-of-smothering`, `giant-poisonous-snake`
  `giant-venomous-snake`, `poisonous-snake` `venomous-snake`, `swarm-of-poisonous-snakes` `swarm-of-venomous-snakes`,
  `gnoll` `gnoll-warrior`, `half-red-dragon-veteran` `half-dragon`, `hobgoblin` `hobgoblin-warrior`, `kobold`
  `kobold-warrior`, `merfolk` `merfolk-skirmisher`, `minotaur` `minotaur-of-baphomet`, `quipper` `piranha`,
  `swarm-of-quippers` `swarm-of-piranhas`, `sahuagin` `sahuagin-warrior`, `shrieker` `shrieker-fungus`, `thug`
  `tough`, `tribal-warrior` `warrior-infantry`, `veteran` `warrior-veteran`, `giant-sea-horse` `giant-seahorse`,
  `sea-horse` `seahorse`, the lycanthropes' `werewolf-human` (and the four others) `werewolf`…, `vampire-vampire`
  `vampire`, `succubus-incubus` `succubus` (the incubus a character of its own). Removed (no 5.2.1 counterpart): `drow`,
  `duergar`, `lizardfolk`, `deep-gnome-svirfneblin`, `giant-rat-diseased` (the example's mine's rat nest has three
  giant rats instead; its disease *Rat-Bite Fever* left the example, the library keeps it), `swarm-of-beetles`,
  `swarm-of-centipedes`, `swarm-of-spiders` and `swarm-of-wasps` (`swarm-of-insects`). Model ids are unchanged. The
  templates `acolyte`, `veteran`, `thug`, `tribal-warrior`, `goblin`, `orc`, `kobold`… of `npcs.ron` are gone with them.

#### Poisons, contagions, curses and traps by the SRD 5.2.1
The eighth part of the move (*The rules move to the SRD 5.2.1*, part 8: poisons, contagions, curses):
- **Poisons:** the starter library's fifteen poisons and the Potion of Poison have the SRD 5.2.1's names, kinds, DCs,
  damage, effects and prices: *Basic Poison* (the vial; no save, 1d4 poison, a vial coats a weapon or three pieces of
  ammunition for a minute), *Spider's Sting* (was Drow Poison), Purple Worm Poison DC 21 and 10d6, Wyvern Poison DC 14,
  Torpor poisoned 14 hours and 15 ft slower (no longer incapacitated), the Potion of Poison 4d6 whatever the save and
  poisoned an hour. In a fight an **injury poison is applied as a Bonus Action** (the log: "Hero: Basic Poison (Bonus
  action)"), so the hero still attacks that turn. New poison fields: *Full damage whatever the save* (`always`) and
  *Pieces of ammunition a dose coats* (`ammunition`); DC 0 means no save. `status`'s `coating=` adds `xN` for the
  hits left. The example's vial is the library's.
- **Magical contagions** replace the SRD 5.1's diseases: the starter library's Cackle Fever (1d4 days, exhaustion that
  rests don't take, a fit of laughter when hurt by other than psychic damage while exhausted, ended by three successful
  saves after long rests, then a year of immunity), Sewer Plague (1d4 days, saves daily at dawn moving exhaustion, ended
  at none) and Sight Rot (blinded until magic that ends blindness, *Heal* or *Lesser Restoration*, ends it) are the
  document's three; the game's own Rat-Bite Fever (the diseased giant rat's) now ends after three successful saves.
  New contagion fields: *Magic that ends its condition ends it* (`ends_with_condition`), *Saves daily at dawn*
  (`at_dawn`), *Immune afterwards (days)* (`immunity_days`), a fit's *Only with exhaustion* (`WhenHurt::exhausted`);
  the course *Ends after successful saves* (`Course::Successes { count }`). The game's texts, the editor (*Rules ›
  Contagions*, the actions *Expose to contagion* and *End contagion*, the condition *Has contagion*), the manual and
  the German say *magical contagion*; "You are cured of …" is now "… has ended." in all nine languages. `status`'s
  `diseases=` says the successful saves in place of the stage. The ids, the file `defs/diseases.ron`, the script
  functions `infect`, `cure_disease`, `has_disease` and the action and condition variants keep their names.
- **Curses:** a curse is a lasting condition (the badge *CUR*) until *Remove Curse* (a new 3rd-level spell in the
  starter library), *Greater Restoration* (which now ends curses too) or the new action *Lift curse* ends it. A magic
  item marked *Cursed* (`MagicItem::cursed`) curses whoever attunes to it and holds the attunement until the curse is
  lifted ("A curse binds you to it."); the library's Armor of Vulnerability, Berserker Axe, Demon Armor and Shield of
  Missile Attraction are. New script functions `curse(target, name[, seconds])`, `remove_curse(target)`,
  `has_curse(name)`; a spell's *Cure* part gains *Ends every curse* (`curse`); `status` prints `curses=`.
- **Traps by the SRD 5.2.1:** the presets are the document's eight sample traps at levels 1-4 (the new *spiked pit*;
  the others' names are *fire-casting statue*, *poisoned darts*, *poisoned needle*, *rolling stone*), each nuisance or
  deadly, with their DCs and damage; *Scales with the hero's level* (`TrapSpec::scales`) makes one spring by the
  document's tables for levels 5-10, 11-16 and 17-20. Damage can be rolled several times (`TrapSpec::times`: the darts'
  1d3), a trap can be armed again at the next turn until it sprang so many times in all (`Reset::Again { times }`), and a disarm DC of 1 makes a found trap safe
  without a check. The example's mine pit (Investigation 15), dart plate (Perception 15, DEX 13, 1d3 darts of 1d6
  poison, three times in all) and the old chest's needle (Perception 15, disarmed with DEX 15, CON 11 half, 1d10
  poison and poisoned an hour), and the library's *Old Chest*, follow it and scale.
- **Falling** knocks prone only when the fall hurt (SRD 5.2.1). The other environmental hazards were checked: burning,
  dehydration and malnutrition were the document's already; extreme cold and heat, frigid water, heavy precipitation,
  high altitude, slippery and thin ice and strong wind are not in the game; suffocation and swimming wait for 0.43.0.
- **Breaking:** the item `drow-poison` is `spiders-sting` (a save or a project naming the old id loses it; its icon
  and model keep their file names); the item `poison-basic-vial` is named *Basic Poison* (the id stays) and has no save;
  a contagion's `sight` field and its courses `ShrinkingDc` and `Worsens` are gone (a `defs/diseases.ron` that uses
  them no longer loads), and a saved contagion's stage is gone (`ActiveDisease::stage`: the successes start at 0); a
  spell's `Cure(disease: …)` is `Cure(contagion: …)`; the trap presets' numbers are the 5.2.1's (a zone or prop with a
  preset keeps the numbers written in it); the example's dart plate springs three times in all instead of again each day.
- **The SRD 5.2.1's attribution:** the game's Credits page (heading *SRD 5.2.1*), `srd_attribution()`, every export and
  the starter library carry the statement the SRD 5.2.1 asks for, word for word ("This work includes material from the
  System Reference Document 5.2.1 (“SRD 5.2.1”) by Wizards of the Coast LLC, available at https://www.dndbeyond.com/srd.
  …"), and nothing else credits the SRD's publisher (the README's other sentence is gone, as the document asks). The
  setting is *Uses SRD 5.2.1 content*; the manual (*The SRD 5.2.1 rules*, *Rules (SRD 5.2.1)*, *The SRD 5.2.1 data*),
  the Problems check, the agent server's tools and the example's credits name the SRD 5.2.1.
- **Breaking:** the attribution file of exports, packages and the starter library is `SRD-5.2.1-ATTRIBUTION.txt`
  (was `SRD-5.1-ATTRIBUTION.txt`): a script that looks for the old name in an export finds nothing. The manual's
  anchors `#rules-srd-51` and `#the-srd-51-data` are `#rules-srd-521` and `#the-srd-521-data`.
- **The SRD 5.1 import is gone** (`cargo run -p rustpg-editor-core --example srd_import`, its module and its test
  data): it read the SRD 5.1's data from 5e-database and would have written the 5.1's races, monsters, NPC templates
  and rules back over the SRD 5.2.1's, which are written from the document since 0.42.

#### The engine checked against the SRD 5.2.1
- **0 hit points outside a fight** work as in a fight: a trap, a fall, a poison, a contagion or a script's damage that
  drops the hero or a companion to 0 HP opens **the party's turns without foes** (the hero and the companions near in
  the turn strip, no *Fight!*, no *Combat start* / *Combat end* triggers): the one down rolls a death saving throw at
  each of its turns, a moment apart, into the fight's log and the roll log; a companion can help, any healing gets the
  hero up, the turns end when nobody is dying (up, stable and coming to after 1d4 hours, or dead); the third failure
  is game over, massive damage kills at once, damage while down is a failed save. Before, 0 HP outside a fight was game
  over at once (a companion was knocked down).
- **The real-time fights' last leftovers are gone:** the hero's opener on a foe that hadn't noticed them no longer
  does double damage outside the fight (it starts a fight: the foe surprised rolls initiative with disadvantage, the
  hero hidden attacks with advantage, SRD 5.2.1), and damage outside fights no longer takes a flat *Defense* off, has
  no knockback and no moment of protection after a hit (the hero's blink stays, as a look).
- **A knocked-out foe comes to** after an hour of the world's clock (the SRD 5.2.1's Short Rest; sooner when healed),
  on its 1 HP where it lay, hostile again if it was ("Rat comes to", in the nine languages); `status` prints `out_cold=`.
- **Heroic Inspiration kept by hand** (*Keep it*) is armed outside fights too: the action bar's *Class* list has the row
  *Heroic Inspiration* while the hero holds one (and shows *Class* for it also without class actions).
- **Potions are a Bonus Action** in fights (SRD 5.2.1, *Using a Potion*: potions, elixirs, philters and antitoxin, by
  their SRD id), for the hero and the computer's characters; other items take the action.
- **The travel pace by the SRD 5.2.1:** a fast pace gives disadvantage on Perception, Survival and Stealth, a normal
  one on Stealth, a slow one (sneaking) advantage on Perception and Survival (passive values too); standing still none.
- **Experience by the stat block:** a character whose definition gives no experience is worth its stat block's.
- **Encounter levels by the SRD 5.2.1:** an encounter zone's, a world map route's, a terrain's or a vehicle's
  *Difficulty* is *Fixed group*, **Low**, **Moderate** or **High**, and its group is picked within the SRD 5.2.1's *XP
  Budget per Character* at the hero's level times the party (the hero and the companions on the map), as the table in
  the manual's *Encounters* gives it (levels 1 to 20). Before, the levels were Easy, Medium, Hard and Deadly with a
  budget of the engine's own (the XP of one monster of challenge L/8, L/4, L/2 or L a member), which fell below the
  SRD's Low as levels rose (a lone level 4 hero's *Medium* was 200 XP, the SRD's Low 250). `status`'s `encounters=` and
  `journey=` name the levels `low`, `moderate`, `high`; the agent server's zone and world map tools take `"Low"`,
  `"Moderate"`, `"High"`. The deliberate-differences list of the manual loses its line on encounter budgets.
- **The deliberate differences** from the SRD 5.2.1 are one list in the manual's *The SRD 5.2.1 rules* (the tile, ties
  in initiative, rests, the computer's foes, instant crafting, wall corners, suffocation and swimming waiting for
  0.43.0, squeezing, …); stale lines there are gone (no carrying limit, multiclassing to come).
- **Breaking:** the SRD 5.1's **variant encumbrance** is gone (the rules setting *Carrying*, `RulesSettings::encumbrance`,
  and the `load=` status's `:encumbered` / `:heavy`): the SRD 5.2.1 has none; carrying capacity (Strength x 15, dragging
  up to twice) stays. A `project.ron` that names the setting still loads (it is ignored); the example's and the starter
  library's lose the line. Damage outside fights is no longer lowered by *Defense*, and the script and event damage
  that dropped the hero to 0 HP no longer ends the game at once.
- **Breaking:** encounter levels are the SRD 5.2.1's Low / Moderate / High (above). A map, a world map or a vehicle
  that names the old ones still loads: *Easy* and *Medium* are read as Low, *Hard* as Moderate, *Deadly* as High, and
  saved under the new names; but the groups they pick change size with the new budgets (a lone level 2 hero's *Medium*
  of 100 XP is a Low of 100 XP, a level 4 hero's *Medium* of 200 XP a Low of 250 XP; *Hard* at level 2 was 200 XP,
  Moderate is 150), and a saved journey's encounter keeps the group it was picked with.

#### Every character fights by its stat block
- **The values of the real-time fights are gone** from characters, weapons and armour: every character that fights does
  so by its SRD 5.2.1 stat block (hit points, armour class, attacks, speed, experience). A character's *Hit points*,
  *Damage*, *Defense*, own *Weapon*, *Touch effect*, *Wind-up* and *XP* (the stat block's XP was the same everywhere),
  a weapon's *Damage* number, *Cooldown*, *Reach*, *Swing arc*, *Knockback*, *Two-handed* tick (the *Two-handed*
  property says it) and *Critical chance*, a shot's *Speed* and armour's *Defense* and *Speed* change leave the forms,
  the files and the field reference. What they did that the SRD's numbers didn't: the character's hit points said
  whether it fights at all, now **Takes part in fights** (`CharacterDef::combatant`; off = a bystander nothing harms,
  and on the player's character a game without fights), and a weapon's reach above 1.4 tiles made it a long one (held in
  both hands, thrusting), now **Long** (`Weapon::long`). A character's walking speed in pixels a second stays (fights
  use the stat block's feet): *Walking speed outside fights*.
- **A combatant without a stat block** fights as the SRD's commoner; the project check says so (a warning) with the
  fix *Give it the commoner's stat block*. A new character starts with the commoner's. A stat block without attacks
  attacks with the weapon in hand, else an unarmed strike (1d4 + STR, bludgeoning), with its proficiency bonus and STR
  (DEX at range or with a better finesse); before, its old *Damage* number made dice of 1d4 to 1d12.
- **The character window says the SRD's numbers:** *Attack* is the attack bonus and damage (`+5, 1d8+3`; it was the old
  damage number), *Speed* the walking speed in feet or metres (it was pixels a second), *Reach* in feet (5 ft, 10 ft
  with *Reach*) or the *Range* (`80/320 ft`), no longer in tiles, and *Attack time* is gone; the HUD's *DEF* went with
  armour's *Defense*; the bestiary takes every row from the stat block (a combatant without one: the commoner's), no
  longer *Health*, *Damage*, *Defense*, *Shoots* and *Touch*. The hero's bare hands still hit for 1d4 + STR (what every
  hero's *Damage* of 1 made; the SRD's unarmed strike is 1 + STR). A swing at a tree or a vein outside fights takes as long as the
  weapon's kind (light 0.35 s, heavy 0.6 s, loading 0.9 s, else 0.45 s) and reaches a tile in front (two with
  *Reach*), where it was the weapon's cooldown, reach and arc. Item lines no longer tell an armour's speed change.
- **The content:** the example and the starter library without those fields; the cave troll's touch (prone, DC 13
  Strength) is a rider of its melee attacks, the library's skeletons' cold touch (restrained for a round) of their
  shortswords; the iron helmet no longer slows; the fine iron sword crits on a 20 like any weapon (it did on 19 too).
- **Breaking:** the fields are gone from the files. A project of 0.41 or 0.42 still loads: a character's `max_hp`
  above 0 reads as *Takes part in fights*, a weapon's `reach` above 1.4 as *Long*, the other fields are read past and
  dropped at the next save; a `touch_effect`, a character's own `weapon` and a weapon's `crit` are lost (give the
  stat block's attacks a rider instead). Agents' `upsert_def` and the `fields` / `def_template` tools know the new
  shapes only.

#### The example by the SRD 5.2.1

- **All the starter library's spells are in the example:** the 75 spells of levels 3 to 9 it lacked (21 of level 3, 16 of
  level 4, 12 of level 5, 11 of level 6, 7 of level 7, 5 of level 8, 3 of level 9) came in through `library_add` with
  their icons, effect pictures, two items (*Diamond dust*, *Eye ointment*) and their German texts: the example has
  all 160 spells and all twelve classes (identical to the starter's), so a level 5 Life cleric prepares Mass Healing
  Word and Revivify and a level 5 wizard can prepare Fireball. The creator's spell page still offers cantrips and
  level 1 spells at level 1.
- **The example's fights, sized by the SRD 5.2.1's encounter levels and played** (each fight with a fighter and a
  wizard, alone and with Dagny, five seeds: the numbers are in ROADMAP.md, part 9): the groups are built for the hero
  with Dagny at the level each area expects (Whisperwood 2, the old mine 3, the Wilds 4), at most about two creatures
  a member. Whisperwood: the rat den Low (four giant rats at most), the goblin camp Moderate (four goblin archers at
  most and the poisoner), the wolf hollow the High fight (a dire wolf and two wolves). The old mine: its rats, the
  nest by the stairs and the lake's bats Low (with a giant wolf spider), the spider lair Moderate (a giant wolf spider
  and two rats besides the lair's spider), Grumbold with the cultist the High fight (the rats near him join it). The Wilds: the forty random groups Low (a worg with up to three
  goblins, giant rats) and the six wolf packs Low (a dire wolf and up to three wolves), the orc camp High (an orc and an
  orc woman beside the chief and his patrol); the coast road's and the ship's journeys Low. The dire wolf and the
  worg came from the starter library. The rat den stays west by the cart road and the wolf hollow in the north-east
  corner under the mountain, Grumbold the cave troll keeps the Bugbear Warrior's stat block (CR 1, 200 XP) and the
  cultist beside him the SRD's Cultist.
- **Dagny brings her chain shirt and shield** when she joins (the SRD's Guard wears both): armour class 16, was 11.
- **The locks' own texts say what the lock is and where its key may be** (a lock's *Locked text* is the line under the
  lock menu's title since 0.42): the forest chest, the old mine's chest, the village and harbour
  gates, Halvar's house, the tavern's store room and the guest, Greta's and Dagny's rooms (English and German). None
  speaks of a padlock to look at, of lockpicks the hero needs or of a key that is tried by itself any more.

#### Alignment and gods

- **The hero's alignment:** the SRD's two axes (lawful / neutral / chaotic, good / neutral / evil), one of nine or none.
  The character creator asks for it on a new step, *Alignment and god* (Neutral at first); *Character creator › Ask
  the hero's alignment* switches the question off (the heroes then have none). No class restricts it and no rule
  follows from it. The character window's *Sheet* shows it after the race; it is kept in the save game. The condition
  **Alignment is…** tests it whole, by one axis or as a set (*lawful* + *good*; *good* alone = any good; negated *evil* =
  not evil), the action **Set alignment** changes it (one axis alone too), and scripts read and change it with
  `alignment()`, `alignment_law()`, `alignment_morality()`, `alignment_is("any good")`, `set_alignment()`,
  `set_alignment_law()` and `set_alignment_morality()`. `status` prints `alignment=lawful-good:LG`; autoplay
  `alignment WORDS`.
- **Gods and pantheons** are a project's own definitions (`defs/gods.ron`, *Characters › Gods*; the SRD 5.2.1 has none,
  so they are not library assets): a name, a title, a description, an alignment, the domains they stand for (words, no
  rule), a holy symbol (`icons/gods/<id>.png`) and the pantheon they belong to (a name the gods share: a pantheon has
  nothing of its own besides its name). A project with gods asks for one on the same creator step, the god's symbol and
  text beside the list. The classes of *Character creator › Classes that must choose a god* (default: the cleric) can't
  go on without one; every other hero may choose one or none; a hero without a god who takes such a class later by
  multiclassing is asked in the level-up window. A god has no rule effect: the condition **Worships**, the action **Set
  god**, `god()`, `worships()`, `set_god()` and `god_alignment()` let the story use it. The sheet shows it beside the
  level. `status` prints `god=solenna:LG`, the open question's answers `dialog_options=[…]`; autoplay `god ID`.
- **The example's Ember Court:** six gods of its own with their holy symbols and German texts: Solenna the
  Hearthkeeper (lawful good), Ormaric the Ledger-Keeper (lawful neutral), Brookwen the River Daughter (neutral good),
  Tamsel the Green Wanderer (neutral), Corvane the Laughing Crow (chaotic neutral) and Vauldren the Ash Below (neutral
  evil). In the chapel Brother Ansel, Brookwen's priest, remarks on a hero whose alignment or god differs from hers,
  offers a good hero and an evil one different answers, and takes the vow of a hero without a god; Brookwen's shrine
  beside the altar blesses her followers once a day (20 hit points and Heroic Inspiration) and stays cold for the
  others (`scripts/faith.rhai`).
- **Emberbrook follows Brookwen (content):** the village's faith is Brookwen the River Daughter (neutral good); Solenna stays
  in the pantheon as the lawful good god. The chapel's shrine is hers (*brookwen_shrine*: once a day 20 hit points and
  Heroic Inspiration for her followers, dry for the others), and *Brother Ansel*, who lived in the example already (his
  schedule, gifts, healing and the daily blessing are as before), is her priest: his talk of her, the answers by alignment
  and the vow are Ansel's now (*Brother Halden* is gone). The crosses are gone: the *Tombstone* carries her three waves
  instead of an engraved cross, and the *Grave Cross* is the *Grave Marker* (`grave_marker`, `grave_marker_3d`, renamed
  with every reference), a wooden stele with the waves cut in and filled with river teal, a pebble on its mound
  (`scripts/art/props/graves.py`). Starter library and German texts follow.
- **Stat blocks' alignment is the same type** (was free text): the starter library's 378 and the example's 52 stat
  blocks and the SRD's 26 humanoids carry the nine or *Unaligned* (beasts; left out of the file), shown translated in
  the bestiary in the nine languages of the runtime.
- **Breaking:** `StatBlock.alignment` is no longer free text. A file that writes it as the SRD's words (`"lawful good"`,
  `"unaligned"`) still reads; any other text (`"any alignment"`, a placed character's stat block in the example's
  village has one) reads as *Unaligned*. New files write the variant (`alignment: LawfulGood`).

- **Answers with conditions:** each answer of a *Choice* may have conditions of its own (`Choice.shown_if`, a list
  of conditions an answer, empty or left out: always shown); an answer whose conditions fail is not offered, the
  answers left out keep their numbers (the variable gets the answer's own number), and when none is left the
  question isn't asked and the variable is -1. The event sheet's conversation rows give each answer *+ only if…*
  (condition rows under it) and say an answer's conditions in its line (*Help (if …)*). Scripts: `choice_shown(text,
  options, shown, var)` with a `true` / `false` an answer. Brother Ansel's question is one *Choice* now (good and evil
  answers by *Alignment is…*) instead of three in a script.
- **A companion's alignment** (its stat block's) shows beside its name at the top of its window, as the hero's on the
  sheet (nothing when unaligned); `status`'s `compwin=` adds its short form (`Brom:N[…]`).

#### People at work
- **The work's effects fly where the stroke lands:** sparks, soil specks, chips and dust come from the held
  tool's far end (the hammer's head, the hoe's blade), or the hand without a tool, at the moment the clip's
  stroke lands: the clip row's *Hit* marks it (the share of the clip; without it the clip's start), and the
  stroke takes as long as the clip (they came from a fixed place in front of the feet on a fixed beat). The
  kit's `craft` and `farm` clips carry their marks. Library and example content.
- **An activity at a thing:** an activity can name the prop it works *at* (a prop of the same map, by name)
  and its own **animation**; a prop can have a **work spot** (*Behaviour*: a place beside it and the way to
  face there, as a chair's spot to sit), where a character working at it stands and faces while it works.
  A new kind, **Working**, plays its animation without an effect. The starter library's anvil, dough table and
  millstone have work spots; in the example Brom hammers at the anvil from its work spot (the anvil back where
  it stood), and Bram at his dough table and Jorun at the millstone knead with the kit's `knead` clip.
- **`status` says what each worker does:** `work=` who:kind:anim>clip@thing[+spot]/stop:facing.
- **The schedules are checked:** Problems lists a schedule stop off its map or out of reach from where the
  character is placed, furniture or an activity's prop its map doesn't have, and (a warning) work at nothing;
  a test walks the example's schedules. In the example the chapel's table and chair stood across Ansel's room
  and closed it off: they moved, and the chair faces up to the table.
- **Sitters on their seats:** a seat's spot put a sitter facing the viewer at the seat's front edge, and one
  facing left or right beside the seat, half behind its side; and the chairs' seats were higher than the
  kit's seat height, so the thighs sank into them. The starter library's chairs are 24 world pixels high
  (30 before) and their and the benches' spots are over their seats. Library and example content.
- **The wilds' sign** reads as a sign in the world, in German too.

#### Example
- **Shelves against the walls (example content, starter library):** the elder's two bookshelves and the six in Tilda's
  shop stand flush against the north wall (they stood half a tile off it, on their 32-pixel grid: the bookshelf and the
  small table have no *Snap to* any more, so they place and turn freely); the bookshelves of the wizard's tower follow
  its round wall, each turned to face the room (between the windows), as does the potion shelf at its top; the
  apothecary's potion shelf and herb rack, the chapel's and the crier's cottage's bookshelves stand against their walls,
  the bakery's bread shelf against the west wall behind the counter, out of the window. Map files written again: `house`, `shop`,
  `wizard_tower`, `wizard_tower_upper`, `wizard_tower_top`, `apothecary`, `bakery`, `chapel`, `crier_cottage`.
- **A room for Tilda to sleep in (example content, starter library):** the back room of Tilda's shop (the strip behind the
  door, east of the counter) is her bedroom now: a bed (`tilda_bed`) where a barrel stood (the barrel moved next to the other), and her daily schedule has a second stop, so at 22:00 she goes to bed and lies there (the *zzz*
  shows) until 07:00, when she is back at her counter and sells as before. The library's floor plan *Floor plan: shop with
  the keeper's quarters* (`plan_shop`) has the same bed. No engine change; the same bed and schedule
  way as Wren's bedroom behind the apothecary.
- **The people again after the new figures (content only):** every character's day was followed again with the rebuilt
  figures (125 stops, a picture each: hammer on the anvil, hoe in the soil, hands at the dough, broom on the floor, sitters,
  sleepers). What was wrong: the dock workers' carrying stops played the carry clip with nothing in their arms, and Wat stood in
  the lane beside the crates so that Nell, walking to her 11:00 stop, stuck behind him for the hour; the starter library's stools
  stood 6 px above the kit's seat height with spots at their front edge, so a sitter was beside or in front of the stool.
  The harbour carries a crate for Wat, Brannoc and Nell (a *Carry prop* action on its map's triggers; Nell from 11:00 to
  17:00, sweeping before), Wat works at the stack from its east side, and the stools are 12 px high with their spots
  centred on the seat like the chairs'. The model check lists *knead* among the animations a figure can have.
- **The tavern's candles in sight:** the candles on the table by the flower pot stood behind a mug; they stand at the
  table's front corner now (content only).
- **The people mended where the audit found them wrong (content only):** the tavern's sitters at the north chairs sit upright at the table (those four chairs half a tile from it); the elder and Tomas each have a bench (a new one on the square, the old one turned to face Up); Hal's evening stop is in the yard, not in the farm gate; Beth hoes facing the soil and Wren's morning farming is at the field's edge with a hoe; Jorun at the millstone and Bram at the dough table stand at their work (no hammer clip); Ansel reads with the 3D open book and sleeps at his bed's side of the chapel; the cow and a sheep stand clear of the fence and the trough; Finnick's chair is no longer hidden by a candle stand.
- **The smith's blow, hoeing and sitting upright:** the kit's figures have clips of their own for hammering,
  hoeing and sitting (one for each build, `scripts/art/kit/clips.py`). Hammering (`craft`) is a one-handed blow
  that keeps facing the anvil and brings the hammer's face down onto the anvil's top in front, the left hand
  holding the work, a blow every 1.1 seconds with the hammer down as the sparks fly (it was the bought
  two-handed swing, which turned the body away and ended on the floor beside the feet). Hoeing (`farm`) puts the
  blade into the ground in front where the soil flies, the body bending into it (the figures stood still with
  the hoe before). Sitting (`sit`) is upright, the back against the chair's back and the hands on the thighs
  (the bought sit bent forward with the elbows on the knees most of the time), at the same seat height for every
  build, so a child sits on the chair instead of sinking behind it. A kneading clip (`knead`, both hands at a
  table's top) is made but no activity plays it yet. The **Smith's Hammer** is a hand hammer now (12 world pixels
  long instead of 20, a smaller head). In the example Brom's anvil stands 3 pixels nearer his work spot. Library
  and example content.
- **The painted world mended:** the ground's painted variants are used: dirt, cobblestone, the
  forest floor, leaf litter, tall and flower grass, snow and the cave floor mix a second painted
  picture of themselves in soft patches (the look study's `_b` pictures, those darker than their
  first picture coloured to match it), so a wide field no longer shows its repeat; the water has its
  ripple map close up (a detail picture three tiles across), is lighter (open water, and the lake of
  the mine's depths no longer nearly black) and its shallows turn sage (122, 150, 128) instead of
  teal; the chapel's stained-glass windows light in their colours at night (their glass lighter and
  more saturated) and inside glow in them (most by day, a little at night); the plaster, timber
  frame and grey stone panels of the interiors and the village's east wall show three pictures
  instead of two (about one panel in five takes the third); the forest's four thin spots outside
  its paths and clearings have six more trees.
- **A pier and bridges built in 3D:** the harbour's pier stands on piles 12 px over the water, a ramp
  up from the quay, an end railing, a lamp on it, three bollards in the water beside it (the old
  posts, keeping their ids) and the boat moored there; the forest's bridge over the brook and the
  village's two bridges over its stream are arched plank bridges with railings (their fences went),
  the water running on under them: the village's the long ones, their ends on the banks. The
  harbour's fishing spot starts south of the moored boat (the bobber landed on it). The village pond's flat jetty stays as it was.
- **German for the classes:** the twelve classes' names, subclasses and features (564 texts); the
  example's German has every text.
- **More paths in the village:** a path by the mill, one curving from the clothesline round the
  north of the pond, and the square's edges (ground only; nothing placed has moved). The manual's
  pictures that show them are taken again: the map screen, fishing by the pond, the map tab, a
  schedule on the map and the light at night (the World view's cards show the paths too small to
  tell).
- **The intro's arrival off the world exit:** the cut-scene's first cue places the hero one tile
  east of the village's *World exit* `road_to_the_coast` (tile 1, 30 on the west road; it stood
  inside the zone at 0, 30), from where the hero walks in as before.
- **One dwarf:** the old mine's trader is the definition `dwarf` (*Dwarf Trader*: the shop of ore
  and tools, the trader's name and description, the plain dwarf's model), in the example and the
  starter library; the placed trader *borli* is the same one as before (same uid, now of `dwarf`).
  The definition `dwarf_merchant` and its model are gone (its model was the dwarf's own file in
  other colours, so no file went with it), also from the figure kit's cast (`scripts/art/kit`).
- **The storm on the coast road knows the horse:** on the horse hired in the village it shies at
  the first thunder (`journey_vehicle()` in `scripts/roads.rhai`; German too).
- **The guard stands with his spear upright:** the Town Guard (the demo guard figure) holds his
  spear upright at the hip at his post and walking (`rest_spear`, `walk_spear`, made on his own
  skeleton), where it lay level; carrying a prop he holds it in both arms (`carry`, `walk_carry`).
  The chickens, bats and owls fall and lie as corpses when defeated (their templates' *Die*).
- **The wizard's tower:** a round stone tower of two storeys at the southern edge of Emberbrook (tile
  39, 53, its door to the south) with a cone roof and lit windows at night, entered through the new
  maps `wizard_tower` (a round room: bookshelves, a table on a rug, an alchemy table, a cauldron,
  candle stands, a chest, stairs up) and `wizard_tower_upper` (a round bedroom with a bed, a chest, a
  bookshelf, windows, stairs down) and lived in by Aurelian (an elf, a new placed character with
  three lines about the tower). Its props are `wizard_tower`, `wizard_tower_room` and
  `wizard_tower_upper_room`; German complete.

- **The painted world, adopted from the look study:** the village chapel's stained glass is more
  saturated and glows in colour at dusk and at night (the window picture and the glass of
  `window_stained_glass`, which now has glowing glass at dusk and night); water is lighter and bluer
  with a teal rim (halfway to the study's strength); the plank deck of jetties and bridges is lighter
  and warmer, told from the forest path; the old mine's depths (darkness 0.78 to 0.55) and the
  forest (0.8 to 0.6) are readable at night; and about three of ten panels of the timber frame,
  plaster and grey stone walls of the interiors and the village's east wall show their other picture
  (the props `timber_frame_thin_b`, `timber_frame_thin_side_b`, `plaster_panel_thin_b`,
  `plaster_panel_thin_side_b`, `grey_stone_wall_thin_b`, `grey_stone_wall_thin_side_b`,
  `grey_stone_wall_b`), in the example and the starter library; German complete.
- **A day lasts three hours:** the example's *Day length* is 180 real minutes (it was 24): a game hour
  takes 7.5 real minutes, so the sun, the shops' hours and the villagers' day move slowly enough to
  play through. A new game's default stays 24 minutes; the starter library's project is unchanged. The stalls that fill
  up by the day hold more for it: Finn brings five trout a day (up to twelve), Bram bakes four apple pies (up to ten).
- **More kinds of tree:** about a third of the trees standing on the maps (the forest, the village,
  the wilds, the harbour, the wayside and the gull isle: 20,000 decorations and 111 placed trees, chosen by
  a fixed seed, in place; no tree a trigger, name or script holds was touched) are now shape variants
  (slim, broad, tall, lopsided, crooked, dense, small) or one of the new species: birches at the lighter
  edges and in the village, willows by the water, young spruces among the pines, an autumn oak in the
  village and in the wilds, and a few dead trees (one in the forest, two in the wilds). Two apple trees of
  the orchard are a slimmer and a broader one. The weaker pictures were touched up (the young willow
  greener and fuller, the dead trees darker with solid boughs, the young spruce fuller, the birches with
  lighter trunks and no stray leaf pixels), and a dead oak stands by the village graveyard, off the
  path.
- **The forest path starts quietly:** the giant rat that saw the hero from the entrance (9,21) sleeps
  further north (10,15), Rook the deserter waits off the path (21,14, was 18,19), and the rat den lies
  three tiles further south (from row 31, its edge was on the path): a hero walking in from the village
  reaches the bridge before a fight (it started two tiles in).
- **The pier ramp's foot without a dark edge:** the lip at the ramp's foot (`pier_ramp_3d`, also in the
  starter library) rises out of the paving to just under the first plank and runs on under it; its top
  stood a little over the plank's end, a face in the shade that showed as a thin dark line along the
  foot close up.
- **Tomas fishes at the pond:** his 17:30 stop stood on the pond's water (65,45), which no one can walk
  to, so he fished on the village square where he was; it is on the bank just above it (65,44), facing
  the water.
- **The exits' doors and the cave entrance are models again** (also in the starter library): the
  wooden, arched and dungeon doors and the cave entrance, laid in the *Flat* layer where an exit is,
  lie there as their models (on their backs) instead of as pictures; their models and icons as before
  they became pictures again.
- **The lever's states apart:** the lever's knob is red when it is off and green when it is on (its
  model, picture and the source picture in `scripts/art/props/pictures/`), also in the starter library;
  at the game's size the knob leaning left or right alone was hard to tell apart.
- **The forge's fire only glows:** its glow is marked by a stricter rule (`mark_glow.py`'s `MARKED`),
  so no orange specks on its stones light up; also in the starter library.

#### Starter library
- **The clothes of the starting sets can be worn** (the maintainer, 2026-12-17: the hero got clothes with the starting
  equipment that did nothing): *Clothes, common*, *Clothes, traveler's*, *Clothes, fine*, *Clothes, costume*, *Robes*
  and *Vestments* go into the *Clothing* slot (AC 0, one to a slot) and show on the figure: common and traveler's
  clothes as the kit's `clothes`, fine clothes and the costume as the `doublet`, robes and vestments as the `robe`.
  A new hero still starts in the look chosen in the creator, the clothes in the bag until put on. Each has a short
  description (German too); SRD costs and weights are kept. The example the same.
- **The smith's hammer has an icon in the new style:** rendered from its model onto the gear icons' sheet like the
  others (`scripts/art/kit/icons.py`), instead of the old pixel icon; the example the same.
- **Beds:** the sleeper lies 8 px nearer the foot of the `bed` and `inn_bed`, so the head is on the pillow.
- **The painted variants and the ripples in use:** the natural ground materials have their painted
  variant as second texture (mud too), the liquids their ripple maps as a detail picture laid small
  (water, swamp water, the waterfall pool, lava; dungeon water and the canal the water's); the water
  is lighter with sage shallows; new props `plaster_panel_thin_c`, `plaster_panel_thin_side_c`,
  `grey_stone_wall_thin_c`, `grey_stone_wall_thin_side_c`, `timber_frame_thin_c`,
  `timber_frame_thin_side_c` and `grey_stone_wall_c` (the panels' third pictures); the stained-glass
  window's models glow in the glass's colours (`mark_glow.py --stained`) and the chapel's window
  picture is lighter. The library grows by about 12 MB, the example by 11 MB (the variants are 1024 px pictures).
- **The giant rat and the troll can be seen:** the textures of the giant rat and of Grumbold's troll (`demo_rat`, `demo_troll`) are lighter, with a lighter belly and a lighter rim along the back, so they show in the mine, at night and under a fight's tile marks; the kit troll's skin colour (`troll`, also the ogre) is a lighter grey-green.
- **A new troll:** the troll (`troll`: the characters `troll` and `cave_troll`, the troll race's body) is a textured 3D model of its own (24,307 triangles, textures kept as supplied, 2048 px down to the engine's 1024 on import; its idle, walk, attack, hurt, die and sit are its own clips, the other animations the kit's shared clips) instead of the kit's figure. The kit's figure goes on as the **ogre** (`ogre`, file `models/ogre.glb`, the kit's `ogre` head; the ogre, Hezrou, Nalfeshnee and the ogre zombie use it) with a warmer, ochre skin colour; the `troll` model has no *skin* colour feature any more. Library content.
- **A new ogre:** the ogre (`ogre`, the character `ogre`) is a textured 3D model too (13,000 triangles, its textures kept as supplied: 4096 / 4096 / 2048 px down to the engine's 1024 on import, 50 MB down to 6 MB; own clips like the troll's, and it plays the troll's `Hit_Reaction_1` and `Stand_Up4` as shared clips). The kit's figure that was the ogre goes on as the model `brute` (the kit's `brute` head: Hezrou, Nalfeshnee and the ogre zombie use it), so the ochre colour of the ogre above now belongs to it. Library content.
- **A new cow:** the cow (`cow`) is a textured 3D model (15,521 triangles, its texture kept as supplied, 2048 px down to the engine's 1024 on import; its idle is `cattle_idle01`, its walk `cattle_Fwalk` (the head-down walk), its death `cattle_dead`; it has no attack or hurt clip: cows can't be fought). The kit's sculpt of the old cow goes on as `models/bull.glb` for the Gorgon only. Library content.
- **German for every asset:** the starter library has `lang/de.ron` (3209 texts: the items, spells,
  classes, characters, props and every other asset's), and offers German in its `project.ron`; its assets
  bring their German into a German project.
- **Every creature falls when defeated:** the rig templates of birds, flyers, blobs, floating
  bodies and dragons have a *Die* clip, as the four-legged one had (a bird and a dragon fall onto
  their side, a flyer drops onto its belly with its wings spread, a blob runs out into a puddle, a
  floating body topples over); the library's creatures on them play it and lie in it as corpses,
  where a white burst left a corpse in its standing pose.
- **The figure kit carries and stands guard:** its people hold a carried prop in both arms
  (`Carry`, `Walk_carry`) and a spear or polearm upright at the hip out of a fight (`Rest_spear`,
  `Walk_spear`), in the shared clip file every kit figure plays.
- **Noto Serif CJK for Korean and Traditional Chinese:** `noto_serif_cjk_kr` (cut to KS X 1001:
  the 2,350 Hangul syllables of everyday writing, 4,888 Hanja and the symbols; 8,553 characters,
  2.2 MB) and `noto_serif_cjk_tc` (Big5 level 1 with Big5's symbols: 6,360 characters, 1.9 MB), the
  smooth fonts beside the Japanese and Simplified Chinese ones, cut by `scripts/fonts/build.py` from
  the official Noto Serif CJK 2.003 under the same licence. A game's own Korean or Traditional
  Chinese texts take them as a fallback on the *Look & feel* page (first, for the game's main CJK
  language); the pixel fonts Fusion Pixel KR / TC stay.
- **Round props:** *Wizard's tower* (`wizard_tower`, a round stone house under a cone roof) and
  *Wizard's tower, ground floor* / *upper floor* (`wizard_tower_room`, `wizard_tower_upper_room`:
  round rooms of 12 x 12 tiles in stone wall), with what they need, for a creator's own towers.
- **The pier and bridge kit:** *Pier deck*, *Pier end*, *Pier ramp* (walked on), *Pier railing*,
  *Bollard*, *Pier pile*, *Plank bridge* and *Long plank bridge* (arches, walked on), 3D models built
  by `scripts/art/props/pier_kit.py` on the plank deck's wood (rails thick enough to cast a shadow,
  the ramp's foot a bevelled lip out of the ground), and the structures *Pier start*, *Pier
  section*, *Pier end*, *Brook bridge* and *Stream bridge* (*Piers and bridges*), with German names.
- **Thirty shape variants and ten new trees:** slim, broad, tall, small, lopsided (oaks), crooked and
  dense (pines), leaning (palms) variants of the Big Oak, Young Oak, Big Pine, Young Pine, Apple Tree, Palm
  Tree and Small pine (made from the pictures by script: the same felling, loot and regrowing as the tree
  they come from; a broad or lopsided one is a hair smaller to keep the sheet under 2048 pixels), and new
  trees made with Meshy: **Birch** and **Young Birch**, **Willow** and **Young Willow**, **Spruce** and
  **Young Spruce**, **Autumn Oak**, **Dead Oak** (a tree without leaves), **Withered Tree** (a few last
  leaves) and **Young Dead Tree**, each with a stump (a cut face with rings) and its German name. The
  *Forest* scatter set brings them all (the old trees about 40 %, the variants 40 %, the new species 20 %,
  the autumn oak and the dead trees rare), and a new *Grove* set brushes light birch woods.
- **The ice block and the small cactus read as before:** their models' textures are graded so that at
  the game's size the ice shows its white cracks and the light inside (it looked like blue stone) and
  the cactus its lighter green (it was darker than its picture); `scripts/art/props/retexture.py`. The
  frozen bush stays as it is: its model reads better than its old picture.
- **The candle ledge's flames glow, not its wax:** its glow is marked from the flames only.

### Figures

#### The nine playable races from base meshes
- **Humans, dwarves, elves, half-elves, halflings, gnomes, half-orcs, tieflings and dragonborn are new**, man and woman
  each (18 bodies), from the user's own base meshes (painted, rigged, twenty clips of their own): they replace the kit's
  bodies and heads in the starter library and the example, in every build, and the people of the cast stand on them (the
  52 people of the cast on the humans: villagers, guards, the smith, farmers, priests, bandits, vampires and devas; the dwarf trader, the elves
  and the elven herbalist; the lizardfolk, sahuagin and merrow and the half-dragon veteran on the dragonborn; the satyr, the
  bearded and chain devils, the succubus, the erinyes and the marilith on the tieflings). Half-orc and dragonborn men stand
  1.9 m, their women 1.8, tieflings 1.7; half-elves are as tall as humans. Every outfit (the dress for women), a cloak and
  hood, hair styles, beards and headwear are made for each body and head, sized to the race's head. Each race has the humans'
  animation names; the short races sit upright on the same chairs, and the races whose files bring fewer clips borrow the
  rest; felling a tree is a two-handed chop of their own (both hands on the haft, the axe over the right shoulder and down into
  the trunk), made for every body by the kit, which the builds play too. Skin tones tint the painted skin through a mask (greens for half-orcs, reds for tieflings, a dragonborn's colour from
  its ancestry as before); hands close into fists round what they hold.
- **Three builds: slim, strong and heavy:** each of the 18 bodies comes as it is (*slim*), *strong* (broad shoulders, a
  deep chest, thick arms and legs) and *heavy* (a round chest and belly, fuller hips and thighs), reshaped on the same
  skeleton by the kit (`scripts/art/kit/reshape.py`), so every animation fits; heads and heights stay. The races list all
  three per sex, so the character creator's **Body** row is back, naming the build alone under the race: "Slim", "Strong",
  "Heavy" (German *Schlank*, *Kräftig*, *Füllig*); dwarves and half-orcs keep their muscular body as their lightest, "Sturdy"
  (*Stämmig*). (Editor lists that show models by name, a character's *Model* or the clip workshop's *From*, show these few names
  for many models.) A build is a look only.
  Clothes, robes, the cloak, the plate (widened to the build's chest, belly and limbs before it is fitted), long hair, the
  long beard and the hood are fitted to each build; short hair, short beards and hats are the body's and fit its builds.
  Heavy figures, and a little the strong ones, hold their arms out from the body standing, walking and running, so the
  forearms pass the belly; seated on a chair, a bench or a stool, each strong and heavy build has a sit of its own with the arms
  turned out until its forearms and hands lie on its fuller lap instead of in it (2 to 26 degrees, solved per build). The cast: the guards and the smith are strong, the innkeeper, the baker and the miller heavy.
  About 229 MB more in the starter library and as much in the example (672 files each).
- **Rules of each race's pieces:** pointed ears stay clear of hair and headwear (on elves, half-elves, halflings and gnomes
  the helmet is a dome round the whole head, so the ears are under it, as under the hood); a tiefling's **horns** come through
  hair, hoods and helmets (each is cut round them: the horns are found on the mesh); a half-orc's **tusks** stay free of any
  beard and its helmet is open-faced; a dragonborn has no hair and no beards, its helmet is a cap above the eyes over the
  snout (no nose guard) and its hood is open over the snout; dwarf women may wear a beard, elves (the high elf too) don't:
  the kit makes them none, and the four elf beards it once made (`elf_m_beard_short`, `elf_m_beard_long`,
  `elf_m_strong_beard_long`, `elf_m_heavy_beard_long`) left the starter library and the example; the elves' hood and helmet now
  lie on the bare chin (half-elf, halfling, human, half-orc, gnome and tiefling men and dwarves choose one or none;
  dragonborn and the other women have none). The meshes have no tails; the
  tieflings and dragonborn got theirs back as pieces of their own (*Tails* below). The orcs (`orc`, `orc_f`, `orc_chief` and the monsters on their figures) keep their
  figures, now named *Orc*.
- **Their clothes hang like cloth:** no muscles under a shirt; cloth stands off from chest to belt and is gathered by the
  belt, sleeves and trousers are roomy, hems flare, cuffs, collars and round necklines have an edge; folds and the shade under
  belts and in armpits are painted into the cloth. Aprons, the tabard (joined over the shoulders) and the cloak have thickness
  and curve round the body. An outfit is 4.5 to 7.5 thousand triangles (was 10 to 24 thousand). Armour has its own forms
  (pauldrons, a cuirass line, faulds; the plate itself is the next section).
- **The cloak and the long skirts swing:** the cloak is a yoke lying on the shoulders, closed at the throat by a gold brooch
  and open below it, and falls loosely and straight to just above the ground (on the short races above the ankles), clear of
  plate and pauldrons and with no tunic showing through; from behind it is narrow at the neck and its nape lies flat without
  creases; its sides fall behind the arms (an arm no longer shows through its front edge); the hood is one piece with it,
  coming up out of its neckline round the head (the ears inside it) with no gap at the nape, in the cloak's own colour (a
  colour of its own, `cloak`, not the clothing's). The cloak hangs on five chains of four sway bones and trails, swings and
  settles with the figure, kept out of the arms, legs and back; a sway chain hanging from inside a collider (the cloak's edge
  by the arm) keeps out of the part of it beyond its fastening instead of ignoring it. The robe's and the dress's skirts hang
  from the hips on eight chains round the legs, one tube the legs walk inside, lying on a sitter's lap, the knees drawn
  together, and falling from the knees (the weights are fitted to the sitting clips and the walk); aprons' and the tabard's
  panels lie on the lap too. The legs under skirts are painted in the dark cloth colour. The cloak is fitted round the
  tabard too and settles on it (its back panel comes through the cloak less; patches of it still show on the half-orcs). Every
  race's cloak, robe and dress swing, their chains and colliders made on each body. The skirts' shin colliders are as thick as
  nearly the whole shin, the calf too, so the hem no longer settles into the calves and lets the trousers through at the back
  (seen on the gnome man's robe in the strong and heavy builds).
- **Hair and beards are real bodies of hair, and they hang and swing:** thick locks over the head and a fringe, long hair a
  mass of locks with uneven ends, the ponytail a tube of locks with a tie, a long beard a body of hair over the chest (a
  dwarf's down to the belt), short beards thick round the jaw. The hairline runs down in front of the ear to where it joins
  the head, over its root and on behind it to the nape; the ear itself stays free (found on each head's mesh), long hair falls
  behind it, and pointed ears come out of the hair only from their root. A beard covers the cheeks, the jawline, the chin and
  the upper lip and hangs down and a little forward from the jaw, stopping at the jaw's angle: the neck, and the side of it
  under the ear, stays bare. A long beard is wide at the jaw and tapers to a soft tip, a finer mesh (thirty rings down it,
  forty-five round) on five chains of six bones each. Long beards, long hair and the ponytail hang on sway chains (a long
  beard on three chains from the jaw in the first fitting, long hair on five from the back of the head, the ponytail on one),
  fall with gravity, lie on the chest and the back (kept out of the chest, neck, shoulders and back), swing a little when the
  head turns or the figure walks and settle when it stops; stiffer than cloth, so they keep their shape. Short hair and short
  beards stay on the head. Long hair and the ponytail lie over the outfits' backs on every race, built clear of the plate's
  backplate and gorget, the mail's and the leather's collars and the robe's, and over the widest back. (The playable races'
  hair, beards, helmet and hood are now the Meshy-made pieces of *Hair, beards and the helmet made with Meshy* below; only
  the hats are still made this way.)
- **Small folk hold smaller things** (halflings and gnomes 0.72, dwarves 0.85 of a human's sword, bow or lantern).
- **Every body sleeps in the bed** with a `sleep` clip of its own (the lie-down's end, on the mattress), its head on the
  pillow. **Miners stand at the rock:** the ore veins (copper, iron, silver, gem, coal) have a work spot in front of them, as
  the anvil has.
- **Felling, mining, sitting:** felling a tree plays the sword's slash and mining the hammer's swing, each with the stroke mark
  found in the clip; mining aims at the rock face (the hammer's swing is turned upright through the blow, so the pick lands in
  front at the waist's height instead of in the ground: the clip `Aimed_Heavy_Hammer_Swing` of each body); sitting plays the
  upright sit of the meshes' own set.
- The figure kit builds them (`scripts/art/kit`: `meshfigures.py` over `bodies.py`, `garments.py`, `headpieces.py`, the files'
  preparation in `meshprep.py`: welding, the armature's scale, hand and toe ends, a lighter head, skin at the neckline, ears);
  the next race is a table entry and its two files (the kit's README says what they must hold).
- **Breaking:** the kit's files of these races are gone from the starter library and the example: the human files
  (`hero.glb`, `heroine.glb`, `kit_<outfit>_hero_<build>`, `kit_hair_<style>_hero`, the beards and headwear round those heads:
  110 files), those of the dwarves, elves, gnomes, half-elves and halflings (`dwarf.glb`, `elf.glb`, `gnome.glb`, `halfelf.glb`,
  `halfling.glb`, their women, `kit_<outfit>_<race>_<build>`, the hair, beards and headwear round those heads) and those of
  the tieflings and dragonborn (`tiefling.glb`, `dragonborn.glb`, their women, the tailed cloaks among them); a project's own
  definition naming one must name the new pieces (`human_m_<outfit>`, `human_f_hair_<style>`, `dwarf_m_<outfit>`,
  `elf_f_hair_<style>`…). The model ids (`hero`, `heroine`, `dwarf`, `elf_f`, `tiefling`, `dragonborn_f`, their builds, the
  cast) stay, so characters, races and saves still find them. The half-orc race's bodies are new ids (`half_orc`, `half_orc_f`
  and their builds; `orc` and `orc_f` stay the orcs'): a saved character made as a half-orc keeps the old orc figure until
  it is made again.

#### Plate armour, hair, beards and the helmet made with Meshy
- **The plate armour of the playable races is new**: the user's Meshy-made suit of plate (cuirass, pauldrons, couters,
  tassets, greaves and sabatons, painted steel and leather straps) fitted to each of the 18 base-mesh bodies, with real plate
  gauntlets over the hands (a flared cuff and a shell round the body's own fist, fingers, thumb and knuckles; nothing of the
  hand shows through). The kit's new step `scripts/art/kit/meshyarmour.py` does it for any such armour: the shell is wrapped
  round the body by bone, straightened, closed round the body's own neck, its feet lengthened and set on the ground, pushed
  out of the body where it goes in, cut by Blender's decimation (symmetric) and weighted to the rig; tiefling horns and
  dragonborn snouts stay free (they are above the collar). The plate is one steel: greaves, sabatons, arm plates and gauntlets
  are as light as the cuirass; a woman's breastplate is one plate with a ridge down the middle and a waist, not a cast of the
  bust; the gorget rises higher at the back, so a dwarf's or half-orc's nape no longer shows above it; halflings and gnomes wear
  thinner plate and smaller sabatons. Each file is 10,475 triangles and about 800 KB (the first fitting without the gauntlets
  was 6,939 and 700 KB; the kit's old plate 6,100 to 6,900 triangles and 300 to 530 KB: the painted texture). Long hair,
  beards and the cloak are fitted round the new plate.
- **The hair, beards and helmet of the playable races are new**: pieces generated by Meshy, fitted by the kit's new step
  `scripts/art/kit/meshyhair.py` to all 18 base-mesh heads. Short and long hair (a men's and a women's cut of each), the
  women's ponytail (a braid), the short beard, the long beard (the dwarves get a braided dwarf's beard, the others a full
  one) and the open-faced helmet. **New style *Shoulder length*** (`hair_shoulder_length`) for the men of every race but the
  dragonborn. The bun, the mohawk, the men's ponytail and the hood followed (next section); the hats are the kit's as before.
- Each head registers the piece on its own ears, chin, crown and nose; a moustache sits on the head's own nose base and lip
  line, and the beard leaves the mouth free: the mouth is found on each head's painted face (the dark line between the lips),
  the moustache ends just above it and the hair below the lower lip begins under it (before, the moustache hung over the mouth
  on the human, gnome, tiefling, half-elf and the dwarf woman's short beard, and over its corners on most heads). Hair ends at the ear's root with the ear over it, and lies against the back of every outfit (also the plate and the
  cloak). Beards stay on the face and off the throat. Halflings' and gnomes' long hair and beards are shorter for their short
  necks. A tiefling's hair is cut round its horns, and a half-orc's beard round its tusks. Hanging hair and braids sway
  (stiffness 0.8) on colliders measured for the piece. Hair is one hue under a mask, so all of the creator's hair colours take
  it evenly; a beard's metal rings keep their own colour. Hair and beards are 3,500 to 8,100 triangles with a 512 texture and
  175 to 365 KB (the kit's were 2,000 to 7,800 triangles and 70 to 230 KB).
- **The helmet keeps its shape:** steel doesn't bend, so it is not warped onto each head like hair: it is placed, turned and
  scaled (each axis within a few per cent) as a whole, as small as clears the head, the ears and a long beard. The barbute's
  rounded skull, ridge, riveted brow band, cheek plates and nasal bar stay as made, its face open; the nasal is turned up off a
  long nose. Horns and pointed ears that would make it a bucket come through clean holes with a raised rim instead. The
  dragonborn wear an open helm made from it for the snouted head (dome, brow band and a neck guard, covering only the crown;
  a cap above the brow, 2,100 triangles). Its steel is as light as the plate's, so helmet and plate read as one suit. 4,000
  triangles, up to 6,350 with the holes and rims (the tieflings'), 175 to 275 KB (the kit's was 600 to 2,200 triangles and 20
  to 60 KB).
- **Breaking:** the plate takes no clothing colour any more (it is painted steel), and its definitions lost their colour
  features; ids and files stay. Hair, beards and helmets look different: their ids and files stay, the hair colour feature
  now has a mask (`models/meshy_<piece>_mask.png`).

#### The bun, the mohawk, the men's ponytail and the hood made with Meshy; tails
- **Four more Meshy pieces replace the kit's:** the **bun** (on men's and women's heads, as before), the **men's ponytail** (the
  best of a sheet of four busts, on one sway chain), the **mohawk** (a narrow upright crest along the middle of the head from the
  hairline to the nape, the sides bare: Meshy's strip, carried on down the back of the head to the nape) and the **hood** (a wool
  hood with a short shoulder cape and a gold clasp at the throat; the cape since cut away: *Hoods without the shoulder cape* below), fitted by `meshyhair.py` to every head that has the style. The
  hood keeps Meshy's own shape, cowl and cape alike: placed whole on the head and the shoulders, its cowl a little shallower and
  turned back so the face shows in the game's views, then only pushed out where it went into the head or the clothes; no room is
  left for hair (the hood hides it), beards come out below, pointed ears are under it, horns come through clean holes. With the
  *Wool Cloak* the cape goes under the cloak and the cowl comes out of the cloak's collar, closing the nape; alone it lies on the
  shoulders. It takes the clothing colour as before (a tint under a mask over the baked wool, the clasp stays gold). The
  dragonborn keep the kit's hood (Meshy's folded at their nape). 6,000 triangles the hood (the tieflings' about 5,990 with the
  horn holes), 5,000 the mohawk, 7,000 the ponytail, a 512 texture, 190 to 255 KB. Ids stay.
- **Tails are back on tieflings and dragonborn** (`scripts/art/kit/tails.py`): a tiefling's long and thin with a dark spade, a
  dragonborn's thick and tapering, sizes after the old kit's. Each is a piece of its own on the hips with a stiff six-bone sway
  chain (it keeps its curve and swings as the hips turn, kept off the legs by colliders), not part of the body's file: the engine
  sways pieces only, and a piece can be hidden. It takes the body's skin colour (or the dragonborn's scales) through a mask over
  the body's own skin texels. The robe, the dress and the cloak hide it; it comes through shorter clothes and the plate where it
  meets them. On the four bodies and on the cast standing on them (not the satyr). 610 and 720 triangles, 35 to 45 KB.
- **Mended:** the dragonborn woman's helmet is measured as the man's (by the cranium's width; her longer neck made it large) and
  raised to his brow line; the women's breastplate has a clearer line under the chest and a narrower waist (`meshyarmour.py`
  `UNDER`, `WAIST`); a halfling's long beard ends on the chest.

#### Plate by build, the chop from behind, the dwarves' hood
- **The dwarves' and half-orcs' plate follows their build:** their sturdy, strong and heavy builds looked nearly alike in plate (the
  suit was only widened per build). Now each build's plate is fitted on the sturdy body and moved as the body moved into the build
  (`meshyarmour.follow`), then given the build's own forms (`shape_torso`, `bodies.BUILD_PLATE_FOLLOW`): the strong build's breastplate
  deeper, its backplate broader and its pauldrons larger and further out; the heavy build's breastplate, backplate and faulds round over
  the belly; the arm and leg plates as thick as the limbs under them. The dwarf women's strong and heavy plate take the men's forms
  (their breastplate's line kept), and the half-orcs' builds have thicker arm and leg plates and a raised yoke
  (`bodies.BUILD_PLATE_FOLLOW_BY`), so less of the body comes through the plate than before. The other races' plates are as they were.
- **Felling, both hands on the haft:** the left hand now holds the axe's haft below the right one, near its end; higher up the left
  arm couldn't reach it through the swing, and seen from behind the hand hung beside the haft. The swing's arc bulges out less to the
  right, and at the blow the right elbow is out to the side, so the edge comes in a little from the side, not only from above. The
  stroke mark (the moment the wood is hit) is as it was; the blade's path is close to the old one (at the blow some 7 cm further
  to the figure's left). Every body's clip file.
- **The dwarves' hood:** no dark crease at the nape (the cowl's back folded into the cape on a short neck: the cowl is eased into the
  cape from higher up); the cape stands over the plate's gorget and pauldrons (by at most 4 % of the height, so it lies no further off
  the clothes without the plate) and lies deeper under the cloak, so its folds no longer show through the cloak's back.
- **Hoods without the shoulder cape:** every hood ends at the foot of the neck (the maintainer's choice): the shoulder cape is gone on
  every race, sex and build, over clothes, leather and plate alike, and with it the plate's gorget and pauldrons and the leather's
  shoulders showing through it. The Meshy hood is cut level just above the neck joint and its cut closed by a hem (the cloth's two faces
  joined), its lower cowl drawn in round the neck onto what is worn there, so it ends as a hood, not a short cape (`meshyhair.cut_level`,
  `tuck`); the dragonborn's hood (the kit's) ends at the cloak's neckline. Over clothes the throat and, on the half-orcs and dragonborn,
  the back of the neck above the shirt now show; with the *Wool Cloak* the hood sits above the cloak's collar. The monsters' hoods
  (`kit_hood_8`, `kit_hood_10`, `kit_hood_orc`, `kit_hood_orc_f`: a cap over the head and the nape) had no cape and are as they were.

#### A class suggests a build; the builds' loose ends
- **A class suggests a build** (the maintainer, 2026-12-17): a class has a **Suggested build** (`build`, `strong` or
  `heavy`: one of the builds the races' bodies come in, chosen from those in its form). The character creator starts the
  hero on the race's body of that build and follows the class while it is changed, until the player chooses a body by
  hand; a race without the build keeps its first body. The starter library's and the example's fighter, paladin and
  barbarian suggest `strong`, the other classes none.
- **The character workshop's figures in each build:** *Change…* has a **Build** beside its search (*As made*, *Slim or
  sturdy*, *Strong*, *Heavy*): a figure made on a race's body (the villager, the wizard, the guard) is shown as that race's
  body of the build wearing the figure's pieces by their style; figures of no race's body, or of a race without the build,
  are left out. Editor scripts `char build B`, `char preset ID`; the workshop's status line ends with `build=`.
- **A character's form offers its race's builds:** its *Model* is a choice of the bodies of its model's race (both sexes,
  by name) while the model is a race's body, instead of every model; other figures keep the full picker.

#### The kit's earlier figures: heads, builds and light meshes
The nine playable races now stand on base meshes (above); what follows was made for the kit's own figures on the way and holds
for what is still the kit's (the creatures, the heads of goblins and the like, the hats, the dragonborn's hood, the item models).
- **Heads:** the kit's people got new heads (a cranium and a jaw from tables, a nose, lips, a chin, brows, cheeks and ears;
  eyes, brows and mouth drawn on the finished mesh; a dragon's head as one wedge, tusks as lower canines), and the hair,
  beards, hats and helmets were built again against them. Then the playable races' heads (human, elf, half-elf, dwarf,
  halfling, gnome, half-orc, tiefling, dragonborn; men and women) were made from Meshy reference busts
  (`scripts/art/kit/meshyhead.py`): real faces, jaws and necks on the kit's skeleton, in the kit's colours, so skin and hair
  colours still apply, each with its own hair styles, beards and headwear built round it (`kit_hair_short_hero`,
  `kit_hood_tiefling_f`…) and the outfits built again with their collars round the new necks. Half-elves and gnomes had heads of
  their own from then on (the `halfelf` and `gnome` bodies in four builds; they used the elf's and the halfling's). A tiefling's
  horns are dark brown, darker at the tips, in colours no skin choice changes. Library content: the starter library's and the
  example's 1,170 kit files were rebuilt (`scripts/art/kit`), the starter library grew from 396 MB to 454 MB (627 figure
  files); the colour features (skin, lips, hair) still find their colours. These heads were replaced again by the
  base-mesh figures of *The nine playable races from base meshes*, below.
- **Body types:** every playable body (human, elf, tiefling, dwarf, halfling, half-orc, dragonborn, each for both sexes) exists
  in three more builds, *slim*, *sturdy* and *muscular*, on the same skeleton and height, with an outfit of every style, and
  the cloak, built for each. The races list them (`bodies_male` / `bodies_female`: average first), so the character creator's
  *Body* row offers them by the models' names ("Human (muscular)") and shows the names translated (the bodies a race offers are
  collected for translation); the builds carry the skin colours of their race. `cast(..., kind=...)` in the kit gives a figure of
  the cast a build; the example's smith and town guard are muscular, the female guard, the innkeeper, baker and miller sturdy,
  the elder, priest and wizard slim. Library content.
- **Real shoulders, better hands, bodies from a reference:** the kit's bodies and every outfit are modelled directly as
  low-poly meshes (`scripts/art/kit/lowpoly.py`) instead of sculpted voxels smoothed by Blender: a shoulder with a rounded cap,
  collarbones and an armpit, arms that taper and swell by build, hands with a thumb and four fingers whose fist closes round a
  held item (the grip line unchanged, so items sit where they did), chest, bust, waist and hips at an anatomy reference's
  heights for women and men. A body or outfit has about half the triangles it had (an outfit about 8,000 on average, at most
  9,900, instead of 16,000). Outfits are built for each playable race's head and build (`kit_clothes_tiefling_f_medium`…), so
  collars fit each neck. Library content.
- **Tails are back** on the kit's tieflings and dragonborn, for both sexes and every build, under every outfit; their cloaks have
  a slit the tail comes out of. **Cloaks** lie over both shoulders with a collar and a clasp, as wide as the shoulders and a
  little wider at the hem, to mid-calf (they were a strip down the back). (The base-mesh tieflings and dragonborn have no
  tails: see above.)
- **Gear, hair and headwear as light meshes:** every item model, and the hair, beards and headwear of the kit's own heads, are
  rounded meshes made from their voxels (round grips and shafts, bevelled blades, guards, pommels and axe and hammer heads,
  rings as rings, the sickle's blade one curve), at the same size and grip.
- **Creatures as light meshes:** 51 of the 58 sculpted creature files (wolves, horses, spiders, birds, the dragons, slimes,
  bears, lions and panthers, sharks, octopuses, elementals, the mimic…) are modelled directly like the bodies
  (`scripts/art/kit/beasts.py`): bodies swept along their bones, heads with a snout, a lower jaw, ears, horns, eyes and teeth,
  wings and fins as thin surfaces, paws, hooves and claws. Same skeletons, animations, heights and colour features; 1,000 to
  10,600 triangles each instead of 16,000 (280,000 instead of 811,000 for all), 6.2 MB instead of 17.4 MB (the starter library
  545 MB to 534 MB, the example 469 MB to 467 MB). A slime's mouth and a drake's belly bands now take the colour feature (a black
  pudding's mouth is dark, a hydra's bands follow its skin). The centaur, the drider, the earth elemental, the worm, the tiger,
  the snake and the cobra stay sculpted (their light versions were no better). Library content.
- **Still smoothed voxels:** the kit's own heads (goblins, the brute, skeletons, giant, fiend, imp, kobold) and seven creatures
  (above).
- **Sizes:** the starter library grew from 482 MB to 531 MB and the example from 415 MB to 456 MB (the outfits of each playable
  head; the item models are larger as meshes, 22 MB instead of 7 MB).
- **Applying the kit** (`scripts/art/kit/apply.py`) removes the kit's pieces the build no longer makes when nothing names them
  (the build-named outfits the per-head ones replaced).

#### The old figures leave
- **Every playable race has one body per sex**: the base-mesh bodies (`hero` / `heroine`, `elf` / `elf_f`, `halfelf` / `halfelf_f`,
  `dwarf` / `dwarf_f`, `halfling` / `halfling_f`, `gnome` / `gnome_f`, `half_orc` / `half_orc_f`, `tiefling` / `tiefling_f`,
  `dragonborn` / `dragonborn_f`). The creator shows no *Body* row while a race offers one body; new builds come later.
- The starter library and the example lost what was left of the old figures: the bone-scaled builds of the playable bodies
  (`hero_slim`, `heroine_sturdy`, `dwarf_f_muscular`… 54 definitions), the orcs' builds (`orc_slim` … `orc_f_muscular`) with their
  outfits and cloaks (75), and the cloaks of builds nobody of the kit's own wore any more (`kit_cloak_medium_slim_m`,
  `kit_cloak_dwarf_m`… 20): 149 model definitions and 89 files (16 MB) each. The orcs, goblins, skeletons, giants, fiends, imps and
  kobolds keep their figures and pieces; the cast's own broader or slighter figures (the guard, the smith, the elder) keep their bone
  scales. The kit no longer makes them (`kit.py`: no builds for the playable bodies, `RACE_BODY`; no cloak or outfit for a build
  nobody wears).
- **Breaking:** the removed ids are gone: a project, a race or a save game that names `hero_slim`, `orc_sturdy`,
  `kit_cloak_medium_slim_m` or another of them no longer finds that figure (choose the race's body again).
- **The example's people look like themselves**: 24 characters of the example and the starter library (the elder, the baker, the
  innkeeper, the priest, the miller, the fisher, the town crier, the smith, the farmers, the harbourmaster, the sea captain, the
  sailors and dock workers, the outlaws' chief, the elves, the dwarf…) have hair styles and colours, beards, skin tones and clothing
  colours of their own that fit their work, and 23 placed people of the village, the harbour, the forest and the wizard's tower too
  (the families, the children, the harbour watch in red, each outlaw different, Aurelian in a robe and wizard's hat). Two nameless
  harbour folk are an elf and a dwarf visitor.
- Clothes mended: the dark hems and belts of the dresses, doublets and robes take the clothing colour (a yellow dress had blue
  patches); a long skirt or robe stays on a sleeper's legs instead of falling over the bed's side (skirts are stiffer: `stiffness`
  0.4); a cloak's folds no longer dip into what is worn under it and its yoke lies over a tabard's shoulder band (the tabard came
  through a half-orc's cloak).

### World and interiors

#### In three dimensions
- **The world is drawn in three dimensions:** the game and the editor's map view draw
  the map as a 3D scene with a depth buffer: 3D props, buildings and blocks as their meshes, the
  characters' figures skinned live, props drawn as pictures upright where they stand, the ground
  with what lies on it as one surface. The editor's pictures of figures (thumbnails, the Library
  tab, the character, model and item workshops, `model_sheet`), the busts of exported credits and
  the bestiary's sketches and the item icons rendered from models are drawn the same way. It is
  the only way the engine draws.
- **Props that cast no shadow** (*Shadow* off in the definition's *Shape*, `PropDef::shadow`: the example's doors in
  their walls, the windows' glow, a torch, the wares on the stalls) cast none from the sun either
  and get no soft patch where they stand; their meshes, blocks and pictures are left out of the
  shadow map.
- **The first frame on a map with buildings is quicker:** the buildings' textures (bled, with their
  mipmap levels) are made side by side while the game loads instead of in the first frame that shows
  them, which only uploads them: the first frame on the village square took 249 to 259 ms and takes
  about 160 (release; on a busier machine 332 to 338 against 210 to 211; loading the buildings takes
  about 35 to 50 ms longer, side by side).
- **Props on the ground drawn from their models:** a prop with a 3D model placed in a map's *Flat*
  layer (*On the ground*), or one that *lies flat on the ground*, is drawn from its model lying on
  the ground under everyone: laid on its thinnest side (an upright door on its back), pressed flat
  and lit as the ground; it casts no shadow. Before, the *Flat* layer showed pictures only and such
  a prop showed nothing. Props drawn as pictures are drawn as before.
- **The sun, shadows and lights:** the sun goes round with the clock and its shadows fall on
  everything (drawn again only when something moved or the sun stepped); by night the moon's faint
  one, with the night's light as today; lamps light the faces turned to them; something faded over
  the hero casts as faintly as it is drawn; a faint patch under what stands grounds it beside the
  sun's shadow, at full strength without the sun's shadows. At noon the sun stands 50° high in the
  south, its shadows beside things as dark as today's.
- **See-through cover by what is drawn:** a prop or tree turns see-through only where its model or
  its picture really is in front of the hero, a companion or a foe: a heap of sacks beside the
  hero, a fence's rails beside him or a picture's clear margin no longer fade. A body falling or lying (a `die` clip, a corpse, someone in
  a bed) is asked as its pose was drawn, not as tall as someone standing: a street lamp beside a
  fallen bat no longer fades.
- **Parts that glow:** a model's glTF emissive colour (`emissiveTexture` times `emissiveFactor`, an
  `emissiveFactor` alone, `KHR_materials_emissive_strength`) is added after the scene's light, in
  the game and the editor's views and pictures: a lamp's glass, flames or a crystal
  keep their colour at night and in shade (no halo, no light of its own; a map's darkness still
  dims them a little). Import keeps the emissive texture; `model_info` says whether a model glows.
  Models without one draw as before.
- **The lit props glow** (the example and the starter library): the lamps' glass, the flames of the
  brazier, the candelabrum, the dungeon and wall torches, the campfire, the bread oven, the forge, the
  hearth and the fireplace, the wall lantern's panes and the candle ledge's candles, the crystals, the
  glowing mushrooms, the moonpetal's petals and the glowing shrine's stones, marked as emissive (factor
  0.6) from what their textures already painted glowing (`scripts/art/props/mark_glow.py`, which
  `painted.py` now runs on its own lamps and fires); the states that are out or off don't glow.
- **Options › Graphics › Shadows and Smoothing** (on with a graphics card; off on software
  renderers, where they cost much).
- **Map settings › The sun stands still** and **Look & feel › Shadows' softness** (new fields).
- **Squashed shapes keep their light:** a figure whose bones are scaled unevenly (the blob
  template's Die squashing an ooze into a puddle) turns its normals as its surface turns (the
  inverse transpose of the skin's matrix, in the figures' shader); it went nearly black.
- **Nothing of a figure sinks under the ground:** a pose whose lowest point is below its feet
  (the flyer template's Die ends there) is lifted onto the ground; the giant bat's corpse was
  hidden under it, where its picture had been drawn over the ground.
- **The picture props become 3D models** (the example and the starter library, each keeping its id,
  hitbox, states, events and translations; nothing placed moved): barrels, pots, the keg, street
  lamps, candelabra, braziers, the signpost and the shop signs, the lever, the ropes, tombstones and
  grave crosses, the blue door and the dungeon torch, made from their old pictures by
  `scripts/art/props/painted.py` (simple shapes painted with the picture as the view saw it, a few
  hundred triangles each); each state that looked different has a model of its own (a lit and an
  out brazier, a broken pot). Their icons are rendered from the models; the old pictures are gone.
  The wooden, arched and dungeon doors and the cave entrance stay pictures: the maps lay them flat
  on the floor where an exit is, and a flat decoration is drawn from a picture.
- **Rocks and crystals are 3D models** (the example and the starter library): the boulder, the small
  and the cave rock, both stalagmites and the purple and the blue crystal, generated from their
  painted pictures (image to 3D) and fitted to them: as large in the world as the pictures were,
  their icons rendered from the models.
- **The farm, village, cave and mine props are 3D models** the same way: the haystack, the sacks,
  the flour sacks, the treasure pile, the big cactus, the cat basket, the scarecrow, the toadstools
  and the glowing mushrooms, the bread oven and the forge (lit and out), the beehive, the campfire
  (out and lit), the mushroom patch (and picked) and the five ore veins (and mined out). The bones
  stay a picture: the maps lay them flat.
- **The herbs and bushes are 3D models** too: the berry bush, the feverleaf, the bitterroot and the
  moonpetal, each picked one a model of its own (the bitterroot's dug hole). Trees and the herb
  bush stay pictures (as models they came out sparser than their pictures).
- **The starter library's snow, desert, swamp and ruin props are 3D models** the same way (library
  only; its structures *Frozen pond*, *Snowy grove*, *Oasis*, *Desert ruin*, *Swamp pool*,
  *Collapsed hall* and the *Shrine room* show them): the snowy rock, the ice block, the snowman, the
  frozen bush, the small and the round cactus, the desert rock, the sandstone and the broken pillar,
  the swamp stump and log, the bog mushrooms, the rubble, the skull pile, the wall lantern, the
  candle ledge and the purple arched door. The tumbleweed and the reeds stay pictures (finer as
  pictures), as do the animal skull, the dune grass, the snow drift and the lily pads (they lie flat).
- **The Library tab turns an item's 3D model** in an asset's detail (as it lies on the ground), as
  it turns figures and props; it stood still as its icon.

#### Water
- **Water drawn by its depth** (a material's new *Drawn as water*, `MaterialDef.water`): deep and dark away
  from the bank, clear over its bed near it (the ground at the nearest bank, or a material named), foam at the
  banks and round what stands in it (piles, bollards, the boat, rocks), what stands in it fading below the
  waterline, two layers of ripples drifting with the wind, or running along a stream's own course and faster
  in its middle (*Flow*), the sky's colour by the hour with a glint of the sun, rings where rain falls, and the
  lamps' and fires' long streaks at night. Water in caves and under a roof has no sky and no glint. Nothing is
  painted for the depth: the game measures the distance from the bank when a map is entered and while its
  ground or scenery changes (the editor's map view too); a deck over water counts as water.
- **Water reflections** (Options › Graphics): what stands at the water (houses, trees, piles, people) mirrored
  in it, broken by the ripples. On with a graphics card, off on a software renderer; drawn
  only when water is on screen. `status` says `water=reflections|plain|-`, autoplay `reflections on|off|auto`
  switches it, `RUSTPG_3D_REFLECTIONS=0` too.
- **Water as fine on the large maps as on the small ones, without a hitch:** the measure of the water (how far
  from the bank, which way it runs) is a texel a ground cell on every map now, the Wilds' 1,024 tiles too (before:
  a texel a tile there, so its banks had no foam and showed dark steps), and is made on a thread beside the
  frames, only where there is water (in blocks; the Wilds' 34 MB, at most 48). A map change makes it during the
  fade-out with the rest; entering the Wilds no longer stops the game for a quarter of a second (the worst frame
  went from 225 to 285 ms to none over 20 ms from the water; release and debug builds, three runs each). On a
  large map the arrival waits only for a coarse field (a few hundredths of a second) and shows the map with it,
  as water of one depth without foam; the detailed one takes its place when it is done (0.6 to 0.8 s on the
  Wilds), its shallows and foam fading in over 0.6 s. A decoration placed,
  moved or removed in the editor mends only the blocks round it, on the thread. Smaller maps look as before.
  `status` says `water_field=PX|coarse:PX|making|-`.
- **Content:** the example's harbour and the gull isle have *Sea water*, the forest's brook *Brook water*
  (lighter and a little bluer, so that it reads as water by day and at dusk), the mine's pool *Cave water*, the village's stream and pond the starter library's
  *Water*; the starter library's swamp water, waterfall pool, canal, oasis and dungeon water are drawn as water
  too (lava is not). Library content.

#### Spruces as models
- **No line down a tree's crown:** a thin card of a 3D model seen edge-on (two of the half-cards round a pine's,
  a spruce's or an oak's axis on every tree) is no longer drawn as a faint line of squeezed texels; any model's
  faces seen nearly edge-on are left out (a closed shape loses nothing: its faces behind fill in).
- **Trees sway in the wind:** a prop's new field *Sways in the wind* (`wind`, world pixels its top moves; 0 = still)
  moves a 3D model gently to and fro, more the higher a point, its foot still, neighbours out of step, the shadow
  along; a stump's own model, and everything on a map lit *Indoors*, stays still. The example's and the starter
  library's model oaks, pines and spruces (3, the young and small ones 2.5), the starter's snowy pines and reeds (2)
  sway; the birches, willows and the herb bush (pictures) don't.
- **Spruce** and **Young Spruce** (the example and the starter library) are 3D models built from their paintings by `scripts/art/props/trees.py` as the painting itself on a crossed star of half-cards with a real trunk, brightened and warmed to the painting's own colours (64 triangles each, stumps 118); felling, regrowing, hitboxes, loot and the forest scatter set are unchanged. The lever, ice block, frozen bush, small cactus and the forge, hearth and candle ledge glows were looked at again in the game by day and night: nothing more to mend.

#### Two weak spots
- **Pines and reeds are 3D models:** every pine (the big pine, the young pine and the small pine with all their
  shapes, the snowy pine and the small snowy pine) and the reeds are models built from their paintings by
  `scripts/art/props/trees.py`: the painting on four upright half-cards round the trunk (from the front the
  painted outline), tiers of branches cut from it that give the crown depth seen from above, a trunk; a felled
  pine's stump is a model too. They are lit by the sun from its side and cast their shadows from their shapes;
  hitboxes, collision, felling, logs and regrowing are unchanged. A model stands on the middle of its hitbox, so
  a placed pine shows half its hitbox's depth further back than its picture did. 104 to 216 triangles a tree;
  the forest's scene went from 154,000 to 177,000 triangles at the same frame time. The birches, willows and the
  other trees and the herb bush stay pictures. Library content (the example's pines the same). Mended since:
  a thin stick of trunk no longer shows through the needles or above a crown's top (the trunk ends low in the
  crown in a point). Known: a faint thin line can still show down the middle of a pine or an oak at game size
  (cards standing edge-on to the view); it needs an engine-side fix (a proposal).
- **Oaks are 3D models too:** the big oak, the young oak and every shape variant (slim, broad, tall, young,
  lopsided of both) and the autumn oak, with their stumps, are built from their paintings by
  `scripts/art/props/trees.py`: the painting on four upright half-cards (from the front the painted outline,
  trunk and first boughs), a trunk and boughs, and the crown's mass as eighteen clumps of leaves (cards cut
  from the painted crown, each as bright as the crown on the whole, set round its middle), 226 triangles a tree,
  the stumps 78 to 118. Hitboxes, collision, felling (three or five axe strokes), logs, apples and regrowing are
  unchanged; the dead oak, the birches and the willows stay pictures. The study's pale leaf patches and its
  light-green stripe on the trunk are mended (patches picked from the crown's middling leaves and brought to its
  brightness, the bark taken from bark colours only). Library content (the example's the same).
- **The crossbows', spear's and lance's models rebuilt for their grips:** `crossbow`, `crossbow-hand`,
  `crossbow-heavy`, `lance` and `spear` (the kit's gear script had new grips since the commit before; the files
  had not been built again) are built from the script, so the hand closes on the grip. Library content (the
  example's crossbow, heavy crossbow and spear the same).
- **A long weapon stands on the ground at rest:** a spear, glaive, halberd, lance or pike held upright out of a
  fight (`rest_spear`, `walk_spear`) no longer hangs with its butt at the knees: the items' *Grip* sits near
  the middle of the shaft (the spear's 26 to 44.5 of 93, the glaive's and halberd's 29 to 46, the lance's 25
  to 53, the pike's 36 to 49), so with the fist at the hip the butt rests on the ground. The kit's clips are
  unchanged. Library content (the example's spear, glaive and halberd the same).
- **The candle ledge lights at dusk and night:** its model had candles without flames (the painted flames lay at
  the texture's edge, shown by no triangle); `scripts/art/props/candle_flames.py` puts a small flame mesh over
  each candle, which glows in its colour, the wax glows faintly warm (`mark_glow.py`'s new `--wax`, kept in its
  table) and the prop lights its surroundings like the candle stand (a flickering light of radius 2.5). Library
  content.
- **The bestiary's ink sketches** draw faces, small creatures larger and patterned hides as forms: the small
  dark marks of a face (eyes, brows, a mouth, nostrils, darker than both sides of them) get their lines, also
  near the outline, where a face of a few pixels used to come out blank; the steps of a striped or mottled
  texture (the troll's, the ogre's, the cow's, a tiger's stripes) no longer draw lines, spots or patches of
  hatching (a colour line or a mark counts only where the colours round it are smooth and such lines don't
  crowd; dark colours shade by whole areas); a creature that five times its size leaves small (a bat, an imp,
  a spider) fills at least about 60 % of the frame, a smaller one still a little less.
- **A new project has day and night:** its first map, `start`, is made outdoors (*Lighting: Outdoor*) instead of
  always bright, so the night falls there as in the example (the home screen's new game, `project new` /
  `project empty`, the agents' `create_project`).
- **`--lang` takes the engine's own languages:** `rustpg-game --lang ja` on a game that doesn't offer Japanese
  (the example offers English and German) started in English; now any language built into the engine is
  taken (the menus, windows and HUD in it, the content as written). An unknown code still falls back.
- **A dragonborn's ancestry colours the scales only:** the ten *Draconic Ancestry* options named a colour for the
  *clothing* feature too (a darker tone of the dragon's), so the pick recoloured the clothes and the creator
  offered no clothes colour for a dragonborn; they name the *skin* only now (the engine's colour matching keeps
  skin and cloth apart: a skin colour alone leaves the clothes as they are). Library content (the example the
  same).
- **Crossbows are held at the middle of the stock:** the light, hand and heavy crossbow were held at the
  stock's very end (a fist round the butt, the prod hanging at the knee); their *Grip* now sits where a hand
  holds them, the light one's 12 to 18, the hand crossbow's 6 to 10 and the heavy one's 12 to 22, so the
  butt shows behind the fist and the prod ahead of it, standing, walking and in a fight. Library content
  (the example's light and heavy crossbow the same). Rods and wands: only the fishing rod and the Rod of
  Lordly Might can be held in play, and both sit right in the hand, so their grips stay.
- **The kit's gear script in step:** `scripts/art/kit/gear.py` builds the crossbows with the grips above (18, 10,
  22) and the spear, glaive, halberd, lance and pike with theirs (44.5, 46, 46, 53, 49), so a rebuild of the kit
  keeps them (no rebuild yet: the models are as they were).
- **More cows on the farm:** three cows graze on the meadow beside the farm's pen (the pen's own cow stays), where
  the road passes the bridge; they wander as the cow's definition says. Example content.
- **Hair colours reach the new heads' hair and beards again:** the Meshy heads' 80 hair pieces, 16 beards and 68
  hats and hoods had no colour features (their Blender-made material names ended in `.001`, so the kit's
  build found no shade to recolour), so the creator's hair colour and a character's default (the elder's white
  hair and beard) never showed; they have the `hair` (and the hats' `clothing`) feature as the older pieces
  do, in the example and the starter library, and `scripts/art/kit/build.py` strips the suffix. Library content.
  A test keeps it so (`every_piece_of_hair_takes_the_hair_colour`: every hair, beard and headwear piece that
  shows the hair's colours has a `hair` feature whose shades are colours of its model).
- **Fast forward in cut-scenes:** holding Space while a cut-scene plays runs the world eight steps a frame (each
  an ordinary frame's step, so walks and the camera stay smooth), shows each dialog line whole and goes on after
  a short moment by itself; a choice still waits for the player, and Space keeps its other meanings outside
  cut-scenes. The lower black bar says *Hold Space: fast forward* (brighter while held; a line in every
  built-in language). The example's intro is over in about four seconds with Space held. `status` prints
  `fast=on|off` beside `cutscene=`. The black bars no longer flicker by a pixel once they are in (they
  overshot and came back each frame).
- **A cut-scene no longer waits for characters that never move:** a walk's wait counted the targets of every
  character on the map, also of one switched off or indoors on its schedule, which never walks and so never
  arrives: such a stale target held the scene for ever. Only characters that really walk count now (the same
  rule the frame's movement uses). Play test `cutscene_wait`.
- **The frame's time by system is honest about the grade:** with `RUSTPG_PERF=1` the world's drawing is sent to
  the graphics card under a span of its own, `draw_submit`, before the colour grade, whose copy of the screen
  sent it before and was charged for it (on a software renderer most of a frame: the house on lavapipe showed
  `draw_grade` at 11.5 ms, now `draw_grade` 0.7 ms and `draw_submit` 11 to 15 ms). Without the report nothing
  changes in a frame.
- **The cow without its dark and blue specks:** 40 vertices of the cow's model (legs, belly, face) had a normal
  of length zero, which the card lights as nothing: black or blue specks and a black triangle under the eye in
  the game and the bestiary's sketch. They have the normal of the faces round them now. The texture's space
  between its UV islands was opaque black, which the model's mipmaps blended into the islands' edges as dark
  seams at a distance; it holds the islands' own colours now (dilated, the islands themselves unchanged). The
  ogre's texture had the same black between its islands and is mended the same way; the troll's was already
  filled. The cow's light patches are painted in its texture and stay. Library content (the example the same).

#### Interiors
- **Four walls, low where they would hide the room** (the user's choice: walls always low, windows vanish, a 6 px
  stub): a building's inside is a map lit **Indoors** (a new *Lighting* mode). Its walls make rooms (found when the
  map is entered, again when its walls change); the near walls of a room (south, east, and inner walls with a room
  behind them) are always drawn as a low course, what hangs on them isn't drawn, the far walls stand whole. The
  editor's map view draws them the same; *Layers › Walls whole* stands them up to build them (`mapopt walls on`,
  `walls=` in the map view's status).
- **Inner walls stand whole while the hero is in another room:** an inner wall (a room on both sides) is low only
  while the hero is in the room behind it, or where it would cover the floor of the hero's room or something the
  pointer can use; the rooms beside the hero's read as rooms, with their windows and torches. It changes at once as
  the hero steps through a door. A click on the face of a wall standing whole lands on the floor at its foot, not
  in the room hidden behind it.
- **Light inside:** no sun; a dim fill of 16 % where nothing lights (the corners dark); daylight through the
  windows by the hour (a prop's new *Lets in light*, `PropDef.window`): the room's fill, a band of sky light and a
  patch of sunlight shaped like the window that moves with the hour, warm at dusk, dimmed by rain, nothing but a
  hint of moon at night; lamps and fires as anywhere. With *Shadows* on the nearest one or
  two lamps or sunlit windows cast shadows (in halves of the sun's shadow map, which is free inside: two extra
  shadow views at most, each a quarter of the sun's map). No rain falls inside; it is heard, softer.
- **Doors as 3D models** that turn to fit a wall running either way (*Door*, *Front Door*: a frame filling the
  wall's thickness and height, a leaf that swings open; `scripts/art/props/doors.py`), opened, closed and locked
  as before; characters on their way open them. A locked door's padlock sits on its leaf at about the handle's
  height, shut or open, whichever way the door is turned (it hung in the air beside the door).
- **A house is left by its door:** a portal *left by its door* (`by_door`) doesn't move who walks onto it; using
  the door standing in it (E in front, a right-click) does. The way-out door stands whole in its low wall.
  Characters on their schedules still go out and in there.
- **Content:** every interior of the example (tavern, its upper floor, smithy, shop, bakery, apothecary, chapel,
  mill, farmhouse, house, stone house, Mira's home, Finn's and the crier's cottages) closed with four walls,
  windows as the house shows outside, a lamp where a room had too little light, its floor running to its walls,
  a front door to leave by, lit *Indoors*; the chapel one building with a door between its two rooms. The starter
  library's room structures (`room_*`) the same; the windows let in light.
- **Rooms, doors and levels in the example:** its houses divided into rooms by thin walls with doors between them
  (bedrooms, a kitchen and a store behind the shop of the bakery, the apothecary, the smithy and the tavern, back
  rooms in Finn's cottage and Tilda's shop), each lit by its own windows or candles, the people's days walked
  through them (stops and a few candles and chairs moved so every stop can be reached); floors after their owners
  (carpet in the elder's bedroom, stone in the old stone house, planks in Finn's cottage, flagstones in the
  farmhouse). New maps: the Copper Kettle's **cellar** (a stair behind the bar; kegs, barrels, a store room locked
  with Greta's keys) and the farmhouse's, lamp-lit, without windows; a third floor of the wizard's tower
  (*Aurelian's Study*); the *Grey Heron*'s cabin below deck, down a hatch on its deck at Brindle Cove. The towers'
  floors are lit *Indoors* now (by their candles).
- **The Build tool builds rooms and levels:** *Walls* can put a door into the middle of the wall just dragged
  (*Door in the middle*); *Room* with all four sides a door into its south wall and windows on its outer walls;
  the new **Level** mode makes the level above or below as a map of its own (as big as the rooms, the same wall and
  floor) joined by a stair and a pair of portals. Commands `map.walls … door DOOR`, `map.room … all door DOOR window
  WINDOW`, `map.level X Y up|down [NAME]`; script words `mapbuild walls door=…`, `mapbuild room … door=… window=…`,
  `mapbuild level up|down [NAME]`.
- **The interiors check** (Problems, on maps lit *Indoors*): a room with no way out, a door that leads nowhere, a map
  with nothing that gives light, a window on an inner wall (*Take it away*), a stair or portal to another indoor map
  with no way back (*Add the way back*).
- **Editor:** a map lit *Indoors* has no *Darkness* field in its settings (it isn't used there; its value stays
  in the file for when the map is lit another way again).
- `status`: `room=` (the hero's room) and `indoor=` (windows, daylight patches, the sun's, the shadow casters);
  `light=Indoors`.
- **Round rooms take daylight:** a round room's ring of wall closes a room (its doorways counted closed), and its
  windows let in the day like a window prop (the wizard's tower's floors were lit by their candles alone: they had
  no room, so their windows lit nothing). The interiors check counts a round room's doorway as a way out.
- **Through doors on a click:** a click's route goes through closed doors that aren't locked, opening each as the
  hero reaches it (it stopped in front of the wall: in the crier's cottage a right-click on Oswin in his bed walked
  to the tile beyond the bedroom's wall and gave up). A route to someone or something ends on its side of a wall.
- **Clicks beside tall things land on the floor:** a prop is found under the pointer where its picture stands over
  its footprint, not anywhere in the rectangle round its picture (the floor beside the *Grey Heron* cabin's stair
  marked the stair).
- **The chapel's sacristy:** its east wing divided, the sacristy behind a new door beside the altar (the vestments
  chest, a shelf, candles), Brother Ansel's room south of it with his bed, table and chair (his night stop moved
  with the bed).
- **Floor plans in the starter library:** thirteen furnished insides as structures (*Floor plans*: cottage, town
  house, farmhouse, shop, apothecary, smithy, bakery, tavern, inn floor, chapel, tower room, warehouse,
  manor), taken from the example's interiors (people, names, locks and chests' contents left out); the warehouse
  and the manor built new. Library content.
- **Water:** `water=` and the reflections' pass only when water is in the picture (it was when water was near
  but off screen).
- **Doorways and curtains:** a door prop whose first state is `open` is a doorway (an opening that bounds a room, E
  passes it by); a door prop that blocks nothing when shut and has an `open` state is a curtain, pushed open by
  whoever walks into it (the player too) and falling shut once they are through. The starter library's *Doorway*
  and *Curtain* (models by `scripts/art/props/doors.py`). Engine and library content.
- **The dock tavern divided:** the Drowned Anchor's store room behind a curtain at the bar's end, Hask's own room
  behind a door with his bed and chest; Hask fetches from the store at 14:00, sleeps there from 23:30 and stands at
  the bar's west end by day so the way to the curtain stays free.
- **Cellars closed by walls:** the tavern's and the farmhouse's cellars ended at the map's edge; a stone wall closes
  their south side.
- **The floor before a wall on the map's edge is walkable:** a thin wall along the map's foot or along solid ground
  no longer takes the floor tile before it from route planning (the last row of a house whose south wall runs along
  the map's edge was out of reach of a click).
- **Someone in bed is reached from beside the bed:** a right-click on a sleeper or someone seated talks to them from
  any tile beside the furniture (in the crier's cottage, from beside the bed's head, *Can't get there* before: the
  route looked for a tile beside the sleeper's feet only).
- **A round room's far wall evenly lit by day:** the fill of daylight reaches three tiles beyond a room's floor, so
  the top of a round room's far wall (the wizard's tower in an empty project) is no longer half dark.
- **More floor plans:** a second plan of each kind (`plan_*_b`: a cottage with a bed behind a curtain, a tavern
  with its kitchen through a doorway, an inn floor with a corridor and four guest rooms, the tower's upper floor…)
  and two windowless cellars (`plan_cellar`, `plan_cellar_b`). Library content.
- **Breaking:** interiors look different: a map lit *Indoors* draws its near walls low and is lit by its windows
  and lamps; the example's and the library's interiors are *Indoors* now. Maps left *Always bright*, *Outdoor* or
  *Dark* look as before, and no file stops loading. The *Door* and *Front Door* are models now (a project's own
  copies keep their pictures).
- **Light in the taverns' middle:** *Candles on a table* and *Three candles on a table* (new in the starter
  library): the figure kit's candles at a table's height, their flames glowing, each with a candle's flickering
  light (4.5 tiles). The example's tavern has them on its four tables and the harbour tavern on its three; the
  walk between the tables was the darkest part of both rooms (at 20:00 its mean brightness in a screenshot went
  from about 15 to 39 of 255 in the tavern, 22 to 67 in the harbour tavern). The smithy's middle (13 to 30) has a
  candle stand between the grindstone and the tool rack and two more wall torches on its north wall, by the anvil
  and beside the window. The tavern's upper floor, the chapel and the houses were looked at and left as they were.
  Built by `scripts/art/props/table_candles.py`. Library content.
- **Into a room behind a thin inner wall by a click:** a thin wall cuts only the edge it stands on, not its tile:
  the floor beside an inner wall is walked on, and a right-click into the shop's east nook, the mill's bedroom or a
  floor plan's side room walks there through its door (*Can't get there* before), never across the wall. Characters'
  days, companions and routes walk the same way; fights still count a thin wall's tile closed. Engine.
- **Doors found where they are drawn:** the pointer finds a door on its model, not on the rectangle round it: with a
  door open, the floor seen through its doorway and the bed or the person beside it are what a click takes (it
  worked the door before). Other props are found on the outline of their box; a front door faded over the hero is
  not in the way. Engine.
- **A right-click on open floor walks there, nothing more:** it used whatever the hero faced on arriving (beside a
  pew in the chapel the hero sat down; on the tile before a front door, or on the floor beside it, the hero left the
  house). Only what stands on the tile clicked is used now. A walk whose way is shut on the way says
  *Can't get there* instead of stopping silently. Engine.

#### A port town
- **Brindle Cove** (the example's harbour, the map *harbour*, rebuilt in place and renamed from Saltmere): a walled
  port town of 112 x 76 tiles after the study's plan A. City walls with towers and a wall walk (stairs lead up to it
  from inside the town; the watch walks it), the **West Gate** where the coast road comes in and the barred
  **Hill Gate** in the north wall; the **Long Quay** along the south with the ship *Grey Heron* moored beside it
  (a gangplank up to its deck), two piers, a mole with a lighthouse; a canal with five bridges from the harbour basin
  into the town, a market with a fountain and stalls, a temple, an inn, a guild hall, a villa quarter,
  warehouses, a chandlery, a shipwright, the harbour office, fishers' shacks. Things that were on the old map keep
  their uids (moved), the brook route still lands at the quay and the coast road at the West Gate.
- **The Drowned Anchor**, a rough dock tavern by the quay, its taproom a map of its own (`dock_tavern`, lit
  *Indoors*, four stone walls, a counter, a hearth, kegs and tables) with Hask behind the counter (ale for 3 cp,
  the harbour's rumours).
- **People with days of their own:** Captain Isolde Varr on her deck, dock workers carrying cargo by day and
  drinking at the Drowned Anchor in the evening, a sailor scrubbing the deck, a fisher on the pier, the harbour master
  with his ledger, a market trader, the watch on the wall walks, guards at both gates, townsfolk, a child, a cat.
- **The passage sold by the captain** (`scripts/harbour.rhai`): she names the fare (`passage_fare`), refuses whoever
  can't pay it, sets the sail and casts off (`travel_by`); the voyage fades out at the quay and in at Gull Isle.
- **New library pieces** (made in Blender by `scripts/art/props/ship_kit.py` and `town_wall_kit.py`): *Ship's hull*,
  *Ship's mast* (states *furled* / *set*), *Gangplank*, *Town wall* (both faces), *Wall tower*, *Gatehouse*, *Wall
  stair*; the town's buildings as building props (six town houses, warehouse, harbour office, chandlery, dock tavern,
  shipwright, temple, inn, guild hall, villa, fisher's shack, lighthouse); the characters *Sea captain*, *Dock
  worker* (two), *Sailor*, *Tavern keeper*. Library content.
- **Passage sold by a person** (engine): the script functions `travel_by(world, place, vehicle)` (a journey on a
  named vehicle: its fare is paid, refused when the party can't pay), `passage_fare(world, place)` and
  `passage_hours(world, place)` (-1 where no passage goes), the action *Open world map*'s new *By* (a vehicle);
  a journey by ship or boat fades out on casting off and in on arriving (`status`: ` fade=cast_off|arrive`). Script
  API 0.41.

#### The forest's ways out
- **The wilds to the north-east, the mine in a mountain's foot** (the example's Whisperwood, *Example content*): a
  track leaves the forest path just east of the bridge and runs north to a fork with a sign (*Old mine, north.
  The Wilds, east.*); its east branch ends in the forest's own north-east corner, where the way to the Wilds is, its
  north branch at the foot of a mountain on the north edge with the old mine's mouth set in it, timber, a
  rail stub, an ore cart and a lantern on a board beside the mouth. The old rock slab with the two cave mouths is gone and grown over. In the
  Wilds the party arrives on the western edge (the way back is a gap in the border wall) where the arrival camp
  (signpost, sign, chest) now stands; the old camp in the middle keeps a signpost of its own (*The Wilds, the old
  camp*, fast travel) and the spawn `camp`, the three rats of the *practice* fight wait away from the arrival.
  The two fast-travel signposts' places in `main.rhai` follow. Saves: moved things keep their uids.
- **The goblin camp moved south** (the example's Whisperwood): its archers no longer shoot at whoever walks the
  forest path east of the bridge or the new track; the camp (the encounter zone `goblin_camp` and the goblin
  poisoner) now lies eight tiles further south, in the wood between the brook and the wolves' hollow, found by
  leaving the path southward. Same uids.
- **New library pieces** (made in Blender by `scripts/art/props/mountain_foot.py`): *Mine mouth in rock*,
  *Mountain foot (low / middle / high)*, *Rail stub*, *Ore cart*, the scatter set *Mountain foot bits*, and the
  structure *Mine entrance in a mountain's foot* (the mouth, the foot, rails, cart and the *Wall lantern*; the
  portal is yours to add). The rock is smooth and natural: jointed blocks with ledges, clefts and small
  overhangs rising from a scree apron, painted with the *Boulder*'s own stone, moss on its ledges, its base
  sinking into the forest floor; the mouth is a dark tunnel cut into it behind a crooked timber frame, the rails
  running out of the dark; the cart is planked and banded with iron. The library's *Brook water* is the lighter, bluer one. Library content.

### The editor

#### Describing art well
- **The manual tells how to describe art** (*Art and sound*, *Describing art well*, library content and records only): what
  the page wraps around a description already (A-pose and empty hands for a person, one single object, a white background),
  what to name, one subject a request, reference pictures, what Meshy refuses and limits (nudity, people only for rigs,
  twenty clips, the task limit), the credits of each step, and what the figures, hair, armour, hoods and props needed mending
  by hand or by script. Written from the repository's own notes.
- **The Generate art page's examples follow the kind** (the maintainer, 2026-12-17): the id and the description show an
  example of their own for each kind (a silver moon charm for an icon, an old village elder for a portrait, a harbour at
  dusk for a painted image, an orc shaman with nothing in his hands for a 3D character, a grey wolf for a creature, a
  slender iron spear for an item's model, a stone well for a prop's), changing when the kind is switched; they are
  placeholders of the empty fields, so what was typed stays. The manual's *Again* no longer speaks of a missing staff for
  a 3D character (its request asks for empty hands).

#### Editor
- **Experience and levels are on in a new project** (the maintainer, 2026-12-17): a project made on the home screen,
  with the script's `project new` / `project empty` or the agents' `create_project` starts with *Experience and levels*
  ticked on the *Hero & party* page. Projects made before keep what their `project.ron` says (a file without the
  setting: off).
- **A subclass's features where the subclass is** (the maintainer, 2026-12-16: "A subclass editor would be great to
  make that a bit more intuitive"): in a class's tab each subclass opens to its levels as a table, a row per level that
  gives features: the features by name, *Edit* opening a feature's form right there, *Take out* (the feature stays in the
  class's list), *Pick features…* (ticked from the class's features), *New feature…* (the name typed: the feature is made
  in the class's *Features* list with the subclass's id before its name, its level set, given at that level and opened
  for its text, in one step), *Remove level* and *+ Add a level…* from the subclass level up to 20. The class's levels
  table has *New feature…* too. The *Features* list says for each entry whose it is (the class at level N, a subclass at
  level N, an option of a choice, needed by a feature, used by nothing), *Show* filters it by that, and *Delete* deletes
  a feature nothing uses. No format change. The manual's *Classes* part explains how a class is put together and walks
  through making a class and a subclass from nothing.
- **Props placed freely and turned by any angle** (the maintainer, 2026-12-16: "nobody would set up shelves like
  that"): a prop with a 3D model that belongs to no grid (furniture, chests, barrels: `PropDef::turns_freely`) is put
  down and dragged to the pixel and turns by any angle: **R** 15 degrees, **Alt+R** one, **Shift+R** back. While placing
  or dragging, **Shift** places anything free, **Ctrl** on whole tiles, **Ctrl+Shift** on half tiles (a Ctrl or Shift
  click on a selected thing still takes it out of the selection; a drag from it moves the selection snapped). The
  Inspector has **Feet x**, **Feet y** (world pixels) and **Angle** (degrees), each change one step of the history.
  What keeps the grid keeps its quarter turns: buildings and blocks, doors and windows, wall pieces and what hangs on
  walls (anything with *Snap to*), seats, beds and workstations (use and work spots), counters, decks, ladders, plots.
  Characters and items stand on tiles as before. Commands `map.put X Y [THING]` and `map.angle DEGREES [THING]`,
  `map.turn [DEGREES] [THING]`; `map.place`, `map.scenery`, `map.move` take fractions of a tile or `NNpx`. The agent
  tools: `place_entity` `feet` (fractional tiles) and `angle`, `place_objects` `angle`, `update_entity` `x` / `y` /
  `angle`. Structures, copying and pasting keep the angles. The script: `mapclick` / `mapdrag … ctrlshift`, `mapact
  turnback`, the `[mapview]` line's `placed=[X,Y@DEG(q)]` and `turn=`. In the game a turned prop is drawn, lit, shadowed,
  framed, clicked and walked against as it stands (a true turned box for moving; for finding a way the tiles whose
  inside it overlaps, as for an upright one).
- **Torches and signs hang on houses:** a prop that hangs on walls (the *Wall Torch*, the shop signs, the windows put on
  walls) goes onto a house's south or east wall (the two the view shows) with one click of the **Place** tool on the
  tile in front of the wall or on the house's row just inside it: its back on the wall, turned to come out of it (an
  east wall turns it to face east), at the clicked tile along the wall and always within the wall's length. Before,
  only wall pieces took them, and a sign on an east wall stayed a gap away from it. A wall piece under the click goes
  first, at a house's corner **R** picks the wall; round towers, a roof alone and a wall hidden by a house joined on
  take nothing, nor do a house's west and north walls. Placed things that hang on walls (a torch that can be put
  out) are put on the wall too, facing it, as are the agents' `place_objects` and `place_entity` and the command
  `map.place` (`Workspace::house_mount`, `Workspace::entity_place`). Editor only, no file format change.
- **Thin walls in the editor as in the game:** with *Blocked tiles* on, a thin wall or fence along a tile's side is a
  thick orange line on that side, and its tile counts as walked; the agents' `get_map` no longer marks such a tile `#`
  and lists the cut edges after the collision grid (`cut edges …: row 5: S 2-6; E 4`); the schedule check walks round
  thin walls as the game does (the route search's own steps, `path::reachable`), so a stop beside an inner wall is
  no longer "on a blocked tile" and one behind a wall without a door is still found. Free tiles the editor picks
  (*Try it*'s spot, a new spawn, the stair's arrival) may now lie beside a thin wall. Engine and editor.
- **A map's light shows only the fields its mode uses:** *Night colour* is hidden for *Indoors* and *Dark* maps
  (the one is lit by its windows and lamps, the other is always black), *Darkness* and *Night colour* for
  *Always bright* ones.
- **Pictures of big props show all of them:** the camera that takes a model's picture stands back as far as the
  model reaches and sees as deep, and a model that never moves is framed whole. The ship's hull and mast, the
  gatehouse, the town walls and their stairs, the stairs up and the bridge spans were cut by the camera's far
  plane or the picture's frame; of the example's 240 prop pictures made again 218 are the same to the byte;
  besides the big ones, a few small ones gain a transparent row at the bottom and the doors differ by 6 pixels.
- **A model is mended when it is imported:** normals of zero length are made again from the faces around
  them, and a texture's padding (the parts no triangle uses, transparent or a colour of its own that a
  smaller picture blends in at the islands' edges) is filled with its islands' colours. *Check the model*
  says what an import would mend (`model_check` too).
- **Problems warns about a deck nobody can step on:** a prop walked on standing on tiles that are
  water, rock or something solid (paint them *Walkable* with the Collision tool).
- **Props' pictures keep their sides:** the picture rendered from a prop's 3D model (its icon, the
  size the game measures) holds the whole model however wide and flat: a heap of treasure, a cold
  campfire, a picked mushroom patch or a lit oven were cut off at the sides, in cells made for
  figures (1.1 times as wide as tall). Render them again with *Render its pictures*
  (`assets.render_prop`). Figures' contact sheets are as before. The example's and the starter
  library's prop pictures are rendered again so: 18 came out wider or taller (the treasure, the
  campfire, the mushroom patch, the boat, the broken cart, the soil plot, the trough, the tent…),
  most others a few pixels smaller (their frames fit what the model draws).
- **The Log tab:** *View › Log* opens beside Problems and History what every command of the session
  did or said, newest first, refusals in red, with a filter and *Copy*; paths say the home folder as
  `~` (the terminal's lines keep full paths, for bug reports). The script's `log`.
- **Pictures in the map Inspector's pickers:** a placed thing's pickers (a lock's key, a character's
  own model…) show the asset library's assets with their pictures in *From library…*, as a
  definition's form does, figures included (they listed names only).
- **The Play tab's `status` tells the game's own screen:** its `interface=` and `view=` (and the
  Console's `status` and other lines) are read with the game's screen, no longer the window's (it
  said `interface=auto:0.50:32x32`).
- **Script times in the Console:** `times [N]` in the developer console (F4, and the Play tab's
  *Console*) lists the script calls timed since the count began and the `N` functions that took the
  most time (calls, total, longest call); `times clear` counts again.
- **A quest step done with an item in the quest designer:** under the steps, *Step N is done when
  the player has* a number of an item and *Set* (the script's `quest has N ITEM [COUNT]`), one step
  of the history; before, only the form's conditions did it.
- **Scripts move a panel's divider by its name:** the editor script's `panel NAME SHARE` gives the
  group holding a tab (`project`, `problems`, `overview`…) a share of its split, whatever the window's
  size or the layout before; the manual's shot scripts use it instead of dragging a divider by its
  pixels (`head.txt`, `nodes.txt`), and the map screen's picture shows its legend.
- **Narrow forms fit their panel:** a name's field leaves room for its *Pick from N* button, so the
  map Inspector with a placed container's fields (its *Open state*) and a world map's route no
  longer scroll sideways.
- **Library assets bring their translations:** an asset taken from the library (the Library tab,
  dragged onto a map, a pack, the agents' `library_add`, a project's update) adds its texts'
  translations into the language files the project has, never over a translation the project has;
  *Send to library* (`library_send`) and *Share…* carry them from every language file of the
  project, and packs hold them in their manifest (an optional part: the pack format is the same, an
  older editor skips it). The starter library's update compares them too and keeps a translation
  you changed as your edit. A translated game made from library assets no longer lists their texts
  as untranslated. A language added later (*Add* on the Languages page, *Update from the game*, the
  agents' `translation_template`) fills the empty translations of the assets the project took from
  the library with the library's.
- **Classes are translated:** a class's name, description, subclass title, subclasses and features
  are among the texts a language file collects (*Update from the game* adds them).
- **The Build tool builds round:** the *Room* mode has a **Round** switch (a round room: the floor
  painted in the ellipse inside the dragged rectangle, a ring of the wall's look on it, a doorway to
  the south, no roof), the *House* mode a **Round** switch and a *Roof* of *Cone* (the default),
  *Dome* or *Flat* (a tower: a door to the south, windows about every 80 px of the wall, no
  chimneys, never a wing); the *Doors* mode puts a door or window into a round house or room by the
  angle clicked (a room's door is a doorway, its windows go inside). Commands `map.house X Y W H
  LOOK|- [STOREYS] round [cone|dome|flat]` and `map.room X Y W H WALL|- FLOOR|- round`, editor
  script `mapbuild room WALL FLOOR round`, `mapbuild house LOOK N round [cone|dome|flat]` and
  `prop add door|window [ANGLE]`. A prop's workshop drags the openings round the ring, has an apex
  handle for a cone or dome roof and draws a round building's outline as its ellipse.
- **A round room's doorway lets the hero through:** the Build tool's (and `map.room … round`'s) round
  room floors the tiles at its doorway and the one in front of it, which the ellipse left bare (on a
  map whose ground is *Darkness*, solid, nothing could leave through it), and its default doorway
  is 48 px wide, 64 on an even width of the room (it was 40 and 56: a hero standing in the middle of
  a tile caught on its posts).
- **Agents read every decoration of a big map:** `get_map` lists the decorations 200 a call
  (`decor_from` pages on, the reply says where the next page starts; it listed none in a region with
  more than 60), `decor_kind` lists only those of a kind, and without grids (`collision: false,
  ground: false`) it reads a region or a whole map of any size.
- **Agents rename and delete files:** `rename_file` renames or moves a file of the asset folders,
  the definitions and settings that name it following, and `delete_file` deletes one (a copy kept in
  `editor/backup/`); both refuse while a script names the file (and `delete_file` while anything
  does) unless forced, and each is one step of *Undo*.
- **`kit_build` waits for the whole build:** the figure kit's build runs beside the editor (the window
  and other calls go on) with a limit of its own, an hour (`RUSTPG_KIT_TIMEOUT` seconds), and its
  files are taken into the project when it ends; the editor's agents page shows the call going on.
  It ran on the editor's main thread, so a build of more than a few figures froze the editor and the
  agent got *did not answer within 120 s*.

### The engine and formats

#### Props placed freely
- **Angles beyond the quarter turns:** `EntityInstance.angle` and `Decor.angle` (degrees, −44 to 45, beyond the facing or
  the turn bits, which stay the nearest quarter: older data means what it meant). A decoration's angle is written into the
  map's RON part (`Meta.decor_angles`), since the binary record is frozen: no format version changed, older maps load as
  they were, and only a map with a turned decoration carries the new list. `grid::Turned` (the turned box: separating
  axes, bounds, the tiles it takes), `render::turned_yaw`, `Occupancy::add_turned`; `PropDef::turns_freely` /
  `keeps_grid` decide who honours an angle.

#### Icons are files
- **Every icon is a picture file of its own** (PNG, at most 64 x 64): an item's *Icon*, a ranged weapon's *Projectile*,
  a spell's and an achievement's *Icon*, a character's *Portrait* and its moods', a vehicle's *Picture*, the player's
  portrait and a placed character's own portrait name a file (`icons/items/<id>.png`, `icons/spells/`,
  `icons/achievements/`, `icons/portraits/`, `icons/vehicles/`, `icons/shots/`), no frame of a sprite sheet. The game
  reads them all when it starts, decoded side by side, and packs them onto a few large pictures (`RUSTPG_PERF`'s
  `load step=icons`: `icons=` how many, `icon_pages=`, `icon_atlas=`, `icons_ms=`; the example: 340 icons on one page of 2044 x 234 in 9 to 28 ms, debug build); texture detail
  leaves them whole. One that is missing or names nothing shows as a plain grey square, and the editor's Problems list
  names it. Library assets, packs and exported games carry their icon files; the cleanup counts named ones used and
  others in `icons/` stray; a definition renamed takes its icon at the usual place with it.
- **The editor:** the top of an item's, a spell's, an achievement's, a character's or a vehicle's tab shows its icon
  with **Draw…** (the pixel editor on the file; a blank 32 x 32 picture made first when there is none), **Browse…** (a
  PNG copied to its usual place) and **From library…** (the library's picture copied in), each one step of the history;
  the field has its own *Browse…*. The pixel editor opens a picture file whole. *Render its icon* writes
  `icons/items/<id>.png` (the command `assets.render_icons ITEM…`, no sheet any more); *Generate art*'s icons and
  portraits are added as files. Script word `icon` (`draw`, `file PATH`, `library ID`, `pixels …`). Agents:
  `write_asset` writes icons under `icons/`, `view_image` shows a definition's icon (`kind: item|spell|achievement|
  character|vehicle`), `art_apply` adds icons and portraits as files; `mcp_build` gives its key the library key's icon.
- The starter library's *Guard Uniform* and *Town Guard Outfit* had the same picture: each has its own now, rendered from
  its 3D model (the test `different_things_have_different_icons` compares the icons' pixels).
- **The content was converted once:** every icon in use (a sheet and frame) was cut into its own file in the example
  (338 files: 227 items' icons, 7 shots' pictures, 85 spells, 10 achievements, 8 portraits and a mood, 3 vehicles, and
  the two placed characters' own portraits in the shop and the village) and the starter library (882 files: 717 items',
  159 spells', 13 characters', 3 vehicles'), the definitions rewritten, and the sheets that held only icons removed (21
  in the example: `items`, `items2`, `food`, `furniture_icons`, `icons_3d`, `icons_armour`, `icons_books`,
  `icons_food`, `icons_gear`, `icons_jewellery`, `icons_magic`, `icons_potions`, `icons_weapons`, `materials`,
  `outfit_icons`, `portraits`, `spell_icons`, `srd_components`, `srd_gear`, `wool_icons`, `world_vehicles`; 25 in the
  starter library, also `icons_world`, `library_outfit_icons`, `srd_poisons` and the unused `srd_magic`). The SRD
  importer keeps its generic icons by kind in its own pictures (`crates/editor-core/srd/gear.png`, `magic.png`).
- **Breaking:** icons, portraits, vehicles' pictures and weapons' shots are file names, no longer `(sheet, frame)`: a
  project, a library or a pack made before this one doesn't load its items, spells, achievements, characters and
  vehicles (each such entry is left out with a warning), a `project.ron` naming the player's portrait doesn't open
  until that line is removed, and a map whose placed character has its own portrait leaves that character out. There is no conversion (the example and the starter library were converted once, by hand).

#### A prop with a model has no picture of its own
- **A prop drawn as a 3D model names no sprite** (the definition's and its states' *Picture on the map* stay empty):
  the game draws the model and needs no picture of it. What the editor shows of such a prop (its cards, the pickers,
  the map's palette, the Library tab, packs) is an optional **Picture** file on the definition, like an item's icon
  (`picture: "icons/props/<id>.png"`, at most 256 x 256, one per prop: its default state); without one the editor
  shows its own picture of the model. The game never loads these pictures, and exported games leave them out.
- **The editor:** the top of a prop's tab shows its picture with **Draw…**, **Browse…**, **From library…** and, for a
  prop drawn as a model, **Render from model** (the command `assets.render_prop [ID]`: the picture rendered from the
  model into `icons/props/<id>.png`; without an id every such prop of the project, one step of the history). Script word
  `icon render`. *Render its pictures* in the prop's workshop is gone (the model is the picture), and *Show it as a 3D
  model* renders none. `write_asset` takes a prop's picture under `icons/props/`.
- **A model that doesn't load:** the game draws a plain grey box of the prop's hitbox in its place and says
  `[render] prop ID: its model didn't load (…): a plain box stands in` once; the editor's Problems list names the prop
  (an error) once the model was asked for (shown, or *Check › Check every 3D model*).
- **The same sizes:** a light's lift over such a prop was 0.65 of its picture's height: the 15 lit props of the example
  (16 of the starter library) and the wilds' placed campfire light now name that lift as their light's *Offset*, the
  same number; a model prop without an offset lifts its light by 0.65 of its model's box. The lights, the housing's
  footprints of furniture, the tiles covered and the pictures of the village, the forest, the harbour and the house
  (day and night) came out the same (the largest difference of a channel 1 of 255). Two values differ: the bar of hits
  over a prop gathered from sits on the top of its model's mesh, taken over the model's middle (the young oak's 34 world
  pixels over its feet, its old painting's 61: the paintings were older than the models; the mesh's highest point on the
  screen was at first taken anywhere, and the clear back corners of a crown's cards floated the bar over the crown), and the flat mine rails' footprint in a
  house is their hitbox (32 x 62) instead of their picture (54.5 x 30.5).
- **The content was converted once:** 314 states' sprites of the example and 338 of the starter library cleared; the
  sheets nothing names any more removed with their files: 239 in the example (205 `*_picture`, 32 `*_painted`, `doors`,
  `front_door`; 32.5 MB) and 262 in the starter library (225 `*_picture`, 35 `*_painted`, `doors`, `front_door`;
  33.8 MB); every prop drawn as a model got its picture rendered by the editor (241 in the example, 5.6 MB; 264 in the
  starter library, 5.9 MB). The game reads 179 sheets of the example instead of 418 (`[perf] load step=sheets` 240 ms to
  145 ms, debug build; their memory 11 MB to 5 MB), and only the 24 of the buildings' pictures wait until first drawn
  (`texture_detail=…:later=24`, was 263); the card's memory is the same (those sheets never had a texture on it).
- **Breaking:** the starter library and the example have no `*_picture` and `*_painted` sheets of the props drawn as
  models any more (nor `doors`, `front_door`): a project that names one of them elsewhere (a script's *Show image*, a
  sprite of its own) doesn't find it in the library, and a starter update removes nothing from a project. A project's
  own props that still name a sprite beside a model draw the model as before. An editor before this one shows no
  picture of the starter library's props drawn as models.
- **Sprites are textures:** a picture file the game draws is a **texture** everywhere: the project folder `textures/`
  (was `sprites/`), the list `defs/textures.ron` (was `sheets.ron`), the kind *Texture* in the editor (the Project
  browser's *Art & sound › Textures*, *New… › Texture*, the tab `def:texture:ID`, `tab kind:texture`, the script word
  `texture cut|frame` and the status line `[texture]`, was `sheet`), the agent server (`list_defs textures`,
  `view_image {kind: "texture"}`, `edit_frames {texture}`, the tool `texture_colors {texture}`, was `sheet_colors`), the
  script API's argument names (`show_image(texture)`, `fly(texture, …)`, …: the functions keep their names) and a
  plugin parameter's kind `Texture` (was `Sprite`). A texture cut into frames that are played or picked (effects,
  emotions, a skin's parts, a crop's stages) is called a **sprite sheet**, as before; the action *Fly sprite to point*
  is *Fly effect to point*.
- **Breaking:** projects, libraries, packs and save games name the new words and nothing reads the old ones: the folder
  `textures/` and `defs/textures.ron`; the fields `texture` of props, prop states and crop stages (was `sprite`)
  and, inside every picture of a texture (those, furniture covers, buildings' walls, roofs and openings), `texture` (was
  `sheet`); `texture` (was `sheet`) of parallax layers, picture layers
  (saved games' `pictures`), the title's picture and logo, skins' nine-slices, animations' cels, effects' and spells'
  frames (`FxSprite`), the *Show image* / *Show picture* actions and HUD and window images; a library's `editor/meta.ron`
  keys `texture:ID` (was `sheet:ID`); a texture's kind `Texture` (was `Sprite`, which is the default and isn't written).
  A 0.41 project has to be renamed by hand (the folder, the file, and `sprite:` / `sheet:` to `texture:` in its `.ron`
  files); its maps keep loading, but a parallax layer or a *Show image* / *Show picture* action of such a map loses its
  picture (the map format's number is unchanged: the names live in the map's RON part). The example's maps (the
  village, the mine, the shop, the wilds) were written again.

#### Figures from meshes (engine)
- **Colour features with a mask** (`ColorFeature.mask`, the model form's *Mask picture*): a PNG laid out like the model's
  texture says which texels belong to the feature; a chosen colour tints them, keeping the painted light and shade
  (skin tones on painted bodies). Such a feature needs no exact shades; pieces take the body's colour through their own
  mask. The model check says what a mask covers and when one can't be read or doesn't fit the texture.
  A model's masks travel with it as its file and clips do: *Send to library*, packs, the starter's update, the slim
  export and the model check carry them (a clashing name comes in renamed).
- **Builds by bone scaling** (`ModelDef.bone_scales`, *Build: bone scales*): bones named with a width and depth factor
  make the flesh round them wider or narrower about the joint; the joints stay, so every clip fits, and pieces worn on
  the body widen with it. A build is a model of its own on the same file.
- **Where the hands hold** (`ModelDef.grip`): how far past the wrist and toward the palm a hand holds things, in parts of
  the figure's height (for closed fists, whose hole lies in front of the palm). Without it, as before.
- **Running**: the player at the fast pace (Shift) plays its model's `run` clip when it has one, else the walk.
- **Size of held things** (`ModelDef.held_scale`, *Size of held things*): how big what a figure's hands hold (and a weapon
  at its hip, a backpack) is drawn against the item's own length; 1 by default. The starter library's halflings and gnomes
  hold theirs at 0.72, the dwarves at 0.85, so a halfling's sword is no longer a human's.
- **Sleepers with a sleep clip lie in the bed:** a model's `sleep` clip lies with the head behind the figure; the game turns
  the sleeper away from the bed's head and moves it along the bed so the head lies on the pillow, whatever its size (a
  lying-down clip played as it was put sleepers on the floor beside the bed).
- **Cloth that swings** (`ModelDef.sway`, *Cloth that swings*): a piece's bones named `Sway…` hang in chains from a
  bone of the body and swing on their own in the game, figure by figure: they trail behind a walker, swing forward when it
  stops, come round late when it turns, fall with gravity and stay out of the body's colliders (rods on named bones and the
  ground). Stiffness, damping, gravity, the cloth's thickness, how chains side by side hold together and the colliders are
  the model's numbers. Pictures of a pose show the cloth settled; nothing of it is saved.
- **Gathering plays a stroke:** each gathering hit turns the hero to the prop and plays its model's `mine` clip for a pick's
  tool kind (`pickaxe`, `pick`, a kind named for mining) or its `chop` clip for an axe's (`axe`, `hatchet`, one named for
  chopping or felling), once from its start, with the tool in hand; walking off ends it. A model without the clip, another
  kind or bare hands play nothing of their own. `status`: `gather=` shows `stroke:chop` / `stroke:mine` while it plays,
  `anims=` `player:chop`.

#### Smaller model files
- **Model files stored tightly** (the maintainer's decision of 2026-12-13): the three builds of every playable body had made
  the starter library and the example about 220 MB larger. The command *Store model files tightly*
  (`assets.compact_models`, agent tool `compact_models`; the figure kit's `apply.py` runs it after every build) now
  - leaves out the keys of a clip that the keys round them give again (within 5e-5 rad and 1e-5 of the rig's size; a joint
    of the starter's figures moves by at most 1.4e-4 of the figure's height) and keeps rotations as 16-bit numbers
    (`model::tighten`): a body's clip file keeps 44 % of its bytes;
  - moves a texture that several model files carry byte for byte into one shared picture under `models/textures/` that
    their models name (**`ModelDef.texture`**, the model form's *Shared texture*; it travels with the model like its
    clip files and masks): every outfit of a body in its three builds carried the body's painted texture.
  Nothing looks different (the figures' contact sheets and the village compared pixel by pixel: single silhouette
  pixels of moving figures flip, the textures are the same bytes). The starter library went from 732 MB to 583 MB,
  the example from 668 MB to 519 MB, the starter pack download from 543 MB to 422 MB. Importing a model
  (`model::compact`) tightens its clips the same way and no longer turns a texture that is small enough into a PNG.
- **Breaking:** model files with a shared texture carry no picture of their own: an engine before this one draws the
  starter's and the example's outfits untextured, and other glTF programs find the picture only beside the file
  (`models/textures/…`, named in the file's image `uri`).

#### The first frame
- **No hitch after loading or a map change:** what only the first frame of a game or of a map used to make is made
  before it. The 3D scene's pipelines are made on two threads from the game's first moment (a cold driver cache
  took 300 to 600 ms for the terrain's alone),
  the ground's atlas of the first map's materials beside the loading of the pictures and models, the ground in view,
  its water and the models of the props round the view while the map is entered, and the game's first frame is drawn
  once behind the loading and thrown away. A map change does the same during its fade-out: the next map's atlas, its
  models (loaded first of everything, then posed and their textures made on a thread, sent to the card a few
  milliseconds a frame) and its water; the screen stays black up to a second longer when that isn't done when the
  fade is (a debug build reads the village in about 0.3 s; nothing else runs in that black: no key opens a window,
  no time passes). Measured in a debug build with a cold driver cache, three
  runs each: the first frame on the village took 1,042 to 1,104 ms and takes 6, on the forest 1,002 to 1,068 and 3
  to 5, in the tavern 674 to 690 and 3 to 4; the start to the first frame 2.9 to 3.7 s and 2.3 s on the village;
  the tavern to the village 534 to 586 ms and 31 to 35, the tavern to the forest 542 to 566 and 44 to 49, back to
  the tavern 96 to 105 and 3 to 6, into the village again 324 to 345 and 46 to 47. `[perf]` says `load step=draw_ahead`, `map step=arrival_ready` (or
  `arrival_unready`) and `map step=prepare`.
- **Smooth after a map change into the village or the forest:** the figures' recoloured textures (and those of
  the tools in their hands) are made on a thread during the fade-out, the live poses keep to a few milliseconds a
  frame while the screen is black, the models the left maps used are let go of a frame later and their memory
  given back beside the frame. Measured in a debug build, three runs each: the worst frame of the first second on
  the village after a map change took 29 to 75 ms and takes 9 to 12, on the forest 41 to 59 and 16 to 23; the
  arrival is ready 0.31 to 0.41 s after the fade began instead of 0.46 to 0.77 (the fade is 0.25 s).
- **A sign on a long map change:** when the screen stays black more than half a second after the fade-out, the
  name of the map being entered (translated) and three dots lit in turn fade in over the black, and fade out with
  it. The settings' *Look & feel* page turns it off or sets the time (*Sign on a long map change*). In the debug
  runs above the black is shorter, so it showed in none of them. `status` says `loading_sign=`;
  `RUSTPG_ARRIVAL_HOLD=SECONDS` holds every map change's black that long (scripted runs).
- **The HUD goes with a map change's black:** the portrait, the clock and date, the action bar, the buttons and the
  minimap fade out with the screen and come back with the next map's fade-in; the black (with its sign) shows
  nothing else, and the minimap never the map being left. Fades a script makes over the screen, cut-scenes and
  `hide_ui()` are as before.
- **The ground's atlas is made faster beside a map change:** its mipmaps are no longer made from a copy of the whole
  atlas, and each level is halved in bands of rows on threads side by side (the same bytes); the texture detail's
  halving of large pictures goes the same way. The next map's water field is begun beside its atlas instead of after
  it. Measured on 2026-12-15 (NVIDIA, the fade-out's thread): the mipmaps 17 to 39 ms and now 3 to 5 in a release build,
  41 to 45 and 11 to 16 in a debug build; the packing with the detail's halving 28 to 61 and 9 to 13 (release); the
  atlas on the card 85 to 128 ms after the fade began and 53 to 111 (release, into the village, harbour, Wilds and
  forest), 135 to 187 and 76 to 168 (debug). The arrival into the village and the harbour is as long as before (its
  figures' textures take most of it); into the forest after the Wilds 169 ms and 100 (debug). Pictures are the same,
  pixel for pixel. `RUSTPG_PERF` says the atlas's laps (`map step=ground_pack`, `ground_copy`, `ground_mips`,
  `ground_adopt`), each stage of a map change's preparation (`map step=arrival_stage`), a model a frame had to load
  there and then (`map step=model_on_the_spot`) and the parts of `draw_overlays` and `draw_minimap_picture` in the
  `systems` lines (chapter 17).
- **A map change gets ready sooner and its first frame is shorter:** the textures of the figures and items a map
  shows are made side by side during the fade-out (on all cores but one, at most eight); the creatures a map's spawners
  and encounters can place are loaded with its models (none is loaded in a frame any more: on the Wilds ten models
  more, 12 MB in main memory and 4 MB of pictures); the minimap's picture of the next map is begun in the fade-out, its
  signs and its ground's masks made on a thread, and its bands round the hero are drawn first (it shows on the first
  frame, a band's edge may show for some frames while the rest fills in; the finished picture is the same, pixel for
  pixel). Measured on 2026-12-15 (NVIDIA, median of three runs, release and debug builds): the arrival into the
  village 849 ms and now 308 (944 and 398 in debug), the harbour 847 and 324 (957 and 457), the Wilds 303 and 200
  (406 and 296), the forest after the Wilds 109 and 71 (126 and 77); the first frame on the Wilds after a change
  100 to 115 ms and now 23 to 24 (124 to 127 and 33); the minimap's picture begun there 27 to 30 ms and now under 0.1
  at the start; the minimap round the hero after 1 frame instead of 11. A save loaded no longer makes its map's water
  field a second time under no name. `RUSTPG_PERF` says the minimap's steps (`map step=minimap_ahead`,
  `minimap_made`, `minimap_shown`, `minimap_whole`; chapter 17).
- **Painting the ground in the editor mends the water block by block:** the map view keeps its water field with a copy
  of the ground it was made of; a stroke makes again only the islands of the field's blocks it reaches (a water body's
  flow needs the whole body: a stroke at a river's bank makes that river again, nothing else), beside the frame, and
  only the pages that changed go to the graphics card (the same texture); a stroke far from any water makes nothing
  again. Undo and redo mend the same way. Whether the ground changed is now one comparison a frame (the ground has an
  edition: which ground it is and its last edit), where every chunk was hashed every frame. The field drawn is the
  one made whole, a texel for a texel (tests). Measured on 2026-12-15 on the Wilds (debug, NVIDIA): a stroke at the
  bank of its largest island (1,065 of 18,163 blocks) 80 to 116 ms on the thread and 2 to 6 ms in the frame, where it
  was 857 to 983 ms on the thread and 27 to 28 ms in two frames (the ground copied, 1.6 to 1.9 ms; the whole field,
  36 MB, sent to the card, 25 to 26 ms); a stroke far from the water 14 to 25 ms, nothing sent; the field's key
  0.11 to 0.15 ms a frame, was 0.8 to 0.96. One water body is still made whole: on a 1,024 tile map of sea a stroke
  in the sea 1.2 s on the thread (making that field whole 4.8 s) and 38 to 48 ms in the frame. The game is as
  before. The editor also makes the 3D scene's pipelines while it starts, as the game does: its first map tab no
  longer makes seven of them in its first frame (840 ms with a cold driver cache: that frame 1.8 to 1.9 s, now 1.0 to
  1.1), nor the water's reflections three (19 ms). `RUSTPG_PERF` says how a field was made (`map step=water_ready …
  kind=made|decor|ground blocks= pages=`), a pass that made pipelines there (`draw step=pipeline_on_the_spot`), when
  the pipelines made ahead are all made (`load pipelines_ready`), and the editor its parts a second (`editor
  systems`) and in a slow frame (chapter 17).
- `scripts/perf/measure.sh` gives every run a scratch home (a cold driver cache, as at a first start), library and
  editor config.
- **No crash when the game or the editor quits:** on NVIDIA's driver a quit could end in a segmentation fault or
  an abort (8 of 30 debug runs that quit three seconds after starting on the forest, with a cold driver cache): the
  graphics device was still alive when the process ended and the driver's own threads, still compiling the 3D
  scene's shaders, ran into its exit. The game, the editor and its agent server without a window now give up every
  texture and the device before they end, and wait for the card (`gfx::close`): 0 of those 30 runs crash now, nor
  any of 300 quits each on the title screen, on a map and in the middle of a map change.

#### Desktop only
- **The web game is gone** (the user's decision of 2026-12-10): R(ust)PG makes games for Linux, Windows and macOS.
  The browser held the engine back (WebGL2's limits on the 3D scene, no threads, sounds decoded one by one before the
  title, a slow software path) and few games were played there. Gone with it: the Publishing page's *Web* export
  (`publish web`), the web runner (`rustpg-game.wasm` and its page), `cargo xtask-web`, the `export_web` example,
  the game's loading screen and `?autoplay=` / `localStorage` of the browser, and CI's web checks. Games for
  itch.io are uploaded as the desktop downloads. The workspace has 20 crates fewer in `Cargo.lock`.
- **The browser's limits lifted where it pays:** the game and the editor ask the graphics card for what every
  Vulkan, Metal and DirectX 12 driver offers instead of WebGL 2's least (storage buffers among it), and the
  figures' bones reach the card in a storage buffer instead of a texture. Nothing looks different and frame times
  stayed the same; a card that lacks something is refused with a sentence that names it, and `RUSTPG_GFX_INFO=1`
  prints the device's limits (also off screen and in the editor). The large maps' water (the Wilds) is as fine as
  the small maps' (*Water*, above).
- **Vulkan and Metal only** (the user's decision of 2026-12-15): the game and the editor draw with Vulkan on Linux and
  Windows and with Metal on macOS, and with nothing else. wgpu's DirectX 12 and OpenGL / GLES backends are no longer
  built in (the editor's eframe no longer brings them back either), and `WGPU_BACKEND` can narrow the choice but not
  widen it. Why: the Windows game is tested under Proton, which runs its Vulkan path, so the backend tested is the one
  players get; and no OpenGL fallback can end on a slow software renderer. A Windows PC without a Vulkan driver gets
  the message box that a graphics driver with Vulkan is needed (the current driver from the graphics card's maker
  brings it); the Windows download's README and an exported Windows game's README say so too. Gone from the Windows
  binaries with them: `glow`, `khronos-egl`, `glutin_wgl_sys` and `range-alloc`, and the Direct3D 12, DXC, FXC,
  DirectComposition and OpenGL parts of the `windows` crate (on Linux: `glow`, `khronos-egl`).
- **CI: the *Windows package* smoke run is gone** (it drew on the runner's WARP, which is DirectX 12; GitHub's Windows
  runners have no Vulkan device). The release's smoke runs are Linux's (*Packages*) and the Mac's (*macOS package*);
  the Windows zip is run under Proton by hand (`Documentation/dev/hand-tests.md`). The *Windows* job (clippy and
  tests on `windows-latest`) stays; its tests that draw are skipped there, as on any machine without a graphics device.

#### The engine is renamed R(ust)PG
- **R(ust)PG, R(ust)PG Studio, `rustpg`:** the world is drawn in three dimensions, so the engine no
  longer says "2D". The technical name is `rustpg` (it was `rustpg2d`): the crates (`rustpg-engine`,
  `rustpg-gfx`, `rustpg-editor-core`, `rustpg-editor`, `rustpg-game`, `rustpg-packaging`), the
  binaries, the runner files (`rustpg-game-linux`, `-macos`, `.exe`), the packages (AppImage, Flatpak, Windows zip, macOS app, the starter library's pack
  `rustpg-starter-library-X.Y.Z.rpgpack`), the Flatpak id (`io.github.Shadowrom2020.rustpg`), the macOS
  and Flatpak id of exported games (`org.rustpg.<game>`), the log prefixes, the test homes, the agent
  server's resources (`rustpg://docs/…`), and the texts: the README, the manual, the built-in language
  files, the example's and the starter library's credits, the editor's About. The repository itself
  is renamed on GitHub by the maintainer; its links stay until then.
- **What lies under the old name is taken over as a copy:** the first time the editor or a game finds
  no `rustpg` folder in a config, data or cache place (`~/.config`, `~/.local/share`, `~/.cache`;
  `%APPDATA%`, `%LOCALAPPDATA%`; `~/Library/Application Support`, `~/Library/Caches`) and a `rustpg2d` one,
  it copies the old folder's contents (settings, recent projects, the asset library, the installed
  starter library, working copies of project files) into the new one and says so in its log
  (`[paths] …`); the old folder is left untouched, so an older version still works; a failed copy is
  said and the program goes on with an empty folder. The folders of the name before (`rust2d`) are never
  looked at.- **Files:** a project file is written as `.rpgproject`, a pack as `.rpgpack`, a working copy's record as
  `.rpgwork`; files named `.r2dproject` and `.r2dpack` (and the 0.35 `.r2dlib` / `.r2dplugin`) are
  still opened as before, working copies' old records are read, an old installed starter pack is found.
  No format changed: the magic bytes inside the files, the maps and the saves are as they were.
  The starter library's pack id stays `rustpg2d.starter` (it is stored in libraries).

#### Development
- **`mcp_build` holds out on a busy machine:** it waits for the editor's port three minutes (and says
  at once when the editor ended), connects again while the server doesn't answer, asks the tools that
  change nothing again when the editor was too busy, plays a play-test from the start again when it
  printed too few status lines, gives the editor's calls ten minutes (`RUSTPG_MCP_TIMEOUT`) and the
  editor an hour; the smoke run gives it 15 minutes.
- **Long agent calls keep their session:** the agent server's sessions ended after five minutes without
  a message, also while a call of theirs still ran, so `kit_build` broke off after about five minutes
  with an empty reply (and a play-test of 300 s was at the edge). A session now lives as long as the
  kit's build may take and ten minutes more. `scripts/art/kit/apply.py` says plainly when a reply is
  empty or cut off (wait for the build, then run again with `--no-build`) instead of failing on JSON.
- **A play test no longer flaky:** `shots::a_shot_turned_by_shield_flies_past` rolled its fight's start
  with the clock's dice and on some starts the mage felled the hero before Shield came up; the
  start is seeded now.
- **The world map's paths, one more:** the play test `world_paths` plays a route event by plain chance
  (50 %, seeded) that runs a common event alone: not on a seed that rolls none, once on one that does.
- **The tests' temporary homes are swept:** a test binary removes the homes of test runs that
  ended (`rustpg2d-under-test-PID` in the temp folder, about 240 MB when a library was installed
  in one) when it makes its own; nothing removed them before, and a day of test runs filled a
  temp folder kept in memory (`paths::sweep_test_homes`).
- **Checks never made before, made:** a long fight moves the clock by its rounds alone, rain waters
  crops by them and a day ending in it counts hunger once (a play test, `long_fight`); the editor's
  agent server on a machine with only a software renderer says it draws no pictures and does the
  rest; the see-through cover looked at on every map of the example; a library filled by 0.35
  updated through the starter pack (your changes kept); items on the ground timed in a release
  build.
- **Checks by hand** (`Documentation/dev/hand-tests.md`): what scripts can't reach, a line a check
  with what to look for (Windows and macOS, sound by ear, tall windows on a real
  graphics card, torn-off windows, the ten tasks).
- **The script's `packs` line says an update as the page does:** `update=new:N/updated:N/changed:N/dropped:N
  take=N delete=N` beside the install counts; `mcp_smoke`'s `library_send` check reads how many
  assets arrived instead of the library's path.
- **`cover=` names what faded:** `cover=2[pine_tree@58,9|pine_tree@59,9]`, each see-through prop
  or decoration by definition and tile, so a script tells what the see-through cover faded without
  finding it in a picture.
- **Rig templates turn about the world's axes:** `templates.py`'s `about(bone, turns, move)` turns
  and moves a parentless bone about the world's front, left and up instead of its own leaning
  axes (the *Die* clips use it). The dragon template is built from the script's joints again (the
  file kept had the back legs of an older version), so the starter's dragons are fitted anew.
- **Held clips for a Meshy figure:** `python3 scripts/art/kit/clips.py held CLIPS.glb IDLE WALK
  [OUT.glb]` adds `Carry`, `Walk_carry`, `Rest_spear` and `Walk_spear` to a figure's own clip
  file, made on its own skeleton (a clip shared from the kit's rig turns its hands).

### Fixes

- A fighter without a class no longer scores a critical hit with every unarmed strike that hits (its critical range was read as 0 instead of 20).
- **Furniture of the example's interiors** stands against the walls now (fifteen rooms: the apothecary, bakery, chapel, crier's cottage, dock tavern, farmhouse, Finn's cottage, harbour houses, house, mill, shop, smithy, stone house, tavern and its upper floor; placed by hand in the editor). **The fish rack** (Finn's cottage, the harbour) stood off its own spot: its model's body sat 12 px off the middle of its origin and was four times deeper than its 8 px hitbox (a thin strip beside the rack, a placed rack looked loose from the floor it was put on): its model is centred now and its hitbox is the rack's own footprint (60 x 32); the placed one in Finn's cottage was moved 12 px so it looks as before (in the starter library too).
- **Jorun the miller** works at the millstone from the south now (5,5 facing it): the maintainer's move of the millstone in the mill put it on the tile his noon stop stood on (a schedule check, test `the_examples_schedules_can_be_walked`).

#### Found outside the tasks
- **Wild Shape by the SRD 5.2.1:** the druid keeps their own hit points in the beast's shape and gains temporary hit
  points equal to the druid level (they no longer take the beast's hit points). The hero's **temporary hit points** are
  kept now in and out of fights until used or a long rest (`WorldState::temp_hp`, saved): they don't add up (the higher
  counts), damage takes them first, the HUD shows them after the hit points ("20 / 31 +4"); `temp_hp=` in `status`,
  `hurt N` in the developer console.
- **The Spells tab offers no *Unprepare* on an always prepared spell** (a subclass's, a feat's or a species'): it says
  "This spell is always prepared" instead of a button that only refused.
- **The Spells tab's *Cast* button keeps a long reason inside** ("Needs a component pouch or a focus" ran over the
  *Unprepare* button beside it): smaller, else cut short.
- **A defined hero's or party member's level-up window keeps the definition's picks:** opened for missing cantrips or
  spells, it no longer showed every choice of the level with its first option and so replaced picks the definition held
  (a cleric's *Protector* became *Thaumaturge*); it asks only for what the definition leaves open.
- **`defeat_enemies()` on the hero's turn ends the fight at once**, as when the last foe falls to a hit.
- **A magical contagion shows as a badge on the HUD** (`CTG`, in German `ANS`) once its effects show.
- **The character sheet names a curse** ("Cursed: Berserker Axe") instead of "CUR"; the HUD's badge stays short.
- **An item's description wraps over the lines the character window's details panel has room for** (a size smaller when
  that shows all of it; on a tall screen the panel is up to four lines taller) instead of one or two lines cut short.
- **Long descriptions scroll instead of being cut** (the maintainer on 2026-12-16: "Maybe we need a scroll bar for longer
  descriptions"): one piece of the runtime (`ui::Scrolls`) draws a text longer than its box with a scroll bar at its
  right (the map screen's look, `skin::scroll_bar`), scrolled by the wheel over the box, by dragging the thumb and by Page
  Up / Page Down, back to the top for another selection. It is in the character window's details panel (also the
  companion and loot windows'; its key hint at the top right), the shop's details, the crafting window's footer, the
  Spells tab, the Sheet's feature text, the level-up window and the character creator (species, class features, the
  chosen option, traits, background and its feat, feats, picked spells or feats, spells, the store's items). A window's
  own wheel (moving its list) leaves the text alone while the pointer is over it. At 1280 x 720 the details panel has
  room for one line at the usual size: there the text is a size smaller (down to 80 %) when that gives it two, and
  scrolls two lines at a time. The Sheet's feature text keeps clear of the help line (with the leather skin its fourth
  line ran over it). `status` says `desc_scroll=-|NAME:TOP/MAX,…`; autoplay `desc wheel DY [NAME]` / `desc drag FRAC
  [NAME]`; play test `desc_scroll`.
- **The Problems check names the checkbox the Rules page shows** (*The SRD's content in the game*), as the manual does now.
- **The Goblin Poisoner's arrows by the SRD 5.2.1's Basic Poison:** 1d4 poison damage on a hit, no saving throw (example
  and starter library, German too).
- **The Necklace of Prayer Beads by the SRD 5.2.1:** the Bead of Smiting casts *Shining Smite*, the Bead of Summons
  *Guardian of Faith*, the Bead of Curing *Cure Wounds* (level 2) only (German too).
- **The manual says what equipment the starter library has:** 201 of the 207 items of the SRD 5.2.1's equipment chapter
  and 40 of the SRD 5.1's list, not "all 237".
- **The "Fight!" toast stands below the turn order bar:** toasts stacked below the shown timers and "Achievement unlocked"
  only, so at a fight's start "Fight!" covered the turn order bar and its *Round* line; a fight's bar counts now
  (`Game::toasts_top`, `toasts=` in `status`).
- **Dead dragons, floating bodies and flyers lie on the ground, nothing of them under it:** the *dragon* rig template's
  `Die` lowered the wing it rolls onto with the other (its tip 0.53 model units under the ground; the engine then lifted
  the whole corpse onto that tip, the body floating), the *floating* template's swung the limbs out (the arm it lies on
  0.14 under the ground) and the *flyer*'s dropped its head 0.04 under it. The dragon's lower wing now folds up along the
  body and its hips drop 0.08 instead of 0.18, the floating body's limbs fall in and its hips sink 0.06 instead of 0.12, the
  flyer drops 0.34 instead of 0.38 (`scripts/art/rigs/templates.py`; `rig_dragon.glb`, `rig_floating.glb` and
  `rig_flyer.glb` in the example and the starter library, only those clips' tracks changed). The test of the corpses
  also refuses a body under the ground now, measured from the model's origin (a hovering flyer's rest pose is off it).
- **A collapsed group of a form says what it holds:** a group without a name showed its first text, so Grappler's
  *Prerequisite* read "None" (its feature) though it asks for level 4 and a score of 13; it shows a text only when one
  says something, else its numbers and lists set ("level 4 · abilities 2 · score 13"). (The help text "behind" the
  *Level* row in the picture of it was the Prerequisite's tooltip fading in, not drawn wrong.)
- **The editor script's `press` takes key names in any case:** `press backspace`, `press end`, `press home` were "no
  key" (only egui's own spelling, `Backspace`, worked), so a scripted run could not edit a text field (the Rename
  window's among them); `key` is the Play tab's game's and now says so when no game runs instead of doing nothing.
- **The manual's game pictures can be taken again from their saves:** the saves of `scripts/studio/manual-shots/game/`
  were of version 2 (or none), refused since 0.41.0's formats; they are version 3 holding the same situations.
- **The events' group of rules is *Rules (SRD 5.2.1)*** (the event sheet's *+ Add an action…*, chapter 7).
- **Starter library: the female bandit and skeleton fight with the stat blocks of their male counterparts** (*Bandit*,
  *Skeleton*: hit points, XP, attacks; they had none, with 4 and 3 hit points), and the town guards' XP is the
  stat block's 25 (it was 0 on the definition; example and starter library).
- **The wool hood has a 3D model** (`item_wool_hood`, the figure kit's `gear.py`: a cowl with a short cape, in the
  wool's green-grey): it was the only item without one (what lies on the ground and is held is drawn from it).
- **A prop whose 3D model doesn't load stands as an opaque magenta box:** its stand-in was a grey box the colour of the
  walls, faded like a wall in front of the hero; it is plainly a warning now (still one `[render]` line).
- **The play tests' settings go into the test binary's own home:** each left an empty `target/tmp/play-settings` behind.
#### Rig templates
- **The four legs rig template's *Attack* crouches instead of lifting:** the hips' drop had the same sign error as its
  *Die* (the hips bone's own Z points down on this template): the clip lifted the hips by 0.04 instead of crouching
  them by 0.03. `rig_quadruped.glb` in the example and the starter library (only the *Attack* clip's hips track changed).

#### The asset library
- **A 3D model deleted from the library goes:** deleting library assets (a pack's update deleting what it no longer has,
  `library::remove_assets`) left the 3D models among them in the library while saying they were deleted; they and the
  files only they used are removed now.

#### The editor's window
- **The editor refuses a software renderer as the game does:** its window took whatever graphics adapter the driver
  listed first, a software renderer too, and only printed a line when the adapter lacked something. It now chooses
  as the game does (`gfx::gpu::choose`): a graphics card first, a software renderer only with
  `RUSTPG_ALLOW_SOFTWARE=1`, none that lacks what the engine needs, and says so in the game's words.

#### The example
- **Dead four-legged creatures lie on the ground:** the bodies of giant rats, wolves and every other creature
  whose model is fitted to the *four legs* rig template (75 models of the starter library, 6 of the example) floated above
  the ground once they had fallen, their shadows apart from them, on every map, after a reload too. The template's `Die` clip lifted the hips 0.38 of its
  height instead of lowering them (the hips bone's own up axis points down: `scripts/art/rigs/templates.py` wrote the
  drop with the wrong sign); its `Die` now ends with the hips at 0.24, the body lying on its side on the ground
  (`rig_quadruped.glb` in the example and the starter library, only that clip's hips track changed).
- **The village's signpost offers the trip again:** pressing E at it only said "The arrows point down the roads". The
  script found the signpost the player stands at by a table of tiles (`signposts()` in `scripts/main.rhai`), and the
  village's sign had been moved to 36, 20 while the table still said 37, 17 (the starter library's table was staler:
  the mine and the Wilds' signs, the camp's missing). Using a signpost now tells it by the prop's own name on the map
  (`self_name()`: `signpost_` + the id), so a moved sign cannot break it; `signpost_seen()` (the zones' *Enter*) took
  the nearest sign by the table's tile (replaced by the zones' own events, see *Signposts are found without a table of
  tiles*). The manual's *Fast travel by signposts* says so; the library's functions were sent again.
- **The graveyard's tombstones and grave crosses are solid models:** they were the old painted pictures on flat cards
  (a sliver from two of the four facings). `scripts/art/props/graves.py` makes them from voxels: a tombstone with a
  plinth, a rounded slab 4.5 px thick, an engraved cross on both faces and moss; a wooden grave cross, bound with a rope,
  on a stepped mound. Same size and places as before (the models' heights are 31.0 and 32.5 px); the props' pictures
  were rendered again from them.
- **Eleven more flat props are solid models:** the signpost, the lever (off and on), the dungeon torch, the candle stand
  (lit and out), the broken pot and the wooden, blue, arched and dungeon doors were the old picture pushed out into a thin
  slab, a sliver from the side. `scripts/art/props/solids.py` makes them from voxels: a signpost on a stone foot with three
  arrow boards on three of its faces; a lever with a stone base, an iron plate and pivot and a handle with a red knob
  leaning west (off) or a green one leaning east (on); a wall plate with an arm and two rings holding a torch whose
  flame glows; a turned brass stand with four arms and five candles, their flames lit or gone; the pot's foot and jagged
  wall with shards lying round it; doors with a frame (wood with a stone coping, ashlar, voussoirs), a leaf of planks
  recessed in it, iron bands, hinge straps and a ring on both faces. About the same size as before (the models'
  heights are 30.5, 27.0, 35.5, 34.5 / 30.0, 12.0, 33.0, 34.0, 41.0 and 43.0 px); 350 to 800 triangles each. The props'
  pictures were rendered again from them. Where the example places them nothing moved: the candle stands in the
  houses and the signposts stay where they were, and no door, lever or torch of these is placed in the example (the
  doors lie in the *Flat* layer of a map as exit markers, where the engine lays a model on its back, pressed flat).
- **The shop signs can be read:** E or a click on a *Tavern Sign*, *Bakery Sign*, *Smithy Sign* or *Apothecary Sign* says
  the name written on the placed sign (its *Text* in the Inspector: `self_text()`, as the *Sign* and the notice board do), no
  scripting: the definitions have one *Interact* event running `read_placed_text()` and are interactive. The village's
  four say *The Copper Kettle*, *The Golden Loaf*, *Brom's Smithy* and *Wren's Apothecary*; the dock tavern's sign in the
  harbour, which was scenery (a decoration), is a placed prop now and says *The Drowned Anchor*. German complete.
- **Signposts are found without a table of tiles:** the *Trigger* zone round each signpost (five: the square, the
  Whisperwood clearing, the old mine, the Wilds, the old camp) sets its flag and says "A signpost! ..." by an event of its
  own (if not the flag `signpost_found_<id>`, set it, bark), so `signpost_seen()` is gone and the `x` / `y` of the
  `signposts()` table too (the manual's *Fast travel by signposts* and the library's functions say so).

- **The shop signs hang from an arm:** the tavern's, bakery's, smithy's and apothecary's signs were flat painted
  slabs standing on the ground along the wall. They are models of a wall plate, an arm out of the wall, hangers and
  a board with the emblem on both faces, at a right angle to the wall and above a figure's head
  (`scripts/art/props/hanging_signs.py`; the starter library has the same models and pictures). They hang on walls
  as the wall torch does (hitbox 32 x 12, *Snap to* 32, the plate's back on the hitbox's front edge): one click in
  front of a house's south or east wall, or of a wall piece, hangs a sign on it, turned to come out of it (below,
  *The editor*). The village's four signs, the harbour's and those of the structures `tavern_front`, `bakery_front`
  and `smithy_stone` hang where they did (their places moved by the new hitbox, uids kept).

#### Weak spots, third round
- **A visitor looks as at home:** a figure's colours made ready on the loading thread (`Models::texture_jobs`) left
  out the colour features painted through a mask, which a texture made when first drawn tints; whichever came first
  stayed, so the dock workers and the harbourmaster were blue on the harbour and green in the dock tavern. Both now
  tint the masked features alike: a character without colours of its own wears its body's default clothing colour
  everywhere (the villager's green, as its model says), the same at home and visiting.
- **What a character carries is kept by a save:** the *Carry prop* action and `carry()` on a character keep the
  prop in its saved state (`EntityState::carrying`), so a loaded game shows the harbour's dock workers with their
  crates instead of empty arms until the next trigger. A placed character can start out carrying
  (`EntityInstance::carrying`, the Inspector's *Carrying* under *Daily life*): Wat and Brannoc are placed with
  their crates, and the harbour's *Map enter* trigger no longer hands them out (Nell's crate still comes and
  goes with the hour).
- **A curtain opens only for someone stepping into it:** it opened for any body overlapping its cloth, also one
  walking along beside it; now the feet must be in its opening (`runtime/doors.rs`, play test
  `curtains::a_curtain_stays_shut_for_someone_who_only_grazes_it`).
- **No lone stubs of inner walls:** while the hero is in another room, an inner wall of two other rooms that
  touches a piece gone low stands whole only as a run at least two and a half tiles long; what is left standing of
  a wall whose other pieces went low (they would hide the hero's room or someone in it), a lone corner pillar or a
  short piece, goes low with them (the dock tavern's piece between the store and Hask's room, the inn plan's piece
  by the corridor), while a short wall with nothing low beside it stands (the house's bedroom wall beside its door).
- **Stall keepers in sight:** Jorun (09:00 at the bread stall), Beth (09:00) and Ida (12:00, the vegetable stall)
  stood behind their stalls' counters, where the awning hid all but their heads from the camera; they now keep
  their stalls from the stalls' east ends, seen whole, and Beth and Ida stand still there instead of wandering
  back behind them (example content: their schedules and placed *Static* behaviour).
- **A wool cloak and a wool hood** (example and starter library): plain green-grey woollens worn as the kit's cloak
  and hood pieces (*Wool Cloak*, 1 gp, slot Cloak; *Wool Hood*, 5 sp, slot Head; German *Wollumhang*,
  *Wollkapuze*), sold by the harbour's market trader and by the Outfitter, the creator's starter store. A hooded
  cloak as one item would need two pieces worn by one item (`ItemDef.wear` names one), so the hood is its own.
- **Asleep in clothes, not in armour:** a figure lying in a bed shows only its clothes (`Gear::lying`): the worn
  items of the clothing slot stay on, armour, helmet, hood, cloak and weapons come off, and a look's own pieces of
  such styles (a guard's chosen plate) give way to the body's clothes; with no clothing item the look's or the
  body's own clothes show (the kit has no nightshirt). Seated figures keep everything as before. `status`'s
  `parts=` shows figures on furniture as they are drawn there.
- **Side rooms a click can reach (content):** a candle stand stood in the one-tile way into the sacristy of the chapel
  plan (`plan_chapel_b`) and the back room's east nook of the shop plan (`plan_shop`), and in the apothecary plan's
  doorway (`plan_apothecary_b`); they stand beside the way now. In the manor plan (`plan_manor_b`) the hearth's wide
  hitbox shut the front of the east bedroom's door; it stands one tile further south. The example's shop is the same
  nook, and Tilda stands in the one-tile way behind the counter: a counter piece without wares east of her is open
  (a flap, the hero steps through to the nook; Tilda is still talked to and her shop opens across the counter), and
  the candle stand beside the nook's way moved a tile.
- *Checked, not a fault:* a hero put back at the village's west edge (tile 1, 30) after `press f9` in the house and
  a step through its door was the village's intro cut-scene: the crafted save had no record of it (`fired`
  empty), so entering the village played it, as on a new game.

#### Memory, and CI's tests
- **Textures only as fine as the view shows them (*Texture detail*, above):** every texture on the card in the
  example (`held_more`'s `textures_gpu_mb`, debug build, the village / forest / harbour) at 1280 x 720: 630 / 752 /
  983 MB instead of 969 / 1,221 / 1,531; at 1920 x 1080: 662 / 810 / 1,049 instead of 974 / 1,239 / 1,550; at
  2560 x 1440: 794 / 1,042 / 1,253 instead of 980 / 1,266 / 1,579; *Closer* at 1920 x 1080: 758 / 983 / 1,133
  instead of 952 / 1,213 / 1,470. The models' textures in the village: 192 MB instead of 436 at 720p, 219 at 1080p,
  250 at 1440p (in the forest 247 instead of 418 at 720p); the ground's atlas 32 MB instead of 128 up to 1080p (the
  same from 1440p on, where the view shows it whole), and made in 5.5 ms instead of 21.8. A change of plan (the
  option, photo mode's zoom) remakes the models' textures beside the frame (about 0.4 to 0.7 s for 50 textures, 19 of
  them read again from their files) and puts three a frame on the card; textures of a plan left behind go (the forest
  after photo mode's zoom: 679 textures, as without it). The painted sheets (393 MB) are not reduced yet. The pictures
  are the same as at *Full* (nine scenes at three sizes and at *Closer*): at most 11 of 255 levels apart in any channel; a game switched
  from *Automatic* to *Full* draws the same picture as one started on *Full*.
- **A texture file shared by many models is held once:** the figure kit's pieces name a few shared texture files
  (`ModelDef.texture`: 990 of the example's 1,635 models name 75 pictures), and each model decoded and kept its own
  copy. A file with the same bytes is now decoded once in a process and held by every model that names it
  (`render/model.rs` `shared_texture`). In the village the game holds 2.3 GB instead of 2.6 GB (debug build); the
  editor with the example open, which loads every model, about 2.5 GB less.
- **CI's tests fit the runner's memory again:** on its software renderer a texture "on the card" is main memory, and
  with this version's figures four games at once, or all the editor's tests in one process, passed the runner's 16 GB
  and the runner was shut down. The play tests run two at a time there (`RUSTPG_PLAY_TESTS=2`) and the editor's tests
  each in a process of its own (`scripts/ci/editor-tests.sh`).
- **A game off screen no longer grows to 6 GB beside another program on the card:** a scripted run or a play test
  (`RUSTPG_OFFSCREEN`, `gfx::init_headless`) shows its frames to nobody, so nothing held a new frame back as a window's
  surface does; when the card fell behind, frames piled up and what they waited with was never given back. A frame off
  screen now waits until the card has finished the frame before it (`gfx::end_frame`). Two games at once on the village:
  1.9 GB each for 70 s, where each reached 6.6 GB; the frame rate is the same.
- **Models read ahead are let go with the rest:** models a worker had finished while the game started were put in their
  places by the first frame, after the first map's leftovers had been let go, and stayed (half the example's models at
  the start). `Models::let_go` takes them first: the village starts with 163 models and 431 MB of them instead of 346
  and 694 MB.
- **Sounds are decoded when they first play, music and ambience streamed:** every sound file was decoded when the game
  started and held for the whole session (the example: 53 sounds, 189 MB, most of it music that may never play).
  Starting now reads only each file's headers (its format and length; a broken one is still said at once, one
  damaged past its headers the first time it plays), in 4 to 13 ms instead of 130 to 185 ms. A short WAV is decoded
  the first time it plays (0.02 to 0.09 ms for the example's effects in the game, a debug build); Ogg Vorbis files and
  WAV files over 256 KiB are streamed by kira from their bytes (1.1 to 1.7 ms for the first play of a track, where
  decoding one whole took 20 to 57 ms), their loops repeating to the frame as before (a test reads the mixer's output
  and compares). A streamed sound no longer heard and not the music or an ambience loop is let go again. In the
  village (debug build): at `game_made` 1 sound and 0.5 MB instead of 53 and 189 MB, at `loaded` 3.7 MB instead of
  201 MB, entering the forest 4.6 MB instead of 201 MB; the game's memory 1,536 to 1,568 MB instead of 1,720 to 1,793
  at `game_made`, its peak 1,974 to 2,029 MB instead of 2,177 to 2,276. With `RUSTPG_MUTE=1` nothing is decoded and no
  sound device is opened. The editor's sound previews stream long files too. `RUSTPG_PERF`'s `held_more` lines say
  `streamed=N streamed_mb=N` beside `sounds=N sounds_mb=N`, and a `sound_made` line times each sound's first play
  (chapter 17).
- **The game holds its sprite sheets and ground pictures once, on the card:** every sheet's picture was kept in memory
  beside its texture, and every ground material's picture beside the ground's atlas made of them, for the whole session.
  The game's own binary now lets go of a sheet's picture once its texture is made, keeping its size, a bit a pixel of
  what is drawn for the sheets props show (the see-through cover asks it every frame) and the pictures of buildings'
  doors and windows (lit from them at night); *Show image* reads a mipmapped sheet's file again for its smooth copy
  (`Assets::smooth_copy`; the others draw with their own texture, which is that already). The ground's pictures are let
  go of once the first map's atlas is begun; an atlas made later reads the pictures its map needs again on its thread,
  while the screen fades (19 to 22 pictures in 24 to 37 ms in a debug build; the way back takes the atlas kept on the
  card), and holds them only while it is made. The editor and its Play tab keep everything, as they read the pictures
  (thumbnails, colours, the pixel editor). In the village at `game_made` (debug build): `sheets_cpu_mb` 11 instead of
  311, `materials_mb` 0 instead of 169, the game's memory 1,040 MB instead of 1,532, its peak 1,459 MB instead of
  1,979; the pictures and the map changes' steps on the main thread are as before. `RUSTPG_PERF` says
  `map step=ground_read` when pictures are read again (chapter 17).
- **The game holds a model's picture only while something reads it:** every loaded model kept its texture's picture in
  memory beside the texture made of it. A model without colour features draws the same texture in every look and on
  every body it is worn on, so it now makes it once (where it made one per look and body) and the game's own binary
  lets go of its picture then, a building's mipmaps made ready at the start with it (`render/model.rs`
  `Loaded::with_picture`, `texture_key`); a picture several models share goes with the last of them, and a model let
  go of and needed again is read again from its files, picture included. Models with colour features keep theirs (a
  look may recolour them at any time: 42 MB in the village), as do the editor and its Play tab. In the village (debug
  build, against the same build keeping every picture): the models' `cpu_mb` 370 instead of 484 at `game_made`, 287
  instead of 600 in the harbour after the forest, 291 instead of 595 back in the village; the game's memory 927 MB
  instead of 1,042 at `game_made`, 1,302 instead of 1,613 back in the village, its peak 1,510 MB instead of 1,781. What
  stays is mostly the buildings' pictures of the other maps (made with every building at the start, until they are
  first drawn) and models loaded for a map but not drawn yet (a prop's other states). `RUSTPG_PERF`'s `held` line
  says `pictures_mb` (the models' pictures and their mipmaps made ready, part of `cpu_mb`, which now counts those
  mipmaps too), and its `gpu_mb` counts the textures as the card holds them (every mipmap level and the glow, a
  texture held twice once: 359 MB in the village, where it said 269) (chapter 17).
- **Buildings are built with their map:** the game built the models of all the project's building props at the start
  (the example's 31, each 6 to 7.5 MB of picture and its mipmaps) and held them for the whole session, most of them for
  maps the player was not on. A building is now built when a map that shows it is needed, like any model: the first
  map's side by side with its other models, another map's on the loading threads while the screen fades out to it, so
  it is there for the map's first frame; it is let go of with a left map's models and built again when needed again,
  exactly as before (a test compares meshes, pictures and mipmaps with the buildings built at once, houses that join
  whichever comes first; `render/model.rs` `BuildingKit`). The sheets read for them are held only while they are being
  built. (The editor built every building when it opened a project until it loaded its models when they are
  first shown, below.) Since the buildings no longer filled the
  models' budget at the start, loading the rest of the models beside the frame now also stops once they hold more
  than it (a game started in a house read all 1,635 of the example's models, 1.1 GB, before the next map). Measured
  in a debug build off screen, before and after: starting in the village, the models' and buildings' steps 177 + 0 ms
  instead of 96 + 259 (`buildings n=31 built=10`), the models' `cpu_mb` at `game_made` 191 instead of 370
  (`pictures_mb` 131 instead of 308), the game's memory 845 MB instead of 939 and its peak 1,198 MB instead of 1,421;
  starting in the harbour, 109 MB instead of 224 (memory 705 MB instead of 848, peak 1,097 instead of 1,268), in the
  forest after it 166 instead of 280. Entering the village from the forest or a house is made ready during the fade in
  950 ms instead of 690 to 750 (its ten buildings built then), still before the fade's end, with no longer frames than
  before. `RUSTPG_PERF`'s `load step=buildings` says `n=` and `built=`, and a `models rest_stopped` line says when
  loading beside the frame stops (chapter 17).
- **The smoke run starts one editor less:** `mcp_build WORK PORT walk` walks the agent server's other tools (what
  `mcp_smoke` asks of the example) on the game it has just built, and `scripts/ci/smoke.sh` runs it so; its 15 checks
  stay.
- **Leaving a map no longer stops the game when its models shared a texture:** with the shared textures above, a game
  that let go of a left map's models (above 192 MB of them) counted what it freed higher than what it held; a debug
  build stopped there with *attempt to subtract with overflow* (CI's smoke run found it in the game an agent builds:
  the hero entering the grove), a release build said a nonsense number in its `[perf]` line. What stays held is
  counted again after the models went (`Models::let_go`).
- **CI runs eight of the 77 play tests:** each play test is a game of its own, and on CI's software renderer all of them
  took 75 of the job's 107 minutes. CI now runs the ones named in `scripts/ci/play-tests.txt` (the kept picture of the
  house, the first frames, a save, the pointer on the scene, a journey with a fight, a map change, spoiled projects, the
  lit windows) through `scripts/ci/engine-tests.sh`, which fails when a name in the list is no test's any more; all 77
  run in the checks before merging, on a graphics card (`PLAY_TESTS=all scripts/ci/engine-tests.sh` runs them the same
  way).
- **CI's smoke run starts the game four times, not six:** the load measurement (`RUSTPG_PERF`) is read from the start
  that checks the map and the clock, and the old save, the map change with its autosave and the quick save are one
  start (the fixture save put at the village's east edge, two `status` lines, `press f5` at the end). Every check and
  its PASS line stays; the run with a card takes 61 s instead of 66 s (`scripts/ci/smoke.sh`).
- **`RUSTPG_PERF` says more of where the memory goes:** beside every `held` line a `held_more` line sizes what it
  left out: the map and the runtime's data for it, the maps kept for the way back, the ground's atlases and the water
  on the card, the map screen's and the minimap's pictures, the fonts' glyph atlases, the decoded sounds, and every
  texture alive on the card. `held` says a sheet's picture in memory and on the card apart (`sheets_cpu_mb`,
  `sheets_gpu_mb`, where `sheets_mb` was both), and the three lines come once more (`at=loaded`) when the models loaded
  beside the frame are all in. In the village (debug build) the sounds hold 189 MB, the ground's atlases 128 MB on the
  card and the fonts' atlases about 60 MB (chapter 17, *Measuring loading and frames*).
- **The editor loads a 3D model when it is first shown:** opening a project loaded every model and item model of it
  (the example's 1,635 and 225, 2.8 GB of meshes, clips and pictures) and held them as long as it was open. It now loads
  the models a map tab shows side by side before the map's first frame (`runtime::needs::map_needs`, the game's list
  with the inactive things the editor draws), those a character's card shows beside the window, the card drawn a frame
  or two later (`Thumbs::figure`, `Models::need_beside`), and any other one when a workshop, a form or an agent's tool
  asks about it (`render/model.rs` `Models::on_demand`, `Assets::load_on_demand`); buildings are built when shown, as in
  the game. The art loaded again (an import, an undo, a file changed outside) loads the models that were loaded at once
  again, reading only the files that changed. A definition edited before its model was loaded is what it loads with
  (also one edited while it was being read). What asked about every model no longer does: the project check reads the
  clips of the models not loaded from their files' JSON alone (`model::clip_names_in_file`, read again when a file
  changed; also without a graphics device now), and an undo tells only the loaded models their definitions. Which models
  don't load is said when they are first shown (the model's tab, the agents' `model_*` tools: `Models::error_of`), and
  the new command `check.models` (*Check every 3D model*; the agents' `problems` with `models: true`) reads every one
  once and lets go of it; the editor's "N asset errors" at the start counts the pictures only. Measured on the example
  in the window of a debug build (`RUSTPG_PERF=1`, resident memory), before and after: the project open 5,055 MB and
  793 MB (its step 2.4 s and 0.7 s), the village's tab open 5,215 MB and 1,414 MB (139 models read for it in 0.15 s),
  the Play tab's game made 5,708 MB and 1,803 MB (peak 5,842 and 2,265), the example opened again 5,339 MB and
  1,066 MB; the project check takes as long as before (0.46 s), `check.models` 1.3 s. `RUSTPG_MODELS=all` loads every
  model at once as before, for this release (CLAUDE.md, chapter 17).
- **A closed project leaves nothing behind:** closing a project or opening another dropped the project's data but kept
  what the window had had egui show of it (every picture of an asset, the map tabs', the prop workshop's, the title and
  dialog previews' pictures: `thumbs::Registered`, `Thumbs` give them back when dropped), the dialog box preview's game,
  the quest designers by quest id (a quest of the same id in the next project opened the old one's designer), the 3D
  scene's meshes and the Play tab's fonts and skin (`runtime::release_graphics` on a project change: as when the editor
  started), and glibc kept the memory freed (`sys::give_back_memory`). After closing the example with a map tab and the
  Play tab open: 760 MB and 4 textures (3 MB) instead of 6,052 MB and 54 textures (118 MB).
- **`RUSTPG_PERF` in the editor says what it holds:** beside its `mem` lines (`project_open`, `first_map_tab`,
  `play_game_made`, and new `project_closed`; `project_open` again for a project opened in the window) a `held` line
  says what its pictures and models hold and every texture alive on the card (`textures=N textures_gpu_mb=N`), as the
  game's do (chapter 17).

#### Fixes
- **On a chair or in a bed the hero wears their own clothes and armour:** a hero sitting or lying on furniture was drawn
  with nothing on from the equipment, so the body's plain clothes (the blue tunic) showed instead of their plate, cloak,
  robe or helmet, and the same went for characters on their schedule's chairs, benches and beds (Wren's robe in the
  tavern). A figure on furniture now wears the same pieces as standing (`Gear::on_furniture`); seated it keeps a
  sword at the hip and a backpack, nothing in its hands; in bed only what it wears.
- **The starter library lost what this release made obsolete:** the texture definitions and pictures of three things that are
  3D models now (`iron_railing_painted`, `prison_bars_painted`, `chimney_brick`), the old icon sheet `skill_icons`, and 144
  entries in `editor/meta.ron` that named props' pictures and kit pieces gone since. The example project had nothing left that
  the editor's clean-up finds. **Breaking:** a library that installed one of those four textures keeps it in its own
  folder; nothing in the starter names them any more (the props use their models).
- The manual's *Rules (SRD 5.1)* headings (scripting and visual scripts) read *Rules (SRD 5.2.1)* as the palette group does.

### Breaking
- **A spawner's or encounter's *After time* is `minutes`** of the game's clock (was `seconds` of real time): a map
  written before reads its `After(seconds: N)` as an hour (`minutes` left out), whatever N was. The example's maps
  are written again with an hour.
- **Everything made before 0.41.0 is refused** (the maintainer's decision of 2026-12-15, before the SRD 5.2 work), with one
  message, in the game and in the editor: "This was made with a version of R(ust)PG before 0.41.0, which this version can no
  longer read." (in every built-in language where the game shows it). How a file says its version:
  - `project.ron` carries `engine_version` (the engine that wrote it: projects and asset libraries are stamped when saved);
    a project without it is older. The 0.35 bridge (projects older than 0.35 refused with their own message, 16 px and tile
    projects) is gone with it.
  - Save games have `version: 3`, maps format 4 (the stored layout is unchanged), packs format 2; a lower number is refused.
  - 0.35's shared files (`.r2dpack` asset packages, `.r2dplugin` plugin files, the `.r2dlib` starter library file) are no
    packs any more and are refused; the project file and pack extensions `.r2dproject`, `.r2dpack` and the work folder
    `.r2dwork` of before 0.40 are not recognised.
  - The readers of 0.35 to 0.40 files are gone: 0.35's race speeds in percent, the sheet kinds of the old layered figures (`Hair`, `Beard`,
    `Outfit`… were read as `Sprite`) and of the soft ground edge (`Crisp`), 0.27's condition and effect names in scripts (`"poison"`, `"stun"`…: the
    SRD conditions' ids only), dropped items numbered the
    old way in saves. `rules_version` is no field of `project.ron` any more.
- **An asset library of an editor before 0.41.0** opens as before, but its record of the starter library is taken out and the
  Library tab offers the starter library whole (*Packs and sources*: shown as not installed; installing it asks what to do with
  starter assets of the same id: the creator's own assets stay, changed starter assets are replaced only if chosen); the editor
  says so once. The asset-by-asset update of older starter versions is gone, and `assets/starter_history.ron` starts again from
  today's set (it knows the versions shipped from 0.41.0 on).
- **Script functions removed** (deprecated since the SRD rules; `script_api::REMOVED` names the replacement in the script check
  and in the game's error line): `set_skill(skill, level)` (use `set_proficient(skill, on)`), `cure(effect)` and
  `cure(target, effect)` (`remove_condition(target, condition)`), `has_effect(effect)` (`has_condition(condition)`),
  `heal_npc(name, amount)` (`heal_character(target, amount)`) and `set_frame(target, frame)` (`set_state(target, state)`).
- **Actions removed:** *Give skill points* and *Add mana* (they did nothing since the SRD rules) and *Set frame*. Removing them
  shifts the index of every action after them; the example's and the starter library's maps and structures were written again.
- **Frame offsets of props are gone:** a prop shows its states only (`PropDef.states`, *Set state*, a lock's *To state*).
  Gone: a container's `open_frame`, the lock's `OnUnlock::Open { frame }`, the placed thing's `frame` (`EntityInstance.frame`
  and the save's `EntityState.frame`); the example's and the starter's chests lost their `open_frame: 0`.
- **Figures:** the kit's files of the nine playable races (the humans', dwarves', elves', gnomes', half-elves', halflings',
  tieflings' and dragonborn's bodies, `kit_<outfit>_<race>_<build>`, their hair, beards, headwear and tailed cloaks) are gone from
  the starter library and the example; a project's own definition naming one must name the new base-mesh pieces
  (`human_m_<outfit>`, `dwarf_m_<outfit>`, `elf_f_hair_<style>`…); the model ids and the cast keep theirs. The half-orcs are
  `half_orc` / `half_orc_f` (a saved half-orc keeps the old orc figure until made again). The plate takes no clothing colour
  any more, and hair, beards and helmets look different, with a hair colour mask. Details under *The nine playable races from
  base meshes* and *Plate armour, hair, beards and the helmet made with Meshy*.
- **Figures, the old builds:** the bone-scaled builds of the playable bodies (`hero_slim`, `heroine_sturdy`…), the orcs' builds
  (`orc_slim` … `orc_f_muscular`) with their outfits and cloaks, and the kit's cloaks nobody wore (`kit_cloak_medium_slim_m`…) are
  gone: a project, a race or a save game that names one no longer finds that figure (choose the race's body again). Details
  under *The old figures leave*.
- **Interiors look different:** a map lit *Indoors* draws its near walls low and is lit by its windows and lamps; the *Door* and
  *Front Door* are models now. Maps left *Always bright*, *Outdoor* or *Dark* look as before. Details under *Interiors*.
- **Graphics cards:** the game and the editor need a driver that offers wgpu's downlevel limits with storage
  buffers in the vertex stage (any Vulkan or Metal driver). WebGL 2's least was enough before.
- **Windows needs a Vulkan driver; DirectX 12 is gone:** the game, exported Windows games and the editor draw with
  Vulkan only on Windows (Metal on macOS, Vulkan on Linux as before). A Windows PC whose driver has DirectX 12 but no
  Vulkan (an old or a basic driver, a virtual machine without 3D acceleration) gets the message that a graphics driver
  with Vulkan is needed instead of starting. No OpenGL fallback on any system any more. Details under *Desktop only*.
- **No export for the browser:** games can no longer be exported as a web game (the Publishing page's *Web*, `publish
  web`, `cargo xtask-web` and the `export_web` example are gone); creators use the desktop exports instead (the Linux
  folder, AppImage and Flatpak, the Windows zip, the macOS app), on itch.io as downloads.
- **Renamed:** the environment variables `RUSTPG2D_*` are `RUSTPG_*` (`RUSTPG_AUTOPLAY`,
  `RUSTPG_STUDIO_SCRIPT`, `RUSTPG_LIBRARY`, `RUSTPG_EDITOR_CONFIG`, `RUSTPG_SETTINGS_DIR`, `RUSTPG_MUTE`…:
  the old names are not read any more), the binaries and packages are `rustpg-editor`, `rustpg-game`…
  and `rustpg-X.Y.Z.*`, the Flatpak and the games' application ids end in `rustpg`, new project
  files and packs get the extensions `.rpgproject` and `.rpgpack`, the default folder for new
  projects is `~/rustpg` (the example's copy is made again there, `~/rustpg2d` stays as it is), the agent
  server's MCP name is `rustpg` and its resources `rustpg://…`.
- **Gamepads are gone** (mouse and keyboard only): the settings' `pad` (the player's buttons) and
  `pad_style` (*Options › Gameplay › Button style*) are ignored in an older `settings.ron` and not
  written again; autoplay's `pad` and `padhold` commands and the `status` fields `pad=`, `device=`
  and `pad_style=` are gone; the hint token `{pad:BUTTON}` is no token any more. No script
  function, event or plugin parameter named a gamepad; `{key:ACTION}` says the action's key as
  before.
- **The library's `dwarf_merchant` is gone** (character and model): a project that took it keeps
  its own copy; taking a dwarf trader from the library now means `dwarf`, whose name, description
  and shop are the trader's (it was a plain villager).
- **The old drawing is gone**, and with it `RUSTPG2D_3D=0`,
  the developer variables `RUSTPG2D_MODEL_DEBUG`, `RUSTPG2D_3D_SUN` and `RUSTPG2D_3D_LAMPS`, the
  pictures of poses at the view's density in an atlas of pages (`status` `pose_px=` is gone,
  `models=` counts live poses and pictures: `live/pictures/drawn r/total/dropped d`; `RUSTPG2D_PERF`
  says `made=` instead of `renders=` and a `poses` line instead of `atlas`) and the sheared ground
  shadows of props drawn as pictures and of still models: the sun's shadow map casts every shadow.
- **The project setting *Memory for drawn figures (MB)*** (`model_atlas_mb` in
  `project.ron`) is gone: figures are live meshes and keep no pictures. A `project.ron` that names
  it still loads (the field is ignored) and loses it when saved.
- **The fixed sun's place:** maps inside and maps whose sun stands still have the fixed sun high in the
  west-south-west (compass 257°, 57° up: `status` `sun=inside@257/57`), the direction the old
  pictures laid their shadows in.
- **Water looks different** (0.41): a material drawn as water no longer shows its picture, its animation frames
  or its drift in the world (the map screen and the minimap still draw it as before); its rim and shore fade are
  not drawn either (the depth does what they did). Every project, map and save still loads.
- **The world looks different:** lit from the sun of the hour instead of the fixed light,
  shadows cast by everything instead of the sheared pictures' shadows; pictures of figures have no
  ground shadow of their own any more (the scene's sun casts it); `model_check` no longer warns
  about the old draws' size (the scene draws a mesh whole).

## 0.38.0-alpha.1 — 2026-12-04

### Game
- **Corpses that are looted:** a defeated character stays where it fell, lying in its *die*
  clip's last frame (a figure without one: its standing pose on its side), and holds its loot (its
  loot table rolled once, everything it wore and carried) instead of scattering it on the ground.
  The pointer frames a corpse that still holds something; E or a right-click opens its loot window
  (*Take all*, item by item, as a chest's), and what it still wears shows on it. A corpse goes when
  the player leaves its map or after 90 minutes of game time; what it still holds then lies on the
  ground, and such left-behind loot goes a day of game time later, except quest items. Items the
  player dropped or a creator placed stay as before. Corpses, their contents and the time they have
  left are saved. A knocked-out foe, a downed companion and a summoned creature leave none.
- **Project settings** *Corpses lie for* (minutes, 90; 0 = no corpses: the loot falls to the ground
  at once) and *Loot on the ground lasts* (hours, 24; 0 = it stays) on the *World* page; an item's
  *Quest item* keeps it on the ground until taken.
- **Events and scripts:** a character's trigger *Looted* (its definition's or the placed one's)
  runs when the hero closes its corpse's loot window having taken something; `corpses()` lists the
  corpses on the map (uids) and `loot_left(uid)` says what one still holds (script API 0.38).
- **Testing:** `status` prints `corpses=` (name, uid, tile, items held, minutes left, `:open`) and
  `ground_loot=` (left-behind loot with the hours it has left, `stays` for quest items).
- **Example and starter library:** giant rats may hold cheese or a coin, the wolf spider of the
  mine's depths coins, rope and silver ore; the wolf pelt (the elven herbalist's quest) is a quest
  item.
- **Plugins bind their own keys:** a plugin lists keys beside its parameters (`keys` in its
  `plugin.ron`: a name, the label players read, a default key with Ctrl / Shift / Alt, the script
  function it calls, where it counts: walking around, also in fights, also with a window open, and
  whether it calls once per press or every frame while held). Players find them in Options ›
  Controls under the plugin's name, rebind (with modifiers), clear and reset them like the game's
  own keys, saved with the other controls; a key used twice where both count shows orange with
  what else it does, on both rows. Keyboard only.
- **Plugin keys for creators:** the *Scripts & plugins* page shows each plugin's keys; the project
  gives one another default or turns it off (script word `plugins key ID NAME KEY|none|off|-`), and
  the project check names defaults that clash with the game's keys or another plugin's. A plugin
  HUD element can hide while a flag is set (`hide_flag`).
- **Scripts:** `plugin_key_down(name)` (a plugin's key held where it counts) and
  `plugin_key_label(name)` (what it is called now: "N", "Alt+Q"); `quest_log()` (the active
  quests, newest first, with their titles and current goals) (script API 0.38).
- **Starter library and example:** the *Minimap* plugin (1.2) binds N itself (its key hides the
  minimap with the flag `minimap_hidden`); the new *Quest glance* plugin shows the active quests and
  their goals at the left of the screen while O is held. The example has both.
- **Testing:** `status` prints `plugin_keys=` (each plugin key, its key now, how often it called,
  its clashes, `*` while held) and `plugin_keys_at=` (exploring, fight, window or none).

- **World maps and travel** (part 1 of 4): a **world map** joins the game's maps into a land: a
  picture of the region with its **places** (a map and the spawn point travellers arrive at each)
  and the **routes** between them, each a line through points with its time (hours or days), its
  terrain and what it needs (a flag, an item, the words said when it is missing). Walking into a
  **World exit** zone, the action **Open world map** or a script opens the **travel screen** on
  parchment: the known places and the routes in red ink (closed ones dashed, with the reason), a
  place picked with the arrow keys or a click, travelled to with E, *Travel* or a second click; Esc
  leaves, the hero beside the exit. The **journey** plays for a few seconds (a key skips it) while
  the clock moves on by the route's hours; with food and water on the party eats and drinks from its
  bag at each midnight on the road, the forced march counts the hours walked, and a route in days is
  walked 8 hours a day with a camp's long rest each night. Then the place's map is entered. Places
  can be unknown until the party enters their map or a script makes them known. A game saved during
  a journey loads into it and finishes it.
- **Scripts:** `open_world_map(world)` / `open_world_map(world, place)`, `travel_to(world, place)`,
  `know_place(world, place)`, `knows_place(world, place)`, `world_place()` (script API 0.38).
- **Testing:** `status` prints `travel=`, `journey=`, `world_place=` and `places=`; the autoplay
  command `travelclick PLACE|travel|close`.
- **Encounters and events on the way** (world maps, part 2 of 4): a route (or its terrain) has an
  **encounter table** like an encounter zone's (monsters, how many, a difficulty) and a chance per
  so many hours of the way (per day, per six hours…), rolled stretch by stretch with the game's
  seeded dice. An encounter stops the journey and puts the party on the terrain's **battle map**
  (named on the world map per terrain, with an empty one for every other terrain) with the monsters
  in its foes zone, and the fight starts. Won, the bodies can be looted and the battle map's **World
  exit** zone takes the journey on from where it stopped (the clock on by the hours walked and the
  fight's time); stepping into it while monsters stand, or getting away in the fight, **flees** back
  to the place the journey started from, the hours walked counted again. The arrival on the battle
  map is autosaved before the fight: loaded, the fight starts again and the journey can be
  finished. A route's **events** happen at a share of the way, after so many hours or by chance,
  run a common event or a script function (with conditions, once or every journey); the journey
  waits on the travel screen while their dialogs and questions are open (no saving meanwhile).
- **Scripts:** `journey_to()`, `journey_delay(hours)`, `journey_turn_back()`,
  `journey_detour(place)` / `journey_detour(place, hours)` (script API 0.38): an event on the way
  delays the journey (the travel screen says "Delayed: 3 hours"), turns it back or ends it at
  another place, which becomes known.
- **Testing:** `journey=` says `delay=`, `back`, what stopped it (`stop=event:ID`, `stop=encounter
  fight=MAP:difficulty:budget[monsters]`, `clear` once won), the chances rolled (`rolls=`) and the
  events that ran (`ran=`); `road_encounters=` and the autoplay command `encounters
  always|never|rolled` force or forbid encounters.
- **Mounts and vehicles** (world maps, part 3 of 4): **vehicles** (a horse, a cart, a boat, a
  ship) carry the party on journeys and live only on world maps, with a picture for the travel
  screen and no 3D model. A vehicle has a kind (land, river, sea or one of the creator's own), a
  speed (the route's time divided by it), seats, a load, a price, its own encounter table beside or
  instead of the route's, and an optional upkeep. Routes say which kinds travel them (a road: on
  foot and land; a river; a sea lane), so a place may be reached only by ship ("Only by ship: you
  have no way to go there."). The party **owns** vehicles (bought from a shop's ware, given by the
  actions *Give vehicle* / *Take vehicle* or a script), each waiting where it was left and drawn
  there on the travel screen; places sell **passage** or **hire** for a fare per hour of the
  route. The travel screen lists the ways to the place picked (on foot, yours, hire, passage) with
  their hours and cost (Tab or a click picks one); the party's mark is the vehicle's picture on
  the way. **Upkeep** (a rule on the *Rules* page, off by default): a vehicle's money and items a
  day, paid for each day of a journey and, if it says so, each day it waits; a day that can't be
  paid is owed and the next journey with it waits until it is. Saves of parts 1 and 2 load.
- **Scripts:** `give_vehicle(vehicle)`, `give_vehicle(vehicle, world, place)`,
  `take_vehicle(vehicle)`, `has_vehicle(vehicle)`, `vehicles()`, `vehicle_place(vehicle)`,
  `journey_vehicle()` (script API 0.38).
- **Testing:** `vehicles=` (the party's vehicles and where they wait, upkeep owed) and `upkeep=`;
  `travel=` says the ways (`ways=`, `way=`, `cost=`), `journey=` the vehicle and what was paid;
  autoplay `travelclick way:ID` picks a way.

### Editor and content
- **Round ground:** the Terrain tool paints **circles** (dragged from the middle) and **ellipses**
  (from the middle to a corner), filled or as a **ring** as wide as the brush (a path round a lake,
  a sand shore), snapping to tiles with *On tiles* or **Ctrl** held; its outline shows before the
  button is let go. **Smooth** is a stroke that rounds painted edges under the brush (stair-steps
  and corners become curves, a long straight edge stays). Each shape and stroke is one step of the
  history. Agents: `paint_ground` takes `ellipses`, `rings` and `smooth`; the commands
  `map.circle`, `map.ellipse` and `map.smooth`; script words `mapground … circle|ellipse|smooth
  [ring]` and `mapdrag … ctrl`.
- **A material's edge can be Round:** a hard edge like *Straight*, drawn along the painted shape
  smoothed, so a round plaza or a curved paved path doesn't show the 8 px cells' steps. No material
  of the starter library changed (the soft ones are round already).
- **Round zones:** a zone's *Shape* may be *Round*, the circle or ellipse in its rectangle (the
  Zones panel's *Round*, `add_zone` `round`, `map.zone … round`, the script word `mapzone KIND
  round`): entered and left at its round edge, spawners and encounters place their characters
  inside it, a fishing spot fishes only its round water (its fish shadows stay in it), an ambience
  fades from its edge. Map files keep their format (the shape is written only for round zones).
- **Example:** the village's pond is a round pond in a sand ring, its fishing spot a round zone;
  the forest's wolf hollow is a round clearing among the trees with a round encounter zone. The
  manual's pictures of the pond, the map screen and the forest's fights are taken again.

- **World maps** are definitions of their own (the Project browser's *World* group, an ordinary
  form: picture, size, places, routes; a preview on the form comes with part 4), the Zones tool has
  the **World exit** zone, the event sheet the action *Open world map*. The project check says
  places on maps or spawn points that don't exist, routes to places the world map doesn't have,
  world exits to world maps or places that don't exist and a world map nothing opens; a map reached
  only by travel is no longer said to be unreachable. The World view draws a world exit's routes
  as ways of their own (red, *world exit*). Agents: `fields`, `def_template` and
  `upsert_def` with the kind `world_map`, `add_zone` with `world_exit`.
- **Example:** the **Emberbrook region** (a world map drawn by `scripts/art/world_map.py` in ink on
  parchment): the village, the Whisperwood, the old mine (known once the party has been there) and
  the new **harbour of Saltmere**, reached only by the six-hour coast road; a road sign at the
  village's edge and one on the harbour's road open it.
- **World maps' encounters and events** in the form (*Encounters* and *Events* on a route, the
  section *Terrains and their battle maps*), followed by renames; the project check says a terrain
  without a battle map, a battle map without the party's spawn point or the monsters' zone (a
  warning when it is small, far from the spawn point or has no World exit), a route with monsters
  and nowhere to fight them, an event that runs nothing or a script function the project lacks. A
  battle map's World exit names no world map (`add_zone` takes `{"WorldExit": {"world": "",
  "place": ""}}`). The World view draws a way from a world exit to the battle map of a route that
  meets monsters.
- **Example:** the coast road to Saltmere meets outlaws, wolves or giant rats (25 % a day, *Easy*
  for the party), fought on the new battle map **The Wayside** (a stretch of road between a meadow
  and the beach, a way out at each end); halfway down the road a **storm** comes in from the sea
  (`scripts/roads.rhai`, once a game): waiting it out costs three hours, the trail inland ends in
  **the Wilds**, a new place of the world map (unknown until then, with a forest track from the
  village).
- **Vehicles** are definitions of their own (the Project browser's *World* group, *Vehicles*) and
  library assets (with their picture's sheet); routes have *Who travels it*, places *Passage and
  hire sold here*, shop wares a *Vehicle*, the Rules page *Upkeep of vehicles*. The project check
  says passage on a route that isn't there or doesn't leave the place, passage no route from the
  place takes, a vehicle without a picture, speed or kind, and wares and passages naming vehicles
  that don't exist. The agent server's `def_template vehicles` explains them.
- **Example:** the village hires out a **horse** (the coast road in four hours), Finn the fisher
  sells a **rowing boat** (the new **brook** route to the harbour), and Saltmere's **ship** sails to
  **Gull Isle** (a new map out at sea, reached only by ship: Maren the herb woman and the last
  captain's chest); the ship's own table (outlaws and rats) is fought on the new battle map **Ship
  deck**. The vehicles' pictures (`scripts/art/world_vehicles.py`) and the island on the region's
  picture are drawn in the world map's ink; the vehicles are in the starter library.
- **A world map's tab is its picture** (world maps, part 4 of 4): the places and routes are drawn
  on it, the wheel zooms and a drag moves it. *Add place* puts a place where the picture is
  clicked; places and the selected route's points are dragged (one step of the history each);
  *Draw route* runs from a place through the points clicked to another place; a double click on
  the selected route adds a point, the right button takes one away; **Del** removes the selection
  (a place with its routes). Where routes lie together (the coast road and the brook) a second
  click picks the next; the Outliner beside the picture lists every place and route, and below it
  the selected one's form (the world map's own form with nothing selected: name, picture,
  terrains). A place's id changes with its routes and passages, refused while a World exit, an
  action or a script names it. The project check also says a place off the picture, two places on
  one spot, a route with only one end, an id used twice and a place no route reaches that nothing
  names. The World view shows each world map as a card with its places, the way from each place to
  the map it leads to and each World exit's way to its place (a double click on a place opens its
  map). Agents: `edit_world_map` (places, routes and points added, moved, renamed and removed, a
  field set); the commands `world.place_add`, `world.route_add`, `world.point_move`…; the
  editor's script words `worldmap`, `worldclick`, `worlddrag` and `worldplace`. F1 on the tab
  opens the manual's *Drawing a world map*.
- **Example:** the coast road's first stretch out of the village runs west of the brook instead of
  on it, so the two routes are told apart on the picture.

### Fixes
- **Lit windows fade with their house:** at night, when the hero stood in a doorway (or behind a
  house) and the house turned see-through to show them, its lit window panes stayed at about half
  their light, bright squares on a house one could see through. A pane is now lit as strongly as
  its house is drawn (the windows' glow times the house's fade); the pool of light on the ground in
  front of it stays, as the light is still on inside.
- **A lit window is drawn once:** its pane was painted in the world and again over the night's
  light map, so where the night wasn't black (dusk, moonlight) its light counted twice and a
  half-lit or faded pane came out brighter than meant. The world now only marks where the pane is,
  and the light pass alone draws it: lit windows at dusk look slightly dimmer, at full night and
  on a whole house they are as before.
- **A shop's item description stays above its help line:** with a skin whose frame is thicker
  than the plain panel's (the example's leather), the second line of a selected item's
  description ran over the help line at the window's bottom. The footer is as much taller as the
  frame is thicker, the description takes the lines that fit above the help line, and one that
  goes on ends in "...".
- **Editor: a new zone's step in the History** is named after its kind: *Add a trigger zone* (was
  *Add a zone zone*), *Add an ambience zone*, *Add an encounter zone*, *Add a map transition
  zone*, *Add a fishing spot*.
- **Ground textures up to 1024 px:** a ground material made from a picture file (*New from a
  file*, `defs.make material file:…`) refused pictures over 256 × 256 px, though the game draws
  textures up to 1024 × 1024 (the example's painted ground is 1024 px); it takes them now, and
  the manual says 1024.
- **The clock in every language:** the clock's line top right ("Day 08:37") read "08:37 日目"
  in Japanese and "第 08:37 天" in Chinese (as if it were a day's number); it reads "昼 08:37" and
  "白天 08:37" now. At night ("Night 22:10") it stayed English in every language; the nine
  built-in languages translate it now.
- **Sending to the library replaces only what was named:** *Send to library* and the agent
  server's `library_send` sent what an asset needs along and, with *Replace* / `replace: true`,
  over the library's own versions of it too: sending a character that drops coins put the
  project's coin (with its story trigger and script function) in place of the library's. What an
  asset needs that the library has already now stays as the library has it (new dependencies are
  still added; the report names what was kept); `library_send`'s `replace_dependencies: true`
  sends those as the project has them too.
- **More of a game in its translations:** a shop's title (*Tilda's Wares*) and what enabled
  plugins' scripts show players (`say`, `choice`, `text`, windows' lines) were missing from the
  translation templates, and a shop's title was always shown as written; both are collected and
  shown translated now. The starter library's **Calendar** plugin (1.1) shows its weekdays and
  seasons in the player's language. The example's German has them (*Mondtag, Frühling 1*,
  *Tildas Waren*, the Quest glance's *Aufträge*).
- **The manual's picture of an aimed Fireball** is taken again (the forest's new clearing). A
  thin yellow frame by the minimap in an earlier retake was the game framing a pine under the
  desktop's own mouse pointer, which rested over the game's window during the scripted run: the
  script that takes the manual's game pictures now draws them off screen.
- **The pointer over the HUD stays on the HUD:** the world under the HUD took the pointer: over
  the minimap (a big pine behind it), the hero's panel, the clock, a plugin's text, the action bar
  or the buttons in the corner it framed what lay beneath, a click or right-click there walked
  the hero to it or used it, and in a fight the pointer moved the turn's cursor there and a click
  walked or attacked through the minimap, the turn order or the fight log. Every part of the HUD
  (the hero's panel and the companions' rows, the clock, the plugins' and scripts' elements, the
  shown timers, the action bar and the buttons beside it, a fight's turn order, log and bar,
  toasts, captions) now keeps the pointer where it really is drawn: nothing in the world is
  framed or reached under it, and a click just beside it works as before. Nothing is framed
  under the pause menu, and in a fight the exploring frame (yellow on a chest, red on a foe) is
  gone: the turn's cursor with its target's panel is the fight's own mark (`status`: `marked=hud`
  over the HUD).
- **Shop buttons say what they do in every language:** in German the sell buttons lost their
  word where the price was long ("Verkaufen 2 KM" in one row, "2 GM 5 SM" in the next). Each list's
  buttons are now as wide as the widest of them needs (up to what leaves the item's name room),
  with one font size for the column, and say "Kaufen" / "Verkaufen" in every row; only a price too
  wide even then shows the prices alone, in all rows of that list at once (the help line says what
  a click does). "More below" ends at the list's edge in every language.
- **The village's intro plays once:** a game started with a cut-scene instead of the map's *Map
  enter* triggers (the timeline's *Play from here*, `--cutscene`) played the start map's intro when
  the hero came back to it, through a door or from the world map. Those triggers that run *once*
  now count as run at such a start.
- **Dear things are sold at their price:** a merchant's offer for an item worth more than some
  430,000 gp (at the usual half of its price) came out far too low, as the sum ran past what the
  game counted in; prices are worked out in a wider number and stop at the most it holds.
- **Walking by click at a low frame rate:** at about 20 frames a second or fewer, the hero sent
  somewhere with a click could step past a point of the way and back without end, and never got
  there (also onto a map's outermost tiles). A point of the way now counts as reached within one
  step.
- **One autosave after a fight on the way:** winning an encounter on a journey showed "Autosaved"
  twice, the game saved at the fight's end and again a moment later when the way was clear. It
  saves once, with the way clear.
- **The travel screen's help line waits for an event on the way:** "E / Esc or click: skip to the
  end" showed beside an event's dialog (the coast road's storm), where those keys answer the
  dialog; the line is hidden while the event runs.
- **Editor: a flag field no longer reads as "in use":** beside a flag, variable or script function
  field the button listing the project's names said "21 in use", which beside an empty field (a
  route's *Needs › Flag*) read as if that empty name were used 21 times; it says *Pick from 21*.
- **Editor: the World view is readable again:** a world map's card lies first, beside the start map
  (also after *Tidy*), and the lines from its places to their maps and from the World exits to it
  show only while the card or their map is under the pointer, or their place or way is picked; they
  no longer cross the whole view.
- **Saltmere's harbourmaster is a harbourmaster:** the example's harbourmaster used the `dwarf`
  definition (a dwarf "from the mountain halls"); it has a definition of its own, *Harbourmaster*
  (a human villager), also in the starter library.

### Breaking
- **Loot doesn't lie on the ground at once any more:** a defeated character's loot stays in its
  corpse, and loot left on the ground (also a knocked-out foe's, and all loot of a project with
  *Corpses lie for* 0) goes after a day of game time unless *Loot on the ground lasts* is 0.
  Older saves load (they hold no corpses; piles already on the ground stay).
- **The minimap's key is the Minimap plugin's:** the engine's own *Minimap (show / hide)* action is
  gone (0.37 added it because plugins couldn't bind keys). A player's own key for it in the
  settings (`keys: {"minimap": …}`) is forgotten (N again, now under *Minimap* in Options ›
  Controls), a save with the minimap hidden shows it again (the flag `minimap_hidden` keeps it
  from now on), and a project keeping the Minimap plugin of 0.37 (1.1, without a key) has no key
  for it: update the plugin from the asset library (*Update to 1.2*).

## 0.37.0-alpha.1 — 2026-12-03

### Engine
- **3D models' vertex colours are drawn:** a model's glTF vertex colours (`COLOR_0`) are read and
  multiplied into its colours wherever it is drawn (characters and the pieces they wear, held,
  carried and lying items, item icons, the editor's pictures of models). A shade baked into the
  vertices in Blender, or a model painted by its vertices, now shows in the game; a model without
  them looks as before (none in the starter library or the example had any), and colour features
  still swap the texture's colours under them.

### Editor
- **Placeholders said plainly:** the Library tab shows the word *Placeholder* beside every starter
  asset whose look is a stand-in until a later release (the voxel figures, their pieces and the
  races' bodies, held and worn items, the 3D and the small painted props, the item, spell and
  status icons, the portraits, the effects and the example's pixel title logo: 2,246 of its 2,808
  assets), and in an asset's close look; *Tag* › *placeholder* lists them. The marks are the
  starter pack's tag `placeholder`: a pack's manifest can carry tags of single assets now
  (`asset_tags`), which the starter pack takes from its folder's `editor/meta.ron` (the Library
  tab's tags, given in repository mode). The starter pack's description says the same. A library
  filled by an earlier editor shows the marks once it takes the starter library's update.
- **Generate art talks to Meshy's API v2** (Meshy's v1 stops working on 2027-03-15): the same
  pictures, models, rigs and animations for the same credits; textures are painted by Meshy 7, and
  a refused request says Meshy's own reason (too many tasks at once, a parameter it doesn't know).
- **Animations from Meshy's API v2 play upright:** its animation files turn the skeleton's parent
  by a quarter where the rigged model's file doesn't; a clip file whose skeleton hangs under a
  parent resting another way than the model's now moves the figure as the file has it.

### Game
- **The interface in the new look:** the game draws its texts with smooth fonts built into it, all
  under the SIL Open Font License 1.1 (their licences in exported games' `rustpg2d-LICENSE.txt`):
  **Alegreya Sans** for windows and menus (its Medium weight for the HUD), **Alegreya** for
  dialogs, **Cinzel** for the title, **EB Garamond** for numbers (the HUD's hit points, damage
  numbers: a new font role, *Numbers*), **IM FELL English Italic** for the maps' lettering as
  before, and **Noto Serif CJK** JP and SC cut to the game's own texts. They draw the game's own
  texts in all nine of its languages without a project font (Polish, Russian, Japanese and Chinese
  needed one), each sharp at any size. A project's fonts come first, as before; ProggyClean, the
  pixel font, is the last resort. `scripts/fonts/build.py` makes them from the official downloads.
- **Interface size** (Options › Graphics): the windows, menus, dialog box and HUD are drawn at a
  scale of their own, apart from the world's view. *Auto* (the default) follows the window: 100 %
  at 1280 x 720, 150 % at 1920 x 1080, 300 % at 3840 x 2160, down to 60 % in a small window, so
  the interface keeps its size against the world; or 75 % to 400 %, at most what keeps the
  character window on screen (Options show both then). Texts stay sharp at every size (they are
  rasterized at the size they are drawn). `status` prints `interface=`.
- **The Leather skin**, the example's: windows of dark tooled leather in iron with brass rivets,
  bronze-framed buttons, a warm selection glow, a plate for the speaker's name, a lighter section
  frame for the inventory's two sides; the parchment of maps and journal as its paper. Painted with
  Meshy (two pictures, 12 credits) and cut into its parts by `scripts/art/ui/leather_skin.py`.
  (Library content: the skin `leather`, the sheets `ui_leather` and `ui_leather_parts`.)
- **Layouts for the new fonts:** stat lines (the character window, a companion's) in two columns,
  label and value, in every language; menu rows taller, with room for the line under a label, and
  fewer of them in a low window; the character creator's buttons above its hint line; shop filter
  tabs as wide as their labels; labels, option values and the fight's turn order get smaller before
  they are cut.
- **The figure kit's people and creatures, finer:** every voxel figure, piece and creature of the
  starter library and the example is built at twice the grain (two voxels to each of the old ones,
  at the same size on screen) and smoothed, with round limbs and heads, hands with a thumb, hems,
  raised belts and framed buckles, and faces with eyes set in their whites, brows, a nose and a
  mouth; hats sit on the round head (the straw hat's brim, the baker's band and top, the wizard's
  cone), the helmet is a shell with an eye slit. The shade of folds and hollows (under the arms,
  between the legs, under a hat's brim) is baked into the models' vertex colours, under the flat
  colours, so colour features and worn equipment work as before; the brows take the hair colour.
  The signatures stay large enough to read: the goblin's big yellow eyes and long ears, the
  half-orc's tusks, a dragonborn's snout and horns. Every figure of the kit now **falls when
  defeated** (`die`): the knees give and it falls on its back, made for each build so it lies on the
  ground; a figure with a tail (tiefling, dragonborn, kobold, fiend, imp) falls onto its face, as
  the tail has no bones; the four-legged creatures fall onto their side. A hero, villager or goblin
  costs about 2.5 times the vertices of before (the hero with clothes and hair 20,015 instead of
  7,826). (Library content: the kit's models in the starter library and the example; the files
  grew from 44 to 86 MB in the library and from 34 to 65 MB in the example.)
- **Sweeping with the broom:** characters at the activity *Sweep* no longer stand idle with the
  broom in hand. The figure kit's people have a `sweep` clip: both hands on the shaft, the broom
  slanted to the ground in front and a little to the side, the body leaning into it, strokes that
  carry the broom's head across the ground and back every 0.9 seconds, the dust coming off where
  the stroke ends.
  It is built for each build (medium, dwarf, small, large; men and women), so the broom's head
  stays on the ground for a halfling as for a half-orc. In the example the miller and Ida sweep
  in the village in the morning. (Library content: `models/kit_clips.glb` and the figures' 3D
  models in the starter library and the example.)
- **Activity clips keep the beat of their effects:** a character's 3D model plays its activity's
  clip on the same clock as the activity's strokes, sounds and particles (each worker's own beat,
  so neighbours still don't strike together). A clip as long as the stroke (sweeping 0.9 s,
  hammering 1.1 s, hoeing, chopping and mining 1.5 s) starts when the particles are thrown; other
  clips only start at another moment than before.
- **Death animations:** a defeated character whose 3D model has a **die** clip falls in it, in
  the way it faced, then its body fades away; it is out of the fight, the foes and the tiles it
  stood on from the moment it is defeated (nobody targets a falling body), and a fight waits for
  the fall before its next AI move or its end, at most 1.5 seconds (a longer clip plays on while
  the fight goes on; not with autoplay's `turn fast`). Knocked-out, unconscious, prone and downed
  figures, and monsters down at 0 HP (a troll regenerating), fall the same way and lie in the
  clip's last frame until they get up. A defeated hero falls before the game-over screen (at most
  2.5 seconds). Trees in front of a falling body turn see-through as for the living. A model
  without a die clip is as before: the white burst, lying as its standing pose on its side. A save made while a body falls loads it as defeated.
  `status` prints `bodies=` (who falls or lies). The editor offers **Die** among a 3D model's
  animations (*+ Animation*, the character workshop's preview, `char anim die`) and matches clips
  named `dying…`, `death`, `dead` or `die` on import.
- **Maps drawn in ink on parchment:** the map screen (M) and the minimap are a drawing made from
  what the map holds, north up and seen from straight above, instead of the game's own picture
  (whose isometric buildings stood on a top-down ground). The ground by its kind: water with an
  inked shore, lines following it and wave strokes, its lines running on under a bridge's planks;
  roads between two lines; paving dotted; fields ruled; floors, rugs, sand and rock; the darkness
  round a room or a chasm left blank with its edge drawn as a wall. The props as symbols:
  buildings outlined with the roof hatched along the ridge, walls, fences, doors with their swing,
  furniture, and trees, conifers, bushes, rocks, wells, signs, landmarks, graves, towers, windmills,
  campfires, stalls and caves; a dense wood is thinned. Shores and roads follow the painted ground's
  cells, so they curve as painted. The map screen has the map's title in a cartouche, a compass
  rose, the player as a red pin, the active quests as red flags with their titles, the doors and
  ways out named after where they lead ("The Copper Kettle" under its house, "to Whisperwood" with
  an arrow at the edge), placed so they don't cover each other (one without room shows under the
  pointer); the mouse wheel zooms at the pointer (it scrolled before; dragging and the arrow keys
  scroll); the + key zooms in on every keyboard layout and in the editor's Play tab (only = and the
  numeric pad's + did); the map opens whole and as large as it fits, its names small (they grow with the zoom) and kept off the roofs. The fog of war is blank parchment with a soft, smoky
  inked edge. Zoom, drag, Center and the keys are as before (zoom goes up to 48 px a tile).
- **The minimap** is the same drawing, simplified for its size, in a frame of paper; a small map
  (a room) fills it instead of sitting small in its middle. **N hides and shows it** (the
  *Minimap* action of Options › Controls; kept in the save). `status` prints `minimap=shown|hidden|none`.
- **The journal on parchment:** the journal (J) is a sheet of the same parchment, written in the same
  inks and lettering: its title and its pages' names along the top (the open one in red ink,
  underlined; a click on a name switches), no buttons. The **bestiary** shows each creature as an
  **ink sketch** in a frame, drawn by the game from its own 3D model the first time its page opens
  (its pose rendered larger, an animal from its side with its wings and tail in view, an upright
  figure three quarters from the front, then outlined, its overlapping parts lined and its shadows
  hatched, in ink only), beside a ruled table of its numbers (armour class, hit points, speed,
  challenge, size, defeated), its abilities in a ruled row, its attacks with their damage types,
  traits and drops below. The creature is **whole inside its frame**, wings, tails and held weapons
  too (a giant rat used to be drawn far outside it, over the numbers), fitted by what its pose draws
  and never more than five times the size the game draws it. *Quests* (objectives in ruled boxes,
  ticked or crossed), *Dialogs* (the player's answers in red ink), *People* (each friend's portrait
  framed, the hearts in red ink) and *Rolls* (ruled lines, failures in red) take the same paper; the
  keys, the mouse, scrolling and the hint line are as before. The window is a little larger
  (840 x 540). `status` prints `journal=` (the open page and what it shows).
- **Map lettering:** the names on maps are lettered in a font of their own (the *Map lettering*
  role of the project's fonts); without one, in **IM FELL English Italic** by Igino Marini (SIL
  Open Font License 1.1), built into the game. Exported games carry its licence in
  `rustpg2d-LICENSE.txt`.

- **The smooth renderer:** the world is drawn as the look study's variant A, without a pixel grid at
  any size. Figures, props, buildings and items on the ground are rendered at the density the view
  draws them at (in steps of the square root of two), twice as fine each way and filtered down,
  without the dark outline, lit by a warm key light from the north-west over a sky and ground
  ambient and darker where they meet the ground; their textures load in full colour, with
  mipmaps. Sprites, pictures and the ground are filtered smoothly; ground shadows are stronger and
  soft at their edges (still models, trees drawn as pictures, the figures' own); a light colour
  grade and a slight vignette go over the world before the HUD. The voxel figures, props, icons
  and effects are drawn as what they are, smoothly scaled (placeholders until their art comes).
- **The ground** in the new look: each material at its own density (*Texture pixels per world
  pixel*: the new painted ground has 4), textures of up to 1024 x 1024, sampled filtered with
  mipmaps; its repetition broken up (a shifted, mirrored copy blended in by large-scale noise and a
  slow change of brightness); wide soft edges where materials meet, about half a tile, wandering
  with noise; water and other materials with a rim get a firmer edge, a band of the rim's colour
  outside it and shallows inside; floors with straight edges keep them.
- **The view follows the window:** a tile is 96 x 48 pixels in a window 720 high and 144 x 72 at
  1080, growing with the window up to 1440 (the art's detail); taller windows show more of the
  world, up to half again as much at 2160, before the picture grows again; wide windows show more
  at their sides. Options › Graphics › **View size** (*Closer*, *Normal*, *Wider*) replaces the zoom.

### Editor and content
- **Skins:** a **Section** picture (a panel inside a window: the inventory's two sides in the
  character window; empty = the window frame), and a picture's **Pixel size** may be a fraction
  (0.2 draws a painted 1024 px frame small and smooth; whole numbers stay crisp for pixel art).
- **Fonts:** the role **Numbers** on the *Look & feel* page (empty = the HUD's font when the project
  has one, else the built-in EB Garamond). The starter library's Japanese and Simplified Chinese
  fonts are **Noto Serif CJK** (smooth, cut to JIS X 0208 and GB 2312: 2.1 MB each) instead of
  Fusion Pixel's (5.1 MB each); Fusion Pixel's Korean and Traditional Chinese forms stay. The
  example no longer has the monogram font (the built-in fonts draw it).
- **What things are on the map:** a prop's **On the map** (tree, conifer, bush, rock, well, sign,
  landmark, grave, tower, windmill, campfire, stall, cave, building, wall, fence, furniture, door,
  bridge or none) and a ground material's **On the map** (plain, water, road, paving, field, floor,
  rug, sand, rock, void, bridge). Both start as *Auto*, which decides from what the definition
  already says (a building, a door, a wall block, a fence piece, something cut with an axe or
  mined, a bush, furniture; water that moves, ground that can't be walked, a floor along the
  cells), so a project of before draws a sensible map without edits. The starter library's and the
  example's props and materials say what they are where *Auto* can't know.
- **The UI skin's map look** (*Maps on parchment*): the paper (a seamless picture, or plain paper
  of a colour), the ink, the red ink and the map symbols (a sprite sheet's frames in a fixed order);
  every part left empty is the game's own. The starter library's *Wood* and *Stone* skins bring a
  parchment (`map_paper`) and a sheet of drawn symbols (`map_symbols`); the example uses them.
- The *Minimap* plugin (1.1) says so in its description.
- **The world's art in the new look** (starter library and example): the painted art made for
  0.37 (954 Meshy credits in three passes) replaces the old pictures.
  - **Ground:** every material of the starter library is a seamless painted texture of 1024 x 1024
    at 4 texture pixels a world pixel (`texels: 4`; the plaza, carpet and rug smaller patterns);
    water, swamp water, waterfall pool, lava, the canal and the dungeon's water are four animated
    frames of 512 x 512 (the canal and the dungeon's water were still pictures). Water's rim is a
    band of wet earth (the swamp's and the waterfall pool's their own) instead of a pale sand line.
    New materials **Leaf litter** (the brown forest floor, for under trees and beside paths: the
    example's forest has it in 9,788 cells by the look study's rule) and **Forge flagstones** (a
    dark, sooty indoor floor: the example's smithy).
  - **Buildings:** painted wall, roof, base course, chimney, door and window pictures at 8 pixels a
    world pixel, a sheet each in `sprites/buildings/` (plaster, fieldstone, ashlar, brick, blue
    plaster, timber frame; clay tiles, slate, thatch; plank, arched and violet doors; casement,
    stone, stained, shop, oval and flower-box windows); unused yet and there for buildings of your
    own: a shingle roof, a brick chimney, barn and double doors, a leaded window. Every building of
    the library without a base gets a stone base course 9 px high, but the brick ones. Their
    pictures in the editor's lists are rendered anew.
  - **Interiors:** the wall blocks (plaster panel, plaster, timber frame with its crosses and
    braces, grey and light ashlar, stone, brick, dungeon, rough rock, pillar, chained wall, hedge,
    the shop, oval and flower-box window blocks) as painted faces at 8 pixels a world pixel in
    `sprites/interiors/`; the room and front doors, the rugs and carpet runners painted; the four
    windows put on walls (day, dusk and night) are painted pictures on a thin board instead of voxel
    models. A **Wooden jetty** (flat) stands in the village pond, its cells of planks under it.
  - **Nature:** trees, bushes, rocks and plants (39 props, 36 of them painted anew) at 8 pixels a
    world pixel, as tall (trees) or as large on the ground (rocks, plants) as before; the lily pads
    a picture of their own. The other pictures of the earlier Meshy batch (ore veins and their mined
    states, rubble, pillars, bones and skulls, barrels, sacks, signs, graves, the scarecrow, the
    snowman, the treasure…: 33 props) come from their full-quality originals at 8 pixels a world
    pixel instead of 2, the same pictures, sharper.
  - The new pictures are 256-colour PNGs where that keeps them within 38 dB of the painted file
    (libimagequant with dithering; four textures that would lose more stay lossless): the starter
    library grows from 122 to 174 MB (it would have grown to 238 MB) and the example from 87 to
    123 MB. The example takes about 0.85 s longer to start and some 750 MB more memory (a debug
    build), and the first sight of the village's buildings costs a frame of more than a second.
- **Four demo figures** (starter library and example): the look study's Meshy figures as demo
  assets, the look the voxel placeholders will be replaced by. `demo_guard` (walk, idle, attack,
  `attack_thrust`, `idle_spear`, hurt, die), `demo_villager` (walk, idle, a jab, hurt, die, sit),
  `demo_troll` (walk, idle, a smash, hurt,
  `roar`, die; twice a person's height) and `demo_rat` (unrigged, on the four-legged rig template,
  its joints fitted to the rat). Each person is its figure (texture at
  1024 px, JPEG; about 1.1 MB) and a file of its clips only (about 180 KB: the 4 MB of every Meshy
  clip file was the figure again), made by `scripts/art/meshy_figures.py`. In the example the Town
  Guard (with his spear) and Grumbold, the cave troll of the old mine, are placed with them (each a
  look of its own on the map: their definitions stay the kit's), every giant rat is the rat, and the
  village woman is a new character: **Mother Sorrel**, an old herb woman who picks toadstools by
  the mine path in Whisperwood and gives a stranger one Herbal Remedy (the library's *Herb Woman*,
  `herb_woman`; her words are on the placed character). Worn equipment doesn't show on them and
  they have no colour features.
- The **four-legged rig template** (`rig_quadruped`) has a **Die** clip: the legs give and the
  animal rolls onto its side (`scripts/art/rigs/templates.py`); the template maps it, the library's
  animals don't yet (only the demo rat falls).

- Buildings' wall, roof and opening pictures are packed with a border of four pixels (the tiled
  ones continue from their other side), so walls show no seams when filtered. Sprite sheets'
  **Scale** goes up to 8x (the new look's painted pictures). The editor's map view renders poses at
  its zoom's density too.
- Autoplay: `window W H` asks for a window of that size; `status` `view=` adds `view_size=` (the
  player's view size and the screen in pixels) and `pose_px=` (the poses' density).

### Documentation
- **What is a placeholder, said plainly:** the README (a section *The look, and its placeholders*)
  and the manual (the asset library's new section *Placeholders*, and the chapters on characters,
  the database and publishing) say which of the starter library's assets are stand-ins (the
  characters, creatures and people, held and worn items, many props, the item, spell and status
  icons, the effects and the example's pixel title logo), that a later release replaces them, how
  a creator replaces them today (their own 3D models and pictures, *Generate art*, packs) and what
  the licences of art put into a game must allow. Texts that still spoke of the pixel look, of
  realistic figures beside a chibi cast or of a 40 MB library are gone.
- **The pictures in the new look:** the README's banner (now in the game's own fonts), the game's
  24 pictures and the editor's 27 taken again with the shot scripts (`scripts/studio/manual-shots`);
  the bestiary's picture has a script of its own, and `game.sh`'s `#set` adds a field a save lacks.

### Fixes
- **The tests keep to their own folders again:** with cargo 1.100 (the toolchain since
  2026-12-02) `cargo test` wrote the editor's settings, working copies and an asset library into
  the real per-user folders of whoever ran it: the engine told a test binary by its `deps` folder,
  where cargo no longer puts them. It is told by cargo's new place too, and a test fails when
  cargo moves them again. Games and the editor were never affected.
- **No pointer highlight during a cut-scene:** while a cut-scene plays, the tile or thing under
  the pointer is no longer framed (the example's opening framed every tile and prop its camera
  passed over), and neither are a planned path's dots or the click's ring. It comes back when
  the scene ends.
- **Cancel works when the window is closed:** after the window's close button, *Cancel* in
  *Exit the game?* goes back to the game. The question came back at once, every frame (the
  press of the close button was never forgotten).

### Breaking
- **The built-in font** is no longer ProggyClean for a project without fonts: its texts are drawn in
  the new built-in fonts (other widths: a custom layout of a script's window may need room), and
  the example's monogram font is gone. A skin picture's `scale` is a number with a fraction now
  (older files load: `2` reads as 2.0). The starter library's `fusion_pixel_ja` and
  `fusion_pixel_zh_hans` fonts are gone (`noto_serif_cjk_jp` and `noto_serif_cjk_sc` replace
  them); a project's own copies stay.
- **The pixel look is gone** (the user's decision for 0.37): there is no setting or switch to draw
  the world as before. The project's pixel **scale** (`project.ron`'s `scale`) is gone: the view's
  scale follows the window; an older `project.ron` still loads (the field is ignored). The
  player's **zoom** (`settings.ron`'s `zoom`) is replaced by the view size: an older settings file
  loads with the normal view.
- **Ground materials:** the *Crisp* edge and its **edge pixel** are gone; *Crisp* in an older
  definition is read as *Soft* (now a wide fade), `edge_pixel` is ignored. Every material draws its
  edges soft unless it is *Straight*.
- **Model textures** are no longer reduced to 32 colours when they load or are imported: colour
  features match exact shades, so a model with colour features needs a texture of few colours
  (the figure kit's are); the model check warns when it has more than 64. The pose atlas is 128 MB
  by default (pages of 2048), and a project's `model_atlas_mb` is taken between 32 and 512.
- **The game's picture of the map is gone:** every project's map screen and minimap are drawn on
  parchment now, with the game's own paper, inks, symbols and lettering where its skin has none.
  The journal too: its old look (the skin's panel, buttons and window text colours) is gone.
  There is no setting to keep the old look (the user's choice for 0.37: compatibility is not kept
  where it costs design or time). Projects, maps and save games of 0.36 still load unchanged: the
  new fields have defaults (*Auto*, empty), the minimap's hidden state is new in the save.
- **The starter library's world art** (and the example's): the sheets `painted_walls`,
  `painted_openings`, `painted_large` (the old wall, roof and opening pictures) and `biomes` are
  gone with their files; buildings and wall blocks name the new sheets (`wall_*`, `roof_*`,
  `door_*`, `window_*`, `base_stone`, `chimney_stone`, `block_*`). Sheets that kept their ids have
  other sizes: the nature and earlier Meshy pictures (`<prop>_painted`: frames and *Scale* 8 instead
  of 2), `doors`, `front_door` (8), the rugs and carpet runners (4). Every material's texture is
  1024 x 1024 (`texels: 4`); `canal` and `dungeon_water` have four frames. The windows' twelve
  models (`window_*_3d`) are other files. A project's own copies stay as they are; taking the
  library's update brings the new ones.
- **The starter library's giant rats** (*Giant Rat*, *Giant Rat (Diseased)*) use the demo model
  `demo_rat` instead of the kit's `giant_rat` (which stays, for the badger, the weasel and the
  wererat); a project that took them keeps its own until it takes the library's update.

### Maintenance
- **A thread that drew gives its graphics device back:** gfx kept a thread's context for good;
  now the context of a thread that has ended is freed by the next thread that sets up drawing (not
  while the thread ends: wgpu's own per-thread state may be gone by then), the main thread's stays
  as it was. For the tests: the editor's unit tests peak at 5.1 GB instead of 5.4 GB with four at
  once; most of that is the example's models, which a few tests load at the same time.
- **egui 0.38:** the editor runs on eframe / egui 0.38 (was 0.37), egui_dock 0.23 (was 0.22) and
  egui_kittest 0.38 (was 0.37). wgpu (30), winit (0.30) and glow (0.17) stay: egui-wgpu 0.38 uses
  the same ones, so the engine's drawing and the game are unchanged. egui's new default spacing
  between rows (4 pixels instead of 3) makes the editor's lists and forms a little taller; its
  kept screens were taken anew. Code in the Help tab's manual has egui's new code look (rounded,
  with room beside it).
- **Tests and the smoke run, tightened:** the same 1,002 tests and the same smoke checks in about a
  third of the time. The fifteen engine tests that start a game (doors, counters, cover, the
  bestiary, bad data…) are one test binary, `play` (`cargo test -p rustpg2d-engine --test play
  doors` runs one), linked once; each still runs in a process of its own, four at a time. On
  Vulkan's software renderer, as in CI, they took 478 s and take 149 s: they draw at 640 x 360
  where no picture of a size of their own is compared, the door, cover and wares tests play one
  game and load a save for each place, and they wait for what they wait for instead of a fixed
  number of frames. The command test (`every_command`) reads each file of its snapshots once
  while it is unchanged (8.7 to 3.7 s). The smoke run's game built by an agent plays in a window
  of 640 x 360 (93 to 31 s on the software renderer) and two of its game runs are joined (title
  and clean exit; map and clock): 159 to 89 s. The tests no longer leave a folder per run in the
  temporary folder (the project file tests reuse one, `rustpg2d_pf_work`), and the game tests'
  scratch copies of the example are under cargo's `target/tmp` (on disk, not in memory).
- **Kept pictures compared closely:** the game's `house.png` allowed 3 % of its pixels to differ,
  which let a picture from before the HUD's new look pass; it is compared by parts now (the whole
  picture, the hero's panel, the clock, the action and corner buttons 0.5 % each, the hero 1 %, the
  minimap 5 %), and that old picture fails (2.9 % whole, 22 to 45 % on the HUD's parts). The
  editor's screens with the engine's drawing allow 0.1 % (was 1.5 %; a stale item tab, 0.21 % off,
  passed), the items' cards 1.0 %, the map canvas 0.5 % (was 3 %). Measured on the NVIDIA card
  (byte for byte) and on lavapipe in Arch's and Ubuntu 24.04's containers (at most 0.58 % on the
  items' cards, 2.3 % on the house's minimap, 0.08 % on the house as a whole).

## 0.36.2-alpha.1 — 2026-12-01

### Editor
- **Slow scripts are named:** a play-test (the Play tab, *Own window*, a game started with `--dev`)
  times every call of a script function. When a third call of a function takes more than 4 ms (or one call a whole frame), *Script
  errors* lists it, once per function, as `calling NAME(): slow, 3 calls took more than 4 ms …` with what to
  do about it (less work in one call, or the work spread over several); a click opens its script.
  A hook or a parallel event runs every frame, and a frame has 16.6 ms for everything: a slow one
  made a slow game with no hint why. With `RUSTPG2D_PERF=1` the game also prints the functions
  that took the most time about once a second (`[perf] scripts …`). Players' games time nothing.

- **Windows go onto walls by themselves:** a window placed with a click on a wall piece's tile, or
  on the floor tile in front of it, goes on the wall's face in the middle of that piece, facing
  south on a north wall, turned to face east on a west wall (no aiming at the floor's first 8 px
  any more); **R** picks the wall at a room's corner, and with a placed window selected moves it
  to the other wall of its corner. The agent tool `place_objects` puts windows on walls the same
  way.
- **The Build tool's *Doors › A window*** puts the chosen window on the clicked wall piece's face
  (turned on a west wall) instead of swapping the piece for a painted one; a right-click takes it
  off again. One step of the history each.
- **Shorter ways to the common jobs**, found by doing ten of them in a new game and counting the
  clicks (the roadmap's *Easier*):
  - **A house in a new game:** the Build tool's *House* (and *Roof*) refused a project without a
    building of its own and said to make a prop first. *Built like* now lists the asset library's
    houses: a click takes one into the project as the look (one step to undo) and the drag builds.
  - **Lists:** an empty list that is folded (a shop's stock, a loot table, a container's contents)
    has its *+ Add* on its row, as a missing group's has, and an entry just added opens with its
    fields: a shop's first item is three clicks fewer. A new loot line starts at 100 % (at 0 % it
    never dropped), and the character's *Loot* card says its chance as typed (50 % was "5000 %").
  - **A placed thing's own** container, lock, shop, loot, look or equipment starts as its
    definition's when added: a chest given contents of its own kept no slots and no state to open
    to, so its lid no longer opened.
  - **Two maps joined:** after the first side of a transition, the other map's Zones tool is ready
    with *Transition* picked.
  - **The hero's class:** the player's character's tab says, under its empty *Class* and on its
    *Rules* card, that the player's class comes from the character creator or a *Set class* action:
    a class set in the hero's form does nothing for the player.
  - **The map's Inspector offers the asset library** in its pickers as a definition's form does (a
    *Set class* action's class, a *Learn spell*'s spell come along when picked): before, it did so
    only after some definition's tab had been shown.
  - The quest designer no longer shows a check made before a change beside the quest as it is
    ("It Nothing starts it" beside "Given by Tilda").

- **Agents' writes are quick on big projects:** the project check a write tool returns (and
  *Problems* and `project_info` use) is run again only when something it reads changed: the
  settings, the files the definitions name, the start map's spawn point, the maps there are, the
  translations and plugins offered. What comes back is the same as before. `place_entity` on the
  stress project (`scripts/perf/stress.py`, 500 calls one by one, medians): 18.4 ms a call on an
  empty 200 x 200 map, now 8.2; 26.5 ms on the start map with 3,500 things, now 16.5 (the check's
  part 11.6 ms, now 1.5). A second *Check the project* is 10 ms quicker too.
- **Clean up unused files looks through the project beside the window:** the window says it is
  looking until the list is there (on the stress project that look held the window for 41 to 54 ms;
  opening the window now takes 2 ms).
- **Where the hero's class comes from, said where it matters:** the player character's tab (under
  its empty *Class*) and its *Rules* card say whether its Race, Class, Level and Stat block make the
  hero (the character creator off: with what is taken and what is ignored for the hero) or the
  creator does (on); the *Hero & party* page says the same with *Open the player's character*.
  With the creator off, the project check warns when the player character has no Class or no
  Stat block (the hero then starts as a plain level 1 character). The event sheet's *Equip item* names the hand
  ("takes the dagger in the left hand").

### Game
- **Windows light up by themselves at night:** every window of a building prop (one of its
  *Openings* with a sill) on a map that gets dark glows warm from inside as the world
  darkens (from dusk, fully from 21:00, dark again after midnight: fading from 23:30 to 0:30; always on a *Dark* map): the pane shows its
  picture's clear glass turned to lamplight (stained glass in its own colours) with its frame dark
  against it, untouched by the darkness wherever it is seen (what stands in front of it covers
  it), and a pool of warm light falls on the ground in front of it, out from the wall by the window's height, so it lights the ground more than its own wall (not where a house hides
  that ground: a far wall's window doesn't light its own roof). Where each
  window is comes from the opening itself (its wall, place, size and sill) and how the building
  stands and is turned, so nothing is placed by hand any more. The building's *Windows lit at
  night* (on by default, the field `lit_windows`) keeps an empty house dark. The editor's map view
  shows it with *Light* on. The hand-placed *Window glow* lights are gone from the example's
  village and from the six house structures of the example and the starter library (the prop
  stays in the library for older projects).
- **Two weapons: a light weapon in the left hand.** A light melee weapon (a dagger, a shortsword, a
  handaxe…) goes into the *Left hand* slot: dragged there in the character window, or with Shift
  and Enter / U / a double-click / a right-click (*Hold in the left hand*; gamepad LT + A). A
  longsword or a hand crossbow is refused with the reason, a two-handed weapon and the left hand's
  weapon put each other away, a shield and a second weapon take each other's place. The same for
  companions in their window and for characters by their definition's equipment (the character
  workshop offers light weapons for the left hand), so an enemy can fight with two daggers.
- The fight's **off-hand attack** as the SRD has it: a bonus action after the Attack action with
  two light weapons, no ability modifier on its damage unless negative (the fighting style
  *Two-Weapon Fighting* adds it), the left hand's weapon's own +N, a thrown light weapon thrown
  instead (picked up again into the left hand). Characters the AI plays use it. The left hand's
  weapon gives no armor class; *Dueling* now needs the other hand free of weapons for party
  members too.
- The figure holds a weapon in each hand; out of fights the second one hangs at the right hip.
  Autoplay: `turn offhand NAME [strike|throw]`, `turn specs` lists the bonus attacks (`:offhand`),
  `held=` shows `@hipL` for the sheathed second weapon.
- **Events and scripts put a weapon into the left hand:** *Equip item* has a *Slot* (empty = the
  item's own) and `equip(target, item, slot)` takes one (`"offhand"`, `"ring2"`, as `unequip()`
  names them); a slot that doesn't take the item puts nothing on and the log says why ("The
  Greataxe needs both hands"). A character given a two-handed weapon this way puts away what its
  left hand held.
- **The hero from the player character when the creator is off:** the game editor decides. A new
  game without the character creator makes the hero from the player character's form, and the hero
  is an ordinary SRD character from then on: its race (or the race of its look's body) with the
  race's traits, speed, darkvision, languages and resistances; its class (with its subclass and
  choices; the picks `cantrips` and `spells` are spells it knows) and level; of its stat block the
  ability scores (final: no racial increases on top), the hit points as the starting maximum (levels
  add the hit die and CON to it; kept in saves), speed, darkvision and senses, proficiencies, the
  languages it names, resistances, immunities, vulnerabilities and condition immunities; its
  equipment (not the class's starting equipment). The levels whose choices the form doesn't make
  wait for the level-up window. Armor class comes from the gear and class as for any hero; the
  stat block's AC, attacks, challenge, actions and spellcasting stay unused. With the creator on
  nothing changes.

### Art
- The starter library's **Merchant** trades (apples and potions, as *Merchant (female)* does): a
  new character made *as one of the asset library* from it was a merchant who sold nothing.
- **Windows put on walls:** the starter library's *Window*, *Leaded window*, *Stained-glass window*
  and *Shuttered window* (each also *on a west wall*) are 3D props that lie on a wall piece's face,
  so whatever the wall is made of shows all round them; placed as scenery with one click on the
  wall piece's tile, they snap to its foot and are drawn with it, behind whoever walks in front
  (built by `scripts/art/props/windows.py`). The example's interiors (the tavern and its upper
  floor, the bakery, the apothecary, the shop, the houses and cottages, the farmhouse, the mill,
  the smithy, the stone house, the chapel) and the library's room structures have them on the
  room's plain wall instead of the wall pieces with a window painted in, whose wall showed as a
  patch of another texture.
- **Windows by the hour:** the four windows are one prop each, turned to face east for a west wall
  (the *on a west wall* forms are gone; none of the example's windows used them); their glass is
  clear by day, deep blue at dusk (18:00 to 21:00) and dark at night (21:00 to 6:00), and by day and at dusk a soft light falls into the room in front of them. The
  example's interiors with windows are lit *Outdoor* now (night darkness 90 %, see *Dark rooms at night*), so the hour shows
  indoors; their hearths and ovens light them at night, and candle stands stand where a room had
  no light of its own (the house, the apothecary, the shop, the cottages, the mill, the tavern and
  its guest rooms). The nine older wall pieces with a window
  painted in are gone from the example and the starter library (nothing used them; projects that
  have them keep their own).
- **Dark rooms at night:** the example's interiors get really dark at night (night darkness 90 %
  instead of 50 %, the chapel too, which is lit *Outdoor* now like the other rooms with windows:
  daylight by day, its candles and torches at night), and every room has lights where people live
  and work: candle stands by the doors, the beds and the tables, wall torches in the tavern, the
  smithy, the mill, the apothecary, the bakery, the shop, the chapel and the inn's hall, the
  hearths, ovens, fireplaces and the forge as before. Corners far from a light are nearly dark.
- **The wall torch hangs on walls:** like the windows it is put on a wall piece's face with one
  click (snapping to the wall, turned to face east on a west wall: `place_objects`, the map view),
  and goes down with a wall that is cut down in front of the hero (its light stays). Its 3D model
  lies with its back on the wall's face (`scripts/art/props/wall_torch.py` moves the model files;
  the prop's footprint is 32 x 12 on the 32 px grid, its light a little in front of the wall). The
  mine's torches and the library's *Dungeon room (torches)* hang on their walls the same way.
- **Tilda's counter is shorter:** it stops two tiles short of the shop's west wall, so she isn't
  boxed in behind it (the way round leads behind the counter); her wares sit on the rest of it,
  none in front of her, and trading across the counter works as before.
- **Rooms nearly black at night:** the example's 14 interiors have a near-black *Night colour*
  (`#05050a`, the faintest cool tint) instead of the village's moonlight, so a room's corners
  that no lamp reaches are nearly black at night, not dark blue; by day and at dusk they look as
  before. A candle stand stands before Tilda's counter now: where customers stand no light reached.

### Engine
- **A game lets go of the 3D models of maps left behind:** every model and item model stayed
  loaded for the game's life (and loading reads all of them beside the frame), so a game's memory
  grew with its definitions. Once the loaded models hold more than 192 MB, entering a map lets go
  of those neither it nor the map before shows, and from then on a map's models are read when it is
  entered (at the black point of its fade; the map before keeps its own). A model's texture is no
  longer held twice. The example toured through its 19 maps: 1,045 to 1,059 MB resident before,
  675 to 736 MB after the first map change; the stress project 1,264 to 1,283 MB before, 907 to
  937 after. With `RUSTPG2D_PERF=1` the game says what it let go (`[perf] let_go …`), what its
  pictures and models hold (`[perf] held …`) and its memory on entering each map, with what the
  system swapped out (`swap_mb=`); `RUSTPG2D_MODELS_MB=N` sets the budget for a run.
- **A night colour per map:** a map lit *Outdoor* has a *Night colour* (`MapLighting.night_color`,
  in its *Light and weather* settings as a colour well, and the agents' `set_map_settings`): what
  its unlit places turn to at midnight with the darkness at 100 %. Not set, it is the moonlit blue
  every map had (the same numbers, nothing written into the map file), so maps of before look and
  load as they did. The game's light, the map view's *Light*, the title screen's map and the
  light stealth measures at the hero all come from the one ambient function: in a near-black room
  the hero is less visible than under moonlight, never more (the shop's door 0.64 to 0.54).
- **Prop states by the clock:** a prop state's *By the clock (from, to)* (`PropState.hours`)
  shows it while the game's clock is in those hours, for every placed copy and every piece of
  scenery of the prop, without events (20 to 6 runs over midnight; out of all hours the first
  state). A state set by an event or a script wins until the prop is set back to its first state.
  Nothing new is saved; older files load as they are. Such a prop stays scenery when placed, and
  the map view shows the states of the hour its *Light and darkness* is set to.
- **Big maps update faster:** characters walking no longer look at every entity of the map to
  see what is in their way (the occupancy lists who stands near each block of tiles), and the
  clock no longer searches the map's placed entities for each entity every frame (an index by
  uid). The stress project (200 x 200 tiles, 3,508 entities, release build) updates in 1.2 ms a
  frame instead of 7.0 ms, its frames take 2.4 ms instead of 8.8 (NVIDIA) and 3.6 instead of 9.9
  (the integrated GPU); the same game plays out the same way (seeded runs' status lines equal).
- **Games start in a fifth of a second:** the game reads the 3D models its first map shows (its
  characters with what they wear and hold, its props in every state, the items lying on it, its
  scenery, the player) side by side on the processor's cores before it starts, and the rest
  beside the frame while it plays (two threads; the web game a few milliseconds a frame); anything
  asked for before it arrived is read when it is asked for, so nothing looks or plays different.
  Pictures and ground textures are decoded side by side, the sounds beside the models. The example
  is made in 0.2 s instead of 1.7 s (release, NVIDIA; its first frame at 0.46 s instead of 1.96 s;
  a debug build on lavapipe 0.28 s instead of 2.7 s), the stress project of 3,508 entities in 0.3
  s instead of 2.2 s, and a project with more assets than its first map shows doesn't start
  slower. Entering a map reads what it shows that hasn't arrived yet, side by side. A missing or
  broken model file is said once (`[models] ID: …`) and the figure is drawn as the mannequin, as
  before. The editor reads every model of a project side by side when it opens it (2.2 s to 0.85
  s in a debug build), and its Play tab shares the items' models with it too (they were read again
  for every play-test). Only the main thread makes textures: workers hand over finished pictures
  and models.
- **Poses stay drawn:** a pose of a 3D character keeps only the part of its frame it draws on in
  the atlas (about half the room for a person), so a village's cast fits: on the example's village
  4 of the 8 pages are used and no page is cleared in 20 s, where every page was full and cleared
  again and again (the idle animation plays 80 frames per look and facing, sitting up to 128); 2
  to 11 new poses are drawn a second instead of 30 to 56. On the stress project's map 2,077 poses
  fit where 696 did (3 pages cleared in 20 s instead of 45). The pictures are the same but for
  single pixels where a figure drawn scaled samples exactly between two of its pixels.
- **Saving, photos and map changes no longer hold up a frame:** a save game's file and its
  thumbnail, and photo mode's pictures, are encoded and written beside the game by a thread of
  their own, in the order they were made (the game only makes the save and reads the screen); a
  game closed right after a save waits for it, and a save is still never half written (killed
  while saving, the old file or the new one is there). The next map is read, and its walking
  grids made, while the screen fades out; the painted ground's blocked tiles are found a chunk at
  a time and its chunks' textures copied a row at a time; a minimap's picture of a big map is
  drawn a few rows a frame after the change (it shows once it is whole, during the fade-in). On
  the example (release build, a quiet machine): the change from the forest to the Wilds (1,024 x
  1,024 tiles) held one frame for 139 to 152 ms, now 17.4; a quick save's frame took 14 to 16 ms,
  now 3; a photo's 64 to 66 ms, now 2.2 (the first read-back of the screen, about 10 ms, moved
  into making the game). The same game plays out the same way,
  and saves are the same files. The web game does the same work at once (it has no threads). How
  threads are used, and what they are not used for, is in `Documentation/architecture.md` (*Work
  beside the frame*).

### Fixes
- **Renames follow every id:** renaming a quest, an achievement, a spell, a skill, a race, a sound,
  an item or a map renames it too where *Quest* actions and conditions, *Unlock achievement*,
  *Learn spell*, *Knows spell*, *Carry prop*, a move route's *Sound* step, a buff's skill (an
  effect given by *Apply effect*, a weapon, a touch, a trap or a spell), class features, racial
  traits and magic items (spells always prepared, a *Spell* action, advantage on a skill, a spell's
  damage bonus), a subrace's race, the camp item and a schedule stop's map name it. Those fifteen
  places kept the old id. What a library asset brings with it is as before.
- **A turned bed is lain on along it:** furniture with a 3D model placed turned a quarter was used
  as if it weren't: the sleeper lay across a turned bed, at the unturned bed's spot. The use spot and
  the way its user looks (a bed's head side, a chair's front) turn with it, for the hero and for
  characters on their schedules. Autoplay's `pose=` says where the user is and looks
  (`lie#12@330,180:left`).
- **Someone lying keeps their tint:** a character lying in a bed whose model has no sleeping clip
  was drawn in plain white: invisible, flashing from a hit or faded, it lay there solid.
- **Undoing *Add to the project* takes its files away:** the pictures and models a library asset
  copied into the project's folders, and the script functions it added to `scripts/library.rhai`,
  go with the undo and come back with a redo; before, they stayed for *Clean up unused files* to
  find.
- **The Problems list writes `~`** for the home folder in what it found (and the forms' marks of a
  problem), as the status line does.
- **The Library tab turns a prop's 3D model** in an asset's detail, as it turns figures.
- **Tilda's shop glows at its windows again:** the two window glows of the shop stayed where they
  were when the house was moved 12 px west, so at dusk and at night the west window was left out
  of its light; they moved with it.
- **A click on the map picks what is drawn there:** a house was hit by clicks far above it (the
  height of its picture's frame counted from the click down to its footprint: the thatched cottage
  south of Tilda's shop caught every click over the shop's front, and clicks again went only
  between it and the shop), and scenery that hangs *Above everyone* (a window's glow) was picked
  behind the house it hangs on. A big thing is now hit only inside its frame, and what is drawn
  above everyone is picked first.
- *Render its pictures* (`assets.render_prop`) takes a building too: its model is built from its measurements, so it has no model file, and the command refused it as a painted prop.
- **A door drawn under the pointer is the door:** the pointer finds what is drawn where it is, the
  thing in front first: a building's door on its wall marks its doorway (`marked=door@X,Y`), and a
  right-click on it walks in (a left click walks into the doorway). Before, the pointer looked at
  the ground under the door, inside the house: a right-click on Tilda's door walked beside the
  sign in front of the shop and read it, or said "Can't get there". Nothing behind a building is
  found through its walls and roof (unless it is see-through, covering the hero or a foe), and a
  prop's 3D picture is clicked where it is drawn, not in a box guessed from its hitbox.
- **Windows at the height of the doors:** the village's houses had their windows 36 px up, their
  tops 16 px above the doors' and partly under the eaves; now their tops are level with the doors'
  (20 px up), the chapel's tall windows a little lower too, in the example and the starter
  library. A window the editor adds to a building with none to copy sits there too (24 × 24, 20 px
  up; a door 28 × 44).
- **No brown line over the white houses' doors:** the door picture's top row ran as a dark line
  over the wall above the door; the picture is see-through there now.
- Autoplay: `hoverpx X Y` and `rclickpx X Y` point at a screen pixel (what is drawn upright there).
- **A stack of nothing in a save** (a hand-edited save, or one a script left) no longer stops the
  game when the hero puts it on: it is logged and nothing happens.
- **The cut-away lowers only the walls that really hide the hero:** a wall or counter drawn as a
  block goes down to its stub when its drawn box covers the hero's figure or the room kept around
  it (about a tile: the hero's tile and the one they walk to next), no longer every block south and
  east of the hero within six tiles: behind one stretch of wall the rest of the room stands. The
  cut takes the next piece of the same straight wall with it, so it ends in a clean step, and a
  piece once down comes back up only when the hero is clearly out from behind it (no flicker while
  walking along a wall). In a fight the one whose turn it is stays in view the same way. Wares on a
  counter still follow the part of it they lie on.
- **A window goes down with its wall:** a window on a wall that is cut down in front of the hero
  was drawn on the floor in front of the stub; now it goes with its wall (not drawn while the wall
  is down, its light staying) and is back when the hero steps out, without flickering while they
  walk along the wall. The rule needs no setting: what a block holds and whose 3D model reaches
  below the block's top lies on its face and goes with it; what lies on its top (wares on a
  counter) is still drawn on the stub. The pointer doesn't find a window that is gone. A window
  placed as a prop on a wall facing south is no longer drawn behind its wall: what stands on
  something is drawn right after it.
- **A save right after loading can be loaded:** F5 (or the menu's save) while the screen fades
  after loading a save, or after *New game*, wrote a save without its map that could not be loaded
  again. It now waits for the map and is written as it is entered; *Save and exit* quits once it is.

### Testing
- **What loading takes and where a frame goes:** with `RUSTPG2D_PERF=1` (the web game:
  `?perf=1&autoplay=…`) the game says each step of starting (project read, sheets, materials,
  3D models with the ten slowest by name, buildings, item models, fonts, sounds, scripts, the map,
  entering it), the first frame, the moment every pose in view is drawn, the memory it holds and
  the pose atlas' pages; on each map change its reading, entering and first second; each save's
  steps; each fight round's time; and once a second the milliseconds a frame each part of the game
  takes (occupancy, schedules, patrols, path searches, depth sorting, new poses, drawing by kind).
  The editor says when its project is open, its first map tab drawn and its Play tab's game made.
  One fact a line, starting with `[perf]` (the manual's *Testing* chapter lists them). A frame
  over its sixtieth of a second says where its time went (`frame slow`), in the game and in the
  editor, and the editor times each line of its script and each agent's write.
- The smoke run's loading limit follows loading on demand: 6 x 600 ms (lavapipe debug 283 to
  343 ms, 2026-12-01), was 6 x 4.1 s. New tests with a game each: a save during the fade after
  loading (`save_while_loading`), `equip` into the left hand (`equip_slot`), the hero from the
  player character with the creator off and on (`hero_from_definition`).
- New tests: `the_night_colour_is_moonlight_unless_a_map_says_otherwise` and
  `a_map_without_a_night_colour_reads_moonlight_and_writes_nothing` (`render/lighting.rs`), the
  map round trip with a night colour (`roundtrip_max_size_map`), and the map view's
  `a_click_picks_what_is_drawn_there` (on a graphics adapter: the shop's glow, the shop, the
  cottage south of it).
- The manual's picture of the tavern in the evening (`game-hearth.webp`) is taken again by a script
  of its own (`scripts/studio/manual-shots/game/hearth.txt`), with the rooms' new darkness and lights.

### Maintenance
- **CLAUDE.md split:** the rules stay in it (47 KB, was 133 KB); the reference it held moved into
  `Documentation/dev/`: `editor-script.md` (every word of the editor's script and what `status`
  prints, one entry a word; the test `every_script_word_is_in_the_reference` fails when
  `run_script` learns a word it lacks), `workspace-map.md` (the crates and their modules; the test
  `the_workspace_map_names_real_files` fails when a file it names is gone) and `game-autoplay.md`
  (the game's autoplay notes; the manual's `17-testing.md` stays the complete list).
- **"The game never panics on bad data", checked:** every `unwrap` / `expect` / `panic!` of the
  runtime and the renderer read (43 outside tests: two reachable by a save, now logged; the rest
  can't fail or only by a mistake in the code), and a test (`bad_data.rs`) that spoils a copy of
  the example a different way each round (definitions removed or emptied, a model, a sheet, a
  sound, a script, a map and a translation garbled or gone, the hero's character missing) and
  plays it: every map entered, ten seconds of play, no panic.
- **Save games kept:** a quick save of 0.36.0 and of 0.36.1, played by their own games (quests,
  the bag, a fight's leftovers, a level-up), load and are written again byte for byte
  (`saves_of_the_releases_since_0_35_load`); a save of the example played for two minutes, loaded
  and saved again, is the same file but for when it was saved (`save_round_trip.rs`).
- **Tools that tripped:** `starter_history` reads the current branch and the release tags only,
  never another branch's unmerged work; the starter library's `project.ron` is in the shape the
  editor writes (saving the starter folder writes the same bytes: a test); *What's new* allows a
  release whose notes are only *Engine* or *Maintenance* (it leaves it out); the figure kit's
  build smooths only the models whose voxels (or smoothing) changed, the rest taken from the last
  build: a change to the gear rebuilds in about a minute instead of half an hour or more (`--full`
  smooths everything; `--check` still does).
- **Two slow tests share one game:** `on_top` (now also windows on cut walls) loads a save for each
  place instead of starting a game, and `counters` walks from the tavern into the shop in the same
  game: about 3 s each instead of 12 s and 10 s on an idle machine.
- **Tests that read the clock:** the map history's merging of quick edits and the drops handed
  between windows no longer depend on how fast a test runs.
- **Documented:** what to do when egui moves to a wgpu whose shader checks the engine's shaders
  don't pass (`Documentation/architecture.md` §1).
- **Fewer merge conflicts:** the places every feature touched, and where merges stopped, have a
  shape in which two branches each add a line without meeting: the game's `status` line is
  written a field a line (`runtime/status.rs`, out of `runtime/mod.rs`; the manual's description
  of it a field a line too), the editor's pages and workshops are one struct borrowed whole
  (`Pages`), their script words a table (`crates/studio/src/words.rs`), and the editor's modules
  and the window's literals are a line each, in order. Besides the call where it is shown, a new
  page with a script word now takes four lines, each in an alphabetical list of its own (`Pages`,
  the `mod` lines, `words.rs`, the script's reference), and code in its own file, instead of eight
  places, two of them one-line literals every addition rewrote. What the game and the editor print
  is unchanged, byte for byte (`Documentation/architecture.md` §8, *Where branches meet*).
- **The release's packages run on their platforms in CI:** a release pull request (or a manual
  run) now starts the Windows zip's game and editor on a Windows runner (*Windows package*), the
  signed macOS app's on a Mac runner after `codesign --verify --deep --strict` (*macOS package*),
  and the web game exported by the AppImage's editor in a headless Chrome (*Web game*), instead of
  by hand. One script for all of them and for the AppImage in *Packages*,
  `scripts/ci/package-smoke.sh`: the game's title screen and a map (`status`, a picture that is not
  one colour, a clean exit), the editor's agent server drawing a map off screen, the editor's
  window opening a map; every run has a time limit, so a window that hangs fails instead of
  holding the runner. The three new jobs are advisory; the macOS app job no longer runs its own
  informative check.
- `scripts/perf/measure.sh PROJECT OUT.md` measures a project the same way each time (loading,
  standing, walking, a fight's round, a map change with its autosave; three runs, the medians; a
  build and a renderer of choice: the GPU, the integrated GPU, lavapipe in a container), and
  `scripts/perf/stress.py WORK` makes a big game through the editor's agent server to measure (a
  200 x 200 map, a thousand characters on schedules and patrols, two thousand props, five hundred
  items, a fight of thirty). The numbers and where the time goes are in
  `Documentation/architecture.md` (§8, *Measured baselines*); the smoke run fails when loading the
  example takes clearly longer than kept there.

## 0.36.1-alpha.1 — 2026-11-30

### Editor
- **The asset library, easier to find and to take from:**
  - **Found at once:** *Assets › Asset library* (**Ctrl+L**), *From the library…* at the top of the
    Project browser (it is no longer among the game's pages there), *Add from the library…* on every
    kind's page (the Library tab opens on that kind) and *Ready-made assets* on the Overview.
  - **Filters by what a kind is about:** a spell's level, school, class, concentration and ritual;
    an item's kind (weapon, armour, magic, food, tool, money…), rarity and where it is worn; a
    character's challenge rating, type, size and whether it is hostile; what a prop does; a
    sound's sort (music, ambience, fanfare, effect); a 3D model's piece; a recipe's station. Each
    offers the values the library's assets have, with how many have each; picked together they
    must all fit. The line under them says how many are shown.
  - **Many at once:** *Tick all shown* (what the project doesn't have yet, also further down than
    the list draws) and *Untick all*; *Add N to the project* brings them with what they need as
    one step of the history, leaving what the project has already as it is. All the level 3
    spells: *Spells › Level: 3 › Tick all shown › Add*.
  - **Scripts and agents take the same filters:** the script's `library kind spell; library
    filter level 3; library tick all; library add`, and the agent tools `library_list {kind,
    filters}` (which also lists the kind's filters with their values) and `library_add {kind,
    filters}` (everything they pick).
- **Icons from models, many at once:** the command `assets.render_icons SHEET ITEM…` renders
  items' icons from their 3D models onto a sheet of their own (16 a row, at most 1024; items with
  the same model share a picture); the item workshop's *Render its icon* turns the model as the
  item lies (long things up-right, flat ones face on, the rest standing).

### Game
- **Items on the ground are 3D:** an item lying in the world (dropped, a defeated foe's loot,
  placed on a map) is drawn from its 3D model like the props around it: sorted with characters
  and props, lit by day and night, with its shadow, a quarter larger than in the hand and at
  least 10 pixels long so a ring or a coin can be seen and pointed at. How it lies follows from
  how it is held: long things (a sword, a staff, a key) lie along the ground on their widest
  side, flat ones (a shield, a book, a coin, a folded tunic) on their face, the rest stands (a
  potion, an apple, a lantern, a pair of boots); placed on a map it turns with its *Facing*. The
  editor's map view and the Place tool's ghost show the same. An item without a model keeps its
  bobbing icon.
- **A model for every item:** the starter library's items have a 3D model from the figure kit,
  built by family: potions,
  vials and bottles in their liquids' colours, poisons, scrolls, letters and books, food, coins,
  gems, rings and amulets, keys, wands, rods and staffs, bags and packs, rope and chain, lights,
  the adventuring gear (bedroll, crowbar, tent, ladder, grappling hook…), clothes and armour laid
  down folded, helmets, boots and gloves, ammunition, instruments, tool kits, herbs, ore and
  ingots, the SRD's weapons and the magic oddments; furniture items are their furniture's model,
  smaller; the mounts, vehicles and ships (bought, not carried) are small models of themselves. A
  magic version of a thing shares its model. The example's items have them too. Only what is in a
  hand or on the back is drawn on a character: a ring or a potion is not held.
- **An icon for every item:** no two different things share an inventory icon any more (the SRD's
  gear shared a handful: a bedroll, a waterskin and a crowbar were one picture, every ring
  another). The icons are rendered from the items' models, turned as they lie (a sword points
  up-right, a coin pile shows its face, a potion stands), onto new sheets by family; a +1 dagger
  shares the dagger's picture, and icons drawn by hand that only one thing had stay. The
  inventory, shops, the action bar and the Library tab show them.
- **Wares on the counters:** the sellers lay out what they sell. Tilda's counter has a lantern, a
  pack and torches, tools and seed packets, tunics and caps, scrolls and potions, a basket of
  apples; the bakery's has loaves, a basket of rolls, pies and a sack of flour; the apothecary's
  potions and vials, herbs, mushrooms and a mortar; the village's fish stall a few trout and the
  bread stall a loaf and a pie beside what their models show. The starter library has them as
  thirteen *Wares* props (scenery, built by the figure kit from the items' models; for a tavern
  too: mugs of ale, a tankard, a jug and a bottle; bread and cheese on a board, a bowl of stew and
  a trout): place one on a counter's tile and its things lie on the counter's top, drawn in front
  of the keeper and behind whoever stands at the counter; they can't be picked up, the mouse
  doesn't frame them and they don't stand in the way of walking or of talking across the counter.
- **What lies on a counter follows it:** scenery whose 3D model is raised off the ground (wares,
  things on a table) stands on the counter or the 3D prop under it. When the hero walks behind a
  counter and it is cut down to a stub, the wares lie on the stub instead of floating where its
  top was; when a stall turns see-through over the hero behind it, its wares fade with it. Nothing
  needs setting: it follows from where they are. Autoplay's `status` has `on_top=`.

### Fixes
- **The game stops with its last Play tab:** closing the Play tab (in the main window or in a
  window of its own) ends the play-test, its music and sounds with it; a Play tab only hidden
  behind another tab, or moved to another window, plays on.
- **Only props that do something are marked:** the yellow frame under the pointer shows only on
  what a click or E does something with (characters, items, and props with a use: a chest, a door,
  a bed, a sign, something to gather, a noticed trap, a counter someone keeps, a prop given a name
  or made *Interactive when placed*). Scenery and furniture without a use get no frame, a
  right-click on them walks there as on open ground, and E passes them by: the frame and E ask
  the same rule. Autoplay: `hover X Y` and the status field `marked=`.
- **The mouse reaches across a counter as E does:** the pointer on a counter's tile with someone
  with something to say behind it (the tavern's Greta, Tilda in her shop: counters placed as
  scenery, not as props) frames the keeper, and a right-click there walks to the tile in front
  and talks to them across it. Before, only the tile was framed and a right-click walked beside
  the counter and talked to no one. E across a counter and the mouse ask one rule; someone
  across a counter with nothing to say is no longer turned to by E.
- **Seen behind a market stall:** the hero standing just behind the village's bread stall (under
  its awning, behind its counter) was hidden by it, most often in a fight; the stall now turns
  see-through as other things in front of the hero do. Whether a 3D prop covers someone is
  measured on its rendered picture and the ground its model stands over, not guessed from its
  hitbox, for every prop and decoration.
- **A fight's rounds on the clock:** in a turn-based fight the world's clock stands still, however
  long a turn is thought about, and every round moves it on by six seconds (the SRD's round; the
  round the fight ends in counts whole); afterwards it runs as before. The hour and the light,
  regrowing props, crops, hunger and diseases follow it. Characters outside the fight (schedules,
  patrols), timers and spawners get the same six seconds a round instead of the real time spent
  thinking. Durations counted in rounds stay rounds. Autoplay's `status` has `clock=` to the
  second.
- **Paths with `~`:** the editor writes your home folder as `~` wherever it shows a path: the home
  screen's *Worked on lately* and *Kept in*, the Library tab, the Overview, the Publishing page's
  folder, a pack's *Share…* folder, the status line and the toasts; a field takes `~` when typed.
  (Windows keeps full paths.)
- **Opaque screenshots:** the game's scripted `shot` writes opaque pictures (a dimmed window, a
  shop or crafting, came out partly see-through); photo mode's pictures were already.
- **Toasts don't cover each other:** "Achievement unlocked", the shown timers and the other
  messages ("Game loaded", "Level 5!") share one stack at the top middle instead of being drawn at
  the same place. Autoplay's `status` has `toasts=`.
- **The example's interiors:** the starter library's *Counter* has a picture painted for its block
  (a light wooden top, a panelled front on a plinth) instead of a wall's picture whose top band
  and lower half were nearly black, so the counters of the tavern, the bakery and the apothecary
  no longer fade to black. Tilda's shop has a counter of these instead of a row of small tables
  (talking and trading across it work as before), and the tavern's hearth stands flush against
  the back wall, beside the window (which shows), with its light and its cooking where it is. The
  starter library's *Kitchen Hearth* is a 3D model instead of a painted picture, which was drawn
  for another angle and stood askew in the isometric view: its fire opening faces the room, its
  light lies at the fire, and its *out* state is the same hearth with cold ash (a model of its
  own). The *Fireplace* is a 3D model the same way (lit and out), and stands flush against its wall
  in the stone house, the farmhouse and Mira's home (and in the library's *Tavern room* structure)
  instead of a tile in front of it. *Stairs up* is a wooden flight with a handrail that rises a
  storey instead of a flat picture on the floor: in the tavern it climbs along the east wall to the
  north wall beside the hearth, and stepping onto its foot still takes the hero upstairs (the
  tavern's chest moved a few steps south to make room); *Stairs down* is a stairwell in the floor
  with a railing, walked into as before.
- **The elder reads a real book:** at his morning spot in the square the elder of the example
  holds an open 3D book in both hands in front of his chest, his head bowed over it, in every
  facing; walking and talking he carries the closed book in his right hand. The starter library's
  *Book* has a 3D model from the figure kit (a closed leather book with gilt bands, hanging from
  the hand by its top edge), and the new **Open book** (not sold anywhere) is the one to read: a
  *Reading* activity with it as its tool shows it in the hands, drawn with the figure, instead of
  the flat book that floated in front of the chest (a reader without such a tool keeps the flat
  one). The figure kit's people have a new `read` clip for it. On the ground and in its icon the open
  book lies on its covers, pages up: an item held tilted is judged flat by its own shape.

### Under the hood
- The editor and the game are built on current versions of the libraries they use (the
  graphics' maths, music decoding, the map and pack files): pictures, music, maps and saves stay
  as they were.

### Maintenance
- **Library updates:** glam 0.30 to 0.34 (the platform layer's cameras and the screen's
  projection use glam's new `camera` module, which replaced the removed `Mat4` constructors; a
  test pins the matrices they make to glam 0.30's), pollster 0.4 to 1.0, lewton 0.9 to 0.10
  (music decodes to the same samples), postcard 1.2, lz4_flex 0.14.2, zip 9.9, anyhow and the
  rest of `Cargo.lock` within their versions. Maps, definitions and saves of earlier versions
  load as before.
- Dependabot: the crates the platform layer is built on (glam, fontdue, quad-rand, image, kira)
  come in a pull request of their own when a version breaks them, wasm-bindgen's crates together;
  the routine updates stay in one.
- **CI, faster and leaner:** a pull request's required check *Build, lint, test* takes about 7
  minutes instead of about 10, and *Runtime smoke* is done 2 minutes after it instead of taking 11
  to 13 minutes of its own: a pull request costs about 9 runner minutes instead of about 22.
  - The tests run on the repository's dev profile (the dependencies optimized, from the cache)
    without debug info: about a minute instead of six (the editor's tests, the drawing tests).
  - *Runtime smoke* runs on the binaries the test job built (uploaded as an artifact) and
    compiles nothing; it compiled the editor twice, as the examples' dev-dependencies changed the
    features of a second build.
  - A merge into `master` fills `master`'s cache when it has none for its `Cargo.lock` (nothing
    else is done for it, as before): new branches, Dependabot's updates and release branches start
    warm instead of compiling every dependency (16 to 21 minutes a job).
  - A pull request that changes only documents no check reads (`ROADMAP.md`, `AGENTS.md`,
    `CLAUDE.md`, the root `README.md`, `Documentation/architecture.md`, the issue and pull request
    templates) reports the checks as passed without running them (`scripts/ci/needed.sh`).

## 0.36.0-alpha.1 — 2026-11-30

### Editor
The editor is new: it is built on a new foundation (wgpu, egui), and the game is drawn into its
tabs by the engine itself, so what you see is what players see.

- **The window**
  - **Tabs and panels:** tabs that can be arranged, a Project browser with fixed groups (the game's
    pages first, then the world, objects, characters, items, rules, story, art and sound), a
    status bar and the Overview. Where the panels are and how large is kept for the next start;
    *View › Reset layout* puts it back.
  - **Windows of their own:** a tab dragged out of the window, or *Move to a new window* in its
    menu, becomes a window: a map on one screen, the game on the other. Closed, it comes back;
    the windows are kept with the layout. A tab let go over another window joins the group under
    the pointer, and an asset dragged from the Project browser or the Library tab can be dropped
    on a field or a map in another window: carried over it, the field or the map under the
    pointer there lights up green when it takes it, red when not, as in the main window.
  - **Layouts:** each project keeps its own arrangement; the *Window* menu has *Standard*, *Maps*,
    *Writing* and *Wide*, and yours saved under a name. Breadcrumbs under the menu bar say where
    the document in front is, each part a link. A tab can be pinned (*Pin*; *Close others* leaves
    it). The menu bar puts the menus it has no room for into *More*.
  - **The Overview** lists the documents last worked on and your notes; the home screen shows a
    picture of each project's start map.
  - **Dragging into fields:** an asset dragged from the Project browser onto a form's field of its
    kind names it; another kind is refused. A place that takes drops takes only what it accepts,
    and leaves the rest to the place that does (a definition dragged onto a map was lost).
  - **A start screen and projects in one window:** without a project the editor starts with *A new
    game*, *Open a project* and the projects you worked on lately, also when an `example_project`
    folder lies beside it (as in the Windows download). *The example game* opens your own copy of
    the example. The Overview's *Another project* opens a different project in the same window.
  - **A new game starts with the basics:** ground to paint, a hero, a few props and items from the
    asset library and grass on its first map, so Play works at once. Untick it on the start
    screen for an empty project. The game keeps the name you typed. *A new game* also asks what
    the 0.35 wizard asked: whether players make their own character, the hero's sex (a female
    hero is the heroine) and the first map's size (40 x 30 tiles at first). The home screen leads
    to the manual, what is new and the asset library, and says which starter library the editor has.
  - **What runs beside the editor** shows in the status bar while it runs (an export, a pack read
    or installed, art being generated, the project file written); a click shows its page.
  - **Go to anything** (Ctrl+P) and the **command palette** (Ctrl+Shift+P): every menu entry is
    also a command, shown with its shortcut as you have it. The *Map* menu keeps the map's own
    commands (open, new, resize, events graph, close, settings, link) and puts the ones that work
    on what stands on it into submenus: *Place*, *Ground*, *Selection*, *Routes*, *Build*,
    *Structure* and *Outliner*.
  - **One undo history** over maps and definitions (the *History* panel). It names what a form
    changed (*Small red-roofed cottage: Ridge*, *Game settings: It starts on*, *elder: Facing*,
    *guard: an event added (When it is defeated)*); typing a name letter by letter is still one
    step. What one action changes in two places (a built house with its prop, two linked maps)
    is undone and redone together.
  - **Back and forward:** the documents you looked at, with the arrows at the left of the menu
    bar, Alt+Left / Alt+Right or the mouse's side buttons; a closed tab opens again.
  - **Toasts** at the bottom right say what a command or a big change did, with *Undo* while it is
    the latest step; refusals are in red.
  - **Edit › Preferences…:** a light or dark theme (or the system's), the size of everything (75
    to 200 %, Ctrl+Plus / Ctrl+Minus / Ctrl+0), and every shortcut, which can be changed (clashes
    are asked about). The light theme has edges on checkboxes, text fields and buttons.
  - **Unsaved changes are asked about:** closing the window, closing the project or opening
    another one with changes that aren't saved asks first: *Save and go on*, *Don't save* or
    *Stay*. Before, closing the window lost them without a word.
  - **Files changed by another program** are noticed: definitions, settings and maps are read
    again when nothing unsaved is in the way, else a bar asks whether to take the files' version
    or keep yours. An undo right after *Save all* is not taken for another program's change.
  - **File dialogs:** *Browse…* picks a file or folder in the system's dialog: a file a new thing
    starts from, a project to open (a file, or *A folder…*), where a new game is kept, the folder
    a game is published into, and every file a form names (a sheet's picture, a sound, a
    material's texture, a font and its licence, a model's file; the file is copied into the
    project).
  - **What a load left out is said:** definition entries or map objects that couldn't be read
    (they are lost when the file is saved again, after its backup) are listed in a bar under the
    menus until each is dismissed.
  - **Messages and small things:** a project folder that can't be read is no longer turned into a
    broken project file beside it, and messages name the file and its line (*project.ron, line 2:
    Expected string*, *inside My Game.r2dproject: maps/start.map*). A long message in the status
    line is cut short with "…" (the whole shows when the pointer rests on it). Without a project
    the status bar shows no problem counts. Counts read right (*1 zone*, *0 errors*, *3D models*,
    *UI skins*). Screen readers find every control by a name of its own (*Add to Items*, *Open
    entry 1 of Items*), checkboxes say whether they are ticked, and menu entries are named
    without their shortcut.
  - **On Windows** the editor opens without a console window beside it and says in a message box
    why it stopped; its window has R(ust)PG2D's emblem as its icon.

- **Maps**
  - **A map is a tab** with its own view: the game's picture of it with the hour's light, the
    weather, the grid, zone areas and blocked tiles to switch on. Maps are edited in the isometric
    view the game shows. When the map's bar runs out of room, its switches go into the *Show*
    menu and then the zoom and the events graph into *More* (*Show* is lit while a switch in it
    is on). Agents get pictures of a map again (`screenshot_map`).
  - **Tools:** *Select* (click, box, drag to move, R, Ctrl+D, Del), *Place*, *Terrain*, *Zones*
    (every kind, drawn by dragging, sized by their corners), *Collision* and *Build*. Beside the
    map the **Outliner** lists everything on it and the **Inspector** shows the selected thing as
    a form with only the fields that mean something for it. With nothing selected the Inspector
    is the map's own settings (light, weather, music, edges, events) and its *Size* with *Resize*
    (the top left stays). Every change is a named step of the history. The Inspector beside a map
    never scrolls sideways.
  - **Place** takes characters, props, items, structures and scatter sets from one list with
    pictures: a prop that only stands there is put down as scenery, one that does something as an
    object. Walls and fences are dragged out as rows, scatter sets brushed on, structures put
    down whole, under the pointer as they will land, half see-through (ground, scenery and
    things). Placing says what and where; lamps and levers are placed as things; a sign placed as
    scenery can be made interactive from the status bar at once. A character, prop, item or
    structure can also be dragged from the Project browser onto a map. *Make interactive* turns a
    piece of scenery into an object with a name and events (and back).
  - **Terrain** paints materials with a brush, a line, a rectangle or a fill.
  - **Build** (key B): walls painted along the tile edges or tile by tile, with round corners; a
    room dragged as its floor, with walls, a floor material and a roof if wanted (a room of thick
    walls stands around the floor you dragged, and a door in a wall closes the room for *Inside
    walls*); a house dragged as its footprint, in the look of a building you pick, with one to
    three storeys (dragged against another house it becomes its wing under one roof); a roof
    alone as a rectangle or over tiles you paint or find inside walls with a click; doors,
    windows and gaps clicked into walls and houses and taken out with the right button. One
    Ctrl+Z takes a house back together with the prop made for it. The *House* panel saves a house
    you built (with its wings) as a structure.
  - **Every map operation is a command** (`map.place`, `map.paint`, `map.zone`, `map.delete`,
    `map.move`, `map.set`, `map.walls`, `map.house`, `map.copy`…, 43 in all): in the command
    palette, the editor's script and for agents. A command names things by number (`e12`, `z3`),
    name, tile (`30,40`) or region (`30,40+5x4`), and without one works on what is selected; what
    it selects (a paste, a duplicate) is selected in the map's view too.
  - **Going to a thing** (the Play tab's *Its place on MAP*, Go to anything, a problem, a usage)
    centres the map view on it.
  - **Selecting and moving:** copy, cut and paste what is selected, on the same map or onto
    another (Ctrl+C / X / V). Alt+drag with *Select* takes a rectangle of tiles that is copied,
    cut and pasted with its painted ground, scenery, blocked tiles and what stands in it, as one
    step. *Replace with…* puts another definition in a thing's place; several things are put in a
    row or a column; several things can be saved as a structure; a placed prop's state is picked
    among its own states. Ctrl+C / X / V in the view and the commands `map.copy`, `map.cut` and
    `map.paste` share one clipboard. Undoing a deletion puts scenery back where it stood in the
    map's file too, so a map undone to how it was is saved byte for byte as it was.
  - **The Outliner hides and locks:** an eye and a lock on every row and group. Hidden things
    aren't drawn on the map and can't be clicked there; locked ones are drawn, but clicks go
    through them. Kept per map in the editor's notes (not in the game), with *Show all* /
    *Unlock all* in the Outliner's menu. A *Lights* group lists the map's lamps, the characters
    who carry a light and glowing scenery; *Layers* has *Light and darkness* (with the hour) and
    *Fog and weather*. A hidden lamp, or one on a layer switched off, gives no light in the view.
  - **Characters' routes and days:** a selected character's patrol route and daily schedule are
    drawn. A route's waypoints are added by clicks on the map and, like the stops of the day,
    dragged where they are drawn. *Add stops on the map* (*Daily life › Schedule*): each click
    adds a stop an hour after the last one, a click on a bed, a chair or a bench makes the stop
    go to it, the right button takes the last one away. A schedule is listed by hour and place
    (*07:00 at 34, 22*, *13:00 in tavern*), a patrol by its waypoints.
  - **New maps and a map's size:** *Map* is one of the things *New…* makes (name, size in tiles,
    the material its ground starts with); *+ New map* is in the Project browser.
  - **The World view** (*World › World view*) shows every map as a card with the ways between
    them as arrows, and marks a way that leads nowhere and a map nothing leads to. A Transition
    zone drawn on one map and the next one drawn on another become each other's other side. The
    cards stay where you put them (one let go on another moves to the nearest free place), and
    their names no longer run into each other when zoomed out. A click on a way says which it
    is, a double click opens its map at its zone.
  - **Structures are edited on a map of their own:** a structure's tab is the structure itself
    with every map tool (paint its ground, place and move things, build on it); its name,
    category and size are in the Inspector, and what you do is undone like anything else. Around
    its own tiles there is a tile of room for what hangs over its edge (a fence, a tree's foot);
    a structure holds no zones, so there is no Zones tool there. `map.resize` there resizes the
    structure. Every structure shows as it
    stands on a map, in the *Structures* list, the Place tool and its own tab.
  - **The events graph** (*Events graph* in a map's bar) shows the map's events in a tab of its
    own: who has events, their events in the event sheet's words (*Wait 0.4 s*), the script
    functions they run and the maps they lead to, with lines for what runs, raises, sets and
    leads where. A click on a card goes where it is edited; *Only what is selected* narrows it,
    *Find* goes to the cards that have a text (Enter: the next).

- **Events, scripts and cut-scenes**
  - **The event sheet:** wherever events are edited (a placed character, a zone, a map, a
    definition), each one reads as a sentence (*When the player uses it or talks to it, if the
    flag met_elder is not set · 3 actions*) and opens as **When**, **If** and **Do**. Every
    condition and action is one line that says what it does (*Elder: "Welcome, traveller."*,
    *Give 2 x Healing Potion*), opened in place to change it, dragged to another place, copied to
    another event, character or map from its menu. New actions come from a searched list in the
    manual's groups, new events from a searched list of the events that can reach that owner (a
    prop by what it is: a lock, a bed, a trap, something that breaks); an event's *When* offers the
    same (a kind set before that can't reach it is kept and marked). Rows are dragged into another
    event or into and out of an *If*'s branch; Ctrl+click and Shift+click choose several rows,
    which are copied, cut, moved, duplicated, deleted or dragged together, one step each. *Switch
    off* keeps an action but skips it (struck through, *(off)*) until *Switch on*.
  - **Conversations:** a line of talk is written where it stands, who speaks and what is said;
    *+ Line* adds the next. A question shows its answers under it, side by side where there is
    room, and under each answer what it leads to: more lines, any actions, another question.
    While a line or a question is written, the game's own dialog box shows it under the row, with
    the game's skin, fonts, message codes and the speaker's portrait.
  - **Try it:** an event of a placed character, prop, zone or map has a *Try it* button: the game
    starts beside the thing with that event alone played (its conditions checked, an event that
    plays once kept as played), so you see at once what it does; its other events wait. A prop's
    or a character's own tab has it too: the event is played for a placed one of it; one placed
    nowhere is played for a stand-in of it that appears beside the hero where the game starts
    (in that game alone: no map or save gets it).
  - **A definition's events in a placed thing's Inspector:** under its own events, *From its
    definition (…)* shows what its definition does for every one of them, folded and read only
    (*Change them in …* opens the definition), each with its own *Try it*.
  - **Scripts in tabs** (*Story › Scripts*): a script file with its colours, line numbers and its
    functions as an outline. While you type it suggests script functions with what they do, your
    own functions, and inside a text the ids it can name (items with their names, maps, spawn
    points, flags); it shows the call's parameters, closes brackets, indents new lines and
    underlines what is wrong a moment after you stop (an id that isn't there, a line that doesn't
    compile). Ctrl+click goes to a function; Ctrl+F finds in the script, and *In all scripts*
    lists every place in the project's scripts. A script error, a problem or a function clicked
    puts the caret on its line, scrolls there and marks the line for a few seconds. An open
    script's tab follows what the editor (or another program) writes into its file, in view or
    not; one with unsaved changes asks first, and saving waits for the answer. *Run in the game…* in the right-click menu of a
    function in the outline saves the script and runs the function in the Play tab's game (a
    function with parameters asks for their values first, in a window in the middle); what it
    gives back shows in the *Console*.
  - **Visual scripts on a canvas:** a visual script's tab shows its nodes: drag from pin to pin to
    link them, right-click or Space for the searched palette of nodes, type values into a node,
    group nodes into a function of their own. Beside the canvas: what the selected node does,
    what is wrong, and the Rhai the game runs. Moving a node is one step to undo. Shift+drag on
    the background selects the nodes in a box (Ctrl adds to the selection); *Fit all* (Home)
    shows every node.
  - **The cut-scene timeline:** a cut-scene's tab starts with its timeline: tracks, cues as boxes
    in time, a playhead to drag. *Show its map* puts the map above it, showing where everyone is
    at that moment and what the camera frames; *Play from here* plays it from the playhead.
    A character has one track. Moving a cue is one step to undo.
  - **Flags and variables** (*Story › Flags and variables*): every flag, variable and text
    variable of the game with how often it is set and read, marking the ones that are only ever
    set or only ever read (enabled plugins count), with a note for each, every place one stands (a click goes there), and
    a rename everywhere (definitions, maps and scripts) as one step. A `{name}` placeholder in a
    text counts as reading that text variable (or variable) and follows its rename.

- **Definitions and their workshops**
  - **Forms that know their fields:** every definition's form has sections, a label and help for
    each field, a choice for every enum, a searchable picker for every id (with *+ New…* and
    *Open*), and lists with add / remove / move. Fields a file leaves out show with their
    defaults, dimmed, so what was set stands out (right-click a label: *Back to the default*);
    *Show all fields* adds the rarely needed ones. New, duplicate, delete, rename and usages are
    in the form's header. A new engine field appears in its form on its own. Fields that are on
    or 1 unless set (a prop's *Casts a shadow*, a sheet's scale, *Eight facings*, a building's
    *Walls*) show right when the file leaves them out. Numbers show their unit (px, tiles, ft,
    s, cp, lb, %, DC…) and keep to their range. A field that names a prop's state offers that
    prop's states (a recipe's *Station state* the station's); a recipe's tools, what can be
    gathered with and an item's *Shown as* offer what the project has. After a check a field with
    a problem has its label marked and the problem said under it with its fix (*Create it*,
    *Take it from the library*). Every picker starts with *Last used* (the five of its kind
    picked last in this project) and *From library…* with the library's pictures, and a search
    finds the library's assets after the project's: one picked comes in with what it needs, in the
    same step as the field's change. A definition's tab narrower than 640 points draws its form
    narrow, as the Inspector does.
  - **A spell's area is drawn** at the top of its tab: the tiles it covers on the map's grid, with
    the caster and the aimed tile (the same tiles a fight hits), redrawn as its range and area
    change; a click on a tile aims there.
  - **Stat blocks and class levels:** a character's stat block has an editor of its own: the SRD
    template picked from a list (pointing at one says what it fills in), the six abilities in a
    row with their modifiers, attacks, saving-throw actions and traits as cards. A class's levels
    are a table: a row per level 1 to 20 with its features ticked from the class's, a column per
    number (the class's own, cantrips, spells known, spell slots 1 to 9).
  - **Pictures everywhere:** the Project browser's rows, an asset's header and the pickers' lists
    show the item's icon, the prop's picture, the character as the game draws it. A sprite's
    fields have its picture beside them and *Pick the frame…*.
  - **Sorted without sorting:** the browser lists items under the SRD's categories, props under
    what they do (containers, doors, lights, furniture to use, walls and buildings…), characters
    under their creature type, spells under their level. Where a flag, a variable, a script
    function or a faction is typed, the form lists the ones already in use.
  - **A kind in a tab:** *Show all* opens everything of a kind as cards with pictures, as a list
    or as a table, with a filter (by category, by problems, by the pack it came from, or, for
    pictures, models, sounds, materials, fonts, items, props and characters, by what nothing uses
    or places). The table has a column per field, cells changed
    in place and a click on a column's head sorts by it. A change in a ticked row is made in every
    ticked row: set to a value, add a number or a percentage, or a formula of x, as one step (set
    the price of ten items at once).
  - **Your own order:** every definition and map can have a folder, tags, notes and a favourite
    mark (the game doesn't read them). Favourites are first in the browser, a kind's folders come
    before its categories, the filter finds tags, and in a kind's tab several assets are chosen
    (Ctrl+click, Shift+click for a range in the table, the list or the cards) and tagged, moved or
    deleted together. Folders are a tree in the Project browser: a definition or a folder is
    dragged onto another folder, or onto the kind's head to take it out, one step each.
  - ***Find a setting*** also finds every field of the definitions' forms (*Stack size*, *Weapon
    damage type*): a hit opens a definition of that kind with the field marked.
  - ***New…*** (Ctrl+N): pick what to make (each kind says what it is), give it a name, and start
    blank or from a copy picked from a list with pictures; the id is made from the name. A new
    prop, character, item… can start as one of the asset library under your own name, with its
    pictures, sounds, models and the script functions its events call, or be *drawn by Meshy*
    (items, characters, 3D models, sprite sheets and props: *Generate art* opens set up for it,
    nothing is spent until you start the job there); the library's assets are listed with their
    pictures. A new entry of a chest, a
    shop or a recipe starts with one item, new quests start without steps, and a number that is
    0 says what 0 means.
  - **Drop a file to make something of it:** a 3D model (`.glb`) or a picture (`.png`, also
    `.jpg` and `.webp`, copied in as PNG) dropped on
    the editor becomes a prop that shows it (a `.glb` can be a 3D model for characters, a picture
    a sprite sheet or ground), a sound file a sound, a font file (.ttf, .otf) a font: *New…* opens
    with the file and a name from it, Enter makes it. `defs.make … file:` takes a path with spaces
    in double quotes (`file:"/my games/oak tree.png"`), as every command word can be, and a
    picture made a prop or a sheet no longer reports a missing `sprites/<file>.png`.
  - **Rename, delete and use another:** *Rename…* takes a new name and, under *More*, a new id;
    *Delete…* asks first when something uses the definition, listing every place (maps, quests,
    other definitions, scripts) as a link, with *Delete anyway*. Both are in the definition's
    tab, in a right-click in the Project browser and in the Defs menu. A definition's tab follows
    it when it is renamed and closes when it is deleted.
  - **A quest's tab tells the quest in words:** who gives it and where they stand, how it is
    offered, what each step wants and where it is on the maps (items, people, monsters counted),
    the rewards, what comes before and after, and what would keep a player from finishing it. A
    click on a place goes there; steps are added, moved and removed with their markers. A quest's
    *Giver* (and a talk step's character, *Was knocked out*) takes a character placed on a map by
    its name, as the game does, and a quest marker's target offers the names on the maps. Quests
    are shown by their title in pickers.
  - **The prop workshop:** a prop's tab starts with the prop itself, large, as the game draws it.
    Drag the corners of its hitbox, the spot it is used from, how far its light reaches, the
    light's middle (a lamp's glow around its head instead of beside it) and the picture itself
    (until it stands right on its hitbox) instead of typing numbers; pick a state from the strip,
    turn it, and look at it in the dark by its own light. A building prop says above its picture
    what it is (its roof, its size, its doors, windows and chimneys) and has *Add a door*, *Add a
    window* and *Add a chimney*: the new one goes where there is room (a door or window on the
    front wall, a chimney on the roof along the ridge) and looks like the ones the building has.
    The measurements, the roof's ridge and each opening's place and size are numbers in the
    form's *Building* section, and the picture follows at once. Lights have *Its place (east,
    south)*, props *Picture moved by*. On a building's picture the ridge is dragged for the
    roof's pitch (a click turns it), the eaves' corner for the overhang and each door or window
    along its wall; *Click a wall for a door / window* puts one where you click; *Copy the look
    of…* takes another building's pictures; the footprint is two numbers. Chairs, benches and
    beds show someone sitting, lying or standing at the spot as the game draws it (*Someone using
    it*). A new prop starts from *Measurements…* (a building or a box of the size you type) or is
    *Drawn by Meshy…*. A prop with a 3D model has a handle at the model's top: dragged, it sets how
    tall the model is shown (the model's own height, so every prop and character showing it
    follows); undoing a change to a model shows it as it was at once.
  - **The character workshop:** a character's tab starts with the figure itself, large, turning,
    walking or striking, with what it wears and holds. Beside it you pick its model from cards,
    the pieces it wears (hair, beard, outfit, headwear, cloak) and the colour of each feature
    from swatches; what it wears and holds is a row of slots with the items' pictures, each
    offering the items that go there. *Start from…* lists the project's characters, and the
    asset library's, with their pictures; a click gives this character that one's model, pieces
    and colours, as one step (from the library with the models, pieces and items it needs). Under
    the figure the tab tells the whole character: its rules, its day, its talk, its shop and loot,
    and where every placed one stands (a click opens the map there); the cards wrap to the tab's
    width.
  - **The item workshop:** an item's tab shows its own 3D model in the hero's hand, standing,
    walking and striking. A model file is taken with *From a file…*; buttons find where it is
    held, turn its handle and its front and set how it is held and how long it is; *Render its
    icon* draws the model as the item's inventory icon.
  - **The model workshop:** a 3D model's tab starts with the model playing its animations and with
    what it still needs (an animation without a clip, a model without a skeleton, too many
    colours). Each animation's clip is picked from the clips in its files, *Guess from the clips'
    names* maps them in one go, and a model without bones takes a rig template (four legs, a bird…)
    with its animations. *Add a file of clips…* adds animations for the model's skeleton and
    *Take clips from another model…* takes the ones of another model with the same skeleton. A
    model that borrows a rig template lists its joints under *Joints of the skeleton*, each with
    three numbers (across, up, to the front, in parts of the model's height); the preview shows
    the change as it is made and *Reset* puts one joint or all back. The skeleton is also seen
    from the front, the side or the top with its joints to drag, and *Mirror* gives the right
    side the left side's moves. *Where the blow lands* sets the moment of an attack or a block
    on a strip of time, and *Colours on the model* shows where a colour of the texture sits and
    makes it part of a colour feature.
  - **Animations are seen and played:** an animation's tab shows it on a straw target dummy as the
    game draws it, with *Play*, *Pause*, *Loop* and a strip of time; changes in its form show at
    once.
  - **Hear a sound, cut a sheet:** a sound's tab plays, loops and stops it and says how long it
    is, and shows its waveform: drag where its loop starts and ends (*Whole sound* takes them
    away) and set its volume; music, ambience and effects loop between those points in the game.
    A sprite sheet's tab shows its picture with the frame grid: say how many frames go
    across and down, pick a frame, watch its animations, add one.
  - **The pixel editor:** *Paint* in a sprite sheet's tab paints the frame picked pixel by pixel:
    pencil, eraser, fill, line, rectangle, colour picker, two colours on the two mouse buttons,
    the picture's own colours as swatches; its own undo; saved with everything. *+ Frame* adds an
    empty frame and *Duplicate* a copy of the frame being painted. The *Select* tool (S) drags a
    rectangle: *Copy*, *Cut*, *Paste* (Ctrl+C, X, V), *Mirror*, *Clear* (Delete), the fill, the
    colour replaced and *Left* / *Up* / *Down* / *Right* (Shift and an arrow key) keep to it. What
    is pasted or moved floats on the frame, to be dragged where it goes; a click, Escape or
    another tool puts it down, and undo takes the whole move back in one step. A ground
    material's tab paints its texture the same way, across its seams: it is shown with its copies
    around it, and what is drawn over one edge comes in at the other, and *On the ground* shows it
    on a patch of ground as the game does. The mouse wheel zooms at the pointer (Shift+wheel
    scrolls).
  - **Generate art:** the page for Meshy jobs (icons, portraits, pictures, 3D characters,
    creatures, item and prop models, more clips): what a job costs is on its button, the jobs
    show their progress and results, *Add to project* makes the thing. *Generate art…* in a prop's,
    item's, character's or 3D model's tab opens it with that thing filled in. A 3D character or
    creature can be modelled from a figure sheet (*Model it from*, with its three views shown),
    and a finished 3D model is turned in a preview before it is added.

- **The Library and packs**
  - **The asset library in a tab** (*Game › Asset library*): what the library holds by kind,
    searched, with pictures (only of what is on screen), filtered by pack (*Your own* too),
    licence and tag; tick what you want and *Add to the project* brings it in with what it needs.
    A click on a picture shows the asset closely: a large picture (characters and models turn), a
    sound to play, its pack, version, author, licence and credit line, its description and tags
    (add your own, kept in the library), and what comes with it. A picture dragged onto a map
    brings the asset in and places it, as one step; dragged onto the Project browser it brings it
    in. A definition's tab has *Send to library*, which asks when the library has the asset, or
    something it needs, in another version: replace, add as copies, or cancel.
  - **The library takes nothing by itself any more:** a new library is filled once with the
    starter library, installed as a pack (*came with the editor*); a library filled by an earlier
    editor is recorded as having it, its assets untouched. When the editor has a newer starter
    library it says so once, and its assets come only as the pack's update, which you look at
    first. That update writes an item's own 3D model with the item (a sword's, a bow's, a
    backpack's) and brings back the ones that are missing. The starter library has a first preset
    of several assets: the structure *Market trader with stall* (*Presets*), a trader with her
    shop behind a stall with a crate and a barrel.
  - **Packs:** what you make can be given to others as one file. ***Share…*** in a prop's,
    character's, item's… tab writes it as a pack with what it needs, under your name, a licence
    and a version; several things chosen in a list, and plugins, are shared as one pack. On the
    Library tab, *Packs and sources* shows a pack before it is installed (what it holds, what in
    it runs, what your library has differently), lists the installed ones, and reads **sources**:
    a web address or folder that offers packs, whose downloads are checked against its index. The
    first source is the official one, the release's downloads, which offers the starter library of
    that version (it can be removed and added again). A pack file can be dropped on the window.
    Packs are looked at, installed and updated beside the window, which keeps working: the job
    says its step and a download's progress, and *Stop* stops it until it starts writing. **One
    pack format:** the release's starter library is `rustpg2d-starter-library-X.Y.Z.r2dpack`
    (0.35's was a `.r2dlib`), and a plugin is shared as a pack of its own; *From a file…* on the
    Scripts & plugins page takes packs. Asset packages, plugin files and the starter library file
    of 0.35 are still read as packs. The starter library can be installed as a pack too (taken
    from the editor or downloaded).
  - **Updates:** a newer version of an installed pack is applied asset by asset: what you didn't
    change is updated, what you changed stays unless you tick it, what the pack dropped stays
    unless you tick it (one the library still needs is shown greyed with what needs it); what
    the update overwrites or deletes is copied beside the library first. A project is told when the library has a
    newer version of a pack its assets came from, and takes it as one undoable step. A project
    remembers which pack each asset came from; the Publishing page lists the packs in the game
    with their licences and puts their credit lines into the game's credits.
  - **Plugins on their page:** *Scripts & plugins* shows the project's plugins with what each
    does, on / off, their order, and every parameter by its name with the control that fits; a
    plugin is added from the asset library or a plugin file and removed with its files kept aside.
  - **Clean up unused files** (*Assets › Clean up unused files*): lists what nothing in the game
    names, with its size; what is ticked is deleted after a copy is put beside the project, what
    isn't is remembered as kept. It is also offered when you close the project or the editor and
    the project has unused files you haven't kept, but not for a project made in this window or
    with only a few unused files. What a new game starts with is never offered on leaving: it is
    listed apart, unticked, under *Came with the new game* when the clean-up is opened.

- **The game's settings and publishing**
  - **Settings pages:** Game, Hero & party, Rules, World, Look & feel, Title & menus, Sound,
    Languages and Scripts & plugins come first in the Project browser, each a form like a
    definition's (the browser's filter finds a page by a setting's name). *Find a setting*: a
    search at the top of every settings page (and *Settings › Find a setting*, and Go to
    anything) finds any setting by its name, its help or its group, opens its page and marks it.
  - **Title & menus** shows the title screen as the game draws it, following your changes as you
    make them.
  - **Game, World, Scripts & plugins:** *Game* starts with *Where the game starts*: the start map
    and one of its spawn points, shown on a picture of the map (*Add a spawn point* when the
    start's is missing). *World* shows the factions as a table of how each stands to the others
    (hostile, neutral, friendly; set both ways at once), with the player's standing with each; a
    faction is added, renamed, given another id (followed everywhere, one step) or removed (it says
    what still names it). *Scripts & plugins* lists every hook with what it is for and what it
    hands over, the script functions it runs with their priority, on or off and order, and *+ New
    function* writes one for the hook into `scripts/hooks.rhai` (not while a tab of that script
    has changes not saved: a toast beside the button says so).
  - **Translations:** the *Languages* page lists the languages the game is offered in with how
    far each is translated, adds one (a click for the nine languages the game's own menus exist
    in), and opens a language's table: every text players read with its translation typed beside
    it, searched, or only what isn't translated yet. *Play in it* starts the game in that
    language. Japanese, Chinese and Korean show in the table, drawn with the project's font or
    one of the computer's (the table says which).
  - **Publishing** (*Game › Publishing*): exports the game to play without the editor, for Linux,
    Windows, macOS and the web, with a zip, an AppImage and a Flatpak on request. Before it goes
    out the page says what stands in the way (a missing game runner for a ticked platform, or
    one built from another version, with where to put it) and what is worth knowing, and where
    everything will be written. It shows the game's icon and where it comes from; *Pick a picture…* sets it from a
    PNG, *Use the hero's portrait* goes back. The export runs while you go on working, with its
    progress and a *Cancel* button. The check before exporting names, for each language offered,
    the texts without a translation (*Translate them*) and the files nothing uses with their size
    (*Clean up unused files*). An export cut short by *Cancel*, quitting or a crash leaves no
    half-written game: each part is written beside its place and moved in whole, and the last
    export stays as it was.

- **Play-testing and test setup**
  - **A play-test starts at once:** the Play tab takes the pictures and 3D models the editor has
    already loaded (unless their files or definitions changed since) and decodes the sounds side by
    side: the example starts in about 0.16 s instead of 2 s.
  - **Play inside the editor:** right-click a map, *Play from here*, and the game runs in the Play
    tab with the hero on that tile (F5: from the title screen, F6: on the map in front, else the start map). The tab shows
    the whole game even when small: the shop, the character window and dialogs are scaled down to
    fit. Pause, single steps, a slower or faster clock; an *Inspect* click on a character, prop or
    item of the running game offers *Its place on MAP* (the map's tab with it selected) or *Its
    definition*; the **State** panel shows and changes its flags, variables, quests, party and
    bag. *Console* shows the developer console with a line to run, and *Script errors (N)*, red,
    opens by itself when a script fails (also a line of the Console or of *Run in the game…* that
    fails); a click on an error opens the script. *Own window* runs
    the real game beside the editor, and refuses (saying so) a game runner built from another
    version than the editor.
  - **Test setup:** *Keep as the test setup* remembers the running game's state, and *Play from
    here with the test setup* starts a game in progress with it (no intro). *Test setup…* in the
    Play tab's bar sets it as a form, without playing there first: the hero's level and class,
    items, flags, variables, quests, the hour, the day (the game's calendar day, 1 on the first
    day) and the party.

- **Problems**
  - **Check the project:** the Problems tab groups its entries, errors first, and many of one
    kind fold behind *and N more of this kind*. It lists what a quest's tab worries about (a step
    that waits for a giver the quest hasn't, nothing that starts it…), so the list, the status bar
    and the Overview agree with the quest's tab. A new game checks with nothing to say. The
    status bar says *not checked* until the project is checked (a click checks it), and a project
    is checked by itself a moment after it opens. After a check an asset with a problem is marked
    in the browser and on its card, and its form says what is wrong. The tab says what the check
    looks for before it ran and that nothing was found after; after anything changed it says *The
    project changed since this check.* with *Check again*, the list dimmed.
  - **Fixes offered:** an entry that says something doesn't exist offers *Create it* and, when the
    library has it, *Take it from the library*; *Use another…* offers the ones that do exist, and
    everything that named the missing one (definitions, maps, scripts) names the one picked;
    *Choose one…* mends *No player character is set* and a start map that doesn't exist; *Add a
    spawn point* puts the start's missing spawn point on a free tile of the start map; a plugin
    that needs a newer R(ust)PG2D is switched off with *Switch it off*, or replaced with *Take
    the library's version* when the library has one that runs. A rename
    (a new id) and *Use another…* are written to the project at once, say so, and are undone with
    everything they wrote.
  - **Empty places say what to do next:** a kind with nothing in it says what belongs there with
    *New…* and *Take some from the asset library*; a map with nothing on it offers the Place and
    Terrain tools; the Place tool and the World view say what to do when there is nothing to
    place or only one map.

- **Help and tours**
  - **The Creator's Manual in the editor:** the *Help* tab shows the manual with its chapters and
    pictures (a click shows one at full size), a search over all of it and links that lead on. It
    opens where you left it. **F1** opens it at the part about what you are working on: a map's
    tool, a kind of thing, scripts, publishing; F1 with the pointer on a field's label, or *About
    this field* in the label's menu, opens what the field is for. The manual describes the new
    editor throughout (the Tiled and Aseprite import sections are gone with the imports), and its
    new chapter *Field reference* lists every field of every definition and setting with what it
    holds, made from the editor's own forms.
  - **What's new:** after an update the Overview says so once, with *What's new*: this version's
    part of the changelog in the Help tab, where it stays (last of the chapters), with the
    versions before it to pick. It shows what creators read.
  - **Guided tours:** *Learn by doing* on the Overview starts one of three tours (*Your first
    map*, *A character who talks*, *A quest*). A small window (it can be moved) lists the steps,
    says how the one at hand is done and ticks it when it really happened, also in the game in
    the Play tab (someone talked to, the quest taken and finished); a frame shows the control
    nearest to what is to be done and is never drawn around something scrolled out of view; when
    a step is done in another tab than the one in front, the tour says so and shows that tab. A
    tour goes on where it was after a restart, and says *Done* on the Overview. *A quest* makes a
    quest that can be played through, given by a character.
  - **Pictures:** the manual's and the README's pictures of the game show the isometric view (the
    banner and 21 pictures taken again), and the manual has pictures of the home screen, the
    Library tab, the Play tab, Preferences, a prop's, a 3D model's, a sound's, a spell's and a
    quest's tab.

- **AI agents:** *AI agents* in the Project browser starts and stops the agent server (its port,
  *Start it with the editor*), has the set-up for Claude Code, for Cursor and VS Code and for
  Claude Desktop with a *Copy the set-up* button each, a first thing to ask to copy, and the list
  of what the agents did. The server stays on when another project is opened and can run without
  a window; without a window it draws map pictures (`screenshot_map`) and model sheets on the
  computer's graphics device when there is one (`editor_state` says *Pictures: drawn* or *none*).
  Agents get a picture of the whole editor window (`screenshot_editor`), handle
  packs (`pack_list`, `pack_look`, `pack_install`, `pack_share`, `pack_source_add`,
  `pack_source_remove`, `pack_to_project`), and read what every field of a definition, a placed
  thing, a zone or the settings holds (`fields`; `def_template` lists every field).
  Found by building a whole game through the server from an empty project: `link_maps` lost its
  transition on the other map when the editor had that map open behind the one in front (its
  next save wrote over it); `play_test` cut every line at 600 characters, so the `status` lines
  never showed the map, quests, inventory or flags at their end (they come whole now);
  `set_project_config` names `srd` (the project check asks for it when library characters bring
  SRD content); `place_objects` pointed to a tool that doesn't exist (`place_entity`).
- **Messages name the editor's places:** the problems, the export's warnings, Generate art's
  errors, the agent server's answers and the script functions' descriptions name the Project
  browser's groups and the settings pages (*the World page*, *the Look & feel page*, *the
  Generate art page*…) instead of 0.35's *Database › …* and *Edit › Settings*.
- **Parallax layers** can be hidden in a map's *Layers* menu while you work on the map under
  them (the script's `mapopt parallax on|off`; `[mapview]` adds `parallax=`).
- **Render its pictures** in a prop's workshop draws the prop's icon from its 3D model again
  after the model changed (it went stale until now; the command `assets.render_prop`, a step of
  the history).
- **An animation's sounds are played on its stage** as the playhead passes their marks (the
  script's `anim` adds `heard=`).
- The Play tab's *Script errors (N)* switched on was red on blue: it is readable in both themes.
- **Maps can be deleted:** *Delete…* in a map's menu in the Project browser (a right click; it has
  *Rename…* too). A map other maps lead to, or that events, definitions, scripts or the title
  screen name, asks first and lists each place; the start map stays. *Undo* brings the map back,
  and a copy of its file is kept in the project's `editor/backup/`. The command
  `map.delete_map NAME [force]` and the agent tool `delete_map` do the same.
- **Agents make projects:** the agent tool `create_project` makes a new game (with the basics
  from the asset library, or empty) while no project is open, and opens it; the window shows it
  as if it had been opened there. `rustpg2d-editor --headless --mcp PORT` starts without a
  project for that.
- The Outliner's eye and lock sit at the right end of each row: a group's label follows its fold
  arrow without a gap. Sounds have a picture in the Library tab (a waveform's bars). A label on
  the map near the canvas's edge is shown whole instead of cut off.

### Gameplay
- **E reaches who is beside you:** with nothing to use right in front, E (and the pad's interact
  button) talks to the nearest character, or uses the nearest prop, that has something to say on a
  tile next to the hero: in front first, then beside, never behind or through a wall. The hero
  turns to them. A Trigger zone with an Interact event or a fishing spot still comes before
  someone beside. E and a right-click no longer reach through a wall, a closed door or a thin
  wall piece standing between (counters and fences are still talked over).
- **Signs say what each placed one is given to say:** the library's sign and notice board read
  their placement's *What it says here* (in the Inspector, first for such props), so one sign
  definition serves every road; the script function `self_text()` gives a script the text of the
  placed thing whose event runs it.
- **A placed character's own behaviour:** the Inspector's *Their own, instead of the
  definition's* takes a *Behavior* (stand still, wander, chase); with none, a line says what its
  definition does. A villager who wanders elsewhere stays at their stall here.
- **Props to use are placed as things:** a prop definition's *Interactive when placed* makes the
  Place tool put it down as an object with a name and events instead of scenery. The library's
  and the example's sign, notice board and stairs have it.
- **Someone in a bed lies along it in every facing:** a bed facing up drew its sleeper standing;
  the sleeper now lies on the mattress as the isometric view shows the bed (the library's and
  the example's beds facing up rest the head on the pillow).
- **A carried prop is drawn as its 3D model** (*Carry prop*): upright in front of the chest, at
  the size it stands on the map (no side longer than about a third of the figure), turned with
  the figure and shaded and outlined with it. A prop drawn from a picture is carried but not
  shown.
- **A roof alone covers what stands under it:** wall pieces in the southern and eastern rows of a
  roofed room were drawn over the roof's eaves, and someone standing in that corner over the
  roof. A building without walls is now drawn after everything under it (it is still cut away
  around the hero).
- **Cones and lines turned toward a diagonal have no gaps:** a cone covers as many tiles in every
  direction, a solid wedge the same on both sides of the aim (a 15 ft cone: 11 tiles straight
  ahead, 12 along a diagonal, where it had 8 in a ragged shape; 30 ft: 30 both ways; 60 ft: 96
  and 98). Straight ahead it covers the same tiles as before. A line is one tile wide and
  as many tiles in every direction (a 15 ft line: 3 tiles straight ahead and 3 along a diagonal,
  each touching the one before). Fights, monsters' breath and the editor's preview of a
  spell's area use the same tiles.
- **System requirements:** the game draws with wgpu, so a computer needs DirectX 12 or Vulkan on
  Windows, Vulkan on Linux and Metal on macOS (Windows 10 and 11 have DirectX 12), and a web game
  a browser with WebGL 2. The game looks as before (compared picture by picture with 0.35). A
  computer without a usable graphics driver gets a message saying so; on Windows it names DirectX
  12 and Vulkan (it named OpenGL 3.2), also when the failure comes as an error at the start.
- **The web game** builds again (removing the old converters had left the 3D models and
  decorations out of it), and an exported web game no longer carries `mq_js_bundle.js` and
  `rustpg2d.js`; its runner is a pair of `rustpg2d-game` files. Its scripts have Rhai's full
  feature set, as on the desktop: `timestamp()` and `.elapsed` work there now.

### Removed (Breaking)
- **Projects made before 0.35 no longer open:** the game and the editor say "This project was made
  with a version before 0.35. Open and save it with R(ust)PG2D 0.35 first." 0.35 still converts
  tile projects (0.20 and older), 16-pixel projects and the skill tree and status effects of 0.27,
  each with a backup. Asset libraries and asset packages of tiles or 16-pixel art are refused the
  same way.
- **Save games** of 0.35 load; older ones are not promised.
- **Races' max HP, speed in percent and defense** of before the SRD rules: a hero's speed is the
  race's walking speed in feet, toughness comes from ability increases, HP per level and traits.
  Races of 0.35 load: an old speed becomes the walking speed (to the nearest 5 ft); the extra HP
  and defense are dropped. The goblins, orcs and trolls of the starter library got SRD fields
  instead (goblins 35 ft and Small, trolls 25 ft with *Thick Hide*).
- **The script functions `mana()`, `add_mana()`, `apply_effect()` and `skill()`** (deprecated
  since 0.28 / 0.30): use `slots_left(level)`, `restore_slots()`, `apply_condition(...)` and
  `is_proficient(skill)`. The script check and the game's error line name the replacement.
- **Settings, the asset library and the recent list under the old name `rust2d`** are no longer
  copied over. The old folders stay where they are.
- **Old ways of drawing that only earlier versions needed are gone** (everything not needed any
  more leaves; held items are 3D models so the look is consistent; creators work in the isometric
  view, so what you see is what the game shows):
  - **Pictures in the hand:** an item is shown in a character's hand only as its own 3D model. An
    item without one is still held (it counts in play) but isn't drawn; the item form's *Held*
    section (*Picture in the hand*: a picture, hold point, orientation, size, hand) is gone, and
    so are a prop's *Carried* marks. A carried prop (*Carry prop*) fills both hands; it is drawn
    when it has a 3D model (see *Gameplay*). The example's and the starter library's items all have
    their own models: they look as before; their old *held* entries were taken out of the files.
  - **What was left of sprite-sheet figures and props:** a prop's *Pictures from four sides*, its
    *Animation* (a picture cycling through frames: a 3D model, or an *Effect* with a sheet's
    animation, does that now), the wall sets of earlier versions, and a look's old figure (a
    character without a 3D model shows the mannequin). Files that still have these fields load;
    the fields are skipped (props converted from animated tiles of 0.20 show their first frame).
    Old figure sheets keep loading as plain sprites.
  - **The top-down view of the map tab** (*From above*): maps are edited in the game's isometric
    view only. The game's map screen and minimap are unchanged.
  - **The old Meshy pipeline for 2D figures** (the scripts of 0.16 / 0.17). The editor's
    *Generate art* keeps its icons, portraits and pictures.
- **Mana:** what was left of it since spells use slots (0.30) did nothing and is gone: a spell's
  *mana*, *cooldown* and *skill*, the project's *Mana at level 1* / *Mana regained per second*
  and *Mana per level*, a character's *max mana* / *mana regained*, and the mana of the hero and
  of companions in save games (a 0.35 save loads; its mana is skipped and not written again).
  Files that have them load; the fields are skipped and vanish on the next save. The action *Add
  mana* is no longer offered (it still does nothing where a map has one); the script functions
  `mana()` and `add_mana()` are removed (see above: a script calling them fails with the
  replacement named); the `level_up` hook's `mana` stays, always 0. The companion window's mana
  and spells lines, which never showed, are gone.
- **Save games of 0.27 and older** are no longer brought up to date: a save without the SRD's
  ability scores keeps 10 in each (a save written by hand for a test too), an inventory written as
  `{item: count}` (0.11) no longer loads, and the equipped weapon of 0.11's saves is skipped.
- **Prop frame offsets** of definitions and maps are no longer turned into named states when a
  project loads (0.35 had saved them as states): a lock that *opens to a frame* works as it did,
  as a frame offset.
- **The Tiled and Aseprite imports are gone** (*Import…* of Tiled maps and Aseprite sheets):
  maps are painted in the editor, sprite sheets come in as pictures (*New…* from a `.png`, then
  cut into frames on the sheet's tab). A sheet's named frame ranges (*Tags*) stay and are still
  read and offered.
- **Files of 0.35's sharing formats are read but no longer written:** asset packages (0.35's
  `.r2dpack`), plugin files (`.r2dplugin`) and the starter library file (`.r2dlib`) are all read
  as packs; what the editor writes is the one pack format (a zip, also `.r2dpack`), which a 0.35
  editor can't read. The release's starter library is such a pack.
- **What the 0.35 editor had and the new one hasn't** (each in the manual's place no more): the
  mode tabs and the ribbon (tabs side by side instead), the map editor's minimap (the World view
  shows every map), the map dropdown, Ctrl+M and Ctrl+PgUp / PgDn between maps, the status bar's
  tile, zoom and map size, the Problems window's filter by severity and area, the *Repository*
  badge, play-tests from the selected spawn point (*Play here* plays where the map is looked at);
  the decorations' *Erase* brush (scenery is selected and deleted), the Build tool's own *Save as
  structure* (the Select tool's), a structure's *Done* / *Cancel* bar (its tab is the structure),
  *Add from library…* in the palettes (the Library tab), the palette's *Recent* row and [ ]
  stepping, *Place more like this*, *Go to <map>* on a portal, a Transition tool of its own
  (transitions are drawn with Zones); a sprite chooser that drags over cells, *Edit art* and *+
  New blank icon*, a UI skin's own preview (a skin shows in the title screen's and the dialog
  line's previews), the material's *Preview next to* / *Swap*, *Draw a new one* and *Size*, the
  factions' *Members* list, the item preview held by any model and its *Numbers*; joints of a
  rig template dragged by hand (moved by numbers), *Customize this one…* for a placed character
  (the Inspector's fields); *Save & check*, *+ Cutscene* and *Play as cutscene* for a script
  function, the *Play cutscene* action's *Preview*; the pixel editor's *Select frame* tool and
  frame grid; the asset library's own window (open its folder as a project) and its *Script
  functions* dialog; a plugin's *Export…* as `.r2dplugin` and *Send to library* (packs carry
  plugins); the editor drawing Chinese, Japanese and Korean text with the project's fonts.
- **Graphics:** the game and the editor need DirectX 12 or Vulkan on Windows, Vulkan on Linux and
  Metal on macOS (web games: WebGL 2) instead of OpenGL 3: a computer whose driver has only
  OpenGL, or a virtual machine without 3D acceleration, no longer runs them (see *Gameplay*,
  *System requirements*).

### Engine
- **The engine draws with wgpu** (Vulkan, Metal, DirectX 12) through a platform layer of its own,
  `crates/gfx`, instead of macroquad: the window (winit), drawing, text, input and sound (kira).
  The drawing functions keep their names, shaders are WGSL. The game can be drawn into any number
  of views inside another program (part 1 of the editor's rewrite; `Documentation/architecture.md`,
  *The platform layer*).
- **The editor** is egui 0.37 on the engine's own renderer; its logic lives in `crates/editor-core`
  (no window needed; part 2) and its window in `crates/studio`. Its forms are made from the
  engine's own types (feature `schema`; `cargo run -p rustpg2d-engine --features schema
  --example schema -- item` prints a kind's JSON Schema).
- **The agent server runs without a window:** `rustpg2d-editor --headless PROJECT --mcp PORT`
  opens a project and serves every agent tool where there is no display; map pictures, model
  sheets and model checks need a graphics device, which it asks for without a window (a software
  renderer only with `RUSTPG2D_ALLOW_SOFTWARE=1`), and without one they say so.
- **An agent builds a game, as a check:** `crates/studio/examples/mcp_build.rs` makes an empty
  project, starts the editor's agent server on it without a window and builds *Lantern Glen* with
  the tools alone (two maps joined by a transition, library assets and the starter pack, a chest
  with states that gives an item, a character with a dialog and a choice, a quest with two steps,
  a script called by an event, a German translation), checks it, takes a picture of each map and
  plays it through with `play_test`: the hero talks, takes the quest, opens the chest, crosses to
  the second map and the quest is done, read from the game's `status` lines. `scripts/ci/smoke.sh`
  runs it. The autoplay's `talkto` takes names with spaces (`talkto Warden Elm`).
- **Rhai has its default features on every target:** the web game adds Rhai's `wasm-bindgen`
  feature (hash seeds from the browser, the clock from `performance.now()`), where it used `std`
  and `no_time` before; scripts give the same results on the desktop and in the browser.
- **Every editor command is checked:** `crates/editor-core/tests/every_command.rs` applies, saves,
  undoes and saves each command of the registry on a copy of the example and compares the files
  byte for byte; `mcp/coverage.rs` checks every agent tool against the commands (a new command
  needs a line in both).
- **The web game** is built with wasm-bindgen: the runner is the pair `rustpg2d-game.wasm` +
  `rustpg2d-game.js` (`cargo xtask-web` writes it into `target/web`), and it no longer links with
  `--allow-undefined` (macroquad's loader needed it).
- **Automated runs:** the web game's `?autoplay=` starts the SRD dice at seed 1 like the desktop's
  `RUSTPG2D_AUTOPLAY`, so a web run rolls what a desktop run rolls; autoplay's `press`, `pad`,
  `click`, `rclick`, `clickenemy` and `talkto` wait while the screen fades in (at most a second),
  so a key pressed at the start is no longer lost. The `model_sheet` example says what is missing
  without a graphics device, and that `RUSTPG2D_ALLOW_SOFTWARE=1` lets it render on a software
  renderer.
- `RUSTPG2D_FIXED_STEP=SECONDS`: every frame of the game takes that long whatever the real clock
  says, so a scripted run draws the same frames every time.
- `RUSTPG2D_ALLOW_SOFTWARE=1` lets the game start on a software renderer (tests, CI); without it
  a machine without a graphics driver gets a message.
- New in the engine's API for an editor that shows the game itself: `Game::step` and
  `Game::thing_under_pointer` (its clock by hand, what a click would open), `map::MapSettings`
  (what a map is besides its ground and what stands on it, for forms), `Assets::load_sheet` (one
  picture read again), `ScriptHost::compile_check` (a script checked before it is saved) and
  `Game::raise` (an event raised for a thing as if it had just happened), `Game::raise_one` with
  `EventAt` (one event of a thing alone: *Try it*), `Game::add_stand_in` (a thing of a definition
  put beside the hero in the running game alone: *Try it* of a definition placed nowhere) and
  `render::shared` (what the editor has
  loaded, shared with the game it plays: off in the game's own binary). Two new
  optional fields: a light's place and a prop's picture offset (unset, everything is drawn as
  before).
- More for the editor: the action `Action::Off { action }`, appended (an action switched off: the
  runner skips it; a map or definition holding one can't be read by versions before this),
  `Game::draw_dialog_preview` (the dialog box drawn for a line and its answers),
  `Game::console_lines` and `Game::script_errors` (a failed reload's errors are kept),
  `Assets::draw_on_furniture` (someone using furniture, shared with the runtime), and
  `gfx::audio::set_loop_region`. New optional fields, left out of files while unset:
  `SoundDef.loop_from` / `loop_to` (seconds), `HookDef.enabled` (a hook's entry switched off),
  `EntityInstance.text` (what a placed thing says; collected for translation). The script API's
  version is 0.36 (`self_text()` is its first function).
- The Play tab's *Own window* refuses a game runner built from another engine version than the
  editor (rebuild it with `cargo build -p rustpg2d-game`), as the agents' `play_test` warns.
- The test script of the editor clicks controls by their names (`clickon LABEL`, `hoveron`,
  `where`, `labels`), found through egui's accessibility tree in the running window, instead of
  coordinates read off a screenshot. A script's bare `publish` (and other words with their words
  left out) no longer stops the editor, nor do `mapclick` / `mapdrag` / `maphover` while no map's
  tab is shown (it says so). `map.new NAME [W H] [GROUND]` and `map.resize W H` are commands of
  the editor. `click` and `clickon` take `shift`; new words for the settings pages (`factions`,
  `hooks`, `start`), the Play tab (`playconsole`, `playerrors`, `playinspect place|definition`),
  the Library tab (`library look|filter|search|kind|tag`, `packs wait|stop`), the dock (`above`)
  and the workshops; a window a script drives keeps the keyboard whatever window has the
  system's focus. Also `spell` (a spell's area), `prop size N`, `windows places`; `watch`
  covers script tabs; `[script]` adds `:line=N`, `[mapview]` `at=X,Y`, the status line
  `notices=N`; command words take double quotes.
- Tests of every crate get a home of their own: a cargo test binary uses a folder under the
  temp folder for the per-user folders (`paths::under_test`) and never reads or writes the
  settings, asset library or saves of whoever runs it. `cargo test` also compares the map view's
  picture of the example's house with `crates/studio/tests/golden/map_house.png` on a graphics
  device, and reads 0.35's asset package, plugin file and starter library file
  (`crates/engine/tests/fixtures/packs/`).
- The editor keeps a definition's folder, tags, notes and favourite mark in the project's
  `editor/meta.ron`.
- Removals in the game's own commands: autoplay's `status` prints the hero's model in `player=` and
  the chosen figure in `creator=`, `npcs=` no longer ends with `@`, and `held=` no longer ends a
  hand with `/back`. The top-down view's script word `mapopt above` is gone. The old Meshy
  pipeline lived in `scripts/art/meshy/`.

### Maintenance
- The downloads (AppImage, Flatpak, Windows zip, macOS app) carry the new editor,
  `rustpg2d-editor`; on Windows it needs DirectX 12 or Vulkan instead of OpenGL 3.
- **The switch-over:** the new editor took the old one's name (package and binary
  `rustpg2d-editor`; its folder stays `crates/studio`), the 0.35 editor (`crates/editor`) was
  deleted, and the starter asset library and its history moved to `assets/` at the repository's
  root (`assets/starter_library/`, `assets/starter_history.ron`).
- The Flatpak's (and AppImage's) window is grouped with its desktop entry (`StartupWMClass`);
  exported games' entries name their window too.
- Clippy for the web game (`cargo clippy --locked --target wasm32-unknown-unknown -p
  rustpg2d-game -- -D warnings`, part of the required CI job) is clean again.
- The example and the starter library no longer carry the unused held-items sheet
  (`sprites/held.png`); held items are 3D models.
- The release's starter library is a pack, `rustpg2d-starter-library-X.Y.Z.r2dpack`, written by
  `cargo xtask starter-pack` / `xtask dist` with its `index.ron`; CI, the Release workflow
  (`SHA256SUMS`, the release's files) and the Packages check use it (was
  `rustpg2d-starter-library-X.Y.Z.r2dlib`).
- **Kept pictures of the editor's main screens:** `cargo test` draws the home screen, the
  Overview (dark and light), an item's tab, the items' cards, the Rules page, the Library tab,
  the Problems and History panels, a script's tab and a map's tab with the real window code and
  compares them with `crates/studio/tests/golden/screen_*.png` (on the graphics device the engine
  draws with; skipped without one unless `RUSTPG2D_GPU_TESTS=1`, as CI sets). One set of pictures
  passes on a graphics card and on Vulkan's software renderer; a failing picture is written beside
  the kept one with its difference, and `RUSTPG2D_BLESS=1` writes them anew. Also tested now: 0.35's
  files opened as a whole project in the editor, checked, saved and read again, and the Play tab's
  bar and State panel.

## 0.35.0-alpha.1 — 2026-11-26

### Isometric view
- **The world is isometric** (`render/iso.rs`): the square grid of the maps is shown as 2:1
  diamonds seen from the south-east and 30° above, in the tradition of the western isometric RPGs.
  Maps, collision, pathfinding, the fight grid and save games are unchanged: only the drawing and
  the controls turn. What lies flat (the ground, flat decorations and props, the fight's tiles and
  areas, the light map) is projected; what stands (characters, props, trees, health bars, emotes,
  speech bubbles, markers, damage numbers) stands upright at its feet. Characters are rendered 30°
  from above and turned to the diamonds' axes. Props wider than a tile are drawn in front of or
  behind characters by their footprint (the *Hitbox*). The map's border fades into its background.
  **Breaking (look):** every project now shows isometrically; square-cornered pictures (houses,
  walls, furniture) stand upright until their isometric art replaces them (the next parts of the
  0.35.0 roadmap).
- **Controls follow the screen**: the movement keys and the stick walk up, down, left and right on
  the screen (up = the map's north-west); the fight's cursor keys and photo mode's camera too.
  Clicking picks the character or prop drawn under the cursor.
- The black filler around rooms (`black_void`, `dungeon_void`) is a flat prop now, so rooms end in a
  straight edge.
- Autoplay `status` prints `view=iso:ZOOM@X,Y`.

- **The editor's map is isometric too**: the canvas draws the map as the game does (diamonds,
  upright props and characters in depth order) and every tool works on it: painting, placing,
  selecting (by what is drawn under the cursor), regions, zones, structures and paste previews.
  **View › Top-down** (I, editor script `viewopt topdown on|off`) shows the old flat view for
  painting large areas.
- **Props as 3D models**: a prop (or one of its states) can show a model from *Database › 3D
  models* instead of its picture, rendered from the isometric angle and cached like the figures;
  its origin stands on the middle of the hitbox. Props with a model, or with *Pictures from four
  sides* (west, north, east), **turn** in quarters: placed props by their *Facing* (R in the editor),
  decorations by R / *Turn* in the Decorations tool (kept in the map file's decoration state, so
  maps load in older versions); the hitbox turns with them. Editor script `turn`; `status decor=`
  ends with `:turnN`.
- **Walls as blocks, cut away in front of the hero**: props *Drawn as a block* (a height in world
  pixels) are drawn as boxes on their hitbox with their picture on the faces, so a line of wall
  pieces is one wall and counters are solid; blocks between the viewer and the hero are cut down to
  a stub. The starter library's and the example's building and dungeon walls, windows and pillars
  (48 px) and the counter (20 px) are blocks: interiors no longer show staircases. `status view=`
  adds `walls=DRAWN/CUT`.
- **Softer figures** (the first part of *Painted figures*): the figure kit's people, their hair,
  outfits and hats and its creatures are smoothed from their voxels into round shapes (the kit's
  build runs Blender: `smooth.py`; colours, bones and pieces stay as they were), and the renderer
  lights 3D models softly, a warm sun from the north-west over a cool sky like the pre-rendered
  props, instead of three cel bands; the outline is half as dark and figures cast a soft shadow on
  the ground.
- **Buildings from walls and a roof** (`building.rs`, `PropDef.building`): a prop's *Building*
  section describes a house by its measurements (the hitbox is its footprint; wall height; a gable,
  hip, shed or flat roof with its ridge, pitch and overhang; pictures tiled over walls, roof,
  gables, a base and the trim; doors and windows along its walls; chimneys) and the engine builds its
  3D model, drawn and turned like a prop's model. The prop form shows a plan where clicks add
  windows, doors and chimneys beside a live preview of the model. The example's and the starter
  library's houses and the chapel are buildings now (same ids, hitboxes and portals: maps are
  unchanged). Big models (96 px and taller) keep textures of up to 512 pixels.
  Editor script `bshape PROP off|RON`; editor `status` prints `buildings=`.
- **Thin walls for interiors**: the starter library has thin versions of its plaster, timber, grey
  stone, window, lit window and stained-glass walls (`*_thin`: 8 px deep on a tile's bottom edge,
  snapped to 32 px; `*_thin_side`: on a tile's right edge, snapped to 8 px). The example's
  interiors have a thin back wall along their north and west sides (the window pictures where they
  were) instead of two rows of wall blocks and black at the side; the front stays open, the exit
  doors lie flat at the front edge. The tavern's upper floor: the guest rooms reach the corridor,
  thin walls between them, one corridor wall with the four doors in it. The *Front Door* and the
  *Door* (`room_door`) are thin blocks now (32 x 4 px, 46 px high): they stand in a wall's line,
  and a lockable door in a building's doorway (Halvar's house) covers the building's own door
  instead of standing beside it.
- **Shadows and see-through cover**: still 3D models (buildings, props with a model) cast a
  shadow on the ground toward the lower right, rendered with them. Props, trees and buildings drawn
  in front of the hero, a companion or a hostile character within 12 tiles fade to a third while
  they cover them on the screen (a quarter of a second in and out); models hanging in the air (a torch on a wall) cast
  no ground shadow. Autoplay `status` prints
  `cover=N` (props see-through now).
- **Fences that run along their line**: the starter library's *Fence section*, *Wooden fence* and
  the fence ends are thin blocks (32 x 4 px, 28 px high) showing their picture, *Fence section
  (north to south)* (`fence_section_side`) is the same fence across a tile's middle, and the hedge
  is a low block. The village's cemetery, the farm pen and the fields have fences on all sides
  instead of top-down post pictures.
- **The first isometric props made with Meshy** (a first batch, 280 credits): the windmill, the
  bell tower, the produce, fish and bread stalls, the notice board, the statue and the bench, plus
  the pilot's well, anvil and tavern table, are 3D models in the starter library and the example
  (`<prop>_3d`; same prop ids and hitboxes, the model's front edge where the picture's was). Made
  from a concept picture (the old picture and an approved pilot concept as references) and
  image-to-3D, fitted in Blender (squared to the grid, the south side found by comparing outlines,
  scaled to a height in pixels).
- **Isometric props from Meshy: furniture, workshop and village props** (about 1,560 credits): 40
  more props are 3D models (chests, chairs, stools, beds, tables, shelves, racks, the pews and
  the altar, the smelter, bellows and grindstone, the cauldron and alchemy table, gates, the
  tent, the watchtower, the fountain, the boat, carts, troughs, hay, wood and laundry), with
  models for the states that look different (an open chest, an open or destroyed gate, the
  glowing shrine, a broken crate); chairs, stools and beds share one model turned for each of
  their props. Furniture made a model no longer draws its old blanket or chair back over the
  sitter or sleeper. The fit compares the concept's outline and colours to find the model's front.
- **Painted nature and small things**: the starter library's 72 trees, bushes, herbs, rocks, ore
  veins, crystals, cacti, stalagmites, barrels, pots, sacks, signs, graves and other round or
  small props are painted pictures at the isometric angle and light (`sprites/painted/<prop>.png`,
  sheets `<prop>_painted` at twice the world's pixel density; 368 credits), with their states (a
  stump, a picked bush, a mined-out vein, a broken pot). Same ids, hitboxes and heights; the
  example's forest, village and mine use them.
- **Painted ground**: 42 ground materials of the starter library (grass, meadow, dirt, sand,
  snow, cobblestones, flagstones, floors, carpets, water, lava and more) are painted textures in
  the same style (`materials/painted/<id>.png`, 128 px, seamless; water, swamp, waterfall and lava
  keep their animation in four frames; 172 credits). Each texture keeps the old one's layout and
  the size of its stones, planks and tufts. The black fillers stay as they were.
- **The village's east gate**: the gate is as wide as the opening in the wall again (its model
  was drawn a quarter too small), wall blocks reach it on both sides instead of two flat chimney
  pictures, and the two guard towers beside it are the 3D watchtower instead of top-down tile
  pieces (posts, rails, roof slopes, ladders).
- **Torches that hang on any wall**: the starter library's *Wall Torch* (`wall_torch`) is a 3D
  model of an iron bracket with a burning torch (and a burnt-out one for its *out* state; 68
  credits) that hangs at wall height, its back to the wall. Placed in front of a wall as a
  decoration it doesn't block the floor; R turns it onto a west wall. The mine's torches are
  plain wall blocks with a separate torch now, instead of wall pictures with a torch painted on.
- **The mine's walls**: its rooms have wall blocks on their west sides too (and the corners between),
  like the north walls, and the black filler (`dungeon_void`) is a plain dark picture: its old
  tile had a grey border that drew a grid over the empty spaces.
- **Fences and farm plots in 3D**: *Fence section* (and its ends, the *Wooden fence* and the
  north-to-south piece) is a small 3D fence of two rails between posts, *Wooden post* a corner
  post, both in the painted wood; *Soil plot* is a low raised bed of tilled earth with furrows
  instead of an upright picture. Built by a Blender script, they line up exactly on the grid. The
  wheat, carrots and pumpkins are painted in their three stages (36 credits).
- **Structures look as in the game in the editor**: the preview while placing (and pasting) draws
  the structure's painted ground, models, buildings, wall blocks and turns, see-through; the
  palette, the Database and the library show thumbnails rendered the same way.
- **Structures are edited on the map canvas**: *Edit on the map* (Database › Structures; a new
  structure opens there at once) opens it as a small map with every map tool; a bar over the map
  saves it back (*Done*, Ctrl+S) or leaves it (*Cancel*). The top-down grid editor and its editor
  script commands (`sttool`, `stpaint`, `stsize`, …) are gone; `stedit ID`, `stdone`, `stcancel`
  replace them.
- **2D-only editor tools removed**: *Generate art › Prop* (top-down pixel props; the agent tool
  `generate_art` lost its `tiles`) and wall sets (*Wall pieces* in the prop form; the Decorations
  tool's *Line* places the chosen prop on its grid). Old projects still load: `PropDef.pieces` is read
  and ignored.
- **The sprite editor's character-sheet layout removed** (characters are 3D models): *Four-facing
  rows*, the animation panel with its onion skin and playback, the row tools (copy, paste, clear,
  mirror Left → Right, fill idle & hurt) and the editor script commands `pxanim`, `pxplay`,
  `pxonion`, `pxrow`, `pxfill`; `edit_frames` lost `mirror_rows` and `fill_standing`.
- **Obsolete 2D art removed**: the old ground textures the painted ones replaced (the example's 28,
  the starter library's 42), two unused tile pictures and the `biomes` / `trees_small` sheets no
  prop uses any more.
- **Props shown as models have pictures of their models**: each prop that is a 3D model or a
  building has a picture rendered from it, a frame per state (`sprites/prop_pictures/<id>.png`,
  sheet `<id>_picture`), so the editor's lists show the model and the game's sizes match it; the old
  2D pictures they replace are gone (the eleven house pictures, the chairs and the sawhorse).
  Editor script `propictures [PROP]`.
- **The Build tool (B)**: *Walls* dragged along tile edges (thin walls and fences on the edge,
  north-to-south runs turned a quarter by themselves; thick walls fill the tiles), *Room* (drag the
  floor: painted, with back walls or walls on all sides and a doorway) and *House* (drag the
  footprint: a new building prop in the look of another, sized to it, door and windows laid out).
  Wall blocks turn like models now (one wall prop serves both directions). Placing a prop snaps it
  by its hitbox's width.
- **Building made easier**: *Walls* are painted (the wall follows the mouse round corners; Shift
  draws a straight line; right-click takes a piece away); houses get 1 to 3 **storeys**; a house
  dragged against another one becomes its **wing**, the two joined under one roof (an L- or
  T-shaped house: `BuildingShape.joins`, the roof running on into the other's, each model hiding
  what the other covers through hidden depth-only geometry, `Model::occluder`); the new **Roof**
  mode puts a roof alone over a room of walls (`BuildingShape.walls = false`, *Roof only* in the
  building form; *With a roof* in the Room mode); the new **Doors** mode clicks a door or window
  into a house's wall, or a door (an entity that opens), a window piece or a gap into a wall,
  right-click takes it away; **Save as structure** keeps what was built on a map as a structure in
  one click. Wall lists show only walls (no benches or carts).
- **The last top-down art painted** (Meshy, 252 credits): fire and light props with a picture per
  state (campfire, street lamp, oven, hearth, fireplace, forge, brazier, candle stand, torch, lantern,
  candle ledge), doors, the cave mouth, cobweb, prison bars, iron railing and rope; painted textures
  for every wall block and the buildings' walls, roofs, doors and windows (`painted_walls`); a livelier
  grass; rock for the cliffs (*Dark rock wall*). The cart and the market stall are 3D models.
- **Library structures rebuilt for the isometric view**: the town house, brick shop and stone
  watchtower are building props, the lookout tower the watchtower model, the dungeon rooms and the
  prison cell have standing walls (torches hung on them), the iron fence and hedge stand up, the pens
  and the graveyard use the 3D posts. Tile-era pieces nothing needs any more are retired: roof
  tiles, eaves and chimneys, trunks, the lookout's rails, decks and ladders, the tall fence post,
  the blue bed and the lawn patch (*Update asset library* offers to remove them).
- **Generate art: Prop / building 3D model** (*Assets › Generate art…*, agent tool `generate_art`
  kind `prop`): a concept from the prop's picture and description, then a Meshy model stood on the
  ground (`model::stand_on_ground`) and sized to the prop's hitbox, the prop showing it and its
  pictures rendered from it: creators make props the way the library's were made.
- **Weak spots fixed**: the plaster walls repainted as single tiles (no beam grid; the plastered
  houses use plain plaster, the beamed plaster stays on the interiors' walls, one beam along their top); the chimneys' picture is their
  brick body alone (its cap's black corners showed on every side); the iron
  railing and the prison bars are 3D pieces (they turn, and the Build tool draws them as walls); the
  rock walls are a rocky 3D tile with an uneven top (`rock_cliff_3d`) instead of flat blocks; picture
  shadows start under the middle of what is painted, so props no longer seem to float (Mira's
  fireplace, the mill's sacks, the mine's rocks).
- **Fences fixed**: the graveyard's north-south fences were drawn half a tile beside where they stand,
  so they covered the moonpetals of Pip's quest and blocked the tiles inside; the village's
  graveyard and pen, and the *Fence, vertical*, garden, pen and graveyard structures, now use the
  east-west section turned a quarter on the tile edges, as the Build tool lays them, and their
  corners meet on one post. The graveyard is a tile wider and longer, so both moonpetals can be
  reached; *Fence section (north to south)* stands across its tile's middle again.
- **Village look**: the red roofs repainted as even shingles (no stripes), the tavern's walls as a
  calm half-timbering over a larger area (`painted_large`), the plastered houses' doors and windows
  cut out of their plaster (`painted_openings`: no patches on the walls), the timber laid out on an
  exact grid (whole braces, no seams); every fence section carries a post on both ends, shared with
  the next one, so corner posts are no longer needed (the village's graveyard and pen lost theirs);
  the square's signpost moved out from behind the fish stall (Meshy: 16 credits).
- **Counters** (`PropDef.counter`, *Counter (a market stall)* in the prop form): using one talks to
  whoever keeps it (a merchant with a shop beside, in front of or behind it, or anyone standing in
  it), from its front; its own triggers run only when nobody keeps it. The library's four stalls are
  counters with a "No one is tending the … stall right now." dialog (German too).
- **Right-clicking a market stall talks to its merchant**: a right-click on a counter (above) goes
  to the one keeping it; a merchant right behind a stall at least a tile and a half wide is always
  talked to from its front, across the counter (the hero no longer stops beside them at the back or
  the side). Before, the stall itself was the target and the talk often didn't start.
- **3D props sit on the ground**: a soft contact shadow under every still 3D model that stands
  on the ground (`iso::contact_shadow`, `Models::ground_rect`), in the game and the editor; a stall
  on thin legs no longer seems to float (its cast shadow falls only to the lower right).
- **Pictures cast shadows**: props drawn as pictures (painted trees, rocks, lamps) throw a ground
  shadow along the sun like the 3D props, in the game and the editor; `PropDef.shadow` (*Casts a
  shadow* in the prop form) turns it off (the library's *Window glow*).
- **Hand-drawn roofs**: the Roof mode paints a roof's tiles by hand (or fills a house of walls with
  one click) and *Build roof* covers any shape: the tiles are cut into rectangles, joined so their
  roofs meet in valleys, as high as the walls under them. Roofs alone were drawn too big (their
  model measured from its lowest point, not the ground); joined buildings no longer show a crack
  where they meet.
- **Structures on the canvas** show only what a structure keeps in the right panel (no music,
  weather, lighting, edges or triggers).
### Visual scripts
- **Script functions made of nodes** (`defs/visual_scripts.ron`, first part): a visual script is a
  function whose nodes are the script API's functions (a step on the flow, or a value such as
  `has_item`), *Start*, *Return*, *If*, *Sequence*, *Repeat*, *For each*, values, maths,
  comparisons, and / or / not, joining texts and local variables, wired from pin to pin. Saving the
  definitions writes them as Rhai into `scripts/visual_scripts.rhai`, so the game calls them like
  any script function. Problems (a missing function, a value of the wrong kind, a result used
  before its step) make a function that does nothing and says why. Ids typed into the nodes are
  renamed with their items, sounds and maps, and visual scripts travel through the asset library.
  The editor's *Nodes* tab follows; AI agents write them with `upsert_def` already.
- **The Nodes tab** (beside *Events* and *Database*): the visual scripts with their name, function
  name, parameters and result on the left; the canvas in the middle (right-click or Space opens the
  palette of nodes, grouped like the scripting chapter and searchable; drag from pin to pin to link,
  into empty space to add a linked node; values typed into unlinked inputs, with the project's ids
  offered for items, sounds, maps…); the selected node's help, the problems and the generated Rhai
  on the right. *Convert to text script* hands a function over to a text script. Undo, *Problems*
  and quick search (Ctrl+P) know visual scripts. New manual chapter: *Visual scripts*.
- **Node groups**: select nodes and *Group into a function* (Ctrl+G): they become a new visual
  script, called in their place; values linked in become its parameters, one value used outside its
  result. *Open* (or a double-click) goes into it. Ctrl+C / Ctrl+V / Ctrl+D copy, paste and
  duplicate nodes.
- **The example's visual scripts**: Brother Ansel's daily blessing and the giant rats' count are
  built from nodes now (also in the starter library). Visual scripts travel through the asset
  library as assets: a character whose trigger runs one brings it along.
- **The script API table says what each function gives back** (`-> Bool`, `=> Num` for those that
  also act), checked against Rhai's own signatures by a test.

### Lycanthropes with two forms
- **Change shape** (new action; `change_shape()` and `own_shape()` in scripts): a character takes
  the shape of another character definition until it is changed back, by default keeping its hit
  points (the SRD's shapechangers); dying in the shape, it dies in its own. Without that it works
  like *Polymorph*: the shape has its own hit points and the old ones come back.
- **Characters hear the clock**: *Time reached* and *Map enter* now also reach a character's own
  triggers (placed or its definition). A character's *Map enter* triggers also run when a save game
  is loaded, since what they do to it (a shape) isn't saved.
- **The starter library's lycanthropes** (werewolf, wererat, werebear, wereboar, weretiger) turn
  into their animal form at dusk, on a map entered at night and when a fight starts, and back at
  dawn and when a fight ends by day. Adding the human form from the library brings the animal form
  along. Their hybrid forms and figures are retired (two forms only).
- The script API is now version 0.35 (plugins can ask for it).

### Fixes
- **Prone after a fight:** characters (and the hero) knocked prone in a fight stayed prone once it
  ended, crawling at half speed, because standing up happens at the start of one's turn. Everyone
  in the fight now stands up when it ends.
- **Companions in another shape** (*Polymorph*, *Wild Shape*, *Change shape* without its hit
  points) stored the shape's hit points when the map changed or the game was saved, and came back in
  their own shape with those: a free heal or the beast's few. They now keep their own.
- **Held after a fight:** a hero (or character) grappled, or caught in a net, when a fight ended stayed
  held with speed 0 and no way out, e.g. after killing the last enemy while it held them. The end of
  a fight now lets everyone go (a spell's restraint keeps its own time).
- **Leaving the map during a fight** (a *Teleport* in an event) skipped the fight's end: conditions
  stayed, fallen companions weren't stood up and a frenzy's exhaustion was skipped. It now ends like
  any fight (without the old map's *Fight ends* triggers).
- **Long action bar lists** (*Use*, *Cast*, class actions outside fights) grew past the bottom of
  the screen over the bar. They now show what fits and scroll with the wheel and the selection.
- **Character window lists:** the mouse wheel didn't move through the *Spells* tab's spells or the
  *Sheet* tab's features, and once a long list had scrolled, a click picked the wrong row. The wheel
  now moves the selection (the list follows), and clicks pick the row under the mouse.

## 0.34.0-alpha.1 — 2026-11-23

A **pre-release (alpha)**: *Studio Comfort* (cut-scene timelines, the Database table view, test-play
from here, the animation editor), dragons rebuilt after a reference model with beating wings,
monster sizes fixed, and a cleanup of unused files that also keeps exported games small. Expect
rough edges.

### Better creatures
- **Dragons that look like dragons.** The starter library's dragons (wyrmling to ancient, all ten
  colours, the wyvern and the pseudodragon) are rebuilt in the voxel kit after a reference model:
  the chest carried high, an S-curved neck, a long head with jaws and swept-back horns (curling on
  the grown ones), wings with finger bones raised over the back, spines and a spade tail. A new
  rig template, **dragon**, makes the wings beat in idle and walk and flare when it attacks.
- **Monster sizes fixed.** Six monsters of the starter library missed their SRD size class (their
  ids were split in the kit's size lists) and were drawn at the wrong size: the young red, adult
  white and ancient silver dragons (1.5, 2 and 3 times too big), the giant owl, the polar bear and
  the killer whale; the plain owl was a third of its size.
  Ancient dragons (Gargantuan) are now half again as tall as adults (Huge), as the size classes say.

### Smaller games
- **Clean up unused files.** *Assets › Clean up unused files…* lists the 3D models, sprite sheets,
  sounds, materials and fonts a project has but nothing uses (no map, definition, setting, script or
  plugin names them), and stray files in its asset folders, with their sizes. Ticked ones are
  deleted after a backup beside the project. The window also opens by itself when a project or the
  editor closes and there is something unused; what you keep is remembered and not offered again.
- **Exports leave unused assets out**, with their definitions, so a model imported and never used
  no longer ships with the game.
- The example game is cleaned up: nine sounds, materials and sheets it never used are gone (they stay
  in the starter library).

### Studio Comfort
- **Cut-scene timelines.** Cut-scenes can be made on a timeline instead of in a script: the new
  Database tab *Cut-scenes* (`defs/cutscenes.ron`) holds tracks for actors, the camera, dialogs,
  sound and music, pictures and the screen, each with actions at moments in seconds. A cue
  *waits* (the scene holds until a dialog is closed or a walk arrives) or runs alongside.
  - **On the map:** *Edit timeline on the map* opens the timeline under the map view. Drag cues
    to move them, click one to edit it; moving the playhead shows where each actor stands and
    the camera's frame at that moment.
  - **Play from here** play-tests the cut-scene from the playhead: what came before is done at
    once (walkers placed, camera and pictures moved), then it plays on. The game takes
    `--cutscene-at SECS`.
  - *Play cutscene* and `cutscene("id")` take a cut-scene's id (a script function of that name
    still works).
  - New action **Run alongside**: its actions run next to the event's, which goes on at once.
  - The example's intro is now the cut-scene `intro`; the script function `intro_cutscene()` is
    gone.
- **Database table view.** *Table* on the Items, Characters, Spells and Recipes tabs shows one row
  per definition with its main fields (prices, weight, damage dice, AC, hit points, CR, XP, spell
  levels…). Sort by any column, edit cells in place, and change a column of many selected rows
  at once: set a value, add a percentage or apply a formula of `x`, as one undo step.
- **Animation editor.** A new Database tab *Animations* (`defs/animations.ron`): cels (frames of a
  sprite sheet with place, size, turn, opacity, additive blend and light, optionally moving),
  particle emitters, flashes of the target or the screen, and sounds, each at a moment. The form
  shows them on a timeline beside a preview on a target dummy (play, loop, scrub).
  - **Where they play:** a weapon's or a stat block attack's *Hit animation* on the creature hit
    (turn-based fights), an item's *Use animation*, a class action's animation, and wherever a
    sheet is accepted for an effect: a spell's impact, *Play effect*, `effect()`.
  - **Starter library:** slash (the slashing weapons), fire (Fire Bolt), ice (Ray of Frost), heal
    (Cure Wounds, the healing potions), thunder (Shocking Grasp) and buff (Heroism, the potion of
    heroism, the barbarian's Rage), with a new slash sheet.
  - `status` lists the animations playing in `fx=` (`anim:ID@x,y:SECONDS`).
- **Test-play from here.** A right-click on the map offers *Play from here* (a new game on that
  tile) and *Play from here with the test setup*: the hero's level and class, items, flags,
  variables, quests at a stage, the time and the party, kept per project. The editor writes it
  as a save and the game starts from it with the new argument `--load FILE` (no *Map enter*
  triggers, as a loaded game).

## 0.33.0-alpha.1 — 2026-11-23

A **pre-release (alpha)**: everything since 0.27.0, the SRD 5.1 ruleset (0.28 to 0.32) and *A Bigger
Library* (0.33). The editor converts older projects to the new rules when it opens them (keeping a
backup). Expect rough edges.

### A Bigger Library: the figure kit
- **Figures from pieces.** A 3D model can be a **piece** that other models wear: hair, a beard, an
  outfit, headwear, a cloak. It has the figure's bones, so both are drawn in one pose and move
  together.
  - **On the model form:** *Piece* (slot, style, the figures it fits, the slots it hides,
    *Offered* in the creator), a figure's *Own pieces* and *Figure height*. The *3D models* list
    shows *All*, *Figures* or *Pieces*.
  - **Chosen per character:** the character editor's new *Pieces* section; in the character
    creator the rows **Hair style** and **Beard**.
  - **Colours** work across a figure and its pieces by feature name.
- **Worn equipment shows.** An item's new *Shown as* names a piece style. While the item is worn
  (clothing, body armour, feet, hands, cloak, head), the figure wears its own piece of that style:
  the hero in plate armour and a helmet looks it. The library's armours, clothes, robes, cloaks,
  helmets and hoods have their style.
- **The figure kit.** The playable races of the starter library and the example are now voxel
  figures built by script, one voxel per pixel of the drawn figure:
  - **Races:** human, elf, dwarf, halfling (new bodies; gnomes use them too), half-orc, tiefling
    (new bodies) and dragonborn, men and women.
  - **Pieces:** clothes, leather armour, chain mail, plate armour, robe; five hair styles, two
    beards; helmet, hood, cloak.
  - **Size:** 80 models in 7 MB sharing one file of animations. The old models of these races and
    their 13 clip files are gone from the library; their ids stay, so characters and save games
    keep working.
  - **Sources:** `scripts/art/kit` (plain Python with numpy; `build.py`, `apply.py`, a style
    guide). A test fails when the kit changed and the library was not rebuilt.
- **Gear from the kit.** The 20 item models are voxel models at the figures' pixel size: three
  swords, spear, quarterstaff, axe, hammer, pickaxe, hoe, broom, fishing rod, torch, lantern, two
  bows, crossbow, round shield and three backpacks. The kit sets how each is held (hold point,
  direction, front), for every item that uses the model (55 in the library), and their inventory
  icons are rendered from the new models. Together 20 files in 0.3 MB (6 MB before).
- **The whole cast is from the kit.** Townspeople, guards, bandits, merchants, wizards, nomads,
  nobles, children, goblins, the troll and skeletons are kit figures now, so the people of a game
  share one look:
  - **New outfits:** apron, smith's apron, dress, tabard, doublet, rags, loincloth, and a
    skeleton's bones.
  - **New head pieces:** straw hat, baker's hat, wizard's hat (a hat brings the hair that shows
    under it).
  - **New heads:** goblin, troll, skeleton.
  - **A figure of the cast needs no file of its own:** it names a head's file, its pieces and its
    default hair and clothing colours. 53 figures use 141 files (14 MB).
  - **Clothing items show their style:** a guard's uniform is a tabard, a baker's whites an
    apron, a dress a dress.
  - **Removed:** the old models of these characters and their clip files (140 files; the model
    folders of the library and the example shrink from 49 MB and 37 MB to 24 MB), and the three
    *realistic* characters of the library, which the kit replaces.
- **Creatures from the kit.** Every animal and monster of the starter library has a model now:
  the 302 characters that stood in as a grey mannequin (the SRD monsters) or kept an old model.
  - **58 sculpted creatures** in voxels at the figures' pixel size, animated by the rig
    templates: wolf, dog, cat, rat, bear, boar, sheep, cow, horse, deer, goat, elephant,
    rhinoceros, triceratops, crocodile, frog, ape, big cats (lion, tiger), dragons (wyrmling,
    young, wingless), griffon, pegasus, unicorn, winged lion, owlbear, centaur, spider, crab,
    scorpion, drider, chicken, tyrant lizard, axe beak, bat, bird, wasp, snake, cobra, worm,
    shark, octopus, slime, gelatinous cube, ghost, wisp, four elementals, tree, shrub, mushroom,
    mimic, rug and flying sword.
  - **187 creature models** over these files: a model names a file, its size and the colour of
    its fur, skin, feathers or body. A dire wolf is the wolf, bigger and darker; the forty
    dragons are two files in ten colours.
  - **80 people-shaped monsters** as figures of the cast: giants, golems, devils, demons,
    angels, hags, lycanthropes, undead, drow, duergar, kobolds, lizardfolk and more. New heads
    (giant, fiend, imp, kobold), and **wings** (feathered or a bat's) worn in the cloak's place.
  - **Sizes** follow the SRD: a model's height times its character's size class (Tiny to
    Gargantuan) gives the drawn size, so an ancient dragon towers and a sprite is knee-high.
  - **Stand-ins:** some monsters share the nearest shape (a hydra is a wingless dragon, a
    bulette a large crocodile, a roper an octopus of stone). `MONSTERS` in the kit's `kit.py`
    says which.
  - **The example** carries only the creatures its characters use (`apply.py --used-creatures`);
    its giant rats, owl and the giant spider of the Deep Caves have their models.
  - **Size:** 58 creature files in 17 MB; the library's models are 256 files in 35 MB.
- **The example plays by the SRD at level 1.**
  - **Giant rats instead of slimes.** The slime was a creature of the example's own; the SRD has
    no weak ooze. Tilda's *Pest Control* now hunts giant rats, with its quest, achievements,
    dialogs and the German translation changed to match. The slime character is gone from the
    example and the starter library (the model stays: the SRD's oozes use it).
  - **Groups sized by the party.** Whisperwood's rat den and goblin camp, the mine's rats and the
    Wilds' fifty groups are encounters with a difficulty now: a lone level-1 hero meets two giant
    rats in the den, a level-2 hero or one with a companion four.
  - **Bosses a low-level party can face.** The bandit chief and Rook the deserter use the SRD's
    Bandit with hit points at the top of its dice (18 and 16) instead of the Bandit Captain
    (challenge 2) and the Veteran (challenge 3); Rook still begs for mercy. The lair in the Deep
    Caves holds a giant wolf spider (challenge 1/4) instead of a giant spider (challenge 1), and
    the bridge in the Wilds an ogre (challenge 2) instead of a troll (challenge 5).
  - **Still its own:** Grumbold the cave troll keeps his hand-made block.
- **Music and sounds.**
  - **Four new tracks**, made like the others by `scripts/sounds/music`: *The Old Mine*
    (`music_dungeon`), *Lanterns at Night* (`music_night`), *The Open Road* (`music_travel`) and
    *Grumbold's Wrath* (`music_boss`).
  - **21 new effects** from `scripts/sounds/make_sounds.py`: footsteps on sand, gravel, water, mud
    and ice (set on the starter materials that had none or a stand-in), menu sounds (`ui_move`,
    `ui_confirm`, `ui_back`, `ui_error`, `coin`, `page`, `quest_done`) and nine spell sounds by kind
    of magic; every spell of the library now sounds like its damage, healing or school.
  - **The example:** the village plays night music after nine (the common event *Night music*),
    the mine and the Deep Caves *The Old Mine*, the Wilds *The Open Road*; Grumbold's fight has
    his own music, and finishing a quest chimes.
  - **Licences:** `sounds/CREDITS.txt` lists every sound of the library and the example and where
    it comes from (all made for R(ust)PG2D, MIT License).
- **Fights at pits and cracks.** In the example's mine a giant rat could notice the hero in the
  air over the crack before the rat nest; the fight then put the hero onto the crack, where no
  move was allowed, and there was no way out. Now:
  - **No fight starts mid-jump**, and nobody is placed on a drop's tile when one starts.
  - **Long jumps in fights:** walkers leap a drop as part of their move (Strength score in feet
    after two tiles walked straight at it this turn, half from standing; a foot of movement per
    foot jumped). Monsters jump with their stat block's Strength.
  - **Jumps by click:** a left or right click on the far side of a drop with no way round plans a
    running jump: three tiles straight at the gap, over it, and on to the clicked spot (the locket
    in the rat nest is a right-click away).
  - **Getting away:** a fight ends at a new round when every foe is 15 tiles away from the party,
    or when no foe can walk to it, fly or shoot ("Your foes can't reach you."). A monster across
    a gap it can't cross doesn't start a fight.
- **The creator's store starts with the class's kit.** The starting equipment step has the
  class's SRD starting equipment in the cart already, so a player who is happy with it just
  starts; any part can be put back and swapped. The budget is the starting gold or the kit's
  price, whichever is more (most kits cost a little more than the average gold), so the kit
  always fits. Another class fills the cart with its own kit.
- **Animals show their side in thumbnails.** The editor's character thumbnails, the cards of
  the character editor and the Asset Library picture a model that is long from nose to tail (a
  wolf, a horse, a crocodile) from the side, fitted into the card, instead of from the front,
  where it was a head on legs. People, bats and spiders keep facing the viewer.
- **Documentation:** the screenshots of the manual and the README that show figures were taken
  again with the kit's people and creatures (21 pictures).
- **AI agent server:**
  - `model_sheet` returns a picture of a model as the game draws it (animations, facings, pieces,
    worn and held items, a backpack, colours);
  - `model_check` lists what is wrong with a model and its measures;
  - `kit_build` builds kit models and puts them into the project, with how the kit's item models
    are held;
  - `write_asset` also takes model files (`models/*.glb`); a model definition changed through
    `upsert_def` takes effect at once;
  - the kit's style guide is the resource `rustpg2d://docs/figure-kit`.
- **A model too large to draw is reported.** A model with more vertices or triangles than the
  engine draws in one piece used to lose parts silently; now it is named when it loads and in
  *Problems*.
- **For testing:** `status` prints `parts=`; the creator's status shows the chosen pieces; editor
  script commands `charset part SLOT ID|-|own`, `itemwear ITEM STYLE|-` and
  `modelfilter all|figures|pieces`; `model_sheet` (the engine example) takes `--part`, `--shared`
  and `--stand`.

### A Bigger Library: landscapes
- **Snow, desert, caves, swamp and dungeons** in the starter library, each with props, ground,
  scatter sets and structures:
  - **Props** (28, one new sheet): snowy pines, snow-capped rocks, ice blocks, frozen bushes, a
    snowman, snow drifts; small and barrel cacti, sandstone rocks, a broken sandstone pillar,
    tumbleweed, an animal skull, dune grass; stalagmites, cave rocks, glowing mushrooms and blue
    crystals (both give light); reeds, lily pads, a dead tree, a fallen log, a mossy stump, bog
    mushrooms; rubble, a broken pillar, a skull pile.
  - **Ground**: mud, natural cave rock and sandstone tiles, beside the snow, sand, frozen lake,
    oasis, swamp water and dungeon floors the library had.
  - **Scatter sets**: *Snowy woods*, *Snow ground*, *Desert plants*, *Desert stones*, *Cave floor*,
    *Swamp growth*, *Swamp water plants* and *Dungeon debris*.
  - **Structures**: *Frozen pond*, *Snowy grove*, *Oasis*, *Desert ruin*, *Cave chamber*, *Crystal
    grotto*, *Swamp pool* and *Collapsed hall*.
- **The example: The Deep Caves**, below the old mine (a crack in the rat nest leads down, a rope
  back up): caves lit only by glowing mushrooms, an underground lake with bats, a crystal grotto and
  a giant spider guarding its hoard.

### The Rules (SRD 5.1)
- **Dice, abilities and checks**: every roll in the game is an SRD 5.1 roll. The hero has the six
  ability scores, the proficiency bonus by level, the 18 SRD skills and the SRD's tools; ability
  checks and saving throws roll a d20 plus the modifier (plus proficiency), with advantage and
  disadvantage. Every check shows a line on screen ("Persuasion: 14 vs DC 13 - success") and goes
  into the journal's new **Rolls** page; the **Skills** tab (K) shows the hero's scores, saving
  throws and skills. *Database › Project › Rules* sets the new hero's scores and proficiencies.
  - Events: the actions *Ability check*, *Saving throw* (with *On a success* / *On a failure*
    actions) and *Roll dice*; the conditions *Check passed* and *Proficient in*; *Set proficiency*.
  - Scripts (API 0.28): `roll`, `check`, `save`, `modifier`, `ability`, `set_ability`,
    `proficiency`, `is_proficient`, `set_proficient`. Autoplay `seed N` / `RUSTPG2D_SEED` make the
    dice repeat; `status` prints `rolls=`, `abilities=`, `prof=` and `profs=`.
  - **Locks** are picked with a DEX (Thieves' Tools) check against their *Pick DC*; a failed lock
    can be tried again after ten minutes of game time. The lockpicking minigame is gone.
  - **Crafting**: a recipe names a tool or skill; its better results roll a check against their DC
    (a failed roll still makes the plain item), and *proficiency needed* gates a recipe.
  - The example: the hero's scores and proficiencies, a **Locked Chest** by the river (DC 12, also
    in the starter library), a Religion check at the shrine's carvings and a Persuasion check to
    haggle with Tilda after the slime hunt.
- **Races and the character creator**: the nine SRD races with their subraces (Hill Dwarf, High
  Elf, Lightfoot Halfling, Rock Gnome), their ability increases, speed (dwarves, halflings and
  gnomes walk slower), size, darkvision (dark places look dim, in grey), languages, resistances,
  traits and choices. The creator gets a second page: ability scores by standard array, point buy
  (27 points) or 4d6, the race's choices (a half-elf's +1s and skills, a dwarf's tool, a
  dragonborn's ancestry, a high elf's cantrip, extra languages) and a background.
  - **Backgrounds** are a new kind of definition (*Database › Backgrounds*): the SRD's Acolyte, and
    the example's Farmhand and Wanderer.
  - The races without models of their own reuse the library's (halflings and gnomes smaller,
    tieflings red-skinned); races name default colours for the creator.
  - **Dragonborn models**, a man and a woman (Meshy rig: they play the library's shared clips; she
    has her own walk), in the starter library and the example. His **Draconic Ancestry** colours him: the creator offers it on its
    first page (one *Ancestry* row with the preview) and the ten SRD dragons give the scales their
    colour and the clothes a darker tone of it. Any race choice can do this now: its options name
    colours for the model's colour features (*Races › Choices › Colours the model*).
  - The data comes from 5e-bits/5e-database by a new import tool (`srd_import`, pinned to a
    commit); *Player race* conditions match a subrace's race; scripts `knows_language`,
    `has_resistance`, `background`, `race_choice`; `status` prints `sheet=`.
  - Goblins, orcs and trolls are races of the world's characters only.
- **The character sheet**: the *Skills* tab (K) becomes the **Sheet**, laid out like an SRD
  character sheet: name, race, background, level, XP and proficiency bonus; scores, saving throws,
  armor class, initiative, speed, hit points, hit dice and passive Perception; the 18 skills;
  languages, proficiencies, and the race's and background's features and traits with their rules
  text (Up / Down).
  - **Levels** follow the SRD's experience table (300 XP for level 2, 900 for 3 … 355,000 for 20).
  - **Hit points** are the SRD's: 10 + CON at level 1, then per level the hit die's average (6) or a
    d10 roll (*Experience and levels › Hit points per level*) plus CON, plus what the race adds
    (the hill dwarf's *Dwarven Toughness*, a new *HP per level* race field). The max HP follows the
    CON score. **Armor class** = 10 + DEX + the worn armor's defense.
  - The HUD shows the hit points as a **bar with numbers** (`34 / 44`) instead of hearts; a UI
    skin's health colours and frame dress it.
  - **Stat blocks**: characters (and placed characters, on their own) can have an SRD stat block:
    abilities, AC, hit points, hit dice, speed, darkvision, proficiencies, languages, challenge and
    XP, from the SRD's 35 NPC templates (commoner, guard, bandit, veteran, priest, goblin, orc…)
    built into the engine, or by hand (*Characters › Stat block*).
  - Scripts (API 0.28): `armor_class`, `hit_dice`, `npc_stat`; `status` prints `statblocks=` and
    `sheet=` adds level, AC, HP and hit dice; autoplay `wintab sheet`.
  - The example's (and starter library's) villagers, guards, outlaws, the bandit chief, Rook, the
    elven ranger, the priest, the elder, goblins and orcs have stat blocks, and their XP and the
    quests' rewards are on the SRD's scale (quests 50 to 300 XP, a goblin 50, the bandit chief 450).
- **Conditions, damage types and rests**: the SRD's 15 conditions (blinded, charmed, deafened,
  frightened, grappled, incapacitated, invisible, paralyzed, petrified, poisoned, prone, restrained,
  stunned, unconscious, exhaustion with six levels) replace the status effects. They give
  disadvantage on checks, fail STR / DEX saving throws, stop or slow movement, keep a character from
  acting; prone and unconscious characters lie on the ground, the invisible are faint and unnoticed,
  a blinded hero sees a small circle, charmed characters leave the hero alone, frightened ones run.
  A condition can come with a **saving throw** that keeps it off and with **damage or healing every
  round** (6 s). Badges on the HUD and over heads, a *Conditions* line on the sheet.
  - **Damage types**: the SRD's 13, on weapons, Bolt / Blast spells, area damage and damage per
    round; resistance halves, immunity stops, vulnerability doubles. The hero resists through the
    race and armor (new armor *Resistances*), characters through their stat block (new
    resistances, immunities, vulnerabilities and condition immunities, imported for the NPC
    templates).
  - **Rests**: a **short rest** (R on the sheet, the *Short rest* action, `short_rest()`) spends hit
    dice in a window; a **long rest** (a night's sleep, the *Long rest* action, `long_rest()`) gives
    full HP, half the hit dice back and one level of exhaustion less.
  - Events: *Apply condition* / *Remove condition* (the effect actions), *Player has condition*,
    *Short rest*, *Long rest*; scripts (API 0.28) `apply_condition`, `remove_condition`,
    `has_condition`, `exhaustion`, `set_exhaustion`, `short_rest`, `long_rest`, a damage type for
    `damage_area` / `damage_around`; `apply_effect`, `cure` and `has_effect` are deprecated; the
    `effect_apply` hook gets `condition`. `status` prints conditions in `effects=`, `rest=`, and
    `sheet=` adds `cond:`.
  - The example: weapons and spells with damage types, the slime's poison (a CON save, 1 poison a
    round), Grumbold's blows knock the hero prone, the Elixir of Strength makes Strength 21 for ten
    minutes, the Swiftness Potion takes off exhaustion and frees the hero; food heals on every
    round; item texts say HP instead of hearts.
- **SRD data and attribution**: the import tool also writes the SRD's own words for conditions,
  damage types, languages, alignments, abilities and skills (the editor's hover texts; tests keep
  the engine's lists equal to the SRD's) and the NPC templates' alignments; a second run changes
  nothing. Every export carries `SRD-5.1-ATTRIBUTION.txt` (the runner's rules include SRD text).
  The new project setting *Uses SRD 5.1 content* ends the Credits page with the attribution,
  `srd_attribution()` returns it for scripted credits, and *Problems* asks for it when a project
  has SRD races, backgrounds or stat blocks. New projects from the starter library, the library and
  the example have it on; the example's credits end with it. The manual's new chapter *The SRD 5.1
  rules* sums up the rules, what is simplified and the licence.
- **Breaking:** status effects are gone. Projects convert once when they open (rules version 2):
  poison, burning, regeneration, stun and slow become their conditions or damage / healing per
  round; haste, strength, weakness and shield have no SRD condition and are taken out (listed in
  the message). Saved games load with their effects as conditions.
- **Breaking:** the XP curve of 0.27 (*XP for level 2*, *Growth*, *HP per level*) is gone: projects
  load with the SRD table, and a saved hero's max HP is recomputed from the level and CON. The SRD
  races lose the example's 0.27 HP and defense bonuses (their HP come from the hit die now).
- **Breaking:** the skill tree is gone: skill definitions, skill points (per level, quest rewards),
  their effects (combat, defense, speed, mana, food, gathering, sneak attack and price bonuses) and
  the Database's *Skills* tab. The editor converts a project of 0.27 or older once when it opens it
  (with a backup beside it): skills become SRD proficiencies by effect or name (Lockpicking =
  Thieves' Tools, Haggling = Persuasion, Smithing = Smith's Tools…), lock difficulties and recipe
  quality levels become DCs, *Skill level* conditions ask for proficiency. Asset libraries convert
  on open the same way. Skills nothing fits (combat, magic and script skills) are dropped.
- **Breaking:** the script functions `skill_points()` and `give_skill_points()` are removed;
  `skill()` and `set_skill()` are deprecated (`is_proficient`, `set_proficient`). The `level_up`
  hook has no `points` any more. Saved games of 0.27 load; their hero gets the project's starting
  scores and proficiencies.

### Turn by Turn (SRD 5.1 combat)
- **Turn-based combat**: fights follow the SRD's combat rules in turns, on the map where they
  happen; exploring stays real-time. A fight starts when hostile characters notice the party, when
  the player attacks one in sight, or with the new *Start fight* action / `start_combat()`.
  Everyone within 12 tiles rolls initiative (d20 + DEX), enemies that hadn't noticed a hero who
  struck first are surprised, those that come later join the round. On the tiles (5 ft) each
  takes its movement (difficult terrain: a new material setting), one action, one bonus action and
  one reaction: *Attack* (Multiattack), *Cast* (Bolt = a spell attack, Blast = a DEX save for
  half, Heal), *Dash*, *Disengage*, *Dodge*, *Help*, *Hide*, *Ready*, *Search*, *Use an Object*,
  *Grapple*, *Shove* and the off-hand attack. Attack rolls against AC with the SRD's advantage and
  disadvantage (conditions, Dodge, Help, hidden attackers, shooting in melee or at long range),
  critical hits on a 20 (the dice twice), cover from walls, tall props, trees and creatures (+2 /
  +5 / no target), opportunity attacks.
  - **0 HP**: characters die; the hero and companions fall unconscious and roll death saving
    throws (healing gets them up). The fight is lost when nobody of the party stands and those down
    are stable.
  - **The party**: the player plays the hero's and the companions' turns; the orders menu's *AI
    fights* / *I command* hands a companion to the AI (saved). The AI goes for the nearest foe it
    reaches, keeps a shooter's range and line, flees by its *Flee below*, drinks a potion when its
    health is critical.
  - **The screen**: a turn order bar with hit points, an action bar (keys 1-8, Tab / Shift+Tab + X,
    clicks; Space or *End turn*), the reachable tiles, the path, a tile cursor (arrows, mouse) with
    the target's hit chance and cover, and a fight log of every roll (also in the journal's *Rolls*
    page). Texts in the nine built-in languages.
  - **Data**: weapons have **damage dice** (`1d8`; empty = from the old damage, 1 = 1d4 … 5 = 1d12)
    and a **long range**; *Critical hits* becomes *On a 19 or 20*. Stat blocks have **attacks**
    (bonus, dice and type, reach, range) and **Multiattack**, imported for the 35 NPC templates;
    characters with a stat block take its hit points. The editor's forms edit them.
  - **Events and scripts**: *Fight starts* / *Fight ends* triggers (the map's and the fighters'
    own), the *Start fight* action; scripts (API 0.29) `start_combat`, `in_combat`, `combat_round`.
    Autoplay `turn …` commands play turns (`turn attack NAME`, `turn move X Y`, `turn end`, `turn
    fast`…); `status` prints `combat=` and `death_saves=`.
  - Saving waits for the end of a fight (the autosave follows it); leaving the map ends it.
  - The example (and starter library): the weapons have their SRD dice (the fine iron sword is
    keen), the templated characters their attacks (the guard's spear, the bandit captain's three
    attacks), wolves and bats the SRD beasts' stat blocks and slimes a weak one of their own.
- **Monsters and encounters**: the SRD 5.1's 334 monsters are characters in the starter library,
  from the aboleth to the zombie, with their whole stat block (speeds, senses, attacks and
  Multiattack, challenge and XP, and the texts of their traits, actions, reactions and legendary
  actions); a library model where one fits, else the mannequin, drawn at the creature's size. Stat
  blocks gain *size*, *type*, *speeds*, *senses* and *traits and special actions* (the editor's
  form edits them; the bestiary shows a stat block's hit points, armor class, challenge, attacks and
  traits). The import tool writes them (`srd_import`) and gives existing characters of a
  monster's id or block the SRD's data; *Problems* and the attribution count them as SRD content.
  - **Encounter zones** (a new zone kind): a listed group of monsters, or with a difficulty (easy,
    medium, hard, deadly) a group picked from the list within the party's XP budget: per party
    member at the hero's level, one monster of challenge level/8, /4, /2 or level (the engine's
    own formula; the SRD has no encounter tables). The same group for a map and zone every time;
    respawn and loot like spawners. The zone form, *Problems*, renames and the agent server's
    `add_zone` know it; `status` prints `encounters=`. Flying monsters move at their flying speed
    in fights.
  - The example: Whisperwood's *wolf_hollow* (medium: wolves, giant rats, slimes) and the mine's
    *rat_nest* (easy: bats, giant rats); its wolf, bat, troll, cat and the templated characters
    took the SRD's data (the bridge troll is the SRD troll now).
- **Breaking:** real-time combat is gone: wind-ups, swings, lunges, contact damage, blocking and
  parrying with shields, dodge rolls, hit-stop, the attackers' turn-taking and circling, enemy
  shooting and companions' real-time fighting. The *Block* and *Dodge* key bindings are dropped
  (old settings load); Space ends a turn. The companions' *Attack* / *Defend* / *Passive* orders
  give way to the AI toggle (`order(name, "passive")` still makes an AI-played companion only
  dodge). A character's *Attack wind-up* is ignored. `status` loses `attacks=`, `block=`, `dodge=`,
  `attacking=` and `hitstop=`. Hostile characters block the way like everyone else.

### Heroes of the Realm (SRD 5.1 classes)
- **Classes and levelling up**: the SRD 5.1's twelve classes with their subclass, hit die, saving
  throws, proficiencies, skill choices, starting equipment and their features from level 1 to 20
  are a new kind of definition (*Database › Classes*), imported into the starter library and the
  example. The character creator gets a third page, **Class** (the class and its skills); the hero's
  hit points follow the class's hit die.
  - A **level-up window** opens when a level brings choices or new features: the subclass, ability
    score improvements (or the SRD's feat *Grappler*), expertise, fighting styles and other options,
    with the features' rules texts. The character sheet shows the class, subclass, the hit dice by
    the class's die and the class's features.
  - The **features that work by themselves act**: unarmored defense, fighting styles, extra attacks,
    improved and superior critical hits, brutal critical, fast and unarmored movement, martial arts,
    expertise, jack of all trades, remarkable athlete, reliable talent, danger sense, feral instinct,
    evasion, the paladin's auras, resistances and immunities.
  - **Class actions** in the fight's action bar (*Class*, key 3: each press the next one, with its
    cost and uses left): Rage, Reckless Attack, Frenzy, Intimidating Presence, Second Wind, Action
    Surge, Flurry of Blows, the Martial Arts strike, Patient Defense, Step of the Wind, Wholeness of
    Body, Cunning Action, Lay on Hands, Sacred Weapon, Turn the Unholy, Turn Undead (with Destroy
    Undead), Preserve Life, Bardic Inspiration. Their **resources** (rages, ki, channel divinity,
    second wind…) come back after a short or long rest; the sheet shows the uses left.
  - **Riders and reactions** act by themselves: Sneak Attack, Colossus Slayer, Divine Strike,
    Stunning Strike, Open Hand Technique, Uncanny Dodge, Deflect Missiles, Relentless Rage,
    Retaliation, Survivor, Indomitable, Dark One's Blessing (temporary hit points). Party members'
    AI rages, catches its second wind, surges and strikes with Martial Arts. Spellcasting follows
    with the spells.
  - The fight log adds each hit's damage (`hit, 7`).
  - **The party levels**: characters have a class and level (their form), or get one when they join
    (*Set class*); a classed party member fights with a stat block made from its class and level and
    equipment, takes its share of the XP (split equally) and makes its choices in the level-up
    window. In the example **Dagny** (fighter) and **Old Finn** (ranger, with his old bow) join the
    party when asked, at the hero's level; Finn's fish stall opens from his talk now.
  - Events: the condition *Has class* and the action *Set class*. Scripts (API 0.30): `class`,
    `subclass`, `class_level`, `has_feature`, `resource`, `level_up_pending`, `set_class`. Autoplay
    `levelup …` makes the window's choices, `turn class ACT [NAME]` uses a class action and
    `turn log` prints the fight log; `status` prints `class=`, `levelup=`, `resources=` and
    `class_fx=`.
  - The weapon and armor proficiency names are translated in the nine built-in languages.
- **Breaking:** a hero with a class takes the class's hit die (a wizard d6, a barbarian d12) instead
  of everyone's d10; heroes without a class (old saves, projects without classes) keep the d10.

### Spells of the SRD
- **Spellcasting**: the SRD 5.1's 319 spells (*Database › Spells*), imported into the starter
  library with their texts: level, school, casting time, range, area, components, duration,
  concentration, ritual, the classes that have them, and what they do as **parts** (a spell attack
  or a saving throw, damage and healing by slot level, temporary hit points, conditions, boons and
  banes such as Bless, Shield and Mage Armor, light, Knock, a script). 113 act; 206 are story only.
  - Casters cast with **spell slots** by class level (a warlock's pact slots come back after a short
    rest), know, prepare or keep spells in a **spellbook** by their class, and choose cantrips and
    spells in the level-up window. Spell save DC and attack bonus from the spellcasting ability.
  - **In fights** the *Cast* entry aims each spell at each slot level left (**upcasting**); **areas**
    (spheres, cubes, cones, lines) are drawn on the grid; **concentration** ends on a failed CON save
    against damage. The fight log tells every save and the damage.
  - The **Spells tab** is a spellbook: slots, preparing (P), casting healing, boons, light and Knock
    outside fights, rituals without a slot. The HUD shows the slots as pips.
  - **Scrolls and books** by the SRD: a wizard copies the spell, another caster whose class lists it
    casts it once from a scroll, nobody else can use them.
  - The example's spells are Cure Wounds, Light, Fire Bolt, Burning Hands, Magic Missile and
    Fireball; Brother Ansel is a Life cleric who heals a hurt hero once a day.
  - Events: the action *Cast spell*. Scripts: `spell_slots`, `slots_left`, `restore_slots`,
    `prepare_spell`, `is_prepared`, `concentrating`, `cast_spell`. Autoplay `turn cast SPELL [NAME |
    X Y] [slot N]`, `turn aim`; `status` prints the slots, the prepared spells and concentration.
- **Breaking:** mana is gone. Projects of 0.29 are converted when the editor opens them (with a
  backup): their spells become SRD spells of level 1 (a bolt a cantrip) that every casting class
  has; `mana()` and `add_mana()` do nothing (deprecated). Party members no longer heal by
  themselves between fights (they cast in fights when you play their turns; the AI's casting is
  0.32), and only heroes and party members with a casting class cast spells.

### Gear and Treasure (SRD 5.1 equipment)
- **SRD equipment**: weapons, armor, tools, gear and money follow the SRD 5.1. The starter library
  has all 237 items of its equipment list (generic icons by kind on a new `srd_gear` sheet) and the
  five coins; library items that stand for an SRD item (the iron sword is a longsword, the chainmail
  chain mail, the hunting bow a shortbow…) take its numbers and keep their look.
  - **Weapons** are simple or martial with the SRD's properties: finesse (the better of STR and DEX,
    and Sneak Attack works with it), versatile (the two-handed dice with the left hand free), light
    (two-weapon fighting needs two), heavy (Small heroes attack with disadvantage), two-handed,
    reach (10 ft), thrown (a ranged attack with the weapon), ammunition, loading (one attack per
    action). Attacking without proficiency (by category or by the weapon's name) drops the
    proficiency bonus.
  - **Armor** is light, medium or heavy with the SRD's armor table (AC + all, up to 2 or none of
    DEX), Strength minimums (10 ft slower below them; dwarves aren't) and Stealth disadvantage;
    shields add +2. Armor without its proficiency gives disadvantage on STR and DEX rolls and
    attacks and stops spellcasting.
  - **Tools**: picking a lock needs **thieves' tools**; spells with a material component need a
    **component pouch** or a focus (any arcane focus, holy symbol, druidic focus or instrument).
    **Packs** unpack their contents when used. The classes start with the SRD's starting equipment
    (a focus for every caster).
  - **Money**: copper, silver, electrum, gold and platinum pieces (items with a *Coin worth*). A shop
    whose currency is a coin counts every coin carried, shows prices as `1 gp 5 sp`, pays from the
    smallest coins and gives change in gold, silver and copper; the character window shows the
    purse. Items have a **Cost** in coins and a **Weight** (encumbrance is 0.32).
  - The **item form** edits the SRD item, cost, weight and coin worth, a weapon's category,
    properties, two-handed dice and thrown range, armor's category, armor class, DEX cap, STR
    minimum and Stealth; the shop form shows prices in coins. Item lines in the game tell a
    weapon's dice and properties and an armor's class.
  - Events: the condition *Has money*, the actions *Give money* and *Take money*. Scripts (API 0.31): `money`, `give_money`, `take_money`,
    `format_money`. `status` prints `money=`, `weapon=` and `armor=`; autoplay `turn specs` prints
    the hero's attacks as a fight rolls them; the developer console's `money CP` / `pay CP`.
  - The example: the **coin is the gold piece** (same id: quests and saves keep their gold), the
    other four coins are new; everyday goods cost silver and copper, weapons and armor the SRD's
    prices; Tilda sells thieves' tools, daggers and a component pouch; Greta's room costs 5 sp and
    the stone house 100 gp from any coins (*Has money* and *Take money*).
- Fix: the SRD's spear (versatile, no longer two-handed) hung at the hip out of combat. Long
  weapons (a swing reach above 1.4 tiles: spears, polearms, staffs) stay in the hands, both of
  them while the left one is free.
- Fix: in fights a weapon reaches 10 ft only with the *Reach* property (the SRD), not by its swing
  reach: the spear reaches 5 ft. Weapons of 0.30 and older whose swing reached two tiles get the
  *Reach* property when read.
- **Choice windows in fights**: *Cast* opens a window with the spells the caster can cast now, a
  row per slot level (those it can't cast greyed with why), *Class* one with the class actions, and
  *Attack* with a weapon that can also be thrown asks **Strike** or **Throw** (a click on a foe always
  strikes). Autoplay `turn menu`, `turn pick K`, `turn attack NAME throw`; `combat=` shows `:menu=`.
- **Thrown weapons land on the ground**: a thrown spear, dagger or javelin leaves the thrower's hand
  and lies next to the target until the thrower steps onto it again (picking up is free in a fight).
  Characters fight on with their other attacks or an unarmed strike, walk to their weapon when they
  can, and take it back after the fight; the hero's stays where it fell.
- Fix: a fight took in every hostile character within 12 tiles, also those that hadn't noticed
  anything (the deserter joined a slime's fight). Only those that know of the party join; the others
  join when they notice it. *Start fight* still takes everyone near.
- Fix: the fight AI walked into dead ends behind trees (it went by the straight distance to its foe);
  it goes by the walking distance now.
- Fix: a one-tile diagonal step past a foe or a wall corner turned into two steps (provoking an
  opportunity attack): only two walls touching at a corner block a diagonal now.
- Fix: sparing the deserter (or any foe that stops being hostile: *Set faction*, a script) didn't
  end the fight; it leaves the fight ("stops fighting"), and the fight ends when no foe is left.
- Fix: *Defeat all enemies* / `defeat_enemies()` during a fight left the fight stuck (the defeated foes
  stayed in the turn order at 0 HP); foes defeated outside the fight's rules (a script, an event) or
  removed now leave it ("dies"), and the fight ends when none is left.
- Fix: in a fight a foe that died (or moved away) still blocked its tile for the player's moves
  until the turn changed: the reachable tiles are worked out again when anyone's place changes.
- The move overlay in fights shows the tiles that would leave a foe's reach (an opportunity attack)
  in red.
- In a fight items on the ground can be picked up: right-click them or E with the cursor there
  (walking up first when farther), or step onto them; free.
- Fix: a red potion given to a fallen party member healed it but left it out of the fight (the
  fight still counted it down); now it gets up and fights on. In a fight a potion can be given only
  to a party member next to you ("Too far away"; the action isn't spent).
- Fix: the fight AI threw a melee-or-thrown weapon (the guard's spear) from afar instead of
  walking up; it now throws only when no foe can be reached in melee this turn, and a character's
  throw shows the weapon flying. Fix: a walk whose path passed an ally's tile didn't happen (an AI
  stood still behind the hero).
- The **quarterstaff** has a 3D model (Meshy): carried in both hands like a spear, its icon
  rendered from it; Tilda sells it.
- **Magic items**: the SRD 5.1's magic items in the starter library (327 items: rarity, attunement,
  charges and their recharge from the SRD's text; about half work by the rules, the others are story
  items for scripts; generic icons by kind on the new `srd_magic` sheet; magic weapons and armor look
  like their base item). The item form gets a *Magic item* section: rarity, attunement (by classes,
  races or spellcasters), a **+1 to +3 bonus** (attack and damage, or AC; six ready-made +1 items:
  Longsword, Dagger, Shortbow, Arrows, Chain Mail, Shield), **charges** that come back at dawn,
  **spells cast from it**, **effects while worn or held** (the class features' vocabulary, with the
  new effects *Bonus* to AC / saves / attacks / damage / spell attacks / spell DC, *Ability score*,
  *Check advantage* and *Darkvision*) and **what using it does** (spell parts: a Potion of Healing's
  2d4 + 2, a potion of resistance's boon for an hour; the new boon *Ability score* for potions of
  giant strength).
  - **Seven new equipment slots** for worn items: neck, cloak, belt, feet, hands and two rings, a row
    under the figure in the character window (not drawn on the model) and a column in a companion's
    window. A *Worn item* kind in the item form.
  - **Attunement**: T in the character window (an hour, outside fights, at most three; T in a
    companion's window for the companion). Attuned items get a gold dot; the Sheet tab lists the
    magic items at work.
  - **Charges** are kept per item (also in chests and on the ground); dawn (the clock passing 6:00,
    and a long rest) gives them back by the item's dice. In a fight the *Cast* window lists the
    spells of wands and staffs (a row per slot level the charges allow); outside fights *Use*
    casts. An item's own DC replaces the caster's.
  - Event condition *Is attuned*; scripts (API 0.31) `attuned`, `attune`, `end_attunement`,
    `item_charges`, `set_item_charges`; autoplay `attune`, `unattune`, `use`, `equip`; `status`
    prints `attuned=` and `charges=`; developer console `charges ITEM N`.
  - The example and the library: the Red Potion is now the **Potion of Healing** (2d4 + 2 instead
    of 6) and the Elixir of Strength the **Potion of Hill Giant Strength** (STR 21 for an hour
    instead of ten minutes; same ids, look and prices). The **Blue Potion** is gone: it restored
    mana, which 0.30 removed, and did nothing since (out of Tilda's and the herbalist's stock, the
    mine chest and the alchemy recipes; saved games holding one keep an item without a definition).
    The locked chest on the farm holds a Ring of Protection, the mine's hidden hoard a +1 Longsword
    and a Wand of Magic Missiles.
- **Finding items**: every Database list has a search field (name or id), and the item lists (the
  Database's Items, the asset library's Browse view and *Add from library*) a category picker with
  the SRD's categories: simple / martial melee and ranged weapons, light / medium / heavy armor and
  shields, ammunition, adventuring gear, tools, mounts and vehicles, money, the magic item kinds
  (weapons, armor, potions, rings, rods, scrolls, staffs, wands, wondrous items) and the project's
  own things, each with its count. Editor script `dbsearch`, `itemfilter`; `status` prints `dblist=`,
  `itemfilter=`, `libshown=`.
- **Ammunition slot**: the character window has an *Ammo* slot under the left hand that holds a
  whole stack of ammunition. A ranged weapon shoots any ammunition of its kind (the SRD's: +1
  Arrows are arrows): the slot's stack when it fits, else the bag's (the weapon's own first, plain
  before magic). Magic ammunition gives its bonus when it is the one shot (before, a bow only ever
  shot its own arrows: +1 Arrows could not be used). The HUD shows what the next shot takes; scripts
  `unequip("ammo")`; `status` prints `ammo=`. The library's Arrow of Slaying is an arrow now (it
  was imported as a longsword).
- **Breaking:** helmets give no armor class (they are clothing), and armor's flat *Defense* is gone:
  weapons and armor of 0.30 and older are upgraded when read (martial from a d8 up, two-handed and
  heavy, ammunition; body armor becomes light armor of the AC it gave, an off-hand piece a shield of
  its defense) and the editor converts the project once with a backup (rules version 4). Projects
  whose currency item has no coin worth keep their old single-item money. Picking a lock needs
  thieves' tools and spells with material components need a focus, once a project has such items.

### Combat rules completed (SRD 5.1, part 1: damage and death)
- **Knocking out:** when a melee hit of the hero (or a companion the player plays) would drop a
  foe to 0 HP, a window asks **Kill or knock out?**. A knocked-out foe counts as defeated
  (experience, loot, *Defeated* triggers) but lies unconscious until the hero leaves the map; the
  event condition *Was knocked out* and the script function `knocked_out(name)` (API 0.32) remember
  it.
- **Massive damage** kills outright (at least the hit point maximum left after dropping to 0, or as
  much while down).
- **First aid:** *Help* on an ally at 0 HP next to you stabilizes it: with a healer's kit (ten uses:
  items have **Uses** now, counted like charges) or a Medicine check (DC 10). *Spare the Dying*
  stabilizes too (spell part *Stabilize*).
- **Monster attacks in full:** a stat block attack can do more damage of other types and something
  on a hit: a save against a condition or more damage, a grapple's escape DC. The SRD import reads
  them (67 attacks with more damage, 85 effects in 65 attacks; the example's wolves knock prone), and
  the stat block form edits them. A grappled or restrained hero's *Grapple* becomes **Escape**.
- **Magic and silvered weapons** get through resistances "from nonmagical attacks (that aren't
  silvered)": magic weapons and ammunition, spells and monsters with *Magic Weapons*; items can be
  **Silvered**, and the library has a Silvered Dagger and Silvered Arrows.
- **Conditions in full:** frightened can't move closer to the source of its fear while it sees it
  (its disadvantage counts only then), charmed can't attack the charmer or aim a harmful spell at
  it, an incapacitated caster loses its concentration.
- Tilda sells healer's kits. Autoplay `waitturn`; `status` prints `knocked_out=`.

### Combat rules completed (part 2: grapple, cover, surprise and weapons)
- **Grappling in full:** only creatures at most one size larger can be grappled or shoved; a
  grappler drags the creature it holds when it walks (half speed unless it is two sizes smaller, no
  opportunity attack from it), *Grapple* on it again lets go, and any grapple can be escaped
  (Athletics or Acrobatics against the escape DC or the grappler's Athletics; held characters the AI
  plays try it when no foe is in reach).
- **Surprise by the rules:** only sneaking surprises: the party's Stealth against each foe's passive
  Perception. Monsters that start a fight out of the hero's sight can surprise the party the same
  way. The fight log shows the roll and who is surprised.
- **Ready an attack or a spell:** a window; a readied spell spends its slot at once, is held with
  concentration and goes off at the first foe that comes within its range.
- **Reach:** opportunity attacks and readied attacks at the foe's full melee reach (a glaive's two
  tiles); monsters with versatile weapons use their two-handed damage with a free left hand (the
  import reads it).
- **Cover on DEX saving throws** (+2 / +5 from the effect's origin; full cover keeps a creature out
  of an area).
- **Weapons:** half the ammunition shot is found again after the fight; the net restrains (no
  damage, escape DC 10, one attack per action), the lance has disadvantage within 5 ft and needs both
  hands; drawing or stowing a weapon is free once a turn, a second change takes the action, a shield
  takes the action and armor can't be changed in a fight. Tilda sells nets.
- Autoplay: `turn action ready`, `turn release`; `combat=` marks surprised, readied and grappling
  fighters; `turn` commands pick the nearest fighter of a name.
- **Fix:** a knocked-out foe no longer got up when the fight ended.

### Combat rules completed (part 3: size and sight)
- **Creature space:** Large creatures take 2×2 tiles in fights, Huge 3×3, Gargantuan 4×4: reach,
  ranges, areas, cover, opportunity attacks and the rings count from the whole square. A creature
  can squeeze into a space one size smaller (double cost, disadvantage on its attacks and DEX saves,
  advantage against it); moving through an ally's space is difficult terrain, through a foe's only
  with two sizes between them. The example's cave troll (Grumbold) is Large.
- **Seeing:** dim light, darkness, the weather's fog and foliage obscure lightly or heavily;
  darkvision, blindsight, tremorsense and truesight (from the stat block's senses) see through.
  Unseen attackers have advantage, unseen targets give disadvantage; foes the hero can't see are
  drawn faded with a "?"; *Hide* needs an obscured spot or three-quarters cover; the AI picks targets
  it can see first.
- **Props:** *Difficult terrain* and *Obscures* (as decorations or placed); the library's herb and
  feverleaf bushes have both.
- `status` prints `sight=`; `combat=` marks `[2x2]` and `#squeezed`.

### Combat rules completed (part 4: the AI)
- **Casting AI:** party members with a casting class handed to the AI, and monsters with
  *Spellcasting*, cast in fights: a heal for an ally that is down or below a third of its hit
  points, an area that catches two foes or more and none of its side, a condition that takes a foe
  out of the fight (paralyzed, restrained…), else damage (a slot spell only on a foe that can take
  it). Only at foes in sight and line, no new concentration while concentrating; casters keep their
  distance.
- **Monster spellcasting:** stat blocks have *Spellcasting* (caster level, ability, DC, attack
  bonus, slots, spells, innate ones per day), imported from the SRD's structured data for the 36
  casters and the NPC templates, and a form in the editor. Slots and daily uses come back at dawn.
- **Other actions:** shooters next to a foe *Disengage* (*Nimble Escape*: as the bonus action) and
  step away; *Nimble Escape* hides after attacking; the AI *Searches* when every foe is hidden;
  fighters shove a target prone for their allies or grapple a caster or shooter when their
  Athletics allows; a fighter without attacks *Helps*.
- **Example:** a cult fanatic in the mine near Grumbold casts *Hold Person* and *Sacred Flame*
  (the example gains those spells, *Inflict Wounds* and *Command*).
- `combat=` shows a casting monster's slots left (`$1:4,2:3`); a heal in a fight is logged.

### Movement (SRD 5.1, part 1: climb, jump, fall, fly)
- **Drop zones:** a pit or a ledge's edge with a height: walking in falls (1d6 bludgeoning per
  10 ft, at most 20d6, prone for a moment) and lands on a spawn (this map or another) or past the
  zone. Characters keep off them; the click-to-walk path goes round them.
- **Jumping:** running at a drop (or walking 10 ft up to it) leaps it when it is no wider than the
  hero's Strength score in feet (half from standing).
- **Climbing:** a *Ladder* prop with an Athletics DC is a climbable wall or rope: a check to get a
  hold, another try two seconds after a failure. The library has the *Rough rock wall* (DC 12) and
  the *Climbing rope*.
- **Fliers** cross drops, water and low obstacles in fights and land on walkable ground after.
- **Fall** action and `fall(feet)` for trapdoors and collapsing floors; `status` prints `fall=` and
  `climbing=true:dcN`.
- **Example:** the shaft in Grumbold's lair drops into a chamber with a rough wall back up; a crack
  in the corridor to the rats' nest is jumped at a run.

### Survival and travel (SRD 5.1, part 2)
- **Carrying:** items' weights count (the bag and what the hero wears and holds; the purse weighs
  nothing). Over the capacity (STR × 15 lb) the hero drags the load at 5 ft, over twice it they
  can't move. *Database › Project › Rules › Carrying* can switch to the **variant encumbrance**
  (−10 ft over STR × 5 lb, −20 ft and disadvantage on STR, DEX and CON rolls and attacks over
  STR × 10 lb). The sheet shows *Carried*.
- **Food and water** (an option, off in the example): each day needs a day's food and water, or the
  hero grows exhausted by the SRD's rules; a long rest lowers exhaustion only after eating and
  drinking. The *Eat / drink* action, `eat(days)` and `drink(days)`; the starter library's foods,
  rations and waterskins eat and drink by their worth, a waterskin leaves an *Empty waterskin*, and a
  well or fountain gives a day's water and fills the empty ones.
- **Travel pace:** running gives −5 to the hero's passive Perception (also when monsters jump them).
- **Forced march** (an option): walking more than 8 game hours between long rests calls for CON saves.
- `carried_weight()`; `status` prints `survival=` and `load=`.

### The action bar
- **The quick bar is gone:** one bar at the bottom of the screen serves fights and exploration.
  In a fight it is the turn's bar as before. Outside fights it shows **Use** (potions, food,
  scrolls), **Cast** (spells), **Class** (class actions that work outside fights: Second Wind, Lay on
  Hands, Preserve Life), **Rest** (a short rest, or **Make camp**: a long rest anywhere with a
  bedroll and no enemies near), **Sneak** and **Party** (the companions' orders). Each opens a list
  that pauses the game, or acts at once. F (gamepad RB) focuses the bar for keys and gamepads.
  The quick bar's slots and keys 1-8 outside fights are gone; old saves load without them.
- **Project › Menus › Action bar** sets the entries, custom ones running a script function;
  **Project › Rules › Camp item** what camping needs (`bedroll`; empty = nothing).
- Autoplay `bar`, `barpick`; `status` prints `bar=` (`quick=` is gone).
- **Search** (a bar entry): the hero rolls Perception and a minute passes; the new
  *Searched* trigger of zones, props and characters around and the *Search found* condition (the
  roll against a DC) reveal hidden things; `search_roll()`. In the example a night search finds the
  lost coins by the forest plaza, and the mine's lower chamber hides a miner's stash.

### Rests and checks (SRD 5.1, part 3)
- **One long rest in 24 hours:** a long rest less than 16 hours after the last one passes the time
  but gives nothing.
- **Light and sight:** Perception and Investigation look at the light where the hero is: disadvantage
  (and −5 passive) in dim light, a failure in darkness; darkvision sees one step lighter.
- **Help out of fights:** a companion nearby who is proficient in a skill gives the hero's checks of
  it advantage ("Survival (Fisher helps)").
- **Group checks** (the party rolls, half succeeding is a success), **contests** (the hero's check
  against a character's, the higher total wins) and **passive checks** of any skill: the actions
  *Group check* and *Contest*, the condition *Passive check*, `group_check()`, `contest()`,
  `passive()`. Companions' and opponents' rolls appear by name in the journal's *Rolls* page.
- **Example:** lost gold pieces by the forest clearing's plaza that the hero notices by day (passive
  Perception 13) but not at night; Brom arm-wrestles for a gold piece at the tavern in the evening.
- `status` prints `senses=` and `rest=…:long:HOURS`.

### Money is a purse
- The hero keeps no coins in the bag: money is a value in copper pieces on the character sheet
  (*Money* on the Character tab and now the Sheet tab). Coins that reach the hero (picked up from a
  monster's drop, taken from a chest, a quest's *Give item: coin*, `give_item`) are added to it;
  shops are paid from it and pay into it. `item_count` / `take_item` / *Has item* with a coin count
  what the purse could pay and take from it. Coins in the bag of an older save go into the purse when
  it loads. Monsters, chests and companions still hold coins as items.

### Objects (SRD 5.1)
- Props can be the SRD's **objects** (*Database › Props › Object*): armor class by material, hit
  points by size, a damage threshold, immunity to poison and psychic damage. Attack (X) breaks
  them outside fights (the hero's attack roll against the armor class); broken ones lose their lock
  and disappear or take a broken state, and their *Defeated* triggers fire. A locked one with a
  *Force DC* is forced open with Strength (Athletics) when neither key nor lockpick opens it.
- The starter library's doors (`room_door`, `front_door`), chests and crates are objects; the
  example's stone house door can be broken or forced.
- The *Damage prop* action, `damage_prop()`, `prop_hp()`; `status` prints `objects=`.

### Traps (SRD 5.1)
- **Trap zones** (*Zones › Trap*) and **trapped props** (*Database › Props › Trap*) with the SRD's
  seven sample traps as presets: the hero notices one within 2 tiles by passive Perception or
  Investigation (dim light counts) or a *Search*, sees found ones outlined in red, and disarms them
  with E and Thieves' Tools (failing by 5 or more springs it). Walking into one, or using a trapped
  prop, springs it: an attack roll or a saving throw, damage, poison after a hit, a condition, a
  fall. Traps can be armed again after some hours; their state is saved.
- *Trap sprung* and *Trap disarmed* triggers, the *Disarm trap* action, `trap_state()` and
  `disarm_trap()`; `status` prints `traps=`.
- The starter library's *Old Chest* (`chest_trapped`, a poison needle) and *Dart statue*; the
  example's mine has a hidden pit, a dart plate and a trapped chest.

### Poisons (SRD 5.1)
- Items can be the SRD's **poisons** (*Database › Items › Poison*): contact, ingested, inhaled or
  injury, a Constitution save, damage, conditions (and worse ones when the save fails by 5 or
  more). Using an injury or contact poison coats the weapon in hand or the next arrows; the next
  hit delivers it (the basic vial dries after a minute). The *Expose to poison* action and
  `poison()` give any poison to the hero or a character. A creature a poison put to sleep wakes
  when hurt; the hero passing out outside a fight sleeps the hours away.
- Advantage on saves against poison: a new boon (Antitoxin, Protection from Poison) and races that
  resist poison (dwarves, stout halflings). *Apply effect* can now give boons too.
- Spells can **end conditions** (a new spell part): Lesser Restoration is no longer story-only,
  Protection from Poison ends poisoned.
- The starter library has the SRD's 14 poisons with their own vials, a working Potion of Poison
  and Antitoxin; the example's forest camp has a Goblin Poisoner, and Wren sells Antitoxin and
  basic poison. `status` prints `coating=`.

### Monster abilities (SRD 5.1)
- Monsters use what their stat blocks only described: **save actions** (a dragon's breath: an
  area, a save for half, damage, a condition) with *Recharge 5-6* or uses a day; **legendary
  actions** between other creatures' turns and **Legendary Resistance**; **Regeneration** (a troll
  gets up from 0 hit points until fire or acid stops it); **Pack Tactics**. *Characters › Stat
  block › Special abilities* edits them; the SRD import reads them (and the actions' usage);
  `status` prints `monster_fx=`.
- Consumable thrown weapons shatter instead of landing: the starter library's Alchemist's fire and
  Acid are thrown like a dagger (fire burning three rounds, 2d6 acid); Wren sells them in the
  example. The import no longer replaces the riders a monster's attack already has (a Goblin
  Poisoner's arrows).

### Senses (SRD 5.1)
- Blindsight and tremorsense find hidden and invisible creatures in their range (no hiding from
  them in fights), truesight sees the invisible and in darkness, and outside fights a sneaking or
  invisible hero is noticed by them whatever the light (the example's bats).
- The hero gets senses too: *Darkvision*, *See Invisibility* and *True Seeing* work (a new *Sense*
  boon), magic items can give one (a *Sense* effect); darkvision from items now counts in fights.
  `status` prints them in `senses=` (`see:`).

### Reactions (SRD 5.1)
- When the hero can react in a fight, the fight pauses and the **Reaction** window asks: *Shield*
  (+5 AC for a round when that makes a hit miss), *Protection* (disadvantage on an attack against
  an ally next to a fighter with the style and a shield), *Hellish Rebuke* (fire at the creature
  that hurt the hero), *Uncanny Dodge* and *Deflect Missiles*, or *No reaction*. *Options ›
  Gameplay › Reactions* = *Auto* lets the game decide by rule, as it does for companions and
  monsters.
- Monsters with *Parry* in their stat block (bandit captain, knight, noble, gladiator…) raise their
  AC against a melee hit that would land; monsters that know *Shield* cast it. `status` prints
  `react=`; autoplay `turn pick K` answers the window on any fighter's turn.
- Esc closes a fight's choice window (Cast, Attack, Reaction…) instead of opening the pause menu.

### More spells (SRD 5.1)
- New spell parts: **Teleport** (*Misty Step*, *Dimension Door*), **HP pool** (*Sleep*, *Color
  Spray*: the weakest first), **Mark** (*Hunter's Mark*, *True Strike*), and new boons: damage on
  weapon hits (*Divine Favor*, *Branding Smite*), a die on the next check (*Guidance*), advantage on
  checks (*Enhance Ability*), *Beacon of Hope*, AC at least (*Barkskin*), a weapon die
  (*Shillelagh*). Wren sells scrolls of Misty Step and Sleep.
- **Lasting areas** (a new *Lasting area* spell part): the spell's area stays for its duration in
  fights and while exploring: fog and magical darkness hide who is inside (*Fog Cloud*,
  *Darkness*), difficult terrain (*Spike Growth*, *Web*), damage again at the start of a turn or
  on entering (*Spirit Guardians* around the cleric, *Moonbeam*, *Cloudkill*, *Spike Growth* per
  tile), *Silence*, walls that block the way and sight (*Wall of Stone*, *Wall of Force*). `status`
  prints `areas=`.
- **Defences and ending spells**: *Blur*, *Mirror Image*, *Sanctuary*, *Protection from Evil and
  Good*, *Protection from Energy*, *Death Ward*, *Warding Bond*, *Freedom of Movement*, *Mind
  Blank* (new boons), *Greater Restoration* (a Cure part ends a level of exhaustion), *Dispel Magic*
  (a new Dispel part) and **Counterspell** (a new Counter part, a reaction: the hero is asked in
  the Reaction window, monsters counter by rule).
- **Life and death**: *Database › Project › Companions at 0 HP* = *Dead*: a party member fallen
  in a fight stays dead; *Revivify* (a minute), *Raise Dead* (ten days) and *Resurrection* (a new
  Revive part) bring it back.
- **Costly components**: spells with a material component worth 10 gp or more need it as items and
  use them up (a spell's new *costly* field): diamonds, diamond dust, ruby dust, platinum rings,
  incense, eye ointment and a pearl in the starter library; the example's dwarf merchant sells
  diamonds.
- **Exploring spells**: *Feather Fall*, *Jump*, *Spider Climb*, *Fly*, *Comprehend Languages*,
  *Tongues*, *Pass without Trace*, *Detect Magic*, *Detect Poison and Disease*, *Detect Evil and
  Good* (what they sense glows; `status` `detect=`) and *Find Traps* (new boons and a Find traps
  part). 167 of the 319 spells act now.

### Class features (SRD 5.1)
- **Divine Smite** asks after a paladin's melee hit (the Reaction window; by rule on critical
  hits), **Improved Divine Smite**, **Divine Sense** (a new *Boon* class action), **Song of Rest**,
  **Escape the Horde**, **Favored Enemy**'s Survival advantage.
- Spell features: **Domain / Oath Spells** always prepared, **Arcane / Natural Recovery**,
  **sorcery points** with *Create / Convert Spell Slot* and **Quickened Spell**, **Agonizing
  Blast**, **Devil's Sight**, **Empowered Evocation**, **Sculpt Spells**, **Potent Cantrip**.

### Racial traits (SRD 5.1)
- Racial traits act (a trait's new *effects*): **Lucky**, **Brave**, **Fey Ancestry**, **Gnome
  Cunning**, **Halfling Nimbleness**, **Relentless Endurance**, **Savage Attacks** and the
  dragonborn's **Breath Weapon** (a class action by the ancestry: damage type, line or cone, DEX or
  CON save; once a short rest). A class action can cast a spell without a slot (*Spell*).

### Shapes and summons (SRD 5.1)
- **Wild Shape** (the druid's class action, a new *Shape* class action effect): the hero picks a
  beast they know (defeated or on the map) up to the CR their level allows and plays its stat
  block (hit points, AC, speed, attacks, senses, STR / DEX / CON) until it ends, drops to 0 HP (the
  rest of the damage carries over) or is left as a bonus action. Saved with the game.
- **Polymorph** (a new *Shape* spell part): a foe failing its save becomes a weak beast, the hero
  casting it on themselves chooses one; it ends with concentration or at 0 HP.
- **Summons** (a new *Summon* spell part): *Find Familiar* (an owl) and *Conjure Animals* (two dire
  wolves) in the starter library; the party's summons are AI companions (orders menu) that join
  fights at once and vanish with the spell, at 0 HP or when the map is left. `status` prints
  `shape=` and `summons=`.

### Diseases (SRD 5.1)
- **Diseases** (*Database › Diseases*, `defs/diseases.ron`): a save against catching them, an
  onset, then exhaustion, blocked or halved healing, a shrinking hit point maximum, failing sight
  or fits when hurt, and a course over long rests until they are over or cured. The hero catches
  them from monsters' attacks (a stat block rider's disease), *Expose to disease* or `infect()`;
  *Cure disease*, `cure_disease()` and *Lesser Restoration* end them. *Has disease* and
  `has_disease()` ask; `status` prints `diseases=`.
- The starter library has Cackle Fever, Sewer Plague, Sight Rot and the diseased giant rat's
  Rat-Bite Fever (its bite now gives it); in the example the mine's rat nest has a diseased rat and
  Brother Ansel heals a sick hero for 25 gold.

### Character creation in six steps
- The **character creator** follows the order of making an SRD 5.1 hero, one step per page, with
  *Step N of M* on top; a step the project has nothing for is skipped:
  1. **Who**: name, race, sex, look and colours.
  2. **Class**: the class, its skills and level 1's choices (a fighting style, a cleric's domain, a
     sorcerer's origin, a warlock's patron), the same rows the level-up window shows. No level-up
     window opens right after starting any more.
  3. **Ability scores**: the standard array starts placed for the class (*Database › Classes ›
     Ability order*, new: a wizard's INT, CON, DEX first), swappable; point buy starts from it,
     4d6 rolls are placed the same way. The race's choices are here too.
  4. **Background**: the background, its languages and a rogue's expertise.
  5. **Spells**: a checklist of the class's cantrips and 1st-level spells (a wizard's spellbook, a
     sorcerer's, bard's and warlock's known spells) with each spell's text.
  6. **Starting equipment**: with a starter store (*Project › Character creator › Starter store*,
     new: a character whose shop stock is sold), the class's **starting gold** (*Database ›
     Classes › Starting gold*, new: `5d4x10`, the average is given) buys gear instead of the
     class's equipment; what isn't spent stays in the purse.
- Example and starter library: an **Outfitter** character with the SRD's weapons, armour,
  ammunition, spellcasting focuses, tools, packs and gear; the classes' starting gold and ability
  order (also set by the SRD import). The example sells from it in its creator and gains the
  remaining SRD weapons and armour, focuses, kits, and 30 cantrips and 1st-level spells, so every
  caster has spells to choose (all translated into German).
- Status: `creator=` shows the step, the class's level-1 picks, the spells, the gold left, the
  cart and the store's filter tab.
- **Filter tabs** in shops and the creator's store: *All*, *Weapons* (with ammunition), *Armor*
  (with shields), *Tools*, *Gear* and *Magic*, only those the list has things for; click one, or
  Tab / Shift+Tab (LB / RB) and 1-6. In shops each side has its own; Left / Right switch sides.
  The categories are the SRD's the editor's item lists filter by (now in the engine:
  `item_category`). Autoplay `filter TAB [sell]`; `status` prints `shop=… tabs=`.
- **Spell schools** are translated (the Spells tab, the creator's spells step) in the nine
  built-in languages.

### Spells refined
- The starter library keeps the 159 SRD spells that act in play: the 152 **story-only** spells
  (only their text: Wish, Mending, Prestidigitation, Identify…) and eight working ones of little use
  in this kind of game (Comprehend Languages, Tongues, Detect Poison and Disease, Detect Evil and
  Good, Animal Friendship, Dream, Plane Shift, Control Water) are gone, from the example too.
  Monsters' spell lists, the high elf's cantrip choice, the paladin's oath spells and the Ring of
  Animal Influence lost the removed spells. The SRD import (`cargo run -p rustpg2d-editor
  --example srd_import`) leaves them out too, and keeps a spell a project made act instead of
  turning it back into text.
- **A visual effect for every spell** (starter library and example): each of the 159 spells has
  its own animated impact (drawn as pixel art: bursts, rings, pillars of light, clouds, webs,
  thorns, shields, symbols such as a Z for Sleep or a heart for Charm Person, in the colours of its
  damage type or school), an area's effect as big as the area, a flying sprite for the 19 bolts and
  rays, and a sound for some (fire and big areas, healing and protective spells, Knock).
- **An icon for every spell** (starter library and example, one sheet `spell_icons`): a badge in
  its school's colour with a glyph for what it does in its element's colours (a flame, a
  snowflake, a heart, a skull, a shield…), a small second glyph, and its level as pips.
- The example has **every spell of levels 0 to 2** from the starter library (44 more: Shillelagh,
  Bane, Heroism, Shield of Faith, Scorching Ray, Spiritual Weapon, Web, Invisibility…), so every
  class picks and prepares from the full lists in its levels; with the Owl (Find Familiar) and the
  priced components ruby dust, platinum rings and incense. All in German too.

### Surprise attacks
- The hero can **start a fight by surprise**: by sneaking up on an enemy and attacking, by a shot
  from afar, or by **casting a combat spell** at an enemy outside a fight (the action bar's *Cast*
  and the Spells tab no longer refuse them: *No enemy in sight* when there is none). The move
  waits for the hero's first turn, aimed at that enemy (initiative as the SRD has it).
- **Surprise without sneaking:** enemies that hadn't noticed the hero (out of their sight, in the
  dark, behind a corner) are surprised when the hero strikes first (*Unnoticed* in the fight log).
- **Sneaking is a Stealth roll:** starting to sneak rolls Stealth once; enemies in sight notice a
  sneaking hero only when their passive Perception reaches it (it used to halve their sight
  range), so a good roll lets the hero walk right up to them. A hero no one noticed starts the
  fight hidden: the first attack has advantage. `status` prints `sneak=…:stealth=ROLL`.

### Art
- **Chairs** (example and starter library) are redrawn for sitting characters: the seat at the
  height of the thighs and the back right behind them in all four facings. Sideways, the sitter
  used to hang in the air beside the chair; now they sit on the seat with their back against the
  backrest. Facing up, the backrest is drawn over the sitter's lower back. The Wooden Chair item
  shows the new chair.
- The **hero** (the male human hero, the starter library's *Hero* character) has a new model with
  its own clips for every animation: walking, idle, sitting, sneaking, hurt and the weapon
  animations (sword, two-handed, thrust, bow, casting, unarmed, blocks). Skin, hair and clothing
  keep their colour choices (defaults: the old hero's look); the old hero's separate clip files
  are gone.
- The male **dragonborn** has a new model (example and starter library) with its own walk, idle,
  sword attack and spell-casting clips; hurt, sitting, sneaking and the weapon animations still come
  from the shared clips, and the colour features (skin, clothing) are unchanged.
- The **heroine** (the female human hero, the starter library's *Heroine* character) has a new
  model with its own clips for every animation: walking, idle, sitting, sneaking, hurt and the
  weapon animations (sword, two-handed, thrust, bow, casting, unarmed, blocks). Skin, hair and
  clothing keep their colour choices; the old heroine's separate clip files are gone.

### Fixes
- Long lists stuck under the mouse wheel when their first or last entry was selected (the menu
  pages such as achievements and saves, the creator's spells and store, the fight's Cast and Class
  windows): the wheel scrolls them now and takes the selection along when it would leave the view.
- Leaving the tavern's guest room with its key: the key went back on its hook right outside the door,
  which locked the door on the hero standing in it. It now goes back at the stairs.
- Translated runtime texts with a value starting with a letter of several bytes ("Überzeugen")
  weren't translated.
- **Text that overflowed its window** in longer languages (German, French, Russian…), found by
  checking every game window in four languages:
  - Hint lines no longer sit on a skinned window's frame (menus, character window, journal, map,
    shop, crafting, level-up, input boxes, rest, the action bar's lists).
  - Options: a wider value column ("Automatisch", "Спрашивать"); long labels end in "...".
  - Character window: the stats fit the panel, slot captions stay inside it, and a tab drops its
    key ("(C)") when its name is too wide; the item details give the hint room.
  - Fights: the action bar wraps to more rows instead of running under the map and character
    buttons; the Cast, Class and Reaction windows scroll (with "1-20 of 22") when they have more
    rows than the screen holds; a companion's long name is cut before its HP.
  - Shop: long item names get smaller, then cut, before the price button; a price that doesn't
    fit with "Buy" / "Sell" shows alone; "Not enough money." for coins.
  - Level-up: the value boxes move right of long labels ("Valeur de caractéristique").
  - Companion window, sheet, journal, map, achievements: titles, labels and the "Center" button fit;
    the empty journal page wraps; the achievements' counter moved next to the hint.
  - Item names and descriptions in the details box, and the shop's names, are no longer run
    through the runtime translation a second time.
- **Big maps with many hostile creatures ran slower than they should** (the example's wilds: 2.3 ms
  of every frame's update, now 0.4 ms). Each creature asked every frame whether it notices the
  hero, however far away, and every question added up all the map's lights and read the creature's
  senses. A creature farther than its sight now stops at once, and the light at the hero is worked
  out once a frame.
- A smaller cost of big maps, found the same way: every hunting creature went through all of the
  map's entities each frame, looking for party members and for characters of hostile factions.
  Both lists are made once a frame now.
- **A hitch once a second on big maps with a minimap**: the fog of war's picture was painted and
  uploaded anew each second (a million tiles in the wilds). It is made again only when the hero
  explored something, into the texture there is.
- **The editor's Database mode did most of its work copying**: every frame it copied all
  definitions twice and compared them twice (about three quarters of the view's frame on the
  starter library, less on small projects). It now reads the copy the undo history keeps; a frame
  costs two comparisons and no copy.
- **Undo steps of definitions keep what changed**, not a copy of all definitions each: the lists
  that changed, and of a list in which one definition changed only that one (100 steps of a big
  project could hold hundreds of megabytes).
- **Possible crashes taken out**: the fight's code assumed in 68 places that
  the fight still exists (the hero's death ends it in the middle of an action); every place now
  stops quietly when it doesn't. The editor's art jobs and the game's sound loading keep going
  when one of their threads fails, instead of taking the editor or the game down.
- Casting *Find Familiar* a second time gave a second owl. A caster's summoning spell cast again
  now replaces the creatures of its earlier casting.
- A summoned creature that vanishes (0 hit points, its time, the spell's end) stays in the map's
  list, inactive, until the next frame starts. Taking it out at once shifted the positions of the
  entities after it while the fight's code still held them.

## 0.27.0 — 2026-11-18

### Plugins
- **Script hooks**: scripts change what the engine does. *Database › Project › Script hooks*
  registers a script function on a hook, with a priority: `damage`, `heal`, `item_use`, `xp`,
  `level_up`, `buy`, `sell`, `craft`, `map_enter`, `new_game`, `save`, `load`, `menu_open` and
  `effect_apply`. The engine calls it with a map of what is about to happen (`#{target, amount,
  …}`) and uses the map it returns (or keeps it on `()`); several run in priority order, under an
  operation limit of their own. Only registered hooks are called. *Problems* checks hook names and
  functions; `status` prints `hooks=`. In the example, villagers who count the player a friend sell
  10 % cheaper and pay 10 % more.
- **Plugins**: add-ons with their own scripts, script hooks, menu entries, HUD elements, typed
  parameters and assets, in a folder of their own (`plugins/<id>/plugin.ron`), apart from the
  project's content. *Assets › Plugins…* adds them from a `.r2dplugin` file or the asset library
  (a newer version replaces the old one and keeps its settings), switches them on and off, orders
  them, fills in their parameters, exports them and sends them to the library. Scripts read
  parameters with `plugin_param(plugin, name)`. A plugin names the script API it needs (`api`);
  one needing a newer engine is left out and flagged in *Problems*. Exported games carry the
  plugins that are on; the starter library's plugins reach users' libraries (newer versions
  replace older ones). New manual chapter *Plugins*.
- **A versioned script API**: the script API has a version (0.27, `api_version()`). Functions say
  since when they exist (*since 0.27* in the manual) and deprecated ones what replaces them: the
  script check (*Save & check*, *Problems*, the agent server's `check_script`) warns about each
  call, completion marks them, and they keep working. Plugins name the API version they need.
  Policy: until 1.0 a function may change (a *Breaking:* line); from 1.0 deprecated functions
  work until 2.0.
- `heal_character(target, amount)` is the new name of `heal_npc`, which is deprecated (it heals
  the player too).
- **Starter plugins**: the starter library brings four plugins: **Calendar** (weekday and season
  under the clock, names and season length as parameters), **Hard mode** (more damage taken, less
  healing), **Minimap** and **Damage number styles** (bold, comic, quiet). The example game uses
  the Calendar and the Minimap.
- **Minimap HUD element**: `hud_minimap(id, x, y, size[, #{anchor, tiles}])` and plugins' `Minimap`
  HUD elements show the map around the player like the map screen does (fog of war, quest pins).
- **`damage_number` hook**: changes a damage number's text, colour and size when it appears.

## 0.26.0 — 2026-11-18

### Director's tools
- **Picture layers**: *Show picture*, *Move picture* and *Erase picture* put up to 100 pictures on
  numbered layers above the map and below the HUD, on the screen (by an anchor, like HUD
  elements) or on the map; moves change place, size, opacity, rotation and tint over seconds with
  an easing (linear, in, out, in-out) and can make the event wait; additive blending for glows.
  Saved with the game, a move in progress included. Scripts: `picture_show`, `picture_move`,
  `picture_erase`; `status` prints `pictures=`. The example's intro shows the Emberbrook sign as a
  title card.
- **Screen tint, flash and fade**: *Tint screen* (a colour over the screen that changes over
  seconds and stays, saved), *Flash screen* (left out when the player turned off screen
  effects), *Fade out* / *Fade in* (a fade-out lasts across map changes until *Fade in*). Scripts:
  `tint_screen`, `clear_tint`, `flash_screen`, `fade_out`, `fade_in`; `status` prints `screen=`.
- **Timers**: *Start timer* / *Stop timer* and the *Timer* condition: named countdowns, shown at the
  top of the screen in the skin's style or hidden, that run a function or fire a custom event when
  they run out; they pause in menus and dialogs and are saved. Scripts: `timer_start`,
  `timer_left`, `timer_stop`; `status` prints `timers=`. The example has a new errand, *Hot Soup*:
  bring Greta's stew to Elder Rowan before it goes cold.
- **Number and text input**: *Input number* (from, to, digits; typed, or Up / Down for the
  gamepad) and *Input text* (into a **text variable**, prefilled with its value) ask the player,
  and the event waits. Text variables show in any text by `{name}`, are saved, and have a *Text
  variable* condition and `get_text` / `set_text`; scripts ask with `input_number` / `input_text`.
  `status` prints `input=` and `texts=`. The example: a riddle board by the Whisperwood shrine,
  and naming the old stone house once it is yours.
- **Move routes**: *Move route* walks a character (or the player) through steps added with one
  button each, as in RPG Maker: moves, toward / away from the player, turns, waits, jumps (with
  a hop), speed, animation clips, sounds, walking through walls, scripts; skip blocked steps or
  wait, repeat, wait for it. Scripts: `move_route(target, ["move right 3", "jump 0,0", …])`;
  `status` prints `routes=`. The example's guard hops for joy in the intro.
- **Common events** (*Database › Common events*, `defs/common_events.ron`): named action lists kept
  once and used anywhere. *Call common event* (and `call_common(id)` in scripts) runs one in place
  with the caller's *self*; with a flag one also runs by itself: *parallel* (again and again
  beside play, in its own queue) or *autorun* (whenever no other event runs, holding the player
  until its actions clear the flag). Renames, *Usages*, the script check and library export know
  them; `status` prints `common=`. The example's seven quest rewards share one, `quest_reward`
  (also in the starter library).
- **Camera and scrolling text**: *Camera* pans (and zooms) to a tile, to a character it follows, or
  back to the player, over seconds with an easing; it stays while the event or cut-scene runs and
  then glides back by itself. *Scroll text* rolls credits or a story intro up the screen (headings
  with `# `, any background colour; hold confirm to speed it up, cancel to skip), also from a
  title screen entry. Scripts: `camera_to`, `camera_follow`, `camera_reset`, `scroll_text`;
  `status` prints `camera=` and `scroll=`. The example's intro pans over the village to Elder
  Rowan, and its title screen's *Credits* roll.
- **Music effects and sound control**: *Play music effect* plays a fanfare while the music ducks
  and comes back after; *Play sound* has volume, pitch and pan; *Play music* crossfades over a time
  of your choice. The project's *Game sounds* gain *Level up* and *Victory* fanfares (the end of a
  fight with enemies defeated). Scripts: `play_sound(id, #{volume, pitch, pan})`,
  `play_music(id, seconds)`, `play_music_effect`; `status` prints `music_effect=` and the crossfade
  in `music_fade=`. The example has a level-up and a victory fanfare (Grumbold's defeat), also in
  the starter library.
- **Faction membership**: factions have their own *Database › Factions* tab (moved from Project)
  with a *Members* list per faction: its races, character definitions (own or by race) and placed
  characters, with *Add a race…* / *Add a character…* and ✕ to change who belongs. A **placed
  character** can have a faction of its own (the map's inspector); the *Faction* fields always show
  and offer *New faction…*. In play, the **Set faction** action and `set_faction(target, faction)`
  move a character or the player into another faction (saved; hostility changes at once);
  `faction_of(target)` reads it, and `status` lists changed characters in `factions=`. *Problems*
  checks placed characters' factions. The example has Snik, a goblin peddler at the market who
  sides with the humans, and Rook, a deserter by a forest campfire who begs for mercy and, if
  spared, leaves the bandits (the *Deserter* is also in the starter library).

## 0.25.0 — 2026-11-18

### Look
- **UI skins** (*Database › UI skins*, chosen under *Database › Project › Look*): restyle every
  window and menu, the dialog box, the HUD and the toasts without code. Pictures are frames of
  sprite sheets drawn as nine-slices (corners kept, edges and middle stretched or repeated): a
  window frame, the dialog box, a **name box** for the speaker on the dialog box's edge, the HUD
  panel, buttons and tabs (also under the pointer), the selection cursor, toasts and frames around
  the HUD's bars. Colours replace the panels' background and border, button, cursor and toast
  fills, seven kinds of text (normal, dim, highlight, disabled, title, positive, negative) and the
  hearts and bars. Every part is optional: what a skin leaves empty keeps the built-in look, which
  is unchanged. High contrast always shows the built-in high-contrast look.
- A skin can add **colour names** for the dialog codes (`{c:ember}`).
- The skin form shows a live preview drawn by the game itself (a menu, the HUD, a toast, a dialog
  with a name box). *Edit › Problems* checks skins' pictures and the project's skin.
- The example game uses the new **Wood** skin; the starter library has Wood, **Stone** and
  **Classic** (the built-in look as a skin, to copy).
- Agent server: `upsert_def` / `list_defs` / `def_template` know `skins`; `set_project_config`
  sets `skin`. `status` prints `skin=`.

- **Title screen and menus** (*Database › Project › Title screen*, *Pause menu*, *Credits*): the
  title's background (a map with the tile the camera looks at, the hour and a slow drift, or a
  picture), a logo instead of the game's name, its music, how dark the background gets, the menu's
  place (left, centre, right) and whether it sits on a panel; the entries of both menus in any
  order, with **custom entries** that run a script function; a **Credits** page with the
  project's credits text. Without settings both menus are unchanged. A sketch in the editor shows
  the layout, *Play title screen* play-tests from the title screen, *Problems* checks the
  settings. The example opens on Emberbrook's market square at dusk under its new logo, with
  credits. `status` prints `menu_rows=` and `title_bg=`; the editor script has `playtitle`.

- **Script UI**: scripts put their own pieces on the HUD with `hud_text`, `hud_image` and
  `hud_bar` (set once, saved with the game, anchored to a corner, an edge or the centre; texts fill
  in their placeholders every frame, bars follow a variable or a character's HP with
  `"hp:NAME"`), and open windows with `window_open` (lines, pictures and buttons that run a
  function; a pause-menu entry of its own can open one as a page). The new placeholder
  `{item:coin}` counts an item the player has, in dialogs too. `status` prints `hud=` and
  `script_window=`.
- The example: Grumbold, a cave troll (the new *Cave troll* character, also in the starter
  library), guards a corner of the old mine with his health bar at the top of the screen; the
  pause menu has a *Village life* page (friends, home, achievements).
- *Edit › Problems* reports script function names passed as strings that don't exist
  (`then_call("f")`, a window button's `run: "f"`); window lines and button labels go into the
  translation templates.

### Fixes
- Help lines at the bottom of windows no longer run past the window's edge in long translations
  (and a few English ones): they are drawn a little smaller, or in two lines.

## 0.24.0 — 2026-11-17

### Fonts and languages
- **Project fonts** (*Database › Fonts*): TTF / OTF fonts the game draws with, each with its pixel
  grid (pixel fonts are drawn at whole multiples of it and stay crisp), scale, baseline, licence
  text and credit; *Browse…* copies the file into `fonts/`, and a sample shows it with Latin,
  Cyrillic, Greek, Japanese, Chinese and Korean text.
- **Font roles** (*Database › Project › Fonts*): a font for the windows and menus, the dialogs
  (with speech bubbles and captions), the HUD and the title, plus **fallback** fonts tried per
  character, so one line can mix a pixel font's Latin letters with a CJK font's characters. Games
  can now show every script their fonts cover; without fonts nothing changes (the built-in font,
  Latin-1).
- Exports carry the fonts the game uses with their licence texts (fonts it doesn't use stay out).
- *Edit › Problems* warns about characters of the game's texts or of a translation that no font
  of the project covers, and about missing font or licence files.
- The asset library and packages carry fonts; renaming a font updates the project's font roles.
- **Text for every language**: lines wrap between Chinese and Japanese characters too, never
  before a closing mark (、。」！, small kana) or after an opening one (「（); a dialog that types
  out stays in step with such lines. Taller fallback glyphs get room in the journal. The *Language*
  option names languages in their own script (日本語, Русский, 简体中文…). The editor's forms
  show the scripts of the project's fonts.
- Status: `fonts=` and `missing_glyphs=` (autoplay); the agent server's `list_defs` / `upsert_def`
  know `fonts` and `write_asset` writes fonts and licence texts; editor script
  `import font|fontlicense ID FILE`.
- **Message codes** in dialog and choice texts: `{c:gold}…{/c}` colours words (named colours or
  `#rrggbb`), `{i:item}` shows an item's icon in the line, `{w:0.5}` pauses the typing, `{s:2}`
  changes its speed, `{name:…}` the name box, and `{at:top}` / `{at:middle}` moves the box. The
  Dialog and Choice forms get a row to insert them and a preview; the script function `say_at`
  places the box. *Problems* warns about unknown codes, icons of missing items and translations
  that drop a code. The dialog log shows the text without codes; autoplay `status` prints
  `dialog_text=`. In the example, Greta shows the room key's icon and colours a few names.
- **The engine's own texts in more languages**: menus, windows, HUD and messages now come in
  French, Spanish, Brazilian Portuguese, Italian, Polish, Russian, Japanese and Simplified Chinese
  besides German (drafts made with AI help; native speakers' corrections welcome), so a game in one
  of them only translates its content. `zh` / `zh-cn` use Simplified Chinese, `pt` Brazilian
  Portuguese. *Problems* checks the fonts against these texts too; the character window's stats
  get room for taller fallback glyphs.
- **The example game** draws its texts in **monogram** (a CC0 pixel font by Vinícius Menézio, with
  Cyrillic and Greek), also in the starter library; the screenshots show it.

### Starter asset library
- **A download of its own**: the starter asset library is no longer built into the editor (which
  shrinks from 88 to 28 MB) but published with each release as
  `rustpg2d-starter-library-X.Y.Z.r2dlib` (about 40 MB). The editor offers it at its first start
  (*Assets › Starter asset library…*): **Download** fetches the file of the editor's own version
  from the release and checks it against the release's `SHA256SUMS`; **Load from file…** installs
  a file you downloaded. The file carries a format number: an editor reads only starter libraries
  of its own format, and says which version a refused one is for. Installing fills the asset
  library with the new assets; *Update asset library* works from the installed file.
- **Fonts for Chinese, Japanese and Korean**: Fusion Pixel Font (12 px, SIL Open Font License) in
  its Japanese, Korean, Simplified and Traditional Chinese forms, as fallback fonts for
  translations; monogram for Latin, Cyrillic and Greek.
- CI writes the file (`xtask dist`, or `xtask starter-pack DIR` alone), the release publishes it and
  lists it in `SHA256SUMS`, and the package smoke test installs it in the packaged editor.

### Documentation
- **The road to 1.0.0** (ROADMAP.md): releases 0.24 to 0.35 and 1.0.0. From 0.28 the rules follow the
  **SRD 5.1** (Wizards of the Coast's System Reference Document, CC BY 4.0): dice and checks, races,
  conditions, turn-based combat, the twelve classes, spells, equipment and monsters, replacing the
  engine's real-time combat, skills and mana. Until 1.0.0, compatibility gives way when it costs more than a feature
  (agreed per case, with a conversion where possible); from 1.0.0 every format change comes with a migration.
- README: the example has nine quests.

## 0.23.0 — 2026-11-16

### Homes and furniture
- **Homes**: `set_home(map, true)` makes a map the player's (`is_home(map)` asks), saved with the
  game. Quests and triggers hand out houses this way.
- **Furniture items** (*Database › Items › Furniture: Places prop*): used in a home, the item puts
  its prop on the free tile in front of the player (not on doors, arrival points, walls or other
  things). E at it asks *Use / Pick up / Leave it*: sit on the chair, sleep in the bed, open the
  chest, or take it back into the inventory (a chest only when empty). It works like any placed
  prop and stays in the save game. `status` prints `homes=` and `furniture=`.
- **Props that lie flat on the ground** (*Database › Props › Lies flat on the ground*): drawn under
  everyone like *Flat* decorations, in the game and in the editor, so a table placed on a rug stands
  on it. As furniture a rug may go under other things but not onto another rug; the Decorations tool
  puts such props on the *Flat* layer. The starter library's rugs and carpet runners lie flat.

### Doors
- **Props can be doors** (*Database › Props › Door*): E opens and closes them; a lock keeps a door
  shut until its key or a lockpick opens it, and closing it with the key locks it again. Villagers
  on their routes open doors on their way and close them behind them, locked ones only with the
  key in their inventory (and they lock them again). `set_locked` leaves an unlocked door closed;
  new `is_locked(target)`; `status` prints `doors=`.
- New prop **Door** (`room_door`, for doorways in timber walls) in the starter library.

### Languages
- **The bed's sleep question is translated** ("Sleep until 07:00?", *Sleep*, *Not now*): the engine
  builds it from its runtime texts, which fill in the hour.
- **Maps have a title** (map settings › *Title*): shown on the map screen, at its exits and in the
  save list, and translated like other texts (the example's maps are *Emberbrook*, *The Copper
  Kettle*, *Brom's Smithy*…). Without one the map's name shows with a capital.
- Translated now as well: character descriptions (the bestiary), props' furniture messages (the
  inn bed for paying guests), crafting windows' titles and their tools (named after a tool item),
  the save list's map and time, the title screen's *Continue* line, the slot in item tooltips, the
  journal's *People* names, the map screen's "more above / below" and *Sneaking*.
- The map screen's exit labels no longer cover each other, and the game's texts are drawn at whole
  pixels (umlaut dots faded at some positions).
- The example: German for all of the above; its coin count is one translatable line.

### The example: village interiors
- **Every house of Emberbrook has an interior**: the farmhouse (Hal and Beth), Oswin's cottage
  (with Lotte and Finnick), Finn's cottage and the old stone house. Their residents sleep in their
  own beds at night, and Hal and the children have lunch at home.
- **The Copper Kettle has an upper floor**: stairs by the east wall lead to the two guest rooms
  (the inn beds moved up there), Greta's room and a room Dagny the night guard rents by day, each
  behind a locked door. Renting a room from Greta gets you its **Room Key**; after the night it
  goes back on its hook when you step out onto the landing, and the room locks again. Greta and
  Dagny carry their own keys; the other rooms can be picked.
- New props **Stairs up** and **Stairs down** (they lie flat), also in the starter library. In the
  tavern a portal on the stairs leads to the other floor, and each staircase has an *Interact*
  trigger with *Teleport* to the same place, so a right-click (or E in front) takes the stairs too.

### The example: a home in Emberbrook
- **Elder Rowan's third quest, *A Home in Emberbrook*** (after *An Offering for the Shrine*): get
  the key to Halvar's old stone house from Brom, haul out the junk, pay the elder 100 coins, and
  the house is yours (`set_home`), with a chair to start and the elder's friendship.
- **Furniture**: a wooden chair, a small table, a bench, a bookshelf, a storage chest and a bed are
  made from planks at the sawhorse; Tilda sells flower pots, small rugs and chairs. All of them, the
  front door prop and the key are in the starter library.
- The stone house has a lockable front door (Halvar's key, or lockpicking 4).

## 0.22.0 — 2026-11-16

### Quests
- **The quest editor describes the whole quest** (*Database › Quests*): who gives it (a placed
  character's name or a character definition, and the name it goes by in the dialogs) and when
  (conditions: a **follow-up** after another quest), what the giver says **offering** it (lines, a
  question with two answers, the lines after each), each **step** (done when the player **talks
  to** someone (only when, e.g., carrying what is handed in), **reaches** the step's marker target,
  when **conditions** hold, or by triggers and scripts as before; what the giver says meanwhile;
  actions when it **starts** and when it is **done**, e.g. *Run script*) and the **rewards** (items,
  XP, skill points, any actions). The game plays it: the giver needs no triggers. A summary line
  sums the quest up; character forms list the quests they give.
- In play: characters offer their quests after their own *Interact* triggers (not while they lie in
  bed) and have a **!** over their heads while they do; a talk step's character gets the quest
  marker; the journal shows who gave a quest and its rewards. Step actions and rewards run however a
  quest moves on (also by the *Quest* action and scripts). `status` prints `offers=`.
- The example's seven quests are described this way (their givers' quest triggers are gone), and
  the elder has a **follow-up**, *An Offering for the Shrine*: a step runs a script at the shrine,
  and the reward, the starter library's new script function `quest_thanks()`, makes the giver like
  the player more (every given quest of the example rewards that too).
- **Quest markers follow the quest's logic**: a talk step whose conditions don't hold yet (bring
  the flour, the baked loaf, the remedy, the locket) leads to what to fetch or make first (*Until
  then, leads to*: the raided cart, the oven, Wren's alchemy table, the mine) and to the character
  once they do; a target several maps away gets its marker at the exit on the way there (from the
  tavern or the bakery, the door; from the village, the forest for the mine). The example's quests
  lead this way, and the elder's follow-up points to the village beehive.
- **Quest objects**: placed items, props and characters listed in a quest (map + name) are hidden
  until it is started and appear once while it is active (taken items stay taken). In the example
  the raided cart and its flour sacks (*Bread for the Festival*) and Halvar's locket (*Rumours at
  the Tavern*) can no longer be found before the quest.
- AI agents: `def_template quests` shows the new fields, the `design_quest` prompt builds quests this
  way, and `get_map` prints a map's own triggers (`triggers: true`).

### Gameplay
- **Signposts are found by coming near them**: within 5 tiles of a signpost the player notices it
  ("A signpost! I can travel from here now.") and fast travel offers it, without pressing E there
  first. Built as content: a *Trigger* zone around each signpost runs the new library script
  function `signpost_seen()`; the example's four signposts have their zones.

### Editor
- **Repository mode** for working on R(ust)PG2D itself: started with a checkout of the repository as
  its current folder, the editor opens `example_project/` directly (as a folder) and uses the
  repository's starter library as its asset library, so *Send to library*, the Asset Library
  window and `library_send` change the repository's files; a *Repository* badge in the status bar
  shows it. A project argument opens that project instead, `RUSTPG2D_LIBRARY` picks another
  library, `RUSTPG2D_REPO=0` turns the mode off. The starter library's own folder never gets the
  built-in starter set applied (assets deleted there stay deleted). Editor script `status` prints
  `repo=` and `library=`.

## 0.21.0 — 2026-11-15

### Breaking
- **Maps are painted; tiles are gone.** Tilesets, tile layers, auto-tiling terrains and the tile
  tools (Brush, Rectangle, Fill, Erase, Pick, Terrain, the layer list, *Database › Tilesets*) are
  removed: a map's ground is painted with materials and everything on it is a decoration or an
  entity. Projects, asset libraries and `.r2dpack` packages from before **convert once**: the editor
  copies a project (`<name>-backup-tiles`, or `<name>-backup-tiles.r2dproject` for a project file)
  and a library beside themselves first. The ground layer becomes painted ground (a material per
  kind of tile, shared by picture with existing materials; terrain edges keep their shape in 8 px
  cells), the other layers decorations (*Detail* = *Flat*, *Overhead* = *Above*) of props made for
  the tiles (`terrain_tile_12`, over a sheet of the tileset image; solid, low, ladder, light and
  animation kept), tile structures structures of ground and decorations. Nothing walkable gets
  blocked; entities, zones, triggers and save games stay. The game reads only converted maps (a
  tile map loads without its tiles and warns). The example and the starter library are converted.
- **Structures** hold painted ground (materials, cells; *remove the map's ground*), decorations and
  tiles that clear the map's decorations, besides collision and entities. The structure editor's
  tools are *Paint ground*, *Erase ground*, *Remove map ground*, *Place decoration*, *Clear map
  decorations*, the collision tools and *Place prop*; region copy and paste take ground and
  decorations.
- **Tiled import** converts the tiles the same way (Wang sets as terrain edges).
- **AI agents**: `set_tiles`, `paint_grid`, `fill_rect`, `paint_terrain` and `tileset_legend` are
  removed; `create_map` `fill` is a material; `get_map` prints the collision, the ground and the
  decorations (no layers); `view_image` shows sheets and material textures.
- **Editor scripts**: `brush`, `layer`, `terrain`, `terrainpaint`, `terrainedit`, `terrainblob`,
  `tilepick`, `stlayer`, `ststamp` and `tool brush|rect|fill|erase|terrain` are removed; `sttool`
  takes `ground|keep|noground|decor|cleardecor|solid|walkable|auto|prop`, new `stmaterial ID`,
  `stdecorlayer flat|sorted|above`; `dump X Y` prints the tile's material; `status` no longer prints
  `tilecache=`.
- **Props** can be **animated** (*Animation*: frames of their sheet and a speed), also as
  decorations; *New asset…* makes a **ground material** (a texture drawn in the pixel editor) instead
  of a tileset; a new project starts with grass, dirt, sand, water, cobblestone, flagstones and
  wooden floor, the *Forest* and *Rocks* scatter sets and a stone wall and a fence.
- **The example is repainted** on its converted maps (uids, quests and triggers kept): every
  building is one picture (eleven new building props: *Small red-roofed cottage*, *Red-roofed
  cottage*, *Red-roofed house*, *Small red-roofed house*, *Timber-framed hall*, *Stone house*,
  *Small stone house*, *Thatched cottage*, *Thatched stone cottage*, *Thatched farmhouse*,
  *Chapel*; lit windows keep their glow with *Window glow* lights), the forests are tree props
  (shifted and mirrored at random, big ones among them; the old tree tiles stay blocked so paths
  don't change), fences, walls, rocks and furniture are drawn in front of or behind characters,
  road, river and shore corners are rounded, and the rugs and carpet runners are decorations with
  their borders again. The structures follow; the new props are in the starter library.

### Gameplay
- **Weapon animations**: characters fight and stand the way their weapon asks: a spear thrusts, a
  bow is drawn, a two-handed weapon swings overhead, bare hands punch, a sword-and-shield fighter
  waits in a guard stance and raises the shield to block. Items name the animations (`attack_1h`,
  `attack_2h`, `attack_thrust`, `attack_bow`, `attack_crossbow`, `attack_cast`, `attack_unarmed`,
  `idle_1h`, `idle_2h`, `idle_bow`, `idle_spear`, `block_shield`, `block_weapon`, `block_2h`),
  estimated from the weapon when not set, and 3D models map them to clips; a model without the clip
  plays its plain animation. Each attack and block clip has a **hit point** (where the blow lands):
  enemies wind up to it and swing from it, the player's blow (still dealt at once) lands a quarter
  into the strike. `status` `anims=` names the chosen animation (`player:strike>attack_thrust`).
- The example's hero has nine new clips from Meshy's library, and every person of the example and
  the starter library shares them.

- **Backpacks**: a new *Backpack* equipment slot. A backpack shows on the character's back (its 3D
  model on the upper back, also on characters) and gives the player its *Extra inventory slots*
  while worn; taking it off packs the items of those slots into free ones, or stays on when they
  don't fit. The example has three, modelled for it: a Small Backpack (+6) and a Traveller's Pack
  (+12) in Tilda's shop, a Magic Backpack (+24) in the bandit chief's loot. `equip` / `unequip`
  take `"back"`; `status` prints `bag=used/slots` and `held=` `who:item@back`.

- **Photo mode**: P (or *Photo mode* in the pause menu) freezes the world, hides the HUD and frees the
  camera: move (keys, stick, mouse drag), zoom 0.5× to 3×, hide the player (H), another hour's light
  ([ / ]); E / Space takes a picture of the world alone as a PNG in the Pictures folder
  (`<Pictures>/<game>/`, else beside the save games; the web game offers a download). Exported
  Flatpaks may write to the Pictures folder. `status` prints `photo=`.

- **Character window**: the equipment slots sit around a bigger figure of the player where things
  are worn (head and body armor, right hand and tool on the left as the figure faces you; backpack,
  clothing and left hand on the right; a two-handed weapon shows faded in the left hand). Arrows and
  the d-pad move between them by position; item names and numbers are in the details line.
- **Battle stance and battle music**: characters stand upright and relaxed out of combat, a
  one-handed weapon at the left hip, and take their weapon's stance with it in the hand when a fight
  starts (hunting, attacking, a companion fighting; the player when engaged, striking, blocking or
  hurt; four seconds after the last). Enemies engaging the player crossfade the music to the project's
  **Battle music** (a map can choose another or none) and back afterwards. The example has a new
  track, *Steel in the Woods* (`music_battle`), composed with the old example music's synthesizer,
  now in `scripts/sounds/music/` with all four tracks. `status` prints `battle=`, `music_fade=` and
  `@hip` in `held=`; muted games follow the music for `status` too.

- **Accessibility** (Options › Accessibility): **Text size** Normal / Large / Larger for dialogs,
  choices, messages, speech bubbles, captions and the item details; **Captions** for sounds and
  music (a sound's new *Caption* field, translated; the side a world sound came from; the example's
  and library's sounds have them); **High contrast** (black panels with bright borders for the HUD,
  windows, dialogs, messages and captions, black-on-white speech bubbles, outlined damage numbers);
  **Hold to repeat** (holding Attack keeps attacking, holding E or the right mouse button keeps chopping or mining). `status`
  prints `captions=`; the autoplay command `rhold X Y SECS` holds the right mouse button on a tile.

- **Tabbed Options**: the Options page has tabs (*Graphics*, *Sound*, *Gameplay*, *Accessibility*),
  switched with Tab / LB / RB or a click; *Controls…* is on the Gameplay tab, and *Reset tab to
  defaults* resets only the open tab. `status` prints `menu=options:<tab>`; `wintab <tab>` clicks one.

- **Painted ground** (*Painted Worlds*): a map's ground is a grid of 8 px cells painted with
  **materials** (*Database › Materials*: a seamless texture, crisp
  or soft edges, raggedness, priority, a rim, walking Walkable / Solid / Low, footsteps, flow). The
  game draws it with a shader, so roads, shores and meadows get natural, uneven edges; hitboxes
  collide with the cells (water stops you at its drawn edge, shots fly over it), route planning
  counts tiles blocked when half their cells are, footsteps follow the material. The starter
  library brings 17 materials made from the terrain tiles. Map files are format version 3 (older
  maps convert, see *Breaking*). Editor script `ground`, `gpaint`, `gline`, `gfill`, `newmap … blank`;
  `status` prints `ground=`.
- **Ground tool** (P, the ribbon's *Paint* group): material cards with names (the map's first,
  their swatches repeating the texture as on the map, a search box), a round or square **Brush**, a **Line** for roads and streams, a **Rectangle**
  (floors, carpets), **Fill**, and *Snap to tiles* for rectangles, squares and line ends; [ ] change the size, Shift erases, right-click picks the
  material, one undo step per stroke. AI agents: `paint_ground` (circles, strokes with a width,
  polygons, rectangles), `fill_ground`, and `get_map` prints the ground as a material grid.
- **Animated materials**: a material's texture can hold **animation frames** side by side
  (*Animation*: frames and frames per second; together with *Flow*), drawn by the ground shader in
  the game, the editor and the web build. The example's water ripples again (its old tile
  animation), the starter library brings animated **lava**, **swamp water** and a **waterfall
  pool**, and converting an old project turns animated ground tiles into animated materials. The
  pixel editor draws the frames one at a time (frame strip, Copy / Paste, a tiled preview), each
  wrapping on its own; changing *Animation* adds or removes frames in the texture.
- **Material form**: a live **preview** beside the settings draws the material as on a map (a round
  and a square patch on a neighbour material of your choice, *Swap* for the other way round) with
  its edge, raggedness, rim, priority and flow, following every change and the strokes not saved
  yet; the **texture is drawn right under the form** in the pixel editor as a seamless picture:
  copies around it, pencil, line, rectangle and fill wrap across its edges, *Size* in steps of 8 px;
  *Draw a new one* makes a texture for a material without one (16 to 128 px). Editor script
  `pxopen REL W H seamless`.
- **Straight** material edges: exactly along the 8 px cells, with square corners, the rim as a
  border. The example's wooden floor, stone tiles, carpet (with a gold border), rug and the
  converted tile materials use them; the converted materials got real names (*Darkness*, *Cream
  floor tiles*, *Tall grass*, *Plank deck*, *Straw*…), and so did the props made from the old
  tiles (*Hedge*, *Berry bush*, *Wooden door*, *Lit window*, *Ladder*, *Dungeon torch*…: 48 in the
  example, 80 in the starter library; ids like `hedge` instead of `terrain_tile_43`).
- **Decorations**: props placed freely as pictures (trees, rocks, flowers, fences, walls,
  buildings) on a layer (*Flat* under characters, *Sorted* with them, *Above* over them), with their
  prop's hitbox, solidity, light and the new *Ladder* flag, but no states or triggers, so maps hold
  tens of thousands (67 000 trees on a 1024 x 1024 map at full speed). The **Decorations** tool
  (O): *Place*, *Line* (on the prop's new *Snap to* grid; **wall sets** pick their corner, end and
  crossing pieces by their neighbours), *Scatter* with **scatter sets** (*Database › Scatter sets*:
  weighted props, density, spacing; the starter library brings *Forest*, *Rocks*, *Wild plants*) and
  *Erase*. Stone and plaster wall blocks and a wooden fence join the starter library. The collision
  view shows decorations' hitboxes and the ground's blocked cells. AI agents: `place_objects`,
  `scatter`, `erase_objects`; `get_map` lists decorations, its collision grid counts them and the
  ground; `write_asset` takes `materials/`.

### Events and scripts
- New action **Rush to (fighters)** and script function `rush_to(target, to)`: a character with
  *Chase* behaviour runs to where another character (or the player) is, following them for 15 s,
  and fights whoever it sees on the way.

### Editor
- **Items**: equipment kind **Backpack** with *Extra inventory slots*; the 3D model's hold style
  **On the back** (estimated: held at the middle of its flatter side), previewed on the back. The
  character editor has a Backpack row.
- **Items › Animations**: what characters play attacking, standing, walking and blocking with the
  item, the estimate beside each empty field with how many models have it; *Estimate animations*.
  The 3D model preview plays them and has *Blocking*.
- **3D models**: the *Weapons* rows of *Animations* with a **hit** point per attack and block;
  *Sneak* is listed too. **Shared clips › Copy clips** plays another model's clip files fitted to
  this model's bones (same bone names, as Meshy's rigs have), so clips bought once serve every
  model (script `modelshareclips`).
- **Generate art › 3D model clips**: buys weapon animations (or sneak, craft, farm, chop, sleep) for
  an existing rigged model; its file is rigged again, the clips become a shared clip file.
- **Problems** reports items naming an animation no model has, model animations whose clip is
  missing, and missing model or clip files.
- Held 3D items no longer point back into the forearm when a clip turns the fist over.

### AI agents
- New tool `share_model_clips {model, from, anims, replace}`; `generate_art` takes kind `clips`;
  `model_info` lists shared clips and the weapon animations with their hit points; the item and
  model templates of `def_template` describe `anims`, `shared_clips` and `hit`.

### Tools
- `model_sheet --clip ANIM=CLIP` renders another animation name's clip.

### Fixed
- Enemies shot or hit from beyond their sight went on with their routine: now an enemy hurt by the
  player or a companion notices where the attack came from, is surprised, alerts its kind and hunts
  the attacker (a killing blow alerts no one).
- Hunting enemies out of sight walked straight at their goal and got stuck behind trees; they now
  find their way around (A*).
- The bandit chief's men stood among the trees when he called them: they now rush to him and fight.

## 0.20.0 — 2026-11-14

A living village: villagers talk in passing and become friends, the world sounds like where you
stand, quests show where they lead, signposts connect the maps, careful players sneak, games ship as
one data file and projects are one file. The hero, the elves and the villager woman are new.

### Gameplay
- **Stealth**: Left Ctrl or V (gamepad: left stick click, which no longer hides the interface)
  toggles **sneaking**: half speed, soft steps, *Sneaking* under the hearts. Hostile characters notice
  the player within their sight times 0.4 (dark) to 1 (lit) by the light at the player (the map's
  lighting and clock, light sources near them, their own lantern), half that while sneaking, behind
  walls half again, within three quarters of a tile always. A hit on an enemy that hasn't noticed
  anyone is a **sneak attack**: double damage, shown like a critical hit. New skill effect *Sneak
  attack* (+ % per level), script function `is_sneaking()`, a model's **sneak** clip (else the walk,
  slowed); `status` prints `sneak=`.

- **NPC barks**: the *Bark (speech bubble)* action and `bark(who, text)` show a short line in a
  speech bubble over a character's head that doesn't stop play: one of several lines at random,
  never the same twice in a row, translated and with placeholders like dialogs, staying 2 to 7 s
  by its length. A character more than 12 tiles from the player, or away on its routine, says
  nothing. `status` prints `barks=`.

- **Soundscapes and footsteps**: an *Ambience* zone plays a looping sound, full inside the zone and
  fading out around it (several mix; the player's *Ambience volume* applies); steps sound like the
  ground: a footstep sound per terrain, and per tile for floors (the topmost layer under the
  characters decides, so a bridge sounds of wood). Steps fall where the feet land in the walk animation (two per
  cycle), for the player and, quieter, characters within six tiles. `status` prints `ambience=`.

- **Friendship and gifts**: the journal's new **People** page shows the characters the player is
  friends with in ten hearts (variables `friend_<name>`, 0 to 100). New script functions for
  triggers that serve many characters: `used_item()` (the item a *Use item* trigger reacted to),
  `self_name()` (the trigger's placed character or prop) and `is_consumable(item)`.

- **Quest markers**: a quest stage can lead to a placed character, prop or zone on a map (*Database ›
  Quests*, *leads to*). While it is current a golden marker bobs over the target, an arrow at the
  screen's edge points to it when it is off screen, a target on another map is shown at the exit
  leading there, and the map screen pins the spots with the quest's title. *Options › Quest
  markers* switches them off; `status` prints `markers=`.

### Publishing
- **Games ship as one data file**: *Export game* packs the game's maps, definitions, scripts,
  translations, images, sounds and models into `data.pack` next to the game (in a macOS app: in
  `Contents/Resources`) instead of a `data` folder. The game reads the pack's table of contents at
  start and each file when it needs it. The pack is scrambled so that a text or image editor shows
  noise (not protection). *Pack the game's files into one file* in the export dialog (on by default)
  can be unticked for a loose `data` folder; games exported loose before keep working. The web
  export uses the same pack format. Editor scripts: `exportgame` and the other export commands take a
  last word `loose`.

### Editor
- **Size of a character** (*Database › Characters*, *Size* in percent): how big a character is drawn
  compared with its 3D model's height, times its race's size: the figure, what it holds and its
  hitbox. Placed characters of the definition get it, the player that of the player character.
- **Default colour of a colour feature** (*Database › 3D models*, colour features: *Default colour*):
  the colour a part takes when a character chose none, also the character creator's first choice
  (*As drawn*, now with its swatch). For art whose own colours don't suit it. Agents set it with
  `upsert_def` (`features: [{…, default}]`).
- **Projects are one file**: a project is a single `<name>.r2dproject` (the same format as an
  exported game's `data.pack`). The editor works on an unpacked copy of it and writes the file again
  within two seconds of every save and before closing or quitting, replacing it in one step; work
  saved just before a crash is recovered when the project opens again, and a project file changed
  by something else while open is never overwritten (your work goes to a "(changed 1)" copy).
  New projects (the wizard asks for a file name) and the *Example project* copy are project files.
  **Project folders are converted** when opened (*File › Open project folder…*, the recent list, the
  command line): the editor writes `<folder>.r2dproject` beside the folder and leaves the folder as it
  was. `RUSTPG2D_FOLDER_PROJECTS=1` opens folders as they are (for projects kept in version control).
  The export dialog suggests `releases` beside the project file; *Database › Project* shows the
  project file and its working copy. Editor scripts: `openfolder`, `packnow`, `packtick`; `status`
  prints `projectfile=`.
- Fixed: saving a map made the editor reload it from disk a second later ("Changed on disk,
  reloaded: the open map"), which also emptied its undo history. The editor's own saves of maps,
  scripts and translation templates no longer count as changes on disk.
- The zone inspector's *Ambience* kind (sound, volume, fade), a **Footsteps** sound per terrain and
  *Pick footstep tiles in the grid* in *Database › Tilesets* (footprints mark them).

### Example project
- **Sneaking**: the *Sneaking* skill (+25 % sneak attack damage per level; also in the starter
  library with its hood icon), a creeping walk for every playable model (Meshy's *Sneaky Walk*),
  and a sign on the way to the bandits' camp in Whisperwood that hints at a night approach (English
  and German).
- **New hero and elves**: the hero, the elf man and the elf woman are new chibi 3D models in the
  style of the cast (made with *Generate art*), rigged again: their arms no longer turn the palms
  forward while walking. The hero looks more heroic, with short hair. Ids, names, heights, clips and
  the colour features' offered colours are the old ones (starter library too); the hero's boots got
  their own brown so that a hair colour doesn't dye them.
- **The villager woman** is a new chibi 3D model too (red hair, green dress), rigged again: her
  palms no longer face forward while walking.
- **Relaxed idle**: standing characters no longer hold the right arm bent forward as if ready to
  strike; both arms hang relaxed (the idle clip's right arm now mirrors the left). Every humanoid of
  the example and the starter library, and the built-in mannequin. A held weapon rests low at the hip.
- **Realistic figures in the starter library**: *Hero (realistic)*, *Elf (realistic)* and *Elf woman
  (realistic)* (`hero_realistic`, `elf_realistic`, `elf_f_realistic`: models and characters), slimmer
  and more lifelike than the example's cast, drawn at 115 % (*Size*).
- *The Strange Lights* moves on to "open the east gate" as soon as the player leaves the elder's
  house with the gate key (a village *Map enter* trigger), not only when the gate is unlocked, so
  its quest marker leads to the gate instead of back to the emptied chest.
- **Quest markers** for every stage of the example's quests with one place to go (the chest in the
  elder's house, the shrine, the slime den, Tilda, the mill's cat, the raided cart, Bram, Wren, Pip,
  Brom, Halvar's locket, the elven herbalist).
- **Emberbrook's friends** (starter library content on the villager definitions): a chat a day
  and gifts raise friendship; fourteen villagers have gifts they love, like and dislike and give
  something back at five hearts (English and German). The baker's and the fisher's daily restocking
  triggers are back in the library's versions too.
- **Fast travel by signposts** (starter library content: the *Signpost* prop and its script):
  pressing E at a signpost marks it found and offers the other signposts found so far; the trip
  takes hours on the clock, and the roads are too dark at night. Signposts in the village square,
  the Whisperwood clearing, at the old mine and in the Wilds (English and German).
- **Emberbrook sounds like a place**: birds over the village, the forest and the Wilds, the stream
  rushing along its banks, wind in the Wilds, drips in the mine, the tavern's murmur, and steps on
  grass, dirt, stone, wood and snow. The ten sounds (synthesized, `scripts/sounds/make_sounds.py`)
  and the tilesets' footsteps are in the starter library.
- **Emberbrook talks**: the crier calls the news in the square, the night watch calls the hours,
  Tomas sells apples at the market (and grumbles when it rains), Finn shushes you at the pier, the
  elder looks up from his book, and the baker, the smith and the innkeeper greet you as you come in
  (English and German).

## 0.19.0 — 2026-11-12

Lighter characters: the pose atlas keeps what is drawn, characters turn diagonally, games get
their player's face as icon, big maps stay smooth zoomed out in the editor, and the editor's
forms are tested by clicks.

### Characters
- **Eight facings**: 3D characters walking along a diagonal are drawn turned halfway between two
  facings, the player and characters on their routes alike. The facing itself stays four-way
  (interaction, maps and saves are unchanged). *Eight facings* in *Database › Project* (on by
  default) turns it off; `status` `anims=` prints the direction (`walk@se`).
- **Character pose memory** (*Database › Project*, `model_atlas_mb` in project.ron): the GPU
  memory for rendered poses of 3D characters, 8 to 128 MB (default 32, as before). Raise it for
  big casts on screen at once, lower it for small GPUs. `status` prints the most pages and the
  pages cleared (`models=poses/pages/most p/renders r/total/cleared e`).

### Editor
- **Big maps stay smooth zoomed out**: zoomed far out, the map view draws each 32 x 32 block of
  a tile layer from a picture rendered once, instead of every tile in every frame. On a 256 x 256
  map with four full layers the map view took 17.7 ms a frame at 16 % zoom (the editor fell to
  55 fps), now 1.3 ms; at 25 % 9.4 ms, now 0.9 ms, and the picture is the same. Painting, undo,
  terrains, pasting and tileset edits show at once; animated tiles keep moving. The editor's
  `status` prints frame timing (`fps=`, `frame_ms=`, `canvas_ms=`) and `tilecache=`.

### Releasing games
- **The player's 3D model as the game's icon**: a game without a player portrait (and no icon
  picked in *Export game*) used R(ust)PG2D's emblem; now the export renders the head and
  shoulders of the player character's model for the AppImage, Flatpak and macOS app icons. Every
  export also writes the icon as `icon.png` into the game's data, so the game's window shows the
  same icon (the custom icon included, which only the packages showed before).

### Fixes
- **Poses in use stay cached**: when the pose atlas was full, the page *filled* longest ago was
  cleared, even when its poses (the player's walk) were drawn every frame, and they had to be
  rendered again. Now the page *drawn* from longest ago goes (in a test with the smallest atlas,
  about 10 % fewer renders while exploring the village).

### Maintenance
- **Editor UI tests**: `cargo test` clicks and types in the editor's forms without a window
  (`egui_kittest` on a headless editor): an item's name, its Food tick and Ctrl+Z, a character's
  race and speed, the project's *Eight facings* and *Character pose memory*, each checked in the
  saved files. A form that stops saving a field fails them.
- **GitHub Flow**: `master` is the only long-lived branch. Features, fixes and Dependabot updates
  merge into it by pull request; a `release/X.Y.Z` pull request (a patch release too) runs the
  platform builds and publishes the release when merged. The `develop` branch, hotfix branches
  and the back-merge pull request after every release are gone (`check-branch`, CI, the Release
  workflow, Dependabot, AGENTS.md).

### Documentation
- **Caveats and performance characteristics** (`Documentation/architecture.md`) describe the 3D
  characters: models loaded at start, the pose atlas and its render budget, recoloured textures;
  the roadmap plans 0.19.0 (*Lighter characters*) from that review.

## 0.18.2 — 2026-11-12

### Fixes
- **Characters in the Asset Library window**: its character cards showed "?" instead of the
  characters (the window read 3D models only from a library the main editor had loaded), and the
  *Add from library* dialog stopped drawing them after the first two dozen (its renderer's
  per-frame budget was never renewed). Both draw every character now.

### Documentation
- **Screenshots of the 3D cast**: the README banner and table and 16 pictures of the Creator's
  Manual (dialog, market by day and night, combat with the bandit chief, character window, shop,
  crafting, skills, spells, the map editor, lighting preview, daily schedule, character form, item
  form with its hold preview, pixel editor, the Asset Library window with its characters) show the 3D characters and the
  new item models; a new one shows the fisher at work.

## 0.18.1 — 2026-11-12

### Fixes
- **Items' 3D models travel with exported games and the asset library.** 0.18.0 left the model
  files of items out of game exports (held items showed as their pictures), asset library packages
  and the starter library: exports and packages carry them now, and an asset library made by
  0.18.0 gets the missing files the next time the editor opens it.

## 0.18.0 — 2026-11-12

Characters in 3D, and the peoples of the world (0.17.0 was not released on its own: its races,
factions, Meshy art and asset library updates ship here).

### Breaking
- **Characters are 3D models; figures are removed.** Every character of the example and the starter
  library is a rigged 3D model (47 people modelled with Meshy from their figures, 9 animals fitted to
  rig templates) and 16 holdable items have 3D models. Figure sheets (`kind: Body`), their colour
  features, playable / female flags and hand marks are gone: old sheets load as plain sprites, and a
  look naming an old figure plays the model of the same id, else the **mannequin** (built into the
  engine; projects may have their own). Removed with them: the sprite editor's Hands tool, the 2D
  *Character* kind of Generate art, the LPC import and Aseprite figure tags, `edit_frames`' grip
  operations, the editor script `pxgrip` / `pxhands` / `pxpreview` and `charset body|size|from` and
  `source draw`. Races and the character creator list models; the creator offers playable models.
- **Layered characters are removed.** Characters are figures: complete pictures (clothes and hair
  painted in, hands empty) on one sheet with walk, idle, attack and hurt rows. Bodies with skin
  and hair reference ramps, hair styles, beards, outfits, armor overlays, female and race cuts are
  gone; worn armour and clothing show only in a figure's art (they still count in play), and held
  items are drawn at the figures' hand marks (*Characters*).
  Projects, asset libraries and save games of earlier versions load: sheets of the removed kinds
  become plain sprites, layered characters keep only their body (a layered body shows its
  reference colours), and saved player looks keep only the body. *Update asset library* offers the
  layered and `_classic` sheets of the starter set for deletion. The character creator's skin, hair
  and beard lists, the races' looks, items' *Held sprite* and armor's overlay sheets are removed;
  the editor script `entskin` is now `entcolor`, and `charset` takes `color FEATURE RRGGBB`.

### Characters
- **Colour features** (*Database › Sprite sheets › Colour features*): mark the parts of a figure
  that can take other colours (skin, hair, clothing, eyes, …) by clicking the art's own shades, and
  the colours each offers; a preview shows the figure in every colour. Characters choose a colour
  per feature (the character editor, a placed NPC's own look, `entcolor`); the game keeps light and
  shadow. The **character creator** shows a colour row for each feature of the chosen figure. In
  the example and the starter library: the hero, the heroine, the elves, the female dwarf and the
  villagers (skin, hair, clothing) and the dwarf (skin); two villagers wear their own colours.
- **The character editor** replaces the character builder: figure cards, colour swatches per
  feature, *Random colours*, equipment and carried items, the animated preview.
- **New character…** starts from an existing figure, a **new figure sheet to draw** (blank or a copy
  of a figure of the same size, opened in the sprite editor), an **import** or **AI generation**.
  LPC imports now bring the attack (slash) and hurt rows along and always become figures; Aseprite
  exports with tags named after the animations (`walk_down`, `attack_left`, …) become figures.
  AI-generated characters get a person's speed and hitbox, portraits can be made for a character
  (*For character*, `portrait_for`), and finished art opens in the sprite editor with *Edit in
  sprite editor*. Agents get `sheet_colors` (a sheet's exact colours, where they appear, their
  feature).
- *Update asset library*: retired assets that only replaced assets used can be deleted in the same
  update.
- **Animating figures in the sprite editor**: figure sheets always open with their 16 labelled
  rows and an animation panel (walk, idle, attack, hurt per facing; play / pause / next frame, a
  frame strip), **onion skin** (the previous and next frame over the selected one), *Duplicate*,
  moving a frame's pixels (arrows, Shift+arrow keys), copy / paste / clear a row, *Mirror Left to
  Right* (one animation or all), *Fill idle & hurt* from the standing frames and *Replace colour*
  in a frame, row or sheet; every operation is one undo step. Agents get `edit_frames`. Editor
  script `pxanim`, `pxplay`, `pxonion`, `pxdup`, `pxnudge`, `pxrow`, `pxfill`, `pxreplace`,
  `pxundo`; `status` prints `pixel=`.
- **Visible equipment: what characters hold is drawn in their hands.** Figure sheets mark per
  frame where the hands are and how they are turned (a position, the grip axis a handle runs
  through the fist, a size, in front of or behind the figure; frames without marks use the standing
  frame). The weapon, the left-hand item (shields, lanterns, torches), bows in the left hand,
  two-handed weapons along the line through both fists, a tool while it is used (the fisher's rod,
  with the line from its tip; the farmer's hoe) and carried props are drawn there, in the game, the
  character window and the character editor's preview. Items have a **Held** section: an own
  picture or the icon, the **hold point** (click) and **orientation mark** (drag) that lie on the
  hand, the size and the hand, with previews in a figure's hands; a picture held to the left is
  mirrored across its axis, so a raised rod stays raised. Props have a **Carried** section.
- **The Hands tool** of the sprite editor (H): place, turn, resize and remove the marks,
  **Estimate** them from the outline (walking hands hold things forward through the fist; in
  attacks the raised or swung fist, its axis across the arm), **Swap hands** (archers), preview
  items in the hands; frame operations keep the marks in step. *Generate art* draws people with
  empty hands and estimates their marks. Agents: `edit_frames` gains `set_grip`, `clear_grips`,
  `estimate_hands`, `swap_hands`. Editor script `pxgrip`, `pxhands estimate|estimateall|clear|swap`,
  `pxpreview`; `status` prints `held=`.
- **3D characters (first part)**: a character can be a rigged 3D model instead of a figure
  (`defs/models.ron`: a `.glb` under `models/`, more files with clips of the same rig, the clip
  each animation plays, the standing height, colour features of its texture; `appearance.model`).
  Each pose is rendered once off screen with cel shading, a dark outline and the held items at its
  hand bones, cached in atlas pages and drawn into the world like a figure frame: walking, idle,
  attacks, hurt, activities and sitting play the model's clips, portraits are close-up renders of
  its head. Exports carry the model files. `status` prints `models=`; `RUSTPG2D_MODEL_DEBUG=1`
  shows the atlas. The editor support, Meshy generation and the cast follow (ROADMAP 0.18.0).
- **3D models in the editor**: *Database › 3D models* imports `.glb` models (clips matched to
  the animations by name, more clip files), with a turning preview, the clip per animation, and
  colour features picked from the texture (reduced to 32 colours when loaded). The character
  editor and the game's character creator offer models. Items get a *3D model* section (the hold
  point and handle direction estimated from the shape, *Flip*, length, *Render icon*): 3D model
  characters hold it on their hand bone. The asset library carries models. Agents get
  `import_model` and `model_info`.
- **Rig templates** for animals and creatures (Meshy rigs only people): *Database › 3D models ›
  Rig template* stretches a rigged model's skeleton over an unrigged model, binds it to the bones
  and plays the template's clips; *Turn* and draggable joints in a side and a front view fix the
  fit. The starter library and the example have five templates with walk, idle, attack and hurt:
  four legs, bird, flyer, blob and floating (made by `scripts/art/rigs/templates.py` in Blender).
  Agents get `fit_rig`; editor script `modelrig`, `modeljoint`. `cargo run -p rustpg2d-engine
  --example model_sheet` renders a model's animations in all facings into a contact sheet.
- **The cast in 3D**: the example's and the starter library's characters are 3D models, their
  heights from the figures' art, colour features matched from the figures' (by colour and by where a
  colour sits on the model, `model_info` shows it), work clips for the smith (hammering) and the
  farmers (picking crops). The editor's map, pickers, character editor, Database forms and the
  library browser draw characters as their models. Model files are made smaller when imported or
  generated (`model::compact`: textures as the game uses them, no tangents, byte weights, clip files
  without the mesh; 237 MB became 32 MB; editor script `modelcompact`). Generate art: 3D characters
  can get extra clips (`extras`: craft, farm, chop, sleep), 3D creatures can be modelled from a
  figure, bows and axes use short library clips (Archery Shot, Heavy Hammer Swing). The sprite
  editor's *Four-facing rows* switch shows the animation panel for any sheet. Characters without a
  model are a warning in Problems (they show as the mannequin).
- **Holding item models, made simple**: an item's 3D model has a **hold style**, *Grip* (in the
  fist: swords, axes, tools, bows), *Upright* (torches: pointing up whatever the arm does), *Hang*
  (lanterns: hanging from the hand) or *Strap* (shields: on the forearm, the face out), and a
  **front** (a blade's edge, an axe's head, a shield's face) that points where the knuckles do, so
  items no longer spin around their handle. The estimate measures along the model's own length
  (models lying diagonally like their icon), takes a thin run at an end as the handle (the shorter
  one when both ends are thin: a sword's grip, not its blade) and sets style and length by the
  item's kind (bows upright at the middle, two-handed weapons 44 px). The item form drops the x/y/z
  boxes for *Held as*, *Length*, a *Hold at* slider, *Estimate*, *Turn handle*, *Turn front*, *Flip
  ends* and a big preview (standing, walking or attacking, playing, held by any model); the numbers
  are folded under *Numbers*, the picture settings under *Picture in the hand* while a model is set.
  Two-handed items are held in the right hand while the fists are apart. A hand's grip axis is never
  the one along the forearm (models whose rest pose reaches forward, like the female elf and the
  troll, held things along their fingers). The bandit chief is remade (Meshy had put his right arm's bones
  backward). Rendered icons show
  blades up-right, shields' and lanterns' fronts. The example's and library's items are set up
  anew. Editor script `itemhold ITEM estimate|turnhandle|turnfront|flip|at F|style S|size PX`,
  `itempreview idle|walk|attack [play] [MODEL]`.
- **Nothing held is cut off**: a pose's frame grows by whatever sticks out of the standard frame
  (a spear, a swung arm); boxes in the UI keep showing the character at its size.
- **Item models from a drawn picture**: *Generate art › Item 3D model* with a description first
  draws a clean picture of the item (its icon as the reference) and models that (33 credits)
  instead of modelling the 32 px icon. The example's and library's 16 held items are remade this
  way, slender instead of bulky, with icons rendered from the new models.
- **3D art with Meshy**: *Generate art* makes a **3D character** (a turnaround picture or a
  figure's standing frames, a model, a skeleton and animations: walk, idle, the chosen attack, hit,
  sitting; about 50 credits), a **3D creature** (a picture and an unrigged model) and an **item's 3D
  model** from its icon. *Add to project* writes the files under `models/` and adds the model with
  its clips and a character, or gives the item its model. Redoing a step makes the steps after it
  again. Agents: `generate_art` kinds `model`, `creature`, `gear` (`female`, `from`); editor script
  `artkind`, `artgen model ID female,from=SHEET ATTACK …`.
- **Carrying props**: the *Carry prop* action and `carry(target, prop)`, `stop_carrying(target)`,
  `player_carrying()`: the player or a character carries a prop in both hands (no attacking
  meanwhile; saved for the player).

### Editor
- **Generate art** (*Assets › Generate art…*) with your own Meshy account (API key, model, a
  credit budget per session and *Ask before spending* in the new *Edit › Settings…*): characters
  in the project's style (a walk grid with your figures as references, then an attack; converted
  into a figure sheet with walk, idle, attack and hurt rows), item icons in the
  style of your icons, props, portraits and painted images. The cost is shown first; results are
  previewed, single pictures can be redrawn, *Add to project* writes the image, its sheet and a
  character / item / prop. Agents get `art_settings`, `generate_art` (the price must be confirmed),
  `art_jobs`, `art_result`, `art_apply`, `art_redo`. The key stays in `meshy.key` next to the
  editor settings, never in projects or agent replies. Editor script `artwindow`, `settingswindow`,
  `artgen`, `artjobs`, `artapply`, `artredo`, `artbalance`; `status` prints `art=`;
  `RUSTPG2D_MESHY_FAKE` replaces Meshy by stored pictures for tests.

### Art
- **Elves, dwarves, orcs and trolls**: ten new characters drawn with Meshy in the 2x style (elf,
  dwarf and orc men and women, a troll, the orc chief, a dwarf trader, an elven herbalist), with
  walk, idle, attack (bow shots, axe and hammer blows, sword slashes, club smashes) and hit frames.
  Elves and dwarves are playable in the example's creator (goblins, orcs and trolls are not). In the example: a dwarf trader in the old
  mine sells ore and tools, an elven herbalist wanders the Wilds by the hour, an orc camp with a
  chief (beating him stops the camp's reinforcements) and a troll guarding a new bridge (a
  mini-boss that rages at half health). The Meshy pipeline that draws them is in
  `scripts/art/meshy/`.
- **26 figures redrawn with empty hands** (hero, heroine, guards, goblins, bandits, outlaw,
  skeletons, fisher, town crier, farmer, blacksmith, wizards, elves, dwarves, orcs, the orc chief and
  the troll), with hand marks; their colour features re-picked (`scripts/art/features.py`). Their
  weapons are now their equipment (bandits and skeletons gain swords, the blacksmith a hammer), the
  starter items have held settings, and a new `held` sheet holds a thin spear and fishing rod.

### Gameplay
- **Factions** (*Database › Project › Factions*): factions with an attitude table (hostile, neutral,
  friendly). Characters belong to their own *Faction* or their race's; characters of hostile
  factions fight each other (chasing, attack slots, alerting their faction, arrows that only hit
  foes). The player has a standing with every faction (-100 to 100, kept in the save), starting
  from their race's faction: at -20 or below a faction attacks them, and *Hostile* characters spare
  friends of their faction (standing 20 or more). New *Change standing* action, *Faction
  standing* condition, `standing()`, `change_standing()`, `player_faction()`; `status` prints
  `factions=`. Projects without factions behave as before. In the example and the starter
  library: humans (the villagers and the human player), elves, dwarves, goblin tribes, orc clans,
  bandits, wild beasts and monsters; town guards defend their post; an elven ranger and an orc
  patrol fight in the Wilds; the elven herbalist's new quest *Friend of the Elves* raises the
  standing with the elves. The example's creator offers humans, elves and dwarves only. The behaviour *Chase player* is now called
  *Chase foes*.
- **Races** (*Database › Races*): humans and goblins in the example and the starter library. A race
  has its bodies per sex, the looks the creator offers, extra max HP, speed and defense and
  starting skills for a player of that race, and a size (bigger or smaller characters with a
  hitbox to match). The character creator starts with a *Race* row for the playable races (in
  the example human: Haggling 1, +2 HP; elf and dwarf see *Art*). Characters name their race; the *Player race*
  condition and `player_race()` tell the player's.

### Editor
- **Update asset library** (*Assets › Update asset library…*, the Asset Library window's *File*
  menu, or the banner a new version shows): brings the starter set of this version into your
  asset library. New assets are added, assets you never changed are replaced with their newer
  version, assets you changed that the starter set changed too are listed for you to tick, and
  assets the starter set dropped are offered for deletion (not those still in use). The library
  folder is backed up first; your own script functions stay. The editor knows every starter asset
  version it ever shipped (`starter_history.ron`), so it tells your edits from older versions.
  Editor script `libupdate`, `libupdatepick`, `libupdateok`, `libupdatecancel`; `status` prints
  `libupdate=`.

## 0.16.0 — 2026-11-11

### Art
- **Wolves and bats in the Wilds**: a new monster, the wolf (drawn in the new style, with walk and
  bite frames), hunts in packs of three: the whole pack comes when one sees you, and a badly hurt
  wolf runs. It drops a *Wolf Pelt* to sell. Six wolf packs and four bat swarms now live in the
  Wilds; both are in the starter library.
- **New characters**: every character of the example and the starter library (46: the villagers,
  guards, bandits, goblins, wizards, nobles, children, animals and monsters) is redrawn as detailed
  2× pixel art (64 × 96 frames for people) with walking, breathing while standing, attack frames for
  the fighters (sword slashes, spear thrusts, axe chops, the slime's pounce …) and a hit reaction.
  They are **complete figures**: one sheet per character with clothes, hair and weapon painted in.
  The character creator offers pre-made heroes (hero, heroine, goblin, goblin scout).
- **Layered sheets at 2×**: the mix-and-match bodies, hair styles, beards, outfits, armor and held
  items are 2× too, in their familiar style with smoother edges; the earlier creature and children
  sheets stay in the library as `<id>_classic`. Existing projects and asset libraries keep their
  sheets.
- **High-resolution sprites**: a sprite sheet's new **Scale** (1×–4×, *Database › Sprite sheets*)
  says how many image pixels make one world pixel, so 2× art (64 × 96 character frames) fills the
  place of 1× art with twice the detail. Sheets of different scales mix (a 2× body with 1× hair and
  outfits lines up); positions, hitboxes and tiles don't change, tilesets stay 1×. The pickers show
  2× frames at the same size, the pixel editor edits the image's own pixels, and the LPC and
  Aseprite imports ask for the scale. Old sheets are 1×.

### Editor
- **Problems** (*Edit › Problems…*, or the error / warning counts in the status bar): one list of
  everything broken in the project: unknown ids in definitions, maps, triggers and scripts,
  missing image and sound files, portals and transitions to missing maps, spawns or zones, script
  errors, maps nothing leads to, characters without a body, untranslated texts, entries a file had
  to leave out. Errors and warnings, filtered by area; each entry goes to its place; checked again
  on every save. Agents get it with the new `problems` tool; editor script `problems`,
  `problempick`, `status` prints `problems=`.

### Engine
- **Character animations**: a character sheet may have rows for idle (2 frames), attack (4) and
  hurt (1) below the walk; the game plays them (standing characters breathe, wind-ups and swings,
  hits). Sheets and layers without them show their standing frame, so older art looks as before.
  The character builder previews *Walk*, *Idle*, *Attack* and *Hurt*; `status` prints `anims=`.
- **Complete figures**: a body sheet can be marked *Complete figure* (*Database › Sprite sheets*):
  nothing is drawn over it and it isn't recoloured; the creator hides skin, hair and beard for it
  and names it after the character that wears it; its painted swing replaces the weapon's swing
  sprite.

## 0.15.0 — 2026-11-10

### Editor
- **Quick search** (Ctrl+P, *Edit › Quick search…*): finds maps, definitions of every kind,
  script functions, named characters and zones on every map, and dialog / choice lines, with
  fuzzy matching; Enter goes there (opens the map and selects the object, opens the definition,
  the script at the function).
- **Find usages**: the *Usages* button above every Database list (or right-click a name) lists
  every place a definition is used: placed copies and spawners, triggers on maps, zones, objects
  and definitions, other definitions, script lines, project settings; each entry goes there.
  Agents get the same list with the new `find_usages` tool. Editor script `search`, `searchpick`,
  `usages`, `usagepick`.

### Gameplay
- **Combat feel**: when the player's blow, arrow or spell lands, the world pauses for a moment
  (40 ms, 70 ms for a critical hit or a kill), the character hit flashes white (instead of red) and a
  damage number rises from it: white, big and yellow for critical hits, red when the player or a
  companion is hurt. **Critical hits** of the player's do double damage and shake the view a
  little; each weapon has its chance (*Critical hits* on the item form, 5 % by default; the
  example's weapons range from 3 % to 12 %). Health bars show for three seconds after a hit and
  then fade, the lost part draining in white. Knockback starts harder and stops sooner (about
  the same distance). New option *Damage numbers* (on); *Shake & flash* also switches the pause
  off. Autoplay `crit always|never|chance`; `status` prints `hitstop=` and `numbers=`.
- **Smarter enemies**: groups take turns: at most two melee enemies attack the player (or one
  companion) at a time while the others circle around at a distance and step in when a place frees
  up; they spread out instead of stacking. An enemy that first sees the player alerts others of its
  kind within 6 tiles. Archers without a clear shot step sideways until they have one and aim a
  little ahead of a walking player. Badly hurt enemies run to an ally, bring it along and come
  back after catching their breath. New *Group* and *Alert* settings on the character form (on /
  6 tiles by default, so existing projects get it too). `status ai=` shows `attack`, `circle` and
  `regroup`.
- **Emotions over heads**: characters and the player show a small animated icon over their head
  (surprise, joy, anger, love, thinking, sleepy and more: 14 in the starter library) with the new
  *Show emotion* / *Clear emotion* actions, `emote(target, emotion[, #{ seconds, wait }])`,
  `clear_emote(target)` and `say(…, #{ emote: "joy" })`. Emotions are the animations of sprite
  sheets of the new kind *Emotions*, so creators add their own by drawing frames and naming an
  animation. With *Automatic emotions* (Database › Project, on by default) enemies are surprised
  when they notice the player, confused when they lose them, afraid when they flee; sleepers snore;
  companions are happy to learn a spell. In the example the guard, Tilda, Elder Rowan and Pip show
  emotions. `status` prints `emotes=`.
- **Block and dodge**: hold F (gamepad RB) with a shield to block: walking at half speed, blows,
  arrows and lunges from the front do no damage; raising the shield right before a blow lands
  parries it and stuns the attacker for a second. Space (gamepad B) rolls about three tiles,
  untouchable while it lasts, then a second's cooldown (a blue pip after the hearts). Both are
  rebindable. **Changed defaults**: Space no longer confirms (E and Enter do), and Tab / RB no
  longer open the closed character window while playing (C, I and Y do). Autoplay `keydown` /
  `keyup`; `status` prints `block=` and `dodge=`.
- **Enemy attacks you can see coming**: armed enemies (a melee weapon in their equipment) stop at
  their weapon's reach, wind up (the weapon raised, a red zone on the ground where the swing will
  land), swing in the direction they locked for the weapon's damage, reach, arc and knockback, and
  recover; stepping out of the zone dodges the blow. Unarmed chasers (slimes) crouch and lunge,
  hurting only during the hop. Armed enemies and chasers no longer hurt by touch; they attack
  companions too, and companions' swings are drawn. *Attack wind-up* on the character form
  (`windup`) changes the timing. In the example the outlaws' swords and the bandit chief's axe
  now count (the chief hits harder and slower). `status` prints `attacks=`.

## 0.14.0 — 2026-11-10

### Gameplay
- **Gamepads in the web game**: browser versions read controllers through the browser's Gamepad
  API (R(ust)PG2D's web plugin, now version 2): moving, buttons, rebinding and the button pictures
  work as on the desktop, with the style detected from the pad's name. A browser shows a pad to the
  page after its first button press there. The character window's tabs show the action's button
  too (*Character (△)*).
- **Gamepad glyphs and rebinding**: the help lines of windows and menus show the controller's
  buttons as soon as a pad is used (and the keys again after a key press or a click), drawn in the
  pad's style: Xbox (also the Steam Deck), PlayStation or Nintendo, detected from the pad or chosen
  in *Options › Button style*. *Options › Controls* shows each action's button and rebinds it (A,
  then the new button; X clears it), saved in `settings.ron` (`pad`, `pad_style`). Texts can name an
  action's key or button: `{key:interact}` in dialogs, choices, quest texts, scripts' `say` and item
  descriptions says "E" or "A". The example's tool descriptions use it. `status` prints `device=`
  and `pad_style=`.
- **Woodcutting** (starter library and example): a *Woodcutter's Axe* fells the Big Oak and Big
  Pine and the new *Young Oak* and *Young Pine* props for *Logs*; stumps grow back after a few days;
  a *Woodcutting* skill takes fewer strokes; at the new *Sawhorse* station logs become *Planks*, and
  planks a wooden shield, a fishing rod and (at the anvil) a woodcutter's axe. In the example the axe
  lies in the mill, the blacksmith sells it, and young trees grow by the mill and the forest path.
- **Cooking on a wood fire** (starter library and example): the campfire, kitchen hearth, bread
  oven and fireplace are lit with a *Log* instead of coal (none is used on a fire that burns); a
  campfire burns for four in-game hours and, cold, tells the player to use a log on it instead of
  opening an empty cooking window. The forge and the smelter keep coal. The example has a cold
  campfire with logs by the forest path.
- **Low obstacles**: solid things are *high* or *low*. Low tiles and props (fences, rocks,
  mushrooms, water, tables, barrels, chairs) stop walking, but arrows, bolts and the sight of
  enemies pass over them; high ones (walls, tree trunks, statues, stalls) stop both. Tilesets mark
  their low tiles (*Database › Tilesets › Pick low tiles in the grid*), props have a *Low*
  checkbox; the collision overlay shows low tiles in yellow. The example's and the starter
  library's tilesets and props are marked, and existing asset libraries take the marks for
  tilesets with the same image and props they haven't changed.
- **Changed behaviour**: solid props now stop shots unless they are marked *Low* (before, arrows
  flew through every prop, trees and statues included). Projects with their own solid props
  should mark the low ones (barrels, crates, furniture); until then archers can't shoot over them.

### Fixes
- Merchants whose daily schedule takes them to another map didn't open their shop there (Brom the
  blacksmith, who works and sleeps in the smithy, never sold anything): a visitor's shop and stock
  now come from where it is placed, the same wherever it stands; `stock_of` / `add_stock` reach it
  too.
- Arrows, bolts and flying spell sprites (`fly()`, the fireball) were drawn on top of tree crowns,
  tall props and characters they flew behind; they are now drawn in depth order with characters
  and props (overhead tile layers still cover them).

### Editor
- **Multi-select on maps**: with the Select tool, Ctrl+click adds or removes an entity or zone,
  Ctrl+drag on empty space selects the entities and zones in a box; dragging one moves them all,
  Del / Ctrl+D / Ctrl+C / Ctrl+X act on all of them (one undo step each), and the inspector lists
  them with a shared *Active* switch. Editor script `selectadd`, `boxselect`, `movesel`, `delete`,
  `duplicate`; `status` prints `multi=N`.
- **Undo in the Database**: Ctrl+Z / Ctrl+Y, the toolbar's Undo / Redo and *Edit › Undo
  (definitions)* undo changes to definitions and project settings: form edits, new / duplicated /
  deleted definitions, the character builder, an AI agent's writes. Typing into one field is one
  step; undoing a rename renames back, maps and scripts included. 100 steps, kept until another
  project is opened or the definitions change on disk. Editor script `dbundo` / `dbredo`, `status`
  prints `dbundo=undo/redo`.
- The editor no longer reloads its own definitions a second after saving them (the file watcher
  took the editor's save for an outside change).
- Agent server: `tileset_legend` lists low tiles; `upsert_def` describes the `low` fields of
  tilesets and props.

### Maintenance
- `status` prints `foes=` (hostile characters with HP and tile) for scripted combat checks; the
  editor script command `tilepick low|ladder|light|off` switches the Tilesets tab's grid mode.

## 0.13.0 — 2026-11-10

### Gameplay
- **Companions learn spells**: a character with mana (*Database › Characters › Magic*:
  `max_mana`, `mana_regen`) learns the *Heal* or *Bolt* spell of a scroll or spell book handed to
  it as a companion (a scroll that is used up when read is used up), or from the *Teach spell*
  action / `teach_spell(target, spell)`; `npc_knows_spell` tells. It casts *Heal* on the most hurt
  of the player, the companions and itself (a knocked-down one first) and *Bolt* at the enemy it
  fights, from its own mana. The HUD row shows its mana, the companion window its spells; spells
  and mana are kept in save games (spells also when it is dismissed). `status` prints
  `:mana=a/b:spells=…` for companions. In the example the town guard has mana.
- **Villagers who produce**: the *Shop stock* action and `add_stock` / `set_stock` / `stock_of`
  change a merchant's stock; `day()` counts in-game days. In the example, Finn's catch is for
  sale at his fish stall the next morning and Bram's apple pies at his bread stall (a restock
  script on the fisher's and the baker's definitions, in the asset library too); Finn tells you so
  while he fishes.
- **Pictures over the game** (*Show image* / *Hide image* actions, `show_image(sheet[, options])` /
  `hide_image()`): a sprite sheet drawn whole, at its own size or scaled down to fit the window
  (aspect ratio kept, drawn smoothly when shrunk). *Scroll* pans a picture taller than the window
  down and back up, and the player can scroll it by hand. *Wait until closed* lets the event go on
  once the player closes it; without it the picture stays behind the following dialogs until the
  event ends. `status` prints `image=`. In the example, Tilda shows a full-body painting and her
  portrait the first time the player enters her shop.

### Fixes
- **Hidden characters stayed hidden only until their schedule moved them.** A character placed
  hidden (or switched off with *Set active*) that has a daily routine was shown again at its next
  stop, and visited other maps all the same. Now schedules only move hidden characters out of sight
  and back; *Set active* shows them at the stop the hour wants. In the example, Pip was in the game
  twice: sick in bed and running around the village before he was cured, and in his bed twice at
  night. He is now only sick in bed until cured, and only up and about afterwards.
- Curing Pip also played his "I feel so hot" line right after the cure (both of his triggers ran);
  his lines are one trigger now.

### Documentation
- **The Creator's Manual** (`Documentation/manual/`): seventeen chapters on making games with
  R(ust)PG2D, from getting started and the editor through maps, objects and zones, the Database,
  characters, events, scripting, the gameplay systems, art and sound, the asset library,
  languages, AI agents and publishing to a player's guide, troubleshooting and testing, with
  screenshots.
- **One place for everything**: the separate scripting, events, AI agent server and autoplay
  references are merged into the manual (chapter 8 holds every script function, chapter 13 every
  agent tool, the new chapter 17 *Testing your game* the autoplay commands; agents get the
  trigger JSON from `events_reference`). The editor's agent server serves the chapters as its
  `rustpg2d://docs/…` resources. Only `Documentation/architecture.md`, for developers of the
  engine, stays outside the manual.
- **README** rewritten as the project's landing page: what R(ust)PG2D is, screenshots of the game
  and the editor, highlights, downloads, a first game in five minutes and building from source.
  Its former detailed sections live on in the manual.
- The events reference said only the first matching *Interact* trigger runs; every trigger whose
  conditions hold runs (all conditions are checked before any action), as the manual explains.

### Maintenance
- **Faster releases.** The release builds run at the same time (macOS per architecture, Linux,
  web, Windows) instead of one after the other, and the *Packages* check only assembles them: a
  pull request into master takes about 15 minutes instead of 27. Merging it no longer builds
  everything again: the Release workflow publishes the packages that pull request's CI run built
  (the same tree), so the release and the back-merge pull request follow in about a minute
  instead of 30. Pushes to master and the back-merge only report the checks their trees already
  passed.

## 0.12.0 — 2026-11-09

A quality and reliability release: characters no longer search for paths every frame, files are
written whole or not at all, one bad entry no longer stops a project or map from loading, the
Windows game explains why it can't start, and CI now runs the game and the editor. Much shared
code was merged into one place each (`Documentation/architecture.md` describes the result).
Projects, maps and save games of earlier versions load unchanged.

### Fixes
- **Web exports with an outdated web runner.** The editor packed whatever `rustpg2d-game.wasm` it
  found, also one built from an older engine; the exported game then stopped at "The game could
  not start: loading map …". Every game runner now carries its engine build, and *Export game*
  refuses a runner (web, Linux, Windows, macOS) built from another engine, naming the command that
  rebuilds it. The web game's start-up error shows its whole cause on the page and in the browser
  console (it printed a literal `{e:#}` there).
- **Characters stop searching every frame.** A character blocked on its way planned a new path
  every frame from the first second until it gave up; a companion who found no way to the player
  (up a watchtower ladder, behind a shut door) searched again every frame too. Now one new plan
  per blockage, and companions wait a second between searches. "Can't reach patrol point" is
  logged once per waypoint, not every round.
- **Characters are placed by their own rules.** Companions catching up and characters getting up
  from furniture were put on free spots with the player's hitbox and rules, which could park them
  on a ladder tile where they could never move again.
- The log lines of the *Patrol*, *Companion*, *Schedule* and *Open shop* actions and the game's
  start-up error carry the usual `[events]` / `[game]` prefix.
- **Loading a game always lands in the save.** Quick-loading while a map change was fading out
  (or while the game asked about knocked-down companions) carried the loaded world into the old
  destination and dropped its *Map enter* triggers. The save's map is read first (a missing or
  broken map leaves the running game alone), and the load replaces the fade.
- A map that fails to load no longer leaves the game "resuming", which made the next map change
  skip its *Map enter* triggers and its autosave.
- Once-only triggers of companions, visitors and spawned characters are remembered by what lasts
  (the placed entity, or the spawner and the definition) instead of a runtime uid that differed
  every time: companions' once-triggers don't repeat, and saves stop collecting dead keys.
- Animations seeded by an entity's uid (working villagers, bobbing dropped items) no longer freeze
  for visitors and dropped items; walk and combat timers stop growing without bound.
- **Files are written whole or not at all.** Save games, settings, definitions, `project.ron`
  and the asset library are written to a temporary file next to the target and renamed over it
  (maps already were), so a crash or a full disk never leaves a truncated file behind.
- **Corrupt map files are refused instead of crashing the game**: the tile layers' chunk grids,
  the map size and the compressed size prefix are checked when a map is read.
- **One unreadable entry no longer blocks a whole project.** A definition entry or a map object
  that can't be read (a hand-edit typo, a newer version's variant) is left out with a log line
  (`[defs]`, `[map]`) and everything else loads; before, the game refused the project or the
  map. The editor shows what was left out in a banner and backs the file up (`items.ron.bak`,
  `village.map.bak`) before it could save without those entries.
- The editor logs when it cannot save its settings, the recent-projects list or a new script
  (these failures were silent), and the game logs why a save game is listed as unreadable.
- **Enemies walk home the way everyone walks**: a chaser returning to its post plans round
  solid props and waiting people like patrols do (it used to walk into them and give up after
  four seconds, making that spot its new home). A character's home moves when it arrives
  somewhere, not with every step.
- The companion window's item details show the stack count and the item's numbers (damage,
  defense, tool) like the inventory's do.
- **Lock texts can be translated**: the texts of locks and containers ("It's the elder's
  chest…") are collected into translation templates and shown in the chosen language; the
  example's German file has them.
- The mouse walk's "stuck" check is a tenth of a step at any frame rate (it was 0.2 px per frame,
  which stopped slow or climbing walks on fast displays). Nothing is persisted while no map is
  loaded (the fade after loading a game).

### Editor
- **AI agent server**: a tool that panics answers with an error and the editor keeps running
  (before, it took the editor down); a call the editor doesn't answer within 120 s
  (`RUSTPG2D_MCP_TIMEOUT` seconds) returns an error instead of hanging the agent; `play_test`
  removes its scratch folder however the run ends; files changed on disk are reloaded once each.
  The dropdown suggestions (`refresh_refs`) re-read only the map files that changed.
- The library report names the assets it added (up to eight): *2 added (smoke, smoke_square)*.
- **AI agent server**: `place_entity` puts a prop an even number of tiles wide on a tile edge like
  the editor does (it covered half a tile on each side before); the reply says which tiles it
  stands on.
- The editor script's `rename` knows every kind (`structure`, `skill`, `spell`, `recipe`, `quest`,
  `achievement` too; an unknown word is an error instead of renaming a map), and the agent
  server's kind words accept `npc` and `sprite_sheet` everywhere.

### Maintenance
- One walk over a project's triggers (`Project::for_each_trigger`, `TriggerSite`): the project
  check, the translation template and the editor's flag / variable / speaker collectors use it
  instead of six hand-written loops over definitions, maps, zones and entities.
- One Rhai lexer (`script_refs::lex`, every byte covered) serves the editor's highlighter, the
  reference finder, the function lists and completion; the four function finders are one. An
  unterminated string now ends with its line everywhere (the reference finder used to read on to
  the end of the file).
- The agent server's 54 tools are declared once (`mcp_tools!` in `tools.rs`: description,
  annotations, name, parameters, what the editor runs); the `Call` enum, its names and the
  dispatch are generated from it instead of kept in step by hand in four places.
- The inventory and companion windows share their slot grid, drag state (press, drag, drop,
  double click) and layout constants.
- The trade window's two lists, the crafting window and the menus share one `ScrollList`
  (selection, scrolling, double clicks) instead of three copies of the same arithmetic.
- The map file's object record (`map::MapObjects`) is also the editor's undo snapshot (one
  field list instead of three), and the inventory and companion windows share one item details
  footer.
- One implementation each of base64 (`hash.rs`; the fog of war, the web storage and the Tiled
  import had their own), the clock text (`entity::hour_text`; the game's clock and the editor
  rounded differently), the project-relative path check (`library::safe_rel`; the export now also
  refuses backslashes), the RON writer (`project::ron_text`; exported web projects were written
  with the platform's line endings), the `scripts/*.rhai` listing (`Project::script_files`, eight
  copies) and the `name_2`, `name_3` id generator (`refactor::unique_id`).
- The script API table (`engine/src/script_api.rs`: every function, its parameters' kinds and
  descriptions) is the one source for the editor's completion, the agent server's API resource,
  renames and the script check (id arguments are derived from it; the separate list is gone),
  translation templates (`Line` arguments: dialogs, questions, titles) and the editor's flag /
  variable collectors (which now also see `lockpick`'s variable).
- `Action::walk` / `walk_mut` visit nested `If` actions for the nine places that spelt the
  recursion out (translations, renames, the library's script roots, healing, NPC item use,
  the editor's flag / variable / speaker collectors, prop state renames).
- **Release builds** use thin LTO, one codegen unit and stripped symbols (smaller, faster
  binaries for the downloads and exported games). The Rust version is pinned
  (`rust-toolchain.toml`, `rust-version`, the CI workflows) and bumped on purpose.
- The game shows a start-up error (a project that doesn't load) in a message box on Windows
  instead of exiting silently, and reads the project once instead of twice; the engine
  fingerprint the editor compares with the game runner also covers the versions of the crates
  that define the file formats; the WAV reader can't overflow on 32-bit targets.
- Drawing and the frame: entities off screen aren't drawn, an entity's index is passed along
  instead of searched for twice per character, a character's activity is looked up once, the
  script host's view of the player is refreshed only before a script runs, key bindings are read
  without copying, translations are borrowed when there is none, NPCs look at their items every
  quarter second instead of every frame, projectiles collect their companion targets once per
  update, and companions' home maps are read from disk once per game.
- Path searches hash tile coordinates with one multiply instead of SipHash, pre-size their
  tables, tell "no route" from "out of budget" (a second search with fewer obstacles only runs
  when the first really tried everything), and line-of-sight checks walk the tiles a line crosses
  instead of stepping pixel by pixel.
- An occupancy grid (which tiles solid props and characters stand on), rebuilt once per frame,
  serves path planning and the broad phase of collision; before, every path search built a set
  of all entities' tiles and every movement step compared against every entity.
- The definitions the game looks up per entity per frame (items, props, characters, sheets,
  tilesets) are found through an id index instead of a scan of the list; a stale index falls
  back to the scan, so an edit in place can never return the wrong definition.
- `grid.rs`: one place for pixel ↔ tile conversions (`feet_tile`, `feet_spot`, `snap_feet`,
  `tiles_of_rect`); the game and the editor used five different offsets. Characters' rest spots
  moved one pixel (the editor's convention wins).
- One kind enum (`RefKind`, now with quests and achievements) with `name` / `file` / `label` /
  `parse`, a `Def` trait for the twelve definition lists and `with_def_kind!`: the library, the
  agent server, the editor's rename and the library window share one `Database` API (`has`,
  `ids_of`, `rename`, `copy_from`, …) instead of fifteen hand-written per-kind matches.
- The definition types implement `Default` (the file format's defaults, pinned by a test) and
  `fresh(id)` (the editor's new entry): a new field is added in one place instead of in every
  struct literal (26 of them, which had already drifted apart: the agent server's `def_template`
  gave other defaults than the editor's *+ New*).
- **Runtime smoke test** (`scripts/ci/smoke.sh`, CI job *Runtime smoke* on every pull request):
  the game and the editor run on a copy of the example project under Xvfb; checks the title
  screen, a map with the player, the clock, loading an old save, quick-saving, a map change with
  its autosave, the editor opening a map and the agent server's smoke client (`mcp_smoke`).
- **Compatibility fixtures**: `crates/engine/tests/fixtures/` holds the 0.9.0 example's
  definitions, maps of 0.9.0 and 0.10.0, a frozen format-version-1 map and save games;
  `tests/compat.rs` loads them, so a change that breaks old files fails the tests. Save games
  carry a `version` from now on (older saves have none; nothing changes for them).
- **Frame timing in `status`**: `fps=`, `frame_ms=avg/worst`, `update_ms=`, `draw_ms=` and
  `astar=searches/nodes` since the previous `status`; `RUSTPG2D_PERF=1` logs a `[perf]` line every
  second. For performance checks in scripted runs.
- `Documentation/architecture.md`: how the engine, the game runner and the editor fit together
  (technology, data model, the runtime's frame, the editor and its agent server, file formats and
  their compatibility rules, verification tooling, caveats). Linked from README and CLAUDE.md.

## 0.11.0 — 2026-11-09

A living village: every terrain a 47-tile set, many more assets, the village rebuilt as
Emberbrook with interiors and a daily life, four more quests, ladders and climbable
watchtowers. The example project and the editor's starter library are now plain files, edited
with the editor and its AI agent server (three new tools).

### Gameplay
- **Ladders**: tiles marked as ladders in *Database → Tilesets* (*Pick ladder tiles in the
  grid*) are climbed by the player — only up and down, slower, seen from behind, no attacks
  (`status` prints `climbing=`). Characters keep off them. Old tilesets load unchanged.
- **Time reached** (`TriggerOn::Hour`): a map trigger that runs when the in-game clock reaches a
  time of day while the player is on the map — every day, also when time jumps past it by
  sleeping or *Set time* (not when it is set back). The editor's trigger form takes the time as
  hh:mm. The village uses it for the dawn fog, the morning cluck and the noon bell.

### Editor
- **AI agent server: three new tools.** `write_asset` writes an image (PNG) or sound (WAV, Ogg
  Vorbis) into the project's `sprites/`, `tilesets/` or `sounds/` — from Base64 or by copying a
  file — after checking that it decodes, and reloads the art. `capture_structure` makes a new
  structure from a map region (tiles, collision, entities). `library_send` sends project assets
  with everything they need to the asset library; with `replace` it updates the library's
  versions of the same ids (definitions, files, script functions) instead of adding copies, and
  `drop_script_triggers` leaves triggers that run the game's own scripts behind.

### Fixes
- **Characters can't shut the player in any more.** Walking into a friendly character for a
  moment makes it step aside — to a free tile beside it, or ahead out of a narrow passage. In the
  example, the guard dismissed in the graveyard's gate and then told the shrine was lit froze
  there for good (`stop_patrol` on the spot), boxing the player in; loading such a save, walk
  into him and he makes way.
- A merchant behind a counter **prop** (a market stall) can be talked to across it, like across
  a solid counter tile, from in front of any part of the counter (not only straight across from
  the merchant); a prop in front that does nothing on E gives way to them. Right-clicking such a
  counter talks to the merchant too, and right-clicking the merchant walks to the counter in
  front instead of round the back of the stall.
- Characters that start on the same spot (several villagers leaving one door at the same time)
  could block each other for good: a character may now always move away from characters it
  already overlaps, and a character blocked on its way plans around the people in it.

### Maintenance
- Starter library updates: an image of the same size that only adds art in empty cells counts
  as an upgrade too (before, only larger images did), and an upgraded tileset's new tiles bring
  their solid / ladder / light / animation flags; existing libraries get the tower tiles the next
  time the editor opens them (`STARTER_RULES` 7).
- Autoplay `talkto NAME`: right-clicks a named character wherever it stands (characters that
  wander).
- `status()` prints `sounds=`: the last six sound effects started (also while muted), for
  automated play-tests.
- **The example project and the starter library are plain files.** The generator that wrote
  them from code (`crates/engine/examples/gen_example/`) is gone: `example_project/` is edited
  like any project (with the editor and its AI agent server), and the editor's starter asset
  library is the library folder `crates/editor/assets/starter_library/`, embedded by the
  editor's `build.rs` instead of a generated `starter.r2dpack`. Its content is unchanged. The
  library stamp is now a hash of those files, so existing libraries check the starter set once
  more after updating (nothing is added). Tests take over the generator's checks: the German
  translation has no leftovers, the starter library is complete and consistent, and it holds
  every asset of the example project. The `vorbis_rs` dev-dependency went with the generator.

### Example project
- **Climbable watchtowers**: the two towers at the east gate are built from tiles now (new tiles
  in `terrain.png`'s fifth row) with a ladder up to a lookout deck under the roof; the
  barracks has its east wall back (the old tower prop stood over it). The starter library
  gains the structure *Lookout Tower*.
- The guard sent back to his post (*Go back to your post*) walks his road again instead of
  staying where he was dismissed, and once the shrine is lit he goes off duty and stands
  by the barracks door (`guard_rest()`) instead of stopping wherever he stands.
- **Furniture**: the beds are drawn in the same three-quarter view as the rest of the art (an
  upright headboard with posts, a quilted blanket, a footboard with legs and a shadow; the
  sideways bed too), the tavern's tables have chairs whose backrests show over guests sitting
  with their back to you, and Brother Ansel sleeps in his own chamber beside the chapel's nave
  instead of a bed by the pews. The starter library has the new beds.
- **Four village quests**: *The Lost Cat* (Mira; clues from Bram, Old Finn and the miller lead
  to Biscuit in the mill), *Bread for the Festival* (Bram; flour from the raided cart on the
  forest road and its two outlaws, the Festival Loaf baked at his oven), *The Herbalist's
  Remedy* (Ida; feverleaf by the forest path, bitterroot on the pond bank and a moonpetal at
  night, brewed at Wren's table, cures Pip) and *Rumours at the Tavern* (Greta's rumour for a
  round; Brom's old friend Halvar; his locket by the bones in the old mine). Each has its
  achievement (Cat Person, Festival Baker, Village Healer, Old Debts); rewards in coins, items
  and skill points. Script function `cat_clue()`. German for every text.
- **Emberbrook**, the village, rebuilt (80 × 60): a river with two bridges, a cobbled market square
  (well, statue, notice board, produce / fish / bread stalls), the Copper Kettle tavern, bakery,
  smithy, apothecary with herb beds, chapel with bell tower and graveyard, the elder's house,
  Tilda's shop, Mira's home, the crier's home, the barracks, the fisher's hut with dock, boat and
  pond, an orchard, and west of the river the windmill and mill, fields, farmhouse, chicken coop
  and animal pen; a town wall with watchtowers and braziers at the east gate. **Seven interiors**
  (`tavern`, `bakery`, `smithy`, `apothecary`, `chapel`, `home_mira`, `mill`) with their stations
  (kitchen hearth, bread oven, forge, anvil, alchemy table, millstone), beds and furniture; the
  tavern has its own music and inn beds for paying guests (5 coins at the bar; one night).
  About twenty villagers with **daily routines** across the village and the interiors (stalls,
  work with tools in hand, an evening at the tavern, their own beds at night), children, a dog,
  chickens, sheep and a cow; dialog lines by time of day and pose. Dawn mist, the hens at six and
  the noon bell come from *Time reached* triggers. The forest gained feverleaf by the path.
- **The Workshop map is gone**: its stations and supplies moved into the village (smithy and
  apothecary chests, the herb beds, the fields and the seed barrel, the tavern's pantry, beds in
  every house). The village's north edge went with it; the east edge to the forest moved with the
  street (y 29-31).
- Save games made in the village before 0.11.0 don't fit the new village (its entities are new);
  saves made on other maps load as before.
- **Every terrain is a 47-tile set**: the terrain tileset's sheet is 16 tiles wide (512 × 1760 px)
  with one 7×7 blob block per terrain, so all fourteen terrains (Dirt path, Pond, Sand, Shore,
  Forest floor, Snowfield, Forest path, Stream, Flagstones, Rug and the new **Cobblestone,
  Farmland, Meadow and Carpet**) get inner corners; the 16-tile blocks are gone (the 16 slots are
  filled from the blob set as the fallback for *Corners* off). The library's desert, mountains,
  city and dungeon tilesets got the same treatment (Oasis, Hardpan, Snowfield, Mountain path,
  Frozen lake, Canal, Plaza, Earth, Chasm, Abyss). New single tiles for the village: cobbles,
  tilled soil, flower bed, carpet, light stone floor, north–south fence and fence post, gate
  pillar, hedge, dock planks and dock end, bridge railings, slate and thatched roofs with eaves,
  chimneys on red and slate roofs, stone house walls with a lit window, a door and a stained-glass
  chapel window, a counter, a grave mound, a cross-beamed timber wall, a dark window, straw.
  The unused `tilesets/desert.png` was removed from the example project.
- **Village assets** (in the example project's definitions and the starter library): about 60
  new props on `sprites/village.png` — market stalls (produce, fish, bread; the seller stands
  behind the counter), windmill, watchtower, bell tower, apple trees and beehives (picked by
  hand, back a day later), a bread oven, kitchen hearth, fireplace, forge and brazier (lit, with
  light; coal relights them), a millstone (grinds wheat into flour), shelves, racks, kegs, tavern
  tables, stools (one picture, four facings) and pews to sit on, altar, candle stands, a bell rope
  and the bell tower ring the new bell, farm and yard things, hanging shop signs (the tavern's
  glows), feverleaf, bitterroot and the moonpetal that can only be picked at night. The props of
  the old library sheet `props2.png` (street lamp, crate, pot, signpost, tombstone, lever,
  haystack, bones, treasure, wall torch, crystals, sack, cactus, palm, market stall, fountain,
  tent, cart) moved into the example. Villagers with outfits and drawn portraits: baker,
  innkeeper, herbalist, priest, miller, fisher, town crier, blacksmith, farmer (male and female;
  the merchants among them sell their goods), villager and town guard (female); children
  (`child_boy`, `child_girl`) and animals (`chicken`, `dog`, `cat`, `cat_ginger`, `sheep`, `cow`)
  as their own body sheets, with a sound and a line when talked to. Goods on `items2.png`:
  flour, egg, cheese, milk, honey, moonpetal, feverleaf, bitterroot, herbal remedy, silver locket,
  festival loaf, ale, broom and hoe (held in the hand like the smith's hammer and the pickaxe now
  are). Recipes `grind_flour`, `bake_festival_bread`, `brew_remedy`. Sounds `bell`, `cluck`,
  `bark`, `meow`, `baa`, `moo`; a third music track, *The Copper Kettle* (`music_tavern`).
  16 structures: tavern, bakery, stone smithy, chapel, thatched farmhouse, windmill and mill
  house, market row, animal pen, graveyard, orchard, fishing dock, town gate, and furnished
  tavern, smithy, bakery and chapel rooms. Eight more portraits. German for all new texts.
- **Asset library**: the starter rules are at version 6, so existing libraries are checked again
  for new assets; the reorganized terrain sheet is not an extension of the old one, so a library
  created before 0.11.0 keeps its old terrain art and 16-tile terrains until it is rebuilt from
  the starter set (back it up, delete `~/.local/share/rustpg2d/library`, open the editor).
  The library's male merchant, wizard, nomad and bandit outfits use the sheets
  `outfit_<id>_m` / `outfit_<id>_m_f`: their female cut had the same id as the female version's
  outfit. The farmer, blacksmith and the female villager and town guard come from the example
  project now (with their own outfits).

## 0.10.0 — 2026-11-08

Agents: AI agents build content and adventures from inside the editor.

### Editor
- **AI agent server (MCP)**: *Assets › AI agent server…* serves the Model Context Protocol from
  the running editor (Streamable HTTP on 127.0.0.1:7743, loopback only; *Start with the editor*
  remembered in `editor.ron`). Agents (Claude Code, Cursor, Claude Desktop via `mcp-remote`) get
  51 tools: project info and settings; maps as text grids with legends, screenshots, tiles,
  terrain, collision, entities, zones, triggers, map settings, structures, map links, rename;
  definitions (list, get, template, upsert, delete, the events reference) with validation of ids,
  files and trigger events; scripts (read, write, check, API); translations; `play_test` (the game
  with an autoplay script, status lines and screenshots back); the asset library. Edits show in the
  editor at once, each write is one undo step and saves. Resources `rustpg2d://docs/*`, prompts
  `design_quest` / `build_map`, a call log in the window, a status-bar indicator. Editor script:
  `mcp on|off [PORT]`, `mcpwindow`; `status` prints `mcp=`.
- **Project files are watched**: changes on disk to `project.ron`, `defs/`, `maps/`, `scripts/`
  and `lang/` (by an agent or another program) reload what has no unsaved edits; otherwise a banner
  asks *Reload* / *Keep mine* (`watchanswer reload|keep`; `status` prints `watch=`).

### Maintenance
- New editor dependencies: `rmcp` 3 (the MCP SDK), `tokio`, `axum`, `serde_json`, `schemars`.
  `Project::reload`, `refactor::refs_of_triggers`. Documentation: `Documentation/mcp.md`,
  `events.md`, `autoplay.md` (also served to agents); tests keep them complete.

## 0.9.0 — 2026-11-08

Reach: the web, other languages, Windows and macOS — games export for browsers, Windows and
macOS, can be translated, and the editor runs on Windows and macOS too.

### Gameplay
- **Languages**: games can offer translations (`lang/<code>.ron`, keyed by the original text);
  players pick one in *Options › Language*, the default is the system's (or browser's) language.
  R(ust)PG2D's own texts come translated for German. The example project is fully translated
  into German (and its script texts use placeholders instead of glued strings).

### Editor
- **Web export**: *File › Export game* has *Platforms* Linux / Web. The web version
  (`<game>-web/`: `index.html`, the game compiled to WebAssembly, macroquad's loader,
  `data.pack` with the game's files; `<game>-web.zip` for itch.io) runs in current browsers;
  saves, settings and achievements are kept in the browser's local storage; right-click works as
  in the game (no browser context menu). Tiles and sprites are drawn from a source rectangle
  inset by 1/64 texel, so fractional scales (browser zoom, high-DPI screens, zoom levels) no
  longer show thin lines of neighbouring tiles along edges. The packages ship
  `rustpg2d-game.wasm`, so the packaged editor exports web games. Editor script: `exportweb`.
- **Windows export**: *Platforms › Windows*; a Windows export is `<game>-windows/<game>.exe`
  with its data (and `<game>-windows.zip`), saves in `%APPDATA%\<game>\saves`. The game runs as
  a window program (no console window); when it can't start (e.g. no OpenGL driver in a virtual
  machine) a message box says why. The R(ust)PG2D packages ship the Windows game runner
  (`rustpg2d-game.exe`, cross-compiled with MinGW-w64), so the Linux editor exports Windows
  games. Editor script: `exportwin`.
- **macOS export**: *Platforms › macOS*; a macOS export is the application `<Game Name>.app`
  (data in `Contents/Resources`, Info.plist, the icon chosen under *Icon* or the player
  character) in `<game>-macos/` (and `<game>-macos.zip`), for macOS 11 or newer on Apple Silicon
  and Intel; saves in `~/Library/Application Support/<game>/saves`. The export signs the app ad
  hoc on Linux (sealed like `codesign --sign -`, passes `codesign --verify`); it isn't notarized,
  so players allow it once (*Privacy & Security › Open Anyway*; the bundle's README explains it).
  The R(ust)PG2D packages ship the universal game runner (`rustpg2d-game-macos`, built by CI on
  a Mac). Editor script: `exportmac`; `exportall` exports all four platforms.
- Exported zips date their files with the export time (they were dated 1980).
- **The editor on Windows and macOS**: R(ust)PG2D now also runs on Windows 10 / 11 (a zip:
  `rustpg2d-editor.exe`, the game runners, the example) and macOS 11+ on Apple Silicon and Intel
  (`R(ust)PG2D.app`, signed ad hoc, not notarized). Every editor exports games for Linux,
  Windows, macOS and the web (the other platforms' game runners ship next to it). Per-user
  folders follow each system (`%APPDATA%` / `%LOCALAPPDATA%`, `~/Library/Application Support`);
  shortcuts use Cmd on macOS (and the editor writes them so); mouse wheels and trackpads zoom
  the map and the pixel editor in steps per notch; file dialogs on macOS are modal; window icons
  (the emblem; games: the player character). Windows programs have no console window and show a
  message box when they can't start (no OpenGL). Editor script: `browse open|folder|icon`.
- *Database › Project › Languages*: the game's language, its translations with their progress,
  **Export translation template** / **Update template** (keeps translations, adds new texts,
  reports unused ones) and *Play-test in* (a language for play-tests). Editor script:
  `langtemplate CODE`, `playlang CODE|-`. Exports include the translation files.

### Fixes
- The game no longer panics when it quits on Windows (gamepad thread joined at exit).

### Maintenance
- `engine/src/sys.rs`: the game's file and clock access in one place (native `std::fs`; on the
  web an in-memory file table plus `localStorage`). The engine builds for
  `wasm32-unknown-unknown` (Rhai without random seeds and clock there, no gamepads, no zip).
- CI: clippy for the wasm game on every pull request; the Packages job builds it and checks it
  ships in the AppImage.
- `engine/src/paths.rs`: per-user folders per platform (XDG on Linux; `%APPDATA%`,
  `%LOCALAPPDATA%`, `%USERPROFILE%` on Windows; `~/Library/Application Support` and
  `~/Library/Caches` on macOS) for settings, saves, the library and caches.
- `engine/src/hash.rs` (SHA-256, SHA-1, Base64; moved from the packaging crate) and
  `engine/src/macsign.rs` (ad-hoc signing of macOS apps).
- `engine/src/icon.rs` (window icons; `hero_icon` / `emblem` moved from the packaging crate) and
  `engine/src/desktop.rs` (Windows start-up: console, error message box). RON files and the
  recent-projects list are written with LF on every platform; `.gitattributes` keeps LF; the
  engine fingerprint hashes `/` paths.
- Downloads: `cargo xtask-dist` also writes `rustpg2d-X.Y.Z-windows-x86_64.zip` and the macOS
  app; CI: a *Windows* job (clippy + tests with MSVC), *macOS* builds the universal editor and
  game, *macOS app* signs (`codesign`) and zips the app the Packages job assembled; the Release
  workflow publishes all four downloads (jobs: version, macOS build, packages, macOS app,
  publish). *Actions › CI › Run workflow* runs all platform jobs on any branch.
- CI: clippy for the Windows game on every pull request; a *macOS* job (on pull requests into
  master and in the Release workflow) lints the game, runs the engine's tests on macOS and builds
  the universal runner; the Packages / Release jobs cross-compile the Windows runner, take the
  macOS one and check both ship in the AppImage.

## 0.8.0 — 2026-11-08

### Gameplay
- **Gapless music loops**: music no longer has a short silence where it loops (a quad-snd mixer
  quirk). The engine decodes music (Ogg Vorbis via `lewton`, WAV), resamples it to 44.1 kHz and
  stretches it to whole mixer buffers (under 0.16 % for tracks of a minute; tracks under 30 s are
  repeated first); long files are prepared in the background at start. The example's two tracks
  are rendered at whole-buffer lengths and play unchanged.

### Editor
- **47-tile corner auto-tiling**: terrains can have a *Corners (47 tiles)* set that also looks at
  the diagonal neighbours (`Terrain.blob`), giving inner corners where a terrain bends. The
  Terrains form shows the 7×7 blob template with side and corner arms, *Fill from template
  (7×7)*; empty slots fall back to the 16-tile set. Tiled imports turn *mixed* Wang sets into
  47-tile terrains and *edge* sets into 16-tile ones (*corner* sets are reported).
- Example: the starter *Dirt path* and *Sand* terrains got blob sets; the village's roads and
  sandy pond are retiled with them.
- **Parallax layers** (map settings): images moving at their own speed behind the tiles or over
  the map (`Map.parallax`: sprite sheet, follow factor, drift, offset, repeat, size, opacity),
  drawn by the game and previewed in the editor (*View › Parallax layers*). Example: cloud
  shadows over the Wilds, mist far below the mine's chasm, which uses the dungeon tileset's new
  see-through *Abyss* terrain.

## 0.7.0 — 2026-11-08

### Gameplay
- **Gathering and mining**: props can be gathered with a tool (E or a melee swing; hits with a
  progress bar, then their loot and a "used up" state) and **regrow** after some in-game hours,
  also while the player is elsewhere. A new skill effect **Gathering** needs fewer hits per level.
  The clock counts **days** (`WorldState.day`). Recipes can need **tools** (not used up).
- Example: ore veins (copper, iron, silver, gems, coal) in the old mine, a Pickaxe and Smith's
  Tongs in a crate at its entrance, the Mining skill; a **smelter** by the mine entrance (ore and
  coal into copper / iron / silver ingots, tongs needed, silver at Mining 2). Alchemy needs a
  **Mortar and Pestle** (Tilda) and a new **Alchemy** skill for Antidotes (1) and Swiftness
  Potions (2, was Arcana 1); herb bushes and mushroom patches by the forest path are picked by
  hand and grow back by the next morning. Ore, ingots and rubies sell at Tilda's.
- **Blacksmithing**: recipes can make **better results** at higher levels of their skill
  (`RecipeDef.quality`; the crafting window shows the next step), and equipped items can be
  ingredients (upgrades). Example: an **anvil** in the Workshop with a Smith's Hammer and the
  tongs: Iron Sword (a Fine Iron Sword from Smithing 2), Iron Helmet, Chainmail, arrows,
  pickaxe and a Short Sword upgrade; the **Smithing** skill; Tilda sells the hammer.
- **Farming**: props can be **farm plots** and items **seeds** (a crop with growth stages and a
  harvest). E plants, tells the time left or harvests; crops grow over in-game hours, also
  while the player is away, half again as fast in rain (`EntityState.planted`). Example: wheat,
  carrot and pumpkin seeds at Tilda's and a field with a sack of seeds in the Workshop.
- **Cooking**: recipes can need their station prop in a state (`RecipeDef.station_state`, e.g. a
  "lit" campfire), items can be **food**, and the new skill effect **Food** makes food heal more.
  Example: a campfire in the Workshop (lit with coal, burns 8 hours), five dishes (Grilled
  Trout, Bread, Carrot Soup, Pumpkin Stew, Apple Pie), a pantry chest and the Cooking skill.
- **Schedules across maps and with furniture**: a schedule stop can be on another map (the
  character walks out through the door / portal leading there and turns up as a visitor with its
  look, items and triggers) and can name furniture to sit on or sleep in. The player can't take
  furniture in use; talking to it talks to its user. New condition **Pose** (sitting / lying /
  at furniture); a sleeper without a matching line shows "… is asleep.". Example: Tomas rests on
  the west bench in the afternoon and sleeps in the elder's guest bed at night.
- **Activities**: characters can be seen fishing, hoeing, hammering, chopping, mining, sweeping
  or reading at a schedule stop or all day where they are placed, with a tool in the hand and
  small effects (line and bobber, soil, sparks, chips, dust, a book); talking interrupts them for
  a moment. Example: Tomas fishes at the big pond in the evening, the elder reads by the well,
  and a smith and a farmer work in the Workshop.
- Example: **the Workshop**, a new map north of the village (a road through the tree line): a
  crafting testing ground with a supply chest of tools, a herb garden with an alchemy table, a
  quarry with every vein and a smelter, a bed to pass the night, and signs.

### Fixes
- The editor no longer crashes on images wider or taller than the graphics card allows (2048 px
  in egui): they are shown at a reduced size instead.

## 0.6.0 — 2026-11-06

### Gameplay
- **Healing companions**: a *Heal* spell or a healing item set to *Use on: Player or companion*
  asks whom to heal while companions are on the map: a "heal whom?" bar pauses the game; one
  click on a name in the bar, the character or its HUD row heals at once (Left / Right and E
  work too; Esc cancels, nothing is spent). Items can
  also be *for companions only*. Companions get HUD rows with their head and HP under the
  player's panel. New action **Heal character** and script `heal_npc(name, amount)`.
- **Knocked-down companions**: at 0 HP a companion falls and lies where it fell (greyed, *DOWN*
  in its HUD row) instead of going home; enemies ignore it and any heal gets it back up. Leaving
  the map asks "Leave … behind?" (it then limps home); save games keep it down in its place.
  *Project settings → Companions at 0 HP*: stays down until healed (default), gets up after N
  seconds with 1 HP, or goes home at once (the old behaviour).
- **Companion orders**: G (pad LB) opens a menu that pauses the game: *Attack* (the default),
  *Defend* (only what hunts the player or the companion), *Passive* (no fighting, backs away),
  *Stay here* / *Follow me*, for one companion or all. Orders are saved and shown in the HUD
  rows; a staying companion catches up on a map change. New action **Companion order** and
  scripts `order(name, order)`, `order_of(name)`, `is_staying(name)`; the guard's dialog in the
  example offers *Wait here* / *Stay out of fights*.
- **Companion inventory**: a companion window (its HUD row, *Gear...* in the orders menu, or
  `open_companion(name)` / the **Open companion window** action) shows its gear, its bag and the
  player's inventory: hand items over and back, equip it (weapons and armor change how it
  fights). Characters use the items they carry themselves (companions, other NPCs and enemies):
  healing when their health is critical (35 % or less, or one more hit like the last would fell
  them), cures when poisoned or burning, buffs in a fight; a bow the player gave them shoots arrows from
  their bag (the HUD row counts them). Characters can be marked *can't be given gear*. The
  guard's dialog in the example offers "Let me see your gear".
- **Portrait images**: characters can have a drawn portrait (*Database → Characters → Portrait*,
  a placed character's own in the inspector, the player's in *Project*) shown in dialogs and the
  companions' HUD rows instead of the automatic bust; *New blank portrait* opens the pixel editor
  on a 64 x 64 frame. **Moods**: more portraits per character by name, shown with
  `say(name, text, #{ mood: "worried" })`, the new **Set mood** action or `mood(name, mood)`.
  The example's elder (calm and worried) and Tilda have drawn portraits.
- Gamepad: LB no longer opens the character window from the map (RB and Y do); it opens the
  companion orders.
- Example: the Red Potion and a new **Bandage** (Tilda, 6 coins) work on the guard. The Red
  Potion no longer says "You're already at full health" (it may be meant for someone else).

### Fixes
- Loading a save while a companion was knocked down no longer asks "Leave … behind?".
- Healing friendly characters with *Heal area* now keeps a companion's new HP in the save game.

## 0.5.0 — 2026-11-06

### Gameplay
- **Weather**: each map has a weather (map settings: clear, rain, snow or fog, with a strength).
  Rain falls in streaks with splashes, darkens the map and plays a built-in rain loop; snow
  drifts in flakes; fog moves over the map in soft clouds. The particles are drawn over the lit
  scene and dim at night. The rain sound follows the new **Ambience volume** option
  (environmental sounds, separate from music and effects). The **Set weather** action and `set_weather(kind, [intensity])`,
  `set_map_weather(map, kind, intensity)`, `weather()`, `weather_intensity()` change and read it;
  changes are kept in save games (`WorldState.weather`). The editor has *View › Weather
  preview*. Example: fog over Whisperwood until the shrine is lit, rain in the Wilds.
  Editor script `mapweather`, `viewopt weather`; game `status` prints `weather=`.
- **NPC schedules**: a placed character can have a *Daily schedule* (map inspector): stops with a
  time, a tile, an optional facing and *inside* (the character goes indoors there, out of sight
  until the next stop). At each time it walks to the stop (A*, like patrols) and stays there,
  wandering around it if its behaviour is Wander; entering a map puts scheduled characters at
  the stop of the hour. Stops are placed, dragged and removed on the map like patrol waypoints
  and drawn as a dashed loop with their times. The **Schedule** action (follow / stop, kept in
  save games: `EntityState.schedule_off`) and `stop_schedule(target)` / `follow_schedule(target)`
  control it. Example: Tomas in the village spends the day at the shop, the duck pond and the big
  pond and goes home into the elder's house at night; his lines depend on the time of day.
  Editor script `scheduleedit`, `stop K hour|facing|inside V`, `status` prints `schedule=`; game
  `status` prints `schedule=`.
- **Companions**: the **Companion** action and `follow(target)` / `stop_following(target)`
  (plus `is_companion(name)`, `companion_count()`) let a placed, friendly character follow the
  player from map to map (`WorldState.companions`: where it is placed and its HP). Companions
  walk behind the player, fight hostile characters nearby with their weapon, are hunted and hurt
  by enemies, regain HP when it is calm, and run their own triggers when talked to. Knocked out
  they go home; dismissed they stay (own map) or go home. Example: the town guard comes along to
  Whisperwood once the elder's quest is accepted. Game `status` prints `companions=`.
- **Crafting**: recipes (`defs/recipes.ron`, *Database › Recipes*: result and count,
  ingredients, station, optional skill level) are made in a crafting window opened by the new
  **Open crafting** action / `open_crafting(station[, title])`; `can_craft(recipe)` checks one.
  The window shows each recipe's ingredients with what the player has and a *Make* button
  (Shift: ten). Recipes are asset-library assets (with their items) and follow item renames.
  Example: an alchemy table in Tilda's shop with four brews, Healing Herbs and Red Caps along the
  forest path (new items), herbs for sale at Tilda's. Game `status` prints `crafting=`, autoplay
  `craft K` clicks a recipe's *Make* button.
- **Achievements**: `defs/achievements.ron` (*Database › Achievements*: name, description, icon,
  hidden, unlock conditions), checked twice a second while playing; the **Unlock achievement**
  action and `unlock_achievement(id)` / `achievement_unlocked(id)` for the rest. Unlocks belong
  to the player (`achievements.ron` next to the settings), show a toast (also over the pause
  menu) and are listed on a new *Achievements* page of the title and pause menus with their
  dates and a *Reset*. Example: six achievements, one of them hidden. Game `status` prints
  `achievements=`.
- **Minigames**: picking a lock is a short game now (three pins: press while the marker is in
  the green spot; harder locks have smaller spots and faster markers, the Lockpick skill — level 1 or more — eases
  them, three misses and it holds); experts still pick at once, and the key is used when the
  player has it. The **Lockpicking game** action / `lockpick(difficulty, var)` plays it for
  any puzzle. **Fishing** spots (a new zone kind over the water, with the item needed and a catch table;
  fish shadows glide through it): facing it from the shore, cast, wait for the bite, strike,
  reel in without snapping the line. Example: a Fishing Rod at
  Tilda's, Trout and Old Boot, the village pond as a fishing spot. Game `status` prints
  `minigame=`; autoplay `minigame hit|miss|bite` presses at the right (or wrong) moment.
- **Tool slot**: a sixth equipment slot for tools. Items get a *Tool kind* (*Database › Items ›
  Equipment: Tool*; `ItemDef.tool`, `Equipment.tool`, both optional in older files) and go into
  it; activities ask for them, and the character holds the tool's *Held sprite* in the right
  hand while using it. Fishing puts the rod into the Tool slot by itself if it is in the bag and
  shows it in the hand with the line leaving its tip (example: `held_rod`). `unequip(target,
  "tool")`.
- **Dialog portraits**: dialogs and choices show the speaker's head and shoulders, drawn from
  their layered model; the speaker is found from the speaker name (`{player}`, `{self}`, a
  character on the map or a definition whose name fits). *Database › Project › Dialog
  portraits* (`ProjectConfig::dialog_portraits`, on by default) turns them off. The example's
  intro has a line of the hero's.
- **Furniture**: props can be furniture (`PropDef.use_spot`: pose *Sit* / *Lie* / *Stand*,
  spot, facing, wake-up hour, a cover sprite drawn over a sleeper, conditions). The player sits
  on chairs and benches (HP and mana come back faster) and sleeps in beds: the night passes
  (clock, HP, mana, effects, respawns, schedules), the new *Woke up* trigger runs, the game
  autosaves; not with enemies nearby. **Sleep** action / `sleep(hours)`, `is_sitting()`,
  `is_sleeping()`. Chairs face any of the four directions (a cover draws a backrest
  over the sitter), beds stand upright or sideways (the sleeper is drawn turned). Example: the
  elder's house has an upright bed (instead of the bed tiles), a sideways guest bed and a table
  with four chairs; a chair at Tilda's, benches by the village road. Game `status` prints `pose=`.
- **Changed:** picking a lock you have the key for uses the key (it used to pick it).
- **Changed:** the player's attacks (melee, arrows, spells, clicking to attack) only hit hostile
  characters. Friendly characters with HP (companions, the guard) can't be hurt by the player;
  make a huntable animal hostile with 0 damage.

### Fixes
- Patrolling (and scheduled) characters plan their way around solid props such as the village
  statue instead of walking into them and getting stuck.

### Maintenance
- **rust2d is now R(ust)PG2D** (another project already uses the name rust2d). The technical
  name is `rustpg2d`: binaries `rustpg2d-editor` / `rustpg2d-game`, crates `rustpg2d-engine` /
  `rustpg2d-packaging`, environment variables `RUSTPG2D_*`, packages
  `rustpg2d-X.Y.Z-x86_64.AppImage` / `rustpg2d-X.Y.Z.flatpak`, Flatpak id
  `io.github.Shadowrom2020.rustpg2d` (install it anew; the old Flatpak can be removed),
  repository `Shadowrom2020/rustpg2d`.
- Folders move to the new name and are copied over on first use, the old ones are left alone:
  game settings and achievements (`~/.config/rust2d/<game>` → `~/.config/rustpg2d/<game>`, also
  for games exported with older versions once they are exported again), the asset library
  (`~/.local/share/rustpg2d/library`), the editor's recent projects and the AppImage runtime
  cache. An example copy in `~/rust2d/example_project` keeps being opened there. Save games,
  projects, maps and `.r2dpack` packages are unchanged.
- Game exports suggest the Flatpak id `org.rustpg2d.<game>`. To update a game already shipped as a
  Flatpak, type its old id (`org.rust2d.<game>`) into the export dialog so it stays the same app
  and its players keep their saves.

## 0.4.0 — 2026-11-06

### Editor
- **Copy, cut and paste map regions**: drag a rectangle with the Select tool on empty space (or
  Shift+drag anywhere); Ctrl+C copies its tiles on all layers, collision overrides and entities,
  Ctrl+X also empties it, Del only empties it. Ctrl+V shows the copy under the mouse and each
  click pastes it as one undo step until Esc or right-click. The clipboard is kept when another
  map is opened. Pasted named entities get a free name. A selected entity can be copied alone.
  The region's inspector has Copy, Cut, Paste, Clear and *Save as structure…*; the Edit menu has
  Cut, Copy and Paste. Editor script commands `region`, `copy`, `cut`, `paste`, `unpaste`;
  `status` prints `sel=`, `clipboard=` and `pasting=`.
- Structure ghosts (Structures tool and paste preview) draw characters with all their layers.
- **Import** (*File › Import…*): Tiled maps (`.tmx` / `.tmj` with their tilesets, repacked to
  32 px; layers, collision layer, solid tiles, tile animations, trigger zones and `spawn:` points
  from object layers), LPC character sheets (the walk cycle in the character layout, as a body,
  hair, outfit… sheet) and Aseprite sprite sheets (frames in a grid, tags as named animations).
  A window reports what was imported and left out; nothing is overwritten. Sprite sheets have
  **animations** (*Database › Sprite sheets*), offered by the *Effect* / *Fly* actions and
  played by `effect()` / `fly()` with `#{ tag: "name" }`. Editor script `import tiled|lpc|aseprite`,
  `importdialog`, `actionsheet`; `tab KIND ID` selects by id. New editor dependencies:
  `quick-xml`, `flate2` (both pure Rust, already in the lock file), `rhai` (JSON).
- **Events graph**: the new *Events* tab shows the open map's triggers as a graph with their
  owners, readable conditions and actions (dialog lines, choices with options), the script
  functions they run (with their dialog lines, choices, events and flags) and the maps they
  lead to; edges for script calls, custom events, flags / variables tested elsewhere, and
  teleports / portals. Nodes can be dragged; the pencil edits a trigger with the inspector's
  editors (undoable); function nodes open the script editor at the function. Scope: whole map
  or the selected object; optionally all script functions. Engine: `script_refs::list_args`
  (string arrays such as `choice()` options). Editor script `mode events`, `graph`,
  `graphnode`, `graphedit`, `graphtext`, `graphview`, `graphdump`; `status` prints `graph=`.
- **Auto-tiling terrains**: the new Terrain tool (A) paints a terrain and picks each cell's
  edge tile from its four neighbours, also re-tiling the neighbours; Shift erases to the
  terrain's base tile, right-click picks a terrain, each stroke is one undo step. Terrains are
  defined in *Database › Tilesets › Terrains* (16 tiles per neighbour combination, a base
  tile, terrains it joins, fill from a 4×4 block, a preview). Terrains can lie on each other
  (sand joins the shore water inside it). Every starter tileset has terrains with new edge
  tiles: terrain (10), dungeon (2), desert (2), mountains (3), city (2). All example maps use
  them: soft roads, ponds, shores, forest floor, streams, snowfields, flagstones, rugs, earth
  patches and a chasm, plus a new duck pond on the village green. Existing asset libraries get
  the terrains, their solid flags and animations with the starter set. Editor script
  `tool terrain`, `terrain NAME`, `terrainpaint X Y [erase]`, `terrainedit K`, `viewopt`.
- **Script hot reload and developer console**: play-tests from the editor start the game with
  the new `--dev` option. Saved scripts reload in the running game within half a second; a
  script with an error leaves the previous scripts running and shows the error in a toast and
  the console. F4 opens a console that pauses the game: `call`, `give`, `take`, `flag`, `var`,
  `settime`, `teleport`, `hp`, `xp`, `effects`, `status`, `reload`, `clear`, `help`, and any other
  line runs as Rhai with the project's functions. Exported games ignore `--dev`. Autoplay has
  `console LINE`, and `status` starts with `dev=`; the editor script has `play [start]`.

### Fixes
- Database › Tilesets (also in the Asset Library window): the tile grid could only be seen in a
  thin strip at the end of the form, and the scrollbar stopped before the tileset's last rows.
  The grid is now part of the form (it scrolls only sideways for very wide images).
- Lists and panels (the Database lists, the script file list, the map's left panel and
  inspector, the Project form, the pixel editor's side panel, the library grid) shrank to their
  widest entry: the scrollbar sat right after the longest name and the mouse wheel did nothing
  over the empty space next to it. They now fill their panel.

## 0.3.0 — 2026-11-06

### Gameplay
- **Experience and levels** (optional per project, *Database › Project › Experience and levels*):
  defeated characters give the XP set in their definition (*Combat › Experience*), completed quests
  their *Experience reward*. Levels raise max HP, mana and skill points; the XP each level needs
  grows by a factor per level. The status frame shows the level and an XP bar, the character window
  the level and the XP to the next one, and a message announces each level. New: the *Give
  experience* action, the *Player level* condition and the script functions `give_xp(n)`, `xp()` and
  `level()`. Older projects keep it off; older saves start at level 1. The example project uses it.
- **Status effects**: poison, burning, regeneration, slow, haste, stun, strength, weakness and
  shield, timed, on the player and on characters. Weapons apply one on hit (*On hit* in the weapon
  form), hostile characters on touch (*On touch* in the character form, or the effect of a melee
  weapon they hold); the *Apply effect* / *Cure effect* actions, the *Player has effect* condition
  and the script functions `apply_effect`, `cure` and `has_effect` do the rest. Badges with the
  seconds left in the status frame, markers over characters, tints for poison / burning / stun;
  the player's effects are saved. Example: poisonous slimes, an *Antidote*, an *Elixir of
  Strength* and a *Swiftness Potion* at Tilda's (new icons); skeletons in the starter library slow.
- **Enemy behaviour**: *Chase player* characters notice the player in a clear line within their
  sight (through walls and trees only within half of it), hunt on for a few seconds after losing
  them, and slide around obstacles instead of getting stuck on a corner. New per character: *Leash*
  (give up and walk home), *Flee below %* and, for shooters, *Keep distance*. The *HP below %*
  trigger (characters) and `hp_of(target)` for scripts let bosses react to their HP. Example: goblin
  archers keep their distance, flee once wounded and stay near their camp; a *Bandit Chief* in the
  south-east of Whisperwood calls two outlaws at half his HP.
- **Bestiary**: the journal (J) has a second tab listing every kind of character the player has
  defeated, with the count, a portrait, the new *Description* of characters, health, damage,
  defense, experience, weapon, touch effect and drops. The *Defeated count* condition and
  `defeated_count(character)` read the counts (saved). The example's monsters have descriptions.
- **Dialog log**: the journal's third tab, *Dialogs*, shows the last 1000 dialog lines of the game
  (speaker, text, and the options the player picked), newest at the bottom; scroll with Up / Down,
  the mouse wheel, PgUp / PgDn and Home / End. The log is saved with the game.
- **Gamepads**: any controller Linux knows works next to keyboard and mouse - stick / d-pad to move
  and navigate, A interact / confirm, B back, X attack, Y character window, RB / LB tabs, LT run,
  RT switch weapon, Start pause, Select map (full table in the README). The game reads named actions
  now instead of fixed keys (the groundwork for rebinding); keyboard controls are unchanged.
  Flatpaks of games and of rust2d get `--device=all` (gamepads need /dev/input). Building rust2d
  needs `libudev-dev` (the game links `libudev`, present on every desktop Linux).
- **Key rebinding**: *Options › Controls* lists every action with its keys. Enter and a key adds a
  key (up to three per action), Del clears, *Reset to defaults* restores them; keys that clash with
  another action where both are used show in orange with the clash named. Saved per game in
  `settings.ron` (only the changed actions); the Options page's own reset keeps the keys. Escape,
  F3 and the gamepad buttons stay fixed.
- **Screen shake and hit flash**: a hurt player gets a short camera shake and a red flash;
  explosions shake the screen (`shake` option of `effect()` and the *Effect* action; the example's
  Fireball uses it); scenes shake it with `shake(seconds[, strength])` or the new *Shake the
  screen* action. *Options › Shake & flash* switches both off (accessibility).
- **Save thumbnails**: every save (also quick saves, autosaves and *Save and quit*) stores a
  small picture of the world next to the save file (`<slot>.png`, without HUD, dialogs and menus);
  the Load and Save pages show it beside the map, play time and age. Older saves show a
  placeholder; deleting a save deletes its picture.

### Fixes
- Triggers fired by an action were lost: the *Defeated* triggers of characters defeated by *Damage
  area*, `damage_around()` or *Defeat all enemies* (e.g. quest counters) now run, as documented.
- Editor: the Database tab bar wraps onto a second line in narrow windows; it used to widen the
  forms below it past the window's right border (description boxes, separators, hints).

### Maintenance
- **Faster, cheaper CI**: pull requests into develop run only the branch policy (now seconds:
  xtask builds without the engine unless `--features dist`, `cargo xtask-dist`) and one
  unoptimized clippy + test job (no separate build); the version check and the AppImage / Flatpak
  build run for pull requests into master (release / hotfix branches) only, or by hand with
  *Actions › Release › Run workflow* (build only). Merges into develop no longer rerun CI;
  Dependabot checks monthly.
- **png 0.18** for reading and writing images in the engine (pixel editor, asset library,
  package icons); an image too large to decode is reported instead of panicking. New tests decode
  every example image and check lossless round trips.
- Dependabot no longer proposes egui / egui-phosphor updates: they follow egui-macroquad, which
  is still on egui 0.31 (egui-phosphor 0.14 needs egui 0.36).

## 0.2.0 — 2026-11-05

### Project
- **MIT License** (Copyright (c) 2026 Jürgen Herrmann): the project has a `LICENSE` file (it was
  declared MIT in Cargo.toml only). It ships in the rust2d AppImage and Flatpak, and every
  exported game includes it as `rust2d-LICENSE.txt` for the engine inside (also in the game's
  zip, AppImage and Flatpak); the license of the game itself stays the creator's choice.

### Development and releases
- **GitHub workflow**: CI on every pull request (branch policy, build + clippy + tests, version
  check, AppImage / Flatpak packaging with a smoke test); `master` and `develop` are protected
  (pull requests and passing checks for everyone, merge commits only, release tags can't be
  moved); Dependabot updates; pull request and issue templates.
- **Bugfix and hotfix branches**: `bugfix/<name>` (from develop) and `hotfix/X.Y.Z` (from master,
  PATCH only) next to `feature/` and `release/`.
- **Semantic Versioning**: the version is in the release / hotfix branch name; CI checks it is
  valid SemVer, above the latest release and matches Cargo.toml and the CHANGELOG.
- **Automatic releases**: merging into master tags the release, publishes it on GitHub with the
  rust2d editor (+ game runner and example project) as **AppImage** and **Flatpak**, and opens the
  back-merge pull request into develop.
- `cargo xtask` (`dist`, `check-version`, `check-branch`, `release-notes`); the packaging code is
  shared by the editor's game export and the toolkit packages (`crates/packaging`).
- Packaged rust2d: the welcome screen's **Example project** copies the bundled example to
  `~/rust2d/example_project` and opens it; game exports work from inside the AppImage and the
  Flatpak (there via the host's `flatpak`).
- The editor binary, too, runs on glibc 2.34 (`acosf` added to the portable math functions,
  which moved into the engine); the glibc check reads the ELF version needs and ignores weak ones.

### Releasing games
- **AppImage and Flatpak**: *File → Export game* can also build Linux packages of the game: an
  **AppImage** (one file for most distributions; the editor writes it itself, only the official
  AppImage runtime is downloaded once, checked against a pinned SHA-256 and cached) and a
  **Flatpak bundle** (sandboxed, on the freedesktop 25.08 or 26.08 runtime, installed by players
  with `flatpak install --user GAME.flatpak`; needs the `flatpak` command, not the runtime).
  Both get a desktop entry and an icon — the player character, or a PNG of the creator's choice.
  Editor commands `exportpkg` and `exportdialog appimage flatpak`.
- **Runs on older distributions**: the game executable needed the glibc of the system it was
  built on (2.44 on a current rolling release), so exports didn't start on Debian 12 or Ubuntu
  22.04. It now needs only glibc 2.34 (five math functions that newer glibc versions
  re-versioned are built into the game), and the export dialog shows what the executable needs.
  Verified: the example's AppImage on Debian 12, its Flatpak on the 25.08 runtime.

## 0.1.0 — 2026-11-05

### Saving and defeat
- **Defeat menu**: a defeated player no longer reloads the quicksave automatically. After the
  red fade a menu offers *Continue from last save* (the newest save of any slot), *Start over*
  (a new game from the start as the same hero: name, sex and look stay) and *Quit to main
  menu*. Without a save, *Continue* is greyed out and *Start over* is selected.
- **Autosave**: every map change saves to the new *Autosave* slot, once the new map's *Map
  enter* triggers and cut-scenes have finished ("Autosaved" toast). It shows in the load
  lists as *Autosave* and doesn't change the slot *Save and quit* writes to.
- **`autosave()` / *Autosave* action**: scripts and triggers ask for an autosave; it is written
  as soon as the running event (dialogs, waits, cut-scene) is over.

### Audio
- **Ogg Vorbis music**: sounds and music can be WAV or Ogg Vorbis files (`.ogg`); the Sounds
  form and the README say so, and a file in a format the game can't play (Opus, FLAC, MP3)
  is reported by name when the project loads instead of just "could not decode".
- **New music**: the example project's and the starter library's two tracks are replaced by
  composed, rendered pieces — *Market Day* (a lilting lute, recorder and tabor dance for the
  village) and *Whisperwood* (a slow drone, harp, recorder and bells for the forest) — saved as
  Ogg Vorbis at 44.1 kHz and looping seamlessly. They are written by the example generator's
  new `music.rs` (a small synthesizer and note notation) instead of the old square-wave loops.
- **Stop button**: the Sounds form (Database and the Asset Library window) has *Stop* next to
  *Play*; Play previews a file once and a new preview stops the previous one.

## 0.0.9 — 2026-11-05

### Characters and equipment
- **Layered characters**: every character is a body (people: in underwear, with recolorable
  skin and hair, a hair style and a beard; monsters: the whole creature) dressed by what it
  wears. A new **Clothing** equipment slot dresses them (outfit overlays, with a **female cut**
  worn by female bodies), armor is drawn over the clothing, and **weapons, shields and lights
  are visible in the hands** for every facing and walk frame (melee swings sweep the weapon).
  The pre-drawn sheet option is gone: a character of an old project keeps its sheet as its body.
- **NPCs have equipment and carried items** (per definition and per placed NPC): visible, used in
  combat (weapon, armor defense), dropped when defeated; actions *Equip item*, *Unequip slot*,
  *Give item to character*, *Take item from character* and script functions `equip`, `unequip`,
  `give_item_to`, `take_item_from` change them (saved).
- The **character creator** offers skin color, hair style, hair color and, for men, a **beard**
  (lists set in the editor); the pre-drawn looks are gone.
- **Playable bodies**: body sheets have a *Playable* flag; the creator's new **Body** row offers
  the playable bodies of the chosen sex (e.g. human or goblin; never a slime). Set it in the
  character builder, the sprite sheet form or *Project › Character creator*. The example and
  the starter library mark people's bodies playable and monsters' not; existing libraries get
  the flag when the editor applies the new starter set.
- The player character's equipment and carried items are what a new game starts with; saves from
  before clothing get the player's clothing once.

### Gameplay
- **Cut-scenes**: the action *Play cutscene* / `cutscene("fn")` plays a script function as a
  cut-scene (HUD hidden, black bars, everyone else waits; the HUD comes back afterwards).
  New actions and script functions *Walk to tile* `walk_to`, *Walk up to character* `approach`
  and *Place at tile* `place`. The example's new game opens with one: the hero walks into town
  from the west and the guard sends them to Elder Rowan. Editor: *+ Cutscene* template and
  *Play as cutscene* in the Scripts tab, *Preview* on the action, `rust2d-game --cutscene FN`.
- **More for scenes**: `dim(amount, seconds)` / action *Dim the scene* (lights show by day),
  `disable_spawners(map[, zone])` / `enable_spawners(...)` / action *Spawners on / off* (saved),
  `defeat_enemies()` / action *Defeat all enemies*, a light `color` for effects; effects and timed lights keep playing during cut-scenes.
- **Hide the interface**: H hides / shows the HUD (status frame, clock, quick bar, buttons);
  dialogs and windows the player opens still show. Scripts: `hide_ui()`, `show_ui()`;
  triggers: the new action *Show / hide UI* (e.g. for cut-scenes). Not saved.
- **Status frame** (HUD, top left): a framed panel with a small portrait of the hero, the hero's
  name, the hearts, the mana bar, the defense and the ammo of an equipped ranged weapon. The
  weapon box in the bottom-left corner is gone (the held weapon is drawn on the hero).
- **Character window**: inventory, character sheet, skills and spells are one window with the
  tabs *Character* (C / I), *Skills* (K) and *Spells* (L); one HUD button (next to the map
  button) replaces the three inventory / character / skills buttons. Tab cycles the tabs, the
  key of the open tab or Esc closes it. Container loot windows stay separate.
- Trade window: the mouse wheel moves the selection up / down (on the list under the pointer,
  else the active side); the list scrolls along.
- **Scripted spell effects**: new script functions (also trigger actions) `aim(fn)` (magic
  targeting; the click calls `fn(x, y)`, a spell's cost is paid only then), `fly(sheet, x, y, fn,
  #{ speed, frames, fps, scale, light })` (an animated, glowing sprite flies to a point and calls
  `fn(x, y)`), `effect(sheet, x, y, #{ ... })` (an animation played once, e.g. an explosion) and
  `damage_area(x, y, radius, damage)`. Script ids of sprite sheets in `fly` / `effect` are checked
  and renamed with the sheet.
- **Script light and healing**: `light_at(x, y, radius, seconds, #{ color, flicker })` (a timed
  light at a point), `heal_area(x, y, radius, amount)` (the player and friendly characters),
  `player_light(radius, seconds, #{ color, flicker })`, and `player_x()`, `player_y()`,
  `player_facing()`, `player_max_hp()`. `player_light` and `damage_around` accept integers and
  decimals in any mix (before, `player_light(5, 30.5)` failed).

### Editor
- **Character builder**: characters are assembled visually — a walking preview (facing buttons
  or turning, the four idle directions) beside rows of clickable cards for the body, skin
  swatches, hair style, hair color, beard, clothing (shown worn), head / body armor, weapon,
  left hand, plus the carried items; *Randomize* and *Start from…* (copy the look and equipment
  of a character of the project or the asset library — library sheets and items are brought
  along). It is the *Look & equipment* part of the Characters form (project and library),
  opens as a window for **New character…** (id, name, *Create*) and for a placed NPC's own
  look (*Customize this one…* in the map inspector, *Use the definition's* clears it). Items get
  a *Held sprite* and outfits a *Female cut* sheet, sheets a *Kind* and bodies a *Female body*
  flag, the armor slot *Clothing*; the Project tab sets the creator's bodies and its skin, hair
  style, hair color and beard choices with the same cards. The New-asset wizard no longer makes
  characters. Editor-script commands `charnew`, `charset`, `charrandom`, `chartemplate`,
  `charcreate` / `charapply`, `charcancel`, `charcustom`, `charreset`, `entequip`, `entskin`.
- Trigger actions *Aim (then run script)*, *Fly sprite to point*, *Play effect*, *Damage area*,
  *Light at point*, *Heal area*; *Light around player* gained color and flicker. The script editor
  completes all new functions (sprite sheets for `fly` / `effect`), and `queue_set_var`, which was
  missing; a test now fails when an engine function is missing from the completion table.
- Script editor: the parameter hint also works for the project's own script functions, and right
  after `(` or `,` an id argument (item, map, spawn point, sheet, script function, ...) opens its
  suggestions at once, inserted with quotes.

### Asset library
- **Scripted skills and spells in the library and packages**: *Add to library* / *Export…* of
  assets that use scripts open a *Script functions* dialog; the functions the assets need
  (and what those call or pass as callbacks) are ticked, other functions only go along when
  ticked. Functions travel in packages and the library (`scripts/library.rhai`), are appended to
  a project's `scripts/library.rhai` when it takes the asset (existing functions are kept), follow
  id renames, and are pruned when the library no longer needs them. Assets the functions use by
  id (sprite sheets, sounds, items) come along. The starter library now has the Fireball spell
  and the Scavenging skill with their functions.

### Example project and starter library
- Every character is a layered model: shared bodies (male, female, goblin, **female goblin**),
  short / long / **ponytail** hair, **full beard and goatee**; outfits as clothing items in both
  cuts; held sprites for sword, spear, axe, bow, crossbow, shield, lantern and torch; slimes,
  skeletons, bats and ghosts are bodies. **Female bodies are more feminine** (narrow waist, bust,
  slim limbs, rounder chin, fitted outfits). The guard holds a spear and wears a helmet, goblin
  archers and the new **goblin scouts** (female, in the wilds) carry a crude bow (and drop it
  with their rags), the villager carries apples, Tilda sells green and red tunics, the creator
  offers human and goblin bodies, 6 skin tones, 4 hair styles, 6 hair colors and 3 beard choices.
- The forest shrine is a 3x2 monolith with lamp pillars on a larger stone platform
  (both statues on it); touching it on the elder's quest plays a cut-scene with light effects
  (new `magic_burst` sheet, `chime` sound), defeats the monsters left in the forest and switches
  off its spawners. Tilda's slime hunt is done then (she rewards it); not yet taken, she only
  thanks the hero.
- **Fireball** spell (Tome of the Fireball, sold by Tilda; needs Arcana 3): click a target, a
  fireball flies there and explodes, damaging everything within 2 tiles; embers glow on briefly. New sprite sheets
  `fireball` and `explosion` (also in the starter library) and sounds `fireball`, `explosion`.

### Documentation
- `Documentation/scripting.md`: the complete scripting guide and API reference (how scripts
  are run, immediate vs. queued functions, state, targets, units, every function, recipes,
  limits, a Rhai primer). Tests keep it complete and its examples compiling.

### Fixes
- Fix: arriving on a map (edge, spawn, transition, loaded save) inside something solid - e.g.
  a gate post at the village's east edge when coming back from the forest - left the player
  stuck; the player now arrives on the nearest free tile.
- Fix: boulders showed a stray dark mark at their upper left (the open double gate's post cap
  spilled into the boulder's cells on the props sheet).
- Fix: spell, skill, scroll and book icons were blank in libraries created before those icons
  existed (the library kept its older, narrower `items` sheet image). Starter updates now replace
  an existing sprite sheet or tileset image when the new one only adds frames and leaves the
  existing part unchanged; images the user edited stay as they are. Existing libraries apply
  this once on the next start.
- Fix: `wait()` accepts whole numbers too (`wait(1)` used to be a script error).

## 0.0.8 — 2026-11-04

### Gameplay
- **Skills and magic**, both optional per project (Database › Project › Skills & magic). Skills
  (Database › Skills) have a max level and an effect per level: melee / ranged / spell damage, defense, speed, lockpicking
  (locks get a pick difficulty), haggling, max mana, mana regeneration, none, or a script function
  `name(level)`. Skill points come from the new *Give skill points* action / `give_skill_points()`
  and are spent on the Skills screen (K). Magic adds mana (bar under the hearts, regenerates, mana
  potions via *Add mana*) and spells (Database › Spells: cost, cooldown, required skill, effect:
  heal, bolt, blast, light or script) learned from items that *teach* them (scrolls, books) or the
  *Learn spell* action, cast from the Magic tab or the quick bar. New conditions *Skill level*,
  *Knows spell*; actions *Set skill level*, *Learn spell*, *Damage around player*, *Light around
  player*; script functions `skill`, `skill_points`, `knows_spell`, `mana`, `set_skill`,
  `give_skill_points`, `learn_spell`, `add_mana`, `damage_around`, `player_light`.
  Bolt spells are aimed with the mouse (magic crosshair; click an enemy to fire, X straight
  ahead, right-click / Esc cancels).

- **Options menu** on the title screen and in the pause menu: fullscreen, zoom, show FPS,
  master / music / effects volume and dialog text speed (slow, normal, fast, instant), with a
  reset to defaults. Settings apply immediately and are stored per game in
  `~/.config/rust2d/<game>/settings.ron` (XDG config folder; `RUST2D_SETTINGS_DIR` overrides it).
- **Map screen** (M or the new map button bottom right): the current map from above with the
  player's position and facing and labelled exits to other maps; pauses the game while open.
  Scroll with the arrow keys / WASD, by dragging the map or the scrollbars, or the mouse wheel;
  zoom with + / -, Space centers on the player.
- **Fog of war** per map (map inspector › Map screen): the map screen only shows the explored
  area (about 6 tiles around everywhere the player has been); kept per map in the save game.

### Fixes
- Changing a map's music or lighting in the inspector now marks the map as changed and can
  be undone (before, only saving together with another change kept it).
- Loading a saved game no longer runs the map's *Map enter* triggers again (a load resumes the
  game; the player didn't enter the map).

### Example project
- Fog of war on the forest, the wilds and the mine; the village and its buildings have none.
- Eight skills (Swordsmanship, Archery, Toughness, Lockpicking, Haggling, Arcana, Spellcraft and the
  scripted Scavenging),
  four spells (Heal, Light, Spark, Fire Burst), scrolls, spell books and blue mana potions; quests
  reward skill points; the forest chest can be picked, the mine's chest only picked.

## 0.0.7 — 2026-11-04

### Gameplay
- **Lighting, day and night**: maps are *Always bright* (default), *Outdoor* (day and night with
  warm dusk and dawn; darker at night) or *Dark* (dungeons, caves: pitch black at 100 %). Light
  sources — tiles (wall torches, lamps, windows), props per state, characters, items (equipped or
  on the ground) and single placed entities — light soft circles with their own radius, color,
  strength and optional flicker. The clock runs while playing (day length and start hour in the
  project), is saved, shown top right on outdoor maps and available to events (*Set time of day*,
  *Time of day* condition) and scripts (`hour()`, `is_night()`, `set_hour()`).
- **Left hand slot**: a fourth equipment slot for a shield (defense) or a light (lantern, torch).
  Weapons can be *two-handed*; equipping one puts the left-hand item away and vice versa.

### Editor
- **Icons, ribbon and grouped menus**: the editor uses the Phosphor icon font. Map mode has a
  tool ribbon under the menu (Edit · Select · Paint · Collision · Objects · Layer · View · Play)
  with icon buttons whose tooltips give name, shortcut and a one-line how-to; the status bar shows
  the active tool's how-to; the left panel holds the tool's options with the layers underneath.
  Menus are grouped by task (File, Edit, Map, Assets, View, Play). Database tabs, library kinds,
  the pixel editor's tools and all action buttons have matching icons (no more box glyphs).
- **Structures**: multi-tile assets placed with one click — houses, wall and fence segments,
  rooms, ponds, groves, a plaza and more. New *Structures* map tool (H) with a categorized
  palette, a preview that follows the mouse and one undo step per placement. A structure sets
  tiles on all layers, collision overrides (walkable doors) and places its entities (signs,
  barrels, chests). *📐 New from map area…* turns a rectangle of the map into a new structure;
  *Database → Structures* lists them, with a **structure editor**: assemble a structure from
  tileset stamps (drag-select tiles in a tileset, paint them on the ground / detail / overhead
  layer), mark cells that clear the map's tile, set collision, place props, resize, undo / redo.
  *✨ New asset… → Structure* (empty grid or a copy), *🏠 New structure* in the Asset Library
  window and *➕ New…* in the palette start one. The editor has grouped tools on the left, a
  layer stack (Overhead / Detail / Ground with descriptions, show / hide and what each holds),
  zoom, and a tileset with stamp preview or a prop gallery on the right. Ctrl+Z / Ctrl+Y undo
  and redo in it. Structures live in `defs/structures.ron`, can
  be added from / to the asset library and exported in packages. Games need nothing new: placing
  writes ordinary tiles and entities.
- **Asset Library window**: the library opens in its own window (top bar *📂 Asset Library ↗*,
  or `rust2d-editor --library`). *Browse* shows all library assets with import, export and
  remove; *Edit* is the Database editor for library assets; the pixel editor and the new-asset
  wizard create and change library assets in place. Changes the main editor makes to the library
  are picked up automatically.
- **📥 Add from library…** dialogs in the Database tabs, next to the tileset and placement
  palettes and in the File menu: show the library's tilesets (or props, characters, items, sprite
  sheets, sounds) as thumbnails, pick one or more and add them with everything they need. The old
  *Library* mode of the main editor is replaced by these.
- **Removing assets from the library asks for confirmation** first. The dialog lists the assets
  and says up front when other library assets still use them (removal deletes their files and
  can't be undone).
- **Pixel editor: Ctrl+C / Ctrl+X / Ctrl+V** copy, cut and paste the selected frame (cut + paste
  moves a frame). Pasting now makes the frame exactly the copied one (transparent pixels
  included) instead of drawing the copy over the old content.
- **Pixel editor: *Select frame* is the default tool** (shortcut S): clicking into the image
  selects the frame under the cursor instead of drawing; pick the pencil (B) or another tool to
  draw.

### Example project
- Day and night in the village, forest and wilds: lit windows, the guard's lantern, the shrine's
  glow. Tilda sells a lantern, torches and a wooden shield; spear, bow and crossbow are
  two-handed. A pitch-dark old mine in the forest with wall torches, slimes and a treasure room.
- 18 structures from the terrain tileset (cottages, shop front, stone walls, fences, a walled
  yard, a fenced garden, bedroom / storage / small rooms, pond, bridge, well square, groves,
  rocks). The starter library adds 16 more from the city and dungeon tilesets and its props.

### Fixes
- Slimes showed a thin line of their own body above them when facing left, right or up (the
  sprite's bottom spilled into the next row of the sheet). Erasing in the art generator never
  worked either: key rings, the leather cap's opening and similar cut-outs are now transparent.

## 0.0.6 — 2026-11-04

### Gameplay
- **Loot tables**: defeated characters drop items. Each line of a table is an item, a chance in
  percent and an amount (min–max). Character definitions have a default table, placed characters
  can use their own, and enemy spawners pass their table on to the characters they spawn. Drops
  land where the character fell and stay (also in save games) until picked up.

### Editor
- **Unsaved markers follow undo**: maps, definitions, scripts and the pixel editor only count as
  changed (• marker, save prompt on switching maps or closing) while they really differ from the
  saved files. Undoing back to the saved state, or editing a field and changing it back, clears
  the marker again.
- **Mouse-wheel scrolling** in panels, lists, the inspector and the script editor moves about three
  lines per notch (it was barely half a pixel).

### Fixes
- Dropped items and spawned characters could get the same internal id (both started at
  0x4000_0000), which could mix them up. Dropped items now use their own range; piles in saves
  from 0.0.5 are renumbered when loaded.

### Example project
- Slimes drop coins and apples, goblin archers arrows and coins (replacing the scripted rewards).
  In the forest, the slime den adds potions and the goblin camp has its own table: arrows, coins,
  bolts, sometimes a leather cap and rarely a crossbow.

## 0.0.5 — 2026-11-04

0.0.4 was prepared but never released; its changes are part of this release.

### Player character
- **Character creator** after *New game*: the player chooses a name, male / female and a look
  (animated preview). Name, sex and look are kept in save games and used for the player's sprite.
- Games can **lock the player's sex** (*Player chooses* / *Always male* / *Always female*,
  Database → Project → Character creator).
- Dialogs, choices and quest texts can **address the player**: `{player}` for the name,
  `{sir|madam}` for male / female forms. New *Player sex* condition; scripts have
  `player_name()`, `player_sex()`, `is_female()`, `is_male()` and `text()`.

### Gameplay
- **Drop items**: in the inventory, G drops the selected stack (Shift+G one item), or drag a
  stack out of the window. Dropped items stay where they are — also after leaving the map and in
  save games — until picked up again.
- **Patrol routes**: placed characters can walk a route of waypoints (loop or back and forth,
  pause, speed), finding their way around obstacles. They stop briefly when talked to and
  continue where they were after map changes and loading. New *Patrol* action and
  `patrol()` / `stop_patrol()` in scripts.
- `say(SELF, "...")` and a `{self}` speaker show the name of the trigger's owner as speaker.

### Editor
- **New project wizard**: game name, location, player sex, character creator, optional starter
  assets from the library, first map (name and size), pixel scale and inventory size.
- **Script editor**: syntax highlighting, line numbers, auto-completion (engine functions with
  parameters, script functions, keywords, variables — and inside string arguments the project's
  items, maps, spawn points, quests, sounds, prop states, flags, variables, entity names and
  script functions), a parameter hint for the current call, auto-indent, closing brackets and
  quotes, Ctrl+click to jump to a function.
- **Script check**: unknown ids in script calls (e.g. `give_item("potoin")`) are listed under
  *Problems* and underlined in the code.
- **Renames update scripts**: renaming an item, map or sound also rewrites the matching script
  calls (backups as `<file>.rhai.bak`).
- **Patrol routes** are drawn and edited on the map (click to add, drag to move, right-click to
  remove waypoints).
- **Speaker dropdown** in *Dialog* / *Choice* actions with `{self}`, `{player}`, the characters
  on the map and speakers already used — names can still be typed by hand.
- **Trigger lists only offer events that can happen** for their owner (e.g. map triggers:
  *Map enter* and *Custom event*). Older triggers with an impossible event are marked ⚠ with a
  one-click fix.
- Creator looks and character models can be picked from the asset library.

### Example project
- The player creates a character (six looks); NPCs address the player by name and sex.
- A town guard patrols the village road and stops once the shrine is lit.

### Development
- Branching concept in AGENTS.md (feature → develop → release → master) and CLAUDE.md with
  instructions for Claude Code sessions.

## 0.0.3 — 2026-11-03

- **Trading**: merchants (stock, quantities and prices per character definition or placed
  character, currency, sell rate), item values, trade window, *Open shop* action and
  `open_shop()`; merchant stock is saved.
- **Character models**: choose a look from the project or the asset library for a character
  definition or a single placed NPC.
- **Quests**: Database → Quests, *Quest* action and condition, quest script API, quest journal on
  J (attack is X now).
- Example: Tilda's shop (female merchant, counter, sign) and a second quest *Pest Control*; NPCs
  can be talked to across counters.
- Closing the game window asks whether to save first.
- Editor: the Scripts tab lists functions per file and jumps to them, opens the first script and
  saves when switching files.

## 0.0.2 — 2026-11-03

- Larger starter library: desert, mountains, city and dungeon tilesets, more props, male and
  female variants of every humanoid character.
- Database: visual sprite chooser, embedded sprite-sheet pixel editor, create and edit art for
  items, props and characters.
- Maps: Ctrl+M quick switcher, Ctrl+PgUp / PgDn cycling, a camera per map, double-click a portal
  to jump to its target.
- Two-way *map transition* zones drawn with the Transition tool (T), linked across both maps.
- Play-tests warn when `rust2d-game` was built from a different engine.

## 0.0.1 — 2026-11-03

First version: a small 2D engine for top-down RPGs on Linux, written in Rust (macroquad + egui).

- Engine: chunked tile maps up to 1024×1024 (32 px tiles); items, props (with named states),
  characters, tilesets, sprite sheets and sounds; data-driven triggers and actions plus Rhai
  scripting; real-time melee and ranged combat, inventory, equipment, containers, key locks,
  quick bar, save games, title screen and pause menu; asset library and `.r2dpack` packages;
  standalone release bundles; conversion of older 16 px projects.
- Game: `rust2d-game` runs a project or a released bundle.
- Editor: `rust2d-editor` for maps, entities, zones, transitions and definitions, with an asset
  library, pixel editor, new-asset wizard and game export.
- Example project: a short quest with generated art, sounds and music.
