#!/usr/bin/env bash
# Compile la bibliothèque Rust pour chaque ABI Android et génère le projet
# Gradle (via `dx bundle`). Sans cela, dx ne produit que l'ABI de la machine
# de build (x86_64 sur la CI) : l'app ne s'installerait pas sur les téléphones
# ARM. Ensuite : scripts/android-release.sh <version> <dossier>.
set -euo pipefail
cd "$(dirname "$0")/.."
STASH=target/android-abis
rm -rf "$STASH"; mkdir -p "$STASH"
# Projet Gradle régénéré à chaque fois : android-release.sh y remplace les
# icônes (.png) et dx y remettrait ses .webp (ressources en double).
rm -rf target/dx/iteach/release/android
# Le dernier triplet est celui dont le projet Gradle est conservé.
for T in x86_64-linux-android aarch64-linux-android; do
  (cd crates/iteach-app && dx bundle --release --platform android --target "$T")
  while IFS= read -r so; do
    abi=$(basename "$(dirname "$so")")
    mkdir -p "$STASH/$abi" && cp "$so" "$STASH/$abi/"
  done < <(find target/dx/iteach/release/android -path '*jniLibs*' -name '*.so')
done
JNI=$(find target/dx/iteach/release/android -type d -name jniLibs -path '*src/main*' | head -1)
[ -n "$JNI" ] || { echo "Dossier jniLibs introuvable."; exit 1; }
cp -R "$STASH"/. "$JNI"/
echo "ABI incluses :"; ls "$JNI"
