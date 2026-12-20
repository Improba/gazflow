# Hydrogène pur, coefficient de Joule-Thomson mesuré

Les **84 prédictions GERG sont négatives** comme les mesures. L’écart
absolu moyen vaut 0,00378 K/MPa. Le maximum, 0,01121 K/MPa, apparaît à
298,15 K et 3,00 MPa. Le biais change de signe aux deux températures
les plus hautes. Aucune valeur expérimentale ne sert à ajuster le modèle.

## Source et portée

[Zhang et al., Chinese Journal of Chemical Engineering, 54 (2023), 215 à 231](https://doi.org/10.1016/j.cjche.2022.03.017)
étudient le système CO₂ et H₂. Le [tableau 4, page 220](https://cjche.cip.com.cn/EN/article/downloadArticleFile.do?attachType=PDF&id=16538#page=6)
isole l’hydrogène pur. Les 14 pressions de chaque isotherme sont celles
du tableau en MPa, interprétées comme absolues, sans les arrondir à
l’entier. Par exemple, la mesure à 398,15 K près de 6 MPa est à 6,21 MPa.
Les coefficients en K/MPa sont donnés à deux décimales. Le relevé
provient de la couche texte du PDF avec vérification de la séquence des
six températures, des triplets et du signe de la détente. Le dépôt ne
redistribue ni l’article ni son tableau.

Les auteurs donnent des incertitudes types de 0,03 K et 0,02 MPa, et une
incertitude type relative de 1,5 % sur μ. Biais et écarts ci-dessous en K/MPa,
avec e = μ GERG − μ mesuré et u = 0,015 |μ mesuré|.

<!-- chiffres:detenteh2 -->
| T (K) | Mesures | Biais | Écart absolu moyen | Maximum absolu | Au-delà de u | Au-delà de 2u + 0,005 |
|---|---:|---:|---:|---:|---:|---:|
| 298,15 | 14 | +0,00349 | 0,00442 | 0,01121 | 4 | 0 |
| 323,15 | 14 | +0,00274 | 0,00310 | 0,00734 | 2 | 0 |
| 348,15 | 14 | +0,00335 | 0,00374 | 0,00790 | 4 | 0 |
| 373,15 | 14 | +0,00343 | 0,00365 | 0,00797 | 4 | 0 |
| 398,15 | 14 | −0,00086 | 0,00377 | 0,00901 | 3 | 0 |
| 423,15 | 14 | −0,00345 | 0,00403 | 0,01082 | 2 | 0 |
| Total | 84 | +0,00145 | 0,00378 | 0,01121 | 19 | 0 |
<!-- fin:detenteh2 -->

La dernière colonne compare |e| à deux fois u majoré d’une demi-unité
d’arrondi (0,005 K/MPa). Ce repère descriptif ne constitue ni une
incertitude combinée ni un critère d’acceptation. Les incertitudes sur les
entrées ne sont pas propagées. L’arrondi peut déjà contribuer à u.
Les 19 écarts à plus de u restent visibles. Aucune conclusion directe
sur les [mélanges CH₄/H₂](../README.md#détente), la température aval d’une
vanne, la vitesse d’une onde ou les pertes thermiques d’une canalisation.
La [cohérence interne](../../cases/gerg-nist-grid/README.md#célérité-et-détente-à-enthalpie-constante)
et le [recoupement HEOS](../../cases/v2_coolprop_heos/README.md)
répondent à d’autres questions.

## Reproduction

Dans un répertoire privé, transcrire le corps numérique du tableau 4
dans `tableau.txt`, triplets T, p et μ séparés par des espaces, point
décimal, sans titres ni notes. L’ordre des triplets est libre. Le
[lecteur](compare.py) trie et vérifie l’empreinte des nombres. Les entrées
de [la sonde](../../../../../back/crates/gazflow-core/examples/h2_binary_properties.rs)
ne contiennent que l’identifiant, T, p et x(H₂) = 1. Depuis la racine
avec le fichier à disposition et le conteneur de développement en place,
reproduire le [rapport agrégé](resultats.json).

```sh
d=docs/science/validation/h2-binary-thermophysics/detente-h2
out="$(mktemp -d)"
python3 -B "$d/compare.py" tableau.txt > "$out/points"
docker compose run --rm --no-deps -T back cargo run --quiet --locked --release -p gazflow-core --example h2_binary_properties -- --joule-thomson < "$out/points" > "$out/gerg"
python3 -B "$d/compare.py" tableau.txt "$out/gerg" > "$out/resultats.json"
diff -u "$d/resultats.json" "$out/resultats.json"
```
