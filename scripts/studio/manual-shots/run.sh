#!/bin/sh
# The manual's editor pictures (Documentation/images/editor-*.webp), taken again.
#   scripts/studio/manual-shots/run.sh SCRATCH NAME...     e.g. run.sh /tmp/shots map lighting
# SCRATCH gets a copy of the example (game/), scratch settings and the shots (out/NAME.png).
# A script's first line "#head FILE" names its header, so a picture's layout is the same whatever
# ran before on SCRATCH (the editor keeps the panels and the manual's tab from run to run):
# headc.txt = the panels as at first with the bottom panel closed and the documents left open
# closed (the pictures with a project), head.txt (the default) = the panels as at first, Problems
# and History a low strip (`panel problems 0.1`: script words move dividers by a panel's name). nodes.txt runs on what nodes_prepare.txt and
# nodes_build.txt made (a visual script the example doesn't have; run those three last or on a
# SCRATCH of their own: their texts aren't translated, which later pictures would show). Convert the shots to lossless
# WebP (PIL: save(path, 'WEBP', lossless=True, method=6)); some are cropped: compare with the
# picture in Documentation/images. TAILN=N shows the last N lines of each run (5).
# LIB=DIR is the asset library (default SCRATCH/lib): the Library tab shows its folder, so the
# pictures that show it take LIB='~/.local/share/rustpg/library' (a folder "~" under SCRATCH,
# read as where the library usually is); library_install.txt fills it with the starter library.
# HOMEDIR=DIR is the home folder (default SCRATCH/home) and PROJECT=DIR the project opened (default
# game, - = none). The home screen shows paths: home.txt says how it is taken.
set -e
HERE=$(cd "$(dirname "$0")" && pwd); ROOT=$(cd "$HERE/../../.." && pwd)
S=$1; shift
mkdir -p "$S/out" "$S/bin"
"$ROOT/scripts/fill-example.sh"
[ -d "$S/game" ] || rsync -a --exclude saves "$ROOT/example_project/" "$S/game/"
cp "$ROOT/target/debug/rustpg-editor" "$ROOT/target/debug/rustpg-game" "$S/bin/"
cd "$S"
[ -z "${PROJECT+set}" ] && PROJECT=game
[ "$PROJECT" = "-" ] && PROJECT=
for n in "$@"; do
  h=$(sed -n 's/^#head //p' "$HERE/$n.txt"); h=${h:-head.txt}
  script=$(cat "$HERE/$h" "$HERE/$n.txt" | grep -v '^#' | grep -v '^\s*$' | sed "s#\$S#$S#g" | paste -sd';')
  echo "=== $n"
  RUSTPG_EDITOR_CONFIG=$S/cfg RUSTPG_LIBRARY=${LIB:-$S/lib} RUSTPG_SETTINGS_DIR=$S/settings HOME=${HOMEDIR:-$S/home} RUSTPG_REPO=0 \
    RUSTPG_FOLDER_PROJECTS=1 RUSTPG_MUTE=1 RUSTPG_STUDIO_SCRIPT="$script" timeout 240 "$S/bin/rustpg-editor" ${PROJECT:+"$PROJECT"} 2>&1 | tail -n ${TAILN:-5}
done
