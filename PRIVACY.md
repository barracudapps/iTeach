# Politique de confidentialité — iTeach

*Dernière mise à jour : 1er décembre 2026*

[Français](#français) · [Nederlands](#nederlands) · [Deutsch](#deutsch) · [English](#english)

## Français

iTeach est une application destinée aux enseignants. Elle est conçue pour fonctionner **sans compte et sans serveur** : vos données restent sur votre appareil.

**Données traitées et lieu de stockage**
- Les données que vous encodez (classes, élèves, points, présences, documents, plannings, PIA…) sont enregistrées **uniquement sur votre appareil**, dans le dossier de l'application. Vous pouvez les protéger par un mot de passe : elles sont alors chiffrées (Argon2id + XChaCha20-Poly1305).
- L'éditeur d'iTeach **ne reçoit aucune de ces données**. Il n'y a ni compte, ni publicité, ni outil de mesure d'audience, ni pisteur.

**Données envoyées à des services tiers (uniquement si vous utilisez la fonction)**
- **Calcul des trajets** : l'adresse saisie et, si vous l'autorisez, la position de l'appareil sont envoyées à OpenStreetMap (Nominatim pour retrouver une adresse, OSRM pour l'itinéraire), via une connexion chiffrée, pour calculer un temps de trajet. Ces données ne sont pas conservées par iTeach. La permission de localisation est facultative : sans elle, vous pouvez saisir une adresse.
- **Mises à jour** (versions de bureau) : l'application interroge GitHub pour savoir si une nouvelle version existe ; aucune donnée personnelle n'est transmise.

**Photos de fiches (« Créer depuis une photo »)**
- Le texte d'une photo est lu **sur l'appareil**, par un moteur de reconnaissance embarqué dans l'application. La photo n'est **ni envoyée sur Internet ni enregistrée** ; seules les questions que vous choisissez de garder sont enregistrées dans vos données. L'accès aux photos passe par le sélecteur du système et se limite à l'image que vous choisissez.

**Partage à votre initiative**
- Les quiz en direct, l'échange de points et les fichiers de collaboration circulent sur votre réseau local ou dans des fichiers que **vous** choisissez d'envoyer. Les fichiers contenant des données d'élèves sont toujours chiffrés par mot de passe.
- La synchronisation facultative entre vos appareils dépose une copie **chiffrée** dans le dossier que vous choisissez (iCloud, OneDrive…) : seul votre mot de passe permet de la lire.

**Vos droits (RGPD)**
L'enseignant reste responsable du traitement des données de ses élèves au sein de son établissement. Comme rien n'est stocké chez l'éditeur, l'accès, la rectification et l'effacement se font directement dans l'application (ou en la désinstallant, ce qui supprime ses données locales).

**Enfants**
iTeach s'adresse aux enseignants adultes. Les élèves ne créent pas de compte ; lors d'un quiz, ils répondent depuis un navigateur sur le réseau local de la classe.

**Contact** : via la page du projet, <https://github.com/barracudapps/iTeach/issues>, ou l'adresse de contact indiquée sur la fiche Google Play.

## Nederlands

iTeach is een app voor leerkrachten die werkt **zonder account en zonder server**: je gegevens blijven op je toestel, optioneel versleuteld met een wachtwoord. De uitgever ontvangt geen gegevens; er zijn geen advertenties en geen trackers. Alleen als je reistijden berekent, worden het ingevoerde adres en (met je toestemming) de locatie van het toestel via een versleutelde verbinding naar OpenStreetMap (Nominatim, OSRM) gestuurd, zonder bewaring door iTeach. Bestanden met leerlingengegevens die je deelt, zijn altijd versleuteld. Foto's van werkbladen worden op het toestel zelf gelezen en worden niet verzonden of bewaard. De leerkracht blijft verantwoordelijk voor de verwerking van de gegevens van zijn of haar leerlingen; inzage, verbetering en verwijdering gebeuren rechtstreeks in de app.

## Deutsch

iTeach ist eine App für Lehrkräfte, die **ohne Konto und ohne Server** funktioniert: Ihre Daten bleiben auf Ihrem Gerät, optional mit einem Passwort verschlüsselt. Der Herausgeber erhält keine Daten; es gibt keine Werbung und keine Tracker. Nur wenn Sie Fahrzeiten berechnen, werden die eingegebene Adresse und (mit Ihrer Zustimmung) der Gerätestandort über eine verschlüsselte Verbindung an OpenStreetMap (Nominatim, OSRM) gesendet, ohne Speicherung durch iTeach. Geteilte Dateien mit Schülerdaten sind immer verschlüsselt. Fotos von Arbeitsblättern werden auf dem Gerät gelesen und weder gesendet noch gespeichert. Die Lehrkraft bleibt für die Verarbeitung der Daten ihrer Schüler verantwortlich; Auskunft, Berichtigung und Löschung erfolgen direkt in der App.

## English

iTeach is an app for teachers that works **without an account and without a server**: your data stays on your device, optionally encrypted with a password. The publisher receives no data; there are no ads and no trackers. Only when you calculate travel times are the address you enter and (with your permission) the device location sent over an encrypted connection to OpenStreetMap (Nominatim, OSRM), without being kept by iTeach. Shared files containing pupil data are always encrypted. Photos of worksheets are read on the device and are neither sent nor stored. Teachers remain responsible for processing their pupils' data; access, correction and deletion happen directly in the app.
