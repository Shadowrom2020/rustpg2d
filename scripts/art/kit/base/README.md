# Base meshes

The supplied base meshes the figures of `meshfigures.py` are made from (one entry each in `bodies.py`). They are the user's own
(made with Meshy from the user's models, 2026-12-09 and 2026-12-10): rigged by Meshy on the kit's bone names (no finger bones), weights painted,
with the clips Meshy animated on them. Nothing here is drawn by the game; the built files are in the starter library and the example.

| File | Body | Clips it holds |
|---|---|---|
| `human_male.glb` | `human_m` (the kit's `hero`) | the twenty of the set (`bodies.CLIP_SET`), the sneak named `Sneaky_Walk_inplace` |
| `human_female.glb` | `human_f` (the kit's `heroine`) | the twenty of the set (`bodies.CLIP_SET`) |
| `dwarf_male.glb`, `dwarf_female.glb` | `dwarf_m`, `dwarf_f` (`dwarf`, `dwarf_f`) | the twenty; the sneak walks forward (played in place) |
| `elf_male.glb`, `elf_female.glb` | `elf_m`, `elf_f` (`elf`, `elf_f`) | the twenty; 24 bones under a centimetre armature (`meshprep.py`) |
| `half_elf_male.glb`, `half_elf_female.glb` | `halfelf_m`, `halfelf_f` (`halfelf`, `halfelf_f`) | the twenty, the chair sit named `Chair_Sit_Idle_M`; 24 bones |
| `halfling_male.glb` | `halfling_m` (`halfling`) | the twenty, the chair sit named `Chair_Sit_Idle_M`; 24 bones |
| `halfling_female.glb` | `halfling_f` (`halfling_f`) | the twenty with `Sit_Cross_Legged` (a floor sit) for the chair sit: hers is the man's; 24 bones |
| `gnome_male.glb`, `gnome_female.glb` | `gnome_m`, `gnome_f` (`gnome`, `gnome_f`) | the twenty, the chair sit named `Chair_Sit_Idle_M`; 24 bones; the woman's corners split |
| `half_orc_male.glb`, `half_orc_female.glb` | `half_orc_m`, `half_orc_f` (`half_orc`, `half_orc_f`: new ids, the orc's `orc` / `orc_f` stay the monsters') | the twenty, the chair sit named `Chair_Sit_Idle_M`; 24 bones; corners split; tusks; green skin |
| `tiefling_male.glb`, `tiefling_female.glb` | `tiefling_m`, `tiefling_f` (`tiefling`, `tiefling_f`) | the twenty, the chair sit named `Chair_Sit_Idle_M`; 24 bones; horns, no tail |
| `dragonborn_male.glb`, `dragonborn_female.glb` | `dragonborn_m`, `dragonborn_f` (`dragonborn`, `dragonborn_f`) | the twenty, the chair sit named `Chair_Sit_Idle_M`; 24 bones; no tail; the man's file carries an emissive picture that is black throughout (nothing glows: only the base colour is read) |

A new race's pair comes here as `<race>_male.glb` / `<race>_female.glb` with its entry in `bodies.py` (the kit's README, *Figures
from base meshes*, says what such a file must have).
