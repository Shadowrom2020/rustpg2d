# Base meshes

The supplied base meshes the figures of `meshfigures.py` are made from (one entry each in `bodies.py`). They are the user's own
(made with Meshy from the user's models, 2026-12-09): rigged by Meshy on the kit's bone names (no finger bones), weights painted,
with the clips Meshy animated on them. Nothing here is drawn by the game; the built files are in the starter library and the example.

| File | Body | Clips it holds |
|---|---|---|
| `human_male.glb` | `human_m` (the kit's `hero`) | Running, Walking, fish, Archery_Shot, Axe_Breathe_and_Look_Around, Axe_Spin_Attack, Chair_Sit_Idle_M, Dead, Heavy_Hammer_Swing, Hit_Reaction, Idle_3, Jump_with_Arms_Open, Lie_Down_Hands_Spread, Punch_Combo, Right_Hand_Sword_Slash, Sneaky_Walk_inplace, Sword_Parry, Sword_Parry_Backward, Thrust_Slash, mage_soell_cast_3 |
| `human_female.glb` | `human_f` (the kit's `heroine`) | Running, Walking, Broom_Sweep_2, sit_straight, fish, Archery_Shot, Axe_Breathe_and_Look_Around, Axe_Spin_Attack, Heavy_Hammer_Swing, Hit_Reaction, Idle_3, Right_Hand_Sword_Slash, Right_Jab_from_Guard, Sit_and_Drink, Sneaky_Walk, Sword_Parry, Sword_Parry_Backward, Thrust_Slash, dying_backwards, mage_soell_cast_3 |

A new race's pair comes here as `<race>_male.glb` / `<race>_female.glb` with its entry in `bodies.py` (the kit's README, *Figures
from base meshes*, says what such a file must have).
