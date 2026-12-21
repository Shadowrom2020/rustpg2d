# Checks by hand

What scripts, CI and the session machines can't reach: a line a check, with how to do it and what to
look for. Run them on a build of the release being checked (or its packages) and on a scratch copy of
the example (`example_project` without `saves/`), with scratch settings and library as in CLAUDE.md
(*Verification*). A check that passes leaves *Known gaps* in `Documentation/architecture.md` (§8,
*Never checked*); what it finds becomes a fix. Tick a line with the date and the release it was done
on: `- [x] (2026-12-20, 0.38.0) …`.

## Windows with a graphics card

- [x] **Vulkan, the game under Proton:** the Windows zip (or the example exported for Windows on the
  Publishing page) run on Linux with Proton (Steam's *Add a non-Steam game*, or `proton run
  rustpg-game.exe` with a scratch `STEAM_COMPAT_DATA_PATH`), `RUSTPG_GFX_INFO=1` in its environment;
  the example from the title screen to the village, a fight, a save and its load. Proton runs the
  game's own Vulkan path, the one Windows players get (0.42.0: the Windows game has no DirectX 12 or
  OpenGL). Look for: the same picture as on Linux (lights, shadows, see-through cover, the HUD's
  fonts), no `[gfx]` warnings, the `[gfx]` line naming the card and `Vulkan`.
- [x] **Vulkan, the editor under Proton:** `rustpg-editor.exe` from the Windows zip with Proton, the
  same way: the example's village opened, its Play tab, a map picture. Look for: the `[gfx]` line
  naming the card and `Vulkan`, the canvas and the Play tab drawn as on Linux. (The kept pictures are
  compared by `cargo test` on Linux's Vulkan; a Windows build of the tests is not needed.)
- [x] **The message boxes:** a project made before 0.41.0 opened (a copy of the example
  with the `engine_version` line taken out of its `project.ron`) in the game and the editor; the game started with the graphics driver disabled
  in the Device Manager (or, under Proton, with `WGPU_BACKEND=dx12`: no backend left). Look for: a
  Windows message box that says a graphics driver with Vulkan is needed and what to do, not a
  console that closes.
- [x] **File dialogs:** *Open project…*, a form's *Browse…*, *Export game* on the Publishing page,
  *Packs › Share as a pack…*. Look for: the native dialog, the path coming back into the field with
  `~` for the home folder, a path with spaces and non-Latin letters working.
- [x] **`create_project`'s paths:** the agent server's `create_project` given `C:\Users\…\Game One`
  and a relative path. Look for: the project where it was asked for, the window adopting it.
- [x] **The CJK font search:** a game with Japanese or Chinese added on the Languages page, without
  the starter's fonts in the project. Look for: the system's CJK font found and named
  (`fonts=` in the game's `status`), no boxes for characters.
- [x] **Exports from the Publishing page:** a game exported for Windows and for macOS on Windows;
  the Windows one started there, the macOS one on a Mac. Look for: it starts on its title screen,
  the export says nothing is missing.

## macOS

- [x] **The same on a Mac** (the test Mac, CLAUDE.md *macOS*): the file dialogs, the CJK font search,
  an exported `.app` unpacked with `ditto -xk` and started from Finder, the loading report
  (`RUSTPG_PERF=1`) against the Linux baselines. Look for: what the Windows lines look for; the
  `.app` passing `codesign --verify --deep --strict`; the loading steps within twice Linux's.

## Sound by ear

- [x] (2026-12-15, 0.42.0, the user on Linux) **Streamed music and ambience (0.42.0):** music and ambience are streamed from their files since 0.42.0, short
  effects decoded when they first play. Listen in the village, the forest and a fight: the music's loop point without
  a gap or click, a crossfade between two maps' music, the birds' loop (it repeats a part in the middle of its file), a
  fanfare over the music, the first footstep and the first click without a stutter; then in an exported game.
- [x] **The desktop:** the example played with sound: the title music and its loop point, footsteps
  on grass, wood and stone, a fight's sounds, rain, the tavern's ambience fading in and out at its
  zone, a dialog's voice blips. In the editor: a sound's tab (*Play*, *Loop*), the animation stage's
  sounds, the Play tab's game stopping its sounds when the tab closes. Look for: no clicks at loop
  points, nothing cut off, nothing playing on after its tab or game is gone, the Options' volumes
  doing what they say.

## Windows of the editor

- [x] **Torn-off windows across two monitors:** a map tab and the Play tab dragged out of the editor
  onto the second monitor (with a real mouse), drawn on, dragged back; a drag that begins in a
  torn-off window (an asset from a torn-off Library tab onto a map in the main window). Look for: the
  window where it was let go, its content drawn at that monitor's scale, the drop arriving.
- [x] **Under Wayland:** the same with `RUSTPG_WAYLAND=1` on a Wayland desktop. Look for: what the
  line above looks for; the windows' titles and the clipboard working.
- [x] **On Windows and macOS:** the same on both. Look for: what the first line looks for.

## Tall windows

- [x] **Windows taller than 1011 pixels:** the game and the editor maximised at 1440p and 2160p on a
  real card (lavapipe has drawn them, a card never). Look for: the view's scale following the window
  (`interface=` in `status`), poses sharp at their density, the HUD's parts in place, `fps=` and the
  `[perf]` frame lines in the village near 1080p's.

## Creators

- [x] **The ten tasks (§5) by the maintainer:** in a new game made with the basics, by the manual only
  (architecture §5, *The ten tasks*). Look for: each task done without help, the clicks near the
  counted ones; write down where it was long or unclear.
- [x] **`mcp_build`'s job by a model that knows nothing of the project:** an agent given only the
  agent server (`--headless --mcp PORT`) and the manual's `13-ai-agents.md`, asked for what
  `crates/studio/examples/mcp_build.rs` builds. Look for: a game whose `problems` lists no error and
  `play_test` plays through, the tools' answers enough to go on without the source.
- [x] **A real Meshy job on the Generate art page** (it costs credits: the maintainer's word first):
  one figure and one prop. Look for: the key and balance shown, the job's progress, the model coming
  into the project with its picture.

## The look

- [x] **The painted world (0.41), by the user's eye:** the example played by day, at dusk and at night: the soft ground's second textures
  (no repeat in a wide field), the water's lighter colour and sage shallows, the chapel's window glass glowing at night, the third picture
  of the thin panels and the grey stone wall, the forest's six added trees, the mine's depths. Look for: anything that reads worse than
  before (muddy, repeating, too bright or too dark); say which map and hour. Mended looks wait here, in `Documentation/architecture.md`
  (§8, *Known gaps*).
- [x] (2026-12-15, 0.42.0, the user: the Linux release build, and the example exported for Windows run under Proton) **Texture detail (0.42.0), by the user's eye:** the game at the window size you play in (and once full screen), Options ›
  *Texture detail* on *Automatic* (the default), then on *Full*, on the village, the forest and the harbour: nothing may look softer on
  *Automatic* than on *Full* (ground, walls of buildings, props, figures up close: the character window, the creator, a dialog's
  portrait). Then *View size* Closer, a larger window and photo mode zoomed in: textures get finer within a moment, without a hitch.
  Look for: a blurred wall or prop that stays blurred; a stutter when the window is resized or the option changed.
- [x] **Sheets that get their texture when first drawn (0.42.0):** since props drawn as 3D models name no sheet (0.42.0, *A prop with a model has no picture of its own*), only the 24 sheets of the buildings' wall, roof and opening pictures wait until something draws them (`texture_detail=…:later=N`, `[perf] map step=sheet_on_the_spot`). Play the village, the forest and the harbour and watch for a frame that waits when such a picture first shows (a script's *Show image* of one). Keep it, or have these sheets made at load again. **Kept** (2026-12-16: the user looked at the textures, also with the window made larger, and found them right; nothing in the example draws one of these sheets).
- [x] **The editor loads models as they are shown (0.42.0):** a big project opened, cards of props and characters scrolled, a map tab
  opened, the Play tab started and closed, the project closed and another opened. Look for: a card or a placed thing that stays empty,
  a long freeze while scrolling, memory that keeps growing after a project is closed (`RUSTPG_PERF=1` prints `[perf]` lines).
