# Restituer automatiquement le stock initial à l’horizon

La commande locale `gazflow-back stock` règle plusieurs rampes aux entrées d’un
réseau, rejoue la proposition depuis l’origine, puis la vérifie avec un pas de
temps plus fin **sans changer les consignes**. La cible par défaut est la masse de gaz
initiale des conduites. Pour imposer un autre stock final, préciser
`request.target_stock_kg` en kg. Le [modèle de pilotage](../../../model/pilotage59.md)
décrit la correction et les contrôles hydrauliques.

## Utilisation

Dans le conteneur backend, sous le [budget CPU](../../../../testing/cpu-budget.md)
de la campagne, depuis `/app/back` :

```bash
cargo build --locked --profile validation -p gazflow-server --bin gazflow-back
d=/app/docs/science/validation/planning/stock59
b=target/validation/gazflow-back
"$b" stock "$d/case.json" > /tmp/stock.json
```

La commande accepte aussi `"$b" stock - < "$d/case.json"`. Le
[fichier autonome](case.json) contient le réseau, l’étude transitoire
`template`, la requête de réglage `request` et le plafond de pas de la
vérification `verification_max_seconds`. La limite est de 64 Mio par entrée.
Le calcul se passe du catalogue et de la base du serveur. Le mode protégé
interdit cette commande.

* Dans `template`, fixer l’horizon `duration_s`, le modèle, le maillage, les
  conditions initiales et les profils. Dans `network`, renseigner les bornes
  physiques de pression et de débit. Utiliser les clés `min` et `max`.
  La commande refuse une contrainte chiffrée que le réseau ignorerait,
  par exemple `mass_flow_bounds_kg_s: {"maximum":1.1}`.
  Un profil de soutirage porte un signe négatif.
* Dans `request.controls`, désigner de 1 à 64 points existants de rampes
  linéaires aux entrées, en pression absolue (`pressure_pa_abs`, Pa) ou en
  débit injecté (`mass_injection_kg_s`, kg/s). Chaque point doit être précédé
  d’un point à `frozen_until_s` ou plus tard. Pour que le gel corresponde
  à un instant accepté, inclure sa date dans les profils ou dans
  `output_times_s`. La plage `min` à `max` borne la
  consigne. Augmenter `weight` pénalise le déplacement rapporté à cette plage.
  Fixer `max_iterations` entre 1 et 64. Les essais de sensibilité et les
  rejeux s’ajoutent aux itérations.
* Régler `stock_tolerance_kg` entre 0 exclu et 1 kg inclus. L’écart absolu à
  l’horizon doit rester **strictement inférieur** à cette valeur. Le défaut de
  bilan doit respecter `balance_tolerance_kg`, positive et au plus égale à
  10⁻⁷ kg. Les deux critères sont distincts. Pour les stations concernées,
  `station_limits` associe à chaque identifiant un plafond de puissance
  mécanique `maximum_power_w` et éventuellement `maximum_fuel_kg_s`.
* Choisir `verification_max_seconds` sous le plafond de réglage et au moins
  égal au plancher du solveur. La vérification conserve le maillage effectif,
  le modèle et les arrêts imposés. Elle exige l’identité des consignes,
  du stock initial et de la cible. Le maximum des pas **effectivement
  acceptés** doit diminuer sur tout l’horizon (`max_step_s`) et sur la
  partie pilotée après gel (`max_step_after_freeze_s`). Les dates de sortie
  et le contrôle adaptatif peuvent limiter le raffinement effectif.

Dans les essais, `stock_change_kg` donne la variation depuis le départ et
`stock_error_kg` l’écart signé à la cible. Un accroissement voulu du stock
peut ainsi être réalisé avec un écart à la cible proche de zéro.

Le code 0 et `accepted: true` indiquent le succès des deux grilles. Le
programme à réutiliser est alors `planning.program`. Le code 3 donne un
rapport de refus. `planning.verified` désigne uniquement le rejeu de réglage
dans `planning.trials`, même si la vérification plus fine échoue. Examiner
`verification` et `reason` avant tout usage. Un refus ne prouve pas
l’impossibilité de la restitution. Les erreurs d’entrée (code 2) et les
erreurs internes ou de disponibilité (code 1) sont signalées sur stderr.
L’empreinte `input_sha256` porte sur les octets reçus.

## Réviser une prévision

Repartir du programme accepté, en conserver une copie dans `previous_program`
et ne modifier dans `template` que les soutirages futurs. Cet exemple
augmente la demande finale de 3 à 3,5 kg/s en gardant la première minute.

```bash
python3 - "$d/case.json" /tmp/stock.json > /tmp/revision.json <<'PY'
import copy, json, sys
with open(sys.argv[1]) as source, open(sys.argv[2]) as output:
    case, result = json.load(source), json.load(output)
if not result["accepted"]:
    raise SystemExit("Programme initial refusé")
case["previous_program"] = result["planning"]["program"]
case["template"] = copy.deepcopy(case["previous_program"])
rates = case["template"]["boundary_profiles"]["mass_injection_kg_s"]
rates["C"]["points"][-1]["value"] = -3.5
json.dump(case, sys.stdout, sort_keys=True, separators=(",", ":"))
PY
"$b" stock /tmp/revision.json > /tmp/stock-revise.json
```

Sur ce réseau à deux conduites, chaque essai repart de l’état initial.
Les empreintes des historiques se comparent à grille constante. Le
[dispositif expérimental de reprise](../../../model/pilotage59.md) exige
trois liaisons et ne s’applique pas au fichier fourni. La confirmation du
programme et le contrôle sur grille fine repartent toujours de l’origine.

## Preuves indépendantes et limites

Le réseau prédéterminé comprend deux conduites horizontales de 1 km et
0,5 m de diamètre, une maille par conduite et un soutirage commun. Le gaz
parfait au repos à 5 MPa et 300 K donne un stock initial analytique de
`2 × π × 0,25² × 1 000 × 5 000 000 / (500 × 300)` kg. Le pas fixe de 10 s
sert au réglage, celui de 5 s au seul contrôle.

Jusqu’à 60 s les deux entrées passent de 0 à 1 kg/s et la demande de 0
à 2 kg/s. Sur les 120 s restantes, la masse nette intégrée vaut `60 q` kg,
où `q` est le débit net final en kg/s. À plages égales et poids 1 et 3, la
solution analytique de moindre correction répartit l’écart dans le rapport
3 à 1. Les deux témoins TR-BDF2 attendus sont fixés avant essai.

| Cas | Défaut avant correction (kg) | A finale (kg/s) | B finale (kg/s) | Décision attendue |
|---|---:|---:|---:|---|
| Demande finale 3 kg/s | −60 | 1,75 | 1,25 | Accepter |
| Révision à 3,5 kg/s depuis la proposition précédente | ≈ −30 | 2,125 | 1,375 | Accepter |

Un [test d’usage](../../../../../back/crates/gazflow-server/tests/stock_cli.rs)
demande aussi un stock initial augmenté de 12 kg, à 1 g près. L’entrée A est
plafonnée à 1,5 kg/s et le poids B passe à 12 pour garder le rapport 3 à 1
avant saturation. Le bilan impose alors 1,7 kg/s en B. Un autre test
plafonne les deux entrées à 1,1 kg/s, capacité insuffisante pour atteindre
la cible de départ.

Deux contre-épreuves testent le refus sur la seconde grille.

1. Avec des plafonds de 20 puis 10 s et des sorties tous les 10 s après
   le gel à 60 s, seul le passé est raffiné. Le maximum global diminue mais
   le maximum futur reste à 10 s. Le test exige le code 3 même si le stock
   est conforme sur les deux grilles.
2. Le témoin suivant reprend l’étude initiale avec Euler implicite et
   2,5 kg/s demandés à 60 s. Les rectangles à droite donnent une variation de
   stock de `−45 + 65 q` kg à 10 s et de `−45 + 62,5 q` kg à 5 s. Une
   correction exacte à 10 s donne `q = 45/65`. Elle laisse **−45/26 kg** sur
   la grille réservée. La commande doit refuser ce programme malgré un bilan
   numérique conforme et une restitution à 10 s.

## Résultats du 27 décembre 2026

Les huit tests de la commande passent. Le [rapport des trois simulations](resultats.json)
donne les empreintes des données et du binaire compilé avec le profil
`validation`. Chaque réglage compte sept essais, dont la confirmation à
10 s. Le contrôle à 5 s et, en replanification, le rejeu du programme
précédent s’ajoutent à ces essais. Le stock de départ vaut 13 089,969390 kg.

| Cas | Débits finaux A et B (kg/s) | Écart à 10 s (kg) | Écart à 5 s (kg) | Verdict |
|---|---|---:|---:|---|
| Demande finale 3 kg/s | 1,75 et 1,25 | −7,11 × 10⁻¹⁰ | −7,22 × 10⁻¹⁰ | Accepté |
| Demande révisée à 3,5 kg/s | 2,125 et 1,375 | +2,49 × 10⁻¹⁰ | +2,51 × 10⁻¹⁰ | Accepté |
| Contre-épreuve Euler | 2,269231 et 1,423077 | +1,29 × 10⁻¹⁰ | −1,730769 | Refusé |

Pour chaque grille, les empreintes des 60 premières secondes coïncident
avant et après révision. Sur les six rejeux du tableau, le défaut maximal
de bilan reste inférieur à 3,35 × 10⁻¹⁰ kg. La plus petite marge de pression
observée est de 489 436 Pa, arrondie par défaut. La marge de débit vaut
zéro au départ puisque les deux sources sont à leur borne basse.

### Reproduire les mesures

Avec les variables `d` et `b` définies plus haut, exécuter les tests et
produire un nouveau rapport.

```bash
cargo test --locked --profile validation -p gazflow-server --test stock_cli
python3 -B "$d/verify.py" "$b" > /tmp/stock59.json
```

Le [vérificateur](verify.py) recalcule les bilans attendus, vérifie les
consignes à 0,0002 kg/s près, le gel du passé, les marges, le nombre de pas,
les empreintes et le veto sur la grille réservée. Il consigne les SHA-256
du binaire et des entrées. Le contrôle analytique porte sur l’inventaire et
la répartition des débits. La seconde grille utilise le même moteur et les
mêmes équations. Ce banc ne mesure ni les pressions sur un réseau instrumenté,
ni la disponibilité des sources, ni la précision spatiale. Les
[réglages de GasLib-4197](../../transient/c05/stock58/README.md)
restent une campagne distincte.
Le [contrôle à deux grilles de la 1590](../../transient/c05/pilotage60/README.md)
emploie la même correction que ce pilote avec un adaptateur de simulations
externes pour le départ et les instruments du banc.
