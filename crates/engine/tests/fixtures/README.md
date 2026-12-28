# Test fixtures

Files the tests and the smoke run load. Files of versions before 0.45.0 are not read any more
(the maintainer's decision of 2026-12-24): projects below `format` 2 (or without one), saves below
`SAVE_VERSION` 4, maps below format 5 and packs below format 3 are refused with the one message
`project::MADE_BEFORE_045`, so no file of an earlier version is kept here.

| Fixture | What it is for |
|---|---|
| `saves/minimal.ron` | only the fields of a save without a default: `state::tests::minimal_save_loads_with_defaults` and `tests/play/intro.rs` load it |
| `saves/save-current.ron` | a quick save written by this version's game in the example's house, with `fixture_flag`, `fixture_var` = 7 and two potions; the smoke run (`scripts/ci/smoke.sh`) moves it to the village's edge and loads it |
| `model_two_bones.glb` | a two-bone skinned model for the model loader's tests |

`saves/save-current.ron` was made on a scratch copy of the example (without `saves/`), with the
variables that keep the run off the real settings:

```sh
HOME=$S/home RUSTPG_SETTINGS_DIR=$S/settings RUSTPG_MUTE=1 RUSTPG_OFFSCREEN=1280x720 RUSTPG_AUTOPLAY='wait 2;
  console flag fixture_flag; console var fixture_var 7; console give potion 2; wait 1;
  press f5; wait 2; status; quit' \
  target/debug/rustpg-game $S/proj --no-title --dev --map house --spawn start
cp $S/proj/saves/quick.ron crates/engine/tests/fixtures/saves/save-current.ron
```

Make it again the same way when `SAVE_VERSION` is raised (and change the `version:` the smoke run
looks for). The fixtures are changed or removed only with the maintainer's word.
