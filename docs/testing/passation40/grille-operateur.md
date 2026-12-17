# Préparer et observer la passation GasLib-40

Remettre seulement la fiche ingénieur et les pièces de son dossier. Cette grille, le fichier de transcription et le lecteur restent chez l’opérateur. Attribuer un code d’essai au moment de la séance. Utiliser une personne qui n’a participé ni à la préparation de cette étude ni à ses essais automatiques. Relever son expérience des études de réseau sous une forme non nominative.

## Dossier et environnement

1. Utiliser une instance source et une instance cible locale isolées, au même SHA de livraison. Avant la séance, vérifier sur la cible que le catalogue nécessaire est disponible et que les identifiants des trois exécutions sources sont absents. Préparer un profil de navigateur neuf et un accès Édition pour l’instance cible en mode protégé. Consigner côté opérateur le SHA des deux installations, l’empreinte du binaire, la révision du réseau, l’état initial de la base et la version du navigateur, sans exposer de secret.
2. Prendre trois ZIP du **même** paquet de consignes et de la **même** campagne de livraison. Remettre les consignes, les trois ZIP nommés par variante et le rapport de remise correspondant. Donner les liens d’accès à l’installation et la fiche seule comme déroulé. Conserver les résultats détaillés de référence et les traces du service hors du dossier participant. Le rapport fourni contient les références de l’étude. Exiger une vérification sur le rejeu, même si certains chiffres figurent déjà dans ce rapport.
3. Préparer un ZIP supplémentaire à partir d’une copie du nominal. Depuis la racine du dépôt, exécuter `python3 -B scripts/passation40/alterer.py nominal.zip supplement.zip`. Le script réduit la durée d’une seconde dans `scenario.json` et conserve le manifeste d’origine. Il exige un fichier de destination neuf. Conserver le ZIP intact. Présenter cette copie en fin de séance et relever la réponse du service. Le contrôle porte sur l’intégrité d’un composant, y compris si le ZIP peut être ouvert comme fichier. Un ZIP tronqué relève d’un contrôle distinct.
4. Si la révision retenue fournit un dossier d’une interruption réelle du banc, ou un témoin dédié déjà vérifié, le faire lire à la suite et observer le dernier pas accepté, le dernier état publié ou leur absence, l’identifiant et le motif. Garder ce résultat distinct des trois variantes du 40 et du refus d’intégrité. Sans pièce reproductible, marquer cette observation « à faire ».

## Observables à noter au fil de l’essai

| Observable | Attendu ou pièce à recueillir |
|---|---|
| Retrouver la provenance | Trois variantes reconnues sur une révision unique. Empreinte complète des consignes. Identifiants sources recoupés avec les archives. La perte d’injection ou d’ouvrage ressort de la consigne effectivement portée par l’archive. Sur le pilote v1, l’injection de `source_2` est nulle dès le départ de l’indisponibilité. Pour une autre campagne, relever la modification attestée dans ses propres pièces. |
| Rejouer sur une installation distincte | Trois nouveaux identifiants, stock et résumé comparés aux résultats d’origine et pièces de reprise rapprochées de leurs consignes. À la réouverture, l’adresse ou la recherche en Archives retrouve l’exécution qui vient d’être produite. Capturer l’élément visible qui relie le rejeu aux consignes. |
| Comparer à calendrier fixé | Calendriers d’intégration et de publication vérifiés séparément dans les pièces techniques. À l’écran, même nœud et axes de comparaison, nombre de points en commun, écart et heure rapportés. Le rapport exporté désigne les bons résultats. Si les calendriers diffèrent, le relever et limiter le commentaire aux instants comparables. |
| Identifier un extremum | Minimum de la pression nodale sur les pas acceptés, localisation, instant et couverture. Si un pas du minimum est absent de la sortie publiée, conserver l’extremum du résumé et signaler le détail manquant. Consigner la voie utilisée pour retrouver le nœud et l’instant. |
| Interpréter le service et l’état | Le stock final est qualifié selon le temps effectivement atteint. Le débit demandé, les soutirages reconstruits aux instants contrôlés et une éventuelle masse livrée désignent des observables distinctes. Les observations publiques éventuelles ne mesurent pas la dynamique locale de ce réseau. Un calcul terminé ne suffit pas à vérifier marges, environnement machine et couverture. |
| Refuser un dossier altéré | Refus associé au ZIP supplémentaire, message copié, aucune valeur issue de la précédente exécution attribuée à ce ZIP. Observer si la version intègre un lien périmé ou un résultat résiduel. Distinguer une tentative empêchée par les droits et un refus effectif par contrôle d’intégrité. |
| Lire une interruption | Quand un dossier est disponible, taille de la couverture, heure du dernier pas, issue et motif concordants avec le dossier. En cas d’absence d’état, aucune pression ou stock chiffrés. |

Pour chaque ligne, relever le chemin réellement emprunté, le temps actif et le temps d’attente, les aides demandées, la difficulté décrite et la preuve observable. Indiquer « réalisé seul », « réalisé avec aide », « bloqué » ou « à faire ». Un refus d’intégrité attendu et correctement identifié satisfait son propre observable. Un désaccord numérique, une aide fournie et une absence de pièce se consignent séparément. N’interrompre l’essai que pour éviter une action hors de l’installation ou une perte du dossier. Noter toute aide éventuelle et reprendre la séance sans reformuler la réponse du participant.

## Pièces et conditions de livraison

Reprendre le [protocole de chronométrage](../temps-etude-f1.md) et le [guide des études](../etude-b14.md). Produire le rapport F1 et le contrôle de [la station et des sorties](../../science/validation/transient/b14/station40.md) avec les ZIP et les exports de la même campagne. Le lecteur de passation exige les trois séries de 288 instants du 40 et le contrôle associé. Les refus sur les autres réseaux restent inscrits dans la recette globale.

Conserver séparément le rapprochement des bilans, la trace du refus d’une pièce altérée et les empreintes des exécutables. Une passation isolée ne mesure ni les délais sous charge ni la validité physique sur le terrain.

## Rapprochement numérique facultatif

Transcrire uniquement les champs objectifs dans une copie de `reponses-vierges.csv`. Les valeurs numériques peuvent garder une virgule décimale. Dans `rejeux`, placer les exports JSON de cette séance, téléchargés sur le serveur, sous `nominal.json`, `pointe.json` et `indisponibilite.json`. Le fichier remis par le participant peut rester sur papier. Le script ne lit ni avis ni identité et ne cote pas son comportement.

Depuis la racine du dépôt, indiquer dans `DOSSIER` le répertoire de la séance et dans `REVISION` le SHA Git complet attendu sur les deux installations.

```sh
python3 -B scripts/passation40/verifier.py \
  --revision "$REVISION" --consignes "$DOSSIER/journees.b14" \
  --rapport "$DOSSIER/rapport-f1.json" --controle "$DOSSIER/controle40.json" \
  --archives "$DOSSIER/archives" --rejeux "$DOSSIER/rejeux" "$DOSSIER/reponses.csv"
```

Omettre `--revision` réserve l’essai à une répétition sur un moteur sans SHA dans les dossiers. Les temps et comptes sont exacts. Le lecteur accepte un arrondi au millième de kg ou de Pa. Inscrire le nombre de pas entièrement couverts pour la pression minimale. Les valeurs absentes sont notées « indisponible ».

Le lecteur rapproche les empreintes des consignes, des ZIP et des résultats d’origine. Pour vérifier le binaire et les autres dépendances, conserver l’audit de livraison qui les a réellement mesurés. Les nouveaux exports servent à confronter le calendrier, le statut, le résumé et les valeurs détaillées des rejeux à l’original. Les preuves d’ouverture humaine, de refus et de compréhension restent dans la grille. Les résultats du lecteur distinguent concordance (0), valeurs en écart (1) et pièces ou réponses incomplètes ou incohérentes (2).

## Conserver le rapport produit sur un service vierge

Au début de la recette navigateur de ce comparatif, utiliser le service cible jetable avec un catalogue des résultats vide. Avec les variables habituelles décrites dans le [guide des études](../etude-b14.md), renseigner aussi le troisième ZIP transmis et un répertoire de sortie neuf.

```sh
GAZFLOW_PASSATION40_OUTAGE_ZIP="$DOSSIER/indisponibilite.zip" \
GAZFLOW_PASSATION40_EVIDENCE="$DOSSIER/reprise-verifiee" \
node scripts/test-passation40-browser.cjs
```

Le navigateur rejoue les trois transferts sur la même installation, enregistre le rapport comparatif réellement téléchargé depuis les rejeux nominal et pointe, puis rouvre l’indisponibilité. Il conserve les trois ZIP et exports JSON de la cible. `reprise.json` atteste les identifiants observés dans les catalogues initial et final et relie chaque pièce à son empreinte. Les exports de rejeu portent l’identifiant local `replay-network-…`. Le rapprochement utilise la révision du réseau.

```sh
python3 -B scripts/passation40/rapport_reprise.py \
  --revision "$REVISION" --consignes "$DOSSIER/journees.b14" \
  --rapport "$DOSSIER/rapport-f1.json" --controle "$DOSSIER/controle40.json" \
  --archives "$DOSSIER/archives" --rejeux "$DOSSIER/reprise-verifiee"
```

Le lecteur exige le fichier `comparatif.json` produit par l’interface et les trois paires d’archives et de résultats de la cible. Il recoupe les composants de chaque ZIP avec ceux des transferts, compare projections et bilans aux résultats conservés et vérifie l’écart signé à `sink_12`, son instant et le nombre de points communs. Omettre `--revision` uniquement pour un pilote dont les ZIP d’origine indiquent que la révision Git est absente. La lecture établit la concordance des pièces et des résultats sur ce périmètre. La mesure du binaire en cours d’exécution et la séance avec l’ingénieur suivent leurs contrôles dédiés.
