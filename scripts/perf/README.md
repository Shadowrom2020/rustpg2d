# Measuring

- **The stress project** (not shipped): `cargo build -p rustpg2d-game -p rustpg2d-editor`, then
  `scripts/perf/stress.py target/scratch/stress` makes `target/scratch/stress/game` through the
  editor's agent server (`--seed N` for another one, `--bin target/release` for the release editor;
  about a minute and a half).
- **The numbers:** `scripts/perf/measure.sh PROJECT OUT.md` (`BIN=target/release`,
  `RENDERER=gpu|igpu|lavapipe`, `RUNS=3`, `SCENARIOS="idle walk fight mapchange"`). The integrated
  GPU (presenting to a headless Weston, `in-weston.sh`) and lavapipe (under Xvfb) run in a
  container: `docker build -t rustpg2d-perf:local -f scripts/perf/measure.Dockerfile scripts/perf`.
- What the `[perf]` lines say: `Documentation/manual/17-testing.md`, *Measuring loading and
  frames*; the kept numbers: `Documentation/architecture.md`, §8 *Measured baselines*.
