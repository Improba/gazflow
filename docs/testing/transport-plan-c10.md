# Recette C10 du plan J/J+1

Chaque variante est rejouée par une intégration transitoire depuis le même état daté. Les journées sont définies en heure civile dans le fuseau choisi. Les profils et les commandes suivent l’axe physique en secondes écoulées. L’état doit être daté exactement au début de J.

## Entrées et dossier

- **État de départ daté** charge un fichier JSON `gazflow-plan-initial/v1`. Il contient `schema_version`, `network_sha256`, `time_utc`, `source`, `initial` et `model`. Le modèle contient un préréglage ou les options explicites `model_options`, `solver_options` et `closure`. Avec `initial.method: supplied`, toutes les pressions nodales et le profil de chaque conduite sur le maillage du solveur sont fournis, ainsi que les conditions de frontière. Avec `initial.method: steady`, le solveur reconstruit l’état à l’instant déclaré à partir de `initial.conditions`. Cette seconde option est requise pour le suivi des constituants et la valorisation qui en dépend.
- **Nomination J, J+1 ou renomination** charge un fichier JSON `gazflow-plan-nomination/v1`. Il contient `schema_version`, `id`, `source`, `from_utc`, `until_utc` et `mass_profiles_kg_s`. Chaque clé de la dernière carte est un nœud. Ses valeurs sont des points `{time_s, value}` dont le premier est à zéro. Les débits sont positifs à l’injection. Les nominations priment sur la prévision aux nœuds qu’elles désignent. Les débits imposés au début de J doivent correspondre à ceux de l’état daté.
- **Prévision de soutirage datée** complète les soutirages au format `gazflow-plan-forecast/d03-v1` décrit ci-dessous. Elle couvre les deux journées physiques sans trou. Le dossier garde les créneaux, la méthode, les unités, l’affectation, le PCS et les dates de réception déclarées.
- **Dossier de plan** conserve au format `gazflow-transport-dossier/v1` les entrées, la coupure, la référence et les variantes. Le dossier calculé conserve aussi les requêtes mises en file, les identifiants et empreintes B11 et les rapports terminaux, notamment l’audit de livraisons et la valorisation C09 quand ils sont disponibles. La réouverture requiert le réseau d’origine à la révision déclarée. La mise en file refuse une révision différente. La relecture vérifie l’empreinte de requête publiée par le serveur.

Une renomination prend effet à la coupure. Seuls ses points déclarés sont modifiés pendant sa fenêtre et le profil de référence reprend à sa fin. Les variantes conservent les commandes du passé, l’état initial et la grille de sortie commune qui inclut la coupure. Une indisponibilité utilise un organe manœuvrable, distinct d’une conduite stockée. Une commande manuelle peut utiliser une configuration de station existante, l’arrêt ou la dérivation. Les capacités déclarées et la présence de références aux frontières sont contrôlées avant le calcul, puis le solveur vérifie les contraintes physiques.

Lorsqu’une émission est déclarée, les nominations de référence doivent avoir été émises au plus tard au début de J et la renomination au plus tard à la coupure. D08 exige l’émission et vérifie la renomination à l’instant de décision. En C10, une nomination sans émission reste admise et son antériorité documentaire reste inconnue.

Les nouveaux calculs C10 lient la provenance au SHA-256 du plan et de la sélection. À l’ouverture d’un dossier calculé, GazFlow reconstruit les requêtes et contrôle leur correspondance avec la référence et les variantes. Les lignes importées restent marquées **À relire**. Les montants, stocks et diagnostics inscrits dans le fichier sont ignorés. **Relire les calculs** consulte le service et rétablit uniquement les valeurs des calculs retrouvés et vérifiés. **Tous les pas concordent jusqu’à la coupure** vérifie les sorties, les temps de calcul et les empreintes des pas acceptés, coupure incluse. Si un bloc contient aussi des pas futurs, l’interface utilise l’empreinte arrêtée à la sortie de coupure dans `output_prefix_sha256`. Elle ignore le futur de ce bloc. Pour une ancienne étude, les empreintes de blocs entiers suffisent si la coupure coïncide avec une fin de bloc. Sinon, le détail reste lisible et les écarts de stock et de coût sont suspendus. Utiliser **Rejouer les plans** pour produire les empreintes manquantes. Les dossiers C10 historiques sans empreinte de plan peuvent être relus avec leurs résultats bruts. Le rapprochement avec un résultat C10 par sa provenance reste déclaratif du côté serveur.

## Prévision D03 à émission fixe

L’export `scripts/forecast-d03/export_c10.py` lit les exports ODRÉ figés par le protocole D03. Il fige la limite de réception à **l’émission du plan** et applique la méthode choisie à chacun des créneaux futurs. L’export journalise le scénario de disponibilité et les empreintes des fichiers qui identifient les sources et le protocole. Les quatre méthodes de D03 peuvent être sélectionnées explicitement. L’export refuse un créneau sans prévision. Il ne transfère aucun intervalle calibré à une heure vers une échéance plus longue. Les scores D03 portent sur la prévision du créneau courant et ne qualifient pas le plan à deux jours. [Protocole D03](forecast-d03/README.md)

Exemple d’une hypothèse d’affectation à la sortie `aval`. L’empreinte à fournir est celle du document réseau v2. Les heures de début et de fin sont les bornes UTC affichées dans la référence du plan.

```bash
python3 -B scripts/forecast-d03/export_c10.py /chemin/exports-odre d03-plan.json \
  --id J20251025-d03 --network-sha256 EMPREINTE_SHA256 \
  --issue 2025-10-25T04:00:00Z --start 2025-10-25T04:00:00Z --end 2025-10-27T05:00:00Z \
  --map aval distribution-idf calendar_residual 0.001 55.5
```

Chaque `--map` déclare le nœud de sortie, la série, la méthode, la part de série comprise entre 0 exclu et 1 inclus et le PCS massique à 0 °C en MJ/kg. Les parts d’une même série ne dépassent pas 1 au total. Dans cet exemple, 0,1 % d’une série régionale est affecté à la sortie et 55,5 MJ/kg est un PCS déclaré. Pour chaque créneau de 3 600 s, le débit en kg/s vaut l’énergie prévue en MWh PCS 0 °C multipliée par la part et divisée par le PCS en MJ/kg, avec un signe négatif pour le soutirage. Cette conversion impose un débit constant sur le créneau. La distribution infrarégionale et la valeur du PCS doivent être justifiées pour le réseau réel.

Le JSON exporté contient `issued_at_utc`, `network_sha256`, `id`, `source` et `nodes`. Chaque nœud comporte `series`, `method`, `allocation_fraction`, `pcs_0c_mj_per_kg` et des `slots` avec `start_utc`, `prediction_mwh_pcs_0c` et `last_input_receipt_utc`. À l’import, l’interface refuse toute réception postérieure à l’émission. Au gel, elle vérifie la révision, l’émission au plus tard au début de J, la continuité des créneaux et leur couverture des deux jours. Ces contrôles s’appuient sur les dates déclarées du fichier. Les séries publiques d’évaluation n’ont ni horaire de réception certifié ni valeur nodale.

## Comparaison des coûts

Le stock final est la valeur publiée à la fin de J+1 dans un calcul convergé. L’énergie d’entraînement est estimée par trapèzes sur les observations disponibles, avec sa durée de couverture. La valorisation C09 utilise le bilan de provenance intégré par le moteur sur les pas acceptés. L’électricité et les frais d’exploitation sont des valeurs déclarées sur l’horizon, distinctes de l’estimation graphique d’énergie. [Règle C09](../science/validation/transient/c09/README.md)

Pour valoriser le plan, choisir l’initialisation `steady` avec `model_options.quality: true` et fournir `closure.quality` avec les compositions molaires des sources. Dans **Hypothèses de coût**, charger un fichier tel que celui ci-dessous. Les prix et la définition des retraits sont communs au plan. Les charges de ce fichier s’appliquent à la référence.

```json
{
  "schema_version": "gazflow-plan-cost/v1",
  "source": "Prix et charges de référence du dossier",
  "delivery_audit": {
    "injection_nodes": ["amont"],
    "delivery_nodes": {"aval": {}}
  },
  "transport_cost": {
    "rule": "source_mass_v1",
    "opening_stock_eur_per_kg": 0.4,
    "purchase_eur_per_kg": {"amont": 0.5},
    "loss_nodes": [],
    "electricity_energy_j": 0,
    "electricity_eur_per_mwh": 75,
    "operating_cost_eur": 1.1
  }
}
```

Pour chaque variante valorisée, charger un fichier **Charges de transport**. Les zéros sont explicites, par exemple pour une conduite sans entraînement électrique.

```json
{
  "schema_version": "gazflow-plan-charges/v1",
  "source": "Charges sur J et J+1 de la variante",
  "electricity_energy_j": 0,
  "operating_cost_eur": 4.1
}
```

Le tableau affiche le montant alloué, la part du stock de clôture et la masse, l’énergie PCS et le coût alloué par client. Les injections et retraits massiques imposés doivent être compris dans l’audit. Pour afficher un écart, l’interface attend deux résultats à l’horizon, le passé publié concordant et l’absence de violation ou d’intervalle non résolu dans les constats disponibles. Elle vérifie les prix, les bases de livraison et les masses et énergies livrées par client entre chaque sortie. Les soutirages des clients doivent aussi être imposés en débit massique et correspondre à chaque changement de consigne.

Les stocks de départ doivent concorder et les stocks de clôture doivent être équivalents entre plans, en masse et en énergie PCS. Chaque plan doit conserver au moins la masse et l’énergie PCS de son stock de départ. Le bilan d’énergie brute cumulé C04 à la dernière sortie fournit l’énergie PCS du stock initial et final. L’écart reste indisponible si le bilan n’est pas publié ou si une de ces valeurs est invalide. Ce contrôle porte sur l’inventaire énergétique total du réseau. Une baisse de coût exige aussi qu’aucun client ne supporte une hausse de coût alloué. Après une coupure, une baisse des charges déclarées requiert une ventilation temporelle que le format actuel ne porte pas. Quand l’écart est refusé, le tableau conserve les montants bruts et indique le motif.

Après une modification du plan, le tableau indique que les résultats affichés se rapportent au dernier dossier calculé. **Rejouer les plans** applique les modifications. **Exporter le dossier calculé** conserve la version effectivement rejouée.

La comparaison des quantités utilise la tolérance relative `1e-8` avec un plancher d’unité. Les intervalles entre sorties valent généralement une heure et peuvent être plus courts à la coupure et au changement de jour. Le suivi de l’énergie n’observe pas les écarts compensés à l’intérieur d’un intervalle. La valorisation C09 est une allocation intégrale. C11 compare des achats, de l’électricité et des frais d’exploitation sur ses créneaux. Le tableau C10 compare les variantes saisies par l’ingénieur. [Banc de recherche C11](../science/validation/planning/c11.md)

## Vérification

Démarrer un front et une API v2 de recette avec la file B11 et une base jetable, puis utiliser la commande ci-dessous.

```bash
GAZFLOW_FRONT_URL=http://127.0.0.1:9000 \
  GAZFLOW_API_URL=http://127.0.0.1:3001/api/v2 \
  PLAYWRIGHT_MODULE=/chemin/vers/playwright \
  node scripts/test-c10-browser.cjs
```

Le premier témoin vise deux journées de 25 h puis 24 h. Il charge un état uniforme initialement sans débit, deux nominations et des prévisions synthétiques avec la structure D03. La recette refuse une réception future, contrôle le débit issu du PCS, compare une renomination et une indisponibilité, vérifie les sorties communes jusqu’à la coupure puis rouvre le dossier et relit les calculs. Le second témoin utilise une conduite au méthane initialisée en stationnaire. Son retrait constant de 0,5 kg/s sur 49 h donne 88 200 kg livrés. Une variante augmente de 3 € les charges d’exploitation pour le même service et l’autre laisse les charges indisponibles. Les contre-tests refusent une réécriture du passé dans le dossier, puis vérifient que le montant C09 déclaré reste hors comparaison jusqu’à la relecture du montant original. Les tests de calendrier couvrent aussi le cas de 23 h.

```bash
python3 -B -m unittest discover -s scripts/forecast-d03 -v
```

Dans le conteneur front, `npm test -- src/utils/transportPlan.spec.ts src/utils/transportPlanComparison.spec.ts` vérifie les refus avant mise en file, une vidange commune, une baisse de l’énergie PCS à masse constante, un bilan énergétique absent ou invalide, un transfert de livraison entre clients compensé plus tard, une hausse de coût pour un client et la concordance du passé. Les tests du service vérifient le passage à une configuration choisie à l’instant prescrit et le rejet d’une cible ou d’une frontière incompatible.

## Rapprochement des deux journées

Lancer la recette précédente sur les services de test avec un répertoire vide.
Les deux exports contiennent des historiques détaillés. Le navigateur écrit
les fichiers en création exclusive et imprime les empreintes à conserver.

```bash
export GAZFLOW_C10_EVIDENCE=$(mktemp -d)
node scripts/test-c10-browser.cjs
python3 -B scripts/plan49/audit_c10.py "$GAZFLOW_C10_EVIDENCE"
python3 -B scripts/plan49/contre_epreuves.py "$GAZFLOW_C10_EVIDENCE"
```

Le 20 décembre 2026 avec le serveur et l’interface de 6e80ed9, deux passages
retrouvent les mêmes six historiques. Chaque passage détecte les quinze
altérations du lecteur. Les heures de 02 h locales du 26 octobre 2025
commencent à 00 h et 01 h UTC. La coupure à 05 h UTC suit 25 h de calcul.

1. Le premier plan utilise une prévision synthétique au format D03.
   La part de 25 % de 100 MWh avec un PCS de 50 MJ/kg donne 0,5 kg/s
   après la première heure à zéro. Sur J+1 la prévision de 120 MWh
   donnerait 0,6 kg/s. Les nominations priment, avec 0,5 kg/s pour
   la référence et 0,7 kg/s après révision. Les 25 états publiés
   jusqu’à la coupure incluse sont identiques. Les 147 débits observés
   en fin d’heure concordent à 10⁻⁵ kg près après multiplication par
   3 600 s. Ce contrôle ponctuel ne mesure pas une intégrale et les
   services distincts interdisent de comparer les coûts.
2. Sur un autre plan à débit constant, chaque variante livre 88 200 kg
   de méthane en 49 h. La masse est vérifiée à 10⁻⁵ kg par heure et
   sur l’horizon, le stock à 10⁻⁸ en relatif avec plancher de 1 kg.
   Le coût inclut le stock initial à 0,40 €/kg, les achats à 0,50 €/kg
   et les charges. Les deux montants de 45 679,665264 et 45 682,665264 €
   concordent à 10⁻⁶ € près. La troisième variante reste sans montant.
3. Le [lecteur E04](comptage-e04.md) associe les différences de volumes
   de référence C04 au PCS volumique du nœud. Les bases sont 15 °C
   et 101 325 Pa pour le volume sec et 0 °C pour la combustion. Le cumul
   de 1 363 664,924207 kWh est retrouvé à environ 10⁻⁸ kWh près,
   sous la tolérance relative de 10⁻⁸. Les mêmes propriétés physiques
   alimentent les deux calculs. La suppression de la deuxième heure
   de 02 h interdit le total et le rapprochement pour les trois variantes.

Ces essais vérifient la cohérence interne sur les témoins synthétiques.
Les incertitudes de comptage sont inconnues. Sur le réseau de 40 nœuds,
le [compte des achats sur 49 h](../science/validation/planning/plan49.md#achats-aux-trois-entrées)
utilise les débits calculés et des prix fictifs. Il se lit hors interface.
Le coût C09 par client reste indisponible sur ce réseau.
Le [témoin d’optimisation C11](../science/validation/planning/c11.md)
porte sur un autre problème.

### Contrôles hors navigateur

Le lecteur rapproche chaque requête de l’état initial, du modèle et du
calendrier du dossier. Il vérifie la convergence à 176 400 s et la concordance
des 25 sorties publiées jusqu’à la coupure dans les deux témoins. Sur le
premier réseau, il rapproche l’indisponibilité de la vanne auxiliaire des
deux événements envoyés au solveur, fermeture à 91 000 s et ouverture à
92 000 s. Le navigateur contrôle les empreintes des pas acceptés jusqu’à
la coupure. Les historiques exportés ont une observation par heure.

Sur le témoin valorisé, le lecteur retrouve chaque poste du coût C09 à partir
des masses par origine du bilan C04, des prix déclarés et de la ventilation
des charges entre le client et le stock final. Les montants des postes sont
contrôlés à 10⁻⁶ € près. La hausse de 3 € sur l’ensemble de la variante se
répartit selon cette même règle. Le rapport du lecteur présente l’allocation
au client séparément du total de l’étude.

| Plan | Coût alloué à `aval-c10` (€) | Coût unitaire (€/MWh PCS) |
|---|---:|---:|
| Référence | 43 706,411574 | 32,050697 |
| Variante avec charges déclarées | 43 709,283091 | 32,052803 |
| Variante avec charges en attente | Indisponible | Indisponible |

La relecture des deux témoins existants détecte 26 altérations isolées,
notamment une fermeture avant la coupure, la divergence d’une pression
passée et la falsification d’un montant client qui laisse le coût total
inchangé.
