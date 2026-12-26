#!/bin/sh
# The manual's and the README's game pictures (Documentation/images/game-*.webp), taken again.
#   scripts/studio/manual-shots/game.sh SCRATCH NAME...     e.g. game.sh /tmp/shots dialog night
# Like run.sh, but with the game: SCRATCH gets a copy of the example (game/, saves removed before
# each run), scratch settings and the shots (out/game-NAME.png). game/NAME.txt is an autoplay
# script (RUSTPG_AUTOPLAY, one command a line, $S = SCRATCH); a line "#args …" gives the game's
# arguments (default: none, the title screen), "#save FILE" starts from game/FILE (a save
# in this folder, copied to saves/quick.ron: load it with "press f9"). The frames are fixed
# (RUSTPG_FIXED_STEP), the dice seeded and the game drawn off screen at 1280 x 720
# (RUSTPG_OFFSCREEN; set it to another size, or to "" for a window): no real pointer over a
# window frames what it rests on, so a run gives the same picture again. Convert as run.sh says
# (lossless WebP); some are cropped: compare with the picture in Documentation/images.
set -e
HERE=$(cd "$(dirname "$0")" && pwd); ROOT=$(cd "$HERE/../../.." && pwd)
S=$1; shift
mkdir -p "$S/out" "$S/bin" "$S/home" "$S/settings" "$S/photos"
"$ROOT/scripts/fill-example.sh"
[ -d "$S/game" ] || rsync -a --exclude saves "$ROOT/example_project/" "$S/game/"
cp "$ROOT/target/debug/rustpg-game" "$S/bin/"
cd "$S"
for n in "$@"; do
  f="$HERE/game/$n.txt"
  args=$(sed -n 's/^#args //p' "$f")
  save=$(sed -n 's/^#save //p' "$f")
  rm -rf "$S/game/saves" "$S/settings"; mkdir -p "$S/settings"
  if [ -n "$save" ]; then
    mkdir -p "$S/game/saves"; cp "$HERE/game/$save" "$S/game/saves/quick.ron"
    # "#set PART.FIELD VALUE" changes a field of one of the save's parts, e.g. "#set place.map "forest"",
    # "#set place.pos (1104.0, 816.0)" (pixels: tile * 32 + 16), "#set clock.hour 21.5", "#set hero.hp Some(30)";
    # a field or a part the save lacks is added (one line: "#set story.bestiary {"wolf": 4}")
    grep '^#set ' "$f" | while read -r _ k v; do
      part=${k%%.*}; k=${k#*.}
      grep -q "^    $part: ($" "$S/game/saves/quick.ron" || sed -i "\$ i\\    $part: (\n    )," "$S/game/saves/quick.ron"
      # (Only between the part's own brackets: another part may have a field of that name.)
      if sed -n "/^    $part: ($/,/^    )/p" "$S/game/saves/quick.ron" | grep -q "^        $k: "; then
        sed -i "/^    $part: ($/,/^    )/ s/^        $k: .*/        $k: $v,/" "$S/game/saves/quick.ron"
      else
        sed -i "s/^    $part: ($/&\n        $k: $v,/" "$S/game/saves/quick.ron"
      fi
    done
  fi
  script=$(grep -v '^#' "$f" | grep -v '^\s*$' | sed "s#\$S#$S#g" | paste -sd';')
  echo "=== $n"
  # shellcheck disable=SC2086
  HOME=$S/home XDG_CONFIG_HOME=$S/home/.config XDG_DATA_HOME=$S/home/.local/share RUSTPG_SETTINGS_DIR=$S/settings \
    RUSTPG_EDITOR_CONFIG=$S/cfg RUSTPG_LIBRARY=$S/lib RUSTPG_REPO=0 RUSTPG_FOLDER_PROJECTS=1 \
    RUSTPG_PHOTOS_DIR=$S/photos RUSTPG_MUTE=1 RUSTPG_FIXED_STEP=0.0166667 RUSTPG_AUTOPLAY="$script" RUSTPG_OFFSCREEN="${RUSTPG_OFFSCREEN-1280x720}" \
    timeout 240 "$S/bin/rustpg-game" game $args 2>&1 | tail -n ${TAILN:-5}
done
