#!/usr/bin/env bash
# Régénère les captures d'écran et les GIF animés du README (macOS).
# Prérequis : Xcode CLT (swiftc), ffmpeg, ImageMagick ; autoriser l'enregistrement
# de l'écran pour le terminal. Usage : scripts/screenshots.sh
set -euo pipefail
cd "$(dirname "$0")/.."
OUT=docs/screenshots
TMP=$(mktemp -d)
mkdir -p "$OUT"
swiftc -O scripts/winid.swift -o "$TMP/winid"
cargo build -p iteach --release

# Un jeudi : cours dans deux écoles → trajets visibles dans « Ma journée ».
export ITEACH_TODAY=2026-11-26

shot() { # shot <lang> <page> <fichier>
  local lang=$1 page=$2 file=$3
  rm -rf "$TMP/data"
  ITEACH_DATA_DIR="$TMP/data" ITEACH_DEMO="$lang" ITEACH_PAGE="$page" ./target/release/iteach &
  local pid=$!
  sleep 4
  local id
  id=$("$TMP/winid" | awk 'NR==1{print $1}')
  screencapture -x -o -l "$id" "$TMP/raw.png"
  kill "$pid"; wait "$pid" 2>/dev/null || true
  magick "$TMP/raw.png" -resize 1400x "$OUT/$file"
  echo "✓ $OUT/$file"
}

for page in dashboard classes class student encode live documents generator planning direction settings; do
  shot fr "$page" "$page.png"
done
for lang in nl de en; do
  shot "$lang" dashboard "dashboard-$lang.png"
done

# GIF : visite guidée et les 4 langues.
magick -delay 220 -loop 0 \
  "$OUT"/{dashboard,class,student,encode,live,generator,planning,direction}.png -resize 900x "$OUT/tour.gif"
magick -delay 160 -loop 0 \
  "$OUT"/dashboard.png "$OUT"/dashboard-{nl,de,en}.png -resize 900x "$OUT/languages.gif"
rm -rf "$TMP"
echo "Terminé."
