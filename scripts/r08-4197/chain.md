# R08 · Reprises cumulées après J

Le [lecteur](chain.py) étend la [coupure de J](cut.md) en conservant
les commandes déjà vérifiées. Chaque état dépend du précédent. Un refus
ou un contrôle négatif arrête la chaîne. Le maillage, la nomination
`hot_2476`, le gaz et l’ancre de pression restent ceux de I.

## Présélection des secteurs

Le graphe de présélection retire les stations, les régulateurs sans
dérivation interne et les vannes ordinaires dont la fermeture est imposée
dans un groupe de décision unique du fichier `.cdf`. Le nom d’un secteur
est son premier identifiant dans l’ordre lexicographique. On retient les
secteurs terminaux ayant des soutirages, sans source ni appareil actif
interne. Toutes leurs entrées doivent être des régulateurs sans décision
CDF propre, avec deux pertes fixes de 75 000 Pa. La plage commune des
nœuds, plafonds de conduites et sorties des régulateurs doit être non vide.
Le banc ne commande que les fermetures touchant les secteurs choisis.
Les autres réglages continuent à relever de l’hypothèse partielle de J.

Le secteur `innode_114` concentre 83 nœuds et 157 conduites hors pression
dans J. Il comporte 207 nœuds, 194 conduites et 88 sorties pour
36 058,698 m³ normaux/h. La vanne 209 ferme la liaison avec le réseau
voisin. Les vannes 82 et 210 ferment deux chemins intérieurs. Leurs
groupes sont respectivement `dG_213`, `dG_95` et `dG_214`. La vanne 211
reste ouverte selon l’alternative `dG_37_d_1`. Les vannes 83, 84 et 206
restent ouvertes conformément aux groupes 96, 97 et 210.

Le milieu de la plage de 641 325 à 801 325 Pa vaut 721 325 Pa. Comme
pour J, la pression maximale observée aux entrées est ramenée à ce milieu.
Le même facteur est appliqué aux pressions du secteur et de ses conduites.
Les consignes d’essai aux brides aval des régulateurs 66, 71 et 97 sont ainsi
714 702,948 Pa, 721 325 Pa et 720 144,686 Pa, arrondies ici au millipascal.

Pour conserver les bilans massiques de l’amorce, les vannes nouvellement
fermées sont traitées dans l’ordre lexicographique de leur identifiant.
Chaque débit est transféré sur un chemin de longueur minimale en nombre
de liaisons, départagé par l’ordre du XML. Un régulateur peut porter un
débit plus faible, à condition de rester en sens direct ou à débit nul.
Dans le détour de la vanne 209, le débit du 4 diminue de 2,910 kg/s et
celui du 71 augmente d’autant. Le solveur recalcule ensuite les débits.

## Huit étapes retenues

Après la dernière étape, **400 nœuds et 1 201 conduites restent hors
pression**, soit 113 nœuds et 264 conduites de moins que dans J.
Les 14 vannes fermées incluent les deux de J. Aucune nouvelle violation
de pression n’apparaît sur cette chaîne. Les sept identifiants de référence
flottante sont conservés. Leur valeur numérique peut varier.

| Secteur ajouté | Vannes fermées en plus | Régulateurs ajoutés | Nœuds hors pression | Conduites hors pression | Pire sortie | Marge en Pa | Régulateurs hors limites |
|---|---|---|---:|---:|---|---:|---:|
| J | 382, 412 | 72, 73, 74 | 513 | 1 465 | 433 | −8 869 510 | 23 |
| 114 | 82, 209, 210 | 66, 71, 97 | 430 | 1 308 | 433 | −8 877 349 | 20 |
| 100 | 384 | 4 | 426 | 1 286 | 900 | −8 760 463 | 20 |
| 1061 | 174, 175 | 107 | 413 | 1 242 | 900 | −8 760 463 | 20 |
| 2664 | 409 | 114 | 411 | 1 235 | 924 | −8 687 596 | 19 |
| 2106 | 214 | 96 | 408 | 1 220 | 924 | −8 687 587 | 19 |
| 1081 | Aucune | 95 | 406 | 1 211 | 924 | −8 687 587 | 18 |
| 1181 | 68, 169, 377 | 93 | 402 | 1 203 | 924 | −8 687 587 | 18 |
| 2368 | 158 | 109 | 400 | 1 201 | 924 | −8 687 587 | 18 |

Les secteurs sont désignés par le numéro de leur premier `innode` dans
l’ordre lexicographique. Les numéros des sorties renvoient à `sink`.
La pire marge finale se trouve à `sink_924`, avec 9 508 912,15 Pa pour
un plafond de 821 325 Pa. La pression nodale la plus haute reste à
10 104 223,93 Pa sur `innode_2828` pendant toute la série.

### Aggravations à surveiller

Le bloc `impact` du rapport compare chaque résultat à son prédécesseur.
Ses observations sont séparées du critère local. Il compte notamment les
régulateurs que le solveur classe en `outside_technical_limits`. La baisse
du nombre de dépassements ne garantit pas une amélioration à chaque point.

* L’étape 114 aggrave la surpression de `sink_433` de 7 839,09 Pa. L’étape
  100 ramène ensuite la pression de cette sortie à 535 874,97 Pa. Le
  régulateur 91, déjà hors limites dans J, se ferme à l’étape 114 et
  repasse hors limites à l’étape 100.
* L’étape 2664 augmente la surpression de `sink_910` de 50 465,78 Pa.
  Le régulateur 95 entre dans la liste des appareils hors limites à
  l’étape 2106 et en sort à l’étape 1081. Les 18 appareils encore hors
  limites à la fin figuraient tous dans la liste de J.
* Les régulateurs 1, 3, 8 et 12 ont une dérivation interne et présentent
  un débit inverse pour un minimum XML nul. En valeur absolue, le débit
  du 8 passe de 197 985 à 202 924 m³ normaux/h entre J et la fin. Le
  lecteur calcule les débits volumiques avec la densité normale au nœud
  amont selon le sens observé. `near_zero_flow` distingue les écarts
  de signe de stations à débit quasi nul, sous le seuil massique de bilan.
  Ces écarts bruts restent dans le rapport.

## Deux variantes écartées après 2664

Les deux calculs convergent. Le critère de conservation des références
flottantes écarte les deux états. Chacun repart directement de 2664.
Leurs résultats ne sont pas cumulés dans le tableau.

* **2001** ferme la vanne 403 et règle le 91 à 1 101 325 Pa. Le nombre
  de dépassements descend à 409 nœuds et 1 231 conduites. Une huitième
  référence apparaît à `innode_3133`. Les débits des 40 et 78 restent nuls.
  Le 78 reste sur la frontière de fermeture à pleine ouverture. Son écart
  de pression aval à la pression amont diminuée des pertes passe de
  −1,86 × 10⁻⁹ à +1,86 × 10⁻⁹ Pa. Le signe à l’échelle de l’arrondi
  change le test strict de dépendance de pression. Cette sensibilité
  numérique ne démontre aucune impossibilité physique.
* **2716** ferme les vannes 421 et 422 et règle le 100 à 1 156 325 Pa.
  On observe 407 nœuds et 1 217 conduites hors pression. La référence
  `innode_2274` disparaît. Les régulateurs 110 et 100 passent du débit nul à
  0,233187 kg/s. Le 100 régule et le 110 entre dans la liste des appareils
  hors limites. Le contrôle des îlots tient compte d’une consigne explicite
  sur une sortie en transit, exige le mode régulé, une chute interne
  positive et une erreur inférieure ou égale à 1 Pa. Le contrôle des
  transits sans consigne reste inchangé.

## Reproduction

Utiliser le corpus externe `DAT`, le journal `I_LOG` et le répertoire
`J_OUT` de la [fiche J](cut.md). Choisir un répertoire absolu neuf `ROOT`
hors dépôt. Depuis la racine du dépôt, exécuter les commandes suivantes.

```sh
set -eu
a=scripts/r08-4197
python3 -B "$a/test_chain.py" "$DAT" "$I_LOG" "$J_OUT"
run_r08_sector() {
  sector=$1
  shift
  dir="$ROOT/$sector"
  python3 -B "$a/chain.py" "$DAT" "$I_LOG" "$J_OUT" "$ROOT" "$@" "$sector" prepare \
    > /dev/null || return 1
  status=0
  docker compose run --rm --no-deps -T -v "$dir/sector.json:/evidence/sector.json:ro" back \
    cargo test --locked --release -p gazflow-io --test r08_4197_chain chain_restart \
    -- --ignored --exact --nocapture > "$dir/sector.log" 2>&1 || status=$?
  printf '%s\n' "$status" > "$dir/status" || return 1
  test "$status" = 0 || return 1
  python3 -B "$a/chain.py" "$DAT" "$I_LOG" "$J_OUT" "$ROOT" "$@" "$sector" > "$dir/report.json"
}

set --
for name in innode_114 innode_100 innode_1061 innode_2664
do
  run_r08_sector "$name" "$@"
  set -- "$@" "$name"
done
for name in innode_2001 innode_2716
do
  rc=0
  run_r08_sector "$name" "$@" || rc=$?
  test "$rc" = 2
  python3 -B "$a/test_chain.py" "$DAT" "$I_LOG" "$J_OUT" "$ROOT" "$@" "$name"
done
for name in innode_2106 innode_1081 innode_1181 innode_2368
do
  run_r08_sector "$name" "$@"
  set -- "$@" "$name"
done
python3 -B "$a/test_chain.py" "$DAT" "$I_LOG" "$J_OUT" "$ROOT" "$@"
```

Le lecteur reconstruit les étapes déjà calculées, refuse les amorces
altérées et vérifie l’empreinte des commandes précédentes. Il prépare
uniquement le dernier secteur demandé. Le même binaire K sert à toutes
les étapes. Conserver les journaux des essais refusés.

Le critère de J s’applique aux secteurs cumulés, avec au moins une entrée
en régulation active par secteur. Toute nouvelle violation de pression
écarte l’effet recherché. Le lecteur rend 0 si le critère local est
satisfait, 2 sur refus ou critère manqué et 1 pour une preuve incohérente.
Ces résultats stationnaires ne valident ni la totalité des décisions
publiées ni la tenue de la journée C05. Sources et attribution GasLib
dans la [fiche A/B](README.md).
