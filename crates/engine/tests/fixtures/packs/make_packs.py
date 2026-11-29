"""Writes 0.35's three shareable file kinds as test fixtures, from the files of tag v0.35.0-alpha.1
and in the formats 0.35 wrote them (independent of this version's code):

- asset-package-0.35.0.r2dpack: an asset package (zip: manifest.ron + files/...), as 0.35's
  `Bundle::to_pack` wrote it (PACK_VERSION 1, `ron_text` = pretty RON without struct names), with
  the starter library's barrel and its painted picture and one script function.
- plugin-0.35.0.r2dplugin: the starter library's plugin `hard_mode` as 0.35's `plugins::pack`
  wrote it (the data.pack format: magic, postcard index, keystream-scrambled).
- starter-0.35.0.r2dlib: a starter library file as 0.35's `starter_pack` wrote it (zip:
  starter.ron, history.ron, library/...), with the barrel, `hard_mode` and the barrel's history.
"""
import io, re, struct, subprocess, sys, zipfile

TAG = "v0.35.0-alpha.1"
STARTER = "crates/editor/assets/starter_library"
repo, out = sys.argv[1], sys.argv[2]


def show(path):
    return subprocess.run(["git", "-C", repo, "show", f"{TAG}:{path}"], check=True, capture_output=True).stdout


def entry(list_text, ident):
    """The `(\n        id: "ident", ...\n    ),` element of a pretty RON list, as text."""
    m = re.search(r'\n    \(\n        id: "' + re.escape(ident) + r'",.*?\n    \),', list_text, re.S)
    return m.group(0)[1:]  # without the leading newline


def indent(text, by):
    return "\n".join((" " * by + l) if l else l for l in text.split("\n"))


props = show(f"{STARTER}/defs/props.ron").decode()
sheets = show(f"{STARTER}/defs/sheets.ron").decode()
barrel = entry(props, "barrel")
barrel_sheet = entry(sheets, "barrel_painted")
png = show(f"{STARTER}/sprites/painted/barrel.png")


def zip_bytes(files):
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as z:
        for name, data in files:
            z.writestr(name, data)
    return buf.getvalue()


# 1. The asset package.
function = 'fn barrel_knock() {\\n    toast(\\"Knock knock.\\");\\n}'
manifest = (
    "(\n    version: 1,\n    name: \"Barrels\",\n    tile_size: 32,\n"
    "    sheets: [\n" + indent(barrel_sheet, 4) + "\n    ],\n"
    "    sounds: [],\n    items: [],\n"
    "    props: [\n" + indent(barrel, 4) + "\n    ],\n"
    "    characters: [],\n"
    "    scripts: {\n        \"barrel_knock\": \"" + function + "\",\n    },\n)"
)
open(f"{out}/asset-package-0.35.0.r2dpack", "wb").write(zip_bytes([("manifest.ron", manifest), ("files/sprites/painted/barrel.png", png)]))

# 2. The plugin file: data.pack.
MASK = (1 << 64) - 1


def key_block(block, salt):
    z = (block + salt + 0x9E3779B97F4A7C15) & MASK
    z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & MASK
    z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & MASK
    return z ^ (z >> 31)


def scramble(buf, start, salt):
    out = bytearray(buf)
    for i in range(len(out)):
        pos = start + i
        out[i] ^= struct.pack("<Q", key_block(pos // 8, salt))[pos % 8]
    return bytes(out)


def varint(n):
    b = bytearray()
    while True:
        byte = n & 0x7F
        n >>= 7
        if n:
            b.append(byte | 0x80)
        else:
            b.append(byte)
            return bytes(b)


def data_pack(files):
    index = varint(len(files))
    offset = 0
    for path, data in files:
        p = path.encode()
        index += varint(len(p)) + p + varint(offset) + varint(len(data))
        offset += len(data)
    idx = scramble(index, 0, 0x5241504732440001)
    out = b"R2DPAK1\0" + struct.pack("<Q", len(idx)) + idx
    pos = 0
    for _, data in files:
        out += scramble(data, pos, 0x5241504732440002)
        pos += len(data)
    return out


plugin_files = [(f"hard_mode/{rel}", show(f"{STARTER}/plugins/hard_mode/{rel}")) for rel in ["plugin.ron", "scripts/hard_mode.rhai"]]
open(f"{out}/plugin-0.35.0.r2dplugin", "wb").write(data_pack(plugin_files))

# 3. The starter library file.
history = show("crates/editor/assets/starter_history.ron").decode()


def history_entry(key):
    m = re.search(r'\n        "' + re.escape(key) + r'": \(\n.*?\n        \),', history, re.S)
    return m.group(0)[1:]


starter_history = "(\n    assets: {\n" + history_entry("prop:barrel") + "\n" + history_entry("sheet:barrel_painted") + "\n    },\n)"
lib_props = "[\n" + barrel + "\n]"
lib_sheets = "[\n" + barrel_sheet + "\n]"
files = [
    ("starter.ron", '(\n    version: "0.35.0-alpha.1",\n    format: 1,\n)'),
    ("history.ron", starter_history),
    ("library/defs/props.ron", lib_props),
    ("library/defs/sheets.ron", lib_sheets),
]
for rel, data in plugin_files:
    files.append(("library/plugins/" + rel, data))
files += [("library/project.ron", show(f"{STARTER}/project.ron")), ("library/sprites/painted/barrel.png", png)]
open(f"{out}/starter-0.35.0.r2dlib", "wb").write(zip_bytes(files))
print("written")
