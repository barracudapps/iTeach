# iTeach

**L'assistant quotidien des enseignants belges** : encodage des points, conseils personnalisés, documents, fiches d'exercices, quiz en direct, planning entre plusieurs écoles et génération d'horaires pour les directions. Vos données restent sur votre appareil.

[![CI](https://github.com/barracudapps/iTeach/actions/workflows/ci.yml/badge.svg)](https://github.com/barracudapps/iTeach/actions/workflows/ci.yml)
[![Dernière version](https://img.shields.io/github/v/release/barracudapps/iTeach)](https://github.com/barracudapps/iTeach/releases/latest)
[![Licence MIT](https://img.shields.io/github/license/barracudapps/iTeach)](LICENSE)

![Visite guidée d'iTeach](docs/screenshots/tour.gif)

**Vidéo de présentation (36 s)** : cliquez sur l'image pour la lancer. Format vertical pour les réseaux sociaux : [iteach-promo-9x16.mp4](docs/video/iteach-promo-9x16.mp4).

[![Vidéo de présentation d'iTeach](docs/video/poster-16x9.jpg)](docs/video/iteach-promo-16x9.mp4)

**Autres langues de la documentation :** [Nederlands](docs/nl/README.md) · [Deutsch](docs/de/README.md) · [English](docs/en/README.md)

---

## Sommaire

1. [Pourquoi iTeach ?](#pourquoi-iteach-)
2. [Installation](#installation)
3. [Premiers pas](#premiers-pas)
4. [Fonctionnalités](#fonctionnalités)
5. [Quiz en direct : comment ça marche](#quiz-en-direct--comment-ça-marche)
6. [Mode Direction](#mode-direction)
7. [Sécurité et vie privée](#sécurité-et-vie-privée)
8. [Mises à jour](#mises-à-jour)
9. [Développement](#développement)
10. [Licence](#licence)

---

## Pourquoi iTeach ?

Le quotidien d'un enseignant déborde largement de la classe. iTeach rassemble en un seul outil, pensé pour l'enseignement en Belgique, ce qui est aujourd'hui éparpillé entre tableurs, dossiers, messages et notes papier.

| Difficulté courante | Ce que propose iTeach |
|---|---|
| Le temps passé à encoder et à corriger | Encodage rapide des points (méthode du total en points), gestion de « Abs. » et « Disp. », moyennes et tendances calculées automatiquement. |
| La rédaction des commentaires de bulletin | Commentaires de bulletin suggérés à partir des résultats, à relire et adapter. |
| La différenciation et les aménagements raisonnables | Aménagements notés sur la fiche de l'élève, **profils d'apprentissage** (présentation adaptée, mêmes contenus), conseils (remédiation, PIA, CPMS/CLB/Kaleido, différenciation), versions adaptées des fiches, temps majoré lors des quiz. |
| Ne rien oublier | **Agenda** avec congés officiels et export `.ics`, **notifications**, rappels et tâches. |
| La charge administrative | Journal des contacts avec les parents, fiche de liaison, résumé pour le conseil de classe, centralisation des documents. |
| Enseigner dans plusieurs écoles | Planning de la journée avec temps de trajet entre établissements, horaire hebdomadaire, calcul de trajet. |
| Les remplacements | **Dossier pour le remplaçant** imprimable (horaire, où en est chaque classe, élèves, plan de classe) sans note individuelle, partage d'horaire par lien, SMS ou QR code. |
| Le travail invisible (soirées, week-ends) | **Temps de travail** : chrono par catégorie, soirées, week-ends et congés comptés, comparaison à un plafond hebdomadaire personnel. |
| Garder des traces pour les réunions de parents et les conseils de classe | **Observations** factuelles et datées en un clic, élèves à suivre repérés automatiquement, **fiche conseil de classe** imprimable avec colonnes « Avis » et « Décision ». |
| La préparation de fiches et de contrôles | Générateur de fiches, interros et devoirs avec corrigé et banque de questions ; une **ancienne fiche papier prise en photo** devient une fiche modifiable (lecture sur l'appareil). |
| Les réunions de parents | **Créneaux générés** (pauses, local), familles attribuées en priorisant les élèves à suivre, planning imprimable et export vers votre agenda sans nom d'élève. |
| Le DAccE (Fédération Wallonie-Bruxelles) | **Synthèse par élève** prête à recopier dans l'application officielle : aménagements, objectifs, observations, présences, sans aucun diagnostic. |

iTeach couvre les réalités belges : de la maternelle à l'université, l'enseignement spécialisé, le CEFA, l'IFAPME/Syntra/ZAWM, la promotion sociale et les cours du soir, les académies, les hautes écoles et les ESA. L'application existe en **français, néerlandais, allemand et anglais**, avec le vocabulaire propre à chaque Communauté.

![Les quatre langues d'iTeach](docs/screenshots/languages.gif)

---

## Installation

Téléchargez la dernière version sur la page [Releases](https://github.com/barracudapps/iTeach/releases/latest).

| Plateforme | Fichier à télécharger |
|---|---|
| Windows | Installeur `.exe` (`…-setup.exe`) |
| macOS | Image disque `.dmg` |
| Linux | `.AppImage` (portable) ou `.deb` (Debian, Ubuntu) |
| Android | `.apk` (autoriser l'installation d'applications de sources inconnues) ou `.aab` (Play Store) |
| iOS | Pas de fichier prêt à installer (voir ci-dessous) |

**À savoir**

- Les binaires ne sont pas encore signés (Authenticode, notarisation Apple). Windows et macOS peuvent donc afficher un avertissement au premier lancement ; il faut confirmer l'ouverture manuellement.
- **Android** : la release publie un **AAB signé** (pour le Play Store) et une **`.apk`** (installation directe), dès que la clé d'envoi est configurée (voir [CONTRIBUTING.md](CONTRIBUTING.md#publication-android--play-store)).
- **Légèreté** : l'installeur Windows utilise le programme d'amorçage WebView2 (au lieu de l'installeur hors ligne d'environ 130 Mo), les binaires de release sont environ 20 % plus légers et les versions Android sont compilées en mode release (plus petites que l'ancien APK de débogage).

- **iOS** : l'installation exige une signature Apple. La CI ne produit qu'une version **non signée** ; pour l'installer, il faut la compiler et la signer avec votre propre compte développeur (Xcode, ou TestFlight si vous diffusez une version signée à votre équipe).

---

## Premiers pas

Au premier lancement, un assistant en quatre étapes vous guide :

1. **Bienvenue** : indiquez votre nom tel qu'il apparaîtra sur les fiches.
2. **Enseignement** : choisissez un ou plusieurs groupes d'enseignement ; la liste des matières s'adapte.
3. **Matières** : cochez vos cours ou ajoutez-en un qui ne figure pas dans la liste.
4. **Première classe** : créez votre première classe (facultatif).

Une **visite guidée** est ensuite proposée : vous pouvez l'ignorer, et la relancer plus tard via le bouton **« ? »** ou dans **Paramètres**.

Vous préférez explorer d'abord ? Le bouton **« Découvrir avec des données de démo »** charge des données entièrement fictives. Elles peuvent être supprimées à tout moment dans **Paramètres**.

La navigation principale comprend notamment : *Tableau de bord*, *Classes*, *Encodage*, *En classe*, *Présences*, *Observations*, *Journal de classe*, *Temps de travail*, *Réunions de parents*, *Progression*, *Remplaçant*, *Agenda*, *Documents*, *Fiches*, *Planning*, *Direction* et *Paramètres*. Sur téléphone, les entrées secondaires sont regroupées dans **« Plus »**.

---

## Fonctionnalités

### Tableau de bord configurable

![Tableau de bord](docs/screenshots/dashboard.png)

Le tableau de bord se compose de blocs que vous affichez, masquez et réordonnez via **Personnaliser** : moyenne de chaque classe, répartition des moyennes, évolution d'une classe ou d'un élève, élèves à suivre, conseils personnalisés, **Ma journée**, prochains événements et dernières évaluations. Un filtre permet de limiter l'affichage à une classe.

### Classes et élèves

![Liste des classes](docs/screenshots/classes.png)

- Une classe est rattachée à un établissement, à un groupe d'enseignement, à une année et à une liste de matières.
- **Import d'une liste d'élèves** : collez une liste depuis Excel, ProEco, Smartschool… (une ligne par élève, « NOM;Prénom » ; point-virgule, virgule ou tabulation acceptés), avec aperçu avant import.
- **Export CSV** au format Excel belge.
- Un **résumé pour le conseil de classe** est disponible par classe.

![Page d'une classe](docs/screenshots/class.png)

### Plan de classe

Sur la page d'une classe, le **plan de classe** vous laisse disposer les élèves comme dans votre local.

- Choisissez le nombre de **rangées et de colonnes** et marquez des **allées** (colonnes ou cases vides).
- **Glisser-déposer** d'un élève vers une place, ou **toucher deux places pour les échanger** (pratique sur tablette et téléphone).
- **Placement automatique** : ordre alphabétique, aléatoire, **niveaux mélangés**, ou **besoins d'abord** (malvoyance, déficience auditive, TDA/H placés devant).
- Des **paires à séparer** peuvent être définies : le placement automatique les éloigne.
- **Impression** du plan pour l'afficher ou le laisser à un remplaçant.

### Encodage rapide des points

![Encodage des points](docs/screenshots/encode.png)

- Création d'une évaluation : intitulé, matière, type, date, total (« Sur »), pondération et période/bulletin.
- Saisie directe des points élève par élève, selon la **méthode du total en points** habituelle en Belgique.
- Mentions **Abs.** (absent) et **Disp.** (dispensé), qui n'entrent pas dans la moyenne.
- Moyenne, dispersion, tendance et répartition calculées automatiquement.
- Les points d'un quiz en direct peuvent être transformés en évaluation (voir [En classe](#quiz-en-direct--comment-ça-marche)).

### Grilles critériées

![Grille critériée](docs/screenshots/rubric.png)

- Grilles réutilisables : critères pondérés, quatre niveaux de maîtrise (non acquis, en cours d'acquisition, acquis, maîtrisé) avec descripteurs ; modèles prêts à l'emploi (production écrite, exposé oral, démarche scientifique, projet de groupe).
- Correction en un toucher par critère : la note sur le total de l'évaluation est calculée et encodée, avec un commentaire « points forts / à travailler » proposé.
- Répartition des niveaux par critère pour repérer la compétence qui pose problème à la classe ; grille vierge et grilles complétées imprimables.
- **Banque de commentaires** : suggestions par critère et par niveau insérées en un clic, vos propres commentaires enregistrés et réutilisés (les plus utilisés d'abord), et un retour composé automatiquement (points forts, pistes) à partir des niveaux de l'élève.

### Bulletins

- Sur la page de la classe : bulletins de la période ou de l'année, une page A4 par élève.
- Points par matière selon la méthode du total, pourcentage et moyenne de classe, moyenne générale, absences et retards, compétences d'après les grilles critériées.
- Commentaire proposé et modifiable pour chaque élève, remarque commune, cases de signature (titulaire, direction, parents) et synthèse de classe.

### Prise des présences

![Prise des présences](docs/screenshots/attendance.png)

- Appel en quelques touches, par cours ou par demi-jour : présent, absent, en retard (minutes) ou justifié. La classe et le cours du moment sont proposés selon votre horaire.
- « Tous présents » et « Copier l'appel précédent » pour aller vite.
- Comptage par **demi-jour** et alertes à 5 demi-jours injustifiés puis au seuil de signalement (9 en Fédération Wallonie-Bruxelles ; les règles diffèrent en Flandre et en Communauté germanophone).
- Export CSV (Excel), récapitulatif imprimable et résumé sur la fiche de chaque élève.

### Journal de classe

![Journal de classe](docs/screenshots/journal.png)

- Pour chaque cours de l'horaire : matière vue, devoir et échéance (bouton « prochain cours »), suites à donner et documents utilisés.
- « Où en étions-nous ? » : les suites notées au cours précédent sont rappelées.
- Devoirs à venir sur le tableau de bord, alerte quand une classe a trois devoirs ou interros le même jour, rappel des cours non notés.
- Export du **cahier de matières** imprimable (inspection, remplacement) et copie des devoirs en texte, sans donnée d'élève.

### Plan individuel d'apprentissage (PIA)

- Sur la fiche de l'élève : forces, difficultés, objectifs (échéance, statut, observations), aménagements raisonnables, partenaires (CPMS, logopède…) et date de réunion.
- À la création, des aménagements concrets sont proposés d'après les besoins déclarés (dyslexie, dyscalculie, TDA/H…).
- Rappel avant la réunion PIA et document imprimable avec cases de signature (titulaire, parents, CPMS, direction).

### Préparer le DAccE

- Sur la fiche de l'élève, carte **« Préparer le DAccE »** (Dossier d'accompagnement de l'élève, Fédération Wallonie-Bruxelles) : une synthèse par rubrique, à **copier** dans l'application officielle ou à imprimer.
- Rubriques au choix : difficultés et atouts, aménagements raisonnables, objectifs et actions d'accompagnement, observations (comptages), présences. Les **résultats chiffrés** sont décochés par défaut : le DAccE ne reprend pas les points.
- Uniquement des mesures pédagogiques : **aucun diagnostic** n'est repris, ni les partenaires du PIA ni un soupçon de harcèlement ; vos notes libres seulement si vous le demandez.

### Messages aux familles

- Modèles prêts (convocation, absence, devoir non remis, félicitations, sortie, comportement, matériel, bulletin) et modèles personnels (Paramètres).
- Champs remplis automatiquement (élève, classe, absences, devoirs, prochaine sortie) ; message rédigé **dans la langue de la famille** (FR, NL, DE, EN), quelle que soit la langue de l'app.
- Ouverture dans votre messagerie ou copie ; trace résumée dans le journal des contacts. iTeach n'envoie rien lui-même.

### Élèves à suivre

- Détection précoce du décrochage, à partir des données encodées : moyenne sous le seuil, baisse, chute soudaine, échecs récents, absences injustifiées, retards, besoins sans PIA, absence de contact avec les parents, **observations** répétées (au moins 3 points d'attention ou incidents en 30 jours) et **soupçon de harcèlement** (avec la suggestion d'appliquer le protocole de l'école).
- Chaque élève reçoit un niveau (à suivre, à soutenir, prioritaire), des raisons chiffrées et des pistes d'action (parents, entretien, remédiation, CPMS, PIA, conseil de classe). Les règles sont transparentes : c'est une aide à la décision, pas un verdict.
- Visible sur le tableau de bord, la page de la classe et la fiche de l'élève.

### Observations

- Page **Observations** : en un clic, une étiquette (participation, effort, entraide, progrès, devoir non remis, matériel oublié, perturbe le cours, retard, GSM, conflit, harcèlement suspecté…) et une nature (positif, point d'attention, incident) datent l'observation d'aujourd'hui ; « Détailler » permet d'ajouter les faits, la suite donnée ou prévue et « parents informés ».
- Des traces **factuelles et datées** pour les réunions de parents, les conseils de classe et le CPMS. Écrivez des faits observables, pas des jugements : les parents peuvent consulter ces notes.
- Règle **« à suivre »** : au moins 3 points d'attention ou incidents en 30 jours, ou un soupçon de harcèlement dans les 60 derniers jours. Ces élèves ressortent automatiquement ; c'est une aide à la réflexion, pas un jugement.
- Sur la **fiche de l'élève**, une carte « Observations » résume les 30 derniers jours et le total.

### Fiche conseil de classe

- Fiche **imprimable en A4 paysage** pour toute la classe, sur la période choisie : moyenne globale, matières en échec, absences (demi-jours injustifiés et justifiés), observations (positives, points d'attention, incidents), PIA et niveau de suivi.
- Colonnes **« Avis » et « Décision » vides**, à remplir pendant le conseil, et synthèse de classe en pied de page.
- Document confidentiel, réservé au conseil de classe : à ne pas diffuser aux élèves ni aux parents.

### Réunions de parents

- Page **Réunions de parents** : date, heures, durée des créneaux, battement, pauses et local ; les créneaux sont **générés automatiquement**.
- Attribution manuelle ou **automatique** (d'abord les élèves à suivre, avec observations ou PIA, puis l'ordre alphabétique) ; créneau « fait » et note privée.
- **Planning imprimable** (mention confidentielle, colonne de remarques à la main) et **export `.ics`** de vos créneaux pour votre agenda : l'export ne contient **aucun nom d'élève**.

### Fiche d'élève, conseils et suivi

![Fiche d'élève](docs/screenshots/student.png)

La fiche d'un élève réunit :

- la **moyenne par matière** et un **graphique de progression** ;
- les **aménagements raisonnables** et les remarques ;
- des **conseils pédagogiques personnalisés**, produits par des règles transparentes appliquées à ses résultats (et non par une IA) : remédiation, PIA, orientation vers le CPMS, le CLB ou Kaleido selon la Communauté, différenciation ;
- des **commentaires de bulletin suggérés**, à relire et à adapter ;
- le **journal des contacts avec les parents** ;
- une **fiche de liaison** à transmettre à un collègue ou à un service.

Les conseils et les commentaires sont des aides à la décision : ils ne remplacent pas votre jugement professionnel.

### Documents et collaboration

![Documents](docs/screenshots/documents.png)

- **Centralisation** de vos documents (programmes, préparations, modèles) dans iTeach.
- **Partage** et **paquets de collaboration** au format `.iteach`. Un paquet contenant des données d'élèves (une fiche de liaison, par exemple) exige un mot de passe et est **chiffré** ; communiquez ce mot de passe par un autre canal que le fichier.
- **Dossier de remplacement** pour un collègue qui vous remplace : sans note individuelle (voir « Dossier pour le remplaçant » ci-dessous).

### Échange de points (direction et collègues)

- **Demander les points** : créez un lien de demande (classe, période, votre nom) sans aucune donnée d'élève, à envoyer par SMS, e-mail ou copie.
- **L'enseignant approuve** à chaque demande : il choisit la classe et la période, voit le résumé (élèves, évaluations, points) et refuse, partage sur le réseau de l'école ou crée un fichier chiffré.
- **Transfert** : serveur local à usage unique (chiffré, clé uniquement dans le lien d'offre, arrêt après un téléchargement ou 10 minutes) ou fichier `.iteach` chiffré par mot de passe obligatoire. Le relevé est minimisé : pas de remarques, aménagements ni contacts.
- **Réception** : *vue Direction* (tableau élèves × évaluations avec moyennes en %, relevé plus ancien remplacé) ou *fusion dans l'une de vos classes* (co-titulaire, remplaçant : élèves reconnus par nom, évaluations mises à jour sans doublon, conflits signalés avec « garder les miennes / prendre les leurs »).
- À retrouver dans **Documents** (sous la collaboration) et dans le **mode Direction**. N'envoyez ces liens qu'à des personnes autorisées.

### Générateur de fiches, interros et devoirs

![Générateur de fiches](docs/screenshots/generator.png)

- **13 types d'exercices** et **3 niveaux** de difficulté.
- Fiches d'exercices, interros et devoirs, avec **corrigé**.
- **Version adaptée** pour les aménagements raisonnables.
- **Banque de questions** réutilisable.
- **Créer depuis une photo** : photographiez une ancienne fiche ou une interro papier ; iTeach lit le texte **sur l'appareil** (sans Internet ; la photo n'est ni envoyée ni enregistrée), propose les questions (QCM, vrai/faux, texte à trous, ouvertes) à relire, puis les ajoute à la banque ou en fait directement une fiche, dans le même ordre, avec version adaptée, versions A/B et corrigé. Langues reconnues : français, néerlandais, allemand, anglais.

### Profils d'apprentissage et différenciation

![Fiche d'élève, thème clair](docs/screenshots/student-light.png)

Déclarez sur la fiche de chaque élève ses besoins : **dyslexie, dyscalculie, dyspraxie, daltonisme, malvoyance, TDA/H, TSA, déficience auditive, élève allophone, haut potentiel**. Le contenu et les exercices restent **les mêmes pour tous** ; seule la **présentation** s'adapte : grands caractères, police adaptée aux dys, guide de lecture, découpage en étapes, un exercice par page, couleurs sûres pour le daltonisme, contraste élevé, zones de réponse agrandies, aides en maths, pictogrammes, consignes explicites, section « défi » et temps majoré.

- **Générateur de fiches** : en un clic, une **version par profil** ou une **copie nommée par élève**.
- **Quiz en direct** : le quiz s'adapte sur le téléphone de chaque élève concerné.
- **Documents** : marquez un document « **adapté pour** » un besoin ; il est alors suggéré sur la fiche de l'élève.
- **Conseils de classe par besoin** : pistes concrètes pour chaque profil.

Ces profils sont des aides pédagogiques et ne remplacent ni un diagnostic ni l'avis du CPMS/CLB.

#### Modèles par profil et adaptation automatique des documents

- **Paramètres › Modèles par profil** : pour chaque besoin d'apprentissage, un modèle de présentation **modifiable**, avec un **aperçu en direct**.
- Vos propres documents **Word (.docx)**, texte, **Markdown** et **HTML** sont **adaptés automatiquement** pour chaque profil présent dans la classe liée, dès leur import (ou via le bouton **« Adapter pour les profils »**). Le **contenu reste identique** ; seule la mise en page change : police et interlignage adaptés aux dys, texte jamais justifié, guide de lecture, gros caractères, couleurs sûres pour le daltonisme, contraste élevé, découpage du texte, une section par page, **pictogrammes de consigne** pour les verbes comme *lis*, *entoure*, *calcule* (en 4 langues), étapes avec cases à cocher et zones de réponse agrandies.
- Les versions produites sont enregistrées dans **Documents** et suggérées sur la fiche des élèves concernés.
- Limite : les **PDF ne sont pas adaptés automatiquement**.

### Quiz en direct (« En classe »)

![En classe](docs/screenshots/live.png)

Des quiz interactifs auxquels les élèves répondent depuis leur propre appareil, sans compte ni installation. Voir la section [dédiée](#quiz-en-direct--comment-ça-marche).

| Fonction | Détail |
|---|---|
| Types de questions | Choix multiple, vrai/faux, réponse courte, numérique, sondage, nuage de mots |
| Rythme | Mené par l'enseignant ou à son propre rythme |
| Questions anonymes | Questions des élèves, tickets de sortie |
| Documents | Téléchargement d'un document depuis l'appareil de l'élève |
| Aménagements | Temps majoré pour les élèves concernés |
| Résultats | Transformables en points dans l'encodage |

### Outils de classe

- **Tirage au sort équitable** : chacun passe avant que quelqu'un repasse.
- **Groupes** : aléatoires, hétérogènes ou homogènes (selon les résultats).
- **Minuteur**.

### Planning

![Planning](docs/screenshots/planning.png)

- **Ma journée** : le plan du jour avec les **temps de trajet entre écoles**, selon la circulation habituelle ou les heures de pointe belges.
- **« Je suis à tel endroit à telle heure »** : indiquez où vous êtes et à quelle heure ; iTeach recalcule le trajet qui suit.
- **Calculateur de trajet** : domicile, écoles, visites médicales PSE, sorties scolaires.
- **Sorties scolaires** : heure de départ à prévoir pour arriver à l'heure.
- **Horaire hebdomadaire** et gestion des écoles et lieux (géocodage des adresses).
- **Partage d'horaire** par lien, SMS ou QR code ; l'import demande toujours une confirmation.

Limites : les temps de trajet sont des **estimations** (ils ne tiennent pas compte des incidents ni des travaux). Le géocodage et le calcul d'itinéraire passent par des services en ligne facultatifs ; sans connexion, le reste de l'application fonctionne normalement.

### Dossier pour le remplaçant

- Accessible depuis une carte de la page **Planning**. Notez une fois pour toutes les informations générales (règles de l'école, matériel, contacts), puis, par classe, les routines et les activités de secours.
- En cas d'absence : choisissez la période et les classes, puis imprimez ou enregistrez le dossier : horaire jour par jour (week-ends, congés et jours sans cours ignorés), « Où en est-on ? » (séquence en cours, derniers cours, devoirs à rendre), liste des élèves et plan de classe, au choix.
- Les **aménagements pratiques (PIA) sont désactivés par défaut** : à n'activer que si le remplaçant en a besoin. Seules les mesures concrètes sont imprimées, jamais de diagnostic, de difficultés, de partenaires ni de notes ; une ligne libre qui nomme une pathologie est écartée.
- Pied de page confidentiel : « Document confidentiel — à détruire après usage ».

### Progression (planification annuelle)

![Progression](docs/screenshots/progression.png)

- Séquences par classe et matière : titre, nombre de périodes, attendus du référentiel, date de début éventuelle.
- Répartition automatique sur les **cours réellement disponibles** : votre horaire, les congés officiels de votre Communauté et vos jours sans cours.
- Ligne du temps de l'année, périodes de trop ou encore libres en fin d'année.
- D'après le journal de classe, iTeach indique si vous êtes **en avance ou en retard** (en périodes).
- Import d'une liste collée (« Fractions ; 6 »), copie vers une classe parallèle, export imprimable.

### Sorties scolaires

- Depuis l'agenda, « Gérer la sortie » ouvre un dossier complet : autorisations parentales, coût par élève (total moins subsides, arrondi aux 10 cents) et paiements, élèves participants, accompagnateurs nécessaires selon le taux d'encadrement, check-list de préparation.
- Documents imprimables : **talons-réponses** dans la langue de la famille, **liste du jour** (seul document qui reprend les remarques médicales et le numéro d'urgence), suivi des paiements.
- Rappel des autorisations manquantes dans la semaine qui précède.

### Agenda et calendrier

![Agenda](docs/screenshots/agenda.png)
![Agenda, thème clair](docs/screenshots/agenda-light.png)

- Vue **mois** et vue **semaine** de vos événements (sorties, conseils de classe, réunions de parents, visites médicales…).
- **Congés scolaires officiels** de la FWB, de la Vlaanderen et de l'Ostbelgien pour **2026-2027 et 2027-2028**. Attention : le calendrier de la Communauté germanophone diffère de la réforme appliquée en FWB.
- **Export `.ics`** vers Google Agenda, Outlook ou Apple Calendrier, avec **rappels** ; les jours de congé sont ignorés.
- **Import `.ics`** pour récupérer un agenda existant.

### Temps de travail

- Un **chrono** (préparation, corrections, administratif, réunions, parents, formation, autre) ou l'ajout manuel d'une période, avec classe et note facultatives.
- Le travail **hors des heures de cours** devient visible : soirées (après 20 h), week-ends et congés, face aux cours donnés estimés d'après votre horaire.
- Un **plafond hebdomadaire** facultatif, que vous fixez vous-même : iTeach compare votre semaine à ce repère personnel, avec répartition par jour et historique des 8 dernières semaines.
- Résumé sur le tableau de bord et **export CSV**. Ces données restent sur votre appareil, sauf si vous exportez le fichier vous-même.

### Notifications, rappels et tâches

Une **cloche** regroupe les alertes : **heure de départ** (selon la circulation habituelle), événements proches, **liste de contrôle la veille d'une sortie**, points à encoder, suites à donner aux contacts avec les parents, et **tâches** à échéance ou en retard. Sur ordinateur, iTeach envoie des **notifications système** ; sur mobile, les alertes s'affichent **dans l'application** (et les **alarmes `.ics`** peuvent être utilisées sur téléphone).

### Mode Direction

![Mode Direction](docs/screenshots/direction.png)

Voir la section [Mode Direction](#mode-direction).

### Recherche globale et actions rapides

Appuyez sur **Ctrl+K** (**Cmd+K** sur Mac) ou sur **/**, ou cliquez sur la **barre de recherche** en haut : trouvez en quelques lettres un élève, une classe, une évaluation, un document, une page ou une **action rapide** (nouvelle évaluation, nouvel événement…). Le **tableau de bord** propose lui aussi des **actions rapides** pour les gestes les plus fréquents.

### Annuler une suppression

Après la suppression d'une classe, d'un élève, d'une évaluation, d'un événement, d'un créneau, d'une école ou d'une tâche, un message en bas de l'écran propose **« Annuler »** : l'élément est restauré.

### Version mobile

<img src="docs/screenshots/mobile-dashboard.png" width="260"> <img src="docs/screenshots/mobile-student.png" width="260">

Sur téléphone, une **barre inférieure** donne accès aux 4 entrées principales ; le reste se trouve dans la feuille **« Plus »**. Les zones tactiles sont agrandies et la barre de recherche reste visible en haut de l'écran.

### Accessibilité

Navigation complète au **clavier** (focus toujours visible, lien « Aller au contenu » pour sauter le menu), boutons à icône nommés pour les **lecteurs d'écran**, animations désactivées si le système le demande, **taille du texte** réglable (80 à 150 %).

### Sauvegardes et synchronisation

- **Sauvegarde automatique quotidienne** (7 jours + 4 semaines conservés), chiffrée comme vos données, restaurable en un clic depuis les Paramètres.
- **Plusieurs appareils** (ordinateur) : choisissez un dossier iCloud, OneDrive, Google Drive ou Dropbox. iTeach y dépose une copie **toujours chiffrée** (mot de passe obligatoire) et propose de charger la version plus récente enregistrée sur un autre appareil. En cas de modifications des deux côtés, c'est vous qui choisissez : rien n'est écrasé automatiquement.

### Paramètres

![Paramètres](docs/screenshots/settings.png)

Langue, **thème** (clair, sombre, automatique), groupes d'enseignement et matières, établissements, chiffrement et verrouillage, sauvegardes chiffrées, mises à jour, export et suppression complète de vos données.

### Thème clair, sombre ou automatique, taille du texte

![Tableau de bord, thème clair](docs/screenshots/dashboard-light.png)

Dans **Paramètres › Préférences**, choisissez le thème **clair**, **sombre** ou **automatique** (suit le système). Comparez avec le thème sombre du [tableau de bord](#tableau-de-bord-configurable) ci-dessus.

### Visite guidée

Une **visite guidée** intégrée présente l'application au premier lancement. Vous pouvez l'ignorer à tout moment et la relancer via le bouton **« ? »** ou dans **Paramètres**.

---

## Quiz en direct : comment ça marche

Le quiz est servi **depuis votre appareil** sur le réseau local : il n'y a ni serveur iTeach, ni compte, ni application à installer pour les élèves.

1. **Connectez-vous au même Wi-Fi que vos élèves**, ou activez le **point d'accès (partage de connexion) de votre téléphone ou de votre ordinateur**. iTeach peut afficher un **QR code Wi-Fi** pour que les élèves rejoignent ce point d'accès.
2. Dans **En classe**, préparez ou choisissez un quiz, puis lancez la session.
3. iTeach affiche un **QR code** et une **clé d'accès**.
4. Les élèves **scannent le QR code** avec l'appareil photo de leur téléphone ou tablette (ou saisissent l'adresse et la clé) : la page s'ouvre dans leur navigateur.
5. Vous menez le quiz question par question, ou laissez les élèves avancer à leur rythme.
6. Les résultats s'affichent en direct ; à la fin, vous pouvez les **transformer en points** dans l'encodage.

**Limites à connaître**

- Le trafic local utilise **HTTP**, non chiffré : préférez un réseau de confiance, par exemple votre propre point d'accès.
- Certains Wi-Fi d'école isolent les appareils les uns des autres ; le point d'accès de l'enseignant contourne ce problème.
- Le serveur s'arrête à la fin de la session. Les protections (clé obligatoire, blocage après essais erronés, etc.) sont détaillées dans [SECURITY.md](SECURITY.md).

---

## Mode Direction

Destiné aux directions et aux responsables d'horaires, le mode **Direction** génère des horaires pour **plusieurs établissements** à la fois.

**Génération d'horaires.** Vous décrivez les enseignants, les classes, les locaux et les cours ; iTeach tient compte de contraintes :

- disponibilités des enseignants et charge maximale ;
- locaux spécialisés (laboratoire, gymnase, informatique…) ;
- doubles périodes et cours en co-enseignement ;
- **temps de trajet entre écoles** pour les enseignants itinérants ;
- **mercredi après-midi libre** ;
- réduction des heures creuses.

Un **rapport de conflits** liste ce qui n'a pas pu être placé et pourquoi, afin que vous puissiez ajuster les contraintes ou trancher à la main.

**Envoi aux enseignants par SMS.** Chaque enseignant reçoit son horaire sous forme de **lien**. En l'ouvrant, iTeach s'ouvre (ou s'installe) et **remplit automatiquement son horaire**, après confirmation. Le lien ne contient jamais de données d'élèves. Sur Android, l'ouverture automatique du lien dépend du système ; si elle échoue, copiez le lien et collez-le dans iTeach.

**Vérification d'encadrement d'une activité.** Pour une sortie ou une activité, iTeach vérifie :

- le **ratio élèves/adultes** ;
- les **qualifications requises** (secourisme, brevet de sauveteur…) ;
- les membres du personnel **déjà occupés** à ce moment ;
- et propose des **suggestions** pour compléter l'équipe.

Les ratios proposés sont **indicatifs** : ils sont fixés par chaque pouvoir organisateur et doivent être adaptés à votre règlement.

---

## Sécurité et vie privée

| Domaine | En bref |
|---|---|
| Données | Stockées **uniquement sur votre appareil** : pas de compte, pas de serveur iTeach, pas de télémétrie. |
| Chiffrement | Optionnel et recommandé : mot de passe (Argon2id) et chiffrement authentifié XChaCha20-Poly1305. Sans le mot de passe, les données sont **irrécupérables**. |
| Verrouillage | Écran de verrouillage au démarrage et verrouillage manuel. |
| Sauvegardes | Chiffrées avec le même mot de passe quand le chiffrement est actif. |
| Quiz en direct | Réseau local uniquement, clé d'accès obligatoire, protections contre les essais répétés. |
| Observations, temps de travail, dossier remplaçant | Stockés localement et chiffrés avec le reste de vos données quand le chiffrement est actif. Le temps de travail n'est jamais envoyé ; le dossier remplaçant et la fiche conseil ne sortent de l'appareil que si vous les imprimez ou les enregistrez vous-même. |
| Partage | Les liens d'horaire ne contiennent aucune donnée d'élève ; les paquets avec données d'élèves sont chiffrés. |
| Fiches depuis une photo | Texte lu **sur l'appareil** (moteur Tesseract embarqué) : la photo n'est ni envoyée ni enregistrée. |
| Réunions de parents, DAccE | L'export agenda (`.ics`) ne contient aucun nom d'élève ; la synthèse DAccE ne reprend aucun diagnostic. |
| Services en ligne | Facultatifs (géocodage, itinéraires, vérification des mises à jour) ; ils ne reçoivent jamais de données d'élèves. |

Le détail, les limites connues et la procédure de signalement d'une vulnérabilité se trouvent dans [SECURITY.md](SECURITY.md). Conservez votre mot de passe en lieu sûr et activez le chiffrement du disque de votre appareil.

---

## Mises à jour

Les versions suivent le [versionnage sémantique](https://semver.org/lang/fr/). Le circuit est entièrement automatisé :

1. une version est **étiquetée** (tag `vX.Y.Z`) ;
2. la CI exécute **tous les tests** ; en cas d'échec, rien n'est publié ;
3. la **release** GitHub est créée, avec les installeurs de chaque plateforme et des notes générées depuis l'historique Git ;
4. l'application de bureau **détecte la nouvelle version et se met à jour** depuis l'application.

Sur Android, installez la nouvelle `.apk` depuis la page Releases (elle se met à jour par-dessus la précédente, sans perte de données) ou passez par le Play Store. La mise à jour automatique est téléchargée en HTTPS ; elle ne vérifie pas encore de signature cryptographique supplémentaire (voir [SECURITY.md](SECURITY.md)).

---

## Développement

iTeach est écrit en Rust avec [Dioxus](https://dioxuslabs.com/). La logique métier (`crates/iteach-core`) est indépendante de l'interface (`crates/iteach-app`) et couverte par des tests.

```bash
cargo test -p iteach-core --all-features   # tests de la logique métier
cargo run -p iteach                        # application de bureau

# OCR (« Créer depuis une photo ») : les fichiers de assets/ocr ne sont servis
# que par une compilation Dioxus CLI (`dx build` / `dx serve`), pas par `cargo run`.

# Mobile (depuis crates/iteach-app, avec Dioxus CLI)
dx serve --platform android
dx bundle --release --platform android|ios|desktop
```

Variables d'environnement utiles pour le développement et les démonstrations :

| Variable | Rôle |
|---|---|
| `ITEACH_DEMO=fr\|nl\|de\|en` | Démarre avec les données de démonstration dans la langue choisie |
| `ITEACH_PAGE=<page>` | Ouvre directement une page (`class`, `student`, `encode`, `classes`…) |
| `ITEACH_TODAY=AAAA-MM-JJ` | Simule la date du jour |
| `ITEACH_THEME=light\|dark\|auto` | Force le thème de l'interface (captures d'écran) |
| `ITEACH_DATA_DIR=<dossier>` | Remplace le dossier de données (tests, démo, version portable) |
| `ITEACH_WINDOW_SIZE=400x860` | Taille de la fenêtre (captures du format mobile) |
| `ITEACH_OCR_TEST=<image.jpg>` | Lit directement cette image dans « Créer depuis une photo » (tests de l'OCR) |

Les captures d'écran de cette documentation se régénèrent avec `scripts/screenshots.sh` (macOS ; voir [CONTRIBUTING.md](CONTRIBUTING.md)).

Les contributions sont les bienvenues : lisez [CONTRIBUTING.md](CONTRIBUTING.md) (convention de commits, branches, traductions, publication).

---

## Licence

[MIT](LICENSE) © barracudapps

Composants tiers embarqués : [tesseract.js](https://github.com/naptha/tesseract.js) et les modèles de langue [Tesseract](https://github.com/tesseract-ocr/tessdata_best) (Apache-2.0), dans `crates/iteach-app/assets/ocr` (voir le [README](crates/iteach-app/assets/ocr/README.md) de ce dossier).
