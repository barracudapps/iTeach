#!/usr/bin/env bash
# Visuels de la fiche Google Play (macOS) : captures téléphone 9:16 et bannière.
# Usage : scripts/store-assets.sh   → docs/store/
set -euo pipefail
cd "$(dirname "$0")/.."
OUT=docs/store
TMP=$(mktemp -d)
mkdir -p "$OUT"
swiftc -O scripts/winid.swift -o "$TMP/winid"
[ -x target/release/iteach ] || cargo build -p iteach --release
export ITEACH_TODAY=2026-11-26 ITEACH_WINDOW_SIZE=405x748

phone() { # phone <page> <fichier> <thème> [variables…]
  local page=$1 file=$2 theme=$3; shift 3
  rm -rf "$TMP/data"
  env ITEACH_DATA_DIR="$TMP/data" ITEACH_DEMO=fr ITEACH_PAGE="$page" ITEACH_THEME="$theme" "$@" ./target/release/iteach &
  local pid=$!
  sleep 4
  # Amène la fenêtre au premier plan (sinon, sur un autre bureau, la webview ne se dessine pas).
  osascript -e "tell application \"System Events\" to set frontmost of (first process whose unix id is $pid) to true" >/dev/null 2>&1 || true
  sleep 3
  local id
  id=$("$TMP/winid" | awk 'NR==1{print $1}')
  screencapture -x -o -l "$id" "$TMP/raw.png"
  kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true
  # Retire la barre de titre de la fenêtre, puis format 1080×1920 (9:16).
  magick "$TMP/raw.png" -gravity south -crop 810x1440+0+0 +repage -resize 1080x1920! "$OUT/$file"
  command -v pngquant >/dev/null && pngquant --quality 70-92 --skip-if-larger --force --ext .png "$OUT/$file" || true
  echo "✓ $OUT/$file"
}

phone dashboard phone-1-dashboard.png light
phone attendance phone-2-attendance.png light
phone rubric phone-3-rubric.png dark ITEACH_TAB=rubric
phone journal phone-4-journal.png light
phone live phone-5-live.png dark
phone pia phone-6-pia.png light ITEACH_SCROLL=1400

# Bannière 1024×500.
magick -size 1024x500 gradient:'#2f5bea-#6a3fd8' \
  \( crates/iteach-app/assets/icons/icon-512.png -resize 180x180 \) -gravity west -geometry +70+0 -composite \
  -fill white -font '/System/Library/Fonts/Supplemental/Arial Bold.ttf' -pointsize 78 -gravity northwest -annotate +290+150 'iTeach' \
  -font '/System/Library/Fonts/Supplemental/Arial.ttf' -pointsize 30 -annotate +292+250 "L'assistant des enseignants belges" \
  -pointsize 24 -fill '#dfe6ff' -annotate +292+300 'Points · Présences · Journal de classe · PIA · Quiz' \
  PNG24:"$OUT/feature-graphic.png"
cp crates/iteach-app/assets/icons/icon-512.png "$OUT/icon-512.png"
echo "✓ $OUT/feature-graphic.png"
rm -rf "$TMP"
