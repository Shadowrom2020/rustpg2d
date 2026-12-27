# Measurements

The numbers that were measured on R(ust)PG, the latest of each kind, each with its date and how it was taken.
[architecture.md](../architecture.md) says what they decided; older numbers are in git history
(`git show c7e47071:Documentation/architecture.md`, §8). They were not taken again for this file.

**The machine**, unless a line says otherwise: a desktop with an Intel Core i7-14700T (28 threads) and an NVIDIA RTX 4060, Linux,
Vulkan, the picture drawn off screen at 1280 x 720 without waiting for the screen. It was shared with other work, which only ever adds
time: loading varied up to twofold between runs, frames by about a third. *Example* is `example_project`, whose start map is the village;
*stress* is the project that `scripts/perf/stress.py` makes: a map of 200 x 200 tiles with about 3,500 things on it.

**To take them again:** `scripts/perf/measure.sh PROJECT OUT.md` plays a project the same way each time and gives the medians of three runs
(`scripts/perf/README.md`). `RUSTPG_PERF=1` prints the loading report and a frame's time by system as `[perf]` lines, which the
manual's `17-testing.md` explains. A new number replaces the old one of its kind here.

## Loading and frames

`measure.sh`, debug build, medians of three runs, 2026-12-25 (in brackets: 2026-12-24):

| | Example | Stress |
|---|---|---|
| first frame since the start (ms) | 2171, best 1589 (1948 and 1903) | 3098 |
| a frame standing (ms) | 2.2 (2.1) | 16.4, best 8.7 |
| a frame walking (ms) | 2.0 (2.0 to 2.2) | 17.4, best 8.5 |
| a frame of a fight (ms) | 3.9 (3.3 to 3.5) | - |
| a fight's first round, 30 fighters (s) | - | 2.4 |
| the worst frame of a map change (ms) | 41.2 (37 to 41) | 21.5 there, 64.3 back |

**The ground materials' pictures** (debug build, 2026-12-27, two other builds running beside it, so every number is higher than above; the
build before and the one that keeps their colours started in turns, medians of nine and six starts after a first one):

| | Example before | Example now | Stress before | Stress now |
|---|---|---|---|---|
| the step `materials` (ms) | 168 | 1.0 | 204 | 1.3 |
| all assets (ms) | 1311 | 1130 | 1662 | 1493 |
| first frame (ms) | 2639 | 2473 | 6441 | 6151 |

A first start (`measure.sh`, cold) decodes them as before: 116 and 218 ms before, 157 and 179 now on the example, 156 and 223, then 244 and 241 on the
stress project, the same work within the machine's noise; the kept file is a few kilobytes.

**A release build** (`measure.sh`, three times three runs, 2026-12-26, on a machine that was busier than on 2026-12-06, when the village took 1.1
to 1.2 ms standing and the stress map 3.1): the example 1.7 to 2.0 ms standing, 1.8 to 2.0 walking, 2.3 to 4.5 in a fight; the stress map 16.5 to 16.8
standing (best 10.4), 15.9 to 16.3 walking (best 10.1). The build before the simulated cloth, taken in turns with it: 1.4 to 1.8, 1.4 to 1.9 and 1.9 to
2.9; 11.4 to 15.7 (best 9.0), 15.2 to 15.7 (best 8.1). The runs of one build differ by as much as the two do.

**A map change** (debug build, the driver's shader cache cold, 2026-12-10): the worst frame of the first second was 10.3 ms into the
village, 17.2 into the forest and 3.4 into the tavern. The next map was ready 0.31 s after the fade began into the village and 0.36 s into the
forest, where the fade itself takes 0.25. On 2026-12-15 (release) it was about 0.3 s.

**Buildings in styles** (release, a save loaded on each map, the medians of three runs, in brackets the straight buildings before them, two
runs, 2026-12-26):

| | Harbour | Village |
|---|---|---|
| the longest frame while the map is prepared (ms) | 42.0 (43 to 46) | 49.6 (48 to 50) |
| the worst frame of the first second (ms) | 26.9 (21 to 27) | 22.6 (20 to 21) |
| the map ready to be entered (ms) | 682 (509 to 608) | 709 (613 to 666) |
| a frame standing (ms) | 2.9 (1.9 to 2.1) | 2.4 (2.1) |
| textures on the card (MB) | 435 (542) | 373 (423) |

The buildings' meshes on the harbour are 823,000 triangles and 47 MB (240,000 and 15 before; debug build). The styles' pictures lie on pages
all buildings of a style share, which is why there is less on the card than before.

**What a system costs a frame** on the stress map, standing (release, 2026-12-01): patrols 0.43 ms for 400 walkers, the clock 0.13, the occupancy
grid 0.27; path searches below 0.04 ms.

**Cloth** (release, 2026-12-26): 49 figures in robes, dresses and cloaks standing on the screen take 1.4 to 1.5 ms for all their cloth, chains
included, in a frame that is a sixtieth of a second long (`RUSTPG_FIXED_STEP=0.0166667 RUSTPG_VSYNC=0 RUSTPG_PERF=1`, the `cloth` system; medians of six runs in
turns with the engine before skirts spanned from leg to leg and arms pushed cloaks: 1.1 to 1.3 in the same minutes; with other work on the machine
both read about a third more, 1.6 before and 2.0 after). The chains of bones before all of it took 0.43 to 0.45. With their drawing that scene's
`draw_standing` is 2.9 to 3.2 ms, before the sheets 1.7. On the stress map the cloth is 0.31 to 0.32 ms (0.13 to 0.21 before) and `draw_standing` 5.1 to 5.5 (3.1 to 4.6), in the village 0.03 ms, as before.

**The editor** (2026-12-01): its map view of the village draws in 0.4 to 1.9 ms of processor time a frame, and it holds 60 frames a second with
six maps open, one of them 1024 x 1024. The starter library's 2,681 assets are read with their filters in 96 ms, a library of 6,991 in 144.
An agent's `place_entity` took 8 ms on an empty map of 200 x 200 and 17 ms with 3,500 things on it (release). `stress.py` builds its project
through the agent server in 93 s (debug).

**The test Mac** (M2, Metal, taken with 0.36): 60 frames a second in the house and the village. Handing a village frame to Metal took about 5 ms,
against 0.3 with Vulkan on Linux.

## Water and chasms

- Water, the largest map (1024 x 1024 tiles), debug, 2026-12-15: a stroke at the largest river's bank makes that river again in 80 to 116 ms on
  the thread and 2 to 6 ms of the frame; a stroke far from water takes 14 ms on the thread. Asking whether anything changed takes 0.11 ms a frame.
- Chasms, debug, 2026-12-18: the walls of a ravine (14,508 vertices) are built in 6 to 9 ms; a stroke in the editor takes 5.7 to 9.2 ms. The
  built-in rock's picture takes 109 ms, once for a project.

## Software renderer

Mesa's llvmpipe 26.3.1 in a container on 6 cores, release build, 2026-12-15:

| | Figures | Triangles | A frame (ms) |
|---|---|---|---|
| the village's start | 9 | 182,833 | 24 |
| the village's corner | 2 | 70,593 | 20 to 34 |
| the forest | 2 | 117,570 | 14 to 21 |

Nearly all of it is the rasterizer. Seven more figures cost about 4 ms, so lighter figure models were not built. About half the frames
took 55 to 89 ms instead, for a reason not found.

**Loading in the smoke run** (2026-12-14, debug): 2,750 to 2,810 ms until the game is made, 1,790 with a graphics card. `scripts/ci/smoke.sh` keeps
2,800 (`LOAD_KEPT_MS`) and fails above a multiple of it.

**Kept pictures** (2026-12-03 and 2026-12-09): the card that wrote them gives them back byte for byte. On the software renderer the items' cards
differ in 0.58 % of their pixels (1.008 % on CI's Ubuntu 22.04 on 2026-12-18), the map view in up to 0.29 %, the game's picture
in 0.08 % and its minimap in 2.3 %, the editor's other screens in none or 0.005 %. The shares allowed (§7 of the architecture document) follow from these.

## Memory

**Long runs** (debug, 2026-12-25). For 40 minutes the game loaded saves, changed maps and fought. Resident and swapped memory on entering a map,
in the second cycle and in the fifteenth, in MB:

| | Shop | Forest | Village |
|---|---|---|---|
| in all | 773, 891 | 1067, 1189 | 920, 1060 |
| without what the driver and the game's heap hold | 270, 271 | 225, 231 | 243, 254 |
| in all, before `sys::keep_memory_together` | 995, 1216 | 1469, 1705 | 1290, 1519 |

What still grows is the NVIDIA driver's (620.85.02): about 300 bytes a frame, off screen only. In a window, the village without a frame limit
took 681 MB after 30 s, 684 after two minutes and 636 after seven, in 136,000 frames (2026-12-26).
Giving memory back costs 0.1 to 0.35 s until the first frame and about 0.2 ms a frame in the village (3.6 to 3.9 ms instead of 3.4 to 3.7).

**The editor without a window** (2026-12-25), `mcp_smoke` three times on one project: 665 MB at the start, then 2625, 1830 and 1850, and 1.71 GB after
14 minutes without work.

**Models:** the village's hold 370 MB when the game is made (0.42), above the 192 MB (`LET_GO_ABOVE_MB`) from which a map change lets go of them.

## Building and testing

**After a change to one file of the engine** (debug, `-j 6`, 2026-12-25), `cargo build --workspace` takes 17 s: the engine 10, `editor-core` 5, the
editor 4, the game 2, some of it side by side. The game alone takes 15 s, a change to gfx 18, one to the editor's `shell.rs` 5. An
engine split in two would save under a third at best, so it stays one crate.

**The play tests** (2026-12-24, two at a time on a graphics card): 219 to 251 s for all of them, and 1,107 processor seconds instead of 1,691
since a test loads only what it asks for. A test in a small room takes about 500 MB; one in the village 2.3 GB.

**A full build of the figure kit** (2026-12-26, `build.py --out DIR --jobs 6` with an unused `DIR`): 22.5 minutes, 19 of them the figures on the
mesh bodies; applying it to the example and the starter library (`sync.py --built DIR --yes`) 2.6 minutes.

**A checkout** takes 829 MB on the disk with the example's shared files as hard links, 1,318 without (2026-12-24).

**CI** (2026-11-30): a pull request costs 9 to 13 minutes of a runner with a warm cache, 16 to 21 for a cold compile job; a release pull request
takes 20 to 28 minutes, most of it the macOS builds.
