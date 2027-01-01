#!/usr/bin/env bash
# render.sh <out_dir> <size>...: rasterizes the icon to <out_dir>/icon-<size>.png.
set -euo pipefail
here="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
out="$1"; shift
mkdir -p "$out"
for size in "$@"; do
    if command -v rsvg-convert >/dev/null 2>&1; then
        rsvg-convert -w "$size" -h "$size" "$here/namazu.svg" -o "$out/icon-$size.png"
    elif command -v magick >/dev/null 2>&1; then
        magick "$here/namazu.png" -resize "${size}x${size}" "$out/icon-$size.png"
    elif command -v sips >/dev/null 2>&1; then
        sips -z "$size" "$size" "$here/namazu.png" --out "$out/icon-$size.png" >/dev/null
    else
        echo 'install librsvg (rsvg-convert) or ImageMagick to render icons' >&2; exit 1
    fi
done
