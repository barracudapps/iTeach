#!/usr/bin/env bash
# Crée la clé d'upload Android (Play Store) et l'enregistre dans les secrets
# GitHub du dépôt. À lancer UNE fois, par le propriétaire du dépôt :
#   scripts/android-keystore.sh
# Prérequis : keytool (JDK 17+), gh connecté (gh auth login).
#
# Avec « Play App Signing », Google conserve la clé de signature de l'app ;
# cette clé-ci sert uniquement à envoyer les mises à jour. Si elle est perdue
# ou compromise, elle peut être réinitialisée depuis la Play Console.
set -euo pipefail
REPO=barracudapps/iTeach
DIR="$HOME/.iteach-signing"
KEYSTORE="$DIR/upload-keystore.jks"
ALIAS=upload
command -v keytool >/dev/null || { echo "keytool introuvable : installez un JDK 17+."; exit 1; }
command -v gh >/dev/null || { echo "gh introuvable."; exit 1; }
mkdir -p "$DIR" && chmod 700 "$DIR"
if [ -e "$KEYSTORE" ]; then
  echo "Une clé existe déjà : $KEYSTORE (supprimez-la d'abord pour en recréer une)."; exit 1
fi

read -r -s -p "Mot de passe du keystore (12 caractères min.) : " PW; echo
read -r -s -p "Confirmez : " PW2; echo
[ "$PW" = "$PW2" ] || { echo "Les mots de passe diffèrent."; exit 1; }
[ ${#PW} -ge 12 ] || { echo "Trop court."; exit 1; }
read -r -p "Nom de l'organisation (ex. barracudapps) : " ORG

keytool -genkeypair -v -storetype PKCS12 -keystore "$KEYSTORE" -alias "$ALIAS" \
  -keyalg RSA -keysize 4096 -validity 10000 \
  -storepass "$PW" -keypass "$PW" -dname "CN=iTeach, O=${ORG:-iTeach}, C=BE"
chmod 600 "$KEYSTORE"

base64 < "$KEYSTORE" | tr -d '\n' | gh secret set ANDROID_KEYSTORE_BASE64 -R "$REPO"
printf '%s' "$PW" | gh secret set ANDROID_KEYSTORE_PASSWORD -R "$REPO"
printf '%s' "$PW" | gh secret set ANDROID_KEY_PASSWORD -R "$REPO"
printf '%s' "$ALIAS" | gh secret set ANDROID_KEY_ALIAS -R "$REPO"
FINGERPRINT=$(keytool -list -v -keystore "$KEYSTORE" -alias "$ALIAS" -storepass "$PW" 2>/dev/null | grep -i "SHA256:" || true)
unset PW PW2

echo
echo "✓ Clé créée : $KEYSTORE"
echo "✓ Secrets GitHub enregistrés pour $REPO."
echo "Empreinte SHA-256 (à comparer dans la Play Console) :"
echo "$FINGERPRINT"
echo
echo "⚠ Sauvegardez ce fichier et son mot de passe dans un gestionnaire de mots de passe."
echo "  Ne le commitez jamais. Prochaine release : AAB signé prêt pour la Play Console."
