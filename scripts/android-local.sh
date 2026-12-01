#!/usr/bin/env bash
# Compile, signe et publie l'APK + l'AAB Android sur une release GitHub existante,
# depuis ce Mac (sans GitHub Actions). Le mot de passe de la clé d'upload est
# demandé au clavier, jamais écrit sur disque ni passé en argument.
# Prérequis : dx 0.7.10, Android SDK + NDK, JDK 17+, gh connecté,
#   clé d'upload ~/.iteach-signing/upload-keystore.jks (scripts/android-keystore.sh).
# Usage : scripts/android-local.sh 0.10.0 [--skip-build]
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION=${1:?version requise, ex. 0.10.0}
KEYSTORE="$HOME/.iteach-signing/upload-keystore.jks"
[ -f "$KEYSTORE" ] || { echo "Clé d'upload introuvable : $KEYSTORE"; exit 1; }
gh release view "v$VERSION" >/dev/null || { echo "Release v$VERSION introuvable sur GitHub."; exit 1; }

export ANDROID_HOME=${ANDROID_HOME:-$HOME/Library/Android/sdk}
export NDK_HOME=${NDK_HOME:-$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -1)}

# macOS : rust-objcopy (lancé par dx) ne trouve pas libLLVM.dylib (DYLD_* filtré
# par SIP) → « Failed to strip binary ». Lien à côté de l'exécutable.
SYSROOT=$(rustc --print sysroot); HOST=$(rustc -vV | awk '/^host/{print $2}')
LIBDIR="$SYSROOT/lib/rustlib/$HOST/lib"
[ -e "$LIBDIR/libLLVM.dylib" ] || [ ! -e "$SYSROOT/lib/libLLVM.dylib" ] || ln -s "$SYSROOT/lib/libLLVM.dylib" "$LIBDIR/libLLVM.dylib"

read -r -s -p "Mot de passe de la clé d'upload : " PW; echo
keytool -list -keystore "$KEYSTORE" -storepass "$PW" >/dev/null 2>&1 || { echo "Mot de passe incorrect."; exit 1; }

[ "${2:-}" = "--skip-build" ] || scripts/android-build.sh

OUT=$(mktemp -d)
trap 'rm -rf "$OUT"; unset PW' EXIT
RUNNER_TEMP=$(mktemp -d) \
ANDROID_KEYSTORE_BASE64=$(base64 < "$KEYSTORE" | tr -d '\n') \
ANDROID_KEYSTORE_PASSWORD="$PW" ANDROID_KEY_PASSWORD="$PW" ANDROID_KEY_ALIAS=upload \
  scripts/android-release.sh "$VERSION" "$OUT"
unset PW

gh release upload "v$VERSION" "$OUT"/iTeach-v"$VERSION"-android.{apk,aab} --clobber
echo "✓ APK et AAB publiés sur https://github.com/barracudapps/iTeach/releases/tag/v$VERSION"
