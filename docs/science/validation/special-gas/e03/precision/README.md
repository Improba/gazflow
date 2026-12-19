# R18, masse volumique de H₂ normal

**Verdict.** Le contrôle retrouve les 14 dépassements de l’incertitude élargie de laboratoire, dont 11 en 2026 et 3 dans les données 2024 réétalonnées. Les 14 densités reconstruites sont inférieures aux mesures. Le plus grand écart absolu relatif atteint 0,0577443 % à la mesure 94, soit 1,5196 fois son incertitude élargie. Les 151 valeurs passent le seuil de non-régression de 0,5 %. La précision au niveau des incertitudes de laboratoire n’est donc pas établie sur tous ces points. Aucun défaut de conversion n’est démontré. Ce contrôle ne motive ni correction des unités ni recalage de la loi.

Les 151 mesures correspondent à 148 couples pression-température distincts à la précision publiée. Les répétitions ne sont pas des références indépendantes. Les 14 cas se situent entre 18,0018 et 19,8107 MPa absolus et entre 293,152 et 393,150 K. Parmi les 43 observations à partir de 18 MPa, 29 restent dans leur intervalle publié. Les 108 observations en dessous de 18 MPa sont toutes dans leur intervalle. Ce découpage décrit le résultat après observation. Il ne définit aucune nouvelle borne de validité.

## Détail des dépassements

Les indices commencent à 1 à la première donnée de la table 6. Le numéro de ligne CSV est cet indice plus un. Les 151 points sont supercritiques au sens des repères de E03 pour H₂ normal, T > 33,145 K et p > 1,2964 MPa. Cette classification résulte des coordonnées du corps pur. Elle ne constitue pas un calcul d’équilibre de phases d’un mélange. Les valeurs de pression et de température demeurent dans le domaine E03.

L’écart signé en pourcentage vaut 100 × (calcul − mesure) / mesure. U est l’incertitude relative élargie combinée publiée avec un facteur de couverture de 2. La dernière colonne compte les combinaisons extrêmes d’arrondi qui dépassent U parmi les 16 examinées.

| Indice | Campagne | T (K) | p (MPa abs.) | Mesure (kg/m³) | GERG reconstruit (kg/m³) | Écart (%) | U (%) | Écart absolu / U | Hors U sur 16 |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 56 | 2026 | 333,148 | 19,0021 | 12,498 | 12,492582 | -0,043350 | 0,035 | 1,2386 | 16 |
| 57 | 2026 | 333,149 | 19,0021 | 12,498 | 12,492548 | -0,043626 | 0,035 | 1,2465 | 16 |
| 58 | 2026 | 333,150 | 18,0019 | 11,903 | 11,897099 | -0,049579 | 0,036 | 1,3772 | 16 |
| 59 | 2026 | 333,149 | 18,0019 | 11,902 | 11,897132 | -0,040903 | 0,036 | 1,1362 | 15 |
| 69 | 2026 | 353,165 | 19,5021 | 12,125 | 12,119399 | -0,046193 | 0,036 | 1,2831 | 16 |
| 70 | 2026 | 353,165 | 19,5022 | 12,125 | 12,119455 | -0,045730 | 0,036 | 1,2703 | 16 |
| 71 | 2026 | 353,153 | 18,0021 | 11,277 | 11,271558 | -0,048258 | 0,037 | 1,3043 | 16 |
| 72 | 2026 | 353,154 | 18,0021 | 11,277 | 11,271528 | -0,048520 | 0,037 | 1,3114 | 16 |
| 83 | 2026 | 373,157 | 18,0018 | 10,714 | 10,709764 | -0,039541 | 0,039 | 1,0139 | 8 |
| 94 | 2026 | 393,150 | 19,0020 | 10,727 | 10,720806 | -0,057744 | 0,038 | 1,5196 | 16 |
| 95 | 2026 | 393,149 | 18,0018 | 10,208 | 10,202931 | -0,049657 | 0,040 | 1,2414 | 16 |
| 124 | 2024 | 293,154 | 19,8107 | 14,588 | 14,583085 | -0,033689 | 0,033 | 1,0209 | 8 |
| 125 | 2024 | 293,152 | 19,8107 | 14,588 | 14,583177 | -0,033064 | 0,033 | 1,0019 | 8 |
| 145 | 2024 | 313,151 | 18,0094 | 12,608 | 12,603382 | -0,036627 | 0,035 | 1,0465 | 8 |

## Portée de la reconstruction

Le [lecteur des agrégats](controle.py) retrouve les effectifs, les dépassements, le biais, le 95e centile et le maximum des trois séries H₂ à la précision imprimée de neuf décimales pour les écarts relatifs. Il retrouve aussi les agrégats de densité H₂ pour les deux groupes de la [grille HEOS](../grid.json). Le [lecteur ligne à ligne](../pointwise.py) utilise en plus les exports Rust pour les 151 densités et les 74 célérités. Il rapproche par série et indice de source, de façon à conserver les répétitions de couples pression-température, puis confronte l’état, la mesure, l’incertitude et le résultat.

En unités SI, l’écart maximal entre Rust et la reconstruction vaut 1,60 × 10⁻¹⁴ kg/m³ pour H₂ et 5,69 × 10⁻¹⁴ m/s pour CO₂. Les 225 lignes passent la non-régression à 0,5 %. Les deux calculs retrouvent les mêmes 14 dépassements d’incertitude H₂ et aucun dépassement CO₂. Le rapprochement numérique utilise une demi-unité de la dernière décimale du journal, soit 5 × 10⁻¹⁰ en écart relatif à la mesure. Chaque dépassement d’incertitude et chaque verdict de non-régression sont comparés séparément.

Le calcul lit seulement les coefficients du constituant 15 dans l’archive locale aga8 0.6.1, vérifiée contre le SHA-256 du Cargo.lock. Il reformule les 14 termes résiduels du corps pur en pression SI et résout par bissection en masse volumique. Il réutilise donc les données de GERG, avec une inversion numérique indépendante du port Rust. Le repère de réduction de la loi, 33,19 K, a un rôle différent de la température critique de classement. Il n’est pas remplacé.

Le rapprochement CO₂ réextrait les 74 mesures du JSON ThermoML, vérifie le CSV et lit les coefficients du constituant 3 dans la même archive. Après inversion de la pression, il dérive la célérité à partir de la capacité thermique à volume constant et des dérivées isotherme et isochore. Avec R exprimé par unité de masse, A = (∂p/∂ρ)ₜ/(RT), B = (∂p/∂T)ᵨ/(ρR) et C = cᵥ/R, la célérité vérifie c² = RT(A + B²/C). L’accord vérifie deux évaluations des mêmes coefficients GERG sur ces points gazeux. La comparaison à HEOS et la comparaison aux mesures restent distinctes.

- Dans le [test Rust](../../../../../../back/crates/gazflow-study/tests/special_gas_e03.rs), la pression de la table en MPa est multipliée par 10⁶. L’[adaptateur](../../../../../../back/crates/gazflow-core/src/gas/eos/gerg.rs) divise les Pa par 1 000 pour les kPa d’aga8. Le produit de la densité en mol/L par 2,01588 g/mol est en g/L, numériquement égal aux kg/m³. La reconstruction utilise directement les Pa et une masse molaire de 0,00201588 kg/mol.
- Le programme rapproche les quatre colonnes du [CSV](../h2.csv) de la table 6 HTML. L’incertitude absolue vaut la masse volumique mesurée multipliée par U en pourcentage et divisée par 100. Les contributions de température, pression et composition sont déjà combinées. Elles ne sont pas ajoutées une seconde fois.
- La sensibilité au dernier chiffre publié est examinée uniquement pour les 14 dépassements. Les demi-unités de la dernière décimale valent 0,0005 K, 50 Pa, 0,0005 kg/m³ et 0,0005 point de pourcentage de U. Les 16 combinaisons extrêmes donnent un dépassement pour neuf observations dans tous les cas testés. Pour les cinq autres, au moins une combinaison change le constat. Ce test n’est ni une propagation statistique ni un changement du verdict sur les valeurs publiées.
- La cinquième colonne de la table 6 fournit un écart arrondi à la loi de Leachman. Son dénominateur est la valeur de cette loi. Si cette colonne vaut d en pourcentage, l’écart de Leachman sur la base de la mesure devient −d / (1 + d/100). La mesure 58 dépasse seule U avec les chiffres affichés. Les mesures 58 et 94 changent de classement selon les arrondis extrêmes de d et U. Cette colonne ne justifie donc aucun changement automatique de modèle. Elle réutilise les mêmes mesures.

La source expérimentale est l’[article de L. Soba et R. Span](https://doi.org/10.1007/s10765-026-03878-5), *International Journal of Thermophysics* 47, 207 (2026), DOI 10.1007/s10765-026-03878-5, table 6, licence CC BY 4.0. Les colonnes de comparaison et la conversion des unités sont des adaptations. L’hypothèse H₂ normal pur suit E03, pour une pureté molaire déclarée de 0,9999996. Le contrôle ne qualifie ni les mélanges ni le comportement d’un réseau.

## Reproduction locale

Dans le conteneur backend sous le plafond de calcul, depuis `/app/back`, enregistrer la sortie complète des tests de laboratoire et de comparaison des modèles.

```sh
cargo test --locked -p gazflow-study --test special_gas_e03 -- --test-threads=1 --nocapture
```

Utiliser le journal de ce passage avec les [copies de référence HTML et ThermoML](../README.md) et l’archive aga8 0.6.1 identifiée par le verrou Cargo. Conserver le code de retour Rust. Une ancienne sortie qui contient seulement les agrégats reste lisible par `controle.py`. Le rapprochement nominatif exige les nouveaux enregistrements `E03_SOURCE` et `E03_POINT`. Depuis la racine du dépôt, renseigner les chemins absolus des pièces locales. Les empreintes des sources, des entrées incorporées au test et du journal accompagnent la comparaison.

```sh
export E03_HTML="$ARCHIVES/h2.html"
export E03_LOG="$ARCHIVES/e03.log"
export E03_CRATE="$ARCHIVES/aga8-0.6.1.crate"
P=docs/science/validation/special-gas/e03/precision
python3 -B "$P/controle.py" > "$ARCHIVES/diagnostic.json"
python3 -B -m unittest discover -s "$P"
python3 -B -m unittest discover -s "$(dirname "$P")" -p 'test_*.py'
python3 -B "$P/../pointwise.py" --crate "$E03_CRATE" --h2-html "$E03_HTML" \
  --co2-json "$ARCHIVES/co2.json" --log "$E03_LOG" > "$ARCHIVES/comparaison.json"
```

Dans la sortie agrégée, les champs bias, p95 et max sont en fractions relatives, comme dans le journal Rust. Les champs suffixés par percent sont déjà en pourcentage. Le lecteur ligne à ligne renvoie 0 si tous les contrôles aboutissent, 1 si un résultat diverge ou échoue à la non-régression et 2 si une pièce ou un rapprochement d’identité manque.
