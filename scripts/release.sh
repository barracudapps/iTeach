#!/usr/bin/env bash
# Prépare une version : met à jour la version (SemVer), crée le commit [REL]
# et le tag annoté. La CI publie la release quand le tag est poussé ET que les tests passent.
# Usage : scripts/release.sh 0.2.0 && git push --follow-tags
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION=${1:?version requise, ex. 0.2.0}
[[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]] || { echo "Version SemVer invalide : $VERSION"; exit 1; }
[[ -z "$(git status --porcelain)" ]] || { echo "L'arbre de travail n'est pas propre."; exit 1; }
cargo test --workspace --all-features
perl -0pi -e "s/(\[workspace\.package\]\nversion = \")[^\"]+/\${1}$VERSION/" Cargo.toml
cargo update --workspace --quiet
git commit -am "[REL] iteach: v$VERSION"
git tag -a --cleanup=verbatim "v$VERSION" -F <(scripts/release-notes.sh HEAD | sed "s/HEAD/v$VERSION/")
echo "✓ v$VERSION prête. Publiez avec : git push --follow-tags"
