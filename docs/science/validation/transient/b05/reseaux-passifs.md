# Référence numérique indépendante sur deux réseaux passifs TRR154

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

Trois calculs sur 24 h concordent pour GasLib-11 avec les frontières brutes de TRR154 échantillonnées toutes les 60 s. Pour GasLib-40, les deux codes quittent le domaine commun avant la fin de la journée avec les frontières brutes. Un témoin distinct conserve tous les soutirages du 40 et relève les trois pressions d’alimentation selon une règle stationnaire explicite. Il permet de comparer les deux trajectoires sur 24 h.

## Entrées et modèle commun

Les fichiers `.net` GasLib et les deux paires `.bcd`/`.state` TRR154 sont vérifiés par leurs SHA-256. Les trois pressions d’entrée de chaque `.bcd` sont constantes. La recette lit les valeurs en `bar` comme pressions absolues, avec 1 bar = 100 000 Pa, suivant la convention du rejeu TRR154 existant. Les trois soutirages sur le 11 et les 29 sur le 40 sont signés négativement dans les fichiers, en `kg_per_s`. Le code les conserve comme injections massiques signées en kg/s et les interpole linéairement entre les 1 441 instants de 0 à 86 400 s. Les frontières et leurs unités sont contrôlées à la lecture, puis rapprochées des valeurs initiales. [Inventaire et empreintes TRR154](README.md) · [Données et rapport des auteurs](https://www.trr154.fau.de/transient-data/) · [Fichiers de réseaux GasLib](https://gaslib.zib.de/data.html)

Les deux réseaux sont plats. Les longueurs, diamètres et rugosités des 8 conduites du 11 et des 39 du 40 sont conservés. Les deux stations du 11 et les six du 40 deviennent des jonctions équipressions, en cohérence avec leur hausse initiale presque nulle dans ces fichiers. La recette vérifie une hausse absolue inférieure à 0,01 Pa. La vanne `V01_N01_N03` du 11, fermée avec débit nul à l’état initial, est retirée. Les soutirages et pressions imposées restent associés aux nœuds d’origine via leurs alias. Les courbes et contraintes des stations, la consommation de combustible et le débit des ouvrages remplacés sont hors du modèle commun.

Le gaz homogène idéal est isotherme à 288,15 K et la célérité isotherme vaut 340 m/s. La relation `p = c²ρ` fixe R à c²/T. L’équation de quantité de mouvement conserve l’inertie, sans terme convectif ni gravité. Pour chaque conduite, le facteur de Darcy pleinement rugueux `λ = [2 log₁₀(3,7D/k)]⁻²` reste constant durant l’essai. GazFlow reçoit le même facteur effectif au moyen de sa fermeture de test `PipeFriction::Constant` et de l’efficacité par conduite. Les deux méthodes recalculent leur équilibre compatible avec ce modèle et utilisent l’état TRR154 comme amorce. La différence initiale avec le fichier public est mesurée séparément. Elle ne sert pas au calcul des écarts de trajectoire entre les deux implémentations.

## Deux discrétisations indépendantes

La référence Python assemble des volumes de contrôle autour des points de pression. Au voisinage d’une jonction, le volume affecté à la pression commune est la somme des demi-volumes adjacents. Les inconnues de débit sont situées aux centres des cellules de conduite. Sur un segment de longueur `h`, de diamètre `D` et de section `A`, on intègre

```text
dp_i/dt = c² / V_i · (injection_i + somme des flux entrants − somme des flux sortants)
dq/dt   = −A · (p_droite − p_gauche) / h − λ c² q |q| / (2 D A p_moyenne).
```

Le débit de port est reconstruit avec l’accumulation de son demi-volume. Le code calcule indépendamment son équilibre initial par une résolution mixte en `p²` et `q` avec la loi stationnaire intégrée, puis résout la trajectoire par Radau IIA avec le Jacobien creux explicite. Les tests vérifient, sur une conduite, le résultat stationnaire fermé, le débit d’accumulation et le Jacobien, ainsi que le signe de la mesure de phase. GazFlow utilise le schéma en boîtes et TR-BDF2 à pas imposé. Les équations discrètes, la résolution d’équilibre et le solveur temporel sont distincts.

Les mailles maximales et les pas imposés GazFlow sont de 5 000 m et 60 s, 2 500 m et 30 s, puis 1 250 m et 15 s. Le pas maximal de Radau suit ces mêmes valeurs avec contrôle interne `rtol=2e-8`, `atol=2e-10` sur les variables mises à l’échelle. Une restitution toutes les 300 s, incluant t = 0, compare la pression des nœuds libres, le débit signé des deux bouts de chaque conduite et le stock total. Le bilan rappelle l’écart entre variation du stock et masse frontière intégrée. Sur 24 h, la phase et l’amplitude sont calculées sur le premier harmonique, avec retrait de la valeur moyenne et du dernier point répété dans la projection. Le rapport donne aussi les normes ponctuelles et quadratiques en SI et les écarts entre raffinements.

Le [contrat des contrôles](network-contract.json) fixe les seuils descriptifs avant l’essai. Les écarts absolus sont contrôlés à 5 000 Pa, 0,5 kg/s et 5 000 kg, la phase à 0,05 rad et l’amplitude à 5 %. Les amplitudes de référence inférieures à 100 Pa, 0,05 kg/s ou 100 kg selon l’observable sont écartées du calcul de phase et d’amplitude. Le résidu du bilan signé est borné à 0,01 kg aux sorties communes. Le domaine commun s’arrête au premier Mach isotherme de 0,20. Radau localise cet instant par un événement continu. GazFlow l’encadre entre deux pas acceptés. Ces bornes de comparaison concernent ce banc sur des réseaux passifs.

## GasLib-40, témoin avec soutirages bruts et pressions relevées

L’écran stationnaire utilise l’instant où tous les soutirages publiés culminent, à 21 600 s. Il résout le système pour `p²` avec les frontières brutes, y compris si certains carrés de pression calculés sont négatifs. Pour le témoin, il cherche l’ajout commun en `p²` aux trois pressions d’alimentation qui rend le calcul stationnaire au pic compatible avec un plancher de 2 MPa et Mach ≤ 0,16 aux extrémités de conduite. L’ajout positif minimal est arrondi au quantum supérieur de 10¹⁰ Pa². Le décalage d’un même carré de pression à tous les nœuds préserve les débits de cet équilibre stationnaire, car seules les différences de carrés de pression interviennent.

Le calcul brut donne un carré minimum de pression de −5,00031668 × 10¹² Pa² dans cet écran au pic. La règle donne un ajout de 9,01 × 10¹² Pa² et des pressions d’alimentation qui passent de 6,700 à 7,341662 MPa dans le témoin. Les profils de soutirage, leurs amplitudes et calendriers restent ceux de TRR154. Le témoin relève les frontières de pression et constitue un cas numérique distinct.

## Résultats sur le noyau `bdd13c7`

Le débit signé du fichier initial est cohérent avec l’orientation `from`→`to` des conduites. Le contrôle aux extrémités donne des résidus maximaux en pression de 0 Pa sur le 11 et 2,37 × 10⁻⁷ Pa sur le 40. Le bouclage des débits avec les injections nodales du fichier donne 3,55 × 10⁻¹⁵ et 6,48 × 10⁻¹³ kg/s. Après recalcul avec la fermeture commune, la variation maximale par rapport aux pressions initiales publiques vaut respectivement 86,80 et 350,96 kPa pour les deux variantes brutes. Cette variation caractérise le changement de modèle, elle ne mesure pas l’écart entre les deux implémentations.

| Cas sur 24 h | Mailles | Pas GazFlow | Pression max (Pa) | Débit de port max (kg/s) | Stock max (kg) | Phase max (rad) | Erreur relative d’amplitude max |
|---|---:|---:|---:|---:|---:|---:|---:|
| 11, grossier | 88 | 1 440 | 62,36 | 9,657 × 10⁻⁴ | 23,115 | 2,936 × 10⁻⁴ | 3,225 × 10⁻⁴ |
| 11, moyen | 176 | 2 880 | 15,58 | 2,412 × 10⁻⁴ | 5,774 | 7,339 × 10⁻⁵ | 8,050 × 10⁻⁵ |
| 11, fin | 352 | 5 760 | 3,90 | 6,030 × 10⁻⁵ | 1,444 | 1,835 × 10⁻⁵ | 2,013 × 10⁻⁵ |
| 40 relevé, grossier | 244 | 1 440 | 773,23 | 2,903 × 10⁻³ | 71,299 | 6,914 × 10⁻⁴ | 4,822 × 10⁻⁴ |
| 40 relevé, moyen | 466 | 2 880 | 194,53 | 7,766 × 10⁻⁴ | 19,065 | 1,737 × 10⁻⁴ | 1,218 × 10⁻⁴ |
| 40 relevé, fin | 910 | 5 760 | 51,74 | 2,687 × 10⁻⁴ | 4,935 | 4,624 × 10⁻⁵ | 3,240 × 10⁻⁵ |

Les six trajectoires de chaque code couvrent les 289 sorties des deux journées complètes et satisfont les seuils de comparaison. Le défaut de stock maximal aux sorties communes vaut 5,04 × 10⁻⁵ kg pour GazFlow et 2,70 × 10⁻⁸ kg pour la référence. GazFlow rapporte une factorisation numérique par simulation complète. Sur le 11, les deux codes calculent à `exit02` une pression sous le minimum de 4 MPa des données GasLib. Le premier échantillon concerné est à 3 900 s et le minimum vaut environ 3,802 MPa à 28 800 s. Sur le 40 relevé, les échantillons restent dans les bornes nodales de pression publiées.

| 40 brut | Sortie Mach 0,20 Radau (s) | Encadrement GazFlow (s) | Dernier instant accepté GazFlow (s) | Écart max de pression du préfixe (Pa) | Débit max (kg/s) | Stock max (kg) |
|---|---:|---:|---:|---:|---:|---:|
| Grossier | 21 519,34 | [21 420, 21 480] | 22 020 | 12 741,45 | 1,182 × 10⁻² | 53,129 |
| Moyen | 21 401,52 | [21 360, 21 390] | 21 885 | 4 705,44 | 3,411 × 10⁻³ | 14,108 |
| Fin | 21 356,75 | [21 345, 21 360] | 21 825 | 1 377,35 | 8,039 × 10⁻⁴ | 3,660 |

Le préfixe commun du 40 brut va jusqu’à 21 300 s sur les trois grilles. Le pire écart de pression du préfixe se situe à `sink_12` à cet instant. La grille grossière dépasse la borne de 5 kPa. Avec la grille fine, l’événement Radau tombe dans l’encadrement GazFlow. Le calcul GazFlow poursuit ensuite jusqu’à l’échec du critère subsonique dans `pipe_18`. Le préfixe n’a pas duré une période complète, donc les métriques d’amplitude et de phase restent indisponibles. Les limites nodales publiées sont tenues sur les échantillons du préfixe commun.

## Reproduire les calculs

Depuis la racine du dépôt, disposer des fichiers épinglés dans le [manifeste](sources.json), des deux topologies GasLib installées par `scripts/fetch-import-corpus.sh` et de Python avec NumPy 2.4.3 et SciPy 1.17.1. Les originaux et trajectoires générées vont dans des répertoires locaux hors dépôt. La commande `--save-to` exige un nouveau répertoire et ne crée les pièces qu’après vérification de leur empreinte et de leur contenu. Pour réutiliser les pièces locales, remplacer `--fetch` par `--files /chemin/vers/les/fichiers`.

```sh
b05=docs/science/validation/transient/b05
sorties="$(mktemp -d)"
trr154="$sorties/originaux"
python3 "$b05/verifier-sources.py" --fetch --save-to "$trr154"
mkdir "$sorties/witness"
chmod a+rwX "$sorties" "$sorties/witness"
export OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1
python3 "$b05/network-test.py"
for n in 11 40; do
  python3 "$b05/network-input.py" --size "$n" --trr154 "$trr154" \
    --network "back/dat/GasLib-${n}-v1-20211130.net" \
    --output "$sorties/case-$n.json"
  for grille in coarse medium fine; do
    python3 "$b05/network-reference.py" "$sorties/case-$n.json" \
      "$grille" "$sorties/ref-$n-$grille.json"
  done
done
python3 "$b05/network-pressure-screen.py" "$sorties/case-40.json" "$sorties/case-40-witness.json"
for grille in coarse medium fine; do
  python3 "$b05/network-reference.py" "$sorties/case-40-witness.json" \
    "$grille" "$sorties/witness/ref-40-$grille.json"
done
```

Compiler et exécuter GazFlow dans Docker. La commande accepte le résultat tronqué du 40 brut uniquement si le rapport partiel a été écrit. Le test du comparateur contrôle ensuite son statut et son préfixe.

```sh
docker compose run --rm --no-deps -T -v "$sorties:/results" back sh -euc '
  cargo --config profile.dev.package.gazflow-core.opt-level=2 build --locked \
    -p gazflow-core --example b05_passive_network
  run=target/debug/examples/b05_passive_network
  for grid in coarse medium fine; do
    "$run" /results/case-11.json "$grid" "/results/gf-11-$grid.json"
    "$run" /results/case-40.json "$grid" "/results/gf-40-$grid.json" \
      || test -s "/results/gf-40-$grid.json"
    "$run" /results/case-40-witness.json "$grid" "/results/witness/gf-40-$grid.json"
  done
'
python3 "$b05/network-compare.py" "$sorties/case-11.json" "$sorties" "$sorties/report-11.json"
python3 "$b05/network-compare.py" "$sorties/case-40.json" "$sorties" "$sorties/report-40-raw.json" \
  --allow-prefix || { test "$?" -eq 2 && grep -q truncated_domain "$sorties/report-40-raw.json" || exit 1; }
python3 "$b05/network-compare.py" "$sorties/case-40-witness.json" "$sorties/witness" \
  "$sorties/report-40-witness.json"
```

Le code 2 accompagné d’un rapport `truncated_domain` caractérise le préfixe du 40 brut. Le comparateur vérifie le contrat figé, les pressions imposées et la présence de la sortie de domaine dans chaque code. Le rapport conserve les dates d’arrêt, les plages en Mach, les écarts du préfixe et les empreintes des trajectoires. Les limites de pression GasLib aux nœuds sont vérifiées a posteriori et ne sont pas imposées par les modèles passifs. Les bornes de débit en volume normal du réseau d’origine demandent une convention de conversion distincte et ne sont pas confrontées dans cette recette.
