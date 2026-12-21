# Une alerte a-t-elle été reçue à temps ?

Le [premier essai](../surveillance40.md) perdait le collecteur lors d’un
redémarrage complet. À présent le moteur de calcul peut sortir après la
réception, puis reprendre avant l’acquittement. Deux questions restent
distinctes. La réception peut être tardive malgré un journal complet. Et même
reçue à temps, une alerte peut provenir des instruments.

[Critères avant essai](protocole.md) · [Notation par scénario](resultats.json) · [Méthode de calcul](../../science/model/12-offline-estimation.md#vérifier-une-livraison-avec-un-volume-tampon)

## Refaire les essais

Depuis la racine du dépôt, après la [préparation de Docker](../../quickstart.md),
choisir un **nouveau dossier vide** pour chaque campagne. Le script crée
le sous-dossier `essai` et compare les résultats à la référence.

```bash
sortie=$(mktemp -d)
docker compose run --rm --no-deps -T -v "$sortie:/out" back sh ../docs/testing/surveillance42/rejouer.sh /out/essai
echo "$sortie/essai"
```

Dans **Transitoire**, utiliser **Lire les résultats** pour ouvrir d’abord
`backup-prefix.json`, puis `backup-out.json`. Le premier montre les douze
premières réceptions et un acquittement en attente. Le second permet de
vérifier les délais et la zone désignée. **Points à examiner uniquement**
inclut les indisponibilités et les réductions de service. Les minutes en
alerte ne sont pas un nombre de pertes. Seul le JSON de résultat produit
par la commande est destiné à cette vue. Garder la base SQLite sur disque.

![Détail des alertes, des délais et des propositions](../../assets/surveillance.png)

## Ce que le moteur conserve

```text
gazflow-back replay-shift requete.json journal.sqlite 24 > partiel.json
gazflow-back replay-shift requete.json journal.sqlite > complet.json
```

Le [générateur](../../../back/crates/gazflow-study/examples/surveillance42.rs)
produit une requête `gazflow-shift/v1` avec une archive D01 synthétique,
une première clôture UTC en millisecondes et trois types d’action. `tick`
traite une minute, `receive` enregistre la première réception sans acquitter
et `publish` livre puis acquitte le premier message de la file. Le dernier
argument désigne le nombre total d’actions à atteindre depuis le début.
Omettre cette valeur pour finir. Le moteur accepte 16 Mio et 6 000 actions
au maximum. Il refuse le mode protégé et les fichiers existants étrangers au
journal. La commande fonctionne hors ligne avec un fichier local de confiance.

Une [transaction SQLite](../../../back/crates/gazflow-server/src/shift.rs)
par action valide le rapport éventuel et met à jour la tête du journal.
À la reprise, le moteur relit les événements depuis le début, vérifie
l’identité des octets de la requête, la séquence et les empreintes des
résultats. Les cycles hydrauliques validés sont relus. Les observations,
le détecteur et les reçus sont reconstruits sans nouveau calcul hydraulique
du passé. La relecture et la mémoire employée croissent avec l’historique.
Les coûts de calcul dans les rapports peuvent changer entre deux journaux
neufs. Les empreintes ne constituent ni une signature ni une protection
contre la restauration intégrale d’une ancienne copie.

Les [tests](../../../back/crates/gazflow-server/tests/replay_shift.rs)
couvrent des processus successifs, une transaction abandonnée, une archive
différente et un journal tronqué ou modifié. Les deux rôles partagent un
disque. Une coupure électrique, la perte du disque et le basculement entre
deux sites indépendants restent hors essai.

## Résultats

Les sept redémarrages restituent exactement les douze premiers reçus.
La répétition de la minute 11 conserve le premier délai de 7 s. Les plans
des minutes 1 et 2 ont expiré et ne contiennent aucun soutirage proposé.
L’[audit](audit.py) compare aussi les reçus de la troisième ouverture à ceux
de la deuxième et vérifie le nombre d’actions déjà relues.

| Scénario | Pertes repérées | Réception par événement (s) | Minutes de fausse alerte | Minutes indéterminées |
|---|---:|---|---:|---:|
| `base`, compteur tiers | 2/4 | 67, 67, absente, absente | 0/17 | 20/30 |
| `backup`, stocks redondants | 3/4 | 67, 67, 67, absente | 0/17 | 16/30 |
| `counter`, trois compteurs | 1/2 | 127, absente | 2/14 | 11/20 |
| `buffer`, bilan de réception | 2/2 | 127, 67 | 0/14 | 11/20 |
| `late`, consommation en retard | 1/2 | 127, absente | 0/14 | 13/20 |
| `missing`, stock absent | 1/2 | 127, absente | 0/14 | 13/20 |
| `common`, biais partagé | 2/2 | 127, 67 | 2/14 | 8/20 |

Le délai part de la **fin de la première minute touchée**. Depuis le début
de cette minute, 67 et 127 s deviennent 127 et 187 s. Le premier épisode
de vingt minutes est détecté à la deuxième clôture touchée. La réception
attend le retour du destinataire après la troisième clôture. L’objectif
de 120 s est donc dépassé sur cet épisode malgré la détection. La simulation
ne mesure pas le délai d’un réseau de télécommunications réel.

Sur trente minutes, les pertes occupent les minutes 2 à 4, 10 à 12,
14 à 16 et 23 à 26 incluses. Le stock de secours lève l’ambiguïté du
premier épisode et rend le troisième observable. La panne de calcul du
dernier interrompt toujours la confirmation. Le gain vient de l’information
supplémentaire, sans modification de seuil.

Sur vingt minutes, les pertes couvrent 1 à 3 et 6 à 8. Le contrôle
par un volume récepteur permet de suppléer l’absence du troisième compteur
à 6, 7 et 8. Un seul retard de 1 ms au-delà de la clôture de la mesure de
consommation à 7, ou l’absence de stock à 6, suffit à perdre le second épisode.
Le biais commun de −0,9 kg/s aux minutes 16 à 18 atteint aussi la consommation
dans `common` et ramène deux minutes de fausse alerte. Ces scénarios construits
à partir des mêmes observations n’estiment pas une probabilité de détection
sur réseau réel.

## Coût du redémarrage

Avec `backup.json`, dans le conteneur de validation limité à deux CPU,
en profil de développement, cinq passages après un passage de chauffe donnent
les médianes suivantes. Le banc mesure la durée du processus, du lancement
à la sortie JSON, sur stockage temporaire local. Le générateur et l’analyse
du JSON sont hors chronomètre.

| Travail du processus | Durée médiane |
|---|---:|
| Calculer les 30 cycles et écrire un journal neuf | 503 ms |
| Relire 12 cycles puis en calculer 18 | 330 ms |
| Restituer les 30 cycles déjà validés | 66 ms |

Le journal final occupe 233 472 octets. Le [chronomètre](chrono.py)
compare les décisions d’une exécution neuve et d’une reprise. Les empreintes
incluant les temps machine ne sont comparées qu’au sein d’un même journal.
Depuis `back` dans le conteneur, après le script de reproduction, exécuter
`python3 -B ../docs/testing/surveillance42/chrono.py target/debug/gazflow-back /out/essai/backup.json`.
Un journal long et un stockage distant demandent une autre mesure.
