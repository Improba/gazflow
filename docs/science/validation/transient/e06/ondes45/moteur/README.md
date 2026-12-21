# R21 · Calcul GazFlow des retours aux deux fonds

**Le moteur sans frottement ne reproduit pas la décroissance mesurée.**
Sur la grille la plus fine, les excursions de pression gardent entre
77 et 113 % de leur amplitude après deux périodes, contre 51 à 56 %
à la lecture des [oscillogrammes de Yoshioka et Morikawa](../README.md).
Les six calculs sans frottement aboutissent. Les écarts aux mesures dépassent les plages
de sensibilité de lecture du rapport sur les trois grilles.

## Mesures et calcul à N = 32

| Réseau et fond | Période lue / calculée en ms | Excursions calculées en mmCE | Dernière / première lue | Dernière / première calculée |
| --- | ---: | ---: | ---: | ---: |
| I, P2 | 4,77 / 4,39 | 266, 271, 274 | 55 % | 103 % |
| I, P3 | 4,77 / 4,39 | 266, 271, 274 | 56 % | 103 % |
| II, P2 | 6,13 / 6,16 | 326, 365, 369 | 52 % | 113 % |
| II, P3 | 5,88 / 5,43 | 249, 204, 192 | 51 % | 77 % |

Sur II, le bras 2 est deux fois plus long que le bras 3. La période
moyenne calculée au fond 2 s’écarte de 0,03 ms de la lecture centrale,
mais deux intervalles très différents la composent, 7,05 et 5,28 ms.
Le seul accord de la moyenne ne suffit pas à valider les temps de retour.
Les périodes du réseau I et du fond 3 du réseau II se situent sous la
plage de lecture à N = 32. Les rapports supérieurs à 100 % indiquent une
hausse entre deux excursions locales. Ces extrema peuvent dépendre de la
superposition des modes et de la dispersion numérique. Ils ne mesurent
pas l’énergie du réseau.

## Raffinement et choix des extrema

| Réseau et fond | Période en ms à N = 8 / 16 / 32 | Rapport en % à N = 8 / 16 / 32 | Écart moyen en Pa, 8 vers 16 / 16 vers 32 |
| --- | ---: | ---: | ---: |
| I, P2 et P3 | 4,43 / 4,40 / 4,39 | 107 / 104 / 103 | 152 / 111 |
| II, P2 | 6,18 / 6,18 / 6,16 | 114 / 114 / 113 | 146 / 110 |
| II, P3 | 5,30 / 5,30 / 5,43 | 88 / 86 / 77 | 99 / 69 |

L’écart moyen absolu des pressions aux instants communs diminue, mais
il reste de 7 à 11 % des 980,665 Pa de l’échelon. **Les extrema ne sont
pas stabilisés.** Au fond 3 de II, le dernier creux touche une borne de
fenêtre à N = 16. Le passage de 16 à 32 cellules déplace davantage le
rapport que celui de 8 à 16. Sur les autres voies, aucun extremum de la
sélection principale ne touche une borne.

En avançant les fenêtres d’un cycle à N = 32, les rapports deviennent
103 % sur I, 124 % sur II P2 et 109 % sur II P3. Dans les deux derniers
cas, la première crête est sur le bord initial, au repos. Le choix du
cycle peut donc inverser le sens de variation des extrema de II P3,
sans retrouver la décroissance lue.

Le maximum observé de |u|/343 aux points des conduites reste inférieur
à 0,020 et celui du défaut cumulé de masse à 7,2 × 10⁻¹⁶ du stock initial.
Ces contrôles concernent les pas acceptés. Ils ne vérifient ni les
échanges de chaleur ni la dynamique d’ouverture.

## Contre-essai exploratoire avec frottement

La [seconde série](visqueux.json) conserve les mêmes conditions et les
mêmes fenêtres, avec le [frottement de Darcy du moteur](../../../../../../../back/crates/gazflow-core/src/elements/friction.rs).
La viscosité dynamique est fixée à 1,29187 × 10⁻⁵ Pa·s, soit 15 mm²/s
à la masse volumique de référence du gaz de substitution. La rugosité
est nulle. La loi utilise le régime laminaire jusqu’à Re = 2 000, un
raccord progressif et Colebrook-White à partir de Re = 4 000. Le CSV
ne donne pas le nombre de Reynolds local. Il ne faut pas attribuer
l’effet observé à la seule branche turbulente de la loi.

| Réseau et fond | Excursions à N = 32 en mmCE | Rapport en % à N = 8 / 16 / 32 | Écart moyen en Pa, 8 vers 16 / 16 vers 32 |
| --- | ---: | ---: | ---: |
| I, P2 et P3 | 242, 236, 229 | 98,3 / 95,7 / 94,6 | 134 / 97 |
| II, P2 | 305, 323, 308 | 101,6 / 102,2 / 101,3 | 128 / 97 |
| II, P3 | 233, 180, 161 | 79,2 / 77,4 / 69,1 | 88 / 60 |

**Le frottement réduit les rapports sans retrouver la décroissance
observée.** Sur les quatre voies et les trois grilles, chaque rapport
reste supérieur à la borne haute de lecture correspondante. Sur II P3
à N = 32, le rapport de 69,1 % reste au-dessus de la borne de 62,2 %.
La sensibilité au choix du cycle subsiste. En avançant les fenêtres,
on obtient à N = 32 respectivement 94,1 %, 111,2 % et 97,6 %.

Les six calculs avec frottement aboutissent. Les instants des creux
retenus restent identiques à ceux du cas sans frottement à la résolution
des pas, y compris le creux en bord de fenêtre de II P3 à N = 16. Le
maximum de |u|/343 reste inférieur à 0,019, celui du défaut cumulé
inférieur à 6,2 × 10⁻¹⁶ du stock initial. Cette loi quasi stationnaire
ne résout pas la diffusion visqueuse oscillante ou les échanges de chaleur.

## Ce que calcule le moteur

L’[exemple Rust](../../../../../../../back/crates/gazflow-core/examples/ondes45.rs)
construit les deux réseaux à trois conduites des [essais de détente d’air](../README.md).
Le solveur stationnaire initialise l’équilibre, puis `TransientStepper`
impose une baisse de 980,665 Pa à l’entrée. Les fonds restent à débit nul.
Le calcul emploie la jonction intérieure du moteur et les mailles inertielles
ordinaires sur chaque conduite, y compris celles de 15 cm.

**La célérité est imposée.** On conserve une composition nominale N₂/O₂
de 79/21 en fractions molaires, mais la constante massique du gaz parfait
est remplacée par 343²/293,15 ≈ 401,3 J/(kg·K). Le moteur isotherme voit
alors 343 m/s, comme le premier mode de comparaison. Cette substitution
change aussi la masse volumique et le stock. La propagation ne teste
donc pas une prédiction des propriétés de l’air.

Le [protocole](protocole.md) fixe les grilles, les fenêtres d’extrema
et le choix des oscillations. Les conditions de référence sont hypothétiques,
notamment la pression ambiante, la température et l’amplitude d’ouverture.
Les pas valent environ 109,3, 54,7 et 27,3 µs. L’horizon vaut 24,49 ms.
À chaque doublement de N, le pas et la longueur de maille sont divisés
ensemble par deux. Les écarts ne séparent pas les effets spatiaux et
temporels.

Le [dépouillement](analyser.py) exploite tous les pas acceptés sans
lissage. Il compare les temps entre creux et le rapport des excursions,
indépendants de l’origine absolue de pression. Le rang des cycles dans
l’oscillogramme reste une hypothèse. Si deux valeurs sont exactement
égales, on prend la première. Un extremum sur le bord de sa fenêtre
peut indiquer un mauvais repérage. La fenêtre avancée du réseau II
commence au repos, à t = 0.

La [variante thermovisqueuse](../methode.md) appartient au seul calcul
du premier mode. Aucune loi du moteur n’a été modifiée. Les trois tubes
ont des sections identiques, à la différence du [séparateur de recherche](../../rupture40/methode.md).
Ces petites oscillations n’établissent aucune validité pour une rupture
forte ou une décharge sonique. Les [refus E06](../../README.md) demeurent.

## Rejouer

Depuis la racine du dépôt, sur le banc Docker. Les six séries complètes
sont requises pour chaque variante. Une interruption ne fournit pas de métriques partielles.

```sh
set -eu
d=docs/science/validation/transient/e06/ondes45/moteur
tmp=$(mktemp -d)
docker compose run --rm --no-deps -T back cargo run -q --profile validation -p gazflow-core --example ondes45 > "$tmp/moteur.csv"
(cd "$d" && python3 -B -m unittest -v test_analyser.py)
python3 -B "$d/analyser.py" < "$tmp/moteur.csv" > "$tmp/rejeu.json"
diff -u "$d/resultats.json" "$tmp/rejeu.json"
docker compose run --rm --no-deps -T back cargo run -q --profile validation -p gazflow-core --example ondes45 -- --visqueux > "$tmp/visqueux.csv"
python3 -B "$d/analyser.py" < "$tmp/visqueux.csv" > "$tmp/visqueux.json"
diff -u "$d/visqueux.json" "$tmp/visqueux.json"
```

Le [résumé](resultats.json) présente six chiffres significatifs pour
le rejeu numérique. La lecture des mesures reste limitée à la précision
des [figures originales](../methode.md). Les champs d’écart aux lectures
sont signés dans le sens calcul moins lecture. L’écart vers 2N est
exprimé en Pa, le rapport d’excursions est sans dimension. Le bilan
rapporte au stock initial le maximum de la valeur absolue de la somme
cumulée des défauts de masse du moteur.
