# The editor's walk-through

The editor's half of the complete test (ROADMAP.md, *0.45.0: A firm base*). It drives the real
editor window through `RUSTPG_STUDIO_SCRIPT` on scratch copies of the example project. What it
covers and what it found: `Documentation/dev/complete-test-editor.md`.

```sh
cargo build -j 6 -p rustpg-editor -p rustpg-game
cargo build -j 6 -p rustpg-editor --example mcp_smoke --example mcp_build
cargo build --release -j 6 -p rustpg-game        # stage 10 (exports)
scripts/editor-walk/run.sh WORK                  # every stage, about half an hour
scripts/editor-walk/run.sh WORK 04 05            # the stages whose file name starts so
python3 scripts/editor-walk/walk.py --try WORK example "map.open village; status"
```

- A stage is `stages/NN-name.py` with `def stage(t)`; it prints `PASS` / `FAIL` / `KNOWN` / `NOTE`
  lines. `KNOWN` is an expectation that a finding says is not met yet (`known="E3"` of a check): it
  is counted apart, and when the finding is mended the line turns into `PASS … (E3 no longer
  happens)`; then `known` is taken off. No check has one now: E1 to E21 are mended.
- Pictures are written to `WORK/pictures/<stage>/`, each run's script and output to
  `WORK/logs/<stage>/`. A picture counts once somebody has looked at it.
- A stage that passed removes its projects, homes and libraries again (they came to 34 GB) and
  keeps its pictures and logs; a stage with a `FAIL` keeps everything. `WALK_KEEP=1` keeps all.
- Every editor run gets a home, settings, editor config and library of its own under `WORK`;
  repository mode is off; no network source is read. `WORK` may not be inside the example or the
  starter library.
- Where `mutter` and `dbus-run-session` are installed the walk starts a compositor without a screen
  for the editor's windows (a virtual 1920 x 1080 monitor) and stops it at the end: on a covered
  desktop the editor drew less than a frame a second and frame-dependent checks failed.
  `WALK_DISPLAY=session` uses the display there is. `RUSTPG_OFFSCREEN=1920x1080` in front of `run.sh` opens no
  window at all (the editor and its games drawn off screen) and starts no compositor. The stages point at
  tiles, which a smaller window than the editor's own (1500 x 800) doesn't show: a smaller size is refused.
- Stage 09 listens on ports 7791 to 7793 (`WALK_PORT` moves them), stage 03 and 08 on 7741 and 7755.
- Stage 10 blocks the network for the export (the AppImage runtime is not downloaded) and builds a
  Flatpak bundle when the `flatpak` command is there.
