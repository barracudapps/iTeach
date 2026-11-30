#!/usr/bin/env bash
# Vidéo promotionnelle d'iTeach, 16:9 et 9:16 (36 s, FR), entièrement scriptée :
#   AniCraft (scènes animées) → SoundCraft (musique originale) → FilmCraft (montage, export).
# Prérequis : anicraft-cli, soundcraft-cli, filmcraft-cli (Craft Apps), ImageMagick, ffmpeg.
# Les visuels viennent de docs/screenshots et docs/store : les régénérer d'abord si l'UI a changé.
# Usage : scripts/promo/build.sh   → docs/video/iteach-promo-{16x9,9x16}.mp4 + affiches
set -euo pipefail
cd "$(dirname "$0")/../.."
REPO=$PWD
SRC=$REPO/scripts/promo
export PROMO_WORK=$REPO/target/promo
rm -rf "$PROMO_WORK"; mkdir -p "$PROMO_WORK"/{img,scenes,clips,film,out}
IMG=$PROMO_WORK/img

# 1. Visuels : captures arrondies et ombrées, éléments graphiques.
round() { # round <entrée> <largeur> <rayon> <sortie>
  magick "$1" -strip -colorspace sRGB -resize "$2"x "$IMG/rz.png"
  read -r w h < <(magick identify -format '%w %h\n' "$IMG/rz.png")
  magick "$IMG/rz.png" \( -size "${w}x${h}" xc:black -fill white -draw "roundrectangle 0,0 $((w-1)),$((h-1)) $3,$3" \) \
    -alpha off -compose CopyOpacity -composite PNG32:"$4"
}
shadow() { magick "$1" \( +clone -background black -shadow 55x22+0+14 \) +swap -background none -layers merge +repage PNG32:"$1"; }
for p in dashboard attendance rubric journal live; do
  round "docs/screenshots/$p.png" 1000 14 "$IMG/d_$p.png"; shadow "$IMG/d_$p.png"
done
for p in 1-dashboard 2-attendance 3-rubric 4-journal 5-live; do
  n=${p#*-}
  for W in 640 300; do
    b=$((W/36)); r=$((W/14))
    round "docs/store/phone-$p.png" "$W" "$r" "$IMG/in.png"
    read -r w h < <(magick identify -format '%w %h\n' "$IMG/in.png")
    magick -size $((w+2*b))x$((h+2*b)) xc:none -fill '#2a2f3a' \
      -draw "roundrectangle 0,0 $((w+2*b-1)),$((h+2*b-1)) $((r+b)),$((r+b))" \
      "$IMG/in.png" -geometry +$b+$b -composite PNG32:"$IMG/p${W}_$n.png"
    shadow "$IMG/p${W}_$n.png"
  done
done
rm -f "$IMG/rz.png" "$IMG/in.png"
magick docs/store/icon-512.png -resize 280x "$IMG/icon280.png"
magick docs/store/icon-512.png -resize 200x "$IMG/icon200.png"
magick -size 1000x1000 radial-gradient:white-black "$IMG/gr.png"
magick -size 1000x1000 xc:'#2f5fe6' "$IMG/gr.png" -alpha off -compose CopyOpacity -composite \
  -channel A -evaluate multiply 0.45 +channel PNG32:"$IMG/glow.png"; rm "$IMG/gr.png"
magick -size 72x8 xc:none -fill '#6d8fff' -draw "roundrectangle 0,0 71,7 4,4" PNG32:"$IMG/bar.png"
for c in "k #1d1d1f" "y #f5c400" "r #e3262e"; do set -- $c; magick -size 120x10 xc:"$2" PNG32:"$IMG/flag_$1.png"; done
magick -size 26x26 xc:none -fill '#6d8fff' -draw "circle 13,13 13,2" PNG32:"$IMG/dot.png"
magick -size 1100x104 xc:none -fill '#171c27' -stroke '#2a3142' -strokewidth 2 -draw "roundrectangle 1,1 1098,102 22,22" PNG32:"$IMG/card1100.png"
magick -size 940x150 xc:none -fill '#171c27' -stroke '#2a3142' -strokewidth 2 -draw "roundrectangle 1,1 938,148 26,26" PNG32:"$IMG/card940.png"
magick -size 440x64 xc:none -fill '#2554d9' -draw "roundrectangle 0,0 439,63 32,32" PNG32:"$IMG/badge.png"
magick -size 160x190 xc:none -fill none -stroke '#6d8fff' -strokewidth 18 -draw "arc 30,10 130,110 180,360" \
  -draw "line 30,60 30,95" -draw "line 130,60 130,95" -stroke none -fill '#6d8fff' -draw "roundrectangle 8,88 152,188 22,22" \
  -fill '#0f1218' -draw "circle 80,130 80,118" -draw "rectangle 75,130 85,160" PNG32:"$IMG/lock.png"
for W in 520 600; do
  magick -size ${W}x60 xc:none -fill '#171c27' -stroke '#2a3142' -strokewidth 2 -draw "roundrectangle 1,1 $((W-2)),58 29,29" PNG32:"$IMG/chip$W.png"
done
echo "✓ visuels"

# 2. Musique (SoundCraft), normalisée à -16 LUFS, fondu final.
python3 "$SRC/music.py"
soundcraft-cli script "$PROMO_WORK/music.sc" --save "$PROMO_WORK/music.scraft" --bounce "$PROMO_WORK/music_raw.wav" >/dev/null
ffmpeg -v error -y -i "$PROMO_WORK/music_raw.wav" -t 36 \
  -af "loudnorm=I=-16:TP=-1.5:LRA=11,afade=t=out:st=34.6:d=1.4" -ar 48000 "$PROMO_WORK/music.wav"
echo "✓ musique"

# 3. Scènes (AniCraft) puis export vidéo de chaque scène.
python3 "$SRC/scenes.py" h v
for f in "$PROMO_WORK"/scenes/[hv]_*.anicraft; do
  n=$(basename "$f" .anicraft)
  anicraft-cli exec "$f" file.export_video "{\"path\":\"$PROMO_WORK/clips/$n.mp4\",\"audio\":false}" >/dev/null
done
echo "✓ scènes"

# 4. Montage et export (FilmCraft).
python3 "$SRC/film.py"
for f in h v; do filmcraft-cli run "$PROMO_WORK/film/$f.jsonl" >"$PROMO_WORK/film/$f.log"; done

# 5. Publication dans docs/video (+ affiches pour le README).
mkdir -p docs/video
cp "$PROMO_WORK"/out/iteach-promo-*.mp4 docs/video/
play() { # play <vidéo> <image n°> <largeur> <sortie> : image + bouton lecture
  ffmpeg -v error -y -i "$1" -vf "select=eq(n\,$2),scale=$3:-1" -frames:v 1 "$PROMO_WORK/poster.png"
  read -r w h < <(magick identify -format '%w %h\n' "$PROMO_WORK/poster.png")
  local r=$((w/18)) cx=$((w-w/18*2)) cy=$((h-w/18*2))
  magick "$PROMO_WORK/poster.png" -fill '#000000a0' -draw "circle $cx,$cy $((cx+r)),$cy" \
    -fill white -draw "polygon $((cx-r*2/5)),$((cy-r/2)) $((cx-r*2/5)),$((cy+r/2)) $((cx+r*3/5)),$cy" -quality 85 "$4"
}
play docs/video/iteach-promo-16x9.mp4 1040 1280 docs/video/poster-16x9.jpg
play docs/video/iteach-promo-9x16.mp4 1040 540 docs/video/poster-9x16.jpg
ls -la docs/video
