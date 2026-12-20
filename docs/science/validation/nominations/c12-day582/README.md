# C12 · Journée avec compression sur GasLib-582

Le [point stationnaire à soutirages publics](../c12-582/README.md) fournit le
départ des deux essais. Le [protocole](protocol.json) a été gelé avant les
calculs sous l’empreinte SHA-256
`99689b3e6a4432773c1e8bba62822629ca3cc74f29a50a4b33780e2a8e8a71ee`.
L’[exemple Rust](../../../../../back/crates/gazflow-io/examples/c12_day_582.rs)
utilise le même protocole avec et sans la [correction du contrôle
d’équilibre initial](../../transient/b14/equilibre-initial.md). Il émet une
ligne JSON pour le départ, chaque pas accepté et la fin ou l’interruption.

## Conditions et portée

- Les XML GasLib v2 et la nomination `cold_3104` sont ceux du banc
  [stationnaire](../c12-582/README.md#reproduction-et-provenance). Les débits
  publics, convertis avec 0,82 kg/m³, totalisent 381,40867278 kg/s soutirés.
  L’état initial fourni est calculé. Aucune télémesure ne l’atteste.
- Les commandes d’étude maintiennent la station 5 en compression à 64 kg/s
  en entrée, avec `config_2`, `compressor_1`, ambiance de 288,15 K et
  régulateur 21 à 48 bar absolus. La source 28 est à 83,9 bar absolus.
  Son débit couvre le combustible au départ puis compense aussi la variation
  de stock. Sa nomination de débit n’est donc pas imposée strictement.
- Le vérificateur NoVa reprend les 582 nœuds, 609 arcs et 160 frontières.
  Le calcul transitoire porte sur 568 nœuds, 586 arcs et 278 conduites.
  Les six îlots sans stock, dont `sink_21` à débit nul, gardent l’équilibre
  analytique de C07 à 5 MPa. Le contrôle indépendant les réintroduit à chaque
  pas pour vérifier les bornes, y compris les ports des équipements fermés.
- Les deux modèles utilisent Gaz H isotherme à 288,15 K, GERG-2008 direct,
  Colebrook-White, une cellule par conduite et aucun terme convectif. Le
  stationnaire évalue la masse volumique à la pression moyenne de cellule.
  Le transitoire utilise la moyenne des densités aux deux extrémités. Le
  bilan de journée compare le stock final au stock **initial transitoire**.
  L’écart entre les deux définitions au départ n’est ni une livraison ni
  une consommation de gaz.

## Essais et refus

Le premier essai maintient toutes les commandes et les soutirages. Toute
dérive dépassant 1 Pa ou 10⁻⁶ kg/s sur les nœuds et arcs en service, y
compris les deux débits de conduite, invalide ce témoin. Le système
transitoire sans dérivées doit reconnaître l’équilibre initial avec ses
tolérances habituelles de 10⁻⁸ sur les résidus normalisés et les écarts
relatifs de pression et de densité, et 10⁻¹² sur le bilan relatif de masse.

Le second essai requiert un maintien accepté. Sa modulation est synthétique.
Les écarts de soutirage en kg/s suivent les segments linéaires ci-dessous.
Les autres valeurs restent celles du maintien. Le débit total à chaque
instant et la masse journalière de chaque client sont conservés.

| Heure | 0 | 3 | 6 | 9 | 12 | 24 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `sink_122` | 0 | +1 | 0 | −1 | 0 | 0 |
| `sink_109` | 0 | −1 | 0 | +1 | 0 | 0 |

Les deux modalités utilisent Euler implicite, 288 pas de 300 s, sans
adaptation ni réduction. Les six nœuds horaires sont explicites, y compris
les deux extrema. Le [contrôle Python](audit_day.py) refuse un pas absent,
décalé, dupliqué ou incomplet. Les 24 fins d’heure figurent dans les
échantillons. Les extrema de réponse concernent les pas observés. Aucun
contrôle continu entre les pas ni étude de convergence du maillage n’est
revendiqué.

Le contrôle reprend les lecteurs XML de C07 et les vérifications C12.
Il confronte le calendrier et les injections aux commandes prévues, puis
vérifie les pressions, bornes de débit, sens, équipements, puissance,
vitesse, débit en sortie de station et combustible. Il recalcule chaque
bilan nodal et chaque accumulation de cellule à partir des deux débits,
des densités et de la géométrie XML. Il utilise les densités du moteur.
Il ne recalcule ni les propriétés GERG ni la caractéristique complète
des machines ni la quantité de mouvement.

Les intégrales utilisent le débit en fin de pas multiplié par 300 s. Le
défaut externe vaut les entrées moins les livraisons, le combustible et la
variation de stock. Les limites absolues sont de 10⁻⁷ kg pour le défaut
cumulé final du moteur, 10⁻⁴ kg pour le bilan externe ainsi que la livraison
journalière et 1 kg pour la variation terminale de stock. Les bilans locaux
sont contrôlés à 10⁻⁶ kg/s. Sept altérations du premier échantillon évaluent
la capacité de détection sur les débits, la livraison, le combustible, la
vitesse, la pression, la densité et le stock publié.

## Nouvelle comparaison après raffinement de la densité

Le [raffinement de l’inversion GERG](../../../model/01-gas.md) emploie la
pression recalculée et la dérivée analytique déjà disponibles. Le même
[protocole](protocol.json) et le même départ stationnaire fourni servent aux
quatre essais. Les deux journées après correction satisfont les contrôles.
La variante historique de redistribution reste refusée. Les observations
sont des [relevés de calcul](bilans.json), sans nouvelle mesure de terrain.

<!-- chiffres:masse582 -->
| Journée | Défaut cumulé du solveur (kg) | Bilan externe (kg) | Somme des écarts absolus locaux (kg) | Verdict |
|---|---:|---:|---:|---|
| Maintien, historique | 5,6519e−08 | −5,4628e−08 | 1,8073e−06 | Conforme |
| Redistribution, historique | 1,7495e−07 | −1,7595e−07 | 2,8610e−06 | Refus |
| Maintien, après correction | 3,8119e−08 | −3,3273e−08 | 5,1015e−07 | Conforme |
| Redistribution, après correction | 4,7221e−08 | −4,5547e−08 | 6,6407e−07 | Conforme |
<!-- fin:masse582 -->

Les défauts signés de fin de journée et la somme des valeurs absolues
n’ont pas la même définition. La limite de 10⁻⁷ kg porte sur le premier
indicateur uniquement. Le [lecteur cellule par cellule](cell_errors.py)
additionne, sans compensation entre conduites, 278 × 288 valeurs absolues
de la différence entre variation de stock et intégrale du flux entrant
moins le flux sortant. Cette somme diminue aussi. La comparaison porte
sur deux campagnes avec le même protocole et inclut les autres évolutions
du noyau intervenues entre les deux. Elle n’isole pas leur effet individuel.

Pour les deux derniers essais, la livraison est de 32 953 709,328 kg et la
marge minimale de pression de 31 325 Pa. La variation de stock dans la
redistribution est de −0,00001564 kg. La référence de pression compense
le combustible et la variation de stock. La recette porte sur la tenue
hydraulique de deux profils. La [valorisation des deux journées](cout.md)
retrouve la même consommation à 0,001 kg près. Elle ne démontre ni
économie ni optimum.

## Reproduction

Préparer le [journal stationnaire](../c12-582/README.md#reproduction-et-provenance)
et monter son répertoire sur `/evidence` dans le conteneur backend limité.
Exécuter le maintien depuis `/app/back`.

```sh
cargo run --locked --release -p gazflow-io --example c12_day_582 -- /evidence/c12-582.jsonl hold > /evidence/hold.jsonl
```

Depuis la racine du dépôt, adapter `evidence` au répertoire de l’hôte.

```sh
lot=docs/science/validation/nominations/c12-day582
evidence=/evidence
python3 -B -m unittest discover -s "$lot" -p test_day.py
python3 -B "$lot/audit_day.py" "$evidence/hold.jsonl" "$evidence/c12-582.jsonl" back/dat
```

Après succès de ce contrôle uniquement, lancer le second calcul dans le
même conteneur et reprendre sur l’hôte les deux journaux.

```sh
cargo run --locked --release -p gazflow-io --example c12_day_582 -- /evidence/c12-582.jsonl redistribute > /evidence/redistribute.jsonl
```

```sh
python3 -B "$lot/audit_day.py" "$evidence/redistribute.jsonl" "$evidence/c12-582.jsonl" back/dat --hold "$evidence/hold.jsonl"
```

L’empreinte des seules lignes `sample` compare les trajectoires indépendamment
des horodatages d’exécution et du diagnostic initial. Les journaux complets
restent hors dépôt. Les mesures distinguent la préparation du départ et
l’intégration avec écriture des échantillons, hors compilation et contrôle
Python. `VmHWM` est le maximum résident du processus Rust en Kio. Chaque
essai est une soumission unique, sans recherche de commande, budget de prix
ni hypothèse de coût amont. L’essai évalue un rejeu hydraulique sur état
fourni. L’optimalité, le pilotage réel et la répartition des ressources
entre plusieurs scénarios restent hors de ce périmètre.

## Rapprochement des bilans locaux

Conserver les rapports JSON produits par les deux appels à `audit_day.py`
ci-dessus dans `hold.audit.json` et `redistribute.audit.json`, à côté des
journaux correspondants. Depuis la racine du dépôt, après leurs contrôles,
exécuter les deux lectures suivantes.

```sh
for trial in hold redistribute
do
  python3 -B "$lot/cell_errors.py" . back/dat "$evidence/c12-582.jsonl" \
    "$evidence/$trial.jsonl" "$evidence/$trial.audit.json"
done
```

Le lecteur vérifie l’empreinte du journal par rapport à son propre audit.
Les horodatages et durées peuvent varier lors d’un rejeu. Comparer les
résultats numériques, le protocole et les empreintes des échantillons.
