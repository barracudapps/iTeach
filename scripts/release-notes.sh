#!/usr/bin/env bash
# Génère les notes de version à partir de l'historique Git (Git = documentation technique).
# Usage : scripts/release-notes.sh <tag>   → notes entre le tag précédent et <tag>.
set -euo pipefail
TAG=${1:?tag requis, ex. v0.2.0}
PREV=$(git describe --tags --abbrev=0 "$TAG^" 2>/dev/null || true)
RANGE=${PREV:+$PREV..}$TAG
section() { # section <TAG> <titre>
  local lines
  lines=$(git log --no-merges --format='- %s (%h)' "$RANGE" | grep -E "^- \[$1\]" | sed -E "s/^- \[$1\] /- /" || true)
  if [[ -n "$lines" ]]; then printf '### %s\n%s\n\n' "$2" "$lines"; fi
}
echo "## iTeach ${TAG}"
echo
section ADD "✨ Nouveautés"
section IMP "🚀 Améliorations"
section FIX "🐛 Corrections"
section I18N "🌍 Traductions"
section PERF "⚡ Performances"
section REF "♻️ Refactorisation"
section REM "🗑️ Suppressions"
echo "### 📦 Installation"
echo "- **Windows** : \`-setup.exe\` · **macOS** : \`.dmg\` · **Linux** : \`.AppImage\` / \`.deb\` · **Android** : \`.apk\`"
echo "- Les versions de bureau déjà installées se mettent à jour depuis l'application (Paramètres › Mises à jour)."
echo
if [[ -n "$PREV" ]]; then
  echo "Historique complet : https://github.com/barracudapps/iTeach/compare/${PREV}...${TAG}"
fi
