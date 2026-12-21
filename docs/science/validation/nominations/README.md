# Nominations complètes

Le tableau donne l’état au 6 décembre 2026, avec le filtre de bilan et l’ordre de recherche actuels. Le [rejeu du 6 décembre](#rejeu-du-6-décembre-2026) retrace l’évolution des résultats au cours de la campagne d’amélioration.

Le fichier `.scn` fixe les débits de toutes les frontières. Les nominations GasLib publiées (40, 135, 582) s’étudient avec l’option `anchor_covers_fuel` des recettes : le débit de la source qui sert de frontière de pression peut dépasser sa nomination d’au plus le gaz combustible des stations, que la nomination n’inclut pas (`nomination ≤ débit ≤ nomination + combustible`). Le rapport publie l’écart de cette entrée à sa nomination, en kg/s et en relatif (`outcome.evidence.fuel`). Les démonstrations de GasLib-11 gardent tous les débits fixés (option absente, `fixed`). Les recettes JSON précisent la pression initiale de recherche, les propriétés du gaz, les commandes initiales, le fichier `.cdf` et l’ordre de ses décisions, l’option de combustible, la graine et les budgets. Le résultat intégral contient les bornes, les marges, le meilleur candidat disponible, les réglages et l’empreinte des données. [Sens des verdicts](../../model/08-nova.md)

| Cas | Verdict v2 et niveau de preuve |
|---|---|
| GasLib-11, jour | `Feasible` avec `entry01` et avec `entry02`, dès le premier essai non linéaire, les deux stations en by-pass forcé. L’exemple `nominated_study` propose 9 configurations (service, by-pass forcé et arrêt pour chaque station). L’arrêt de la station 2 isole une partie des sorties, et le bilan de cette composante écarte la configuration avant IPOPT. Au banc intermédiaire, avant le classement, le point vérifié était obtenu à la 5ᵉ des 9 configurations. |
| GasLib-11, pointe | `Feasible` avec `entry01` et avec `entry02`, dès la première configuration. Les deux stations sont en service et les machines tiennent leur enveloppe. |
| GasLib-40, nomination fournie | `Feasible`. Rejeu hydraulique avec consignes calculées, 32 frontières et 502 marges. Écart maximal de débit nominé de 1,42 × 10⁻¹⁴ kg/s. GasModels.jl fournit indépendamment un point dans les mêmes limites avec un défaut de bilan maximal de 2,84 × 10⁻¹⁴ kg/s. |
| GasLib-135, nomination fournie | `NotFound`. Une configuration (toutes les stations en by-pass), l’ancre couvre le combustible (nul ici, les stations sont en by-pass). Meilleure somme de 0,0794 (0,1034 avant l’option) à 160 comme à 2 000 itérations, deux départs, IPOPT statut 0 : le déficit restant porte sur le débit minimal de `source_3`. Les autres bornes sont tenues à 10⁻⁹ près. La baisse de 0,1034 à 0,0794 ne vient pas d’une relaxation physique (le combustible est nul) : l’ordre des contraintes a changé, et IPOPT s’arrête sur un autre point stationnaire local. Sur les mêmes commandes de station, GasModels.jl/IPOPT termine en `LOCALLY_INFEASIBLE`. Ces deux recherches locales laissent ouverte la faisabilité globale. |
| GasLib-582, `mild_618` | `NotFound`. Sur les 76 combinaisons publiées (4 × 19, lancement `--published-only`), 12 sont rejetées par le bilan d’une composante, 58 par une coupe de capacité, cinq atteignent IPOPT sans point vérifié et une reste bloquée à l’assemblage d’une station active court-circuitée. La meilleure somme normalisée vaut 1,926100. Les sommes plus basses des bancs intermédiaires (0,230036 au mieux) correspondent à des points qui violent les débits nominés, comme le montre la [vérification de la coupe](#vérification-de-la-coupe-de-capacité-sur-dg_1d3-dg_2d1_4). [Banc et historique](../diagnostics/gaslib582-nomination-feasibility/) |

Les deux scénarios de démonstration sont les fichiers XML du front, sous `front/src/fixtures/gaslib11/`. Le jour reprend les débits de GasLib-11 (300 000 m³/h au total). La pointe porte les débits à 589 000 m³/h entrés (107, 102 et 380 milliers de m³/h) pour 587 000 sortis : l’écart couvre le gaz combustible des stations, car les débits fixés ne laissent pas d’autre marge. Elle exige au moins 46 barg à `exit01`. Au-delà de 47 barg, `entry02` dépasse les 70 bar admis. À 45 barg, une machine de CS02 tombe sous sa vitesse minimale. Les stations n’ont pas de by-pass interne déclaré. L’exemple `nominated_study` propose pour chaque station le service (commande de la fiche), le by-pass forcé et l’arrêt ; le classement fixe l’ordre des essais et la première configuration vérifiée termine la recherche. Le rapport (`attempts`) garde chaque configuration examinée et la raison de son rejet. Les nombres des essais rejetés sont des diagnostics de recherche, sensibles à la configuration et au départ.

Les études à 40 et 135 nœuds utilisent le gaz parfait et le frottement de Nikuradse avec les paramètres de l’oracle WP de L5c. Chaque station est en by-pass dans les deux modèles. Le comparateur Julia lit les cas indépendants, remet les débits originaux à toutes les entrées, libère les pressions dans leurs bornes et vérifie le bilan et les limites sur son point. La pression absolue peut différer lorsque plusieurs positions dans l’intervalle sont admissibles. [Résultats de l’oracle](gasmodels-results.json) · [Adaptateur Julia](../../../../back/oracles/gasmodels/full_nomination.jl)

L’étude à 582 nœuds emploie Gaz H à 288,15 K et la référence atmosphérique de 101 325 Pa. La densité normale de repli de 0,82 kg/m³ est celle de la source 14. Les valeurs locales déclarées à l’import restent prioritaires. La recherche utilise une table GERG en pression et température et le vérificateur utilise GERG direct. La recette reprend les commandes déclarées dans l’étude de station L5c et les décisions du `.cdf` ; l’ancienne topologie « reconfigurée » (cinq vannes fermées à la main), qui n’appartenait pas au `.cdf`, est supprimée. La recette versée et les bancs intermédiaires de la campagne utilisent 160 itérations et deux départs. Le diagnostic historique indique les conditions de ses mesures à 2 000 itérations. [Étude hydraulique à commandes fixées](../diagnostics/compressor-bypass-582/)

## Démonstrations GasLib-11 dans l’interface

Le [parcours de démarrage](../../../quickstart.md#4-valider-une-nomination) et le banc de recherche `nominated_study` partagent les deux fichiers de nomination et les [commandes initiales d’étude](../stations/gaslib11-service.json). Ces commandes ont été choisies pour l’étude. La pression de 60 bar absolus sert de point de départ à la recherche. Le rejeu impose la pression obtenue par l’optimisation et vérifie le débit à cette frontière.

| Paramètre | Interface, API v2 et `gazflow-back run` sur l’export | Exemple `nominated_study` |
|---|---|---|
| Modèle de gaz à 288,15 K | G20 sélectionné, méthane pur, GERG-2008 et frottement de Colebrook-White | Gaz parfait, γ = 1,3, masse volumique normale de 0,785 kg/m³ et frottement de Nikuradse |
| Référence et configurations | `entry01`, deux choix par station, quatre combinaisons | `entry01` ou `entry02`, arrêt également proposé, neuf combinaisons |
| Jour et pointe | Points vérifiés pour les deux avec G20. Avec le gaz H par défaut, le jour est vérifié et la pointe reste sans point vérifié dans ce budget. | Points vérifiés avec les deux références pour les [recettes du jour](gaslib11-jour.json) et [de pointe](gaslib11-pointe.json). |

À l’import, les volumes normaux du fichier sont convertis en débits massiques selon la [densité déclarée par GasLib-11](../../model/00-conventions.md#débits-normaux-et-données-gaslib). En pointe, la différence de 2 000 m³/h correspond à `2 000 × 0,785 / 3 600 ≈ 0,436111 kg/s` de combustible. Le jour, cet écart est nul. Les débits volumiques restitués par le rejeu dépendent ensuite de la masse volumique normale du gaz choisi. Comparer les bilans en kg/s.

Le [test HTTP des démonstrations](../../../../back/crates/gazflow-server/tests/api_v2.rs) vérifie le combustible à 10⁻⁶ kg/s près, les marges selon les tolérances du modèle et la pression de sortie du rejeu GERG direct. Il utilise le coefficient 1, les débits fixés, la graine 421 et deux départs au maximum. Une recherche sans point vérifié laisse la faisabilité ouverte.

### Lire les pressions et reproduire le calcul

La marge de pression est la différence `p − p_min` pour une borne basse et `p_max − p` pour une borne haute. À chaque point, le tableau conserve la plus petite marge signée dans chaque famille de contraintes (`nominated_pressure` et `node_pressure`). Le contrôle de tolérance reste celui du [vérificateur](../../model/08-nova.md). Le tableau utilise les valeurs non arrondies du résultat avant conversion en bar pour l’affichage.

Dans la [pointe de démonstration](../../../testing/calcul-pointe.json), la borne basse demandée à `exit01` vaut 4 701 325 Pa après conversion de 46 barg. La pression de 4 729 003,95 Pa laisse environ 27 679 Pa. La marge de 246 157 Pa à `exit02` et `exit03` concerne le minimum réseau de 4 000 000 Pa. La [capture du résultat](../../../assets/marges-nomination.png) permet de retrouver les deux lectures.

Le [test Rust HTTP et CLI](../../../../back/crates/gazflow-server/tests/stationary_service.rs) compare les résultats, y compris le rejeu hydraulique, après normalisation des identifiants aléatoires. Le [parcours navigateur](../../../../scripts/test-calculation-browser.cjs) compare le contenu de la requête HTTP à l’export préparé avant le calcul. Ces contrôles s’appuient sur le même moteur. [Commande et limites](../../../quickstart.md#calculer-en-ligne-de-commande)

## Choix d’ouvrage à partir des fichiers GasLib

Le format `.cdf` publie des groupes de choix et les états d’ouverture des ouvrages. Lorsqu’il est présent, `mode` impose le service actif ou le by-pass. Sans cet attribut, l’étude peut examiner les deux modes compatibles avec le réseau et les commandes renseignées. `flowDirection` contraint le by-pass d’un régulateur ou d’une station. Le sens déclaré pour une vanne ordinaire reste dans le fichier, et sa commande hydraulique ne représente que l’ouverture ou la fermeture. Pour une station active, `config` peut limiter la sélection à une configuration du `.cs`. Sans `config`, les configurations compatibles réutilisent la commande de service de l’étude. Les groupes avec des conditions de validité nécessitent une sélection préalable. [Schéma CombinedDecisions](https://gaslib.zib.de/schema/CombinedDecisions.xsd)

Le fichier publié de GasLib-582 comporte quatre décisions pour `dG_1` et dix-neuf pour `dG_2`, soit 76 combinaisons de décisions publiées. Il renseigne l’ouverture et le sens des by-pass. La recette de l’étude fournit les consignes de service, et les variantes de station emploient les identifiants du `.cs`. Avec ces consignes, `dG_1` garde quatre alternatives et `dG_2` en compte 97. Les régulateurs situés hors des groupes du fichier ont chacun une alternative active si une commande est renseignée, ainsi qu’un by-pass lorsque le réseau le déclare. Les premiers identifiants restent ceux des décisions publiées. Les variantes supplémentaires portent un suffixe qui identifie la commande ajoutée. Le budget de recherche reste celui de la recette.

Le test sur GasLib-4197 isole les régulateurs 44 et 45 du choix `dG_19/dG_19_d_1`. Le `.cdf` impose leur by-pass dans le sens du lien, et le `.net` déclare un by-pass interne pour chacun. Le test vérifie les deux commandes directionnelles.

## Rejeu du 6 décembre 2026

Sur GasLib-11, les quatre études, jour et pointe avec `entry01` et `entry02`, obtiennent un point vérifié dès le premier essai non linéaire. Les deux stations sont en by-pass forcé pour le jour et en service pour la pointe. GasLib-40 conserve son point vérifié. GasLib-135 reste à `not_found`, avec la même somme normalisée de 0,079374.

Pour `mild_618`, le tableau suit les 76 combinaisons du `.cdf` avec les commandes de la recette, 160 itérations et deux départs. Chaque somme est un minimum local parmi les configurations évaluées. Les filtres changent cet ensemble au dernier relevé.

| État du banc | Phases 1 calculées | Meilleure somme des violations | Verdict |
|---|---:|---:|---|
| Base `5cb79a9`, à budget identique | 4 | 110,756679 | `not_found` |
| Pertes fixes des régulateurs (A1) | 16 | 0,362997 | `not_found` |
| A1 et traitement des îlots (A2) | 52 | 0,230036 | `not_found` |
| Recherche intégrée, `--published-only` | 5 | 1,926100 | `not_found` |

Avec A1 et A2, 12 combinaisons sont rejetées par bilan de composante et 12 bloquent à la préparation d’une station active dont les deux ports ont la même pression dans le graphe contracté. Dans la recherche intégrée, 12 sont rejetées par le bilan de composante et 58 par une coupe de capacité. Sur les six autres, cinq atteignent IPOPT et aucune ne fournit de point vérifié. La dernière (`dG_1=d1`, `dG_2=d3_5b_2s`) conserve le blocage de la station active court-circuitée. Les meilleures configurations des bancs A1 et A2 sont chacune écartées par une coupe de capacité, avec un déficit entrant de 8,555 kg/s dans la zone qui comprend `sink_122`. Le verdict reste ouvert sur les autres commandes et modes.

Les chiffres de `mild_618` se retrouvent avec les recettes du dépôt (`gaslib582.json` et ses commandes, exemple `nominated_study`). Ceux de `mild_2` et `cold_5`, le budget de 24 recherches non linéaires et les valeurs de l'exploration élargie de `mild_618` (1 216, 1 117, 99 et 0,449015) viennent de relevés de campagne dont ni la recette ni la sortie ne sont versionnées ni archivées : ils ne sont pas reproductibles en l'état. La recette `gaslib582.json` applique en outre une consigne commune de 35 bar (`regulator_pressure_pa_abs`) à ceux des 23 régulateurs que ni les commandes ni le `.cdf` ne fixent par ailleurs. C'est une hypothèse d'étude, non publiée par GasLib.

### Vérification de la coupe de capacité sur `dG_1=d3`, `dG_2=d1_4`

L'option `--explain-screen dG_1=d3,dG_2=d1_4` de `nominated_study` (avec `--published-only`) exécute la phase 1 sur une configuration que le filtre de bilan écarte par une coupe, puis rapproche chaque arc de la coupe des lignes que connaît le problème non linéaire. Par dualité flot/coupe, si la coupe est exacte, le point de phase 1 viole des bornes de débit de la coupe pour au moins son déficit. La phase 1 de cette configuration redonne la somme normalisée de 0,230036 (échelle de débit de 209,593 kg/s).

La zone coupée comprend `sink_122`. La décision `d3` ferme `valve_7`, et `valve_10` ne laisse entrer aucun débit (`flowMax` nul du `.net` ; le filtre retient la tolérance de 1e-6 kg/s). Aucune source de la zone ne fournit de débit (nomination nulle) et `sink_122` exige 8,555105 kg/s. Débits en kg/s, comptés dans le sens où la borne est saturée :

| Arc de la coupe | Borne du filtre | Valeur en phase 1 | Violation rapportée par le NLP |
|---|---:|---:|---|
| `sink_122` (soutirage requis) | 8,555105 | 7,764349 | 0,790757 (`maximum nominated flow`) |
| `source_5` (apport maximal) | 1e-6 | 1,261870 | 1,261870 (`maximum nominated flow`) |
| `source_6` | 1e-6 | 1,261148 | 1,261148 |
| `source_9` | 1e-6 | 1,262012 | 1,262012 |
| `source_10` | 1e-6 | 1,271386 | 1,271386 |
| `source_16` | 1e-6 | 1,261148 | 1,261148 |
| `source_17` | 1e-6 | 1,261870 | 1,261870 |
| `sink_18`, `sink_19`, `sink_20`, `sink_111`, `sink_112` (apport maximal) | 1e-6 chacun | 0,039059 ; 0,039055 ; 0,039076 ; 0,039059 ; 0,039055 | mêmes valeurs (`maximum node flow` et `maximum nominated flow`) |
| `valve_10` (entrée maximale) | 1e-6 | -0,010390 (sortie) | aucune (borne respectée) |

La somme des violations de la coupe vaut 8,5655 kg/s pour un déficit annoncé de 8,5551 kg/s. L'écart de 0,0104 kg/s est le débit sortant par `valve_10`, que le point de phase 1 laisse partir. Chaque arc saturé de la coupe correspond donc à une borne que le NLP connaît aussi : le filtre a raison sur cette configuration, et la meilleure somme de 0,230 est atteinte par un point qui viole les bornes de débit de la nomination, non par un point admissible. Le point de phase 1 viole en outre une borne de pression de `sink_122` (0,300 normalisé).

Deux autres nominations publiées ont été évaluées avec la même recette physique et les mêmes réglages IPOPT. Le budget de 24 recherches non linéaires suffit à épuiser les configurations survivant aux filtres dans les deux cas. Toutes les combinaisons publiées ont une raison dans le journal. Pour `cold_5`, les trois recherches assemblées s’arrêtent localement et aucune combinaison ne bloque à l’assemblage.

| Nomination | Combinaisons examinées | Rejets par bilan ou capacité | Blocages d’assemblage | Phases 1 calculées | Verdict |
|---|---:|---:|---:|---:|---|
| `mild_2` | 76 | 67 | 2 | 7 | `not_found` |
| `cold_5` | 76 | 73 | 0 | 3 | `not_found` |

Sur `mild_618`, l’exploration élargie découvre 1 216 combinaisons au plafond prévu. Les filtres en écartent 1 117. Sur les 99 classées, 76 sont présentées au calcul non linéaire dans le budget de la recette, dont 12 restent bloquées à l’assemblage de `compressorStation_1`. Les 64 autres obtiennent un résultat local sans point vérifié. La meilleure somme normalisée vaut 0,449015, au 32ᵉ essai classé, avec `compressorStation_1` et `compressorStation_5` en `config_2`. Le verdict est `not_found`. Le rapport indique les 23 candidats classés laissés en attente et la troncature de la découverte.

## Reproduction

Depuis la racine du dépôt, ces commandes compilent et exécutent les recherches avec le corpus épinglé. L’option `--binary` accepte l’exécutable d’une compilation `--release`.

```bash
./scripts/fetch-import-corpus.sh
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-io --test l9_nomination
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-server --features nlp-ipopt --test api_v2 nova_demos_are_verified_with_the_front_bypass_alternatives
docker compose run --rm --no-deps -T back cargo build --locked -p gazflow-io --features nlp-ipopt --example nominated_study
docker compose run --rm --no-deps -T back python3 /app/scripts/validate-nominations.py
docker compose run --rm --no-deps -T back target/debug/examples/nominated_study /app/docs/science/validation/nominations/gaslib11-jour.json --anchor entry02
docker compose run --rm --no-deps -T back target/debug/examples/nominated_study /app/docs/science/validation/nominations/gaslib582.json
docker compose run --rm --no-deps -T back target/debug/examples/nominated_study /app/docs/science/validation/nominations/gaslib582.json --published-only
docker compose run --rm --no-deps -T back target/debug/examples/nominated_study /app/docs/science/validation/nominations/gaslib582.json --published-only --explain-screen dG_1=d3,dG_2=d1_4
```

Le premier lancement à 582 nœuds inclut les variantes d’ouvrage et les compte dans `decisions.equipment_variants`. Le lancement `--published-only` applique les commandes de la recette aux seules décisions du `.cdf`, pour rejouer la famille de 76 combinaisons publiée. Les deux rapports conservent le nombre de combinaisons publiées et le détail des tentatives effectivement examinées.

L’oracle utilise le projet Julia épinglé par LV. La sortie JSON résume les bilans et les bornes au point rendu. Un échec de résolution local conserve son statut.

```bash
docker build -t gazflow-lv-gasmodels:0.13.4 -f back/oracles/gasmodels/Dockerfile back/oracles
docker run --rm --network none -v "$PWD/back/oracles/gasmodels:/src:ro" -v "$PWD/docs/science/validation/stations:/cases:ro" --entrypoint julia gazflow-lv-gasmodels:0.13.4 --startup-file=no --project=/oracle /src/full_nomination.jl /cases/v4_gasmodels_gaslib40/case.json /cases/v4_gasmodels_gaslib135/case.json
```
