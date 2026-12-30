# 21. Field reference

Every field of every kind of definition, of a placed thing, a zone, a map's settings and the game's settings, as the editor's forms show them: its label, the section of the form it is in, what it holds (with its unit) and what it is for. The other chapters tell how the fields work together; this one is the list to look a field up in.

This chapter is made from the editor's field schema, the same one the forms, *Find a setting* and the AI agents' `fields` tool read: a test fails when the two differ (`RUSTPG_BLESS=1 cargo test -p rustpg-editor-core reference_chapter` writes it again).

*(advanced)* fields show with *Show all fields*.

## Definitions

### 3D models

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Basics | a text |  |
| **Name** `name` | Basics | a text |  |
| **File** `file` | Basics | a file of the project | The model file (models/hero.glb). |
| **Shared texture** `texture` | Basics | a file of the project | A picture of the project (PNG or JPEG, models/textures/…) drawn on the model in place of the texture its file names: models painted alike (an outfit in each build of a body) share one picture instead of each file carrying a copy. Empty: the texture in the model's file. |
| **Height** `height` | Basics | a number in px | Standing height in world pixels (a person: 40, two tiles is 64). Default: 40.0. |
| **Stand** `stand` | Basics | a number | The standing figure's height in the model's own units when its file holds only a piece of the figure (a body whose clothes are pieces); 0 = the mesh's own height. |
| **More animation files** `clip_files` | Animations | a list of texts | More .glb files whose clips the model plays (Meshy writes animations as separate files). |
| **Animations from other models** `shared_clips` | Animations | a list of texts | Clip files rigged on another model (same bone names): they are fitted to this model's bones when it loads (Model::add_clips_retargeted), so one file serves many models. |
| **Clips** `clips` | Animations | a list of ClipMap | Animation name ("walk", "idle", "attack", "hurt", "sit", "fish"...) -> clip. |
| **Rig** `rig` | Animations | a RigFit or null | An unrigged model (an animal, a monster) animated by a rig template: another model's skeleton fitted to it, and that model's clips. |
| **Features** `features` | Colours | a list of ColorFeature | Colour features of its texture (as a figure sheet's). |
| **Offered in the character creator** `playable` | Character creator | true or false | Offered by the character creator; to female players. |
| **Offered as female** `female` | Character creator | true or false |  |
| **Part** `part` | Pieces | a ModelPart or null | A piece of other models (hair, an outfit, a helmet), drawn on a body with the body's pose. |
| **Parts** `parts` | Pieces | a list of ids of models | A body's own pieces (model ids): what it wears unless a look or its equipment says otherwise. |
| **Cloth that swings** `sway` | Pieces | a Sway or null | Cloth that swings, on a piece worn by figures: a long skirt or a cloak (a sheet of cloth), hair, a beard, a tail (chains of bones). The clip doesn't pose it: it moves each frame as the figure walks, turns and stops, pulled by gravity and kept out of the body by its colliders. What of the piece is cloth, its model says by bones named Sway…, or this says by the bone it hangs from. None: everything stays as it was built. |
| **Build: bone scales** `bone_scales` | Build and hands | a list of BoneScale | A build of the body by its bones: each listed bone's flesh made wider or narrower across the bone, the joints where they were (so every clip fits as it is). A slim or a sturdy build is then a model of its own on the same file. The pieces worn on it (outfits, cloaks) follow. |
| **Where the hands hold** `grip` | Build and hands | 2 numbers or null | Where the hands hold things, in parts of the standing height: how far past the wrist along the forearm's line, then how far toward the palm (a closed fist's hole lies in front of the palm). None: 0.041 along the forearm, on its line. |
| **Size of held things** `held_scale` | Build and hands | a number in x, 0.2 to 3 | How big what its hands hold is drawn, against the item's own length (items are sized for a grown human): less for small folk (a halfling's or a gnome's sword 0.7 of a human's), 1 for most. Weapons at the hip and a backpack follow it too. Default: 1.0. |

### Achievements

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Basics | a text |  |
| **Name** `name` | Basics | a text |  |
| **Description** `description` | Basics | a text |  |
| **Icon** `icon` | Basics | a file of the project | Its icon: a picture file of the project (up to 64 x 64 pixels; the default place is icons/achievements/<id>.png). Empty: a plain stand-in is shown. |
| **Hidden** `hidden` | Basics | true or false | Shown as "???" until unlocked (secrets). Default: false. |
| **Conditions** `conditions` | Unlocked when | a list of Condition | Unlocked as soon as all of them hold (checked twice a second while playing). Empty = only the *Unlock achievement* action / unlock_achievement(id) unlocks it. |

### Animations

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Basics | a text |  |
| **Name** `name` | Basics | a text | Name shown in the editor. |
| **Cels** `cels` | Parts | a list of Cel |  |
| **Emitters** `emitters` | Parts | a list of Emitter |  |
| **Flashes** `flashes` | Parts | a list of AnimFlash |  |
| **Sounds** `sounds` | Parts | a list of AnimSound |  |

### Backgrounds

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Basics | a text |  |
| **Name** `name` | Basics | a text |  |
| **Description** `description` | Basics | a text |  |
| **Ability scores it raises** `ability_scores` | Gives | a list of Ability | The three ability scores it raises: the player gives one +2 and another +1, or +1 to each of the three (never above 20). Empty: none. |
| **Origin feat** `feat` | Gives | the id of a feat | The Origin feat it gives (a feat's id; "" = none). |
| **Chosen with the feat** `feat_picks` | Gives | a list of texts | What is chosen with the feat already: Magic Initiate's spell list (list:cleric). |
| **Proficiencies** `proficiencies` | Gives | a list of texts | Proficiency ids the hero gets: its two skills (insight) and its tool (thieves-tools). |
| **Languages to choose** `language_choices` | Gives | a whole number, 0 to 5 | How many languages of their choice it adds to those every hero chooses (the SRD's backgrounds: none). |
| **Equipment** `equipment` | Gives | a list of ItemStack | Items the hero starts with. |
| **Or gold instead (gp)** `gold` | Gives | a whole number in gp, 0 to 1000 | Gold pieces the hero may take instead of the equipment (the SRD's backgrounds: 50; 0 = no such choice). |

### Building styles

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Basics | a text |  |
| **Name** `name` | Basics | a text |  |
| **Description** `description` | Basics | a text | What it looks like, for whoever chooses it. |
| **How uneven** `uneven` | Basics | a number, 0 to 2 | How uneven walls and roofs are: 0 = straight, 1 = as an old house (walls bulge, edges wave, ridges sag). A building can say its own. Default: 1.0. |
| **Lean** `lean` | Basics | a number in x, 0 to 3 | How far the walls lean, times the usual (0 = upright). Default: 1.0. |
| **Walls draw in upwards** `batter` | Basics | a number, 0 to 0.5 | How much the walls draw in from the foot to the eaves, as a share of the width (0.06 = a heavy, sloping wall). |
| **Round roofs bend over** `bend` | Basics | a number, 0 to 1.5 | How far a round tower's roof draws in and bends over at its tip (0 = a plain cone, 1 = a crooked hat). |
| **Walls** `walls` | Walls and roof | a list of TextureRef | Pictures for the walls: each building shows one of them in place of its own. Empty = the building's own. |
| **Upper walls and gables** `upper_walls` | Walls and roof | a list of TextureRef | Pictures for the upper storey and the gables, one for each building. Empty = as below. |
| **Roofs** `roofs` | Walls and roof | a list of TextureRef | Pictures for the roofs: each building that names no roof picture of its own shows one of them. A building that names one keeps it (a red roof, a chapel's slate, thatch). |
| **Where the plaster fell** `patches` | Walls and roof | a list of TextureRef | Pictures of a wall laid bare where the plaster fell (see-through round the edge); a building shows one of them. |
| **Weathered** `stains` | Walls and roof | a number, 0 to 1 | How weathered it is: damp at the foot, dark under the eaves, streaks under the windows, moss on the roof (0 to 1). Default: 0.6. |
| **Upper storey begins at** `storey_from` | Upper storey and timbers | a number in px | Where the upper storey begins (0 = none). Only on buildings high enough for one above it. |
| **Upper storey stands out** `storey_out` | Upper storey and timbers | a number in px, 0 to 16 | How far the upper storey stands out over the lower one, on beams. |
| **Timber frame** `frame` | Upper storey and timbers | one of None, Upper, Whole | Where a frame of timber is built onto the walls. |
| **Timbers' picture** `timber` | Upper storey and timbers | a TextureRef | The timbers' picture (its grain running across it). |
| **Sills', lintels' and brackets' picture** `trim` | Upper storey and timbers | a TextureRef | The picture of sills, lintels, rafters and brackets (the timbers' when empty). |
| **Rafters' ends show** `rafters` | Upper storey and timbers | true or false | Whether the rafters' ends show under the eaves. |
| **Stones' picture** `stone` | Stones | a TextureRef | The picture of single stones: along the foot, at the corners, in buttresses and chimneys. |
| **Stones along the foot** `foot_stones` | Stones | a number, 0 to 1 | How many rough stones stand along the foot of the walls and out of the plaster (0 = none, 1 = many). |
| **Large stones at the corners** `corner_stones` | Stones | true or false | Whether the corners are of larger stones, long and short in turn. |
| **Buttresses** `buttresses` | Stones | a number, 0 to 1 | How many of the buildings have buttresses: 0 = none, 1 = every one. |
| **Crooked stone chimneys' height** `chimneys` | Stones | a number in x, 0 to 6 | How far crooked chimneys of rough stone rise, times what the building says (0 = the building's own plain ones). |
| **Ivy picture** `ivy_picture` | Built onto it | a TextureRef | A tuft of ivy (see-through round it), what climbs the walls is made of. |
| **Ivy** `ivy` | Built onto it | a number, 0 to 1 | How many of the buildings have ivy: 0 = none, 1 = every one. |
| **Openings that get a frame** `framed` | Built onto it | a list of TextureRef | Pictures of doors and windows drawn without a frame: these get a sill, a lintel and shutters. |
| **Shutters' boards** `shutters` | Built onto it | a list of TextureRef | Pictures of the boards the shutters are made of; a building's are all of one. Empty = no shutters. |
| **Window of dormers, turrets and bays** `window` | Built onto it | a TextureRef | The window in dormers, turrets and bay windows. |
| **A dormer for every** `dormers` | Built onto it | a number in px | A dormer window in the roof for every so many pixels of its length (0 = none). |
| **Turrets** `turrets` | Built onto it | a number, 0 to 1 | How many of the buildings wide enough have a small turret at a corner: 0 = none, 1 = every one. |
| **Bay windows** `bay_windows` | Built onto it | a number, 0 to 1 | How many of the buildings have one of their windows standing out of the wall as a bay: 0 = none, 1 = every one. |
| **Porches over doors** `porches` | Built onto it | a number, 0 to 1 | How many of the buildings have a small roof on brackets over the door: 0 = none, 1 = every one. |

### Characters

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Basics | a text |  |
| **Name** `name` | Basics | a text |  |
| **Race** `race` | Basics | the id of a race | Its race (races::RaceDef; "" = none): for conditions, scripts and factions. |
| **Sex** `sex` | Basics | one of Male, Female or null | Its sex (0.44), for the texts that address it when it speaks for the party ({speaker:sir\|madam}) and the *Player sex* condition read for it. Empty = by its look: female when its model is a female body (a race's female bodies, a model marked female), else male. |
| **Faction** `faction` | Basics | a faction name | Its faction (ProjectConfig::factions; "" = its race's). |
| **Walking speed outside fights** `speed` | Basics | a number in px/s | How fast it walks about outside fights, in world pixels per second (a tile is 32; fights move it by its stat block's speed in feet). Default: 120.0. |
| **Behavior** `behavior` | Basics | one of Static, Wander {…}, Chase {…} | Default: "Static". |
| **Takes part in fights** `combatant` | Basics | true or false | It takes part in fights: it has hit points (its stat block's), can be hurt and attacks. Off: a bystander nothing harms (animals, children). The player's character: off = the game has no fights (no hit points, no attacks). Default: false. |
| **When it turns hostile** `nerve` | Basics | one of Fights, Flees, FleesWhenHurt | What it does when it turns hostile to the party: it fights, it runs off the map, or it fights until it is hurt and then runs. (It needs hit points for that: *Takes part in fights*.) |
| **Cannot die** `cannot_die` | Basics | true or false | Nothing kills it and nobody knocks it out (someone the story needs): whatever would drop it to 0 hit points or kill it outright (a hit, *Power Word Kill*, a deadly chasm, six levels of exhaustion, *Defeat all enemies*) leaves it on 1 hit point, and its *Would have died* events run: they say what happens then (*Send home*, a line, a flag). Since 0.46. |
| **Hostile** `hostile` | Basics | true or false | Hostile to the player (with factions: also by its faction's attitude): it attacks the hero on sight. Default: false. |
| **Description** `description` | Basics | a text | What the bestiary says about it (shown once the player has defeated one). |
| **Hitbox** `hitbox` | Look | 2 numbers in px | Default: [24.0,16.0]. |
| **Light** `light` | Look | a LightSpec or null | A light the character carries (placed instances can override it). |
| **Appearance** `appearance` | Look | an Appearance | The model: body, skin, hair (dressed by equipment). |
| **Portrait** `portrait` | Look | a file of the project | A drawn portrait for dialogs and the HUD: a picture file of the project (64 x 64 pixels at most; the default place is icons/portraits/<id>.png). Empty = the head and shoulders of its model. |
| **Moods** `moods` | Look | named entries of a text | Portraits for moods ("worried", "angry", ...), shown while a dialog sets that mood: picture files (icons/portraits/<id>_<mood>.png). |
| **Stat block** `stats` | Rules | a StatBlock or null | Its SRD stat block (abilities, armor class, hit points, attacks, challenge, experience; None = none): fights use it; scripts read it. A combatant needs one (without it, it fights as the SRD's commoner, and the project check says so). The player's character with the character creator off: at a new game its ability scores (final), hit points (the starting maximum), speed, darkvision and senses, proficiencies, languages and defenses are the hero's; its armor class, attacks, challenge, actions and spellcasting are not used (gear and class decide). |
| **Class** `class` | Rules | a HeroClass or null | A party member's class (with its subclass and choices): as a companion it levels with the hero and fights with its class features (None = none, its stat block alone). The choices cantrips and spells name the spells it starts with: a party member gets them when it joins (cantrips and a wizard's spellbook known, the spells of a class that prepares them prepared; one its class can't have at its level is left out). The player's character with the character creator off: the hero's class at a new game (cantrips and spells are spells it knows). Anyone else (a bandit rogue, a hostile cleric) fights with the class's features beside its stat block, whose armor class, hit points, attacks and saving throws stay as they are: its class actions with their uses anew in each fight, Extra Attack, Sneak Attack, and a caster's cantrips and spells with the slots of its level when the stat block has no spellcasting. An encounter's difficulty counts the class. |
| **Level** `level` | Rules | a whole number, 0 to 20 | The level it joins at (with a class; 0 = 1), and the level of its class while it is in no party; the player's character's with the character creator off: the hero's level at a new game. |
| **Body weight** `weight` | Rules | a number in lb | What its body weighs in pounds when someone carries it (a party member who died); 0 = by its stat block's size: Tiny 8, Small 60, Medium 150, Large 500, Huge 4,000, Gargantuan 20,000. |
| **Shop** `shop` | Gear | a ShopSpec or null | Makes the character a merchant (placed instances can override it). |
| **Loot** `loot` | Gear | a list of LootEntry | What the character can drop when defeated (placed instances and spawners can override it). |
| **Equipment** `equipment` | Gear | an Equipment | What the character wears and holds (players: what a new game starts with). |
| **Inventory** `inventory` | Gear | a list of ItemStack | What the character carries (dropped when it is defeated; players: start inventory). |
| **Gear can't be changed** `gear_locked` | Gear | true or false | As a companion it can't be given gear (a wolf, a slime); it still carries items. |
| **Triggers** `triggers` | Events | a list of Trigger |  |

### Classes

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Basics | a text |  |
| **Name** `name` | Basics | a text |  |
| **Description** `description` | Basics | a text |  |
| **Hit die** `hit_die` | Basics | a whole number | The hit die's sides (6, 8, 10, 12). Default: 0. |
| **Ability order** `ability_order` | Basics | a list of texts | The abilities in the order the creator places the standard array (15, 14, 13, 12, 10, 8) for the class (0.32: str, con, dex…); missing ones follow in the usual order. |
| **Suggested build** `build` | Basics | a build name | The build the character creator starts a hero of this class on (strong: a fighter's broad shoulders): the body of the chosen race and sex whose id ends in _strong (hero_strong, dwarf_f_strong). Only a suggestion: the player may choose another body, and a race without a body of that build keeps its first. "" = none (the race's first body). |
| **Saves** `saves` | Training | a list of texts | Saving throws it is proficient in (str, con). |
| **Proficiencies** `proficiencies` | Training | a list of texts | Armor, weapon and tool proficiencies (light-armor, simple-weapons, thieves-tools). |
| **Skill choices** `skill_choices` | Training | a whole number | How many skills of skill_options the character picks. Default: 0. |
| **Skill options** `skill_options` | Training | a list of texts |  |
| **Prerequisites (ability, score)** `multiclass` | Multiclassing | a list of 2 numbers | Multiclassing's prerequisites (SRD 5.2.1: 13 in the class's primary ability): an ability and the score it needs. A character takes a level in another class only when it meets the prerequisites of its classes and of the new one. |
| **One of them is enough** `multiclass_any` | Multiclassing | true or false | One of the prerequisites is enough (the fighter's Strength or Dexterity 13) instead of all. |
| **Proficiencies a later class gives** `multiclass_proficiencies` | Multiclassing | a list of texts | The proficiencies a character gains with its first level of this class when it is not its first class (SRD 5.2.1, *As a Multiclass Character*: martial-weapons, light-armor, shields); no saving throws. |
| **Skills a later class gives** `multiclass_skills` | Multiclassing | a whole number, 0 to 18 | How many skills of skill_options a character taking this class later picks (the bard's, ranger's and rogue's one). |
| **Equipment** `equipment` | Starting gear | a list of ItemStack | Starting equipment (the library's items for the SRD's). |
| **Starting gold** `starting_gold` | Starting gear | a text | The gold a new hero of the class starts with instead of its equipment (the SRD 5.2.1's option B: 75 gold pieces; dice and a multiplier such as 5d4x10 give their average): the creator's starter store spends it, its cart filled with equipment (option A) to begin with; "" = the equipment, no store. |
| **Equipment gold** `equipment_gold` | Starting gear | a whole number | Gold pieces that come with the equipment (the SRD 5.2.1's option A: a wizard's 5 GP). Only needed where the equipment is worth more than the starting gold: else what the starter store leaves of the starting gold is the same. |
| **Levels** `levels` | Levels | a list of ClassLevel | Levels 1 to 20 (index 0 = level 1). |
| **Features** `features` | Levels | a list of ClassFeature | Every feature of the class and its subclasses (and their options, such as the fighting styles), by id. |
| **Spellcasting** `spellcasting` | Levels | a Spellcasting or null | How it casts spells (None = it doesn't); its slots, cantrips and prepared spells are the level's numbers (spellcasting.spell_slots_level_1, spellcasting.cantrips_known, spellcasting.prepared_spells). |
| **Subclass level** `subclass_level` | Subclasses | a whole number | The level the subclass is chosen at, and what the class calls it ("Primal Path"). Default: 0. |
| **Subclass title** `subclass_title` | Subclasses | a text |  |
| **Subclasses** `subclasses` | Subclasses | a list of SubclassDef |  |

### Common events

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Basics | a text |  |
| **Name** `name` | Basics | a text | Name shown in the editor. |
| **Trigger** `trigger` | Basics | one of Call, Parallel {…}, Autorun {…} | When a common event runs by itself. Default: "Call". |
| **Actions** `actions` | Actions | a list of Action |  |

### Contagions

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Basics | a text |  |
| **Name** `name` | Basics | a text |  |
| **Description** `description` | Basics | a text |  |
| **Save** `save` | Catching it | one of Str, Dex, Con, Int, Wis, Cha | The saving throw against catching it and of its course (DC 0 = none: it is caught). Default: "Con". |
| **Difficulty (DC)** `dc` | Catching it | a whole number in DC, 0 to 99 | Default: 11. |
| **Onset** `onset` | Catching it | a text | Dice of hours (or days) until its effects show ("" = at once). |
| **Onset days** `onset_days` | Catching it | true or false |  |
| **Exhaustion** `exhaustion` | While sick | a whole number | Exhaustion levels when its effects show. |
| **Keeps exhaustion** `keeps_exhaustion` | While sick | true or false | Long rests don't take its exhaustion away (only its course or its end). |
| **No natural healing** `no_natural_healing` | While sick | true or false | No hit points from long rests or hit dice (only magic heals). |
| **No rest healing** `no_rest_healing` | While sick | true or false | No hit points from long rests. |
| **Half hit dice** `half_hit_dice` | While sick | true or false | Half the hit points from hit dice. |
| **Max hp loss** `max_hp_loss` | While sick | a text | The hit point maximum drops by these dice every 24 hours ("" = never); at 0 the creature dies. |
| **Condition** `condition` | While sick | one of Blinded, Charmed, Deafened, Frightened, Grappled, Incapacitated, Invisible, Paralyzed, Petrified, Poisoned, Prone, Restrained, Stunned, Unconscious, Any, Exhaustion or null | A condition until it ends (Sight Rot: blinded). |
| **Magic that ends its condition ends it** `ends_with_condition` | While sick | true or false | Magic that ends its condition ends the contagion too (Sight Rot: Heal, Lesser Restoration). |
| **When hurt** `when_hurt` | While sick | a WhenHurt or null |  |
| **Course** `course` | Fighting it off | one of None, Exhaustion, Successes {…} | How a contagion is fought off: a saving throw after each long rest (or daily at dawn: *Saves daily at dawn*). Default: "None". |
| **Saves daily at dawn (not after long rests)** `at_dawn` | Fighting it off | true or false | Its saves come daily at dawn (6:00) instead of after each long rest (Sewer Plague). |
| **Immune afterwards (days)** `immunity_days` | Fighting it off | a whole number in days | Days the creature can't catch it again once it ended (Cackle Fever: 365; 0 = none). |

### Cut-scenes

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Basics | a text |  |
| **Name** `name` | Basics | a text | Name shown in the editor. |
| **Map** `map` | Basics | the id of a map | The map it is made for: the editor previews it there (the game plays it wherever it is called). |
| **Tracks** `tracks` | Timeline | a list of CutsceneTrack |  |

### Feats

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Basics | a text |  |
| **Name** `name` | Basics | a text |  |
| **Category** `category` | Basics | one of Origin, General, FightingStyle, EpicBoon | Origin, General, Fighting Style or Epic Boon: where it can be taken. Default: "General". |
| **Description** `description` | Basics | a text | What it does, as the player reads it when choosing. |
| **Text only (not played out)** `text_only` | Basics | true or false | Only told: the game doesn't play it out. The player's windows say so before its description (the level-up window, the creator, the character sheet). |
| **Icon** `icon` | Basics | a file of the project | Its icon: a picture file of the project (icons/feats/<id>.png). |
| **Prerequisite** `prerequisite` | Who can take it | a Prerequisite | What a character needs to take it. |
| **Can be taken more than once** `repeatable` | Who can take it | true or false | It can be taken more than once (Ability Score Improvement, Skilled). Default: false. |
| **Ability score increase** `ability_increase` | What it gives | an AbilityIncrease | The ability score increase it gives. |
| **Skills or tools to choose** `proficiencies` | What it gives | a whole number, 0 to 10 | Skills or tools of the player's choice it makes them proficient in (Skilled: 3). |
| **Spells it teaches** `spells` | What it gives | a FeatSpells | The spells it teaches (Magic Initiate). |
| **Effects** `effects` | What it gives | a list of FeatureEffect | What it does in play: the effects class features use (a fighting style, a sense, a bonus). |

### Fonts

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Font | a text |  |
| **Name** `name` | Font | a text | Name shown in the editor. |
| **File** `file` | Font | a file of the project | TTF / OTF file, relative to the project root (fonts/…). |
| **Pixel** `pixel` | Font | a whole number | The pixel size a pixel font is drawn for (its glyphs sit on that grid): drawn sizes snap to whole multiples of it, so it stays crisp. 0 = a smooth font, drawn at any size. |
| **Scale** `scale` | Font | a number | Size against the built-in font: 1 = text asked for at 20 px is drawn at 20 px (before snapping); fonts that look small at the same size take more. Default: 1.0. |
| **Line offset** `offset_y` | Font | a number | Moves the text down (+) or up (-) by this part of the drawn size, for fonts whose baseline sits differently from the built-in font's. |
| **License** `license` | Licence | a file of the project | The font's licence text (a file under fonts/), exported with the font. |
| **Credit** `credit` | Licence | a text | Who made it ("monogram by datagoblin, CC0"). |

### Gods

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Basics | a text |  |
| **Name** `name` | Basics | a text |  |
| **Title** `title` | Basics | a text | What the god is called besides its name, as worshippers say it ("the Hearthmother", "Lord of the Long Road"). |
| **Description** `description` | Basics | a text | Who the god is, what its faith asks: what players read when choosing. |
| **Pantheon** `pantheon` | Basics | a text | The pantheon it belongs to (a name: gods with the same one are a pantheon; "" = none). The creator lists a project's gods pantheon by pantheon. |
| **Alignment** `alignment` | Faith | one of Unaligned, LawfulGood, NeutralGood, ChaoticGood, LawfulNeutral, Neutral, ChaoticNeutral, LawfulEvil, NeutralEvil, ChaoticEvil | The god's alignment. It restricts nobody: a temple's priest may still remark on a hero whose own differs (the condition *Alignment is…*, god_alignment() in scripts). |
| **Domains it stands for** `domains` | Faith | a text | The domains the god stands for, as words ("Light, Hearth, Healing"): they describe the god only (no rule follows from them). |
| **Holy symbol** `icon` | Faith | a file of the project | Its holy symbol: a picture file of the project (up to 64 x 64 pixels; the default place is icons/gods/<id>.png). Empty: a plain stand-in is shown. |

### Items

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Basics | a text |  |
| **Name** `name` | Basics | a text |  |
| **Description** `description` | Basics | a text |  |
| **Icon** `icon` | Basics | a file of the project | Its icon: a picture file of the project (up to 64 x 64 pixels; the default place is icons/items/<id>.png). Empty: a plain stand-in is shown. |
| **Stack size** `max_stack` | Basics | a whole number | How many fit in one inventory slot. Default: 99. |
| **Value** `value` | Basics | a whole number | Base trade value (merchants without their own price use it; 0 = worthless). Default: 0. |
| **Quest item** `quest` | Basics | true or false | A quest item: left behind on the ground (in a corpse that went) it stays until taken, where other loot goes a day later (the project's *Loot on the ground lasts*). |
| **Consumable** `consumable` | Using it | true or false | Removed from the inventory when used (only if an on_use trigger ran). Default: false. |
| **When used** `on_use` | Using it | a list of Trigger | Triggers (event UseItem) run when the item is used without a target. |
| **Teaches** `teaches` | Using it | the id of a spell | Using the item teaches this spell (scrolls, spell books); "" = none. |
| **Used on** `use_on` | Using it | one of Player, Ally, Choose | Whom a healing item (its *on use* heals) is used on: the player, a companion, or a choice between them while companions are around. |
| **Food** `food` | Using it | true or false | Food: its *on use* healing gets the player's *Food* skill bonus. |
| **Animation when used** `use_anim` | Using it | the id of an animation | An animation (defs/animations.ron) played on whoever uses it ("" = none). |
| **Uses** `uses` | Using it | a whole number | Uses of a plain item (a healer's kit's 10), counted like a magic item's charges (ItemStack::spent); 0 = none. |
| **Weapon** `weapon` | Equipment | a Weapon or null | Using a weapon item from the inventory equips it. |
| **Armor** `armor` | Equipment | an Armor or null | Helmet / body armor (equipped like weapons). |
| **Light** `light` | Equipment | a LightSpec or null | Gives light while equipped (e.g. a lantern in the left hand) or lying on the ground. |
| **Shown as** `wear` | Equipment | a style name | The piece style a 3D model character shows while it wears the item (an armour, a helmet, a cloak: ModelPart::style); "" = nothing changes on the figure. |
| **Tool** `tool` | Equipment | a tool name | What kind of tool it is ("fishing rod", "pickaxe", …; "" = no tool): tools go into the Tool slot and are what activities ask for (a fishing spot needs a fishing rod). |
| **Extra bag slots** `bag_slots` | Equipment | a whole number in slots | A backpack (armor in the Back slot): this many more inventory slots while the player wears it. |
| **3D model in the hand** `model` | In the hand | an ItemModel or null | Its 3D model, shown in a character's hand (an item without one is held but not shown). |
| **Animations** `anims` | In the hand | an ItemAnims | The animations a character plays with it in hand (weapons, shields): names that models map to clips. Empty ones are estimated from the weapon (ItemAnims::estimate). |
| **SRD name** `srd` | Rules | a text | The SRD equipment it is (longsword, thieves-tools, chain-mail): proficiency by name, the tools rules; "" = none. |
| **Cost (copper)** `cost_cp` | Rules | a whole number in cp | Its cost in copper pieces (the SRD's; 0 = its value in the shop's currency). |
| **Weight** `weight` | Rules | a number in lb | Its weight in pounds (what the hero carries counts against their carrying capacity). |
| **Coin value (copper)** `coin_cp` | Rules | a whole number in cp | Money: what one is worth in copper pieces (cp 1, sp 10, ep 50, gp 100, pp 1000); 0 = not money. |
| **Magic** `magic` | Rules | a MagicItem or null | A magic item: rarity, attunement, its +N bonus, effects, charges, spells. |
| **Silvered** `silvered` | Rules | true or false | A silvered weapon or ammunition: gets through resistances "from nonmagical attacks that aren't silvered" (a werewolf's). |
| **Poison** `poison` | Rules | a PoisonDef or null | A poison (the SRD's): injury and contact ones coat the weapon in hand when used, ingested and inhaled ones are given by *Expose to poison*. |
| **Crop** `crop` | Farming and homes | a Crop or null | A seed: what grows from it on a farm plot (PropDef::plot). |
| **Furniture** `furniture` | Farming and homes | the id of a prop | Furniture: using the item in a home of the player's (WorldState.maps.homes) places this prop on the free tile in front; picking the prop up gives the item back. "" = not furniture. |

### Materials

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Basics | a text |  |
| **Name** `name` | Basics | a text |  |
| **Texture** `texture` | Basics | a file of the project | Seamless picture repeated over the ground (path relative to the project; width and height up to 1024 px, sizes in steps of 8). |
| **Texture pixels per world pixel** `texels` | Basics | a number in per px, 0.25 to 8 | How many of the texture's pixels make one world pixel along a side (1 = a 128 px texture covers four tiles; the new look's painted ground has 4: a 1024 px texture over eight). Default: 1.0. |
| **Priority** `priority` | Basics | a whole number | Where two materials meet, the higher one is drawn over the lower one. Default: 50. |
| **On the map** `map_kind` | Basics | one of Auto, Plain, Water, Road, Paving, Field, Floor, Rug, Sand, Rock, Void, Bridge | How the ground is drawn on a map drawn in ink (the map screen and the minimap, when the UI skin has a map look): water with wave lines, a road between two lines, paving dotted… *Auto* guesses from the material: water that moves, ground that is a hole or a wall (nothing drawn), a floor laid along the cells; everything else is plain paper. |
| **Second texture** `second_texture` | Variety | a file of the project | A second seamless picture mixed into the first in soft patches that wander over the ground (dry grass among green, damp sand among dry), so a large area doesn't show the first picture's repeat. It covers as much ground as one repeat of the first picture (a smaller file is drawn coarser). Empty = none. |
| **Patch size** `patch_size` | Variety | a number in tiles, 0.5 to 60 | How large the second picture's patches are: about one patch and one gap across this many tiles. Default: 8.0. |
| **Second texture's share** `second_share` | Variety | a number, 0 to 1 | How much of the ground the second picture takes: 0 = none, 0.5 = about half of it, in patches, 1 = all of it. Default: 0.5. |
| **Detail picture** `detail` | Variety | a file of the project | A grey picture laid over the ground very large and multiplied in: mid grey changes nothing, lighter parts brighten the ground and darker ones darken it. Slow changes of light and dark that hide the repeat (a soft, cloudy picture that joins itself at its edges). Empty = none. |
| **Detail size** `detail_size` | Variety | a number in tiles, 1 to 255 | How many tiles the detail picture covers along its side. Default: 16.0. |
| **Edge** `edge` | Edges | one of Soft, Straight, Round | How a material's edge meets the materials under it. Default: "Soft". |
| **Edge noise** `edge_noise` | Edges | a number in px, 0 to 4 | How ragged the edge is: how far noise moves it, in pixels (0..4). Default: 3.0. |
| **Rim** `rim` | Edges | a Rim or null | A fringe outside the edge. |
| **Shore fade** `shore` | Edges | a Shore or null | A colour the material turns toward near its border with other ground, fading out into the open (shallows: water lighter and greener toward the land, deep in the middle). Not drawn over the rim, which stays a thin band outside the edge. |
| **Lies over its neighbours** `lies_over` | Edges | true or false | Lies over the ground beside it (a deck, a pier, a bridge): the shore fades of the materials round it go on under it as if it weren't there, so water stays deep along a pier. |
| **Walk** `walk` | Walking | one of Walk, Solid, Low | What a material does to things moving over it. Default: "Walk". |
| **Step** `step` | Walking | the id of a sound | Footstep sound (sound id; "" = the tiles' or none). |
| **Difficult** `difficult` | Walking | true or false | Difficult terrain in fights: a step onto it costs double movement (mud, deep snow, shallow water, rubble). |
| **Scroll** `scroll` | Movement | 2 numbers in px/s | The texture drifts this many pixels per second (flowing water). |
| **Frames** `frames` | Movement | a whole number | Animation frames: the texture is this many frames side by side (1 = a still picture). Default: 1. |
| **Frames per second** `fps` | Movement | a number in per s | Animation frames shown per second (0 = the first frame only). |
| **Drawn as water** `water` | Water | a WaterLook or null | Drawn as water: depth, reflection and a free flow (see its fields). Its texture, frames, drift and shore fade are then not used for the look. |
| **Chasm depth** `depth` | Chasm | a number in px, 0 to 4096 | How deep the ground falls away where this material is painted, in world pixels (a tile is 32 px, 5 ft): above 0 it is a chasm, a ravine or a pit. The ground is cut out along the painted edge, rock walls go down from it and the floor lies this deep. Nobody walks onto a chasm, whatever *Walk* says, but sight and shots cross it. Seen from the game's camera the floor of a narrow, deep chasm is never seen (only its far wall, fading into the dark); a shallow one (64 px or so) shows its floor. 0 = flat ground. |
| **Chasm floor** `floor` | Chasm | one of Dark, Lava, Water | What lies at the bottom of the chasm (only with a depth). |
| **A fall kills** `deadly` | Chasm | true or false | A fall into the chasm kills (a deep chasm); else it deals falling damage and the one who fell climbs out (a shallow ravine). |
| **Save DC to catch the edge** `fall_dc` | Chasm | a whole number in DC, 0 to 99 | The Dexterity saving throw's DC to catch the edge for one who would be moved into the chasm against their will and whose push has no DC of its own. Default: 12. |
| **Wall picture** `wall_texture` | Chasm | a file of the project | A seamless picture of rock for the chasm's walls: one repeat of it covers 256 world pixels (8 tiles) along the wall and as far down; the walls still darken with depth over it. Empty = the built-in rock. |

### Props

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Basics | a text |  |
| **Name** `name` | Basics | a text |  |
| **Picture on the map** `texture` | Basics | a TextureRef | The picture drawn on the map for the default state (named default_state): a frame of a texture. Only for a prop without a 3D model (a painted tree, a rug, a block's faces); a prop drawn as a model (PropDef::model, a building) names none. |
| **Picture** `picture` | Basics | a file of the project | A picture of the prop (a PNG of the project, at most 256 x 256 pixels; usually icons/props/<id>.png): what the editor's cards, pickers and the library show of it, and where a prop is shown as a picture and not on the map. Empty: the editor shows its own picture of the model (or of its texture). |
| **3D model** `model` | Basics | the id of a model | A 3D model (a ModelDef id) shown instead of the picture: rendered from the isometric angle like the figures and turned with the placed prop. Its origin is the middle of the footprint (the hitbox) on the ground. States can name their own (PropState::model). |
| **Solid** `solid` | Shape | true or false | Whether the default state blocks movement. Default: false. |
| **Hitbox** `hitbox` | Shape | 2 numbers in px | Collision / interaction box (w, h) in pixels, anchored bottom-center. Default: [24.0,16.0]. |
| **Low** `low` | Shape | true or false | A low prop (a barrel, a chair, a fence): when solid it stops walking but not shots or sight. Solid props that aren't low stop both (trees, statues, stalls). |
| **Flat** `flat` | Shape | true or false | Lies flat on the ground (a rug, a mat, a puddle): drawn under everyone like scenery on the ground instead of sorted by its feet, and placed as furniture by its picture. |
| **Snap** `snap` | Shape *(advanced)* | a whole number in px, 0 to 32 | Placed on a grid of this many pixels (16 or 32: wall pieces); 0 = anywhere. |
| **Block** `block` | Shape | a number in px | Drawn as a block this many world pixels high (walls, counters): its hitbox raised as a box with its picture on the faces, so a row of them is one wall; blocks in front of the hero are cut down to a stub (crate::render::iso::draw_block). 0 = drawn as its picture. |
| **Shadow** `shadow` | Shape | true or false | Whether it casts a shadow from the sun and has a soft contact shadow where it stands; off for a door in its wall, a window's glow and props that are only light. Default: true. |
| **Picture moved by** `picture_offset` | Shape | 2 numbers in px | Where its picture stands: pixels to the right and down from the prop's place (the middle of its hitbox's front edge). 0, 0 puts the middle of the picture's lower edge there; a picture whose foot is elsewhere (a leaning tree, room painted under a base, a sign hanging beside its post) is moved until it stands right. Pictures only: a 3D model stands on the middle of the hitbox. |
| **Counter** `counter` | Shape | true or false | A counter (a market stall): using it talks to whoever keeps it (stands in, behind or in front of it), from its front; its own triggers run only when nobody does ("No one is here."). Props that do nothing themselves act like this anyway. |
| **On the map** `map_symbol` | Shape | one of Auto, None, Tree, Conifer, Bush, Rock, Building, Wall, Fence, Furniture, Well, Sign, Landmark, Grave, Tower, Windmill, Campfire, Stall, Cave, Door, Bridge, Ship | What it is on a map drawn in ink (the map screen and the minimap, when the UI skin has a map look): a tree, a rock, a well… or nothing. *Auto* decides from the prop: a building, a door, a wall or fence piece, something cut with an axe (a tree) or mined (a rock), a bush, furniture; anything else is left off the map. |
| **Sways in the wind** `wind` | Shape | a number in px, 0 to 16 | Sways in the wind (a 3D model outdoors): how far its top moves to and fro, in world pixels (0 = it stands still; 2 to 4 for a tree, about 2 for reeds). The sway grows with the height above the ground, so the foot never moves; neighbours sway out of step. A state with a model of its own (a felled tree's stump) stands still, and nothing sways on a map lit *Indoors*. |
| **First state** `default_state` | States and events | a state name | Name of the default state (the one placed props start in). Default: "default". |
| **States** `states` | States and events | a list of PropState | Further states (e.g. "open", "destroyed"), each with its own model or texture. |
| **Triggers** `triggers` | States and events | a list of Trigger |  |
| **Container** `container` | Behaviour | a ContainerSpec or null | Default container for every placed instance (instances can override it). |
| **Lock** `lock` | Behaviour | a LockSpec or null | Default lock for every placed instance (instances can override it). |
| **Light** `light` | Behaviour | a LightSpec or null | Light of the default state (e.g. a lit lamp). |
| **Sitting / sleeping spot** `use_spot` | Behaviour | an UseSpot or null | Furniture: where and how a character uses it (sits, lies, stands at it). |
| **Work spot** `work_spot` | Behaviour | a WorkSpot or null | Work: where a character working at it stands (an activity's *At*: the smith at the anvil, the baker at the dough table), from its feet, and the way it faces; turned with the copy. None: the worker stays at its stop. |
| **Door** `door` | Behaviour | true or false | A door: E opens it (its "open" state) and closes it again (its first state); a lock keeps it shut until its key or a lockpick opens it, and with the key closing it locks it again. Characters walking their routes open unlocked doors (and locked ones they carry the key of) and close them behind them. |
| **Interactive when placed** `interactive` | Behaviour | true or false | A thing to use (a sign to read, a lever, a notice board): placed on a map it is an object there straight away, with a name to give and events of its own, instead of scenery that only stands there. Props with events, states, things in them, a lock or a spot to sit on are objects anyway. |
| **Lets in light** `window` | Behaviour | a number, 0 to 4 | A window: how much daylight it lets into a room on a map lit *Indoors* (0 = none, it is no window; 1 = a plain window, more for a large or clear one, less for small or coloured panes). By day the sun through it lies on the floor as the window's shape, moving with the hour and long and orange at dusk, and the room around it is lit; at night it lets in nothing. Which side is inside comes from the room it looks into (else from the way it faces). Its own light (of its states) is not used indoors. |
| **Difficult** `difficult` | Terrain | true or false | Difficult terrain where it stands (undergrowth, rubble): moving there costs double in fights (as scenery or a placed prop's tile). |
| **Obscures** `obscures` | Terrain | true or false | Lightly obscures where it stands (bushes, tall grass, reeds): fighters there are seen dimly and can hide. |
| **Climb** `climb` | Terrain | true or false | A ladder: the player climbs it (characters keep off), placed as scenery. |
| **Climbing difficulty (DC)** `climb_dc` | Terrain | a whole number in DC, 0 to 99 | A climbable wall or rope rather than a ladder: the Athletics DC to get onto it (0 = no check). A failed check finds no hold; a hero with a climb speed needs none. |
| **Gather** `gather` | Gathering and farming | a Gather or null | Gathering: hitting it with a tool gives items (ore veins, trees, bushes). |
| **Regrow** `regrow` | Gathering and farming | a Regrow or null | A state that changes back after some in-game time (a depleted vein refills). |
| **Plot** `plot` | Gathering and farming | true or false | A farm plot: seeds (items with a crop) are planted on it and grow over in-game time. |
| **Object** `object` | Rules | an ObjectStats or null | The SRD's object statistics: armor class, hit points, a damage threshold, forcing it open, what breaking does (None = it can't be broken or forced). |
| **Trap** `trap` | Rules | a TrapSpec or null | A trap on it (a needle in a chest's lock): it springs when the prop is used unless found and disarmed first (srd::traps). |
| **Building** `building` | Building | a BuildingShape or null | A building built from its measurements: walls around the hitbox, a roof, doors, windows and chimneys, turned by the engine into a 3D model (crate::building) drawn like PropDef::model (that one, when set, wins). |
| **Walked on** `walk_on` | Walked on | a WalkOn or null | Walked on: its top is a floor above the ground (a pier's deck, a bridge, a ramp, a stage). Whoever stands on its footprint (the hitbox) is drawn standing on that top, and so is what lies or stands there (dropped things, a barrel, a lantern). Only the drawing goes up: walking stays on the map's tiles, so the tiles under it must be walkable (over water, paint them *Walkable* in the collision layer, as the pier and bridge structures do). Nothing = an ordinary prop. |

### Quests

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Basics | a text |  |
| **Title** `title` | Basics | a text |  |
| **Description** `description` | Basics | a text | Shown under the title in the journal. |
| **Experience** `xp` | Basics | a whole number | Experience given when the quest is completed (with experience and levels on). |
| **Giver** `giver` | Giver | the id of a character | The character that offers the quest and takes it back: the name of one placed on a map, or a character definition (every placed one of it). "" = started by triggers or scripts. |
| **Shown as** `giver_name` | Giver | a text | The giver's name in its dialogs ("" = its character's name): e.g. "Tilda" for a placed merchant whose definition is called "Merchant". |
| **Offered when** `requires` | Giver | a list of Condition | When the giver offers it (besides not being started yet): e.g. another quest completed. |
| **Offering it** `offer` | Giver | a QuestOffer | What the giver says when offering it. |
| **Goes on when its giver dies** `goes_on_without_giver` | Giver | true or false | The quest goes on when its giver dies (0.46): somebody else, or nobody, is needed to finish it. Off: a giver's death cancels it, and one that wasn't begun yet can't be begun any more. |
| **Journal lines** `stages` | Steps | a list of texts | One objective per stage, shown in order as the quest advances. {name} shows the value of variable name (e.g. "Defeat slimes ({slimes}/5)"). |
| **Leads to** `targets` | Steps *(advanced)* | a list of QuestTarget | Where each stage leads (by index; missing or empty = no quest marker for that stage). |
| **Steps** `steps` | Steps | a list of QuestStep | How each stage is done (by index like targets; missing = moved on by triggers / scripts). |
| **Quest objects** `objects` | Steps | a list of QuestTarget | Placed items, props and characters (map + name) that belong to the quest: hidden until it is started, then shown once while it is active (taken items stay taken). |
| **Rewards** `rewards` | Rewards | a QuestRewards | Given when the quest is completed (besides xp). |

### Races

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Basics | a text |  |
| **Name** `name` | Basics | a text |  |
| **Description** `description` | Basics | a text |  |
| **Playable** `playable` | Basics | true or false | Offered in the character creator. Default: false. |
| **Faction** `faction` | Basics | a faction name | The faction its characters (and a player of the race) belong to ("" = none). |
| **Parent** `parent` | Basics | the id of a race | A subrace's race (hill-dwarf -> dwarf; "" = none): it adds to that race (Self::merged). |
| **Bodies male** `bodies_male` | Look | a list of ids of models | Figure sheets of men / women of this race: the creator offers them (with their colour features), and a figure listed here gets the race's size. |
| **Bodies female** `bodies_female` | Look | a list of ids of models |  |
| **Size** `size` | Look | a number | Size of its characters (1 = as drawn; trolls 1.5): figure and hitbox. Default: 1.0. |
| **Colors** `colors` | Look | named entries of 3 numbers | The race's default colours in the creator: colour feature -> RGB (a tiefling's red skin). |
| **Skills** `skills` | Rules | a list of RaceSkill | Skill levels a player of this race starts with. |
| **Ability bonuses** `ability_bonuses` | Rules | named entries of a whole number | SRD ability score increases: {"con": 2}. |
| **Walking speed (feet)** `walk_ft` | Rules | a whole number in ft | Walking speed in feet (0 = 30, the SRD's usual): the player's speed is walk_ft / 30. |
| **Size category** `size_category` | Rules | a text | The SRD size category: "Medium", "Small" ("" = Medium). |
| **Darkvision (feet)** `darkvision_ft` | Rules | a whole number in ft | Darkvision in feet (0 = none): the hero sees dim and dark places brighter. |
| **Hp per level** `hp_per_level` | Rules | a whole number | Extra hit points per level (a hill dwarf's Dwarven Toughness: 1). |
| **Languages** `languages` | Rules | a list of texts | Languages a hero of the race speaks (common, dwarvish). |
| **Resistances** `resistances` | Rules | a list of texts | Damage types the race resists (poison, fire). |
| **Traits** `traits` | Rules | a list of RaceTrait | Its traits (names and rules text). |
| **Choices** `choices` | Rules | a list of RaceChoice | Choices a hero of the race makes in the creator. |

### Recipes

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Basics | a text |  |
| **Result** `result` | Basics | the id of an item | Item made. |
| **Count** `count` | Basics | a whole number | How many are made at once. Default: 1. |
| **Ingredients** `ingredients` | Basics | a list of ItemStack | Items used up. |
| **Station** `station` | Needs | a station name | Where it is made ("" = the recipes of open_crafting(""), e.g. a crafting kit). |
| **Skill** `skill` | Needs | the id of a skill | The proficiency the recipe is about: a tool (smiths-tools) or an SRD skill; "" = none. Crafting rolls a check with it for the quality steps (Intelligence with a tool, the skill's ability with a skill). |
| **Level** `level` | Needs | a whole number | More than 0: only a hero proficient in skill can make it (0.27 and older: the skill level needed). Default: 0. |
| **Tools** `tools` | Needs | a list of tool names | Tool kinds needed (ItemDef::tool, e.g. "hammer"), not used up: in the Tool slot, held or in the inventory. |
| **Station state** `station_state` | Needs | a state name | The state the station's prop must be in (e.g. "lit" for a cooking fire); "" = any. |
| **Quality** `quality` | Quality | a list of QualityStep | Better results for better rolls (a *Fine Iron Sword* is its own item): crafting rolls the skill check, and the highest step whose DC the roll meets replaces result. |

### Scatter sets

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Scatter set | a text |  |
| **Name** `name` | Scatter set | a text |  |
| **Props** `props` | Scatter set | a list of 2 numbers | Prop ids and how often each comes (weights). |
| **Density** `density` | Scatter set | a number in per tile | Decorations per tile at full strength (0.05 = a sparse wood, 0.5 = flowers). Default: 0.15000000596046448. |
| **Spacing** `spacing` | Scatter set | a number in px | The least distance between two of them, in pixels. Default: 24.0. |
| **Flip** `flip` | Scatter set | true or false | Mirror half of them at random. Default: true. |
| **Layer** `layer` | Scatter set | one of Flat, Sorted, Above | Where a decoration is drawn relative to characters. Default: "Sorted". |
| **Against walls** `against_walls` | Scatter set | true or false | Only against the walls of buildings: what it puts down stands at the foot of the walls the view shows, turned to face away from them and a little askew; doors, ways to other maps and what stands there already are left free (wood piles, barrels under the eaves). The density counts for each tile of wall then. |

### Sounds

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Sound | a text |  |
| **File** `file` | Sound | a file of the project | Path relative to the project root. |
| **Volume** `volume` | Sound | a number | Default: 1.0. |
| **Caption** `caption` | Sound | a text | What it sounds like, for players who can't hear it ("Door creaks", "Dog barks"): shown when it plays with *Captions* on (Options › Accessibility); for music the track's name. Translated like dialogs. Empty = no caption (footsteps, UI blips). |
| **Loop from** `loop_from` | Sound | a number in s | Where its loop starts, seconds into the file, when it loops (music, ambience): what comes before plays once, as an intro. 0 = the start. |
| **Loop to** `loop_to` | Sound | a number in s | Where its loop ends and goes back to *Loop from*, seconds into the file. 0 = the end. |

### Spells

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Basics | a text |  |
| **Name** `name` | Basics | a text |  |
| **Description** `description` | Basics | a text |  |
| **Icon** `icon` | Basics | a file of the project | Its icon: a picture file of the project (up to 64 x 64 pixels; the default place is icons/spells/<id>.png). Empty: a plain stand-in is shown. |
| **Level** `level` | Basics | a whole number, 0 to 9 | The SRD spell level: 0 = a cantrip, 1-9 (until 0.29 the skill tree's level, unused). Default: 0. |
| **School** `school` | Basics | a text | The school (evocation). |
| **Classes** `classes` | Basics | a list of ids of classes | The classes whose spell list has it (wizard, cleric). |
| **Casting** `casting` | Casting | one of Action, Bonus, Reaction, Minutes {…}, AfterHit | How long casting takes. Default: "Action". |
| **Range** `range` | Casting | one of Touch, Caster, Feet {…}, Sight | How far a spell reaches. Default: {"Feet":30}. |
| **Area** `area` | Casting | an Area or null |  |
| **Components** `components` | Casting | a text | "V, S, M" and the material ("a tiny ball of bat guano and sulfur"). |
| **Material** `material` | Casting | a text |  |
| **Ritual** `ritual` | Casting | true or false | Default: false. |
| **Concentration** `concentration` | Casting | true or false | Default: false. |
| **Duration rounds** `duration_rounds` | Casting | a whole number in rounds | How long its effects last in rounds of 6 seconds (0 = instantaneous), and as the SRD says it ("Up to 1 minute"). Default: 0. |
| **Duration** `duration` | Casting | a text |  |
| **Costly** `costly` | Casting | a Costly or null | A material component worth 10 gp or more: the caster needs these items, and casting uses them up (cheaper components are the component pouch's or the focus's). |
| **What it does** `parts` | Effect | a list of SpellPart | What it does (empty with story_only). |
| **Story only** `story_only` | Effect | true or false | Usable only through events and scripts (*Cast spell*, cast_spell): its effect is the story's (divinations, summons, travel). Default: false. |
| **Visual** `visual` | Effect | a SpellVisual | How it looks: a projectile flying to the target, an effect where it lands, a sound. |

### Structures

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Basics | a text |  |
| **Name** `name` | Basics | a text |  |
| **Category** `category` | Basics | a text | Group in the editor's palette ("Buildings", "Walls", "Rooms", "Nature", …). |
| **Width** `w` | Basics | a whole number in tiles, at least 1 | Size in tiles. |
| **Height** `h` | Basics | a whole number in tiles, at least 1 |  |
| **Collision** `collision` | Contents (edited on the map) *(advanced)* | a list of whole numbers | Collision override per tile (CollisionOverride as a byte; 0 = keep the map's). |
| **Entities** `entities` | Contents (edited on the map) *(advanced)* | a list of EntityInstance | Entities placed with it (doors, chests, signs…); positions are relative to the structure's top-left corner (uids are assigned when placing). |
| **Materials** `materials` | Contents (edited on the map) *(advanced)* | a list of ids of materials | Material ids of the painted ground; a ground cell holds its slot here plus one. |
| **Ground** `ground` | Contents (edited on the map) *(advanced)* | a list of whole numbers | Ground cells (ground::CELLS per tile each way, row by row): 0 = keep the map's, StructureDef::CLEAR_GROUND = no ground, else a materials slot plus one. |
| **Decor defs** `decor_defs` | Contents (edited on the map) *(advanced)* | a list of ids of props | Prop ids of the decorations; Decor::def indexes into this list. |
| **Decor** `decor` | Contents (edited on the map) *(advanced)* | a list of Decor | Decorations, feet positions relative to the structure's top-left corner (pixels). |
| **Clear** `clear` | Contents (edited on the map) *(advanced)* | a list of whole numbers | Per tile: 1 = placing removes the map's decorations standing there (row by row). |

### Textures

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Picture | a text |  |
| **Image** `image` | Picture | a file of the project |  |
| **Frame width** `frame_w` | Picture | a whole number in px, at least 1 | Frame size in image pixels. |
| **Frame height** `frame_h` | Picture | a whole number in px, at least 1 |  |
| **Scale** `scale` | Picture | a whole number | Image pixels per world pixel (1 to 8: 1 = a pixel per world pixel; 8 = the painted pictures of the new look, a tile's 32 world pixels painted 256 pixels wide). Positions, hitboxes and tiles stay in world pixels. Default: 1. |
| **Kind** `kind` | Use | one of Texture, Emotions | What the texture is for (emotion icons over heads, or anything else). |
| **Tags** `tags` | Use *(advanced)* | a list of FrameTag | Named frame ranges of a sprite sheet (animations, e.g. a walk's frames): offered by the *Effect* / *Fly* actions and the tag option of effect() / fly(). |

### UI skins

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Basics | a text |  |
| **Name** `name` | Basics | a text | Name shown in the editor. |
| **Frame** `frame` | Windows | a NineSlice or null | The frame of every window and menu panel. |
| **Section** `section` | Windows | a NineSlice or null | A panel inside a window: the inventory's sides beside each other in the character window (empty = frame). A lighter frame than the window's own keeps nested panels from looking heavy. |
| **Background** `background` | Windows | a colour (#rrggbb) or null | A panel's fill when it has no frame picture. |
| **Border** `border` | Windows | a colour (#rrggbb) or null | A panel's border when it has no frame picture (also tab and slot outlines). |
| **Dialog** `dialog` | Windows | a NineSlice or null | The dialog and choice box (empty = frame). |
| **Name box** `name_box` | Windows | a NineSlice or null | A box for the speaker's name on the dialog box's top edge (empty = the name inside the box, as built in). |
| **Hud** `hud` | Windows | a NineSlice or null | The HUD panel (empty = frame, or the built-in gold frame). |
| **Button** `button` | Buttons | a NineSlice or null | Buttons, tabs and the close button. |
| **Button hover** `button_hover` | Buttons | a NineSlice or null | A button under the pointer, the open tab (empty = button). |
| **Button fill** `button_fill` | Buttons | a colour (#rrggbb) or null | A button's fill without a picture. |
| **Button hover fill** `button_hover_fill` | Buttons | a colour (#rrggbb) or null | The fill of a button under the pointer or an open tab, without a picture. |
| **Cursor** `cursor` | Buttons | a NineSlice or null | The selection marker of menus and lists. |
| **Cursor fill** `cursor_fill` | Buttons | a colour (#rrggbb) or null | The selection marker's fill without a picture. |
| **Toast** `toast` | Toasts | a NineSlice or null | Toasts (the short messages at the top). |
| **Toast fill** `toast_fill` | Toasts | a colour (#rrggbb) or null | A toast's fill without a picture. |
| **Toast text** `toast_text` | Toasts | a colour (#rrggbb) or null |  |
| **Text** `text` | Text and bars | a TextColors | The colours of texts in windows and menus. Empty = built-in. |
| **Hit points** `hp` | Text and bars | a BarStyle | The look of a HUD bar (hit points; mana: the spell slots' pips and scripts' bars; experience). Empty = built-in. |
| **Mana** `mana` | Text and bars | a BarStyle | The spell slots' pips and scripts' bars (hud_bar); called mana since the HUD's mana bar of 0.29 and older. |
| **Experience** `xp` | Text and bars | a BarStyle | The look of a HUD bar (hit points; mana: the spell slots' pips and scripts' bars; experience). Empty = built-in. |
| **Colors** `colors` | Text and bars | a list of 2 numbers | Colour names for dialog texts ({c:ember}): new names, or other shades of the built-in ones. |
| **Maps on parchment** `map` | Map | a MapLook | How the map screen (M), the minimap and the journal (J) are drawn: in ink on parchment; the maps from what they hold (the ground's kinds, the props' map symbols), the names and the journal's pages in the map lettering font. Parts left empty are the game's own. |

### Vehicles

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Basics | a text |  |
| **Name** `name` | Basics | a text | Its name as players read it ("Riding horse", "The Gull"). |
| **Description** `description` | Basics | a text | A line or two about it (the travel screen, a shop). |
| **Kind** `kind` | Basics | a text | What it travels on: land (a horse, a cart), river (a boat), sea (a ship), or a kind of your own. Routes name the kinds that can travel them. Default: "land". |
| **Speed (times on foot)** `speed` | Travel | a number in x, at least 0.05 | How fast it is: a route's time is divided by it (2 = a journey in half the time). Default: 1.0. |
| **Seats (0: any)** `seats` | Travel | a whole number | How many of the party it carries, the hero and the companions (0 = any number). Default: 0. |
| **Load it takes (0: any)** `load` | Travel | a number in lb | How much the hero may carry along, in pounds (0 = any load). Default: 0.0. |
| **Picture** `picture` | Travel | a file of the project | Its picture on the world map, the party's mark while it travels and where it waits: a picture file of the project (up to 64 x 64 pixels; the default place is icons/vehicles/<id>.png). |
| **Price** `price` | Price and upkeep | a whole number in cp | What it costs to buy, in copper pieces (a shop's ware without a price of its own). Default: 0. |
| **Upkeep** `upkeep` | Price and upkeep | an Upkeep | What a day costs when the rules count upkeep. |
| **Its own encounters** `encounters` | Encounters on its journeys | an Encounters | Its own encounter table on its journeys (a ship's: pirates, a sea monster). None: the route's alone. |
| **Its table** `table` | Encounters on its journeys | one of Beside, Instead | Whether its table is rolled beside the route's, or instead of it. Default: "Beside". |

### Visual scripts

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Basics | a text | The Rhai function's name: what triggers, hooks and other scripts call. |
| **Name** `name` | Basics | a text | What the editor lists ("" = the id). |
| **Description** `description` | Basics | a text |  |
| **Params** `params` | Basics | a list of Param |  |
| **Returns** `returns` | Basics | one of Num, Bool, Text, List, Flow, Map, Any or null | What it gives back (None = nothing). |
| **Nodes** `nodes` | Graph (edited in the node editor) *(advanced)* | a list of Node |  |
| **Links** `links` | Graph (edited in the node editor) *(advanced)* | a list of Link |  |

### World maps

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Id** `id` | Basics | a text |  |
| **Name** `name` | Basics | a text | The world's name (the travel screen's title, translated). |
| **Picture** `picture` | Picture | a file of the project | The picture of the world (a PNG of the project, e.g. textures/world.png), stretched over the world's size. Empty: plain parchment. |
| **Width** `width` | Picture | a number in pt, at least 1 | The world's width in points (a place's point is measured in these from the top-left corner). With a picture, give the picture's size in pixels to measure points in its pixels. Default: 1024.0. |
| **Height** `height` | Picture | a number in pt, at least 1 | The world's height in points. Default: 768.0. |
| **Music** `music` | Sound | the id of a sound | The music of the journey (a sound's id): it plays while the travel screen of this world map is open and the party travels. Where the party arrives, the map's own music takes over. Empty: what played before goes on. |
| **Places** `places` | Places | a list of Place | The places on it. |
| **Routes** `routes` | Routes | a list of Route | The routes between the places. |
| **Terrains** `terrains` | Terrains and their battle maps | a list of Terrain | The kinds of land its routes cross: the battle map encounters on each are fought on and its encounter table (one with no terrain named: every other terrain's). |

## Placed things

A character, prop or item placed on a map (the map's Inspector); what it has of its own instead of its definition's.

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Name** `name` | Placed here | a text | Optional name, used to address the entity from actions and scripts. |
| **Facing** `facing` | Placed here | one of Down, Left, Right, Up | Facing direction. The discriminant is the row in the old character sprite sheets (figure sheets). Default: "Down". |
| **Active** `active` | Placed here | true or false | Inactive entities are hidden and not interactable (e.g. spawned later by an event). Default: true. |
| **Faction** `faction` | Placed here | a faction name | Characters: the faction it belongs to instead of its definition's (or race's); "" = theirs. |
| **Patrol** `patrol` | Daily life | a PatrolRoute or null | Characters: a route the NPC walks along (instead of its definition's behaviour). |
| **Schedule** `schedule` | Daily life | a list of ScheduleStop | Characters: a daily routine of places to be at (instead of the patrol route; the definition's behaviour applies at each stop). |
| **Activity** `activity` | Daily life | an Activity or null | Characters: what it does all day where it stands (fishing, reading...; only the look). |
| **Carrying** `carrying` | Daily life | the id of a prop | Characters: the prop it carries in both hands from the start (a crate, a sack; none = empty hands), as the *Carry prop* action gives one. What it carries in play is kept in the save. |
| **Loot** `loot` | Their own, instead of the definition's | a list of LootEntry or null | Characters: loot table used instead of the definition's (None = definition's). |
| **Shop** `shop` | Their own, instead of the definition's | a ShopSpec or null | Overrides the character definition's merchant spec (stock, prices). |
| **Light** `light` | Their own, instead of the definition's | a LightSpec or null | Light of this placed entity, instead of its definition's (props: of its current state). |
| **Appearance** `appearance` | Their own, instead of the definition's | an Appearance or null | Characters: own figure / colours instead of the definition's. |
| **Equipment** `equipment` | Their own, instead of the definition's | an Equipment or null | Characters: equipment instead of the definition's. |
| **Inventory** `inventory` | Their own, instead of the definition's | a list of ItemStack or null | Characters: carried items instead of the definition's. |
| **Portrait** `portrait` | Their own, instead of the definition's | a file of the project or null | The placed character's own portrait, a picture file of the project (None = its definition's). |
| **Stats** `stats` | Their own, instead of the definition's | a StatBlock or null | Characters: its own SRD stat block instead of its definition's. |
| **Behavior** `behavior` | Their own, instead of the definition's | one of Static, Wander {…}, Chase {…} or null | Characters: how this one moves instead of its definition's (stands still, wanders, chases the player); none = its definition's. A villager who wanders elsewhere stands still at a counter here. A patrol route or a daily schedule still leads it where it goes. |
| **Triggers** `triggers` | Events | a list of Trigger | Instance triggers, run in addition to the definition's triggers. |

## Zones

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Name** `name` | Zone | a text |  |
| **Kind** `kind` | Zone | one of Spawn, Portal {…}, Trigger, Spawner {…}, Transition {…}, FishingSpot {…}, Ambience {…}, Encounter {…}, Drop {…}, Trap {…}, WorldExit {…} |  |
| **X** `x` | Place (tiles) | a whole number in tiles |  |
| **Y** `y` | Place (tiles) | a whole number in tiles |  |
| **Width** `w` | Place (tiles) | a whole number in tiles, at least 1 |  |
| **Height** `h` | Place (tiles) | a whole number in tiles, at least 1 |  |
| **Shape** `shape` | Place (tiles) | one of Rectangle, Round | The whole rectangle, or the round area (a circle or an ellipse) that fits in it. |
| **Triggers** `triggers` | Events | a list of Trigger |  |
| **Loot** `loot` | Spawned characters *(advanced)* | a list of LootEntry or null | Spawners: loot table of the spawned characters (None = the character's own). |

## A map's settings

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **Background** `background` | Light and weather | 3 numbers | The colour beyond the map's edge and where no ground is painted. |
| **Lighting** `lighting` | Light and weather | a MapLighting | How dark the map is: always bright (indoors), day and night with the clock, or dark (dungeons: only lights show the way). Default: {"mode":"Bright","darkness":0.699999988079071}. |
| **Fog** `fog` | Light and weather | true or false | Fog of war: the map screen shows only what the player has explored. Default: false. |
| **Weather** `weather` | Light and weather | a Weather | Rain, snow or fog over the map. Default: {"kind":"None","intensity":0.6000000238418579}. |
| **Wind** `wind` | Light and weather | a Wind | The wind over the map: which way it blows and how strong. It drifts and ruffles still water (ponds, lakes, the sea), sways the trees and slants the rain; heavy rain makes it stronger. None blows inside a building. Default: {"toward":125.0,"strength":0.25}. |
| **The water's ways** `water_ways` | Water | a list of WaterWay | Which way each body of running water flows (a brook, a river): a point in the water and the way it runs there, or still. Set them with the Terrain tool's *Water's way* on the map. Water without one: a pond or a lake that doesn't reach the map's edge is still, a brook running off the map flows toward its widest water (a pond, the sea) or else toward its south or east edge. Wide water never runs. |
| **Music** `music` | Sound | the id of a sound | The music that loops on this map (none: whatever is playing goes on). |
| **Battle music** `battle_music` | Sound | the id of a sound or null | The music of fights on this map: not set = the game's battle music, empty = none. |
| **Parallax** `parallax` | Beyond the edges | a list of ParallaxLayer | Pictures moving at their own speed behind the map (a sky, an abyss) or over it (cloud shadows, mist). |
| **Edges** `edges` | Beyond the edges | an EdgeLinks | The maps that begin where this one ends: walking off an edge arrives on the other. Default: {"north":null,"south":null,"east":null,"west":null}. |
| **Triggers** `triggers` | Events | a list of Trigger | The map's own events: on entering it, at an hour, on a custom event. |
| **Meant for level** `party_level` | Balance | a whole number, 0 to 20 | The level you expect the party to have on this map (0 = not said: level 1). The game never reads it: the editor's *Balance* page measures the map's fights against it, and an encounter zone that says no level of its own is meant for this one. |

## The game's settings

The pages of the *Game* group of the Project browser, each a section here.

| Field | Section | Holds | What it is for |
|---|---|---|---|
| **The game's name** `name` | Game | a text |  |
| **Engine version** `engine_version` | Game *(advanced)* | a text | The version of R(ust)PG that wrote the file (written by the editor whenever it saves the settings). Default: "0.46.0-alpha.1". |
| **Format** `format` | Game *(advanced)* | a whole number | The number of the project's format (written by the editor whenever it saves the settings). A project with a lower one, or without it, was made before 0.45.0 and is refused. Default: 2. |
| **Id** `id` | Game *(advanced)* | a text | What tells this project from every other, whatever its file is called and wherever it lies (made by the editor): the folder its play-tests' save games are kept in is named after it. Empty in a project kept as a folder. |
| **Tile size** `tile_size` | Game *(advanced)* | a whole number | Always TILE_SIZE. Default: 32. |
| **It starts on** `start_map` | Game *(advanced)* | the id of a map |  |
| **At the spawn point** `start_spawn` | Game *(advanced)* | a text |  |
| **Credits** `credits` | Game | a text | The text of the Credits page (menus with a Credits entry); translated like dialogs. |
| **The player's character** `player` | Hero & party | the id of a character | Player character definition id. |
| **Bag slots** `inventory_size` | Hero & party | a whole number in slots, at least 1 | Number of player inventory slots. Default: 24. |
| **Character creator** `creation` | Hero & party | a CharacterCreation | Character creator shown when a new game starts. Default: {"enabled":false,"sex":"Both","default_name":"","ability_methods":["Standard","PointBuy","Roll"],"languages":["common"],"language_choices":2,"god_classes":["cleric"]}. |
| **Experience and levels** `progression` | Hero & party | a Progression | Experience and levels (a new project made in the editor has them on; off in a project file without them). Default: {"enabled":false,"max_level":20,"hit_points":"Average"}. |
| **The party's size** `party_size` | Hero & party | a whole number in characters, 1 to 8 | How many characters the party holds at most, the hero included (4: the hero and three companions; 1: the hero alone, nobody can join). A character asked to join a full party doesn't: the game says so, and party_full() tells a script beforehand. Default: 4. |
| **Building the party** `party_building` | Hero & party | a PartyBuilding | Building the party (0.44): the step *Your party* after the character creator, where the player picks ready-made characters and makes members of their own (off by default). |
| **The player's portrait** `player_portrait` | Hero & party | a file of the project | The player's portrait in dialogs (empty = the player character's, else the head and shoulders of the player's model): a picture file of the project (64 x 64 pixels at most, e.g. icons/portraits/player.png); also the exported game's window and app icon. |
| **Magic** `skills` | Rules | a SkillSettings | Magic (off by default; the name is from when this held the skill tree's settings too). Default: {"magic":false}. |
| **The SRD's options** `rules` | Rules | a RulesSettings | The SRD 5.2.1 rules: what a new hero starts with, check results on screen. Default: {"abilities":[15,14,13,12,10,8],"proficiencies":[],"show_checks":true,"food_water":false,"forced_march":false,"camp_item":"bedroll","upkeep":false,"multiclassing":true}. |
| **The SRD's content in the game** `srd` | Rules | true or false | The game uses SRD 5.2.1 content (races, backgrounds, stat blocks of the SRD): the Credits page shows the SRD's attribution (srd::ATTRIBUTION), srd_attribution() returns it, and Problems stops asking for it. |
| **A day lasts (minutes)** `day_minutes` | World | a number in min | Real minutes one in-game day lasts (day / night on outdoor maps). Default: 24.0. |
| **The game starts at (hour)** `start_hour` | World | a number in h, 0 to 24 | Time of day a new game starts at (hours, 0..24). Default: 8.0. |
| **Factions** `factions` | World *(advanced)* | a Factions | Factions and their attitudes (who fights whom); empty = only hostile decides. |
| **Standing lost for an unseen kill** `kill_standing` | World | a whole number, 0 to 200 | How much the player's standing with a faction falls when the player or the party kills one of its characters and nobody of that faction sees it. Knocking one out costs nothing. 0 = a kill nobody saw changes nothing. Default: 1. |
| **Standing lost for a witnessed kill** `kill_standing_seen` | World | a whole number, 0 to 200 | How much it falls instead when another character of that faction is near (within 12 tiles) and sees who did it. 0 = a kill that was seen changes nothing. Default: 5. |
| **Corpses lie for (minutes)** `corpse_minutes` | World | a whole number in min, 0 to 1440 | How long a defeated character's corpse lies where it fell, holding its loot, in minutes of game time (it also goes when the hero leaves the map). What it still holds then lies on the ground. 0 = no corpses: the loot falls to the ground at once. Default: 90. |
| **Loot on the ground lasts (hours)** `ground_loot_hours` | World | a whole number in h | How long loot left behind on the ground (by a corpse that went, a knocked-out character) lies there before it goes, in hours of game time. Quest items stay until taken; what the player dropped or a creator placed stays too. 0 = it never goes. Default: 24. |
| **Maps' titles** `map_titles` | World | named entries of a text | Maps' names as players read them (map name -> title, e.g. "home_mira" -> "Mira's Home"): the map screen, its exits and the save list (translated like other content). A map without one shows its name with spaces. |
| **Portraits in dialogs** `dialog_portraits` | Look & feel | true or false | Dialog boxes show the speaker's portrait (on by default). Default: true. |
| **Emotions by themselves** `auto_emotions` | Look & feel | true or false | Characters show emotions by themselves (on by default): enemies noticing the player (surprise), losing them (confused), fleeing (fear); sleepers (sleepy); companions learning a spell (joy). Needs those emotions in an *Emotions* sprite sheet. Default: true. |
| **Characters face eight ways** `eight_facings` | Look & feel | true or false | Characters walking diagonally are drawn turned diagonally (on by default; off: the four facings only). Default: true. |
| **Shadows' softness** `shadow_softness` | Look & feel | a number, 0 to 3 | How soft the edges of the shadows are in the world drawn in three dimensions: 1 as the engine draws them, 0 sharp, up to 3 soft (a hazy day). Default: 1.0. |
| **Sign on a long map change** `loading_sign` | Look & feel | a LoadingSign | The sign shown on the black of a map change that takes long: the name of the map being entered and a quietly moving mark, fading in once the screen has stayed black a while. |
| **Fonts** `fonts` | Look & feel | a FontRoles | The fonts the game draws its texts with (font ids per role, fallbacks); empty = the fonts built into the game (Latin with every accent, Greek, Cyrillic and the game's own texts in Japanese and Chinese). |
| **UI skin** `skin` | Look & feel | the id of a skin | The UI skin the game uses (defs/skins.ron); empty = the built-in look. |
| **Title screen** `title` | Title & menus | a TitleScreen | The title screen: background, logo, music, entries; empty = the built-in one. |
| **Pause menu** `menu` | Title & menus | a PauseMenu | The pause menu's entries; empty = the built-in ones. |
| **Action bar** `action_bar` | Title & menus | a list of BarEntry | The action bar's entries outside fights, in order; empty = the built-in ones (crate::menus::BarEntry::DEFAULT). |
| **Music of fights** `battle_music` | Sound | the id of a sound | Music while the player fights (a sound id; "" = none): enemies hunting the player or a companion, the player striking. A map may name its own (Map::battle_music). |
| **The game's sounds** `sfx` | Sound | a GameSfx | Sounds played by built-in game events. Default: {"pickup":"","attack":"","hit":"","hurt":"","defeat":"","dialog":"","portal":"","open_container":"","unlock":"","level_up":"","victory":""}. |
| **Written in** `language` | Languages | a text | The language the game is written in (code, e.g. "en"): the texts in the project. Default: "en". |
| **Translated into** `languages` | Languages | a list of texts | Translations players can choose (codes; each has lang/<code>.ron, see lang). |
| **Script hooks** `hooks` | Scripts & plugins *(advanced)* | a list of HookDef | Script hooks: script functions that change what the engine does (hooks.rs). |
| **Plugins** `plugins` | Scripts & plugins *(advanced)* | a list of PluginRef | The project's plugins (plugins/<id>/) in load order: on / off and parameter values. |
