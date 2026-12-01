# Compatibility fixtures

Files written by 0.35 and the save games of the releases since; `tests/compat.rs` loads them, so a change that stops them from loading fails
the tests. Projects of versions before 0.35 are not read any more (0.35 converts them; this
version refuses them with the message `project::MADE_BEFORE_035`).

| Fixture | Origin |
|---|---|
| `project-0.35.0/` | `project.ron` and `defs/` of the example project at tag v0.35.0-alpha.1 (`git show v0.35.0-alpha.1:example_project/…`): they load with no entry left out (`definitions_of_0_35_0_load`); items still have their `held` pictures and spells `effect: Parts`, fields this version drops when it writes them |
| `maps/village-0.35.0.map` | the example's village at tag v0.35.0-alpha.1 (map format version 3) |
| `saves/save-0.35.0.ron` | a quick save written by the game of tag v0.35.0-alpha.1 (built from `git archive`), in the house with `fixture_flag`, `fixture_var` = 7 and two potions (save layout 2); the smoke run (`scripts/ci/smoke.sh`) loads it too |
| `saves/save-0.36.0-alpha.1.ron`, `saves/save-0.36.1-alpha.1.ron` | the quick save of each release's game, played as below; `saves_of_the_releases_since_0_35_load` checks what they hold and that today's writer writes them again byte for byte |
| `saves/minimal.ron` | only the fields of a save without a default |
| `project-0.27.0/project.ron` | the example's `project.ron` at tag v0.27.0, without a rules version: an older project, refused (`projects_before_0_35_are_refused`) |
| `packs/asset-package-0.35.0.r2dpack` | an asset package as 0.35 wrote one (`Bundle::to_pack`: a zip of `manifest.ron` + `files/…`), with the starter library's barrel, its painted picture (both from tag v0.35.0-alpha.1) and a script function |
| `packs/plugin-0.35.0.r2dplugin` | the starter library's plugin `hard_mode` at tag v0.35.0-alpha.1 as a plugin file of 0.35 (the `data.pack` format) |
| `packs/starter-0.35.0.r2dlib` | a starter library file as 0.35 wrote one (`starter_pack`: `starter.ron`, `history.ron`, `library/…`): the barrel, `hard_mode` and the barrel's lines of the tag's starter history |
| `model_two_bones.glb` | a two-bone skinned model for the model loader's tests (not a version's file) |

The three files under `packs/` are written by `packs/make_packs.py REPO OUT` from the tag's files, in the
formats 0.35 wrote (not with this version's code); `shared_files_of_0_35_0_are_read_as_packs` reads them.

Add a fixture when a format changes (take the file from the last release's tag), never edit one.

**A release's save game** (one for every release since 0.35): the tag's own files and game, built
apart from the checkout (a scratch folder and target; the variables keep the run off the real
settings), played on a copy of the tag's example project, then its quick save copied here:

```sh
git archive vX.Y.Z | tar -x -C $S/src
CARGO_TARGET_DIR=$S/target cargo build --manifest-path $S/src/Cargo.toml -p rustpg2d-game
cp -r $S/src/example_project $S/proj && rm -rf $S/proj/saves
RUSTPG2D_MUTE=1 RUSTPG2D_SETTINGS_DIR=$S/settings RUSTPG2D_AUTOPLAY='seed 5; wait 2;
  console flag fixture_flag; console var fixture_var 7; console give potion 2; console money 25;
  console start_quest("lost_cat"); console start_quest("pest_control");
  console advance_quest("pest_control"); wait 1; waitturn 60; turn fast; turn end; waitturn 60;
  turn attack giant-rat; wait 2; turn menu; turn pick 0; wait 3; console xp 300; wait 2;
  hold right 1; wait 2; press f5; wait 5; status; quit' \
  $S/target/debug/rustpg2d-game $S/proj --no-title --dev --map forest --pos 304,656
cp $S/proj/saves/quick.ron crates/engine/tests/fixtures/saves/save-X.Y.Z.ron
```

The save holds a flag and a variable, two potions and 25 coins, two quests (one a stage on), a
fight's leftovers (a giant rat of the forest killed: its rolls, `rats_defeated`, the rat gone)
and a level-up (level 2, its hit points rolled). The rat's attack misses and the hero's hit kills
it with `seed 5` (0.36.0 and 0.36.1); check `status` (`combat=off`, `level=2`) when another
release plays it differently. Add its name to `saves_of_the_releases_since_0_35_load`.
