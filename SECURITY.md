# Sécurité et protection des données

iTeach manipule des **données personnelles d'élèves** (résultats, aménagements raisonnables, observations, contacts avec les parents). La sécurité est donc une exigence de conception, pas une option.

## Signaler une vulnérabilité

Merci de **ne pas ouvrir d'issue publique**. Utilisez l'onglet *Security › Report a vulnerability* du dépôt GitHub (signalement privé). Nous répondons sous 7 jours et publions un correctif (version de correction SemVer) dès que possible.

## Principes

| Domaine | Mesure |
|---|---|
| **Stockage local** | Toutes les données restent sur l'appareil de l'enseignant. Aucun serveur iTeach, aucun compte, aucune télémétrie. |
| **Chiffrement au repos** (optionnel, recommandé) | Argon2id (19 MiB, 2 passes) pour dériver la clé du mot de passe, XChaCha20-Poly1305 pour le chiffrement authentifié (en-tête authentifié, nonce aléatoire à chaque écriture). La clé dérivée est effacée de la mémoire à la libération (`zeroize`). À l'activation, la copie en clair est écrasée puis supprimée. Sans le mot de passe, les données sont **irrécupérables** (aucune porte dérobée). |
| **Fichiers** | Écriture atomique, sauvegarde `.bak`, permissions `0600` (fichiers) et `0700` (dossier) sous Unix. Les sauvegardes exportées sont chiffrées avec le même mot de passe lorsque le chiffrement est actif. |
| **Sauvegardes automatiques** | Une sauvegarde par jour dans `backups/` (7 derniers jours + 4 lundis, rotation automatique), au même format et avec le même niveau de protection que le fichier de données : chiffrée avec le mot de passe lorsque le chiffrement est actif, jamais plus faible. Permissions `0600`. |
| **Synchronisation par dossier** (optionnelle, désactivée par défaut) | Exige un mot de passe : l'envoi est refusé tant que les données ne sont pas chiffrées, car le dossier (iCloud, OneDrive, Google Drive, Dropbox) est copié chez un tiers. Le fichier `iteach-sync.iteach` contient un en-tête lisible (version, identifiant et nom d'appareil, date : aucune donnée d'élève) puis le contenu chiffré (Argon2id + XChaCha20-Poly1305). Un fichier non chiffré trouvé dans le dossier est refusé. Le mot de passe n'est jamais conservé : la clé de la session est utilisée, ou le mot de passe est redemandé pour une version venant d'un autre appareil. Une version distante plus récente n'est jamais écrasée automatiquement (invite « Charger / Ignorer / Garder la mienne », annulation possible). L'état local (`sync-state.json`) n'est pas synchronisé. |
| **Verrouillage** | Écran de verrouillage au démarrage si les données sont chiffrées ; verrouillage manuel (la clé et les données quittent la mémoire). |
| **Quiz en direct** | Serveur limité au réseau local ; clé d'accès générée par l'aléa du système (sans caractères ambigus) exigée à chaque requête ; jeton personnel UUID v4 par élève ; blocage d'une adresse après 10 clés erronées par minute (HTTP 429) ; corps de requête limités à 8 Kio ; textes nettoyés et bornés ; en-têtes `Content-Security-Policy`, `X-Content-Type-Options`, `Cache-Control: no-store`, `Referrer-Policy` ; la bonne réponse n'est jamais transmise avant la correction. Le serveur s'arrête à la fin de la session. Le trafic local n'est pas chiffré (HTTP) : utilisez un réseau de confiance (le point d'accès de l'enseignant, par exemple). |
| **Liens d'horaire (SMS, QR)** | Ne contiennent **jamais** de données d'élèves (testé automatiquement). Décodage strict (taille ≤ 64 Kio, bornes, version). L'import demande toujours une confirmation. |
| **Paquets de collaboration** | Un paquet contenant des données d'élèves (fiche de liaison) **exige** un mot de passe et est chiffré ; communiquez le mot de passe par un autre canal que le fichier. |
| **Services en ligne** | Facultatifs : géocodage (Nominatim) et itinéraires (OSRM) reçoivent uniquement des adresses ou coordonnées d'écoles ou de lieux, jamais de données d'élèves. La vérification des mises à jour interroge l'API GitHub. |
| **Mises à jour** | Publiées uniquement par la CI à partir d'un tag, après réussite de tous les tests ; téléchargées en HTTPS depuis les releases GitHub. |
| **Dépendances** | `cargo audit` (base RustSec) à chaque push : la CI échoue en cas de vulnérabilité connue. |

## Limites connues (transparence)

- Le fournisseur du dossier partagé voit le fichier chiffré, sa taille, les dates de modification et le nom d'appareil de l'en-tête (choisissez un nom neutre). Un mot de passe faible affaiblit d'autant la protection de la copie en ligne.
- Les fichiers importés dans « Documents » ne sont pas chiffrés par iTeach : activez le chiffrement du disque de l'appareil (BitLocker, FileVault, chiffrement Android/iOS).
- L'effacement de la copie en clair est « au mieux » : les SSD et systèmes de fichiers journalisés peuvent conserver des fragments.
- Les binaires ne sont pas encore signés (Authenticode, notarisation Apple) ; la mise à jour automatique ne vérifie pas encore de signature cryptographique en plus du HTTPS (prévu : signatures `zipsign`).
- `RUSTSEC-2026-0620` (`curve25519-dalek` 4.1.3) est ignoré dans `.cargo/audit.toml` : la crate n'apparaît dans `Cargo.lock` que comme dépendance optionnelle non activée de `self_update` (signatures zipsign) et n'est jamais compilée dans iTeach (`cargo tree -i curve25519-dalek --target all` ne renvoie rien).
- `cargo audit` signale des avertissements (pas des vulnérabilités) sur des crates non maintenues ou « unsound » tirées indirectement par la pile graphique (gtk/glib sous Linux, `rand` 0.7, `paste`, `fxhash`, `proc-macro-error`) et sur `chrono` (marquée non maintenue) : ils sont suivis et seront résolus avec les mises à jour de Dioxus et des dépendances.

## RGPD

iTeach est conçu pour la minimisation des données : seules les informations utiles au suivi pédagogique sont saisies, le dossier de remplacement ne contient aucune note individuelle, et l'enseignant reste seul maître de ses données (export, suppression complète dans Paramètres).
