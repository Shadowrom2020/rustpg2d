"""icons.py: an icon for every item, rendered from its model (since 0.36.1).

    python3 scripts/art/kit/icons.py plan LIBRARY > script.txt
        The editor script that renders the icons: one `assets.render_icons SHEET ITEM…` line a
        family sheet. Run it in the editor's window on the starter library (it renders with the
        graphics device): RUSTPG2D_FOLDER_PROJECTS=1 RUSTPG2D_STUDIO_SCRIPT="$(cat script.txt);
        file.save_all; quit" rustpg2d-editor assets/starter_library
    python3 scripts/art/kit/icons.py sync PORT LIBRARY
        Gives the project open in an editor whose agent server listens on PORT (the example) the
        library's icon sheets and the icons of the items it has, so both show the same pictures.

Which items: those whose icon another kind of thing shares (an item of another model: the SRD's
gear shared a handful of pictures) and those already on the family sheets (rendered again). An
icon only one thing has, drawn by hand, stays. Variants of a thing (the same model: a +1 dagger and
a dagger) share a picture."""
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import items  # noqa: E402

# Sheets by family: (sheet, the model files' prefixes that go on it). The first that fits.
SHEETS = [
    ("icons_potions", ("item_potion_", "item_poison_", "item_vial_", "item_flask_", "item_bottle_", "item_oil_", "item_philter", "item_decanter",
                       "item_jug_", "item_tankard", "item_mug_", "item_waterskin", "item_jar_", "item_salve_", "item_pigments")),
    ("icons_jewellery", ("item_coins_", "item_ruby", "item_diamond", "item_pearl", "item_gem_", "item_ioun_", "item_bead_", "item_crystal", "item_ring_",
                         "item_locket", "item_amulet", "item_emblem", "item_reliquary", "item_brooch", "item_medallion", "item_necklace_", "item_periapt_",
                         "item_scarab", "item_talisman", "item_luckstone", "item_circlet", "item_headband", "item_key_")),
    ("icons_books", ("item_scroll_", "item_letter", "item_paper", "item_parchment", "item_case_map", "item_tome_", "item_spellbook", "item_manual_",
                     "item_deck_", "item_cards", "item_dice")),
    ("icons_food", ("item_apple", "item_pumpkin", "item_carrot", "item_bitterroot", "item_trout", "item_bread", "item_festival", "item_cheese", "item_egg",
                    "item_carrot_soup", "item_pumpkin_stew", "item_apple_pie", "item_rations", "item_wheat", "item_flour", "item_animal_feed", "item_seeds_",
                    "item_mushroom", "item_herb", "item_moonpetal", "item_feverleaf", "item_mistletoe", "item_incense")),
    ("icons_armour", ("item_armour_", "item_barding_", "item_clothes_", "item_robe_", "item_iron_helmet", "item_leather_cap", "item_hat_", "item_helm_",
                      "item_eyes_", "item_goggles_", "item_boots_", "item_gauntlets_", "item_gloves_", "item_bracers_", "item_belt_", "item_cloak_",
                      "item_saddle", "item_bridle")),
    ("icons_weapons", ("item_dagger", "item_club", "item_greatclub", "item_mace", "item_morningstar", "item_flail", "item_sickle", "item_scimitar",
                       "item_rapier", "item_greatsword", "item_glaive", "item_halberd", "item_pike", "item_lance", "item_trident", "item_handaxe",
                       "item_greataxe", "item_light_hammer", "item_warhammer", "item_maul", "item_war_pick", "item_javelin", "item_darts", "item_sling",
                       "item_whip", "item_blowgun", "item_net", "item_crossbow_", "item_longbow", "item_arrows", "item_bolts", "item_blowgun_needles",
                       "item_woodcutter_axe")),
    ("icons_magic", ("item_wand_", "item_rod_", "item_staff_", "item_figurine_", "item_feather_", "item_horseshoes_", "item_carpet_", "item_cube_",
                     "item_cubic_", "item_instant_", "item_iron_bands", "item_bowl_", "item_brazier", "item_chime", "item_portable_hole", "item_well_",
                     "item_sphere_", "item_wind_fan", "item_wings_", "item_apparatus_", "item_mirror_life", "item_shackles_", "item_censer_air",
                     "item_candle_invocation", "item_lantern_revealing", "item_bag_of_", "item_dust_", "item_quiver_efficient", "item_rope_climbing",
                     "item_rope_entanglement")),
    ("icons_world", ("item_mount_", "item_vehicle_", "item_ship_", "item_stabling")),
    ("icons_gear", ("",)),
]
FAMILY_SHEETS = {s for s, _ in SHEETS}


def sheet_of(file):
    name = os.path.basename(file)[:-4] if file.endswith(".glb") else file
    return next(s for s, prefixes in SHEETS if any(name.startswith(p) for p in prefixes))


def entries(root):
    """(id, icon sheet, frame, model file) of every item of a project."""
    text = open(f"{root}/defs/items.ron").read()
    out = []
    for e in re.split(r"(?m)^(?=    \(\n        id: )", text)[1:]:
        ident = re.search(r'id: "([^"]+)"', e).group(1)
        icon = re.search(r'icon: \(\s*sheet: "([^"]*)",\s*frame: (\d+)', e)
        model = re.search(r'model: Some\(\(\s*file: "([^"]*)"', e)
        out.append((ident, icon.group(1) if icon else "", int(icon.group(2)) if icon else 0, model.group(1) if model else ""))
    return out


def plan(root):
    """{sheet: [item ids]} of the icons to render, in items.py's order."""
    its = entries(root)
    users = {}
    for ident, sheet, frame, model in its:
        users.setdefault((sheet, frame), set()).add(model)
    want = {ident for ident, sheet, frame, model in its if model and (len(users[(sheet, frame)]) > 1 or "" in users[(sheet, frame)] or sheet in FAMILY_SHEETS)}
    order = list(items.ITEMS) + [i for i, *_ in its if i not in items.ITEMS]
    by = {ident: model for ident, _, _, model in its}
    out = {}
    for ident in order:
        if ident in want:
            out.setdefault(sheet_of(by[ident]), []).append(ident)
    return out


def main():
    args = sys.argv[1:]
    if args[:1] == ["plan"] and len(args) == 2:
        for sheet, ids in plan(args[1]).items():
            print(f"assets.render_icons {sheet} {' '.join(ids)}")
        return
    if args[:1] == ["sync"] and len(args) == 3:
        from apply import Editor
        ed = Editor(args[1])
        lib = os.path.abspath(args[2])
        info = ed.call("project_info")
        root = re.search(r" at (.+?) \(engine build", info).group(1).strip()
        icons = {ident: (sheet, frame) for ident, sheet, frame, _ in entries(lib) if sheet in FAMILY_SHEETS}
        # (The sheets its items show: a game carries the pictures it uses.)
        mine = {ident for ident, *_ in entries(root)}
        sheets = sorted({s for ident, (s, _) in icons.items() if ident in mine})
        for s in sheets:
            ed.call("write_asset", path=f"sprites/{s}.png", source=f"{lib}/sprites/{s}.png")
            ed.call("upsert_def", kind="sheets", **{"def": {"id": s, "image": f"sprites/{s}.png", "frame_w": 32, "frame_h": 32}})
        n = 0
        for ident, sheet, frame, _ in entries(root):
            want = icons.get(ident)
            if want and want != (sheet, frame):
                ed.call("upsert_def", kind="items", merge=True, **{"def": {"id": ident, "icon": {"sheet": want[0], "frame": want[1]}}})
                n += 1
        print(f"{len(sheets)} icon sheets, {n} items' icons as the library has them")
        return
    raise SystemExit(__doc__)


if __name__ == "__main__":
    main()
