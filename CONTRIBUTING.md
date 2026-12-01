# Contribuer à iTeach

Merci de votre intérêt ! Ce document décrit comment proposer des changements. L'historique Git sert de **documentation technique** (comme dans Odoo) : chaque commit doit expliquer *pourquoi* le code change.

## Sommaire

- [Convention de commits](#convention-de-commits)
- [Branches et pull requests](#branches-et-pull-requests)
- [Versionnage et publication](#versionnage-et-publication)
- [Traductions](#traductions)
- [Code et qualité](#code-et-qualité)
- [Données personnelles et sécurité](#données-personnelles-et-sécurité)
- [Captures d'écran](#captures-décran)

## Convention de commits

Format du titre :

```
[TAG] module: résumé à l'impératif
```

- 72 caractères maximum pour le titre ;
- résumé à l'**impératif**, sans point final (« corrige », « ajoute »…) ;
- une **ligne vide**, puis un corps facultatif mais fortement recommandé.

### Tags

| Tag | Signification |
|---|---|
| `FIX` | Correction d'un bug |
| `REF` | Refactorisation : changement de structure sans changement de comportement |
| `ADD` | Ajout d'un module, d'un fichier ou d'une fonctionnalité significative |
| `REM` | Suppression de code, de fichiers ou de fonctionnalités |
| `REV` | Annulation (revert) d'un commit précédent, dont le hash est cité dans le corps |
| `MOV` | Déplacement de code ou de fichiers (sans modification du contenu) |
| `REL` | Publication d'une version (créé par `scripts/release.sh`) |
| `IMP` | Amélioration d'une fonctionnalité existante |
| `MERGE` | Fusion de branches (commit de fusion manuel) |
| `CLA` | Accords de contribution (licence, contributeurs) |
| `I18N` | Traductions et vocabulaire |
| `PERF` | Amélioration des performances |
| `CLN` | Nettoyage de code (code mort, formatage manuel, commentaires) |
| `LINT` | Corrections de formatage ou d'avertissements `clippy` / `rustfmt` |

### Modules

Le « module » désigne la partie touchée, en minuscules : `core`, `app`, `ci`, `doc`, `i18n`, `iteach`, ou un sous-module de `iteach-core` (`live`, `timetable`, `planning`, `crypto`, `generator`, `reports`, `share`, `storage`…). Plusieurs modules : séparez-les par une virgule (`core,app`).

### Corps du message

Le corps (lignes de 72 caractères au plus) explique :

1. **Pourquoi** : le problème ou le besoin ;
2. **Comment** : l'approche choisie, et les alternatives écartées si utile ;
3. les effets de bord éventuels (migration de données, changement de comportement).

### Exemples

```
[FIX] core: ignore Abs. et Disp. dans la moyenne de la classe

Les mentions « Abs. » étaient comptées comme un zéro, ce qui faussait
la moyenne et les conseils de remédiation. Le calcul filtre désormais
les points absents avant d'agréger.
```

```
[ADD] timetable: contrainte du mercredi après-midi libre
```

```
[I18N] i18n: vocabulaire flamand pour « conseil de classe »
```

```
[REL] iteach: v0.2.0
```

### Règles

- **Un commit = un changement logique.** Ne mélangez pas refactorisation et correction.
- Chaque commit doit compiler et passer les tests.
- Le script `scripts/check-commits.sh` vérifie ces règles ; la CI l'exécute sur les pull requests. Pour le lancer en local :

```bash
scripts/check-commits.sh origin/main..HEAD
```

## Branches et pull requests

- `main` est **protégée** : aucun push direct, tout passe par une pull request dont la CI est verte.
- Travaillez sur une **branche de fonctionnalité** à partir de `main` (`feature/quiz-nuage-de-mots`, `fix/moyenne-absents`…).
- Ouvrez une pull request en décrivant le besoin, la solution et la manière de tester. Gardez-la ciblée et rebasez sur `main` plutôt que de créer des commits de fusion.
- La CI vérifie : convention des commits, `cargo fmt`, `cargo clippy`, audit RustSec, tests (Linux, macOS, Windows) et compilation mobile.

## Versionnage et publication

iTeach suit le [versionnage sémantique](https://semver.org/lang/fr/) `MAJOR.MINOR.PATCH` :

| Niveau | Quand |
|---|---|
| `MAJOR` | Changement incompatible (format de données non migrable, rupture de fonctionnement) |
| `MINOR` | Nouvelle fonctionnalité compatible |
| `PATCH` | Correction de bug compatible |

Si vous modifiez le **format des données** stockées, incrémentez `DATA_VERSION` (`crates/iteach-core/src/model.rs`) et écrivez la **migration** avec ses tests : les données existantes d'un enseignant ne doivent jamais être perdues. Une migration impose au minimum une version `MINOR`.

### Procédure de publication

```bash
scripts/release.sh X.Y.Z && git push --follow-tags
```

Le script vérifie que l'arbre de travail est propre, lance les tests, met à jour la version dans `Cargo.toml`, crée le commit `[REL] iteach: vX.Y.Z` et le tag annoté. Une fois le tag poussé, la CI :

1. vérifie que le tag correspond à la version de `Cargo.toml` ;
2. exécute les tests : **la release n'est publiée que si ils réussissent** ;
3. construit les installeurs (Windows, macOS, Linux, Android et iOS non signé) ;
4. publie la release GitHub, avec des notes générées depuis `git log` par `scripts/release-notes.sh` (d'où l'importance de bons messages de commit).

### Publication Android / Play Store

La release publie, en plus des autres installeurs, un **AAB signé** (à envoyer au Play Store) et une **APK signée** (installation directe). Les deux exigent une **clé d'envoi** (upload key) configurée une fois par le propriétaire du dépôt ; sans elle, les artefacts Android signés ne sont pas publiés.

1. **Créer la clé** : le propriétaire lance une seule fois `scripts/android-keystore.sh`. Le script crée la clé d'envoi **en dehors du dépôt** et enregistre la clé ainsi que son mot de passe comme **secrets GitHub**. Ne la commitez jamais et conservez-en une sauvegarde sûre.
2. **Valider la chaîne** : `gh workflow run android-check.yml` construit et signe l'AAB et l'APK avec une **clé jetable**, sans toucher aux secrets, pour vérifier que toute la chaîne fonctionne.
3. **Publier** : le tag `vX.Y.Z` déclenche la CI, qui signe avec la vraie clé et joint l'AAB et l'APK à la release.
4. **Play Store** : activez **Play App Signing** (recommandé) ; Google conserve la clé de signature, et la clé d'envoi du script ne sert qu'à authentifier vos envois. Envoyez l'AAB dans la console Play.

**Sans GitHub Actions** (compilation locale sur macOS) : `scripts/android-local.sh X.Y.Z` compile les bibliothèques Rust (arm64 et x86_64), applique l'icône et le nom de l'app, signe l'APK et l'AAB avec la clé d'envoi locale (`~/.iteach-signing/upload-keystore.jks` ; le mot de passe est demandé au clavier, jamais écrit) et les ajoute à la release existante `vX.Y.Z`. Prérequis : Dioxus CLI (`cargo install dioxus-cli@0.7.10 --locked`, OpenSSL de Homebrew), Android SDK et NDK, JDK 17+, `gh` connecté. Option `--skip-build` si `scripts/android-build.sh` vient d'être lancé.

Pour tester un APK : émulateur Android (`emulator -avd <nom> -no-window`), `adb install`, `adb logcat` ; une compilation de débogage (`dx build --platform android`) donne des traces Rust lisibles. Sur Android, ne lisez jamais `std::env::args()` (l'app est une bibliothèque chargée par la JVM) et passez par `components::file_picker::FilePicker` pour choisir des fichiers (Dioxus n'ouvre pas de sélecteur sur mobile).

Le `versionCode` Android est **dérivé de la version SemVer** : `MAJOR*10000 + MINOR*100 + PATCH` (par exemple 0.3.0 donne 300). Il croît donc avec chaque version ; ne dépassez pas 99 pour `MINOR` et `PATCH`.

## Traductions

Les quatre langues sont **obligatoires** : français (langue de référence), néerlandais, allemand, anglais.

- Textes généraux : `crates/iteach-core/locales/<langue>.toml` ;
- Textes d'un module : `crates/iteach-core/locales/<module>/<langue>.toml`, à déclarer dans `locale_files!` de `crates/iteach-core/src/i18n.rs` (en augmentant la taille du tableau `sources`) ;
- toute nouvelle clé doit exister dans les quatre langues : le test `i18n_completeness` échoue sinon ;
- utilisez le **vocabulaire belge** propre à chaque Communauté (français de Belgique, néerlandais de Flandre, allemand de la Communauté germanophone), pas celui de la France, des Pays-Bas ou de l'Allemagne ;
- gardez la même terminologie que l'application (« Encodage », « Fiches », « Aménagements raisonnables »…).

## Code et qualité

- Formatage : `cargo fmt --all` ;
- Lints : `cargo clippy --workspace --all-targets --all-features -- -D warnings` (aucun avertissement toléré) ;
- Tests : `cargo test -p iteach-core --all-features`. La **logique métier se met dans `iteach-core`** et y est testée ; `iteach-app` ne contient que l'interface ;
- Un bug corrigé reçoit un test qui le reproduit.

## Données personnelles et sécurité

- **Aucune donnée d'élève réelle** dans les journaux, les tests, les jeux de données ou les captures d'écran : les données de démonstration sont fictives.
- Ne journalisez pas de contenu personnel (noms, points, remarques).
- Respectez les règles de [SECURITY.md](SECURITY.md) : données locales uniquement, chiffrement au repos, liens de partage sans données d'élèves, protections du serveur de quiz.
- Signalez une vulnérabilité de façon **privée** (voir SECURITY.md), pas par une issue publique.

## Captures d'écran

Les captures et GIF de la documentation se régénèrent sous macOS avec :

```bash
scripts/screenshots.sh
```

Prérequis : Xcode CLT (`swiftc`), `ffmpeg`, ImageMagick, et autorisation d'enregistrement d'écran pour le terminal. Le script lance l'application avec les données de démo (`ITEACH_DEMO`, `ITEACH_PAGE`, `ITEACH_TODAY`, `ITEACH_DATA_DIR`) : aucune donnée réelle n'est utilisée. Committez les images mises à jour avec `[IMP] doc: …`.

## Vidéo de présentation

La vidéo du README (`docs/video/`, 16:9 et 9:16, 36 s) est entièrement scriptée :

```bash
scripts/promo/build.sh
```

Prérequis : les Craft Apps `anicraft-cli` (scènes animées), `soundcraft-cli` (musique originale) et `filmcraft-cli` (montage, export), plus ImageMagick et `ffmpeg`. Elle réutilise `docs/screenshots` et `docs/store` : régénérez d'abord les captures si l'interface a changé. Textes et minutage des scènes : `scripts/promo/scenes.py` ; musique : `music.py` ; montage : `film.py`. Travail intermédiaire dans `target/promo`.
