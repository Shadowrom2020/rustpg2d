# 6. Characters

Villagers, merchants, guards, enemies, animals and the player are all **characters**: definitions
(*Characters* in the Project browser), placed on maps with the Place tool.

## How characters look

Every character is a **3D model** (*Art & sound › 3D models*): a rigged model with its animation clips.
The game renders it with what it holds, smoothly and under the world's light, and
draws it into the world as a picture, facing down, left, right or up; while it walks along a
diagonal it is drawn turned halfway between two of them (*Eight facings* on the *Look & feel*
page, on by default). It plays its clips by itself:
**walk**, **idle** (standing), its **attack**, **hurt** (when hit), **die** (defeated: see below), **sit** and **sleep** on
furniture, the activities (`fish`, `farm`, `craft`, `chop`, `mine`, `sweep`, `read`), **sneak**
(the player sneaking; without it the walk, slowed), **run** (since 0.41: the player at the fast pace,
Shift held; without it the walk) and what it plays for what it holds (since
0.38): **carry** and **walk_carry** carrying a prop (the arms around it), **rest_spear** and
**walk_spear** out of a fight with a spear or polearm in hand (held upright); a model without a
clip for one of them plays idle, or the plain walk (sitting and lying without a clip show the standing pose,
cropped or laid down). A **sleep** clip lies on its back with the head behind the figure (as one
lies down backwards); the game turns a sleeper away from the bed's head and moves it along the bed
until the head lies on the pillow, whatever its size (since 0.41).

**Falling and lying (`die`):** a defeated character plays its model's **die** clip once,
in the way it faced, then its body fades away (it is out of the fight from the moment it is
defeated: nobody targets it, it blocks no tile); a fight waits for the clip before the next turn
of its characters, at most 1.5 seconds (a longer clip plays on while the fight goes on). One that
lies down alive (knocked out, a companion downed, prone or unconscious) falls the same way and
lies in the clip's last frame until it gets up, when it stands again. A defeated hero falls
before the game-over screen comes up (at most 2.5 seconds). A model **without** a die clip: a
defeated figure vanishes at once in a white burst, and one lying down is its standing pose laid on
its side. Every figure of the figure kit has one since 0.37 (the knees give and it falls on its
back, made for each build), and the kit's creatures play their rig template's (every template has
one since 0.38; the four demo figures have their own, [below](#demo-figures)); a rigged model from Meshy
or Mixamo has one by a name with `dying`, `death`, `dead` or `die` in it (matched on import, or
picked under *Animations*, *+ Animation* › *Die*). Its frames a second (12 by default) only
step the picture: the clip plays at its own length. Dialog portraits show its head close up. A character without a model of its
own shows as the **mannequin** (a plain wooden figure; the engine has one built in).

The starter library's and the example's **people** are figures built by script (since 0.41 their
bodies, clothes, armour and cloaks modelled directly as low-poly meshes, about half the triangles
of the smoothed voxel figures before; their shade baked into the model's vertex colours), the
**figure kit** ([below](#pieces-hair-outfits-and-shown-equipment)): the playable races, the
townspeople, guards, bandits, goblins, the brute (the ogre zombie's and some fiends' figure) and skeletons (the troll and the ogre are textured models of their own). The kit also builds the 20 item
models they hold and carry (weapons, shields, tools, lights, backpacks). The 9 animals were
modelled with Meshy from hand-drawn pictures of earlier versions. The kit's figures, their
pieces and the item models they hold and wear are **placeholders**,
replaced in a later release: the look the figures will be replaced by is that of the four **demo
figures** below, and the Library tab marks every placeholder with the word *Placeholder*. A game
replaces them with its own today: a figure imported (*New…* › *3D model* › *from a file*, below) or
made with *Generate art*, set as the character's *Model*; what the art's licence must allow is in
[The asset library › Placeholders](11-asset-library.md#placeholders).

**Bodies.** Every playable race of the starter library has one body per sex (since 0.41, made from
base meshes: `hero` and `heroine` for the humans, `elf` / `elf_f`, `dwarf` /
`dwarf_f`, `halfling` / `halfling_f`, `gnome` / `gnome_f`, `half_orc` / `half_orc_f` for the orcs (the
half-orcs' figures until 0.42: the ids stayed), `tiefling` / `tiefling_f`, `dragonborn` / `dragonborn_f`;
the goliaths wear the human's strong and heavy builds drawn taller), listed in the race's *Bodies*; the character creator's
*Body* row offers what the race lists (it stays away while the race lists one).

**Builds** (since 0.41): each of those bodies comes in three builds, *slim* (the body above), *strong*
(broad shoulders, a deep chest, thick arms and legs) and *heavy* (a round chest and belly, thick limbs),
as models of their own with the build's name after the body's id (`hero_strong`, `heroine_heavy`,
`dwarf_f_strong`); the races list all three per sex, so the creator's *Body* row offers them by their
models' names, which say the build alone, as the row stands under the race already: "Slim", "Strong",
"Heavy" (German *Schlank*, *Kräftig*, *Füllig*; translated like any name). Dwarves and orcs are
muscular already: their lightest build is their present body, named "Sturdy" (*Stämmig*), and their
strong and heavy builds are broader still. (Lists of the editor that show models by name, such as a
character's *Model* or the clip workshop's *From*, therefore show the same few names for many models.) A build is a look only: no ability,
size or speed follows from it, and heights stay the race's. Every piece worn on a build is fitted to
it: clothes, robes, cloaks, the plate armour, long hair, long beards and the hood have one per build
(`hero_strong_plate_armor`), and what sits on the head alone (short hair, short beards, hats, helmets)
is the body's own piece, which fits its builds too (its *Fits* lists them). The heavy build and,
a little, the strong one hold the arms out from the body while standing, walking and running (clips of
their own beside the body's, `Walking_heavy`…), so the forearms pass the belly. The starter library's
cast has builds too: the guards and the smith strong, the innkeeper, baker and miller heavy. A
character's form offers, as its *Model*, only the bodies of its model's race (since 0.42: a human's
*Slim*, *Strong* and *Heavy* of both sexes) while its model is a race's body; another figure is chosen
in the workshop's *Change…*, which shows every figure in a build of its own too
([The character workshop](#the-character-workshop)). The builds
of 0.40 and the old kit figures' builds (`hero_slim`, `elf_f_sturdy`, `orc_muscular`…) and the old kit figures' pieces left in 0.41; a project or a save that names one of
them no longer finds that figure (choose the race's body again). The orcs (`orc`, `orc_f`) are the
monsters' figures and have no builds. A figure may still be built slighter by its model's bone scales
(below: the elder, the priest, the wizard). The people of the example and the
starter library dress the bodies as who they are, by their look's colours and pieces: the elder in purple with white
hair, the priest in white, the fisher with a long white beard, the harbour watch in red, each outlaw different; a
placed character may have a look of its own, as the example's families and children do.

**Builds by bone scaling** (since 0.41): a model's **Build: bone scales** (*Build and hands* in its
form) lists bones of its skeleton by name, each with a **width** and a **depth** factor: the flesh
round that bone is made that much wider (sideways at rest; for a bone that runs sideways, an arm,
up and down) and deeper (front to back), about the joint; the joints stay where they are, so every
clip fits unchanged, and the pieces worn on it (outfits, cloaks) widen with it. A build is then a
model of its own on the same file (slim: the spine and limbs at 0.9; sturdy: the lower spine
deeper): the starter library's elder, priest and wizard are slighter this way (the strong and heavy
builds above are reshaped bodies of their own, not bone scales). **Where the hands hold** (the same section, since
0.41): two parts of the standing height, how far past the wrist along the forearm and how far toward
the palm (the side of the hand that faces the body at rest) the grip lies: a model whose hands are
closed fists has its handles pass through the fist. Without it: 0.041 along the forearm, on its line.
**Size of held things** (the same section, since 0.41): how big what its hands hold is drawn against
the item's own length (items are sized for a grown human): the starter library's halflings and gnomes
hold theirs at 0.72, the dwarves at 0.85, everyone else at 1. A weapon at the hip and a backpack
follow it too.

**Cloth that swings** (since 0.41; skirts and cloaks as sheets of cloth since 0.46): long clothes, hair, beards and tails are not posed
by the clips. In the game each figure's own swing on, frame by frame, as it walks, runs, stops, turns, strikes, sits and
falls: they trail behind a walker, go on after a stop, come round late in a turn, fly in a wide blow, stir in the map's wind
(indoors there is none) and are kept out of the body and the ground. There are two kinds:

- **A sheet** (skirts and cloaks): when the model is loaded, a grid of points is laid over the cloth and its mesh follows
  them. Each point falls, keeps its distance from its neighbours and stays off the legs, the arms and the trunk; a sitter's lap
  carries a skirt. Nothing in the model's file has to be made for it but to say what is cloth.
- **Chains** (hair, beards, tails): bones named `Sway…` that hang from a bone of the body, one below the other
  (`SwayTail_0`, `SwayTail_1` …).

**A piece of your own takes part** when its model's **Cloth that swings** (*Pieces* in its form) is set and it says what its cloth
is, in one of two ways:

- *by its bones*: every bone whose name starts with `Sway` is cloth, and what is painted to such bones moves with it; or
- *by* **Hangs from**: for a file without such bones, the bone of the body the cloth hangs from (`Hips` for a skirt, `Spine02` or
  the like for a cloak). All of the piece below that bone's joint is then cloth, so give a skirt or a cloak a model of its own.

Which kind it is, **Moves as** says; left on *Auto*, cloth that goes all round (**Chains close round**), a piece in the slot
`cloak` and what hangs from a bone named here are sheets, everything else hangs on chains. A piece that says nothing stays rigid
and follows the body's bones as it is painted to them. The model check says what it found (*its cloth is a sheet of 16 by 8 points all
round, hanging from Hips*) or why there is none.

The numbers: **stiffness** (how strongly the cloth keeps the shape it was built in), **damping** (how soon a swing dies
down), **gravity**, **radius** (how far it stays off the body, in parts of the standing height), **held to the chains beside** (how
firmly the cloth keeps its width) and the **colliders**, rounded rods along named bones that the cloth can't go through (a bone, the
bone its rod runs to: empty = its first child, and a radius in parts of the height). A sheet without any uses the legs, the arms and
the trunk by their usual names (`LeftUpLeg`, `LeftLeg`, `LeftArm`, `Hips` …).

Good to know: under a skirt the ends of legs that are cut off above the knee are not drawn (they would only come through the cloth); legs
modelled whole are. The hero and the ten nearest the middle of the view move their cloth in the finest steps, the others in coarser ones, and
those out of sight not at all. Pictures of a pose (thumbnails, the editor's previews, contact sheets, the
map view) show the cloth hanging at rest. A chair's back is no collider (a cloak on a seated figure passes through it). Nothing of
it is saved: a loaded game and a map just entered show it hanging.

**Between the poses** (since 0.46): a clip is posed a few times a second (*frames a second*, mostly 12), and every figure is drawn smoothly
between two poses; a change of clip and a turn on the spot take about a seventh of a second. When a blow lands and where a hand is are read from
the clip as before.

### Demo figures

Since 0.37 the starter library has four realistic figures made with Meshy (a modelled, textured
and rigged figure each, with motion-captured clips), as **demo assets**: they show what the engine
draws and the look the voxel placeholders will be replaced by in a later release.

| Model | What it is | Its animations | In the example |
|---|---|---|---|
| `demo_guard` (*Guard (demo figure)*) | a town guard in a helmet and tabard, 1.8 m | walk, idle, attack (a sword slash; also `attack_1h`), `attack_thrust` (spears), `idle_spear` (a crouched stance in fights), `rest_spear` and `walk_spear` (the spear upright at his side out of fights, since 0.38), `carry` and `walk_carry`, hurt, die (falls backwards) | the Town Guard by the village road, with his spear |
| `demo_villager` (*Villager (demo figure)*) | a village woman in a dress and apron, 1.65 m | walk, idle, attack and `attack_unarmed` (a jab), hurt, die, sit; asleep she is laid down like the kit's figures (Meshy's sleep clip lies beside a bed, not in it) | Mother Sorrel, an old herb woman by the mine path in Whisperwood (the library's *Herb Woman*, `herb_woman`, wears it): she offers a stranger one Herbal Remedy |
| `demo_troll` (*Troll (demo figure)*) | a hunched cave troll, drawn about twice a person's height (the model 54 px, times the troll race's size 1.5) | walk, idle, attack and `attack_unarmed` (a two-handed smash), hurt, `roar` (for a move route's *Animation* step), die (falls on its face) | Grumbold, the cave troll of the old mine |
| `demo_rat` (*Giant rat (demo figure)*) | a giant rat, unrigged, on the four-legged rig template | walk, idle, attack, hurt, die (the template's fall onto the side) | every giant rat (the library's *Giant Rat* and *Giant Rat (Diseased)* use it) |

What they can't do yet, as Meshy figures are one mesh with the clothes painted on: **worn
equipment doesn't show** on them (the guard's uniform and helmet are part of his body; outfit
pieces of the kit fit the kit's bodies only), the character creator doesn't offer them, and they
have **no colour features** (a full-colour texture has no few shades to swap). Items **held** in
the hands show (the guard's spear). Each is two files: the figure (its texture at 1024 pixels, the
size the game loads) and a file with its clips only (about 180 KB; Meshy writes the whole figure
into every clip file). `scripts/art/meshy_figures.py` in the R(ust)PG repository made them from
Meshy's files; any rigged Meshy figure and its bought clips can be made ready the same way, or
imported in the model workshop.

- *New…* › *3D model* › *from a file* (or a `.glb` dropped on the window) takes a rigged `.glb`
  (Meshy, Blender, Mixamo…): it is copied into `models/` (made smaller: textures as the game uses
  them) and its clips are matched to the animations by their names; its tab opens on what is
  missing. **Vertex colours** (glTF `COLOR_0`, since 0.37) are drawn: multiplied into the
  texture's colour, so a shade baked into the vertices in Blender, or a model painted by its
  vertices, shows in the game as it does there (a model without them looks as before; colour
  features still swap the texture's colours, the vertex colours stay over them).
- A 3D model's tab has the **model workshop** at the top: the model as the game draws it, turning
  or seen from one side, playing the animation clicked; beside it what the check found (its size; colour features that match no colour, a missing clip for one of the
  four animations every figure plays), with the fixes at hand: **the clip each animation plays**,
  picked from the clips its files hold (with their lengths), and its frames a second (12: drawn
  stepped like pixel animation); *Guess from the clips' names*; *+ Animation* for the kinds the game
  knows (work, rest, weapon stances, sneaking). **More clips**: *Add a file of clips…* (Meshy writes
  animations as separate files) and *Take clips from another model…* (one with the same skeleton:
  the animations to take ticked). Clips that stand turned are straightened by the body's direction,
  and walking stays in place.
- **From every side** (since 0.47), above the workshop: the model as the game's renderer draws it, seen from wherever
  you like. Drag to turn it (across, and up or down to look from above or below), a drag with the right or the middle
  mouse button moves it, the wheel zooms, *Centre on the bone* puts the picked bone in the middle (the view then turns and zooms
  about it: for a hand seen close), and *As the game sees it* goes back to the game's own view. Its skeleton is drawn over it (*Bones* hides it) and moves with it; a
  click picks the nearest bone and says its name. The list under it shows the model at rest or in **any clip its files
  hold**, also one no animation plays yet: *Play* / *Pause*, *Loop*, and a strip of the clip's time, dragged to look
  at a moment. A piece is shown on a figure it fits, and can be moved on its bone there ([A piece that doesn't sit right](#a-piece-that-doesnt-sit-right)); a figure's bones can be made
  wider or narrower ([A build of your own](#a-build-of-your-own)). Looking at it changes nothing.
- **Making a clip** (since 0.47) happens there too, under the list of clips: [Making an animation](#making-an-animation) below.
- Its form sets the **height** (standing, in world pixels: a person is about 40) and *Playable* /
  *Female* for the character creator.
- **Where the blow lands** (since 0.36): for each attack and block animation a strip of its clip
  with the moment marked; dragged, the preview shows that moment, and *Usual* puts it back.
- **Colour features** are parts of a model that can take other colours, such as its skin, hair or
  clothing. In the model workshop **Colours on the model** (since 0.36) lists its texture's colours,
  the top of the model first: a click marks the height it sits at on the skeleton's picture, then
  *Part of …* adds it to a feature, *Make it a feature* starts a new one by the name typed, *No
  feature* takes it out. A feature is made of the exact shades of its texture that belong to that
  part (since 0.37 textures load in full colour: a model meant for colour features has a texture
  of few colours, as the figure kit's 32; the model check warns when one with features has more than 64); a character that chooses a colour for it gets those shades replaced by
  the chosen colour, each as much darker or lighter as it was, so light and shadow stay. Each
  feature lists the colours it offers: the character creator's swatches. A **default colour**
  (*Set* beside *Default colour*) is the colour the part takes when a character chose none, and
  what the creator's first choice shows: for art whose own colours don't suit it. In the example the
  playable models and the villagers have skin, hair and clothing; two placed villagers wear their
  own colours.
- **A feature with a mask** (since 0.41) is for painted textures, whose skin is no handful of exact
  colours: its **Mask picture** is a PNG of the project laid out like the model's texture (the same
  size, or at least the same shape), white where the texel belongs to the feature, black where not,
  grey for part of it. A chosen colour then tints the masked texels instead of replacing shades:
  each becomes as much lighter or darker than the chosen colour as it was than the masked part's
  average, so the painted light, shade and detail stay (skin tones on a painted body: lips and nails
  left out of the mask keep their paint). Such a feature needs no shades. Pieces worn on the body
  with a masked feature of the same name (a bare arm in a sleeveless outfit) take the body's colour
  the same way. The model check says what the mask covers, and a mask it can't read or that doesn't
  fit the texture.
- **A shared texture** (since 0.41, the model form's *Shared texture*) is a picture of the project (PNG or
  JPEG, kept under `models/textures/`) drawn on the model in place of the texture inside its file, so
  models painted alike carry one picture instead of a copy each. You don't set it by hand: the command
  **Store model files tightly** (command palette; agents: `compact_models`) finds the textures several
  model files carry byte for byte, moves each into one such picture and points their models at it, and
  stores the files' animations more tightly (keys that the keys round them give again are left out,
  turns kept as 16-bit numbers). Nothing looks different; the starter library's and the example's
  figures are stored this way (every outfit of a body in its three builds shares the body's painted
  texture), which took about 150 MB off each. The shared picture travels with the model (*Send to
  library*, packs, exports). The command rewrites the files at once: undo doesn't bring them back.
- **Animals and creatures** without a skeleton of their own (Meshy rigs only people; a 3D creature
  from *Generate art* is unrigged) get a **rig template** in the model workshop: *Skeleton* picks a
  rigged model whose skeleton is stretched over this one and whose walk, idle, attack and hurt it
  plays. The starter library has six, made for it: **four legs** (wolves, dogs, boars, deer),
  **dragon** (four legs, a long neck and tail, wings that beat), **bird** (standing birds), **flyer** (bats, birds in flight), **blob** (oozes) and **floating**
  (ghosts, wisps). Each also has a *Die* clip (the four legs' since 0.37, the others' since 0.38),
  which a model plays once it maps `die` to it: four legs, a bird and a dragon fall onto their side,
  a flyer drops onto its belly with its wings spread, a blob runs out into a puddle (the snakes,
  worms and others on it sink flat too) and a floating body topples over (a tree falls, a fish
  lies on its side). *Turn it* makes the model face the front first (the front view shows its face).
  The model keeps its own file; the fit is worked out when it loads. When a joint sits wrong (a
  knee too high, a head too far back, a leg that bends in its middle), open **Joints of the
  skeleton** under *Skeleton* (or drag it on the **skeleton's picture** under the preview, since 0.36:
  the model at rest as a cloud of its points with its bones, seen from the *Front*, the *Side* or the
  *Top*; a joint dragged there moves at once, one step a drag, Shift finer; **Mirror** gives the
  right joints the left ones' moves): every joint of the template is listed by name with three numbers,
  how far it is moved across, up and to the front, in parts of the model's height (0.1 is a
  tenth of it). Drag a number or type one; the preview shows the model fitted again at once.
  Moved joints are marked *(moved)*; *Reset* puts one back where the fit puts it, *Reset all
  joints* all of them.
- **Generate art** makes 3D characters, creatures and items' models with Meshy ([Art and sound ›
  Generate art](10-art-and-sound.md#generate-art-with-meshy)), and adds clips to a model.

![The model workshop: the wolf in the 3D view with its skeleton over it, its walk stopped at a moment; below, the preview as the game draws it and the clip of each animation](../images/editor-model.webp)

### Making an animation

An animation of a model is a **clip**: poses set at moments of a strip of time, between which every bone turns evenly from one
to the next. Since 0.47 you make clips in the model workshop, in the 3D view at its top (*From every side*). It works for every model with
a skeleton of its own, people and animals alike; a piece uses the clips of the figure that wears it, and a model animated by a rig template has the template's.

![Making a clip: the hero's right arm was raised at a quarter second, and pasted mirrored at three quarters the left one is; under the buttons the strip of time with a row of keys for each bone](../images/editor-clip.webp)

1. **Start.** Type a name under *Make a clip*. *New clip* starts one second long from the standing pose, with a key of every bone at its
   start; *Copy of …* starts from the clip shown. A clip that came with the model is never changed: copy it and change the copy.
2. **Go to a moment.** Drag along the strip, or click it. It keeps to the clip's frames. *Length* is the clip's seconds (not shorter than its last
   key), *Speed* its frames a second: the steps the keys keep to and the speed the game draws it with.
3. **Pose.** Pick a bone (a click on the model, or on its row under the strip): the **gimbal** appears on its joint. A **ring** dragged turns the bone about
   one axis, an **arrow** dragged moves it along one: X red, Y green, Z blue, each with its letter. What is under the pointer lights up, and beside the pointer you
   read how far it went, in degrees or in parts of the model's height. *Shift* held makes it ten times finer, *Ctrl* goes in steps (15 degrees, 0.05 of the height).
   The gimbal is as large however near you zoom. A ring seen from its edge is a line: drag along it. An arrow that points at you is faint and can't be dragged: turn the view a little.
   *Gimbal* **Local** (as it starts) follows the bone's own axes, which turn with it, so for a forearm the ring round it twists it and another bends the elbow; **Parent** follows
   those of the bone it hangs on. The same in numbers: *Turned* X, Y and Z, degrees from how the bone rests, and *Moved*, parts of the model's height from its rest place.
   Pose the bones from the body outwards: the forearm goes with the arm.
   **Moving** is mostly for the hips; the game keeps a figure on its place, so only their up and down shows. Any other bone that is moved leaves its joint and
   what hangs between is stretched: for a jaw, a shoulder drawn up, a wing pulled out, rather than for an elbow. The arrows of a hand, a foot or a paw take the limb along instead.
   **A hand, a foot or a paw** is quicker dragged: picked, it also has a small square in the middle of the gimbal, and where you drag that the two bones above it follow, elbow
   and knee bent the way they are. It moves flat in the picture, so drag it from the front for up and sideways and from the side for forwards (a hand drawn
   across the chest from the front goes through it). A foot and a paw stay as level as they were, a hand goes with the forearm; beyond its reach the limb
   is stretched towards the pointer. *Place* X, Y and Z are the same in numbers: parts of the model's height from the floor between its feet, right, up and to the front.
4. **Key.** A pose is shown at once and kept only with *Key*, which sets a key for every bone posed at this moment. Moving the
   playhead and posing there before that leaves the pose behind. *Remove key* takes the picked bone's key away.
   ***Apply to all keys*** is for a pose that is wrong all the way through: what you changed at this moment is changed as much at every key the bone has
   (a bone turned, the hips moved, a hand or paw put elsewhere with the limb after it), in one step and without a key more. A clip carried over from another model has a key in
   every frame, so this is how to lift its arm or lower its head.
5. **Go on** at the next moment, and look at it with *Play*. The strip has a row for each bone with keys: a click on a key goes there and picks its
   bone, a key dragged moves to another frame. For a clip that repeats, paste the pose of its start at its end.
6. **Save clip** writes it into a file of its own beside the model, and ***Plays*** gives it to an animation (idle, wave, attack…): from then
   on the game plays it there. Models drawn from the same model file (a guard and a farmer of one body) have the clip in their lists as well: it is
   among the clips an animation can be given there and what fills a gap. None of them plays it until you say so; the line at the bottom names them.

**With something in its hand.** *Holds*, above the picture, lists the project's items that have a 3D model: the one picked is in the figure's hand (a shield on its
arm, a backpack on its back) as the game puts it, at every moment of the clip, so the hands of a bowman can be posed on the bow. It changes only the picture.

**Poses copied and mirrored.** *Copy pose* takes how every bone is turned at this moment, and where the hips are, out of whatever clip is shown:
the one you make or any other of the model, so a stance can come out of a clip you bought. *Paste* puts it at the playhead of the clip you make, with a
key of every bone. *Paste mirrored* changes left and right over: a raised right arm becomes the same raised left arm, so half a walk is
enough. *Mirror the clip* does that to the whole clip. Left and right are found by the bones' names (*LeftArm* and *RightArm*, *paw.L* and *paw.R*,
*Hand_L* and *Hand_R*); bones in the middle (hips, back, head) are mirrored in themselves, and a bone whose name has no partner is left as it is.

- A key holds only its own bone: a bone without a key at a moment goes on between the keys it has. When a pose should stand whatever comes
  later, copy it and *Paste* it where it is: then every bone has a key there.
- **Undo and Redo** beside *Mirror the clip* take back single changes of the clip, one by one (Ctrl+Z, and Ctrl+Y or Ctrl+Shift+Z, while the pointer is over
  the view or its strip; elsewhere these keys are the project's history as always). *Discard* goes back to what was saved.
- **The file** is `models/<model's file>_made.glb`: all clips made for that model lie in it, and the model lists it among its clip files. The
  model's own files stay as they are, so when a model is built or bought anew (the figure kit's too) your clips are still there. Saving is one step of
  the project's history: undoing it puts the file back as it was. Until it is saved a clip counts as unsaved work, and *Save all* saves it too.
- **Keep as made.** Clips out of a library often stand turned, so the game turns each clip of a person as a whole until its hips and shoulders face the
  front on average. A clip you make is not turned: it is shown as you pose it, and an animation given to it has **Keep as made** ticked in
  its row (*Animations*, beside the frames a second), so the game shows the same. A turn of the hips stays a turn, and a figure laid on its side lies as you
  laid it. Untick it to have the game turn that clip to the front too; the view then says by how many degrees. A copy of a turned clip, and a pose or the standing pose
  taken from one, look as they did there.
- *Edit clip* opens one you made before, *Delete clip* removes it (not while an animation plays it, on this model or on another that has it from the same file: the line says which).
- AI agents make clips with `clip_edit` and `clip_key` and look at them with `model_sheet` ([AI agents](13-ai-agents.md)).

### Carrying clips from another model

An imported animal without an attack, a figure from another program that is to walk as your hero does: since 0.47 a clip can be **carried over** from one skeleton to
another whose bones have other names and rest another way. The workshop's *Carry clips over…* (under *More clips*), or *Carry over…* beside a gap in
[What a model still lacks](#what-a-model-still-lacks), opens the window:

1. **From** says where the clips come from. Opened from a gap, the models that play that animation come first and the clip that does is ticked.
   - *This project*: **Clips of** picks any other model of the project with a skeleton and clips, also one on a rig template.
   - *The library*: the models of your [asset library](11-asset-library.md) with clips, as cards; *Find* looks through them by name, a click takes one, *Another model* goes back to the
     cards. It is read in the library.
   - *A file…*: *Browse…* picks a `.glb` anywhere on your disk: an animation from Mixamo or Meshy, any model with a skeleton and clips. A file of animations
     without a figure is fine (it is shown as its bones alone); one without a skeleton or without clips is refused, and says which. Mixamo gives `.fbx` files: save them as `.glb` in Blender first.

   Neither the library's model nor the file comes into the project: only the clips you carry over do.
2. **Which bone is which** is a table: each bone of this model, its partner over there, and how it was found: *same name*, *name alike* (`mixamorig:LeftArm`,
   `arm.L` and `LeftArm` are one) or *by shape* (the hips, the back, the head, and every leg and arm from the body outwards, so two skeletons without one
   common name still find each other). A name doesn't count where the shapes say otherwise. A bone without a partner stays as it rests on the bone it hangs on:
   mostly fingers, ears, extra joints.
3. **The two pictures** show the same moment of the clip shown, there and here. *Play* it, drag either picture to turn both. A limb that goes wrong is a wrong pair:
   click a bone, its row comes into view, pick another partner (or *unmapped*), and the picture follows at once. *Guess again* lets go of what you set.
4. **Clips to carry over**: tick them, and choose the animation each will play.
5. **Carry over** writes them into this model's own file of made clips (`models/<file>_made.glb`), with *Keep as made* on. From then on they are clips
   like those [made here](#making-an-animation): *Edit clip* changes them, *Undo* takes the whole step back. A name the model has already gets a number, unless
   *Replace clips made here* is ticked, which is what you want after correcting a pair. Models drawn from the same file (a guard and a farmer of one body) share these clips: what
   one of them got is in the others' lists too, and carrying it to them again only maps it. The line at the end says what was written and what was there already.

A table you corrected is kept with the project (not in the game), so the next clip from the same model needs no correcting again
(a library model is known by its id there, a file by its name and its number of bones, wherever it lies). Between two models with the same bones the window
offers *Share them instead*: nothing is copied, the animations play the other model's file.

What to expect:

- Every bone turns away from its rest pose as its partner does. So the nearer two bodies are in build and in how they stand at rest, the better it looks:
  animal to animal and person to person go well, a person's clip on an animal is a joke at best.
- **Nothing plants the feet.** The hips' movement is scaled to the model's height, but legs of other proportions make feet slide, hang above the ground or sink into it.
  Mend it in the clip editor: drag the paw or the foot back at the keys where it shows, or for the whole clip with *Apply to all keys*.
- **Other numbers of joints.** A wolf's leg has a bone more than the four-legs rig (its `Horselink`): the paws go together and the bone between has no
  partner. A back of five bones on one of two bends in fewer places.
- Limbs one of the two lacks (wings, a tail) keep their rest pose. Both models must face the front at rest.
- A model on a rig template can't get clips of its own; make them on the template.

For AI agents the same is `carry_clips` ([AI agents](13-ai-agents.md)).

### What a model still lacks

The game asks a figure for more than walking and standing: the blow of the weapon in its hand, the work it is seen doing, sitting, lying, falling. The block
**What this model still lacks** in the model workshop (since 0.47) lists what this project asks of this model and it hasn't got, and how to give it:

- **What is asked.** Every figure: walk, idle, attack, hurt, die. Besides, what your project makes of the characters with this model: the attack, stance and
  guard of the weapons and shields they hold, their work, seats, beds and loads on the maps, also at the stops of their day. A body the hero can have is
  asked for every weapon and shield of the project, sneaking, running, bare hands, felling and mining, and what can be sat or lain on. Each gap
  says who asks and **what the game does meanwhile**: most have a stand-in (a bow without its shot plays the plain attack), a missing `die` has none.
- **Use …** appears when the model's files hold a clip whose name fits: one click maps it. **Map a clip** picks any other.
- **Make it** starts a new clip of that name in the 3D view, from the standing pose ([Making an animation](#making-an-animation)); with *Save clip* the
  animation plays it.
- **Carry over…** takes it from another model, whose skeleton may be another one: the models that play it come first
  ([Carrying clips from another model](#carrying-clips-from-another-model)).
- **Bones** the game looks for by name are listed too: the hands (*RightHand*, *LeftHand*) that hold things, the back (*Spine*, *Chest*) for a backpack and a
  two-handed weapon, the hips (*Hips*, *Pelvis*) for a weapon put away, the head for portraits. A missing one is said with what isn't shown then; it
  counts only when somebody with the model holds something. Bones are added in a modelling program.

A model that has everything is one closed line; inside, *Other animations the game knows* are those nothing asks this model for yet. The list is no check: the
Problems page doesn't have it. Props' models and pieces have none. A model counts as a figure when a character has it, the hero can have it, or its
skeleton has limbs and no prop is drawn as it.

### Pieces: hair, outfits and shown equipment

A figure doesn't have to be one model. A **piece** is a 3D model that other models wear: hair, a
beard, an outfit, a helmet, a cloak. It has the same bones as the figure (matched by name), so the
game draws figure and pieces in one pose, and they move together in every animation.

In a 3D model's form:

- **Piece › Worn by other models** makes it a piece, with:
  - its **slot** (`outfit`, `hair`, `beard`, `headwear`, `cloak` or a name of your own): a figure
    wears one piece per slot;
  - its **style** (`leather_armor`, `hair_ponytail`): what it is across figures, each of which has
    its own piece of the style;
  - the figures it **fits** (none listed: every figure);
  - the slots it **hides** while worn (a helmet hides the hair);
  - **Offered**: the character creator lets players choose it.
- **Own pieces** on a figure: what it wears unless something else says otherwise.
- **Figure height**: for a figure whose file holds only its head (the clothes are pieces), the
  standing height in the model's own units, so the game knows how tall the whole figure is.

What a figure wears is decided in this order, each replacing the one before in the same slot: the
figure's **own pieces**, the pieces **chosen** for the character (the character editor's *Pieces*,
the creator's *Hair style* and *Beard*), and its **equipment**: an item whose form says *Shown as*
a style puts that style's piece on the figure while it is worn in the clothing, body armour, feet,
hands, cloak or head slot. So a hero who puts on plate armour and a helmet looks it.

Colour features work across figure and pieces by name: *Hair* colours the hair, the beard and the figure kit's brows,
*Clothing* the outfit and the hood. A piece takes the figure's default for a feature (an orc's
green skin on the hands of its clothes).

#### A piece that doesn't sit right

Since 0.47 a helmet that sits too low, a beard a little beside the chin or a cloak too near the back is put right in the piece's own tab, without a modelling
program. In the view **From every side** the piece is shown on a figure, with the **gimbal** ([Making an animation](#making-an-animation)) on the bone that carries it, seen near (*As the game sees it* shows the whole figure):

1. **Seen on** chooses the figure: one of those the piece fits.
2. **Move it.** An arrow of the gimbal moves the piece along one axis, a ring turns it about one; or type the numbers: **Moved** (along the bone's X, Y and Z, in parts of the
   figure's height: 0.01 is about 2 cm on a person, and as much in proportion on a halfling), **Turned** (degrees) and **Size** (1.1 = a tenth larger, about the bone's joint). *Gimbal* **Local** follows the piece as it is
   turned, **Parent** the bone. Another bone picked is the one it is set by from then on; the piece stays where it is.
3. **Fitted for** says whom this is for. **Every figure**: all that wear the piece. **NAME alone**: that figure gets a fit of its own, beginning as the piece sits now, and the others stay as they
   are; clicking *every figure* there gives its fit to all.
4. **Reset** takes a figure's own fit away, so the piece sits as on every figure; pressed for every figure, it sits as it was built.

Look at it in a clip too (the list under the view): the piece goes with its bone. The game, its portraits and every picture in the editor draw it so. Cloth that swings goes on swinging from
where it now hangs. The piece's file is never changed, each change is a step *Undo* takes back, and the fits are written in the piece's definition (*Moved on its bone* in its form: `part: (fitted: [(body, bone,
offset, turn, scale)])`; no body = every figure, no bone = the one that moves most of the piece). It moves the piece as a whole; its shape is the file's.

#### A build of your own

Since 0.47 a figure is made stouter, slimmer or broader in the shoulders in its own tab, without a modelling program: the smith gets a blacksmith's arms, the innkeeper a belly. In the view
**From every side** click a bone. Two bars lie across it, **W** for its width and **D** for its depth:

1. **Drag a bar's end** outwards to make the flesh round that bone wider, inwards to make it narrower; the number is shown beside it. *Shift* goes ten times finer, *Ctrl* in steps of 0.05. A bar that
   points straight at you can't be dragged: turn the view a little. Or type the numbers under **Proportions**: 1 is as built, 1.2 a fifth wider, from 0.5 to 2. The slim figures of the starter
   library use 0.82 to 0.93, so small numbers go a long way. Width is sideways and depth front to back as the figure stands at rest; for a bone that runs sideways, such as an arm held out, width is up and down.
2. **Mirror to the other side** (on at first) gives the bone of the same name on the other side the same numbers: both upper arms together.
3. The bones you changed are listed with their numbers; a click picks one. **Reset** puts the picked bone back, **Reset all** the whole figure.
4. **Save as a new build…** makes a model of its own out of it, on the same file: give it a name (*Stout*; its id is then `hero_stout`). Its clips, colours and clothes go along, every piece that
   fits the first figure fits the new one, and where the character creator offers the first it offers the new one too. **Offer it in the character creator** (ticked at first) taken off keeps it out of there: no race
   lists it and only the characters you give it to have it. (Later it is put in or taken out under the bodies in the race's tab.) *and leave … as it was* (ticked at first) gives the figure you started from the proportions it had before.
   Then choose the new model in a character's **Look**.

Only the flesh changes; the joints stay where they are. So every clip fits, hands hold things where they did, and outfits, plate and cloaks worn on the figure widen with it. The picture shows the
figure in its own clothes: look at it in a clip and from behind too, since wide arms can touch a wide chest. **How long a bone is can't be changed**: that would move the joints, and every clip with them. (A
smaller or taller figure is its *Height*.) The model's file is never changed, each change is a step *Undo* takes back, and the numbers are in the model's form as *Build: bone scales*
(`bone_scales: [(bone, width, depth)]`).

#### Figures of the starter library, changed

The people, most of the creatures and what they wear in the starter library are made by the **figure kit**, scripts in the R(ust)PG repository. They open in the workshop like any other model, and since 0.47 a
block there, **Made by the figure kit**, says what was changed by hand on what the scripts built:

- the **clips** made in the editor, and the animations that play another clip than the kit gave them (many figures of the starter library already come with a few made in the editor: standing ready with a bow or a spear);
- the **pieces** of the kit moved on their bone for this figure (on a piece's tab: the figures it is moved for);
- the **proportions** that aren't the ones the kit gave it (a slim figure of the cast is built with narrower bones: that is no change).

Each has **Put back as built**, one step that *Undo* takes back. For the clips it gives the animations the kit's clips again; the clips made in the editor stay in their file (`models/<file>_made.glb`), to be
played again or deleted there. A piece moved for every figure sits as built on this figure alone; its own tab puts it back for all. A model that isn't the kit's, also a build you saved as a model of its own, has no such
block. (What the kit built is known to the editor from its own version: a figure taken from a much older starter library may show as changed what the kit has changed since.)

For those who build the kit: **its scripts stay the source, and a rebuild keeps these three**, with the clip files, the builds saved as models of their own, and their places among the bodies of the races and of the
pieces. Whatever else is changed in the form of a kit model (its name, height, colours) is written anew by a rebuild: that is changed in the scripts (`scripts/art/kit/README.md`).

The 3D models' own tab (*Show all* in the Project browser) sorts them into playable figures, figures,
pieces and rig templates.

**The figure kit.** The starter library's people are built this way. Since 0.41 the bodies and
what is worn on them are **low-poly meshes** modelled directly (shoulders with a rounded cap and an
armpit, arms that taper and swell by build, hands with a thumb and four fingers that close round
what they hold), and the gear, hair and headwear of the kit's own heads are rounded meshes made from
their voxels; before 0.41 everything was sculpted in voxels and smoothed, as the kit's own heads
and the creatures still are. The shade of their folds and hollows is baked into the models' vertex
colours, under the flat colours that colour features change:

- **The human man and woman** (since 0.41) are no longer the kit's: they are base meshes made for
  the starter library (a painted texture, a rig with its weights and twenty clips of their own:
  idle, walking, running, sneaking, a hit, dying, the sword's slash, the hammer's swing, a thrust,
  a bow shot, a punch, casting, a stance with a weapon drawn, two parries, sitting upright, sitting
  with a drink, lying down, fishing and a jump). The kit dresses them: every outfit, a cloak, the
  hair styles, beards and headwear are made for those bodies and heads; their skin takes every skin
  tone of the creator through a **masked** *Skin* feature (the painted skin keeps its shading; the
  painted underwear shows only where nothing is worn, as with a loincloth); a figure of the cast built
  broader or slighter has **bone scales** of the same body, so everything worn follows; the hands
  close round what they hold (the definition's **Grip point**). Felling a tree plays a two-handed
  chop made for each body (both hands on the haft, the axe lifted over the right shoulder and brought down into the trunk in
  front), and mining the hammer's swing aimed at a rock face in front (the body upright, the blow at
  the waist's height, not into the ground), each with its stroke mark. Since then the **dwarves,
  elves, halflings and gnomes** are made the same way from their own base meshes; heights
  agree between them (an elf stands a little shorter than a human). The cloak, the robe and the dress swing
  on every race (*Cloth that swings*): the cloak's sides fall behind the arms, so a hanging or
  swinging arm passes in front of its edge, and on the short races it ends above the ankles. Long
  hair and the ponytail lie over the back of every outfit, the plate's backplate included. Hair and
  beards have body: thick locks over the head, long hair a mass of locks falling from the back of the
  head, a long beard a body of hair over the chest (a dwarf's down to the belt). The hood covers
  pointed ears; the helmet covers them where it can stay its size, else they come through holes. Every body lies in a bed with its own **sleep** clip, its head on the
  pillow, in its clothes only: armour, helmet, hood, cloak and weapons come off in bed (worn items
  of the clothing slot stay on; without one, the look's or the body's own clothes show; there is no
  nightshirt piece), while someone seated keeps everything on. The children of the cast stand on the halfling bodies. The **orcs, tieflings and
  dragonborn** too have base meshes of their own: a tiefling's horns come through its hair, hood and
  helmet; an orc's tusks stay clear of its beard and its helmet leaves the face open; a dragonborn
  has no hair or beard, an open helm above the eyes and a hood open over the snout. Orcs
  choose among greens for their skin, tieflings among reds; a dragonborn's ancestry colours it, and
  an elf of the drow lineage always has the drow's dark skin (the *Skin* row is gone while that lineage is picked). A
  beard grows on the face only and stops at the jaw's angle, so the side of the neck stays bare.
- **Heads** of the races: since 0.40 the playable races' (elf, dwarf, halfling,
  gnome, orc, tiefling, dragonborn, each a man and a woman; the humans' above) are made from sculpted reference
  heads with real faces, jaws and necks; a tiefling's horns are dark brown, darker at the tips, and
  keep that colour whatever skin the character has. The goblins', the troll's, the skeletons' and
  the other monsters' heads are the kit's own heads, still sculpted in voxels and smoothed (their
  faces are painted in that step). Every playable head has its own hair
  styles, beards (the men) and headwear built round it (a dragonborn wears headwear only). The
  playable races are all on base meshes now (above); these heads remain for the orcs and the
  monsters of the kit.
- **Tails:** tieflings have a long, thin tail with a spade at its tip, dragonborn a thick one tapering
  to a point, in the skin's or the scales' colour. A tail swings a little as the hips turn; robes,
  dresses and cloaks hide it, and it comes through shorter clothes and the plate. The people of the
  cast on these bodies have it too (not the satyr).
- **Outfits:** clothes, leather armour, chain mail, plate armour, robe, apron, smith's apron,
  dress, tabard, doublet, rags, loincloth and a skeleton's bones, for each build that wears them;
  since 0.41 for each head of the kit too (`kit_clothes_orc_f_medium`: the collar round that head's
  neck), and each base-mesh body and each of its builds has its own (`tiefling_f_clothes`,
  `tiefling_f_heavy_clothes`).
  The plate armour of the base-mesh bodies is a Meshy-made suit of plate (cuirass, pauldrons,
  tassets, greaves and sabatons in one piece, with plate gauntlets round the fists) fitted to each of
  the 18 bodies and their 36 strong and heavy builds by the kit's `meshyarmour.py` (on a build the cuirass,
  pauldrons, arm and leg plates are widened to its chest, belly and limbs before they are fitted); it is steel as painted, one steel throughout, and takes
  no clothing colour. A woman's breastplate is one plate with a ridge and a waist; halflings and
  gnomes wear it thinner.
- **Head pieces:** five hair styles, two beards, a helmet, a hood, a straw hat, a baker's hat and
  a wizard's hat, for each playable head and for the two sizes of the kit's own heads; the men of
  the playable races have a sixth style, *Shoulder length* (`hair_shoulder_length`). On the
  playable heads the short and long hair, the women's ponytail (a braid), the shoulder-length hair,
  both beards (a dwarf's long beard braided, with rings), the bun, the mohawk (a narrow crest from
  the hairline to the nape), a man's ponytail, the hood (except the dragonborn's) and the helmet
  (open-faced) are Meshy-made
  pieces fitted to each head by the kit's `meshyhair.py`: the moustache sits under the nose of
  that head, horns come through the hair and the helmet, the tusks stay clear of the beards. The
  helmet is steel: it is placed and sized as a whole on each head, never bent, so it keeps its
  shape (rounded skull, riveted brow band, cheek plates, nasal bar) and its steel matches the plate's;
  horns and pointed ears come through clean, rimmed holes, and a dragonborn's is an open helm made
  from it with a neck guard.
  The hood is wool with a short shoulder cape and a gold clasp, its face opening wide enough to show
  the face from the front: worn with a cloak, the cape goes under the cloak and the hood comes out of
  the cloak's collar; alone, it lies on the shoulders. It hides the hair, beards come out below it, a
  tiefling's horns come through it, pointed ears are under it, and it takes the clothing colour. The
  hats are the kit's own.
- **Cloaks:** cloth lying on both shoulders, closed at the throat by a gold brooch and open below
  it, falling loosely and straight to just above the ground (the playable races' bodies; on the
  short races above the ankles); the hood's cape goes under its collar.
- **Items** (since 0.36.1): every item of the starter library has a model (since 0.41 a rounded
  light mesh made from its voxels: round grips and shafts, bevelled blades, heads and guards, rings
  as rings; the same size and grip as before), built by
  family (potions and vials, scrolls and books, food, coins, gems and
  jewellery, keys, wands and staffs, bags, rope, lights, adventuring gear, armour and clothes
  folded, ammunition, instruments, tool kits, herbs and materials, weapons, magic oddments, mounts and ships): about
  660 small files in 22 MB, drawn on the ground and in the hands
  ([Database › Items](05-database.md#items)).

The 108 figures of the cast are definitions over these: a baker is the human head with an apron,
a baker's hat, a short beard and pale clothing. Together (since 0.41 without the old figures of the playable races, their builds and pieces) 1,191 files in 308 MB in the example
(the starter library 1,704 in 335 MB, with every creature and item model) that share one file of
animations (with a fall for `die`: backwards, or onto the face for the figures with a tail; a
prop carried in both arms; a spear or polearm held upright at the hip out of a fight). Their sources are scripts in the R(ust)PG repository (`scripts/art/kit`, with a
style guide), not generated art: a new outfit, hat or townsperson is a change there and a rebuild.

**Creatures.** The library's animals and monsters come from the same kit:

- **Creatures** (58 files, 9 MB; each falls in its rig template's *Die* when
  defeated): farm animals, wolves, bears, big cats, horses, deer,
  elephants, crocodiles, dragons, griffons, spiders, scorpions, snakes, worms, sharks, bats, birds,
  slimes, ghosts, elementals, walking trees, mimics and more. They are unrigged models animated by
  the rig templates (see *How characters look* above). Since 0.41 most are light meshes modelled
  directly (1,000 to 10,600 triangles); the centaur, the drider, the earth elemental, the worm, the tiger,
  the snake and the cobra are still sculpted voxels.
- **Meshy animals** (the wolf, the dire wolf, the winter wolf and the hell hound, the first of them; then the cat): a rigged
  model made with Meshy, not a rig template's creature. One file (`models/wolf.glb`, about 0.9 MB: the mesh and a
  1024-pixel colour picture) with its own skeleton, the clips of the animal (`models/wolf_clips.glb`: a walk, a calm
  standing loop, a lunge and bite, a flinch, a death) and one picture each for the kin (a darker, a white and a red
  one: the definition's *Texture*; a painted model has no colour features). The attack and the flinch are made
  by `scripts/art/kit/meshy_quadruped.py` on the animal's own bones, which also stands the model on the ground,
  keeps its feet on it in every clip and sets the walk's pace; it runs again on any four-legged animal of
  Meshy's creature rig (`scripts/art/kit/README.md`, *Meshy animals*). This is library content: a creator's own
  Meshy animal is imported with `import_model` and given those clips the same way.
- **The bat** (the bat, the giant bat, the vampire bat, the swarm of bats and the cloaker) is a Meshy animal that Meshy could
  not animate: `scripts/art/kit/meshy_flyer.py` makes its clips by turning its bones (`bat_idle`: hovering, `bat_fly`: the walk,
  `bat_attack`, `bat_hurt`, `bat_dead`, and `bat_sleep`, a bat hanging head down by its feet with its wings wrapped round its belly like a cloak: its feet are about a tile, 30 px, above the ground, so place it under a beam, a branch or a ledge). It always flies: the idle, walk, attack and
  hurt clips hold it at a hovering height above its shadow (about three quarters of its height, so that the wings' downstroke
  clears the ground; also in fights). `bat_sleep` is in the clip file but no definition plays it; to use it,
  add `(anim: "sleep", clip: "bat_sleep")` to the model's clips (`sleep` is one of the model's extra animations),
  or point a bat's `idle` at it for a bat that hangs asleep in a cave. The script runs again on any other winged animal of this
  kind of file (`scripts/art/kit/README.md`, *Meshy animals*).
- **The cat** (the cat and the ginger cat) is a Meshy animal too, with Meshy's own clips and two made for it:
  `cat_idle`, `cat_run` (the walk: a trot at the pace the cat moves), `cat_dead`, `cat_attack` (a crouch, a spring forward and a swipe with one
  outstretched paw, the blow at 0.46), `cat_hurt`, and `cat_sleep`, a cat curled up asleep. `cat_sleep` is in the clip file but no definition plays it; to use
  it, add `(anim: "sleep", clip: "cat_sleep")` to the model's clips, or point a cat's `idle` at it for a cat that sleeps in the sun.
  The ginger cat is the model `cat_ginger`: the same file with an orange picture (*Texture*). The cat is 14.5 px tall, as the kit's was.
- **Creature models** (187) name one of these files, a height and the colour of its one colour
  feature (*fur*, *skin*, *feathers*, *body*): a polar bear is the bear in white, the ten kinds of
  dragon are one file in ten colours.
- **People-shaped monsters** (80) are figures like the cast: giants, golems, devils, angels,
  undead. Winged ones wear *wings* as their cloak piece (the feature *wings* colours them).
- **Size:** a monster's *Size* (its SRD size class: 50 for Tiny up to 300 for Gargantuan) scales
  its model, so the model's height is the height at size 100. A character of your own that uses
  the horse's model wants *Size* 150 like the library's horses.
- Some monsters stand in for others of a similar shape (a hydra uses the wingless dragon).
- In thumbnails and cards the editor pictures long animals (a wolf, a horse) from the side and
  everything else from the front.

### Weapon animations

What a character does with its hands depends on what it holds: a spear thrusts, a bow is drawn, a
shield is raised. **Items name animations** (an item's *Animations*: what is played
*attacking*, *standing*, *walking* and *blocking* with it) and **models map the names to clips**
(the animations in the model workshop, under *Its other animations*). The standard names:

| Kind | Names |
|---|---|
| Attacks | `attack_1h` (slash), `attack_2h` (overhead blow), `attack_thrust` (spear), `attack_bow`, `attack_crossbow`, `attack_cast` (spell), `attack_unarmed` (a punch: bare hands) |
| Standing | `idle_1h` (a guard stance), `idle_2h`, `idle_bow`, `idle_spear` |
| Blocking | `block_shield`, `block_weapon` (a parry), `block_2h` |

An item's empty names are **estimated** from its kind: bows shoot (`attack_bow`, standing
`idle_bow`; crossbows `attack_crossbow`), long two-handed weapons thrust (`attack_thrust`,
`idle_spear`), other two-handed ones swing overhead (`attack_2h`, `idle_2h`), other weapons slash
(`attack_1h`, `idle_1h`, parrying with `block_weapon`), shields block (`block_shield`; a lantern or
torch in the left hand doesn't). The attack and walk come from the weapon, standing from the weapon
and else the left-hand item, blocking from the left-hand item and else the weapon. **Only in
combat**: out of it characters stand and walk relaxed (the plain `idle` and `walk`; with a long
weapon in hand `rest_spear` and `walk_spear` where the model has them, the figure kit's people
holding it upright at the hip), and a one-handed
melee weapon with a 3D model hangs at the left hip, a two-handed one held in the fist (*Grip*: a greatsword, a
greataxe, a maul) is slung across the back; ranged weapons, long ones (a
*Reach* above 1.4 tiles: spears, polearms, carried in both hands while the left is free), shields
and tools stay in the hands ([Gameplay › Health and combat](09-gameplay.md#health-and-combat)). A model without
the named clip plays its plain animation (`attack`, `idle`, `walk`), so items and models can be
added in any order.

Attacks and blocks have a **hit point** (*hit* beside the frames per second): where in the clip the
blow lands or the guard is up (0.42 when not set). A fight's attacks play the whole attack clip once as their
roll is made, the attacker facing its target. The rules decide the attack on the roll (hit points, conditions,
death, the log), but what is seen and heard of it comes at the hit point, when the blow lands: the damage number or
"miss", the hit sound, the target's white flash, its `hurt` clip and health bar, the fall of a figure it fells (which
stands until then); a shot or a thrown weapon leaves the hand there (a thrown one is seen in it until then) and shows
what it does when it arrives, a thrown weapon's pile on the ground with it. A question the player answers about an
attack (Kill or Knock out, Divine Smite, Shield or Parry) is asked before the swing, which starts on the answer. The hero
plays their `hurt` clip and flashes white as creatures do; knocked down in a fight, their fall plays within about a
second (a longer `die` clip faster) and the fight waits for it, and standing up at their turn plays the fall back. A character run by the computer makes its next move when
its clip is over and what its attack shows has been shown (not with `turn fast`, which shows everything at once). A
spell's attack plays none. A prone figure keeps what is in its hands as it falls and lies; an unconscious or dead one
lets go.

**Clips are shared between models**: *Shared clips › Copy clips* in a model's form (pick a model)
plays the other model's animations from its clip files, fitted to this model's bones when it loads
(same bone names, as all of Meshy's rigs have): the hand and shoulder angles and the body's
proportions are this model's own. Animations the model maps already keep their clips. *Generate art
› 3D model clips* buys more clips for a model from Meshy's animation library. In the example the
hero has nine weapon animations (`attack_2h`, `attack_thrust`, `attack_bow`, `attack_cast`,
`attack_unarmed`, `idle_1h`, `idle_2h`, `block_shield`, `block_weapon`), and every other
person of the example and the starter library shares them: a guard with a sword and shield stands in
a guard stance and raises the shield, an archer draws the bow; one-handed attacks use each model's
own slash.

**Equipment** is real: a character's weapon, armor and clothing count in combat, and an enemy drops
them when defeated. **What it holds is in its hands**: the weapon, the left-hand item (a shield, a
lantern, a torch), a tool while it works (the fisher's rod, the farmer's hoe) and a prop it carries,
each at the hand bone. Items with a **3D model** ([Definitions › Items](05-database.md#items)) are
held as that model by their hold style (in the fist with the handle across it, upright, hanging or
strapped to the forearm); an item without a 3D model isn't shown in the hand. Worn armour and clothing show only in the model's art.

**Carrying props**: the *Carry prop* action and the scripts `carry(target, prop)` /
`stop_carrying(target)` / `player_carrying()` let the player or a character carry a prop (a crate, a
basket) in both hands. While carrying, the weapon and left-hand item aren't shown and the player
can't attack (*Put down what you carry first.*). What the player and the characters carry is saved
(a loaded game shows a porter with their crate without the event that gave it running again). A
placed character can start out carrying: its *Carrying* field (Inspector, *Daily life*) names the
prop, which it then holds from the first time the map is entered, like the example's dock workers
Wat and Brannoc with their crates on the harbour.

## The character workshop

![The character workshop](../images/editor-builder.webp)

A character's tab has the **character workshop** above its form. On the left the figure as the game
draws it, with what it wears and holds: seen from the *Front*, *Left*, *Back* or *Right*, or
*Turning*, and *Walk*, *Idle*, *Attack*, *Hurt* or *Die* (its fall, then lying; a model without a die clip stands). On the right:

- **Model**: its name, and *Change…* for cards of the project's figures (searched; the id small under the
  name, since 0.45: many are called *Slim* or *Strong*); another model
  has other colours and pieces, so the ones chosen for the old one go. **Build** beside the search
  (since 0.42) shows the figures in a build of their race: *As made* (each as its model is), *Slim or
  sturdy* (the race's first body), *Strong*, *Heavy*. In a build a figure made on a race's body (the
  villager and the wizard on the human's slim one, the guard on its strong one) is that race's body
  of the build wearing the figure's pieces by their style (the wizard's robe and hat cut for the
  heavy body); a figure of no race's body (the troll, the skeletons) or of a race without the build
  is left out, and what its model has besides its pieces (the elder's slighter bone scales) stays
  behind. Editor scripts: `char build strong|heavy|first|-`, `char preset ID`;
- **Random colours**: an offered colour for each feature;
- **Start from…**: the project's other characters with their pictures (searched); the one clicked
  lends its look, its model, pieces and colours, as one step (what this character wears, its name
  and everything else stay its own). Below them **From the asset library** (since 0.36): the
  library's characters, the SRD's monsters among them, with their pictures (they fill in as the
  list is scrolled); the one clicked lends its look and what it wears and holds, and the models,
  pieces and items that takes come into the project with it;
- **Pieces** (when the model can wear some): per slot the model's own piece, *None*, or another
  that fits it ([Pieces](#pieces-hair-outfits-and-shown-equipment));
- **Colours**: for each colour feature of the model and its pieces, *As drawn*, the feature's
  colours and any other colour;
- **Wears and holds**: a box per slot with the item's picture (weapon, left hand, head, body,
  clothing, backpack; *More slots* for a tool, ammunition and what is worn besides); a click offers
  the items that go there, searched, and *Nothing*. They count in play; an item that is *Shown as* a
  style changes the figure.

Each change is a step of the history. What it carries (not shown) is in the form's *Gear*.

**The whole character** (since 0.36), under the look: the character as one document. **Rules**
(its stat block or class, hit points, armour class, challenge; hostile or not, its faction),
**Day** (which placed ones have a daily schedule, a route or work they are seen at), **Talk** (its
own events, in words), **Shop** and **Loot**, then **Where it stands**: every placed one on every map
with its tile and what it has of its own there (its events, a shop, loot or stat block of its own);
a click opens that map with it selected. Its own settings are changed in the form's sections
below; what a placed one has of its own on its map. Editor scripts: `char doc`, `char goto K`.

**Placed characters with their own look**: select one on the map; the Inspector's section *Their
own, instead of the definition's* holds its own look, equipment and carried items. Left empty, the
definition's count. A whole village can share one *villager* definition while every villager wears
other colours.

## New characters

*New…* (**Ctrl+N**) › *Character*: a name, and how it starts: *blank*, *as a copy* of another, or
*as one of the asset library* (the library's characters, the SRD's monsters among them, with their
models). Then pick its model and look in the workshop. A model of your own comes first: *New…* ›
*3D model* › *from a file* (a rigged `.glb`: Meshy, Blender, Mixamo…), or
[Generate art](10-art-and-sound.md#generate-art-with-meshy) for a 3D character (*a woman* picks the
women's clips; *Add to project* makes the model and the character with a person's speed and
hitbox). Then set the character's behaviour and its stat block in the form (a new character
starts with the SRD's commoner).

## The character form

| Section | Settings |
|---|---|
| **Basics** | Name; **Description** (shown in the bestiary once the player has defeated one); race; faction ([Factions](#factions)); **Behavior** (*Static*, *Wander* or *Chase foes*, below); **Takes part in fights** (a *combatant*: it has hit points, can be hurt and attacks, all by its stat block; off = a bystander nothing harms: children, the beasts of the yard; on the player's character off means a game without fights); **Hostile**; **When it turns hostile** (since 0.46: *Fights*, *Flees* or *Flees when hurt*, [below](#who-fights-and-who-flees)); **Walking speed outside fights** in pixels per second (a tile is 32; fights move it by its stat block's speed in feet) |
| **Look** | The look the workshop above edits (model, pieces, colours; **Size**: in percent of its 3D model's height, times its race's size: the figure, what it holds and its hitbox; every placed character of the definition, and the player when it is the player character, gets it; the starter library's realistic hero and elves are 115 %); a drawn **Portrait** for dialogs and **Moods** ([below](#dialog-portraits-and-moods)); a **Light** it carries (a lantern; placed characters can carry their own instead); hitbox |
| **Rules** | The **Stat block (SRD 5.2.1)**: what it is by the rules, from a template or by hand ([below](#stat-blocks)), its XP what the player gets for defeating it; a class and level; its **Body weight** in pounds, what its body weighs when it is carried as a party member who died (0 = by its size: Tiny 8, Small 60, Medium 150, Large 500, Huge 4,000, Gargantuan 20,000; since 0.44, [Gameplay › Death in the party](09-gameplay.md#death-in-the-party)) |
| **Gear** | Equipment and carried items (the workshop's *Wears and holds*), *Gear can't be changed* (for animals and creatures as companions), **Loot** (what it drops, [Objects and zones › Loot](04-objects-and-zones.md#loot)), **Shop** (makes it a trader, [Merchants](#merchants)) |
| **Events** | Events every copy runs ([Events](07-events.md)) |

### Monsters

The asset library has the SRD 5.2.1's **330 monsters** as characters (since 0.42; the SRD 5.1's
before; ten beasts that only swim are left out until the game has water to swim in: [SRD 5.2.1 rules](19-srd-rules.md#what-the-library-still-lacks)), from the aboleth to the zombie (the beasts, undead, dragons, giants, fiends… and the
humanoid NPCs), with their whole stat block as the document writes it: size and type, abilities,
armor class, initiative, hit points, speeds, saving throws and skills, resistances and immunities,
senses, languages, gear, attacks and Multiattack, challenge and XP, and the texts of their traits,
actions, bonus actions, reactions and legendary actions. The lycanthropes and the vampire are one
character each (the werewolf…) with their animal and other forms as characters of their own
(`werewolf-wolf`, `vampire-bat`, `vampire-mist`) that the *Change shape* events switch to.
Monsters 5.2.1 renamed kept their look under the new id (`thug` is the `tough`, `veteran` the
`warrior-veteran`, `acolyte` the `priest-acolyte`, `kobold` the `kobold-warrior`…); those it no longer
has (the drow, duergar, lizardfolk, deep gnome, the swarms of beetles,
centipedes, spiders and wasps) left the library; the diseased giant rat came back in 0.45 as the game's own. Monsters attack the player
(*Hostile*, *Chase foes*); humanoids live among others unless they are evil. Their look is a library
model where one fits (wolves, bats, skeletons for undead, the slime for oozes, the guard, bandit,
noble and priest models for those NPCs), else the **mannequin**, drawn at the creature's size (Tiny
50 %, Small 75 %, Large 150 %, Huge 200 %, Gargantuan 300 %) until models for the monsters come. *New…* ›
*Character* › *as one of the asset library* (search the name) brings one into a project; place it or name it
in an [encounter](04-objects-and-zones.md#encounters).

What acts in fights is the stat block's attacks, save actions and its **spellcasting** (the
casters: the priest acolyte, priest, mage, cultist fanatic, lich…, their spells cast innately as
5.2.1 writes them; a spell the library lacks stays in the text); the other traits and special actions (Pack Tactics,
breath weapons, Regeneration, legendary actions) are texts for now. Large and bigger creatures take
their space in fights (Large 2×2 tiles); flying monsters move at their flying speed.

### Stat blocks

A character can have an **SRD stat block**: the six ability scores, **armor class**, **hit points**
and **hit dice** (`2d8+2`), **speed** and **darkvision** in feet, the saving throws and skills it is
proficient in, its **languages**, its **challenge** rating and the **XP** it is worth.

- **Template**: the SRD 5.2.1's 26 humanoids (assassin, bandit, bandit captain, commoner, cultist,
  guard, guard captain, knight, mage, noble, pirate, priest acolyte, priest, scout, spy, tough,
  warrior infantry, warrior veteran…; goblins, kobolds and gnolls are fey and fiends in 5.2.1). Choosing one fills in the whole block and sets the character's *Experience*
  to the template's XP; change any field afterwards. Every character that takes part in fights
  needs one (since 0.42: the hit points, damage, defense and the like of the real-time fights are
  gone): one without fights as the SRD's **commoner**, and the project check says so with a fix,
  *Give it the commoner's stat block*. A new character starts with the commoner's.
- **Alignment** (since 0.42 one of the SRD's nine or *Unaligned*, a beast's; until then free text,
  which an older file still reads: the nine as words, anything else such as "any alignment" as
  *Unaligned*): shown translated in the bestiary. It changes no rule.
- **Size and type**, the **speeds** besides walking (fly, swim, climb) and the **senses** as the
  SRD writes them; the size scales the look of monsters made by the import.
- **Traits and special actions**: the SRD's texts (*Trait*, *Action*, *Bonus action*, *Reaction*,
  *Legendary action*), shown in the bestiary; what the fields below hold acts, the rest is text.
- **Initiative**: the block's own initiative modifier (5.2.1's *Initiative +7*): its initiative
  rolls add it instead of its DEX modifier (empty = DEX). **Gear**: the SRD's *Gear* line, shown on
  its sheet (what it drops is its *Loot*).
- **Attacks**: what it attacks with in fights: a name, the **attack bonus**, the **damage dice**
  with the modifier (`1d6+2`) and type, a melee **reach** and / or a **range** (normal / long, in
  feet; a tile is 5 ft), and **per turn** (Multiattack: how many attacks its Attack action makes).
  **Multiattack's parts** (since 0.45) say what that is made of when it isn't simply so many of any of its attacks: each part so many
  *Times* one of the *Attacks*, *Actions with a save* and *Spells instead* it names. "Two Claw attacks and uses Bite" is a part of two
  Claws and a part of one Bite (an action); "three Rend attacks, it can replace one with a use of Sleep Breath" two Rends and a part of
  one Rend or Sleep Breath. Two whole ways to choose from ("or it makes three Poison Ray attacks") have different *Way* numbers. What
  no part names takes the whole action. **Per turn** is then the number of attacks the parts hold.
  Templates bring the SRD's (the guard's spear, the bandit captain's three attacks); *Add attack*
  adds one by hand. Without attacks it fights with the weapon in its hand, else unarmed (1d4 +
  STR bludgeoning), with its proficiency bonus and STR (DEX at range or with a better finesse). An attack
  with a versatile weapon keeps its two-handed damage (`versatile` in the file, from the SRD's "or …
  if used with two hands"): used when the placed character holds a weapon and nothing in the left
  hand. The block's **size** sets its space in fights (Large 2×2, Huge 3×3, Gargantuan 4×4), and its
  **senses** text (blindsight, tremorsense, truesight, darkvision with their ranges) what it sees.
- **Spellcasting** (*Casts spells*): its caster **level** (a cantrip's damage grows with it), the
  **ability**, the spell save **DC**, the spell **attack** bonus, the **slots** per level as text
  (`4 3` = four 1st-level and three 2nd-level slots) and its **spells** by id with their level;
  **innate** ones need no slot and are cast at will or a number of times a day (*Per day*). The AI
  casts them in fights ([Gameplay › Health and combat](09-gameplay.md#health-and-combat)): its slots and daily uses
  come back at dawn. A spell the project doesn't have (or a story-only one) stays in the list and
  is never cast: add the spells from the library with the monster. Templates and the library's
  monsters bring the SRD's.
  Each attack's
  **on a hit** section adds **Damage** of other types (a dragon's bite: plus 2d6 fire) and
  **Effects**: a saving throw (or none) with its DC against a condition for some rounds (0 = until
  it ends; one round ends when its **Until** says: as the monster's next turn begins, when that turn is over, or on the
  target's next turn), and / or damage on a failed save (half on a success when ticked), and an **escape DC**
  for a grapple or restraint (the target's *Escape* action rolls against it), what comes **After** (below), and a **disease** (a
  magical contagion's id, *Rules › Contagions*) a failed save, or the hit without a save, gives the hero. Since 0.45 an
  effect can be **only** for a hit that drops the target to 0 hit points, which leaves it stable (a phase spider's venom),
  for a target of at most a size (**Largest size**), for an attack roll with advantage (a darkmantle), or for a charge:
  **After a straight move of** so many feet toward the target in the same turn (a boar: 20), and **Then makes the attack** names another of its
  attacks it makes at once (an allosaurus's bite). Extra damage has the same *After a straight move of* and *Largest size*. The AI runs in a
  straight line when that brings such a hit. **Off the target's maximum HP** lowers its hit point maximum on a failed save, or on the hit
  without one: *As much as the damage taken* (*Only damage of type*: a clay golem's acid), or dice, *On a successful save too*, and *Never
  below* a number; it comes back with a long rest or *Greater Restoration*, and at 0 the target dies. An effect without a condition can
  lay the *Buff* and *More banes* of its **After** alone (a save action too: a copper dragon's *Slowing Breath* takes reactions, half the speed and
  either the action or the Bonus Action), and a grapple says how many **Creatures it holds at once** (a roper's six tentacles): a mummy's **Curse**, whose *What it does* can keep hit points from coming back, take dice off
  the maximum every 24 hours and spoil long rests. The SRD
  monsters bring theirs (a wolf's bite: prone when it hits a Medium or smaller foe).
- **Special abilities** (since 0.32): **save actions** (a name, an area: a cone or line (its *Width*: 0 = 5 feet) from the
  edge of the creature's space, a sphere or cube at a point in range, a sphere *around itself*, or one creature in
  range; the saving throw and DC, damage dice and type with *half on a save*, a condition for some
  rounds and *until* when (as above; 0 rounds = until it ends: the target stands up, escapes (**Escape DC**), makes a save
  it repeats, or the fight is over), what comes **After** (since 0.45), **Concentration** (it ends with the creature's), *recharge* 5 = *Recharge 5-6* or uses a day, *legendary only*; since 0.45
  also **More damage** of other types (a salamander's coils), **Takes its Bonus Action** (a basilisk's gaze), **Off the target's maximum HP** (as an attack's effect; a wight's *Life Drain*), **Largest size**,
  **Only on a target that is** one of those listed (*Grappled by it*: a chuul's tentacles; *Charmed by it*: a succubus's kiss; *Willing*, *Grappled*,
  *Restrained*, *Incapacitated*: a vampire's bite; an empty list: anyone) and **Regains the damage taken of type** (the creature's own hit points,
  by as much as the target took of those types: a vampire's bite, necrotic), **Casts the spell** (instead of all this: a vampire's *Charm*
  casts *Charm Person* without components, against the action's DC, for the action's rounds) and **Doesn't end its own charm** (the
  damage of the vampire's bite), **Without a saving throw** (it simply happens), **Pulls the target closer** by so many feet (a roper's *Reel*, on whom
  it has *Grappled by it*), **As often as it likes** (without it an action that deals no damage and doesn't recharge is used once a fight),
  **Dash and Disengage for itself** with **Attacks more this turn** (a clay golem's *Hasten*: and a third strike) and, among *Only on a target that is*,
  *Unaffected* (not under this very action already: a gold dragon's *Weakening Breath*) and *Sees it* (a ghost's *Horrific Visage*)); more since 0.45: **Only its
  enemies** ("each enemy": a sphinx's roar), **Only creature types** and **Not on creature types** (a harpy's song, a lich's *Disrupt Life*), **Pushes
  the target away** by so many feet (*Repulsion Breath*), **Condition and push up to size** (a larger one takes only the damage: a giant ape's boulder), **Immune
  after a save** (for the rest of the fight: a mummy's glare) and **Throws whom it holds** (a kraken's *Fling*: beside another foe within so many feet, who makes
  the save too, else as far as it can), **Pull and push up to size** (a larger one stays where it is: a chain devil's chain), **Pushes on a successful save**
  (a bulette's *Deadly Leap*), **Kills at (hit points)** (that many or fewer: a solar's *Slaying Bow*) with **To 0 hit points instead of dead** (a sea hag's
  *Death Glare*) and, among *Only on a target that is*, *Frightened*), and with **Casts the spell** its *Slot level of the spell* and *On itself* (a blue dragon's
  *Invisibility*), **Rusts metal** with *Also as a reaction when hit* (a rust monster), **Only in water** (a kraken's ink), **Leaps to its target** (a bulette) and
  **Its area moves a turn** (a djinni's whirlwind: the area stays while it concentrates), **legendary actions** (an
  attack or a save action and its cost, *Once until its next turn* for one the text allows only then; *a round* = the points), **Legendary Resistance** (failed
  saves turned a day), **Regeneration** (hit points at the start of its turns, the damage types that
  stop it, *gets up from 0 HP*) and **Pack Tactics**. The SRD's monsters bring theirs: a dragon's
  breath, a troll's regeneration, a wolf's Pack Tactics ([Gameplay › Monster abilities](09-gameplay.md#monster-abilities)).
  A save action can also have **Darkness that goes with it** (a darkmantle: magical darkness fills its area while it concentrates), and it
  **Ends concentration** (a tarrasque's *World-Shaking Movement*).
  With **Swallows whole** (since 0.48) whom it takes is inside the creature until it dies or throws it up; the action's condition and *Also gives* last as
  long. It says for how many the creature **Has room for**, the **Damage inside** (damage types of one hit) and **When it comes**, **Out after it came once** (a giant
  frog), at how much damage in a turn from inside it **Throws up** and its save's DC against that, and the **Attacks not made while full**.
  Usually together with *Only on a target that is* *Grappled by it* and *Up to size*; what being inside means for the player is in
  [Gameplay › Swallowed](09-gameplay.md#swallowed). With **Gone while it holds one** (since 0.48) the creature itself is out of the world as long as its
  condition holds somebody (a ghost's *Possession*).
- **Bursts and auras** (since 0.46): what happens around the creature by itself. Each says **When it acts**, any of: *When it dies* (a mephit's
  *Death Burst*), *As its own turn ends* (a salamander's heat: on everyone in the area), *As another's turn starts there* (a ghast's *Stench*),
  *As another's turn ends there*, *On whoever comes in, once a turn* (or whom it comes over); one of the last three acts on that creature only, and
  once a turn. **What it does** is filled in like an action with a save: its name, its area (a new one is a sphere of 5 feet *around itself*), the save
  and DC or *Without a saving throw*, damage, a condition and until when, *Only its enemies*, *Only creature types*, *Immune after a save*,
  *Only in water*. Then **Not while incapacitated**, **Takes its Reaction** (it must see whom it acts on, and acts once a round: a chain devil's
  *Unnerving Gaze*), **Difficult ground** (for everyone else who walks: a gibbering mouther) and **Gives allies heart** (it and its allies in
  the area have Advantage on attack rolls and saving throws: a hobgoblin captain). The last two need no moment. A creature that
  hurts whoever comes near, step by step: *Add aura* on its stat block, name it, choose *As its own turn ends*, tick *Without a saving throw*, give
  it *Damage dice* `1d10` and the type *Fire*; the ground around it glows in its next fight.
  **After** (a save action's, an attack's effect's, a class action's *Area save*) says what more the failed save does: *Also gives*
  other conditions that come and go with the first, a *Buff* (a bane), *Damage each turn*; *Save again each turn* (at the
  end of each of its turns) or *Save again when hurt*, a success ending it all; *Second failure gives* another condition,
  and *Saves go on after it*; *Failed by 5 also gives*, what failing by 5 or more adds, and for how many
  rounds; *Damage ends it*, *Another's action ends it* (an ally shakes the target awake or, with an escape DC, tears off what
  holds it) and *Lasts while* the one who did it is *Alive* or *Able* to act. *Damage on its own turns*: as the
  monster's turn begins, not the target's (a gelatinous cube). *Save after a long rest*: a Constitution save against this DC
  after each long rest ends it; it outlasts the fight (an otyugh's bite). *Failed then: off its maximum HP*: these dice come off the maximum
  each time that save fails, until the condition ends; at 0 the creature dies. *Shares its damage*: while it lasts the
  attacker takes half of what hurts it, and the target as much (a cloaker).
- **Resistant to**, **Immune to**, **Vulnerable to**: damage types it takes half, no or double
  damage from (an assassin shrugs off half of the poison);
  **Can't get**: conditions it is immune to (a grimlock can't be blinded). Saving throws against
  conditions are rolled with its scores and proficiencies. *By hand* starts an empty one, *Remove stat
  block* takes it away.
- A **placed character** can have its own (the map's Inspector, *Their own, instead of the definition's* › *Own stat
  block…*): the captain among the guards.
- [Turn-based fights](09-gameplay.md#health-and-combat) use it: its armor class, hit points (of a
  character that *takes part in fights*), speed, its initiative (or DEX), attacks, resistances and saving
  throws. Scripts read it (`npc_stat("Brom", "ac")`) and automated runs see it (`statblocks=`). The
  SRD's monsters (beasts, undead, trolls) come with the next item, *Monsters and encounters*.

#### A class for a foe

*(since 0.46)* A character who is no party member can have a **Class** and a **Level** beside the stat block: a bandit rogue with *Cunning
Action*, a hostile cleric with *Turn Undead*. Take a stat block that fits (the *Bandit*'s, the *Priest*'s) and pick the class in the
form's *Rules*:

- The stat block keeps its armor class, hit points, speed, attacks and saving throws. The class adds its **features**: class actions with
  their uses, *Extra Attack*, *Sneak Attack*, *Evasion*, resistances and what else works by itself, with the class's level.
- A class that casts brings its slots and the `cantrips` and `spells` of its *Picks*, when the stat block has no *Casts spells* of its own.
- The feats among its picks (a fighting style) count too. Its race's traits count for party members only, and so does what magic items
  give.
- The computer plays the class: what it does with it is in [Gameplay](09-gameplay.md#classes-and-levels). *Shapes*, a warlock's boon, a
  pickpocket's hand and class actions run by a script are left to party members.
- An **encounter's difficulty** counts it: a class adds the XP of a monster whose challenge is a quarter of the level (50 XP at level
  1, 200 at level 4, 450 at level 8). The Inspector's block says so (*250 XP, 200 of it as a Rogue of level 4*). What the party gets for the victory stays the
  stat block's *Experience*: raise it by hand if the class makes the foe harder.

In the example (and the starter library) villagers, traders and children are commoners, the town
guards guards, the elder a noble, the priest a priest, the elven ranger a scout, the outlaws
bandits, the bandit chief and Rook the deserter tough bandits (18 and 16 hit points of the Bandit's 2d8+2, so a party of level 1 or 2 can face them; the SRD's Bandit Captain and Warrior Veteran are characters of their own in the library), the goblins
SRD 5.2.1's Goblin Warriors and the orcs Toughs (5.2.1 has no orc block: "use the Tough"; the orc chief one with 30 HP,
challenge 1); wolves and bats have the SRD's beasts' blocks. Stat blocks and the SRD's races and
backgrounds are SRD material: [The SRD 5.2.1 rules](19-srd-rules.md#the-licence-what-your-game-needs)
says what that asks of a game.

## Behaviour

| Behaviour | What the character does |
|---|---|
| **Static** | Stands where it was placed (unless it has a patrol route, a schedule or an activity). |
| **Wander** | Walks around its home spot. |
| **Chase foes** | Hunts the player and companions when hostile to the player, and characters of hostile factions ([Factions](#factions)). |

**Chase foes** characters notice the player within their **Sight** (tiles) in a clear line; behind
walls and trees only within half of it. A hostile one that notices the player or a companion
starts a [turn-based fight](09-gameplay.md#health-and-combat). Per character:

- **Leash**: beyond that many tiles from home they give up and walk back.
- **Flee below**: in a fight, below that share of their HP they dash away and leave the fight 15
  tiles away (outside fights group fighters run to an ally and come back after a short rest).
- **Keep distance**: shooters going for a character of a hostile faction back off when it comes
  closer (in fights shooters keep within their range, away from melee).
- **Group** (*Fights as a group*, on by default): outside fights they spread out instead of
  stacking, and the badly hurt run to their allies.
- **Alert** (tiles, default 6): on first seeing the player it alerts others of the same
  definition (or the same faction) this close; 0 alerts nobody. Those that come close join the
  fight.

An *HP below %* trigger lets a character react when it's hurt, e.g. a boss calling for help; scripts
read any character's HP with `hp_of(target)`. In the example, the goblin archers keep four tiles
away, flee once wounded and give up ten tiles from their camp, and the *Bandit Chief* calls two
outlaws at half his HP: *Set active* makes them appear and *Rush to (fighters)* (`rush_to`) sends them
to him, around the trees, so they join the fight even when they can't see the player.

Out of sight, a hunting character (walking to where it last saw the player, where it was hit from
or where it was sent) finds its way around trees and walls.

**Making way**: a friendly character standing in the player's way (a villager in a doorway, a guard
in a gate) steps aside when the player keeps walking into it for a moment, so no character can shut
the player in.

## Patrol routes

A patrolling character walks a route of waypoints.

1. Select a placed character and press **Add waypoints** in the Inspector.
2. Click tiles on the map: each click adds a waypoint, the right button takes the last one away,
   Esc ends. Waypoints are dragged to another tile at any time.
3. In the Inspector's *Daily life*, choose *Loop* or *Back and forth*, the *Pause* at each point and
   an optional *Speed*.

The route is drawn with numbered points while the character is selected. In the game the character
finds its way around obstacles, waits briefly when talked to, and continues where it was after map
changes and loading. The **Patrol** action (start / stop, or a new route) and the scripts
`patrol(target)`, `patrol(target, [[x, y], …])` and `stop_patrol(target)` control it. A one-point
route means "walk there and stay".

## Daily schedules

![A villager selected, with his daily schedule in the Inspector](../images/editor-schedule.webp)

A schedule makes a character live by the clock.

1. Select a placed character; its schedule is in the Inspector's *Daily life*.
2. **Add stops on the map** (under the schedule): each click on the map adds a stop on that tile, an
   hour after the last one (08:00 for the first); a click on a bed, a chair or a bench (a prop with a
   spot to sit or lie on) makes the stop go to that piece of furniture (it gets a name if it had
   none). The right button takes the last stop away; Esc or the button again ends it. Each stop is
   one step of the history (*tomas: a stop at 12:00*). Or *+ Add* a stop in the list and drag its
   mark on the map to its tile (the stops show while the character is selected).
3. Give each stop a **time** (from then on the character goes there; type `7:30` or drag in quarter
   hours), optionally a **direction** to face, and:
   - **inside**: the character goes indoors here (e.g. at a door) and is out of sight until the next
     stop;
   - **map**: a stop on another map; the character walks to this map's door leading there, leaves,
     and turns up on that map as a visitor;
   - **on**: a piece of furniture by name; the character sits on the chair or bench, or lies in the
     bed;
   - **doing**: an activity at the stop (below).

The stops are drawn as a dashed loop with their times while the character is selected. In the game
the character walks to the stop of the hour and stays there (wandering around it if its behaviour is
*Wander*). Entering a map puts scheduled characters where the hour wants them; maps the player
isn't on aren't simulated.

The **Schedule** action and the scripts `stop_schedule(target)` / `follow_schedule(target)` pause and
resume a schedule. A character that is **hidden** (placed with *Active* off, or switched off with
*Set active*) stays hidden whatever its schedule says and doesn't visit other maps; once *Set
active* shows it, it goes straight to the stop of the hour. That's how a character can join the
village's life later, like Pip after he is cured. The **Time of day** condition gives night-time lines, and the **Pose** condition
(sitting, lying, at furniture, on its feet) lets a character say different things in bed. A sleeper
without a matching line just shows "… is asleep."

In the example, about twenty villagers of Emberbrook follow schedules: Bram the baker kneads at
dawn, sells at his stall, has an ale in the tavern in the evening and goes to bed; Tomas rests on a
bench in the afternoon and sleeps in the elder's guest bed at night. Dagny, the old gate guard, is
up well before dawn: a splash at the well at half past three, greatsword drill in the orchard behind
the houses where nobody watches (a *Work* stop at a wooden post, with the two-handed swing), breakfast in the tavern at
the same stool every day, a round past Brom's grindstone and the east gate, the bench on the market
square in the afternoon, an ale in the tavern from five and bed at half past seven. What she says
follows the stop and the hour (her placed character's *Interact* events: `dagny_talk`, and
`dagny_woken` when she lies in bed).

## Activities

![The fisher at the pond, with his rod, line and bobber](../images/game-fishing.webp)

Characters can be seen **doing** something: *fishing, hoeing, hammering, chopping wood, mining,
sweeping* or *reading*, or simply *working* (below), at a schedule stop or all day where they're
placed (the Inspector's *Daily life* › *Activity*), with an optional tool in the hand. They stay at
their spot, work in place with small effects (the fishing line and bobber, soil specks, sparks on the
anvil, wood chips, dust, an open book whose pages turn), and turn to the player for a few seconds when
talked to. Activities are only for the look: nothing is produced. Each worker keeps its own beat
(neighbours don't strike together), and a 3D model plays its activity's clip on that beat: one stroke
of the clip is one stroke of the work (without a clip, hoeing takes 1.5 seconds, hammering 1.1,
chopping 1.5, mining 1.5, sweeping 0.9).

**When and where the effect comes** (since 0.41): the sparks, chips, specks and dust fly from the tool's
far end (the hammer's head, the hoe's blade, the broom's head), or from the hand when there is no tool,
at the moment the stroke lands. The moment is the clip's **stroke mark**: the model's clip row for the
animation has *Hit* (the share of the clip, 0 to 1, where the stroke lands; the same field marks an
attack's hit). Without it the stroke lands at the clip's start, so make the first frame the blow or set
the mark. The kit's `craft` and `farm` clips carry their marks.

An activity has two more fields:

- **Animation**: the clip it plays instead of its kind's (an animation of the model, e.g. `knead`);
  a model without it plays the kind's.
- **At**: the name of a prop on the same map that the character works at. If the prop's definition has a
  **work spot** (*Behaviour* section: a place beside the prop and the direction to face there, like a chair's
  spot to sit), the character steps onto that spot and faces that way while it works, wherever its stop
  is; it steps back when the stop ends. Without a work spot, the stop's own tile and facing count.

The kind **Working** plays its animation (its own, or none) and throws no effect: kneading dough,
grinding at a millstone. In the example, Bram kneads at his `dough_table` at dawn and Jorun at the
`millstone` at noon, both with the kit's `knead` clip, and Brom hammers `at` the `anvil`. The starter
library's anvil, dough table and millstone have work spots.

A reader whose activity has a **book with a 3D model as its tool** holds that book in the hands
instead of the drawn one: the starter library's **Open book** (an open book of the figure kit,
not sold anywhere) is made for it, and the kit's figures have a `read` clip that holds it up in
front of the chest with the head bowed over it. Without a tool, or with an item that has no 3D
model, the drawn open book shows as before. The example's elder reads this way in the square in
the morning; walking and talking he carries his closed *Book* in his right hand, which the open
book takes the place of while he reads.

A sweeper with the starter library's **Broom** as the tool sweeps with it: the kit's figures have
a `sweep` clip (one for each build, fitted to its arms and height) that holds the broom in both
hands, slanted down to the ground in front and a little to the right, the body leaning into it,
and carries its head across the ground from the right to the middle and back a little above the
ground, a stroke every 0.9 seconds: the dust comes off where the stroke ends. The example's miller sweeps by the mill
and Ida in front of her house in the morning.

A smith with the starter library's **Smith's Hammer** (a hand hammer, 12 world pixels long) hammers
with the kit's `craft` clip (one for each build): facing its way, it brings the hammer down in front
of it with one hand onto an anvil's face (22 world pixels high, about 22 in front of its feet), the
other hand holding the work, and lifts it beside the head again, a blow every 1.1 seconds, the hammer
on the anvil as the sparks fly. Stand the smith on the tile in front of the anvil, facing it, with the
anvil at that tile's edge: the example's Brom works so in the smithy. A farmer with the **Hoe** hoes
with the `farm` clip: the blade comes down into the ground in front, where the soil flies, the body
bending into it, a stroke every 1.5 seconds (the example's Hal, Beth and Wren).

The kit's figures **sit upright** (`sit`, since 0.41): the back straight against the chair's back, the
hands on the thighs. Every build sits at the same seat height, so a child's or a halfling's feet hang
above the floor and it shows above the table instead of sinking behind the chair. A seat's spot (*Behaviour*
› offset) puts the hips over the middle of its seat: the starter library's chairs (24 world pixels high
since 0.41, their seats at the kit's seat height) and benches have theirs there, so a sitter facing the
viewer sits on the seat, not in front of it or half behind its edge.

## Merchants

To make every copy of a character a trader, open its tab and, in the form's *Gear* section,
click **+ Add** beside **Shop** (it says *none* until then). The shop has:

- **Title**: the trade window's title (empty: the placed character's own name, `beth` reads "Beth"; without one, or with a
  technical one like `farmer_2`, its definition's);
- **Currency**: the item used as money (default `coin`);
- **Items**: the stock, each an item with a quantity (or *unlimited*) and a price (0 = the item's
  *Value*); a ware may be a *Vehicle* instead of an item (since 0.38: a horse, a boat; 0 = the
  vehicle's *Price*): bought, it waits at the world map's place where the party is
  ([Gameplay › Mounts and vehicles](09-gameplay.md#mounts-and-vehicles));
- **Sell rate**: what the merchant pays for the player's items, in % of the price (0 = buys
  nothing);
- **Open on talk**: talking opens the shop (otherwise use the *Open shop* action, e.g. after a
  dialog choice, or `open_shop(target)`).

A placed character can have its own stock and prices, or become a merchant on its own (*Shop* in
the Inspector's *Their own, instead of the definition's*). The starter library's merchants trade
already: *Merchant*, *Merchant (female)*, the *Dwarf Trader*, the blacksmith and the innkeeper; a
new character made *as one of the asset library* from one of them only needs placing. In the game, talking to a merchant runs its *Interact* triggers (a greeting) and then
opens the trade window. Items the player sells join the stock, and every merchant's stock is kept
in save games. Prices can change with the *buy* and *sell* [script hooks](08-scripting.md#script-hooks)
(the example's friends' prices), and an *Ability check* (Persuasion) in a dialog makes a haggle.

![Tilda's shop](../images/game-shop.webp)

## Companions

The **Companion** action (or `follow(target)` in a script) makes a placed, friendly character follow
the player:

- Companions walk behind the party's leader in the party's formation (since 0.44: [Gameplay › Formations](09-gameplay.md)),
  find their way around obstacles, file in at doors and in corridors, catch up after teleports and come along to every
  map.
- They fight beside the player in [turn-based fights](09-gameplay.md#health-and-combat): the player
  plays every party member's turns (since 0.44; summoned creatures fight on their own). Like the hero they heal by
  rests and their own hit dice, healing and magic (since 0.44; before, they regained HP slowly when nothing hunted
  them), and keep their conditions from map to map ([Gameplay › Rests](09-gameplay.md#rests)).
- Talking to a companion runs its own triggers, e.g. a dialog with orders.
- **Orders** (B): *Stay here* (wait on the spot, back at the post after a fight), *Follow me*,
  *Gear…* and *Formation…* (the formation window, see *Formations* in [Gameplay](09-gameplay.md)). (The orders *AI fights* / *I command* are gone since 0.44: the player plays every member's
  turns.) The *Companion order* action and `order(name, …)` also know *passive* (a companion that
  backs away from enemies outside fights).
- **Gear**: right-clicking a companion's row in the HUD (a left click walks it alone, see *Walking alone* in [Gameplay](09-gameplay.md)), *Gear…* in the orders menu, or `open_companion`
  opens the companion window: its equipment, its bag and your inventory. Hand items over, equip
  them, take them back. Unless the definition says *Can't be given gear*.
- **Characters use what they carry**: other friendly characters, summoned creatures and enemies drink a
  healing potion when their health is critical, a cure when poisoned or burning, a buff in a fight. Party
  members don't by themselves (since 0.44): on a member's turn in a fight the player uses its items from
  its own bag (C / I or a click on its row opens its window; double-click or Enter uses one).
  A bow you gave a companion shoots arrows from its own Ammunition slot, then its bag, and refuses
  without (since 0.44, as the hero's).
- **Its race** is its definition's *Race* (since 0.44): its traits act for it as the hero's do
  (darkvision, size, speed, resistances, skills, racial actions such as a dragonborn's Breath Weapon, a
  human's Heroic Inspiration at a long rest); a choice the race asks for (a dragonborn's ancestry) is
  read from its class choices. Its ability scores stay its stat block's.
- **Healing**: items and *Heal* spells set to *Use on: Player or companion* ask whom to heal; the
  *Heal character* action and `heal_character(name, amount)` heal any character.
- **Spells**: a party member with a casting class has spell slots and spells like the hero (its
  level-ups choose them; the spells it starts with are its definition's *Class › Picks* `cantrips`
  and `spells`, given when it joins, since 0.44.0); a scroll or spell book you hand it in the companion window teaches it the
  spell when its class lists it (the *Teach spell* action / `teach_spell` too). It casts in fights
  when you play its turns (its AI off; the AI's casting is 0.32). Its window lists its spells.
- **At 0 HP** in a fight a companion falls unconscious and rolls death saving throws like the hero;
  when the fight is won it gets up with 1 HP. Outside fights too (since 0.42): damage that drops it to
  0 HP there starts no fight: it rolls its saves where it lies and can be helped
  ([Gameplay › Health and combat](09-gameplay.md#health-and-combat)). Stable, it lies where it fell until healed or
  its hours are over; leaving the map with a downed companion asks whether to leave it behind (it then limps home).
  **Dead** (three failures, massive damage; since 0.44 the only rule, the setting *Companions at 0 HP* is gone) it is
  no member any more: its body lies there holding its things, can be carried (its weight: the definition's **Body
  weight** on the *Rules* section, 0 = by its size) and laid down elsewhere, and only magic that brings back the dead
  helps (Revivify within a minute of play, Raise Dead within ten days, Resurrection, True Resurrection even without
  the body; a script's `revive(name)`): [Gameplay › Death in the party](09-gameplay.md#death-in-the-party).
- **Dismissed** (`stop_following`, or the action with *leaves*), a companion stays where it is on its
  own map or goes home from elsewhere.

Companions, their HP, items, orders and who plays their turns are kept in save games. The player's attacks never hit
companions or other friendly characters. The example has no companion yet: its villagers, the town guard
and Dagny among them, only talk.

## Dialog portraits and moods

Dialog and choice boxes show the speaker's head and shoulders, drawn from their model as they're
dressed right now; nothing to set up. The speaker is found from the dialog's speaker name: `{player}`
is the hero, `{self}` the trigger's owner, otherwise a character on the map or any definition whose
name fits (letter case is ignored, and "Elder" fits "Elder Rowan"). Narration, signs and letters
have no portrait.

**Drawn portraits** replace the automatic one: *Portrait* in the character form, a picture file of
the project (since 0.42; at most 64 × 64, its usual place `icons/portraits/<id>.png`; *Draw…* at the
top of the character's tab makes a blank one there and opens the pixel editor, *Browse…* copies a
picture in: [Database › Icons](05-database.md#icons)), a placed character's own portrait in the
Inspector, and the player's (*Player portrait* on the *Hero & party* page).

**Moods** are more portraits by name ("worried", "angry") in the character's *Moods* list, each a
picture file too (the starter library's `icons/portraits/elder_worried.png`, the elder's own automatic
portrait with drawn brows and a drop of sweat). A single
line can use one (`say("Elder Rowan", "...", #{ mood: "worried" })`), or the **Set mood** action /
`mood(name, mood)` changes it until the event ends. *Dialog portraits* on the *Look & feel* page turns
portraits off.

![Elder Rowan's drawn portrait in a dialog](../images/game-dialog.webp)

## The player character and the character creator

The player is a character too: *Player character* on the *Hero & party* page names the definition, and
its look and equipment are what a new game starts with. Where the hero's class, level and scores
come from depends on the character creator (*Hero & party*):

- **The creator on**: the creator gives them (below); the player character's *Class*, *Level* and
  *Stat block* aren't used for the player.
- **The creator off** *(since 0.36.2)*: the game editor decides. A new game makes the hero from
  the player character's form, and from then on the hero is an ordinary SRD character (levels by
  its class, rests, conditions, spells, armor class from the gear) exactly as one made in the
  creator. Taken for the hero:
  - its **Race** (or, when the form names none, the race its look's body belongs to), with what the
    race gives: traits, speed, darkvision, languages, resistances, proficiencies; its sex and body
    are the form's look;
  - its **Class** with *Subclass* and *Picks* (the choices of its levels; the picks `cantrips` and
    `spells` are spells the hero knows, a wizard's spellbook; a party member's are the spells it gets
    when it joins, [Gameplay › Building the party](09-gameplay.md#building-the-party)) and its **Level** (with that level's
    experience); a level whose choices the form doesn't make (a subclass not picked, spells not
    listed) waits for the level-up window;
  - of its **Stat block**: the **ability scores** as written (final: the race's increases aren't
    added on top), the **hit points** as the maximum at the start (later levels add the hit die's
    roll and CON to it, as for any hero; kept in the save), the **speed** (instead of the race's),
    **darkvision** and **senses** (blindsight, tremorsense, truesight as a stat block writes them),
    the **proficiencies**, the **languages** it names ("Common, Elvish"), damage **resistances**,
    **immunities** and **vulnerabilities**, and **condition immunities**;
  - its **equipment** and **carried items**; the class's starting equipment is not given.

  Not used for the hero (a monster's numbers): the stat block's armor class (the worn gear and the
  class give it), attacks, multiattack, challenge and XP, actions, legendary actions, spellcasting,
  size and its other speeds (flying, swimming, climbing). The hero's tab and its *Rules* card list
  this, and the project check warns when the player character has no Class or no Stat block (the
  hero then starts as a plain level 1 character without a class, or with the *Rules* page's
  scores).

Either way a **Set class** action on the player (an event of the first map, *When the map is
entered* with *Only once*, then **Learn spell** for a spell the class lists) gives or changes the
class in play. The hero's tab says which holds, under its empty *Class* and on its *Rules* card,
and the *Hero & party* page leads to it (*Open the player's character*).

The **character creator** (*Character creator* on the *Hero & party* page)
lets players create their hero after *New game*, step by step in the order of an SRD 5.2.1 hero.
A step the project has nothing for is skipped, and *Step 2 of 6* at the top says where the player
is. *Next* goes on, *Back* (or Esc) goes back, and *Start adventure* on the last step makes the hero.
With *Building the party* on (since 0.44), the last step's button is *Next* and leads to the step *Your party*,
where the player picks ready-made characters and may run the creator again for members of their own
([Gameplay › Building the party](09-gameplay.md#building-the-party)).

1. **Who**: a **name** (with a default), **Male / Female** (or fixed, if the project says *Always
   male* / *Always female*), a **race** when the project has several playable races
   ([Races](#races)), a **look** (a model) among the race's models of that sex (without races: the
   project's default model for that sex and the other models of that sex marked *Playable*; the row
   shows only when there is a choice), **Hair style** and **Beard** when the model has pieces to
   choose from (those marked *Offered*; *None* leaves the slot empty), a **colour row for each
   colour feature** of that model and its pieces that
   offers colours (*Skin*, *Hair*, *Clothing*…: *As drawn*, *The race's* colour, or one of the
   feature's colours) and a race's choice that colours the model (the dragonborn's ancestry). An
   animated preview walks through all four directions; under it the race's size (*Medium or Small*
   for a human or a tiefling, who choose), speed, darkvision and traits.

   The **Body** row (the builds of the race's body of that sex, [named by the build](#how-characters-look):
   *Slim*, *Strong*, *Heavy*; *Sturdy*, *Strong*, *Heavy* for dwarves and orcs) shows only
   when the race offers more than one. The preview and the hero in the game wear the chosen
   build, a look only: no ability, size or speed follows from it. It starts on the build the
   class suggests (since 0.42, the class's *Suggested build*: the starter library's fighter,
   paladin and barbarian start *Strong*), and follows the class while it is changed on the next
   step, until the player chooses a body by hand; a race without that build keeps its first.

![The creator's first step with the Body row: a human with the Strong build chosen](../images/game-creator-who.webp)

![The same row for a dwarf: its lightest build is called Sturdy](../images/game-creator-who-dwarf.webp)

2. **Class** (with classes in the project, *Characters › Classes*): the class (the example's default
   is the fighter), a row per **skill** it lets the hero choose (a fighter two of eight, a rogue
   four) and level 1's other **choices**: a fighter's fighting style feat, a cleric's domain, a
   sorcerer's origin, a warlock's patron. The selected choice's text shows under the rows. Beside
   them: the class's hit die, saving throws, best abilities, starting gold, proficiencies and its
   level-1 features.

![The creator's class step: a cleric picking the Life domain](../images/game-creator-class.webp)

3. **Background and ability scores**, one step, because the background's increase is part of the
   scores ([Backgrounds](#backgrounds); the SRD 5.2.1 rules: [Gameplay › Rules](09-gameplay.md#rules-srd-521)).
   On the left, top to bottom:
   - the **background** (*Background: Soldier*);
   - the **method** the project allows (*Character creator › Ability scores*; *Scores: Point buy
     (27)*). The **standard array** (15 14 13 12 10 8) starts **placed for the class**: its
     highest scores on the class's best abilities (the class's *Ability order*, for the twelve
     classes the SRD 5.2.1's *Standard Array by Class*: a wizard's INT, WIS, CON). Left / Right on an ability swaps its value with another. **Point buy** starts from
     the same placed array (it costs all 27 points) and changes every score between 8 and 15: 13
     costs 5, 14 costs 7, 15 costs 9; the points left show beside the method. With **4d6**, each
     score is the best three of four dice, placed the same way; *Roll again* rolls again;
   - a line an **ability**: its base score (`< 15 >`), the race's bonus when a project's own race
     gives one (the SRD 5.2.1's species give none), the background's **increase** as a button
     beside each of the background's three abilities (*+2*, *+1*, *+0*), the **total** (*= 17*)
     and its modifier. A click on an increase moves it: a *+1* becomes the *+2* (and the *+2* the
     *+1*), the *+2* becomes *+1* to each of the three, an ability with *+0* takes the *+1*;
   - the **Increase** row (*Increase: +2 STR, +1 CON*): Left / Right steps through every way of
     placing it, +2 to one of the three and +1 to another, or +1 to each.

   No score goes above 20: an increase or a point bought that would pass it is refused, with a
   line under the step saying which ability. Picking another background moves the increase to its
   abilities at once (+2 to its first, +1 to its second), so the totals are always what the hero
   gets. Without methods the scores are the project's *Rules* (shown, with the increase on them).

   On the right: its **equipment or 50 GP** (*Take: Equipment* / *Take: 50 GP*), the hero's
   **languages** (Common and two chosen from the standard languages: the project's *Character
   creator › Languages*; a background with languages of its own adds rows and offers the rare
   ones too), a row per **racial choice** (a human's size and skill (*Skillful*), an elf's
   spellcasting ability and *Keen Senses* skill (its lineage, Drow, High Elf or Wood Elf, is the *Ancestry* row of the first step,
   as a dragonborn's ancestry: it colours the figure), a gnome's lineage, a
   goliath's giant ancestry, a tiefling's size, legacy and spellcasting ability) and a rogue's
   **expertise** (chosen here, because it doubles skills the background gives too). Under them,
   what the selected row gives (a lineage's trait, an expertise skill) or else the background:
   its text, its **Origin feat** with its text, its skills and tool, the equipment (or the gold)
   and the languages. A project without backgrounds gets the scores alone (*Ability scores*), one
   without methods the background with the project's scores.

   **Nothing is picked twice** (since 0.45): a skill, tool or cantrip the hero has already is left out of the other choices. The
   class's step lists its skills with the taken ones grey and where they are from (*Athletics: already yours (Soldier)*); picking a background that
   gives a skill the class had picked moves the class's pick to another one and says so. A feat's cantrips and skills stand
   under its rows as *Already yours* when the hero has them.

![The creator's background and ability scores: the standard array placed for a wizard, the Acolyte's increase (+2 INT, +1 WIS) beside the scores](../images/game-creator-abilities.webp)

4. **Feats**, when a feat asks for choices: the background's feat (*Magic Initiate*'s spellcasting
   ability, two cantrips and a level 1 spell of the list the background names: the Acolyte's
   cleric list, the Sage's wizard list; *Skilled*'s three skills or tools) and a human's
   *Versatile* Origin feat (any Origin feat but the background's, unless it is repeatable) with its
   own choices. The feats and their texts show on the left, the selected option's text (a spell's)
   under the rows.
5. **Spells**, when the class picks some at level 1: a checklist of the class's cantrips and
   1st-level spells, with the selected spell's level, school, casting time, range and text on the
   right. The counts on top say how many are picked: a wizard's three cantrips and six spells for
   the **spellbook**, a sorcerer's four cantrips and two known spells, a bard's, a warlock's. Enter
   or a click picks or drops a spell. A cantrip the hero has already (an elf's lineage, the background's *Magic Initiate*, a
   feature) stands grey with where it is from and can't be picked again. Clerics and druids
   pick their cantrips here and prepare their spells in the game.

![The creator's spells step: a wizard's cantrips and spellbook](../images/game-creator-spells.webp)

6. **Alignment and god** (since 0.42), when the project asks for an alignment (*Character creator ›
   Ask the hero's alignment*, on by default) or has [gods](#gods-and-pantheons): the **Alignment** row
   steps through the SRD's nine (Neutral at first; a project that doesn't ask leaves the hero without
   one) and the **God** row through the project's gods, pantheon by pantheon, and *None*. Beside them
   the selected god's holy symbol, name, title, alignment, domains, pantheon and description. A class
   of *Character creator › Classes that must choose a god* (default: the cleric) can't go on without
   one: *Next* says "Your class needs a god: choose one."; every other hero may choose one or none. No
   class restricts the alignment, and neither changes a rule ([Gameplay › Alignment and gods](09-gameplay.md#alignment-and-gods)).
   The step is called *Alignment* in a project without gods and *God* in one that doesn't ask for the
   alignment, and is left out when it has neither.

![The creator's alignment and god step: a lawful good hero choosing Solenna of the example's Ember Court](../images/game-creator-beliefs.webp)

7. **Starting equipment**, when the project has a **starter store** (*Character creator › Starter
   store*: a character whose shop stock is sold, the example's and the starter library's
   **Outfitter** with the SRD's weapons, armour, ammunition, spellcasting focuses, tools, packs
   and gear, a quiver, a book, plain robes and the library's plain *Wool Cloak* and *Wool Hood*)
   and the class has **starting gold** (the class's *Starting gold*: the SRD 5.2.1's fixed amount,
   below; dice and a multiplier such as `5d4x10` give their average). The cart starts with the class's
   **starting equipment** (as far as the store sells it), and the budget is the starting gold or
   that equipment's price with the gold that comes with it, whichever is more, so the kit always fits: a player who is happy with
   it just starts, and anyone can swap parts of it. Right, Enter or *+* buys one, Left or *−* puts
   one back (its price is free again); picking another class fills the cart with that class's
   kit. The
   tabs over the list (*All*, *Weapons*, *Armor*, *Tools*, *Gear*, *Magic*; click, Tab or 1-6)
   filter it. Gold
   left, what was bought and the selected item (its numbers, weight, text, and a warning when the
   class isn't trained with a weapon or armour) show on the right. What isn't spent stays in the
   purse. Without a store (or without starting gold) the hero gets the class's starting equipment as
   before.

   **What isn't used up is said once** (since 0.45): cantrips and spells not picked when leaving their step, and points of the
   point buy left before the end: "Still to choose: Ability points: 4. Go on again to leave it so." The next press goes on. The
   name may stay empty (the hero gets the project's).

   **Things both sets give are given once** (since 0.45): of gear the class's equipment and the background's each hold one of (a
   wizard and sage's robes, staff; a warlock and sage's book; a rogue and criminal's thieves' tools) the hero gets one. What is
   used up (food, packs, ammunition, coins) and what either set gives several of (daggers) stays, and so does a second one
   bought in the store.

   The starting gold of the example's and the starter library's classes:

   | Class | Gold | Class | Gold | Class | Gold |
   |---|---|---|---|---|---|
   | Barbarian | 75 gp | Fighter | 155 gp | Rogue | 100 gp |
   | Bard | 90 gp | Monk | 50 gp | Sorcerer | 50 gp |
   | Cleric | 110 gp | Paladin | 150 gp | Warlock | 100 gp |
   | Druid | 50 gp | Ranger | 150 gp | Wizard | 55 gp |

   The SRD's choice is the class's equipment with a little gold, or this gold alone. For all classes but one that comes to the
   same sum. A wizard's equipment is dearer (95 gp 2 sp: the spellbook alone is 50 gp) and comes with 5 gp: as long as all of
   it is in the cart the budget is its price and those 5 gp; with a part put back it is the 55 gp, and the page can't be left
   while the cart costs more. (*Class › Equipment gold* is that gold in a project of your own.)

![The creator's starter store: a fighter's starting equipment already in the cart (Chainmail, Dungeoneer's Pack, Flail, Greatsword, Javelin x8)](../images/game-creator-store.webp)

*Start adventure* makes the hero: the scores with the background's increase (stopping at 20), the
project's, the race's, the chosen, the background's, the feats' and the class's proficiencies, the
languages and resistances, the background's feat and a human's *Versatile* feat with what was
chosen for them, the background's starting items (or its 50 GP), the store's purchases and gold (or
the class's equipment), the level-1 choices and spells picked, so no [level-up
window](09-gameplay.md#classes-and-levels) opens right after, and the alignment and god. Name, sex, model, colours and all of
it are kept in save games. The example offers its nine species, six backgrounds, the twelve classes
with all three methods and the Outfitter's store. Play-tests skip the creator and use the default
name and the project's *Rules*.

## Races

Races are definitions of their own (*Characters › Races* in the Project browser; the SRD 5.2.1 calls
them *species*, the game keeps the word *race*). The example and the starter library have the nine
species of the **SRD 5.2.1** (dragonborn, dwarf, elf, gnome, goliath, halfling, human, orc,
tiefling), all playable, and goblins and trolls for the world's characters (the orcs of the Wilds
are orcs too, in their own *orcs* faction: their characters name it). Since 0.42 there are no
half-elves and half-orcs, no subraces (the lineages are choices) and a species gives no ability
increases or languages: the [background](#backgrounds) raises the scores, every hero knows Common
and chooses two more languages. A race has:

- a **name** and **description** (the creator shows it under the preview);
- **models** for men and women. The creator offers the race's models of the chosen sex with their
  colour features; without any, the project's playable models. Dragonborn men and women have
  models of their own (hers walks with a walk of its own), coloured by their **Draconic Ancestry** (the SRD's ten dragons: black, blue, brass, bronze,
  copper, gold, green, red, silver, white): the scales in the dragon's colour; the clothes keep
  their own colour, chosen in the creator like anyone's. Orcs have the green, tusked bodies (the
  former half-orcs' figures, `half_orc`…: the ids stayed); goliaths the human's strong and heavy
  builds drawn taller (`goliath`, `goliath_heavy`, `goliath_f`, `goliath_f_heavy`, about 2.3 m)
  with a grey skin (*Colours*); tieflings a red one;
- for **a player of this race**: **HP per level** (the dwarf's *Dwarven Toughness*: +1) and
  **proficiencies**:
  SRD skills, tools, weapon and armor proficiencies and saving throws (`perception`,
  `smiths-tools`, `battleaxes`, `save:con`) the hero adds to the project's starting ones
  ([Gameplay › Rules](09-gameplay.md#rules-srd-521));
- a **size**: characters whose model belongs to the race are drawn that much larger (or smaller)
  and get a hitbox to match (trolls 1.5);
- **Playable**: offered in the character creator; goblins and trolls are races of the world's
  characters only.

**SRD** (the race form's last section):

- **Subrace of**: a race that adds to another (its traits and choices join, and it takes the
  other's models, size, faction, speed and darkvision when it has none; a *Player race* condition
  for the other holds for it too). The SRD 5.2.1 has none; a project may make its own.
- **Ability increases** (the SRD 5.2.1's species have none; a project's own race may), **speed**
  in feet (a goliath's 35, everyone else's 30; a wood elf's 35 through its lineage), the **size**
  category (Small / Medium; a *Size* choice lets the player pick: a human's or a tiefling's) and
  **darkvision** (a hero with darkvision sees dark places as dim ones: night and caves are lifted
  towards a dim grey; a dwarf's and an orc's reach 120 ft, a drow's lineage too).
- **Languages** and **resistances** (damage types: a dwarf's poison; a dragonborn's ancestry and a
  tiefling's legacy give theirs through the choice).
- **Colours**: the race's colours in the creator (a colour feature of its models and a colour).
- **Traits**: their names and rules text (the creator lists them; the character sheet shows those
  the hero has). A trait may belong to a choice's option (**Only with this pick**,
  `choice: "elven-lineage:drow"`: a lineage's) and start at a **hero level** (`level: 3`). One ticked **Text only** (since 0.45; feats have it too) is not played out by
  the game, which the player reads with its text. Traits
  that act carry *effects* from the class features' vocabulary (edited in the race's RON for now):
  - **human**: *Resourceful* (Heroic Inspiration after every long rest), *Skillful* (a skill of the
    player's choice), *Versatile* (an Origin feat of the player's choice, with its own choices);
  - **dragonborn**: *Breath Weapon* (two class actions, a 15 ft cone or a 30 ft line, DEX save
    against 8 + CON + proficiency, 1d10 to 4d10 by level, the proficiency bonus' number of uses a
    long rest), the ancestry's damage resistance, darkvision, *Draconic Flight* from level 5 (a
    bonus action: flying for 10 minutes, once a long rest);
  - **dwarf**: poison resistance and advantage against being poisoned, +1 HP a level, *Stonecunning*
    (a bonus action: tremorsense 60 ft for 10 minutes, the proficiency bonus' number of uses a long
    rest);
  - **elf**: *Fey Ancestry* (advantage against being charmed), *Keen Senses* (Insight, Perception or
    Survival), *Trance* (no magical sleep), the lineage: **drow** darkvision 120 ft and *Dancing
    Lights*, *Darkness* at 5; **high elf** *Detect Magic* at 3, *Misty Step* at 5; **wood elf** 35 ft and
    *Longstrider* at 3, *Pass without Trace* at 5; the high elf's *Prestidigitation* and the wood elf's *Druidcraft* (since 0.46); each spell once a long rest without a slot, with
    the spellcasting ability chosen in the creator;
  - **gnome**: advantage on INT, WIS and CHA saves; since 0.46 the forest gnome's *Minor Illusion* and *Speak with Animals* (the proficiency bonus' number of uses a long
    rest), the rock gnome's *Mending* and *Prestidigitation*;
  - **goliath**: the giant ancestry chosen (*Cloud's Jaunt*: a bonus-action teleport of 30 ft, the
    proficiency bonus' number of uses a long rest);
  - **halfling**: *Brave*, *Halfling Nimbleness*, *Luck*;
  - **orc**: *Adrenaline Rush* (Dash as a bonus action, the proficiency bonus' number of uses a short
    rest), *Relentless Endurance* (once a long rest 1 HP instead of 0), darkvision 120 ft;
  - **tiefling**: the legacy's resistance and cantrip (*Poison Spray*, *Chill Touch*, *Fire Bolt*) and
    its spells at 3 and 5 (*Hold Person*; *False Life*, *Ray of Enfeeblement*; *Hellish Rebuke*,
    *Darkness*), once a long rest without a slot; *Otherworldly Presence*, its *Thaumaturgy* (since 0.46).

  What stays **text only** (ticked so where a whole trait is; the library lacks the spell, or the game can't play it as written): the
  drow's *Faerie Fire*, the rock gnome's clockwork devices, the
  abyssal *Ray of Sickness*, the goliath's other five ancestries,
  *Large Form* and *Powerful Build*, the halfling's *Naturally Stealthy*, the orc's temporary hit
  points of *Adrenaline Rush*, the elf's four-hour long rest.
- **Choices** the hero makes in the creator: *+1* (to abilities: a project's own race), *Skill* (a
  human's *Skillful*, an elf's *Keen Senses*), *Tool*, *Language*, *Ancestry* (a dragonborn's dragon,
  which gives its damage resistance; the elves' and gnomes' lineage, the goliaths' giant ancestry,
  the tieflings' legacy with its resistance), *Cantrip*, *Feat* (a human's *Versatile*: the Origin
  feats, or the options named), *Size* (*Medium* or *Small*) and *Spellcasting ability* (*int*,
  *wis*, *cha*: the ability the race's spells are cast with), each with how many to pick and the
  options. A choice of one can
  **colour the model** (*Colours the model*): each option names colours for the colour features of
  the race's models. The creator then offers it on its first page, with the preview, and the
  features it colours get no row of their own. The dragonborn's *Draconic Ancestry* does this: red
  scales for a red dragon, gold for a gold one (the scales only: its options name the *skin*
  feature, so the clothes keep their own row), and the same pick gives the ancestry's damage
  resistance.

The goblins and trolls are made of the same fields: goblins are Small and quick (35 ft), trolls
slow (25 ft) with a **Thick Hide** trait (armor class 12 + DEX without armor); both see in the dark
(60 ft). (A troll hero stays Medium in the rules: a Large one would take 2 x 2 tiles in fights and
squeeze through every door.) The world's goblins, orcs and trolls fight with their own [stat
blocks](#stat-blocks).

The player's race is kept in the save game, with what the creator made of it: scores,
proficiencies, languages, resistances and choices. The player character's own race (*Race* in its
form) is the one a game started without the creator has. Other characters name their race in the
same field (for scripts and [factions](#factions)). The **Player race** condition and
`player_race()` tell the player's race; `knows_language()`, `has_resistance()` and
`race_choice()` what came with it (`race_choice("elven-lineage")` = `["drow"]`).

### Backgrounds

Backgrounds (*Characters › Backgrounds*): what the hero did before the adventure, in the SRD 5.2.1's
shape. The creator offers every background on its *Background* step. A background has:

- **Ability scores it raises**: three abilities; the player gives +2 to one and +1 to another, or
  +1 to each (never above 20);
- an **Origin feat** (*Characters › Feats*) and what is **chosen with the feat** already
  (`list:cleric`: Magic Initiate's spell list); the player makes the feat's other choices on the
  creator's *Feats* step;
- **proficiencies**: two skills and a tool;
- **languages to choose** beyond every hero's two (the SRD's backgrounds: none; the hero may then
  pick rare languages too);
- **starting items**, or **gold instead** (the SRD's: 50 GP; 0 = no such choice).

The starter library and the example have the SRD's **Acolyte** (INT, WIS, CHA; Magic Initiate
(cleric); Insight, Religion, calligrapher's supplies), **Criminal** (DEX, CON, INT; Alert; Sleight of
Hand, Stealth, thieves' tools), **Sage** (CON, INT, WIS; Magic Initiate (wizard); Arcana, History,
calligrapher's supplies) and **Soldier** (STR, DEX, CON; Savage Attacker; Athletics, Intimidation, a
dice set), each with its equipment (as far as the library has it) or 50 GP, and two of their own:
**Farmhand** (STR, CON, WIS; Skilled; Athletics, Animal Handling, Land Vehicles; a hoe, bread,
common clothes, 10 GP) and **Wanderer** (DEX, CON, WIS; Alert; Survival, Nature, cartographer's
tools, one more language; a fishing rod, a torch, traveler's clothes, 10 GP). `background()` tells
the hero's. (The 5.1 backgrounds' *feature*, a rule in words, is gone.) The clothes among the starting
items (common, traveler's, fine clothes, a costume, robes, vestments) go into the bag, not onto the hero: the
look chosen in the creator stays until the player puts them on (the *Clothing* slot; the figure then wears the
kit's `clothes`, `doublet` or `robe`).

Every hero knows **Common** and chooses **two languages** (*Character creator › Languages* on the
*Hero & party* page: those every hero speaks, `["common"]`, and how many they choose, 2). The SRD
5.2.1's languages: the standard ones (Common, Common Sign Language, Draconic, Dwarvish, Elvish,
Giant, Gnomish, Goblin, Halfling, Orc) and the rare ones (Abyssal, Celestial, Deep Speech, Druidic,
Infernal, Primordial, Sylvan, Thieves' Cant, Undercommon).

### Classes

Classes (*Characters › Classes*): the SRD 5.2.1's twelve classes, in the starter library and the
example (*Add from library…* brings them into a project), and any class of the project's own.

#### How a class is put together

A class's tab has these parts, top to bottom:

- **Basics**: a **name**, a **description**, its **hit die** (d6 to d12), the order the creator
  places the standard array in for it (*Ability order*) and its **Suggested build** (since 0.42:
  `strong`, `heavy`, one of the builds the races' bodies come in, [Builds](#how-characters-look)):
  the creator starts a hero of the class on the race's body of that build (`hero_strong`,
  `dwarf_f_strong`), a suggestion the player may change; empty, the race's first body. The starter
  library's fighter, paladin and barbarian suggest `strong`, the others none.
- **Training**: **saving throws** (two abilities) and **proficiencies** (armor, weapons, tools:
  `light-armor`, `martial-weapons`, `thieves-tools`), the **skills** the hero chooses from and how
  many.
- **Multiclassing** (since 0.42; [Gameplay › Multiclassing](09-gameplay.md#multiclassing)): the
  **prerequisites** (an ability and the score: `wis` 13; *One of them is enough* for the fighter's
  STR or DEX), the **proficiencies a later class gives** (`martial-weapons`, `light-armor`,
  `shields`) and how many of its skills it gives (the bard's, ranger's and rogue's one).
- **Starting gear**: **starting equipment** (library items: the SRD's option A) and **starting
  gold** (option B).
- **Levels**: the **levels table** and the **Features** list.
  - The **Features** list holds *every* feature of the class: the class's own, its subclasses'
    and the options their choices offer (the fighting styles, the invocations). Each entry says
    whose it is (*the class at level 2*, *Path of the Berserker at level 3*, *an option of Fighting
    Style*, *needed by …*, *used by nothing*), and **Show** filters the list by that: all features,
    the class's own, one subclass's (with the options of its choices), the options of choices, or
    those used by nothing; *Delete* deletes a feature nothing uses. A feature has its **level**,
    its rules **text**, a **choice** (options such as expertise or invocations, a **feat** of a
    category: *Fighting Style*, *General* at Ability Score Improvement, *Epic Boon*, with *Any* also
    the other feats the character qualifies for; **skills**; or **spells** of class lists, always
    prepared: *Magical Discoveries*), the **features it needs first** (an option offered only once
    the character has them: *Thirsting Blade* needs *Pact of the Blade*; an option is also offered
    only from its own level) and the **effects** that make it act (marked *); the rest is text on
    the sheet. **Text only** (since 0.45) is for a feature the game doesn't play out at all: the list here says *(text
    only)* beside its name, and the player reads *Not played out by the game: for the story only.* with its text (the
    creator, the level-up window, the character sheet). Leave it off when a script of yours plays the feature. A resource's uses come back after a long rest, a short rest, or one after a short
    rest and all after a long one (*One on short rest*: Channel Divinity, Wild Shape); a class
    action can spend several uses (*Uses it spends*: Quivering Palm's 4 Focus Points), and its
    effect can be *Power* (dice of divine power by level: healing an ally or damage a save halves,
    Divine Spark).
  - The **levels table** has a row per level, 1 to 20 (*Add levels up to 20* makes them): the
    features gained there, ticked from the Features list in the row's menu or made there with
    **New feature…** (its name typed, then *Make the feature*: the feature is added to the Features
    list with that level, given at that row and opened below, ready for its text), and a column
    per **number** the class has by level: rages, focus points, the martial arts die, sneak attack
    dice, spell slots, cantrips and *prepared spells* (*+ Add a number* makes a column the class's
    features read, `focus_points`).
  - Its **spellcasting** (casters): the ability (INT, WIS, CHA), how it has its spells
    (*Prepared*, *Spellbook*, *Pact*; *Known* for a project's own classes), *half* (without a
    *prepared spells* number: half its level's worth; with several casting classes half its
    levels, rounded up, count toward the Multiclass Spellcaster table: the paladin and ranger),
    *rituals* (Ritual Adept: a ritual of its spellbook without preparing it) and **changing
    prepared spells** (any after a long rest, one after a long rest, or one at each level gained)
    ([Gameplay › Spellcasting](09-gameplay.md#spellcasting)).
- **Subclasses**: the **subclass level** the character chooses one at and its **title** (*Fighter
  Subclass* at 3), then the **subclasses** (the SRD has one per class: Champion, Thief, Evoker…).
  Each subclass opens to its id, name and description and **its levels** as a table of its own
  (since 0.42): a row per level that gives features, the features by name with **Edit** (the
  feature's form opens right there, the same feature as in the Features list) and **Take out**
  (out of this level only: the feature stays in the Features list, where *Delete* removes it once
  nothing uses it), **Pick features…** (ticked from the class's features), **New feature…** (made in
  the class's Features list with the subclass's id before its name, `berserker-storm-aura`, its
  level set, given at this level and opened for its text), **Remove level**, and **+ Add a level…**
  (from the subclass level up to 20). A subclass's features are gained on top of the class's at
  the subclass's levels.

Every change is one step of the history (Ctrl+Z takes back a feature made with *New feature…*
whole: from the list and from the level).

![A subclass's levels as a table: the Oath of Storms gives Storm Aura at level 3 and Thunderous Step at level 6](../images/editor-subclass.webp)

![The Features list showing only the Oath of Storms' features, each saying whose it is](../images/editor-class-features.webp)

#### Making a class and a subclass from nothing

A walk through a small class, the *Warden*, with a subclass, the *Oath of Storms*. (The words in
italics are the controls' names.)

1. **The class.** *New…* › *Class*, named *Warden*. In **Basics** give it hit die 10 and a
   description; in **Training** the saving throws `str` and `con`, the proficiencies
   `light-armor`, `shields`, `simple-weapons`, `martial-weapons`, two skills of `athletics`,
   `perception`, `survival`.
2. **Its numbers by level.** **Levels** shows the levels table, twenty rows for a new class
   (*Add levels up to 20* fills a shorter one). A number the class keeps by level is a column:
   type `ward_dice` beside *+ Add a number*, click it, and set the cells of the new *Ward dice*
   column (2 at level 1, 3 at level 5…). Features and scripts read it as the level's number.
3. **A feature that is only text.** In the row of level 1 click *New feature…*, type *Warden's
   Watch* and click *Make the feature*. It is in the Features list now, open: write its **Text**
   ("You wake at the faintest sound."). On the sheet it is the rules text, nothing more.
4. **A feature with an effect.** At level 2, *New feature…* › *Fleet of Foot*. In its form, under
   **Effects**, *+ Add…* › *Speed* and set **Feet** to 10: the hero walks 10 feet farther from
   level 2 on (with *Unarmored*, only without armor and shield).
5. **A feature with a choice.** At level 3, *New feature…* › *Wardcraft*; set its **Choice** to
   *Skills* with **Count** 1: on gaining it the player picks a skill to become proficient in (the
   level-up window; the creator at level 1). *Options* would offer features of the list instead
   (`choose` of them), *Feat* a feat of a category.
6. **The subclass.** In **Subclasses** set **Subclass level** to 3 and the **title** to *Warden
   Oath*, then *+ Add a subclass*: it opens. Give it the id `storms`, the name *Oath of Storms* and
   a description. Its table already has a row for level 3: click *New feature…* there, type
   *Storm Aura*, *Make the feature*: `storms-storm-aura` is in the class's Features list at level 3
   and given by the subclass at level 3, its form open below the row for its text and effects (a
   *Resistance* to `lightning`, say). *+ Add a level…* › *Level 6* adds a row for the next one.
7. **Trying it.** A class gains levels only with experience: *Experience and levels* on the
   *Hero & party* page (on in a new project; turn it on in an older one). The creator offers the project's classes on
   its *Class* step (with the creator on, *Hero & party*), the
   features of level 1 under the class's name; the subclass is chosen in the level-up window at
   the subclass level, with Wardcraft's skill. `set_class("player", "warden")` in a script or the
   **Set class** action gives the class to the hero in play. At level 3 the character sheet says
   *Warden (Oath of Storms)*, its speed is 40 ft (Fleet of Foot), the skill picked is proficient
   and Storm Aura is among its features.

Any **character** can have a class and a level (*Class* in its form, with the subclass, or *(chosen
in play)*): as a party member it then fights with the class's numbers and levels with the hero
([Gameplay › Classes and levels](09-gameplay.md#classes-and-levels)). A script gives one with `set_class`, at the hero's level.

**Addressing the player**: in dialog, choice and quest texts, `{player}` becomes the player's name
and `{sir|madam}` the first word for a male player and the second for a female one (any pair works:
`{brother|sister}`). `{speaker}` is the name of the one who talks (a party member, else the hero) and
`{speaker:sir|madam}` the word by that one's sex (*since 0.44*): greetings use them, so a guard says "ma'am" to Edda
and "sir" to a male hero. A character's **Sex** (*Basics*; empty = by its look: female when its model is one of a
race's female bodies or marked female) is the one read when it speaks for the party; the creator sets it for the
members made there. The **Player sex** condition and the scripts `player_sex()`, `is_female()` and `is_male()` read
the speaker's too, `player_name()` and `text("…")` the hero's name.

## Gods and pantheons

A project's **gods** (since 0.42) are a definition of their own: *Characters › Gods* in the Project
browser, `defs/gods.ron`. The SRD 5.2.1 has no gods, so the engine brings none and they are not
library assets: each project writes its own (the agents' `upsert_def` with kind `gods`). A god has:

| Field | What it is |
|---|---|
| **Name**, **Title** | "Solenna", "the Hearthkeeper": what worshippers call it besides its name |
| **Pantheon** | A name: the gods with the same one are a pantheon, which the creator lists together (empty = none). A pantheon has nothing else, so it is a word on its gods rather than a definition of its own |
| **Description** | Who the god is, what its faith asks: the text the creator shows |
| **Alignment** | One of the nine, or *Unaligned*. It restricts no one; a priest may still remark on a hero whose own differs (`god_alignment()`) |
| **Domains it stands for** | Words ("Hearth, Light, Healing"): they describe the god; no rule follows from them |
| **Holy symbol** | Its picture, `icons/gods/<id>.png` (64 x 64 at most), shown in the creator; drawn, browsed for or taken from the library at the top of the tab as every icon is |

Which classes must choose one is the project's (*Settings › Hero & party › Character creator ›
Classes that must choose a god*, default the cleric). A god plays no rule: the story asks for it with
the condition *Worships* and the action *Set god* ([Events](07-events.md)), scripts with `god()`,
`worships()`, `set_god()` and `god_alignment()` ([Scripting](08-scripting.md#player)). How players meet
them: [Gameplay › Alignment and gods](09-gameplay.md#alignment-and-gods). The example's six gods are
*the Ember Court*; Emberbrook follows Brookwen: her shrine stands in its chapel, and Brother Ansel is her priest.

![A god's tab in the editor: Solenna of the example's Ember Court with her holy symbol](../images/editor-god.webp)

## Factions

Factions decide who fights whom. They are set up on the *World* page of the game's settings: a
list of factions (an id, which triggers and scripts name, and a name) and their **attitudes**: every
pair of factions is *hostile*, *neutral* (the default) or *friendly*, both ways.

- A character belongs to its own **Faction** (its form's *Basics*), else to its race's (the
  race's *Faction*). Characters without a faction stay out of it. A **placed
  character** can have a faction of its own (*Faction* in the map's Inspector): one goblin who
  trades with the humans, one guard in the bandits' pay.
- **Characters of hostile factions fight each other**: chasers (*Chase foes*) notice foes within
  their sight like they notice the player and close in on them; in a fight near the player they
  take sides (the guards fight beside the player against bandits). Arrows of a shooter fly past its
  friends and the player when it isn't hostile to the player. Those who would run
  ([below](#who-fights-and-who-flees)) keep out of others' fights, and so does a character without hit points.
- **The player's standing** with each faction runs from -100 to 100. It starts at 100 with the
  player's own faction (their race's, else the player character's), 50 with factions friendly to
  it, 0 with neutral and -50 with hostile ones. At **-20 or below** the faction's characters attack
  the player. **Hostile** on a character makes it attack the player unless the player is a friend
  of its faction (standing 20 or more), so marked monsters stay dangerous to everyone else.
  Without factions in the project, *Hostile* alone decides, as before.
- The **Change standing** action and `change_standing(faction, amount)` raise or lower a standing
  (the faction's characters turn hostile or calm down at once); the **Faction standing** condition,
  `standing(faction)` and `player_faction()` read it. Standings are kept in the save game.
- **Killing one of a faction costs standing with it** (0.45): when the hero, a party member or a creature
  the party summoned kills a character of a faction, the standing falls by 1, or by 5 (instead, not on top) when a
  **witness** saw it. A witness is another living character of the victim's faction, conscious and awake, not of the party,
  within 12 tiles of the victim, that sees both the victim and the killer: not blind, no wall
  between, the killer neither invisible nor striking from hiding. One that dies later in the same fight has still seen it.
  - The party's areas, burns and poisons count too, and so do a creature pushed to its death in a chasm and one
    that dies of its failed death saves after the party brought it down.
  - Knocking somebody out costs nothing. Neither does a kill by anyone outside the party, a script's damage or
    *Defeat all enemies*, the death of a character without a faction, or one of the party's own.
  - It holds for hostile factions as well, down to -100: there nothing more is lost, and nothing is said. A standing that
    falls to -20 makes the faction hostile at once, as *Change standing* does.
  - **Kills don't matter**, a tick in the last column of the factions' table: killing its characters never costs standing,
    and nothing is said. The example has it on its wild beasts and monsters.
  - The fight log says it: *Standing with Bandits: -5*;
    for the last foe, whose death ends the fight, a message says it too.
  - Both numbers are on the *World* page: **Standing lost for an unseen kill** and **Standing lost for a witnessed
    kill**; 0 = none.
- **Who turns hostile** by a standing of -20 or below fights or runs, as its definition says
  ([below](#who-fights-and-who-flees)).
- **Changing sides in play:** the **Set faction** action and `set_faction(target, faction)` move a
  character on the map, or the player, into another faction (a deserter, a converted cultist, the
  player joining the thieves); an empty faction puts it back into its own. Who attacks whom changes
  at once, and the change is kept in the save game. A player who joins a faction counts it as
  their own: their standing with it starts at 100 and with the others from its attitudes, unless
  a standing was already changed. `faction_of(target)` reads a character's (or the player's)
  faction.
- The project check (Problems) warns about characters, races and placed characters naming a faction the
  project doesn't have.

In the example, humans, elves, dwarves, goblin tribes, orc clans, bandits, wild beasts and
monsters are factions. The villagers of Emberbrook are humans (their race's faction, the same as a
human player's). Humans are friendly with elves and dwarves and hostile to goblins, orcs, bandits,
beasts and monsters; elves are hostile to goblins and orcs too; goblins and orcs are friends. So
every playable race (human, elf, dwarf) is welcome in the village, and the town guards chase
goblins, orcs, bandits, beasts and monsters that come near their post. In the Wilds an elven
ranger and an orc patrol shoot and fight each other on sight. Dwarves are neutral to goblins and
orcs, but those are marked *Hostile* and attack anyone who isn't their friend. Bringing the elven
herbalist two wolf pelts (*Friend of the Elves*) raises the standing with the elves by 40.


### Who fights and who flees

*Since 0.46.* Every person has a stat block and hit points, the SRD's *Commoner*'s when nothing else fits: a new character
starts with it, and the project check names one that has none (*Give it the commoner's stat block* mends it). **When it turns
hostile**, on the character's *Basics*, says what it does once it is hostile to the party:

| Setting | What it does |
|---|---|
| **Fights** | Attacks the party on sight with what its stat block gives it, and comes to the help of its faction. Guards, monsters; the default of an older definition |
| **Flees** | Runs for the nearest way off the map the party isn't nearer to: a portal, the edge of a map that goes on, else any open edge. In a fight it disengages when a foe stands beside it, else it dashes; with no way out it defends itself. Off the map it is gone for **8 hours** of the world, then back at its place when nobody of the party is within ten tiles. A new character has this |
| **Flees when hurt** | Fights until it has lost half its hit points, then runs in the same way |

- **A character turns hostile** when its faction's standing falls to -20, when the player chooses to attack it
  ([Gameplay › Attacking someone friendly](09-gameplay.md#attacking-someone-friendly)), or by the *Turn hostile* action and
  `turn_hostile(target)`. Attacked or turned by an event it stays so for **24 hours** of the world; then its faction's standing
  and its own *Hostile* decide again. `calm_down(target)` or the action with *hostile* off ends it at once. Saved with the game.
- When it turns, it gets up, leaves its work, and its **Turns hostile** event runs (a cry, a bell, a flag).
- **Attacked, it is not alone:** those of its faction within 12 tiles who *Fight*, are awake and free to act turn hostile
  with it and join. Those who would run don't come.
- **While it isn't hostile**, one who *Flees* or *Flees when hurt* keeps out of others' fights: no monster hunts it, and no
  enemy's area, poison or shove touches it. One who *Fights* takes sides as before.
- **A character that doesn't take part in fights** has no hit points in play and can't be attacked, whatever its stat block says; with
  *Flees* it still runs from a party it is hostile to. The example's children and farm animals are such.

In the starter library and the example the villagers, shopkeepers and farmers flee, smiths, priests, dock workers, sailors and the
tavern keeper flee when hurt, and the guards fight.

### Someone who can't die

*Since 0.46.* Tick **Cannot die** on the character's *Basics*. Nothing kills it then: not a blow or a spell's damage, not *Power Word Kill*, six
levels of exhaustion, a deadly chasm (it is back on the rim) or a script's *Defeat enemies*. It stays on 1 hit point, on its feet, and its
event **Would have died** runs: what comes of it is yours to decide. Blows that land together run it once. The question
before attacking it says that it can't be killed, and nobody is asked whether to kill it or knock it out. A party member who can't die stays
on 1 hit point in the same way.

Most often it should be **gone** after that: the action **Send home**, or `send_home` in a script, takes it out of the fight to a spot of any
map, healed and calm, and lets it take up its day again at an hour of the clock. The example's Elder Rowan does so. On the elder placed in
the village:

- *Cannot die* is on in his definition;
- his event *Would have died* runs the script function `elder_falls`:

```rust
fn elder_falls() {
    if current_map() == "house" {
        say("", "Elder Rowan comes round, none the worse for it.");
    } else {
        say("", "Elder Rowan falls! Neighbours carry him home to recover.");
    }
    send_home("self", "house", "2,4", #{ hour: 7.0 });
}
```

He stands by his bed until seven (a bed's name in place of the tile would lay him down in it), the same man as in the village: he talks, takes gifts, his quests are open. Struck again there he
comes round again. At seven his schedule takes over. Without a script the action does the same with its fields: *Target* `self`, *Map*, *Spot*
(a spawn point, a piece of furniture by its name, or a tile `x,y`), *Until*, *Heal*, *Calm*.

## What characters carry

Characters have equipment and carried items too, set in the character editor for the definition or for one
placed character. Their stat block decides how they fight (a stat block without attacks attacks
with the weapon in hand, else unarmed); the weapon in hand gives its look and its condition on hit, use the items
they carry, and drop everything when defeated. The *Equip item*, *Unequip slot*, *Give item to
character* and *Take item from character* actions and the scripts `equip`, `unequip`,
`give_item_to` and `take_item_from` change what characters wear and carry during the game; the
changes are saved.
