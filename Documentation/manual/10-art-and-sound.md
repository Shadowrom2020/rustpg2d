# 10. Art and sound

## Sizes and layouts

- **Tiles** are always 32 × 32 pixels: the grid of collision, zones and positions. The game shows
  them isometrically, as 64 × 32 diamonds seen from the south-east and 30° from above: the
  ground's materials and flat props (rugs, mats, the black filler around rooms) lie on the
  diamonds, everything else (characters, props, trees) stands upright where its feet are, at
  √2 × its pixel size. A prop's *Hitbox* is also its footprint: props wider than a tile (houses,
  counters, beds) are drawn in front of or behind characters by that box.
- **Material textures** are seamless pictures up to 1024 × 1024 pixels in steps of 8, repeated over
  the painted ground (paint them in a ground material's tab, with the pixel editor at its top).
- **Characters** are 3D models, not textures ([Characters](06-characters.md#how-characters-look)).
- **Icons** (items, spells, achievements, shots) and **portraits** are picture files of their own,
  at most 64 × 64 (icons 32 × 32, portraits 64 × 64 work well), in `icons/`
  ([Database › Icons](05-database.md#icons)). **Props** without a 3D model use a
  [texture](05-database.md#textures): one frame of it, or a block of several frames for big props.
- **Textures** (`textures/`) are the picture files the game draws; one cut into frames is a
  **sprite sheet** (effects, emotions, a crop's stages).
- Keep images at most 2048 pixels wide and high; the editor shrinks bigger ones for display.

### High-resolution textures

A texture can carry more detail than its place in the world: its **Scale** (in the texture's
form) says how many image pixels make one world pixel. At **2×** a character frame is
drawn 64 × 64 pixels in the image and fills the same 32 × 32 place as a 1× texture, with twice
the detail; item icons are 64 × 64, and so on, up to **8×** (the new look's painted pictures: a
tile's 32 world pixels painted 256 pixels wide). Positions, hitboxes and tiles stay in world
pixels; a ground material says its own density (*Texture pixels per world pixel*).

The game draws the world smoothly at the size the window asks for (a world pixel of something
standing is about 2 screen pixels in a window 720 high, 3 at 1080, 4¼ from 1440 on; the player's
*View size* a quarter more or a fifth less): a texture shows all its detail when its scale is at
least that, and is filtered down (with mipmaps from 2× on) when it is more. The frame size
on the form is in image pixels; the form shows the size in the world below it. The pixel editor
works on the image's own pixels, and the texture and frame pickers show 2× frames at the same size
as 1× ones.

Positions of entities are their **feet** (bottom centre), which is how characters stand on tiles
and sort in front of and behind each other.

## The pixel editor

![The pixel editor with the dialog portraits](../images/editor-pixel.webp)

A **texture**'s tab shows its picture at the top with the grid its frames are cut by (a texture cut into several frames is a sprite sheet): *across*
and *down* cut it again by how many frames go each way, a click picks a frame, and its
**animations** (named runs of frames: *+ Animation from this frame*) play beside it.

**Paint** under the picture opens the **pixel editor** on the frame picked, large, on a chequered
ground. A ground material's tab has the same editor at its top for its texture, and **Draw…** at the
top of an item's, a spell's, an achievement's, a character's or a vehicle's tab opens it on that
icon's own file, whole (a blank 32 × 32 picture made first when there is none: [Database ›
Icons](05-database.md#icons)); there is no *+ Frame* or *Duplicate* there.

| Tool | Key |
|---|---|
| Pencil, eraser, fill, line, rectangle, pick colour | B, E, G, L, R, I |
| Select | S |

- The left and right mouse buttons draw with two colours (*Swap*, or X, swaps them). The palette
  shows the picture's own colours, then a few to start from.
- What is drawn stays inside the frame. **The frame as a whole**: *Copy*, *Cut*, *Paste* (a whole
  frame copied replaces this one), *Mirror* (left to right), *Clear*, and *Left* / *Up* / *Down* /
  *Right* (or Shift and an arrow key) move what is painted a pixel. **+ Frame** adds an empty frame after the last and **Duplicate** a
  copy of the frame being painted, which is painted in next (a texture of one row grows to the right,
  one of several rows by a row); the texture shows the new frames once the picture is saved.
- **A selection**: with the *Select* tool, drag a rectangle over the frame; a dashed frame shows
  it. *Copy*, *Cut*, *Mirror*, *Clear* (or Delete), the fill, and *Left* / *Up* / *Down* /
  *Right* then work on the selection only. Drag from inside it to move its pixels. *Paste* puts
  what was copied at the selection's top left corner (the frame's, when nothing is selected),
  where it floats, framed in orange: drag it where it goes. A click on the picture, Escape,
  another tool or another frame puts it down; it then covers what was under it, see-through
  pixels included. *Undo* takes a paste or a move back in one step. Ctrl+C, Ctrl+X and Ctrl+V
  work with the pointer over the picture. A material's texture is selected within its frame:
  what is moved out over the edge doesn't come back in on the other side.
- *-*, *+* and *Fit* set how large the picture is shown (it scrolls when it is larger); the
  **mouse wheel** over the picture zooms a step, keeping the pixel under the pointer where it is
  once the picture is larger than its room (Shift and the wheel scroll instead).
- A **material's texture** is painted **across its seams**: it is shown with part of itself on
  every side (a little darker), a stroke that leaves on one side comes in on the other, a fill
  goes on through the edges, and *Left* / *Up* / *Down* / *Right* move the seam into the middle. An
  animated one holds its frames side by side: the frame painted is picked above the canvas. Beside
  it **On the ground** shows the texture on a patch of four tiles a side, as the game's view sees
  ground, repeated as the ground repeats it, following every stroke. Saved,
  the ground of every open map shows it at once
  ([Definitions › Materials](05-database.md#materials)).
- The picture has its **own undo** (the *Undo* / *Redo* buttons, or Ctrl+Z with the pointer over
  it). **Save picture**, or *Save all* (Ctrl+S), writes the PNG, and the texture shows it everywhere
  at once.

AI agents (`edit_frames`) and editor scripts (`pixels …`) paint, duplicate, move and recolour
frames too.

## New assets

*New…* (**Ctrl+N**) makes any kind of asset: a **prop**, an **item**, a **ground material**, a
**texture**, a **structure**, a **3D model**, a **sound**, a **font**… *blank*, *as a copy* of
another, *as one of the asset library*, or **from a file**: a `.glb` (a prop's model, or a 3D model
for characters), a picture (a prop's picture, a texture, a ground material's texture: `.png`,
and since 0.36 `.jpg` and `.webp`, which are taken as PNG copies of the same name), a sound
file, a `.ttf` / `.otf` font. A file dropped on the window opens *New…* with it. The file is copied
into the project; the new definition opens in its tab. Characters: [Characters › New
characters](06-characters.md#new-characters).

### Parts that glow

A model's parts glow when its file says so (since 0.39): the glTF **emissive** colour of a material,
an `emissiveTexture` (a picture over the same UVs as the colour texture: black where nothing glows,
the glow's colour where something does) times its `emissiveFactor`, or only an `emissiveFactor` for a
material without a texture; `KHR_materials_emissive_strength` multiplies it. What glows is added to
the model's colour after the scene's light: a lit lamp's glass, a fire's flames, a candle or a
crystal keeps its colour at dusk, at night and in a shadow, where the rest of the model goes dark.
It is no light of its own (give the prop a *Light* for that, which also brightens the glowing part,
as it stands in its own light) and no halo; a map's darkness still dims it a little. In Blender: the
material's *Emission* colour or an emission texture, exported as glTF. A model painted with its glow
already in the colour texture (a Meshy model, a painted prop) gets one by a mask: copy the bright,
warm texels (the glass, the flames) into a new texture, black elsewhere, and set it as the
material's `emissiveTexture` with an `emissiveFactor` of about `0.6` (1 makes the part whiter than it
was painted). The repository's `scripts/art/props/mark_glow.py` does that (warm texels for fire and
lamps, `--cool` for crystals, glowing mushrooms or a pale flower, `--stained` for coloured glass, which
glows in its own colours at full brightness; `--mask` writes a picture of what
it marked, to look at first). Import keeps the emissive texture (made smaller like the colour
texture); the AI agents' `model_info` says whether a model glows. In the starter library the lit
states glow: street lamp, brazier, candelabrum, dungeon and wall torch, wall lantern, candle ledge,
the candles on a table (their flames' colour given an `emissiveFactor`: a model of plain colours glows by
its materials' factors), campfire, bread oven, forge, hearth and fireplace (lit), the crystals, the glowing mushrooms, the
moonpetal, the glowing shrine and the stained-glass window (brightest by day, faint at night); what is
out or off does not.

## Generate art with Meshy

**Generate art** (under *Game* in the Project browser) draws new art with your own
[Meshy](https://www.meshy.ai) account. Enter your **API key** there once (it is kept for your user
only, apart from projects, and never shown to AI agents); *Ask for the balance* shows your credits.
The page also picks who draws the pictures (the cheapest, *Nano Banana 2 Lite*, costs 3 credits a
picture), a **budget of a session** (it stops when the session has spent it) and *Ask a second time
before spending*. *Generate art…* in a prop's, an item's or a character's header opens it for
that one.

Choose what to make, give it an id and describe it. While the id and the description are empty
they show an example that fits the kind chosen (since 0.42: `moon_charm` and a silver moon charm
for an icon, an old village elder for a portrait, a grey wolf for a creature, a slender iron spear
for an item's model, a stone well for a prop's), changing with the kind and never in the way of
what you typed. Pictures:

- **Item icon**: 32 × 32, in the style of your items' icons.
- **Portrait**: head and shoulders for dialogs; *Portrait of* makes it that character's dialog
  portrait when added (made 64 × 64).
- **Painted image**: a picture for *Show image* (up to 1024 pixels).

The 3D kinds (characters are 3D models; see [Characters › How characters look](06-characters.md#how-characters-look)):

- **3D character**: a person, modelled, rigged and animated. Meshy first draws a turnaround picture
  (front, side and back in an A-pose with empty hands, no weapons; 3 credits). Then it builds a
  3D model from the
  three views (30), gives it a skeleton (5) and animations from its library (3 each): walking,
  standing, the chosen attack (sword slash, overhead blow, spear thrust, bow shot, club smash,
  spell cast), a hit reaction and sitting on a chair (*a woman* picks the women's sitting clip).
  **Extra animations** add clips for work (3 credits each): *craft* (hammering at an anvil),
  *farm* (bending to pick crops), *chop* and *sleep*; fishing, sweeping and reading have no clip in
  Meshy's library and play idle with the tool in hand (the figure kit's people have `read` and
  `sweep` clips of their own). About 50 credits; each step takes one to three minutes. *Add to project* writes `models/<id>.glb`
  and `models/<id>_clips.glb`, adds the 3D model with its clips mapped to the animations and a
  character using it. Mark its colour features in the 3D model's form afterwards.
- **Model it from** (3D characters and creatures, since 0.36): a figure sheet of the project
  instead of a picture Meshy draws: its frames standing to the front, the left and the back are
  shown and are the views Meshy models from (the picture step and its credits are left out).
- **3D creature**: an animal or monster: a picture and an unrigged model of it (33 credits). Meshy rigs only people, so it is added as a 3D
  model without a character; a rig template animates it, its joints moved by hand where they sit
  wrong ([Characters › How characters look](06-characters.md#how-characters-look)).
- **Item 3D model**: the **Id** is an existing item. With a **description** Meshy first draws a
  clean picture of it (the icon as the reference: same colours and parts, in proper proportions;
  long things upright, handle at the bottom) and models that (33 credits); without one it models
  the icon itself (30 credits; a 32 px icon gives a bulky model). *Add to project* gives the item the model,
  held as its kind says (hold style, length, hold point estimated): check it in the item workshop at
  the top of the item's tab.
- **Prop / building 3D model** (since 0.35): the **Id** is an existing prop (make it first: its
  hitbox's width is the model's). Meshy draws a concept from the prop's picture (and the
  **description**, if any: needed when the prop has no picture) the way the library's props were
  made, then models it (34 credits). *Add to project* stands the model on the ground in the middle of
  its footprint, writes `models/<prop>_3d.glb`, adds the 3D model as wide as the hitbox (the hitbox
  grows as deep as the model, so collision and the drawing order fit), gives the prop the model and
  renders its pictures from it. Placed copies turn with **R** and cast a shadow.
- **3D model clips**: more animations for a rigged 3D model of the project (the **Id**; no
  description): tick the **weapon animations** (`attack_1h` … `block_weapon`, mapped to those names
  with their hit points) or `sneak`, `craft`, `farm`, `chop`, `sleep`. Meshy rigs the model's file
  again (5 credits: its old rig expires after three days) and makes the clips (3 each); *Add to
  project* writes `models/<id>_clips.glb` as one of the model's *shared clips*, fitted to its own
  skeleton when it loads. Other models can then take them (*Take clips from another model…* in
  their workshop, [Characters › Weapon animations](06-characters.md#weapon-animations)).

**Draw it** says the cost first; a picture then takes about a minute, a 3D step one to three. The
jobs are listed with their steps and results; **Again: …** draws a picture again if Meshy got
something wrong (a wrong colour, a part missing such as a hood or a belt; in 3D jobs it makes that step again with the steps after it, e.g. a new rig needs new
clips). A finished 3D job shows its model beside its picture as a cloud of coloured points, to
look at from every side before it is added: drag it round, or *Turn left* / *Turn right*. **Add to
project** writes an icon as the item's icon file (`icons/items/<id>.png`, the item made when there
is none yet), a portrait as its character's (`icons/portraits/<character>.png`), other pictures as
an image and its texture, plus a prop (props) with that id when there is none yet; 3D jobs write their model files (made smaller: textures
as the game uses them, clip files without the mesh); the new texture's tab paints it (touch it up
with *Paint*). Each job says what it cost. Agents can do all of this from a chat ([AI agents](13-ai-agents.md#drawing-art)).

The rig templates are made by `scripts/art/rigs/templates.py` (Blender).

## Describing art well

What the art work of 0.41.0 (the figures from base meshes, heads, hair and beards, armour, hoods, props, buildings) taught,
as far as the repository's notes record it. Where the notes say nothing, this part says nothing: no length of description
was ever measured, and what follows are findings, not rules.

**What the page does for you.** Your description is put at the end of a fixed request that already says how to draw the
picture, so describe the thing and leave the framing out:

- A **3D character** is drawn three times (front, side facing left, back) standing straight in an A-pose, *both hands empty,
  no weapons, no sheaths, nothing hanging from the belt*, on plain white, no text, no shadows. Leave held things out of the
  description and make them as items ([Item 3D model](#generate-art-with-meshy)).
- A **creature** is one whole animal on all its feet, seen from the front and a little from the side. An **item** is one
  whole object, long things upright with the handle at the bottom, in true proportions (*slender shafts and handles, not
  chunky*), no hands. A **prop** is one object standing on its base, seen from the front and a little from above and from the
  right, painterly and realistic, no ground, no people. An **icon** is one centred object with a dark outline, in the style
  of your project's own icons when it has some. A **portrait** is head and shoulders facing the viewer.
- It refuses a description shorter than eight characters (*describe it in a few words: what it looks like, what it wears or
  holds*); only an item's or a prop's 3D model may have none (the item is then modelled from its icon, the prop from its picture).
- For an item's or a prop's **3D model** the description also goes to Meshy as the text that paints the texture, so name the
  colours and materials you want there.

**What to name.** The notes record no description that was measured against another, and no best length: the page's own
examples are one line each, such as the 3D character's `an orc shaman, grey-green skin, a bone necklace, a ragged red
cloak, bare feet` (the subject, its colours and materials, the parts that make it known; nothing held, see above), and
the tests use `a slender iron spear`. The suit of armour the library wears is recorded by its parts and materials: cuirass,
pauldrons, couters, tassets, greaves and sabatons, painted steel and leather straps.

**One subject a request.** Every request of the page says *a single* creature, item or object, and the icon *one single
icon*. The notes show what the other way costs afterwards: hair that came as a sheet of several busts needed the fitting step to
cut one bust out of the sheet (and turn one seen from behind to face front) before it could be used.

**Reference pictures help.** An item's icon, a prop's picture and a figure sheet of the project all go to Meshy as the
picture to follow (*keep its colours and parts, but draw it detailed and in proper proportions*), so the page asks for an
existing item or prop first. A 32-pixel icon alone, with no description, gives a bulky model. A figure sheet (*Model
it from*) saves the picture step and its credits. For the props of the library the concept pictures were drawn from the old
picture of each prop with the approved first building as the style reference; seamless ground textures were painted from the
old tile repeated four by four, so that every stone and plank kept its size.

**Size.** A prop's model is as wide as the prop's hitbox: give the prop a hitbox of the real size first. Props whose sizes
were guessed from their footprints came out small (the well of the first batch), so props are sized in metres against a
person of 1.75 m.

**What Meshy does not do.**
- It forbids nudity. Describe people dressed.
- It rigs people only (animals and monsters get a rig template), makes at most twenty clips for a file and joins at most ten
  library animations into one.
- It refuses a request when the account has too few credits (402), when too many of your tasks are still running (*wait for
  one to finish*: 429) or when the key is wrong (401); the page says Meshy's own reason.
- A rig lives three days: clips made later need the model rigged again (5 credits).
- Meshy's models are dense: its busts had 0.7 to 1.4 million triangles, and a hair piece of seven million was too much for
  Blender; the editor makes a model smaller when you add it.

**Sizes and costs** (credits; the page says the cost before it draws, and each job what it really cost): a picture 3 to 12
by the picture model you choose (3 *Nano Banana 2 Lite*, 4 *2.1*, 6 *2*, 9 *Pro*, 12 *GPT Image 2*); a 3D model 30 (33 for an
item drawn from a description, 34 for a prop with its concept picture); a rig 5; an animation 3; a 3D character about 50. The
library's first batch of props (10 concepts and 8 models) cost 280 credits and the next 40 props about 1,560; a budget
planned about 15 per cent more for pictures drawn again. The look study found 512 pixels enough for a prop's texture and 1024
for a figure's at the game's size; the hair pieces of the figure kit have 512 pixel textures and 3,500 to 8,100 triangles, its
plate armour 10,475 triangles and about 800 KB.

**What to mend afterwards.** Look at every result from all sides before *Add to project*, and then:
- **Which side is the front.** A model's outline cannot tell a chest's front from its back, and concepts drawn facing east
  needed a quarter turn: the library's models were each checked by eye against their picture, and four needed a turn by hand.
- **Joints.** A bandit chief came with the bones of his right arm backwards: look at a rig's joints, and move them by hand
  (the creature's rig template has draggable joints).
- **Small detail.** The first chapel model smudged the door and the stained glass; the library's ordinary buildings are
  built from parts in the editor instead (a building prop), which is cheaper too.
- **Colours.** Mark the colour features in the 3D model's form. Hair pieces were made one hue under a mask, so every hair
  colour takes it evenly; ornaments that must keep their colour (a beard's metal rings) are left out of the mask.
- **Relief.** The engine draws a model's colour only, so a normal map's relief was baked into the colour first: put ornaments
  into the *texture*, not into the shape.
- **Plates and shells.** A plate armour that fits well was a suit of separate closed pieces with thickness and a gap of 1 to
  2 cm over the body, ornaments in the texture, no mannequin, hands or helmet in the file, in the A-pose, made on the base
  mesh of the human man if possible. Meshy's hair came as open shells (a remesh tore them apart), its hood folded at a
  dragonborn's nape and the lames of its sabatons as flaps: the kit's scripts mended these
  (`scripts/art/kit/meshyhair.py`, `meshyarmour.py`; closed into an envelope, smoothed).
- **A pale cloth on the grey bust.** Meshy's pieces come on a light grey bust; a hood whose wool is as light as that grey
  could be told from the bust only by having no hue.
- **Painting over a model you already have** (retexture, 10 credits) was tried on the kit's head and clothes and dropped: it
  added folds and a collar but moved the colours (a blue tunic came back dark teal).

## Sounds and music

A sound's tab plays it at the top (*Play*, *Loop*, *Stop*, with its length), with its waveform, the
part a loop repeats dragged by its ends and its volume ([Definitions › Sounds](05-database.md#sounds));
its form has the file (*Browse…* copies one into `sounds/`), a volume, the loop's ends and a caption. *New…* › Sound › *from a file* makes
one.

- **Formats**: WAV and **Ogg Vorbis** (`.ogg`; keeps music small). Opus, FLAC and MP3 aren't
  supported; a file in another format is reported by name when the project loads.
- Sounds are mixed at **44.1 kHz**, so that rate plays best.
- **Music loops without a gap.** Each map can have its music (map settings), and the *Play music*
  action switches it. The engine prepares music so the loop point is seamless; a track whose length
  is a multiple of 4096 samples at 44.1 kHz plays exactly as it is.
- **Game sounds** (the *Sound* page) are the sounds the game plays by itself: pickups, attacks,
  hits, dialogs, doors, and the **battle music** while enemies engage the player (crossfaded in and
  out over 0.8 s; a map may choose another or none). The rain has its own built-in sound. Two of
  them are **music effects** (fanfares): *Level up* plays when the player reaches a new level,
  *Victory* when a fight ends in which the player defeated enemies (left empty, there is none).
  The music ducks under a music effect and comes back after it. The example has both fanfares
  (`fanfare_level_up`, `fanfare_victory`, also in the starter library); it plays the level-up one
  by itself and the victory one when Grumbold the cave troll falls, not after every rat.
- **Sound control in events**: *Play sound* has a **volume** (times the sound's own), a
  **pitch** (1 = as it is, 2 = an octave higher and faster, 0.5 = an octave lower) and a **pan**
  (-1 left, 1 right); a pitched or panned sound is made once and kept. *Play music* has a **crossfade** time: the old track fades out while the new one fades
  in. *Play music effect* plays a fanfare once while the music ducks.
- **The music of the starter library**, eight looping tracks composed in a note notation and
  rendered by a small synthesizer (`scripts/sounds/music/`: `cargo run --release -- OUT_DIR [ID…]`
  in that folder):

  | Sound | Title | For |
  |---|---|---|
  | `music_village` | *Market Day* | a town by day |
  | `music_night` | *Lanterns at Night* | a town at night |
  | `music_tavern` | *The Copper Kettle* | inns and taverns |
  | `music_forest` | *Whisperwood* | forests |
  | `music_travel` | *The Open Road* | the road, the wilds |
  | `music_dungeon` | *The Old Mine* | mines, caves, dungeons |
  | `music_battle` | *Steel in the Woods* | fights |
  | `music_boss` | *Grumbold's Wrath* | a boss fight |

  The fanfares `fanfare_level_up` and `fanfare_victory` go with them. **In the example** the village
  plays *Lanterns at Night* from nine in the evening to half past five (the common event *Night
  music*, parallel while `calendar_on`, runs `town_music()`), the mine and the Deep Caves play *The
  Old Mine* (the mine without battle music: its fights stay in the dark, except Grumbold's, whose
  *Combat start* trigger plays *Grumbold's Wrath* and whose defeat brings *The Old Mine* back), and
  the Wilds *The Open Road*.

  Four longer recorded pieces came with 0.42, a fifth with 0.48 (Ogg Vorbis like the others, the silence at their ends cut so they loop
  without a hole):

  | Sound | Title | For |
  |---|---|---|
  | `music_elden_meadow_theme` | *Elden Meadow Theme* (2:21) | a title screen, the credits |
  | `music_elden_meadow` | *Elden Meadow* (2:47) | a village by day |
  | `music_verdant_realm` | *Verdant Realm* (2:02) | forests, the wilds |
  | `music_clash_of_silk` | *Clash of Silk* (3:21) | fights |
  | `music_beyond_the_ancient_ridge` | *Beyond the Ancient Ridge* (2:57, since 0.48) | journeys on a world map |

  **The example plays them** instead of the synthesizer's: *Elden Meadow Theme* on the title screen and under the credits rolled from it, *Elden Meadow* in the village by
  day (`town_music()` goes back to it in the morning), *Verdant Realm* in Whisperwood and in the Wilds, *Clash of Silk* as the game's battle music
  (*Game › Sound*), *Beyond the Ancient Ridge* on the travel screen of the Emberbrook region (the world map's *Music*). The harbour
  and Gull Isle keep *Market Day*; *Whisperwood*, *The Open Road* and *Steel in the Woods* stay in the library for your own maps.
- **Effects of the starter library**: menu and window sounds (`ui_move`, `ui_confirm`, `ui_back`,
  `ui_error`, `coin`, `page`, `quest_done`: the example's *Quest reward* common event plays
  `quest_done`) and spell sounds by kind of magic (`magic_frost`, `magic_thunder`, `magic_heal`,
  `magic_dark`, `magic_force`, `magic_charm`, `magic_acid`, `magic_ward`, `magic_summon`, beside
  `fireball` and `explosion`): every spell of the library has the one that fits its damage, its
  healing or its school (the spell's *Sound*). They are made by
  `scripts/sounds/make_sounds.py` (`python3 make_sounds.py OUT_DIR [NAME…]`).
- **Licences:** `sounds/CREDITS.txt` in the starter library and the example lists every sound and
  where it comes from: all were made for R(ust)PG and come under its MIT License, except the four
  recorded pieces of music of 0.42, which were generated with an AI music tool and are in the public domain (CC0 1.0).
- Players set the volume of music, effects and ambience in *Options*.
- **Captions**: a sound's *Caption* (its form) is written on screen when it plays for
  players who turned on *Captions* (Options › Accessibility), with the side it came from for sounds
  of characters and props in the world (hits, swings, doors, locks, gathering, a *Play sound* action
  of a character or prop); a new music track shows *Music: <its caption>*. The example's and the
  starter library's sounds have captions (*Door opens*, *Dog barks*, *Market Day*…); footsteps, the
  pickup and the dialog blip have none.

## Soundscapes and footsteps

How a place sounds comes from two things, both without events or scripts:

- **Ambience zones** (the Zones tool's *Ambience*, [Objects and zones](04-objects-and-zones.md)): a
  looping sound, full inside the zone and fading out around it. A zone over the whole map gives
  it a constant background (birds outdoors, a tavern's murmur indoors); a narrow zone with a few
  tiles of fade follows a river. Loops play without a gap, like music.
- **Footsteps**: a material's **Footsteps** sound (its form) plays on its painted
  ground. A step falls where a foot lands in the walk animation (two per walk
  cycle, quicker when running); characters within six tiles step too, quieter the farther away
  they are, and every step's loudness varies a little.

The starter library has ambience loops (`amb_birds`, `amb_river`, `amb_tavern`, `amb_wind`,
`amb_drips`) and footsteps (`step_grass`, `step_dirt`, `step_stone`, `step_wood`, `step_snow`,
`step_sand`, `step_gravel`, `step_water`, `step_mud`, `step_ice`), already set on the starter
materials (sand, gravel paths and rubble, puddles and shallow water, mud, frozen lakes too). In the example, birds sing
over the village, the forest and the Wilds, the stream rushes along its banks, the wind blows in the
Wilds, water drips in the mine and the tavern murmurs.

## Emotion icons

Emotions are animations of a sprite sheet: a texture of the kind **Emotions** (the texture's
*Kind*). The starter library's `emotions` sprite sheet has 32 × 32 frames, three per emotion in one row
(a speech bubble with a symbol), and an animation per emotion under *Animations* (name, first and
last frame, speed). To add your own, draw frames on that sprite sheet or on a new *Emotions* texture and add
an animation named after the emotion: *Show emotion* and `emote()` find it by that name.

## Parallax images

Sky, abyss, mist and cloud-shadow layers are textures drawn whole, set in a map's settings
([Maps › Parallax layers](03-maps.md#parallax-layers)). Images that tile seamlessly look best.
