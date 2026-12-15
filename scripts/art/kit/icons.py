"""icons.py: an icon for every item, rendered from its model (since 0.36.1; each a file of its own,
icons/items/ID.png, since 0.42).

    python3 scripts/art/kit/icons.py plan LIBRARY > script.txt
        The editor script that renders the icons: `assets.render_icons ITEM…` lines. Run it in the
        editor's window on the starter library (it renders with the graphics device):
        RUSTPG_FOLDER_PROJECTS=1 RUSTPG_STUDIO_SCRIPT="$(cat script.txt); file.save_all; quit"
        rustpg-editor assets/starter_library
    python3 scripts/art/kit/icons.py sync PORT LIBRARY
        Gives the project open in an editor whose agent server listens on PORT (the example) the
        library's icons of the items it has, so both show the same pictures.

Which items: those with a 3D model whose icon is missing, or whose picture another kind of thing
shares (an item of another model, or one without a model). An icon only one thing has, drawn by
hand, stays. Variants of a thing (the same model: a +1 dagger and a dagger) show the same picture."""
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import items  # noqa: E402

def entries(root):
    """(id, icon file, model file) of every item of a project."""
    text = open(f"{root}/defs/items.ron").read()
    out = []
    for e in re.split(r"(?m)^(?=    \(\n        id: )", text)[1:]:
        ident = re.search(r'id: "([^"]+)"', e).group(1)
        icon = re.search(r'\n        icon: "([^"]*)"', e)
        model = re.search(r'model: Some\(\(\s*file: "([^"]*)"', e)
        out.append((ident, icon.group(1) if icon else "", model.group(1) if model else ""))
    return out


def picture(root, rel):
    """The icon file's bytes (None: none named, or missing)."""
    path = os.path.join(root, rel)
    return open(path, "rb").read() if rel and os.path.isfile(path) else None


def plan(root):
    """The item ids whose icons to render, in items.py's order."""
    its = entries(root)
    users = {}
    for ident, icon, model in its:
        users.setdefault(picture(root, icon), set()).add(model)
    want = {ident for ident, icon, model in its if model and (picture(root, icon) is None or len(users[picture(root, icon)]) > 1 or "" in users[picture(root, icon)])}
    order = list(items.ITEMS) + [i for i, *_ in its if i not in items.ITEMS]
    return [ident for ident in order if ident in want]


def main():
    args = sys.argv[1:]
    if args[:1] == ["plan"] and len(args) == 2:
        ids = plan(args[1])
        for k in range(0, len(ids), 40):
            print(f"assets.render_icons {' '.join(ids[k:k + 40])}")
        return
    if args[:1] == ["sync"] and len(args) == 3:
        from apply import Editor
        ed = Editor(args[1])
        lib = os.path.abspath(args[2])
        info = ed.call("project_info")
        root = re.search(r" at (.+?) \(engine build", info).group(1).strip()
        theirs = {ident: icon for ident, icon, _ in entries(lib)}
        n = 0
        for ident, icon, _ in entries(root):
            want = theirs.get(ident, "")
            if want and picture(lib, want) is not None and picture(root, icon) != picture(lib, want):
                rel = f"icons/items/{ident}.png"
                ed.call("write_asset", path=rel, source=f"{lib}/{want}")
                ed.call("upsert_def", kind="items", merge=True, **{"def": {"id": ident, "icon": rel}})
                n += 1
        print(f"{n} items' icons as the library has them")
        return
    raise SystemExit(__doc__)


if __name__ == "__main__":
    main()
