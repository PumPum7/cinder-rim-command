#!/bin/sh
# Regenerates every file in assets/audio and the measurements in art/audio/measurements.md.
# Needs cargo and ffmpeg. Run from anywhere: art/audio/build.sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
work="$root/target/audio-gen"
out="$root/assets/audio"
export CARGO_TARGET_DIR="$work"
gen() { cargo run --quiet --manifest-path "$here/Cargo.toml" -- "$@"; }

rm -rf "$work/wav" "$work/decoded"
mkdir -p "$work/wav" "$work/decoded" "$out"
gen render "$work/wav"

rm -f "$out"/*.flac
for wav in "$work"/wav/*.wav; do
    name=$(basename "$wav" .wav)
    ffmpeg -nostdin -loglevel error -y -i "$wav" -c:a flac -compression_level 8 \
        -map_metadata -1 -fflags +bitexact -flags:a +bitexact "$out/$name.flac"
    # Measure what the game will decode, not what the generator wrote.
    ffmpeg -nostdin -loglevel error -y -i "$out/$name.flac" -c:a pcm_s16le "$work/decoded/$name.wav"
done

{
    echo "# Measurements"
    echo
    echo "Written by \`art/audio/build.sh\` from the FLAC files in \`assets/audio\`, decoded again"
    echo "with ffmpeg. Do not edit by hand. Columns are explained in \`docs/audio.md\`."
    echo
    gen measure "$work/decoded"
} > "$here/measurements.md"
echo "wrote $(ls "$out"/*.flac | wc -l | tr -d ' ') files to $out"
