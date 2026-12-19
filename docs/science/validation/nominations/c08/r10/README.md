# R10 · Que livre le réseau de 3 + 5 kg/s après une coupure ?

Le [dimensionnement C08](../README.md) demande 7 kg/s en année 5, soit
7,7 kg/s avec réserve. Cette étude complémentaire demande directement
8 kg/s sans réserve. Elle reprend la géométrie initiale, les deux minima de
pression, le pas relatif de 1/40 et les tolérances de C08. Les données sont
synthétiques. La [projection GasLib-11](../README.md#projection-des-données-publiques)
vérifie séparément une extraction de bornes sur un corridor en série.
Le réseau parallèle ne dérive pas de cette projection.

## Reproduire et interpréter un résultat

Depuis la racine du dépôt avec Python 3.10 ou plus récent et le service
backend de validation. Le [protocole](criteria.md) indique les valeurs
attendues avant mesure. Commencer par vérifier la référence et les quatre
tests existants, puis exporter les études dans un dossier neuf hors dépôt.

```bash
set -eu
d=docs/science/validation/nominations/c08/r10
OUT=$(mktemp -d)
printf '%s\n' "$OUT"
python3 -B "$d/../verifier-cas.py"
python3 -B "$d/reference.py"
python3 -B "$d/test_r10.py"
docker compose run --rm --no-deps -T back cargo test --locked --release \
    -p gazflow-study --test reinforcement -- --test-threads=1
for name in r10_export r10_precise
do
    run="$OUT/$name"
    mkdir "$run"
    rc=0
    docker compose run --rm --no-deps -T back cargo test --locked --release \
        -p gazflow-study --test reinforcement "$name" \
        -- --ignored --exact --nocapture --test-threads=1 \
        > "$run/r10.log" 2>&1 || rc=$?
    printf '%s\n' "$rc" > "$run/r10.status"
    verdict=0
    python3 -B "$d/verify.py" "$run" > "$run/r10.json" || verdict=$?
    printf '%s\n' "$verdict" > "$run/verification.status"
    test "$verdict" -ne 1 || exit 1
    python3 -B "$d/test_r10.py" "$run"
done
test "$(cat "$OUT/r10_precise/verification.status")" -eq 0
```

Le premier essai utilise la convergence relative de 10⁻⁸ du solveur.
La [contre-épreuve](precision.md) applique 10⁻¹¹ à cette seule option.
Chaque dossier garde son propre verdict, y compris si la seconde mesure passe.

Le test Rust sérialise les sorties de `reinforcement::compare`, y compris
les refus. Le [lecteur](verify.py) valide les empreintes des critères et du
calcul indépendant, le code de sortie et les quatre études complètes. Il
renvoie 1 si la preuve est invalide, 2 si une pression des essais refusés
s'écarte de la référence de plus de 0,01 Pa et 0 si le contrôle est conforme.
Une non-conformité de code 2 conserve les mesures et les écarts dans le
rapport. Les valeurs sont contrôlées indépendamment de la loi choisie.
Les trois contrôles analytiques se lancent sans journal. Le quatrième
modifie en mémoire des copies des mesures pour éprouver le lecteur.

Dans `r10.json`, choisir la loi et le minimum de pression dans `studies`.
Les trois entrées `cases` couvrent le nominal, puis la perte de a et
celle de b. Lire `upper` pour la coupe de graphe, `verified` pour la
meilleure livraison vérifiée sur grille, `flows` pour sa répartition et
`unserved` pour l’intervalle de demande non servie. `first_violations`
donne les écarts signés du premier essai refusé, en Pa ou kg/s suivant
l’unité. `preceding_exit_pa` conserve la pression du dernier refus avant
le témoin. Le journal contient le détail de chaque essai.

## Résultat du 18 décembre 2026

**Essai initial non conforme au seuil de pression.** Le test Rust a
abouti et les quatre tests classiques de renforcement passent. Le lecteur
retrouve les douze témoins et les 217 rejets physiques, dont le double
motif prévu à 8 kg/s. Les pressions de douze rejets dépassent néanmoins
la tolérance de 0,01 Pa par rapport à la référence. Tous concernent le
minimum haut. Sous Colebrook-White, six surviennent sans a et cinq sans b.
Sous Nikuradse, un survient sans a. L'écart maximal atteint 0,023543 Pa
à 1,35 kg/s sous Colebrook-White sans b. Le code de lecture vaut 2.
Journal de SHA-256
`c1a1ff86338786fe2dc6a57d9fd284baf35c8a7be44f3b5be6209feedcaad1f9`.

**Contre-épreuve à 10⁻¹¹ conforme.** La [seconde résolution](precision.md)
retrouve les douze livraisons et les 217 refus. L’écart maximal sur les
pressions vaut 3,912 × 10⁻⁸ Pa, sous la même limite de 0,01 Pa. Les deux
lectures ont chacune passé quatre tests du lecteur. Cette observation ne
modifie pas le réglage par défaut. Le journal de la seconde résolution a
pour SHA-256 `63ea00486dcef211ad3f0d6502dc3e1e6724369f7beb2d9ba1e649e7a2866551`.

| Minimum de sortie (Pa abs.) | Loi | Nominal | Sans a | Sans b | Pire déficit sur 8 kg/s |
| --- | --- | ---: | ---: | ---: | ---: |
| 4 800 000 | Colebrook-White | 7,8 | 5 | 3 | 5 |
| 4 800 000 | Nikuradse | 8 | 5 | 3 | 5 |
| 4 999 000 | Colebrook-White | 0,8 | 0,5 | 0,3 | de 5 à 7,7 |
| 4 999 000 | Nikuradse | 0,8 | 0,5 | 0,3 | de 5 à 7,7 |

Le tableau donne les livraisons vérifiées sur grille en kg/s. Dans tous
les cas les coupes valent respectivement 8, 5 et 3 kg/s. Sous
Colebrook-White à 8 kg/s, la pression de 4 910 941,12 Pa dépasse le
minimum bas. La conduite b dépasse pourtant sa limite de 0,00117441 kg/s.
Le débit de 7,8 kg/s laisse un déficit nominal compris entre zéro et
0,2 kg/s. Le partage exact de 3 et 5 sous Nikuradse permet 8 kg/s à
4 911 152,73 Pa. Ces deux résultats ont des lois de frottement distinctes.

Avec le minimum haut, chaque cas conserve 36 refus avant d'atteindre
sa première livraison vérifiée. Le déficit nominal est alors compris
entre zéro et 7,2 kg/s. Sans a, il se situe entre 3 et 7,5 kg/s.
Sans b, il se situe entre 5 et 7,7 kg/s. Ces intervalles larges
s'expliquent par la relaxation des contraintes de pression dans le
graphe et par le pas de la grille. Le déficit ferme de 4 kg/s du C08
initial concerne une demande de 7 kg/s et un autre horizon.

## Calcul indépendant

La [référence](reference.py) inverse la perte de charge isotherme d’un
gaz parfait dans chaque conduite horizontale. Elle cherche par dichotomie
la pression de livraison qui donne le débit demandé. La solution de
chaque branche s’obtient explicitement pour une pression donnée. Avec
`S = πD²/4`, `R = 8,31446261815324 / 0,01604246` J/(kg K), `λ` le
facteur de Darcy, `ε` la rugosité et `μ` la viscosité dynamique,

```text
Y = q √λ = S √[(p₀² − p²) D / (L R T)]
q = −2 Y log₁₀[ε / (3,7 D) + 2,51 π D μ / (4 Y)]
```

La seconde égalité élimine le nombre de Reynolds de Colebrook-White.
La viscosité de Lee, Gonzalez et Eakin utilise la densité à la pression
moyenne `2(p₀ + p − p₀p/(p₀+p))/3`. Pour la loi de Nikuradse, le terme
en μ disparaît. Chaque débit contrôlé reste turbulent. Le modèle et les
constantes sont communs au calcul stationnaire et au contrôle indépendant.
Les deux méthodes de résolution diffèrent. Aucune mesure de terrain
n’intervient.

Les refus du vérificateur de nomination contiennent les pressions aux
frontières et les seules marges violées. On contrôle donc chaque motif
de refus et sa valeur. Les débits complets des branches sont contrôlés
sur les points vérifiés. Les autres débits de branche des essais refusés
restent des prédictions de la référence.

### Deux vérifications manuelles

Pour Colebrook-White, à 5 kg/s sur b seule, la référence donne
4 910 983,28 Pa en sortie. À cette même pression, a transporterait
2,998121 kg/s. Les deux conduites en parallèle livreraient donc environ
7,998121 kg/s au plafond de b. Ce point hors grille explique l'écart
entre le plafond de graphe et le meilleur témoin sur grille.

Pour le minimum de 4 999 000 Pa, évaluer la formule de chaque branche à
cette pression donne au total 0,843359 kg/s sous Colebrook-White et
0,852480 kg/s sous Nikuradse. Ces évaluations analytiques ne remplacent
aucune borne du rapport. Pour les retrouver, lancer depuis la racine
avec la variable de chemin définie plus haut

```bash
(cd "$d" && python3 -B - <<'PYTHON'
from reference import LAWS, flows, point, raw
pipes = raw["original"]
pb = point(5, LAWS[0], {"b":pipes["b"]})["p"]
print(pb, flows(pb, LAWS[0], pipes))
for law in LAWS:
    print(law, sum(flows(4999000, law, pipes).values()))
PYTHON
)
```

## Variante active

La [recette C08 avec station](../active/README.md) traite deux machines
alternatives sur une conduite commune. Elle compare à service identique
les coûts de deux blocs de 100 h en nominal. Les plafonds de cette étude
incluent une limite de 8 kg/s sur l’entrée brute. Le débit utile diminue
du combustible de la station. Les machines a et b de ce cas sont sans
rapport avec les deux conduites indépendantes étudiées ici.

Le rapport de SHA-256
`e4b803fce8544ebf7a35d15059934557a5359498231fd0e0cd5d70353a2d1092`
passe le [contrôle actif](../active/verify.py). Les 55 études et
74 commandes donnent au plus 0,000246 Pa d'écart à la référence. En
année 5, à 7 kg/s demandés et 7,7 avec réserve, la perte de la machine b
laisse 6,54 kg/s vérifiés avec le diamètre de 0,20 m. Porter le diamètre
à 0,22 m donne 7,98 kg/s. Le débit non servi, compris entre 0 et
0,46 kg/s sur la grille initiale, est alors nul. Le coût actualisé nominal passe de
13 340,60 € à 12 533,40 € sous les hypothèses du témoin. Une coupure
de l'entrée, de la conduite ou de la station supprime pourtant tout le
service dans les deux variantes. Le pire déficit reste de 7 kg/s.
