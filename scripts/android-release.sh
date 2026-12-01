#!/usr/bin/env bash
# Construit l'APK et l'AAB Android en mode release et les signe avec la clé
# d'upload du Play Store. À lancer après `dx bundle --platform android --release`
# (qui génère le projet Gradle et compile la bibliothèque Rust).
#
# Variables (secrets GitHub) : ANDROID_KEYSTORE_BASE64, ANDROID_KEYSTORE_PASSWORD,
# ANDROID_KEY_ALIAS, ANDROID_KEY_PASSWORD. Sans elles : APK de debug uniquement.
# Usage : scripts/android-release.sh <version, ex. 0.2.0> <dossier de sortie>
set -euo pipefail
VERSION=${1:?version requise}
OUT=${2:?dossier de sortie requis}
mkdir -p "$OUT"

GRADLEW=$(find target/dx -type f -name gradlew -path '*android*' | head -1)
[ -n "$GRADLEW" ] || { echo "Projet Gradle introuvable (lancer dx bundle avant)."; exit 1; }
ROOT=$(dirname "$GRADLEW")
BUILD="$ROOT/app/build.gradle.kts"
chmod +x "$GRADLEW"

# versionCode strictement croissant exigé par Google Play :
# MAJEUR*10000 + MINEUR*100 + CORRECTIF (0.2.0 → 200, 1.4.12 → 10412).
CORE=${VERSION%%-*}
IFS=. read -r MA MI PA <<<"$CORE"
CODE=$(( MA * 10000 + MI * 100 + PA ))
[ "$CODE" -ge 1 ] || CODE=1
sed -i.bak -E "s/versionCode = [0-9]+/versionCode = $CODE/" "$BUILD"
echo "versionCode = $CODE, versionName = $VERSION"
# SDK cible exigé par Google Play pour les nouvelles apps et mises à jour.
SDK=36
sed -i.bak -E "s/(compileSdk|targetSdk) = [0-9]+/\1 = $SDK/" "$BUILD"
grep -E "compileSdk|targetSdk|minSdk|abiFilters" "$BUILD" || true

# Icône et nom : dx génère l'icône Android par défaut (robot sur fond vert)
# et le nom « Iteach ». On remplace par l'icône iTeach (classique + adaptative,
# générée depuis assets/icons/icon-1024.png) et le nom correct.
RES="$ROOT/app/src/main/res"
rm -f "$RES"/mipmap-*/ic_launcher.webp "$RES"/mipmap-*/ic_launcher_round.* \
  "$RES"/drawable*/ic_launcher_background.* "$RES"/drawable*/ic_launcher_foreground.*
cp -R crates/iteach-app/assets/android/res/. "$RES"/
sed -i.bak -E 's#(<string name="app_name">)[^<]*#\1iTeach#' "$RES/values/strings.xml"
rm -f "$RES/values/strings.xml.bak"

if [ -z "${ANDROID_KEYSTORE_BASE64:-}" ]; then
  echo "::warning::Pas de clé d'upload (secrets ANDROID_*) : seul l'APK de debug est publié, pas d'AAB pour le Play Store."
  find target/dx -type f -name '*.apk' -exec cp {} "$OUT/iTeach-v$VERSION-android-debug.apk" \; -quit
  exit 0
fi

KEYSTORE="${RUNNER_TEMP:-/tmp}/upload-keystore.jks"
printf '%s' "$ANDROID_KEYSTORE_BASE64" | base64 --decode > "$KEYSTORE"
export ANDROID_KEYSTORE_PATH="$KEYSTORE"

# Configuration de signature lue dans l'environnement (aucun secret écrit en clair).
python3 - "$BUILD" <<'PY'
import re, sys
p = sys.argv[1]
s = open(p).read()
signing = '''    signingConfigs {
        create("upload") {
            storeFile = file(System.getenv("ANDROID_KEYSTORE_PATH"))
            storePassword = System.getenv("ANDROID_KEYSTORE_PASSWORD")
            keyAlias = System.getenv("ANDROID_KEY_ALIAS")
            keyPassword = System.getenv("ANDROID_KEY_PASSWORD")
        }
    }
'''
if 'create("upload")' not in s:
    s = re.sub(r'(\n    buildTypes \{)', '\n' + signing + r'\1', s, count=1)
    s = re.sub(r'(getByName\("release"\) \{\n)', r'\1            signingConfig = signingConfigs.getByName("upload")\n', s, count=1)
open(p, 'w').write(s)
PY

(cd "$ROOT" && ./gradlew --no-daemon --stacktrace bundleRelease assembleRelease)

# Sorties Gradle exactes : dx dépose aussi ses propres .aab (non signés,
# une seule ABI) dans le même dossier.
AAB="$ROOT/app/build/outputs/bundle/release/app-release.aab"
APK="$ROOT/app/build/outputs/apk/release/app-release.apk"
[ -f "$AAB" ] && [ -f "$APK" ] || { echo "Sorties release introuvables."; exit 1; }

# Vérification des signatures.
BT=$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)
"$BT/apksigner" verify --print-certs "$APK" | head -3
jarsigner -verify "$AAB" | grep -q "jar verified" || { echo "AAB non signé."; exit 1; }
cp "$AAB" "$OUT/iTeach-v$VERSION-android.aab"
cp "$APK" "$OUT/iTeach-v$VERSION-android.apk"
rm -f "$KEYSTORE"
echo "✓ AAB et APK signés (versionCode $CODE)."
unzip -l "$OUT/iTeach-v$VERSION-android.aab" | grep -E "/lib/[^/]+/" | awk '{print $4}' || true
