#!/bin/sh
# Create a complete set of sample drawings using the installed CLI.
set -eu
bin="${VCAD_JIS_BIN:-vcad-jis}"
out="${1:?usage: scripts/examples.sh NEW_OUTPUT_DIRECTORY}"
here="$(cd "$(dirname "$0")/.." && pwd)"
mkdir "$out"
"$bin" samples "$out/parts"
for part in block shaft sleeve blind plate; do
    "$bin" draw "$out/$part" --input "$out/parts/$part.stl" --settings "$here/examples/$part.json"
done
cp "$here/assets/fonts/OFL.txt" "$here/assets/fonts/DraftSansJP-Regular.ttf" "$out/"
cp "$here/NOTICE" "$here/LICENSE" "$here/examples/README.txt" "$out/"
