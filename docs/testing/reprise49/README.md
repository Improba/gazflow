# R15 · Reprise après perte du journal local

Dans [le témoin de reprise](../surveillance42/README.md), producteur et
collecteur redémarrent sur le même support. Ici la copie est construite
pendant que le journal GFS2 est ouvert et restaurée dans un répertoire neuf
après suppression du support source du banc. Le repère externe fixe
la dernière sauvegarde validée. La date de première réception et
l'acquittement restent deux informations distinctes.

## Sauvegarder et reprendre

L'outil [journal.py](../../../scripts/reprise49/journal.py) utilise Python
et sa bibliothèque SQLite standard. Il demande le binaire
`gazflow-back` correspondant au format GFS2. Préparer un répertoire
pour le dépôt de copies et un autre pour le repère. Pour couvrir la perte
d'un support, conserver chacun hors du support producteur. Le repère
doit relever d'un stockage de confiance administré indépendamment du
dépôt de copies. Réserver les écritures dans le dépôt et le répertoire
du repère à cet outil. Les deux répertoires ainsi que le parent de la
cible doivent préexister. Choisir une cible neuve dont le nom est réservé
à cette reprise.

```bash
python3 -B scripts/reprise49/journal.py sauvegarder requete.json source.sqlite \
  --binaire /chemin/gazflow-back --depot /copies/gfs2 \
  --repere /controle/gfs2/repere.json --initialiser

python3 -B scripts/reprise49/journal.py sauvegarder requete.json source.sqlite \
  --binaire /chemin/gazflow-back --depot /copies/gfs2 \
  --repere /controle/gfs2/repere.json

python3 -B scripts/reprise49/journal.py reprendre /secours/shift \
  --binaire /chemin/gazflow-back --depot /copies/gfs2 \
  --repere /controle/gfs2/repere.json

/chemin/gazflow-back replay-shift /secours/shift/requete.json /secours/shift/journal.sqlite
```

Utiliser `--initialiser` à la création d'un nouveau repère. Chaque repère
est lié à une requête par ses octets exacts. Si le repère est perdu ou
inaccessible, récupérer sa dernière version depuis son stockage de confiance.
Réinitialiser sur une copie ancienne supprimerait la protection contre
le retour arrière.

La sauvegarde emploie l'API de sauvegarde en ligne de SQLite. La copie
autonome inclut un préfixe de transactions validées, y compris celles
présentes dans le WAL. Elle exclut les écritures non validées. Elle
contient le journal et les octets de la requête. Le moteur relit sur la
copie exactement le nombre d'actions sauvegardées, avec les rapports
hydrauliques déjà enregistrés. La sauvegarde vérifie la continuité avec
le repère précédent par le nombre d'actions et l'empreinte des rapports
du préfixe. Si le nombre est identique, la tête doit aussi être identique.

L'outil synchronise les fichiers et le répertoire du dépôt avant de publier
et de synchroniser atomiquement le repère externe. Si le processus s'arrête
avant la publication, une nouvelle copie peut rester dans le dépôt et
l'ancien repère continue à désigner la seule copie admise. À la restauration,
ce repère désigne la copie par son empreinte et lie aussi la requête, la
suite des événements et la tête GFS2. Une copie absente, altérée ou plus
ancienne déclenche un refus. Le répertoire cible est publié après validation
complète, sans exécuter le suffixe. Exécuter ensuite `replay-shift` pour
demander explicitement la suite. Conserver le dépôt en lecture seule pour les
autres processus. L'outil arrête la copie SQLite après 30 s si elle reste
inachevée et borne la relecture de validation du moteur à 60 s.

La réponse JSON de sauvegarde indique ce qui a été copié. Elle ne modifie
aucun reçu ni acquittement du journal source. La reprise préserve exactement
les reçus jusqu'au repère. Une sauvegarde antérieure ne peut pas garantir les
réceptions ou acquittements ultérieurs. Le banc permet de recalculer la
suite parce que tous les événements simulés et leurs dates figurent déjà dans
la requête copiée.

L'essai utilise un seul hôte, un moteur et un collecteur simulé qui partage
les transactions du producteur. Les chemins séparés simulent la perte du
support source. La réplication multisite, le transfert des rôles entre deux
producteurs, la coupure électrique, la perte du stockage externe et la
livraison à un destinataire réel demandent leurs propres essais. Le repère
doit rester fiable et monotone. Quelqu'un qui peut rétablir simultanément un
ancien repère et son dépôt peut rétablir l'ancien état. Les empreintes
détectent une modification par rapport au repère de confiance.

## Perte du support sur le scénario de trente cycles

Le premier repère couvre 22 actions. La copie a écarté la mise à jour
inachevée d'une session SQLite ouverte. Lors de la sauvegarde suivante, le
moteur a validé deux actions pendant la copie en mode WAL. Le repère couvre
alors 24 actions et désigne 178 023 octets de données, requête comprise.
La douzième réception est enregistrée, avec un acquittement encore
en attente. Son instant initial, 87 067 000 ms UTC, précède de 17 s la
nouvelle tentative de réception prévue par la requête.

Le journal source atteint ensuite 62 actions avant sa suppression. La
restauration à 24 actions retrouve à l'identique les douze premiers reçus
et cet acquittement en attente. Elle restitue donc **38 actions,
18 reçus et 19 acquittements de moins** que le journal juste avant la
perte. Les 19 acquittements comprennent celui qui était en attente au
repère. Le rejeu du suffixe simulé redonne 30 reçus uniques et ordonnés.
Il préserve exactement les douze reçus du repère. Les décisions, mesures,
dates et propositions du suffixe correspondent au témoin. La durée de
calcul intervient dans les empreintes des nouveaux rapports.

Le banc vérifie aussi le refus d'une source ancienne, d'une trajectoire
distincte et plus longue, d'une action altérée après le préfixe et d'un
dépôt dont la copie attendue est absente, ancienne ou modifiée. Une
interruption injectée avant la publication du repère laisse la sauvegarde
précédente restaurable. La nouvelle copie reste en attente jusqu'à une
nouvelle sauvegarde qui publie son repère.

## Durée de reprise

Sur stockage local, dans le conteneur limité à un CPU, le moteur
`gazflow-back` de profil développement (révision `1c341f2`) a donné ces médianes sur cinq
passages après un premier passage. La restauration inclut la copie,
ses vérifications et la synchronisation. La lecture et le rejeu sont
mesurés du lancement du moteur à sa sortie JSON.

| Travail | Durée médiane |
|---|---:|
| Restaurer et valider le repère à 24 actions | 29,4 ms |
| Relire les 24 actions sauvegardées | 22,5 ms |
| Relire le préfixe et exécuter les 38 actions suivantes | 289,9 ms |

Une variante ajoute deux heures simulées après la première réception du
cycle 11. Le rejeu restitue les 30 reçus, et aucun des 18 reçus arrivés
après cette pause ne contient de proposition de débit. Sur un passage,
la restauration et sa validation prennent 65,5 ms depuis la commande
Python, et la continuation du rejeu 162,1 ms depuis la commande moteur.
Cette mesure porte sur les mêmes trente cycles, avec les traitements
retardés. Elle ne modélise pas deux heures de cycles accumulés.

[Mesures et compteurs](resultats.json).

## Refaire l'essai

Depuis la racine du dépôt, après la [préparation de Docker](../../quickstart.md),
choisir un dossier de sortie neuf. Le générateur et le moteur peuvent être
compilés dans le conteneur.

```bash
sortie=$(mktemp -d)
docker compose run --rm --no-deps -T -v "$sortie:/out" back sh -ec '
  cargo build --locked -p gazflow-server --bin gazflow-back
  cargo build --locked -p gazflow-study --example surveillance42
  target/debug/examples/surveillance42 backup > /out/backup.json
  python3 -B ../scripts/reprise49/verifier.py \
    target/debug/gazflow-back /out/backup.json /out/essai > /out/resultats.json
'
```
