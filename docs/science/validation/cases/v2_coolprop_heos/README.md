# Recoupement des propriétés du gaz avec CoolProp HEOS

Le [cas](case.json) décrit 27 états pression-température pour le méthane, l’hydrogène et un mélange synthétique. La matrice compare les sept grandeurs déclarées à deux références indépendantes. Les deux sorties versionnées contiennent le SHA-256 du même fichier d’entrée.

- La [référence GERG-2008 du NIST](nist-gerg2008.json) qualifie le noyau Rust avec le seuil relatif de 10⁻⁶ du lot L2. Elle provient du code C++ du NIST à la révision `3bdb9ab8ff317c618b0b59d1b704c2c86ddc5fce`. Les 189 valeurs du noyau respectent le seuil. L’écart relatif maximal mesuré est de 1,10 × 10⁻¹⁵.
- Le [recoupement CoolProp HEOS](oracle.json) conserve le seuil descriptif de 0,1 % fixé dans le cas initial. Il publie la valeur observée, la valeur HEOS, l’écart et le seuil pour chacune des 189 comparaisons. CoolProp fournit aussi la viscosité des corps purs. Le calcul de viscosité a sa [validation dédiée](../viscosity-owuna/README.md).

Les deux oracles s’accordent à 0,1 % sur 179 des 189 comparaisons. Les dix écarts supérieurs concernent le coefficient de Joule-Thomson, neuf pour l’hydrogène et un pour le méthane. Le plus grand écart relatif est de 6,23 % pour l’hydrogène à 100 000 Pa et 275 K. HEOS donne −0,251584 K/MPa et GERG-2008 du NIST −0,235905 K/MPa, soit une différence de 0,015680 K/MPa. La comparaison entre oracles reproduit cet écart indépendamment du solveur Rust. La [grille de qualification à 294 états](../gerg-nist-grid/README.md) couvre aussi les gaz H et B et les mélanges d’hydrogène.

## Reproduction

Depuis la racine du dépôt, avec le code C++ du NIST dans `NIST/AGA8CODE/C` :

```sh
c++ -O2 -std=c++17 -I NIST/AGA8CODE/C back/oracles/nist-gerg/probe.cpp NIST/AGA8CODE/C/GERG2008.cpp -o /tmp/nist-gerg
python3 back/oracles/nist-gerg/generate.py /tmp/nist-gerg docs/science/validation/cases/v2_coolprop_heos/case.json --date 2026-12-05
back/oracles/run.sh coolprop v2_coolprop_heos --generated-on 2026-12-04
./scripts/validation.sh validation
```
