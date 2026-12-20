# R08 · Reprise stationnaire de huit secteurs

Cette étude de développement reprend [G et les douze départs régulés](radial.md)
sur le réseau GasLib-4197. Les pressions proposées sont des hypothèses.
La nomination publique ne donne pas les consignes. Aucune valeur calculée
ici ne modifie les entrées de la journée C05.

## Résultats

| État stationnaire | Nœuds hors pression | Conduites hors pression |
|---|---:|---:|
| G | 669 | 1 967 |
| Régulateur 70 à 383 825 Pa | 656 | 1 916 |
| Puis 56 à 5 MPa | 656 | 1 897 |
| Puis 56 à 2,5 MPa | 656 | 1 897 |
| Puis 56 à 1,6 MPa | 646 | 1 897 |
| Huit secteurs supplémentaires | 545 | 1 570 |

Les deux premières zones comportent des boucles. L'amorce réutilise
les débits et multiplie les pressions des nœuds et de l'intérieur des
conduites par le rapport de la nouvelle consigne à l'ancienne pression
de sortie. Les paliers sont des initialisations successives du solveur stationnaire.

Le [lecteur](sectors.py) sépare ensuite les composantes aux stations et
aux régulateurs sans dérivation interne. Les six zones 107, 1221, 1174,
3019, 2848, 1304 et les deux zones couplées 1 et 1060 sont nommées par le
premier identifiant dans l'ordre lexicographique, par exemple `innode_107`.
Pour chaque zone on prend la moyenne entre le plus grand minimum nodal et
le plus petit des plafonds nodaux et des sorties de régulateur qui alimentent
la zone. La pression maximale des entrées observée sur l'état précédent est
ramenée à cette moyenne arrondie au Pa près. Le rapport obtenu sert à
initialiser toute la zone et à calculer les consignes aux entrées.

Trois adaptations ont été retenues après les essais de développement.

* Sur le secteur 1304, le minimum amont du 62 relève la borne basse
  à 801 325 Pa. Avec la première consigne du 60 à 801 325 Pa, le 62 tombe
  à 801 068 Pa et sort de ses limites. La consigne révisée de 1 001 325 Pa
  conserve son mode régulé.
* Le régulateur 10 reçoit le maximum des minima nodaux de la zone 1060,
  soit 701 325 Pa. Il reste fermé. Le 63 régule l'autre entrée.
* Le 58 reçoit la borne basse de la zone 1, soit 4 101 325 Pa.
  Le 65 est à 4 301 325 Pa. Avant cette dernière adaptation, l'itération
  de qualité échoue après 80 tours avec les deux variantes de réglage du 10.

Le résultat final supprime 101 dépassements nodaux et 327 dépassements de
conduite par rapport au palier à 1,6 MPa. Aucun autre identifiant n'entre
dans la liste. Les sept références flottantes sont conservées. Les contrôles
couvrent les nominations, le bilan, les modes et les pressions des entrées
réglées. Ils ne constituent pas une vérification de toutes les limites
techniques du réseau. La consigne centrale de 1 156 325 Pa du 56 demeure
refusée dans l'expérience antérieure. Le réseau reste hors pression.

## Reproduction

Utiliser un journal G accepté par le [lecteur de G](radial.py), le corpus
GasLib externe `DAT` et un répertoire neuf `OUT`. Les empreintes des trois
fichiers du corpus et des commandes de G sont vérifiées. Les journaux et
entrées intermédiaires restent hors dépôt. Depuis la racine du dépôt, sur
l'hôte disposant des quotas du projet, lancer les étapes dans l'ordre.

```sh
set -eu
a=scripts/r08-4197/sectors.py
for stage in r70 r56-5 r56-25 r56-16 sectors
do
  python3 -B "$a" "$DAT" "$G_LOG" "$OUT" "$stage"
  dir="$OUT/$stage"
  rc=0
  docker compose run --rm --no-deps -T -v "$dir/sector.json:/evidence/sector.json:ro" back \
    cargo test --locked --release -p gazflow-io --test r08_4197_sectors sector_restart \
    -- --ignored --exact --nocapture > "$dir/sector.log" 2>&1 || rc=$?
  printf '%s\n' "$rc" > "$dir/status"
  test "$rc" = 0
done
python3 -B "$a" "$DAT" "$G_LOG" "$OUT"
```

Le statut Cargo seul indique que le banc a produit son journal. La dernière
commande refuse une résolution en échec, un champ incomplet, une empreinte
d'amorçage différente, un écart de bilan ou un dépassement supplémentaire.
Elle exige la disparition des violations dans les huit secteurs et conserve
les violations du reste du réseau. La pression est vérifiée aux nœuds,
aux extrémités et dans les cellules de chaque conduite.

Pour vérifier les refus, exécuter ensuite
`python3 -B scripts/r08-4197/test_sectors.py "$DAT" "$G_LOG" "$OUT"`.
Les tests modifient des copies en mémoire des amorces, des références de
pression, des limites, d'une nomination et d'un mode d'appareil.

La [coupure de deux vannes](cut.md) applique ensuite des décisions
publiées du fichier CDF et mène aux [reprises cumulées](chain.md).
