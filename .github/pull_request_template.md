## Description
<!-- Quoi et pourquoi ? Le message de commit doit pouvoir servir de documentation technique. -->

## Vérifications
- [ ] Commits au format `[TAG] module: résumé` (voir CONTRIBUTING.md)
- [ ] `cargo fmt --all` et `cargo clippy --workspace --all-features -- -D warnings`
- [ ] `cargo test --workspace --all-features`
- [ ] Textes ajoutés dans les 4 langues (`crates/iteach-core/locales/`, test `i18n_completeness`)
- [ ] Testé sur mobile si l'interface change (émulateur Android : voir CONTRIBUTING.md)
- [ ] README / captures mis à jour si l'interface change (`scripts/screenshots.sh`)
