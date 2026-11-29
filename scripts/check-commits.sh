#!/usr/bin/env bash
# Vérifie que les messages de commit suivent la convention (style Odoo) :
#   [TAG] module: résumé à l'impératif
# Usage : scripts/check-commits.sh <base>..<head>   (par défaut : origin/main..HEAD)
set -euo pipefail
RANGE=${1:-origin/main..HEAD}
TAGS='FIX|REF|ADD|REM|REV|MOV|REL|IMP|MERGE|CLA|I18N|PERF|CLN|LINT'
PATTERN="^\[($TAGS)\] [a-z0-9_.,/-]+: .{3,}"
bad=0
while IFS= read -r line; do
  sha=${line%% *}; subject=${line#* }
  if [[ "$subject" =~ ^Merge\  ]]; then continue; fi
  if ! [[ "$subject" =~ $PATTERN ]]; then
    echo "✗ $sha « $subject »"; bad=1
  elif (( ${#subject} > 72 )); then
    echo "✗ $sha titre trop long (${#subject} > 72) : « $subject »"; bad=1
  fi
done < <(git log --format='%h %s' "$RANGE")
if (( bad )); then
  echo; echo "Format attendu : [TAG] module: résumé   (TAG ∈ ${TAGS//|/, }) — voir CONTRIBUTING.md"
  exit 1
fi
echo "✓ Messages de commit conformes."
