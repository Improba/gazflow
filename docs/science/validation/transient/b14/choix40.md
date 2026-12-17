# GasLib-40, deux commandes de la station 4 à demande inchangée

L’[essai de deux journées](../../../../../back/crates/gazflow-io/tests/support/pair40.rs)
demande si la station 4 peut ralentir après midi tout en conservant le service
et le stock de gaz dans les conduites. La décision porte sur deux réglages
synthétiques du [cas nominal B14](journee.md). Elle n’attribue aucun prix au gaz
et n’établit aucun optimum.

## Choix arrêté avant calcul

| Instant physique | Conduite A | Conduite B |
|---|---:|---:|
| De 0 à 43 200 s inclus | 7 000 tr/min | 7 000 tr/min |
| De 43 200 à 46 800 s | 7 000 tr/min | Rampe linéaire de 7 000 à 6 500 tr/min |
| De 46 800 à 86 400 s | 7 000 tr/min | 6 500 tr/min |

Les témoins stationnaires du [crible B14](../../../../../back/crates/gazflow-io/tests/support/b14_calibration.rs)
hors panne à 60 bar absolus, indices 16 et 15, ont accepté ces deux vitesses
aux niveaux de demande de base, −1 %, +1 % et +3 %. Au point de base,
le débit entrant moins le débit sortant de la station vaut respectivement
0,143929 et 0,133376 kg/s environ. La puissance mécanique vaut environ
1,498 et 1,582 MW. Le débit de combustible et la puissance mécanique
varient donc en sens opposé sur ces deux témoins. Le débit de combustible
est l’indicateur retenu. Ces points indépendants du temps ne suffisent
pas à établir l’admissibilité de la rampe et de la journée.

Le banc reprend l’import complet des 40 nœuds et 45 arcs, les conditions
nominales, la fermeture isotherme, le maillage et le solveur de B14.
Une seule résolution stationnaire fournit un état initial commun. Le
programme réutilise cet état en lecture seule pour deux simulations depuis
zéro. Il conserve les trois alimentations nominales, dont la pression
imposée de 6 MPa absolus à source_1. Les cinq autres stations sont en
dérivation. La commande de vitesse concerne compressor_4 en config_1.
Les 25 nœuds horaires des deux calendriers ne peuvent différer que par
cette commande. Les deux utilisent la même interpolation linéaire
des demandes et les limites physiques B14.

## Règles de comparaison

1. **Passé et admissibilité.** Le banc vérifie l’équilibre, la couverture
   de 24 h, les marges, le bilan et le stock de B14. TR-BDF2 est configuré
   à pas imposé de 300 s au plus. Les réductions et reprises sont consignées.
   Le préfixe s’achève à midi inclus. Il doit contenir au moins 144 pas
   acceptés et être identique en nombre et en empreinte. Chaque pas alimente
   le SHA-256 avec l’instant, l’état accepté et les rapports des stations
   selon la convention de trajectoire B14. La vitesse effective doit suivre
   la consigne à la tolérance normalisée de la machine, soit
   11 600 × 10⁻⁸ tr/min. Le banc exige la compression active sur consigne
   et le combustible nul des cinq dérivations.
2. **Service.** Chaque sortie de sink_1 à sink_29 reçoit 24 contrôles,
   soit 696 masses par journée. Pour une heure de profil linéaire, la masse
   demandée est 1 800 fois la somme des deux débits de retrait positifs
   aux bornes, en kg. La mesure utilise la somme des champs
   `exit_mass_kg` sur les pas acceptés du créneau, suivant la
   [quadrature de service C11](../../planning/c11-service.md). L’écart à
   la demande et l’écart entre les deux mesures sont chacun limités à
   10⁻⁶ kg par client et par heure. Chaque conduite publie dans
   `accepted_times_s` les instants de fin de pas, sans le départ à zéro,
   et dans `withdrawal_kg_s` les débits de chaque client dans le même ordre.
   Le retrait positif est l’opposé de l’injection nette calculée. Une mesure
   absente vaut `null`. La comparaison requiert les 288 mêmes instants
   de 300 à 86 400 s par pas de 300 s, sans rééchantillonnage. À chacun
   des 8 352 couples client-instant, les écarts absolus entre A et sa
   consigne, entre B et sa consigne, puis directement entre A et B doivent
   tous rester au plus égaux à 10⁻⁸ kg/s. Aucune compensation entre clients
   ou entre instants ne remplace un contrôle individuel.
3. **Dérivations.** Les sorties sink_3, sink_11, sink_19 et sink_25 touchent
   respectivement les stations 6, 2, 3 et 1. Le premier terme de TR-BDF2
   demande une preuve du mode de dérivation ouverte, du débit signé aux
   deux ports et de l’absence de combustible. Cette preuve provient de
   l’équilibre initial vérifié puis des pas acceptés. En cas de preuve
   manquante, la masse horaire est nulle au sens JSON `null`, et tout
   classement est refusé. Un débit commandé ne remplace jamais une mesure.
4. **Stock.** Chaque masse finale dans les conduites doit être au moins
   égale au stock initial commun recalculé par intégration des densités.
   La conduite qui consomme le moins doit aussi laisser au moins autant de
   stock que l’autre à minuit. Les comparaisons portent sur les valeurs
   numériques avant arrondi, sans tolérance de vidange.
5. **Combustible.** Les couples `fuel_samples_s_kg_s` donnent l’instant
   en secondes et le débit en kg/s au départ puis à chaque fin de pas
   acceptée. À partir du même historique, les rectangles de gauche et
   de droite somment la durée du pas multipliée par le débit initial ou
   final du pas. Les trapèzes prennent la moyenne des deux sommes. Les trois
   résultats en kg figurent dans `fuel_kg` dans cet ordre. Il faut que le
   maximum d’une conduite soit strictement inférieur au minimum de l’autre.
   Le recouvrement, y compris à une borne, laisse le classement ouvert.
   Ce test de sensibilité à l’intégration ne donne ni borne garantie sur
   la consommation continue, ni mesure indépendante sur site.
6. **Rejeu.** Le premier passage laisse `preferred` à `null`. Un second
   processus doit retrouver le même objet `evidence` complet, comprenant
   préfixes, trajectoires, masses horaires, stocks, combustible, marges et
   diagnostics. Les journaux portent les empreintes des états internes,
   sans sérialiser tous ces états pour une expertise externe. Un refus
   reproduit demeure un refus.

## Exécution

Après installation du corpus B14, dans le conteneur backend limité depuis
`/app/back`, exécuter les cinq contrôles courts. Ils couvrent l’identité
des commandes hors variation prévue, les masses absentes ou compensées,
deux écarts individuellement tolérés mais incompatibles entre eux, un stock
insuffisant, le recouvrement des plages, un préfixe différent et un journal
de rejeu absent, différent ou dupliqué. Pour les débits, le contre-test
ajoute 0,75 × 10⁻⁸ kg/s dans A et le retranche dans B au même instant.
Chaque débit respecte alors la consigne mais l’écart de 1,5 × 10⁻⁸ kg/s
interdit le classement. Le contrôle refuse aussi une mesure manquante
et une série temporelle tronquée.

```sh
cargo test --release --locked -p gazflow-io --test transient_day_active pair40:: -- --test-threads=1
```

Lancer ensuite le témoin ignoré dans deux processus distincts. Conserver
la sortie complète de chaque processus sous un nom différent, même si
un essai est refusé. Le second processus reçoit le premier journal
en lecture seule sous `/proofs/first.log`.

```sh
cargo test --release --locked -p gazflow-io --test transient_day_active pair40::compare_days -- --ignored --exact --nocapture --test-threads=1
GAZFLOW_PAIR40_FIRST_LOG=/proofs/first.log cargo test --release --locked -p gazflow-io --test transient_day_active pair40::compare_days -- --ignored --exact --nocapture --test-threads=1
```

La ligne `B14-PAIR40` contient l’objet JSON. `replay` vaut `pending` au
premier passage puis `matched` ou `invalid`. Lire les motifs dans
`reason`, `replay_error` et les champs `failures` des deux conduites.
Un stock final ou un combustible journalier absent ne vaut jamais zéro.
Le classement limité à ces deux conduites exige à la fois un rejeu
concordant et tous les contrôles ci-dessus.

## Contrôle hors du moteur

Le [lecteur indépendant](../../../../../scripts/choix40/controle.py)
reconstruit les demandes horaires et les 8 352 débits de fin de pas depuis
le [fichier de consignes nominal](interface.md). Il exige les deux
journaux complets et le fichier initial dont il connaît l’empreinte.
Il recalcule les trois intégrales de combustible et contrôle le bilan
de stock, les refus et les empreintes des trajectoires. Il ne refait
pas la résolution hydraulique. Depuis la racine du dépôt, exécuter

```sh
python3 -B scripts/choix40/controle.py premier.log second.log --nominal journees.b14 > choix.json
```

Le code de sortie 0 indique une préférence sur cette paire. Le code 1
indique que la comparaison ne tranche pas. Le code 2 signale des pièces
manquantes ou incohérentes. Une synthèse JSON seule ne suffit pas à
reproduire cette vérification.

Sur le banc du 17 décembre 2026, les 144 premiers pas coïncident et
les 696 masses horaires ont un écart maximal de 1,10 × 10⁻¹¹ kg après
arrondi vers le haut. Les 8 352 débits comparés entre A et B sont
identiques. L’intégrale par trapèzes donne 12 435,13 kg de combustible
pour A et 11 998,17 kg pour B. Le stock final de B est supérieur de
162,53 kg à celui de A. La différence de combustible varie de 435,38 à
438,55 kg entre les trois intégrations. Ces résultats ne valent que pour
cette paire, avec le profil de référence et le modèle synthétique.
