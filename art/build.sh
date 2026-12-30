#!/usr/bin/env bash
# Build the game's models with bloodshot.
#
#   art/build.sh                 export every model to assets/models/*.glb
#   art/build.sh --stills        also render art/stills/<name>.jpg (sheet) and <name>_far.jpg
#   art/build.sh [--stills] league_line synod_walker    only these models
#
# BLOODSHOT must point at a bloodshot checkout with its toolchain set up
# (`./scripts/bloodshot setup --no-oidn`). We copy our sources into it as the film
# `rimkit`; we never edit the engine. The model order in models/models.txt must match
# `build_model` in models/main.blood.
set -euo pipefail

ART="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$ART/.." && pwd)"
: "${BLOODSHOT:?Set BLOODSHOT to your Bloodshot checkout}"
[[ -x "$BLOODSHOT/scripts/bloodshot" ]] || { echo "build.sh: no bloodshot checkout at $BLOODSHOT (set BLOODSHOT)" >&2; exit 1; }

stills=0
want=()
for arg in "$@"; do
  if [[ "$arg" == --stills ]]; then stills=1; else want+=("$arg"); fi
done

film="$BLOODSHOT/src/examples/studies/rimkit"
mkdir -p "$film" "$REPO/assets/models" "$ART/stills"
rm -f "$film"/*.blood
cp "$ART"/models/*.blood "$film/"
(cd "$BLOODSHOT" && ./scripts/bloodshot build rimkit)

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
index=0
while read -r name; do
  [[ -n "$name" ]] || continue
  if [[ ${#want[@]} -eq 0 || " ${want[*]} " == *" $name "* ]]; then
    (cd "$BLOODSHOT" && ./target/rimkit --set model=$index --set view=0 --export-glb "$tmp/$name.glb" --at f0 >/dev/null)
    python3 "$ART/glb_pack.py" "$tmp/$name.glb" "$REPO/assets/models/$name.glb"
    if [[ $stills == 1 ]]; then
      # Path-traced PNGs are ~700 KB each; keep small JPEGs in the repo.
      (cd "$BLOODSHOT" && ./target/rimkit --set model=$index --set view=1 --still "$tmp/near.png" --size 960x540 --no-verify >/dev/null)
      (cd "$BLOODSHOT" && ./target/rimkit --set model=$index --set view=2 --still "$tmp/far.png" --size 960x540 --no-verify >/dev/null)
      sips -s format jpeg -s formatOptions 80 "$tmp/near.png" --out "$ART/stills/$name.jpg" >/dev/null
      sips -s format jpeg -s formatOptions 80 "$tmp/far.png" --out "$ART/stills/${name}_far.jpg" >/dev/null
    fi
  fi
  index=$((index + 1))
done < "$ART/models/models.txt"
