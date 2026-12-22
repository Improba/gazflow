# R14 et R15 · Basculement d'un journal GFS2

L'essai [de reprise 49](../reprise49/README.md) restaurait les 24 actions
présentes dans la copie puis recalculait les 38 suivantes à partir du programme
simulé. Ici le secours retrouve les 62 actions validées et relit les rapports
enregistrés par le producteur. La tête du journal, les 30 reçus dans l'ordre,
leurs dates d'origine et les acquittements sont comparés au témoin avant perte.

## Banc et critères

Le scénario `backup` de [surveillance42](../surveillance42/README.md) contient
30 cycles simulés. Le producteur prend sa requête dans une source d'entrées
distincte. Pour le secours, quatre ensembles de fichiers sont nécessaires.

| Ensemble | Contenu |
|---|---|
| Entrées | Requête `gazflow-shift/v1` issue du générateur de la trajectoire, archive et actions incluses |
| Dépôt | Copie SQLite autonome à 24 actions, avec un reçu en attente d'acquittement |
| Transfert | Fragment SQLite des 38 événements validés après le repère, avec leurs rapports avant perte |
| Contrôle | Repère de sauvegarde et marque de fin qui lie le repère, le fragment, le nombre d'actions et la tête à 62 actions |

Le dépôt contient uniquement la base SQLite. Après suppression du répertoire
du producteur, le secours démarre dans un nouveau conteneur sans réseau. Il
monte les quatre ensembles en lecture seule et écrit dans une cible vide.
Un troisième conteneur redémarre avec la seule cible publiée. Les sorties de
référence du producteur sont réservées au dernier conteneur, chargé de la
comparaison.

Le secours doit refuser la publication de la cible si une entrée, le fragment
ou la marque manque ou diverge. Le banc retire également une ligne au milieu
du fragment, tronque la fin et permute deux rapports. Dans ces essais, il
recalcule l'empreinte du fragment afin d'éprouver les contrôles de séquence,
de nombre d'actions et la relecture du moteur. Une marque de fin ancienne,
une tête incohérente et une cible déjà publiée sont aussi refusées.

## Sauvegarder, transférer, basculer

Utiliser le [script bascule.py](../../../scripts/reprise50/bascule.py) et un
binaire `gazflow-back` compatible GFS2. Les répertoires de sauvegarde, de
transfert, de contrôle et le parent de la cible préexistent. Sur une installation,
les fichiers d'entrées, de sauvegarde, de transfert et de contrôle doivent
survivre à la perte du support primaire. Le stockage de confiance doit vérifier
la fraîcheur du repère et de la marque.

```bash
outil=scripts/reprise50/bascule.py
python3 -B "$outil" sauvegarder /source/requete.json /source/journal.sqlite \
  --binaire /outil/gazflow-back --depot /depot --controle /controle
python3 -B "$outil" exporter /source/requete.json /source/journal.sqlite \
  --binaire /outil/gazflow-back --suite /suite --controle /controle
python3 -B "$outil" basculer /entrees/requete.json /secours/releve \
  --binaire /outil/gazflow-back --depot /depot --suite /suite --controle /controle
/outil/gazflow-back replay-shift /secours/releve/requete.json /secours/releve/journal.sqlite
```

Le transfert porte sur une requête complète. Il refuse de publier la marque
tant que des actions restent à valider sur le primaire. L'outil publie le repère
et la marque après synchronisation des données correspondantes. Le secours
vérifie l'identité des octets de la requête, la copie et le fragment. Il
intègre les lignes dans une transaction temporaire, puis le moteur reconstruit
et valide l'ensemble jusqu'à la tête annoncée. La cible est publiée par
renommage après cette validation. Une interruption avant le renommage laisse
la cible absente et permet de relancer la commande après récupération des
fichiers nécessaires.

La [suite avec quatre arrêts en cours d’export](interruption.md) distingue
le moment où le fragment devient visible et celui où la relève est possible.

## Résultats

| Mesure | Résultat |
|---|---:|
| Actions au repère / actions transférées | 24 / 38 |
| Reçus identiques et dans le même ordre après redémarrage | 30 / 30 |
| Actions perdues sur la série transférée | 0 / 62 |
| Acquittements en attente après redémarrage | 0 |
| Premières réceptions d'alerte sur les quatre épisodes | 67 s, 67 s, 67 s, absente |
| Minutes de fausse alerte hors épisode | 0 / 17 |
| Minutes indéterminées | 16 / 30 |

L'horloge simulée mesure les délais d'alerte depuis la fin de la première
minute touchée. La date de première réception du douzième reçu est conservée
malgré l'acquittement encore en attente au repère. La relecture retrouve sa
date exacte et les 30 reçus du journal complet, empreintes comprises.

Sur stockage local, avec le moteur de profil développement incluant
`nlp-ipopt` et un quota Docker de deux CPU sans affinité, le basculement dure
**98,9 ms** en médiane sur cinq passages après un premier passage. La commande
inclut la copie des fichiers, l'intégration, la validation par le moteur et
la synchronisation de la cible. Le redémarrage du moteur dans le troisième
conteneur relit les 62 actions en **54,5 ms**. Ces chronomètres couvrent les
processus depuis leur lancement dans le conteneur jusqu'à la sortie JSON.

[Mesures et refus observés](resultats.json).

## Portée

La source d'entrées est indépendante du journal et du dépôt. Le format GFS2
lie toutefois le journal aux octets de la requête complète. Le programme
simulé est donc disponible dès le premier cycle. Le fragment contient les
rapports du producteur et doit être exporté avant sa disparition. Un événement
validé sans transfert reste hors du périmètre récupérable. Une exportation
partielle entraîne un refus, y compris si le programme simulé permettrait de
recalculer des résultats approchants. Les réceptions de R14 sont datées par
l'horloge simulée et ne mesurent pas la latence du basculement.

Le banc utilise un hôte et des montages séparés. Une qualification multisite
demanderait des sites et domaines de panne indépendants, une règle
d'acquittement liée à la persistance distante, la preuve d'une source de
mesures réellement indépendante et un mécanisme empêchant deux producteurs
d'être actifs simultanément. Elle devrait mesurer l'effet des partitions,
retards, pertes du stockage de contrôle et retours du primaire avec un
collecteur tiers et des horloges distinctes.

## Refaire l'essai

Depuis la racine du dépôt, après la [préparation de Docker](../../quickstart.md),
générer le scénario et compiler le moteur en profil de développement dans le
conteneur. La [recette](../../../scripts/reprise50/recette.sh) détruit
uniquement le sous-répertoire primaire qu'elle vient de créer. Elle affiche le
chemin de sortie et écrit `audit/resultats.json`.

```bash
binaires=$(mktemp -d)
docker compose -p gazsim build back
docker compose -p gazsim run --rm --no-deps -T -v "$binaires:/out" back sh -ec '
  cargo build --locked -p gazflow-server --features nlp-ipopt --bin gazflow-back
  cargo build --locked -p gazflow-study --example surveillance42
  cp target/debug/gazflow-back /out/gazflow-back
  target/debug/examples/surveillance42 backup > /out/backup.json
'
bash scripts/reprise50/recette.sh "$binaires/gazflow-back" "$binaires/backup.json"
```
