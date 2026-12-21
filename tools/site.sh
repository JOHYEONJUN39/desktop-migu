#!/bin/sh
# Regenerate the website artwork, audio and fonts on an Apple Silicon Mac.
set -eu
cd "$(dirname "$0")/.."
fonts=${1:?"Usage: tools/site.sh <directory with Noto Sans CJK KR and Wanted Sans>"}

mkdir -p target
work=$(mktemp -d target/.site.XXXXXX)
trap 'rm -rf "$work"' EXIT
generated="$work/public"
mkdir -p "$generated/images" "$generated/fonts" "$generated/sounds"
MIGU_OUT="$work" cargo test --release --locked export_site_still -- --ignored

sips --resampleHeightWidth 192 192 assets/icons/icon.png --out "$generated/images/icon.png" >/dev/null
python3 tools/fonts.py "$fonts" site "$generated/fonts"
# Her "Mik!" as she comes out of the box.
afconvert -f WAVE -d LEI16 assets/voice/wav/welcome_03.wav "$generated/sounds/mik.wav"
cp "$work/still.png" "$generated/images/still.png"
python3 - "$generated" <<'PY'
# The card other sites show for a link. Requires Pillow.
import pathlib
import sys

from PIL import Image, ImageDraw, ImageFont

public = pathlib.Path(sys.argv[1])
card = Image.new("RGB", (1200, 630), "white")
draw = ImageDraw.Draw(card)
draw.rectangle((0, 566, 1200, 630), "#41c8c7")
draw.rectangle((0, 561, 1200, 566), "#3f3234")
font = lambda size: ImageFont.truetype(public / "fonts/MiguRoundKR-Bold.woff", size)
draw.text((72, 214), "Desktop\nMigu", "#3f3234", font(124), spacing=12)
pet = Image.open(public / "images/still.png")
card.paste(pet, (575, -35), pet)
card.save(public / "images/share.png", optimize=True)
PY
cp assets/fonts/MiguRound-LICENSE.txt "$generated/fonts/"

mkdir -p web/public
cp -R "$generated/." web/public/

tools/web.sh
