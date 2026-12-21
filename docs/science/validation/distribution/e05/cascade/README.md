# R20 · Maille basse pression entre deux détendeurs

Le [banc E05](../README.md) contrôle une maille, une cascade et un choix
de diamètre sur des réseaux distincts. Ce témoin les réunit dans le même
calcul stationnaire et ajoute un soutirage dans la maille. Il vérifie
une inversion de débit, une limite de pression et l'effet d'un renforcement
au même service demandé.

## Résultats du 21 décembre 2026

Le test Rust passe sur les six configurations dans le conteneur backend
à deux CPU. Les écarts maximaux à la référence sont de 0,000232 Pa et
9,51 × 10⁻¹⁵ kg/s, arrondis par excès. Le premier détendeur régule dans
chaque cas. Le vérificateur de nomination accepte cinq configurations
et refuse le 63 mm à 24 g/s avec une marge de −185,05 Pa. Le remplacement
par 90 mm maintient les mêmes soutirages et relève la marge à +50 Pa.

| Chemin bas (mm) | Demande aval (g/s) | Débit signé de `a` vers `v` (g/s) | Mode de `r2` | Pression à `d` (Pa abs) | Marge minimale à `d` (Pa) |
| ---: | ---: | ---: | --- | ---: | ---: |
| 63 | 1 | −0,251543 | Régule | 103 400,000 | +50,00 |
| 63 | 8 | +4,192832 | Régule | 103 400,000 | +50,00 |
| 63 | 24 | +13,957065 | Grand ouvert | 103 164,951 | −185,05 |
| 90 | 1 | −0,976619 | Régule | 103 400,000 | +50,00 |
| 90 | 8 | +1,997258 | Régule | 103 400,000 | +50,00 |
| 90 | 24 | +8,323851 | Régule | 103 400,000 | +50,00 |

## Réseau et référence

```text
                  a (soutirage de 3 g/s)
                 / \
s (3 200 Pa rel) r1 u   v r2 d (soutirage de 1, 8 ou 24 g/s)
                 \ /
                  b
```

Les quatre conduites horizontales mesurent 175 m chacune. Les deux
conduites du chemin haut restent à 75 mm de diamètre intérieur. Le chemin
bas passe de 63 à 90 mm sur les deux conduites. Le gaz parfait est fictif,
avec R = 500 J/(kg·K) et T = 300 K. Le coefficient de Darcy est fixé à
0,02 et la convection est désactivée. Les détendeurs idéaux sont orientés
de gauche à droite, avec des consignes relatives de 2 675 Pa pour `r1`
et 2 075 Pa pour `r2`. La pression minimale au client `d` est de 2 025 Pa
relatifs. Le test convertit depuis une atmosphère uniforme de 101 325 Pa.
La référence confronte ensuite les résultats absolus et relatifs.

La référence [Python](reference.py) résout la loi en pression au carré en
décimales à 50 chiffres. Pour une conduite, la perte algébrique vaut
`K q |q|`, avec `K = λ L R T / (D A²)`. Si `x` est le débit signé de `a`
vers `v` et `Q` le soutirage à `d`, la branche haute porte `x + 0,003`
en section amont puis `x` en section aval. La branche basse porte `Q − x`
sur les deux sections. À l'équilibre les deux chemins donnent la même
perte algébrique. Leur écart croît strictement en `x`, d'où une racine
unique, déterminée par dichotomie sur `[-0,003, Q]`. Les pressions
intermédiaires découlent de cette racine et de la consigne de `r1`.
La sortie de `r2` vaut le minimum entre sa consigne et sa pression amont,
selon la fermeture idéale sans perte à pleine ouverture. Les
[cibles](expected.json) sont calculées sans appel au solveur et leurs
[empreintes](avant-solveur.sha256) sont conservées.

Le [test Rust](../../../../../../back/crates/gazflow-core/tests/distribution_cascade.rs)
appelle le solveur stationnaire puis le vérificateur de nomination du
produit. Il compare les six débits signés et les six pressions point par
point à 10⁻⁸ kg/s et 0,02 Pa. Il contrôle la conservation à chaque nœud
et sur le réseau, les deux modes des détendeurs et la marge au client.
Une comparaison de pression d'entrée contrôle seulement la conversion.
Le débit d'alimentation, le partage de la maille et les pressions hors
consignes viennent du calcul. Les cinq points admissibles doivent être
confirmés par le vérificateur. Le point 63 mm à 24 g/s doit déclencher
le seul refus de pression aval, avec la marge prévue par la référence.

## Reproduction

Vérifier la référence depuis ce dossier, puis lancer le test Docker depuis
la racine du dépôt.

```sh
sha256sum -c avant-solveur.sha256
python3 -B reference.py | cmp expected.json -
```

```sh
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core --test distribution_cascade -- --nocapture
```

La portée est stationnaire, isotherme et horizontale. Les sollicitations,
les consignes, le frottement constant et l'atmosphère sont prescrits.
Ce test ne qualifie ni la dynamique des détendeurs, ni leur loi de pleine
ouverture réelle, ni un optimum de dimensionnement, ni la précision sur
un réseau instrumenté.
