#!/bin/sh
# The manual's and the README's game pictures (Documentation/images/game-*.webp), taken again.
#   scripts/studio/manual-shots/game.sh SCRATCH NAME...     e.g. game.sh /tmp/shots dialog night
# Like run.sh, but with the game: SCRATCH gets a copy of the example (game/, saves removed before
# each run), scratch settings and the shots (out/game-NAME.png). game/NAME.txt is an autoplay
# script (RUSTPG2D_AUTOPLAY, one command a line, $S = SCRATCH); a line "#args …" gives the game's
# arguments (default: none, the title screen), "#save FILE" starts from game/FILE (a save
# in this folder, copied to saves/quick.ron: load it with "press f9"). The frames are fixed
# (RUSTPG2D_FIXED_STEP), the dice seeded and the game drawn off screen at 1280 x 720
# (RUSTPG2D_OFFSCREEN; set it to another size, or to "" for a window): no real pointer over a
# window frames what it rests on, so a run gives the same picture again. Convert as run.sh says
# (lossless WebP); some are cropped: compare with the picture in Documentation/images.
set -e
HERE=$(cd "$(dirname "$0")" && pwd); ROOT=$(cd "$HERE/../../.." && pwd)
S=$1; shift
mkdir -p "$S/out" "$S/bin" "$S/home" "$S/settings" "$S/photos"
[ -d "$S/game" ] || rsync -a --exclude saves "$ROOT/example_project/" "$S/game/"
cp "$ROOT/target/debug/rustpg2d-game" "$S/bin/"
cd "$S"
for n in "$@"; do
  f="$HERE/game/$n.txt"
  args=$(sed -n 's/^#args //p' "$f")
  save=$(sed -n 's/^#save //p' "$f")
  rm -rf "$S/game/saves" "$S/settings"; mkdir -p "$S/settings"
  if [ -n "$save" ]; then
    mkdir -p "$S/game/saves"; cp "$HERE/game/$save" "$S/game/saves/quick.ron"
    # "#set FIELD VALUE" changes a top-level field of the save, e.g. "#set current_map "forest"",
    # "#set player_pos (1104.0, 816.0)" (pixels: tile * 32 + 16), "#set hour 21.5", "#set player_hp Some(30)";
    # a field the save lacks is added (one line: "#set bestiary {"wolf": 4}")
    grep '^#set ' "$f" | while read -r _ k v; do
      if grep -q "^    $k: " "$S/game/saves/quick.ron"; then
        sed -i "s/^    $k: .*/    $k: $v,/" "$S/game/saves/quick.ron"
      else
        sed -i "\$ i\\    $k: $v," "$S/game/saves/quick.ron"
      fi
    done
  fi
  script=$(grep -v '^#' "$f" | grep -v '^\s*$' | sed "s#\$S#$S#g" | paste -sd';')
  echo "=== $n"
  # shellcheck disable=SC2086
  HOME=$S/home XDG_CONFIG_HOME=$S/home/.config XDG_DATA_HOME=$S/home/.local/share RUSTPG2D_SETTINGS_DIR=$S/settings \
    RUSTPG2D_EDITOR_CONFIG=$S/cfg RUSTPG2D_LIBRARY=$S/lib RUSTPG2D_REPO=0 RUSTPG2D_FOLDER_PROJECTS=1 \
    RUSTPG2D_PHOTOS_DIR=$S/photos RUSTPG2D_MUTE=1 RUSTPG2D_FIXED_STEP=0.0166667 RUSTPG2D_AUTOPLAY="$script" RUSTPG2D_OFFSCREEN="${RUSTPG2D_OFFSCREEN-1280x720}" \
    timeout 240 "$S/bin/rustpg2d-game" game $args 2>&1 | tail -n ${TAILN:-5}
done
