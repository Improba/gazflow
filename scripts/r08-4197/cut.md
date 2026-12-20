# R08 · Deux fermetures autour de sink_517

Dans [l’état stationnaire I](sectors.md), la plus mauvaise marge nodale
vaut **−8 873 616,65 Pa**. La pression absolue à `sink_517` atteint
9 574 941,65 Pa pour une plage de 301 325 à 701 325 Pa. Les 545 écarts
nodaux sont des surpressions. La sortie soutire 102,455065152 m³ normaux/h
sur `pipe_1753`. Aucun détendeur ne se trouve sur ce tronçon terminal.

## Ce que les bornes démontrent

La composante passive de `sink_517` comprend 886 nœuds, dont 151 en
surpression. Le minimum de `innode_1067` vaut 1 401 325 Pa. Le plafond
de `sink_517` vaut 701 325 Pa. Ces seules bornes excluent une **pression
uniforme** sur la composante. Une pression variable reste possible en
principe, car le relief et les pertes interviennent dans les conduites.
On ne peut donc pas conclure à l’incompatibilité de la nomination.

Les régulateurs 72, 73 et 74 sont en fermeture automatique dans I, à
débit nul. Les apports au secteur étudié passent par `valve_382` en sens
inverse (1,083576 kg/s) et `valve_412` en sens direct (0,922384 kg/s).
Agir seulement sur la consigne des régulateurs laisserait les deux chemins
d’alimentation ouverts.

## Une commande partielle à tester

Le fichier `GasLib-4197-v1-20211129.cdf` impose la fermeture des vannes
382 et 412 dans les groupes `dG_371` et `dG_388`. Les vannes 32 et 381
restent ouvertes selon `dG_54` et `dG_370`. Le [lecteur Python](cut.py)
vérifie ces quatre décisions et l’empreinte du fichier. Les trois régulateurs
sont absents des groupes de décision. Les consignes de J sont des hypothèses
de simulation. Le reste des commandes de I est conservé. Cette étude ne
valide pas le fichier complet. En particulier, `dG_191` cite `valve_22`,
identifiant absent du réseau XML.

Chaque fermeture seule laisse un chemin passif vers `innode_1067`.
Les deux coupures délimitent un secteur de 140 nœuds, 140 conduites
et une vanne intérieure, sans source. Les 33 sorties totalisent
8 687,876 m³ normaux/h pour `hot_2476`. Les trois régulateurs sont alors
les seules entrées. Leurs débits maximaux publiés dépassent chacun le
soutirage total. La plage commune de présélection va de 301 325 à 701 325 Pa
absolus. Ces contrôles ne résolvent pas les équations hydrauliques.

| Entrée | Plafond de débit en m³ normaux/h | Consigne aval en Pa absolus |
|---|---:|---:|
| `controlValve_72` | 36 000 | 501 325,000 |
| `controlValve_73` | 54 000 | 500 072,782 |
| `controlValve_74` | 10 000 | 496 975,488 |

Le milieu de la plage commune est appliqué à la plus haute des trois
pressions de sortie relevées dans I. Le même facteur multiplie les autres
pressions du secteur, y compris les pressions internes des conduites.
Les consignes utilisent les valeurs non arrondies. Pour amorcer J, les
apports des vannes 382 et 412 sont redirigés respectivement par les
régulateurs 72 et 74. Une recherche en largeur emprunte un chemin passif
de chaque côté de ces appareils et corrige les débits selon le sens XML.
Le 73 débute à débit nul. Cette amorce conserve les bilans massiques.
La répartition finale relève du solveur.

## Vérification et reproduction

Le critère local exige la disparition des 32 dépassements nodaux et
105 dépassements de conduite du secteur, sans apparition ailleurs.
Le lecteur contrôle le service, les bilans, les sept références flottantes,
les commandes antérieures, les pressions des brides, les pertes fixes et
les limites de débit locales avec la densité normale du mélange amont.
Les deux vannes fermées doivent avoir un débit nul et tenir le différentiel
maximal de 12 MPa. Au moins une entrée doit réguler en débit direct avec
une erreur de consigne inférieure ou égale à 1 Pa. Les autres peuvent être
en fermeture automatique si leur pression aval excède leur consigne.
Les deux composantes issues de la séparation ont des soutirages. Le lecteur
vérifie que la coupure ne modifie ni les huit îlots candidats ni l’échelle
de débit utilisée pour contrôler leurs références.

Depuis la racine du dépôt, utiliser le corpus externe `DAT`, le journal
`I_LOG` de la dernière étape validée par [sectors.py](sectors.py) et
un répertoire absolu neuf `OUT` hors dépôt. Le corpus, les amorces et
les journaux restent hors dépôt.

```sh
set -eu
a=scripts/r08-4197
python3 -B "$a/test_cut.py" "$DAT" "$I_LOG"
python3 -B "$a/cut.py" "$DAT" "$I_LOG" "$OUT" prepare
rc=0
docker compose run --rm --no-deps -T -v "$OUT/sector.json:/evidence/sector.json:ro" back \
  cargo test --locked --release -p gazflow-io --test r08_4197_cut cut_restart \
  -- --ignored --exact --nocapture > "$OUT/sector.log" 2>&1 || rc=$?
printf '%s\n' "$rc" > "$OUT/status"
test "$rc" = 0
python3 -B "$a/test_cut.py" "$DAT" "$I_LOG" "$OUT"
python3 -B "$a/cut.py" "$DAT" "$I_LOG" "$OUT" > "$OUT/report.json"
```

Le lecteur rend 0 pour un effet local établi, 2 pour un critère non
satisfait ou un refus explicite du solveur, 1 pour une preuve incohérente.
Conserver le rapport et le journal dans tous les cas. Un échec numérique
ne démontre aucune impossibilité physique. La faisabilité globale et la
journée C05 restent hors du champ de J.

Sources, licence et attribution GasLib dans la [fiche A/B](README.md).

## Résultat de J

La pression de `sink_517` descend à **503 453,72 Pa absolus**, soit
197 871,28 Pa de marge au plafond. Les 72, 73 et 74 régulent aux trois
consignes avec respectivement 2 364,079, 5 734,270 et 589,527 m³ normaux/h.
Les deux vannes fermées ont un débit nul. Leurs marges au différentiel
maximal valent 3,090 et 3,104 MPa. Les 32 écarts nodaux et 105 écarts
de conduite disparaissent sans nouveau dépassement. Les sept références
flottantes sont conservées.

Il reste **513 nœuds et 1 465 conduites hors pression**. La pire marge
nodale se trouve à présent à `sink_433`, avec −8 869 510,32 Pa.
Le critère local est satisfait pour J. La contribution de chaque fermeture
ou de chaque réglage pris isolément n’a pas été mesurée.
