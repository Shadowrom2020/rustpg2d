#!/bin/sh
# The example played on purpose by scripted runs of the game (see README.md).
#   run.sh WORK                all stages in order
#   run.sh WORK 05 12-village  only the stages whose name starts with one of these
set -eu
[ $# -ge 1 ] || { echo "usage: run.sh WORK [STAGE...]" >&2; exit 2; }
exec python3 -I "$(dirname "$0")/play.py" "$@"
