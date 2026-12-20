# C01 · Masse volumique et célérité des mélanges CH₄/H₂

GazFlow GERG-2008 et le C++ GERG du NIST concordent sur les 400 mesures de ce banc. Le modèle binaire Beckmüller utilisé par CoolProp réduit le nombre d’écarts acoustiques supérieurs à l’incertitude de mesure sur ces neuf états. Le pire écart acoustique augmente et les résultats de masse volumique sont contrastés selon le domaine. Le calcul du noyau conserve GERG-2008.

## Sources et domaines

| Série | États | Domaine couvert par les mesures | Incertitude élargie |
|---|---:|---|---|
| Hernández-Gómez et al., masse volumique gazeuse | 391 | 240,067–349,952 K, 0,999–19,940 MPa absolus, 5,009 %, 9,997 % et 50,032 % molaires de H₂ | 0,029–0,142 kg/m³, niveaux à 95 % importés du fichier ThermoML |
| Lozano-Martín et al., célérité adiabatique | 9 | 300 K, 0,43980–9,17651 MPa absolus, 5,0086 %, 9,9966 % et 50,0322 % molaires de H₂ | 220 ppm à k = 2 dans l’article, soit 0,09960–0,14015 m/s |

Les 391 densités viennent du fichier JSON ThermoML. L’extraction vérifie les composants et la phase, convertit les kPa absolus en Pa et prend le complément de la fraction molaire du méthane. Les neuf célérités reprennent les points de la revue proches de 0,5, 5 et 9 MPa à 300 K dans les tables 5 à 7. Les fractions exactes et leur incertitude proviennent de la table 1. Le manifeste fige les empreintes des deux fichiers sources, des deux extractions et du corpus assemblé. Le NIST fournit l’archive ThermoML en accès public. Le dépôt UVa signale le manuscrit en accès ouvert. Le script télécharge ces originaux dans un cache local. [Archive ThermoML, DOI 10.18434/mds2-2422](https://catalog.data.gov/dataset/thermoml-data-archive) · [Densité, DOI 10.1021/acs.jced.7b01125](https://trc.nist.gov/ThermoML/10.1021/acs.jced.7b01125.html) · [Manuscrit acoustique, DOI 10.1016/j.ijhydene.2019.12.012](https://uvadoc.uva.es/server/api/core/bitstreams/98e7891d-b582-48a6-9f90-9fbf0a4a3f4c/content) · [Manifeste](sources.json)

Le fichier ThermoML indique une incertitude combinée à 95 %. L’article de densité distingue l’incertitude propre de la mesure de masse volumique (équation 4) et une incertitude élargie globale incluant température, pression et composition (équation 5). Par exemple, la première mesure est à 220,394 kg/m³. ThermoML lui associe 0,067 kg/m³ alors que la table 5 de l’article donne 0,048 kg/m³ pour l’incertitude propre. Le calcul utilise directement la valeur ThermoML. L’article indique aussi U(T) ≤ 4 mK, U(p) < 5 kPa et une incertitude molaire inférieure à 0,0004. Dans l’étude acoustique, le budget de 220 ppm inclut les contributions de pression, température et composition, avec U(p) de 0,24 à 1,7 kPa et U(T) < 4,6 mK. Les contributions d’entrée ne sont pas ajoutées une seconde fois aux incertitudes publiées. [Article de densité, §2.4 et tables 4 à 7](https://uvadoc.uva.es/bitstream/handle/10324/64593/2018_JCED_63_repository.pdf?isAllowed=y&sequence=1) · [Article acoustique, §2 et table 4](https://uvadoc.uva.es/server/api/core/bitstreams/98e7891d-b582-48a6-9f90-9fbf0a4a3f4c/content)

## Résultats

Le biais est la moyenne des écarts signés (calcul − mesure) divisés par la mesure. Le p95 utilise le rang entier supérieur des écarts absolus relatifs. Le compteur « hors U » compare la valeur absolue de l’écart à l’incertitude élargie publiée. Il ne couvre ni l’incertitude du modèle ni une décision d’acceptation. Le rapport contient les valeurs signées et absolues en SI et en pourcentage, avec des regroupements par mélange, pression, température et combinaison des trois.

| Grandeur | Modèle | Points | Biais relatif | p95 absolu relatif | Maximum absolu relatif | Hors U |
|---|---|---:|---:|---:|---:|---:|
| Masse volumique | GERG GazFlow et NIST | 391 | +0,01824 % | 0,12849 % | 0,22207 % | 62 |
| Masse volumique | HEOS Beckmüller | 391 | +0,02093 % | 0,13048 % | 0,24751 % | 63 |
| Célérité | GERG GazFlow et NIST | 9 | +0,02778 % | 0,17622 % | 0,17622 % | 7 |
| Célérité | HEOS Beckmüller | 9 | +0,04458 % | 0,18373 % | 0,18373 % | 4 |

| Domaine de pression | Densités | Biais GERG / HEOS (%) | p95 absolu GERG / HEOS (%) | Hors U GERG / HEOS |
|---|---:|---:|---:|---:|
| p ≤ 5 MPa | 91 | −0,02994 / −0,00731 | 0,09007 / 0,08755 | 0 / 0 |
| 5 < p ≤ 12 MPa | 131 | −0,00020 / +0,03966 | 0,06603 / 0,11611 | 0 / 18 |
| p > 12 MPa | 169 | +0,05847 / +0,02163 | 0,16082 / 0,15703 | 62 / 45 |

| Mélange (H₂ molaire nominal) | Célérités | Biais GERG / HEOS (%) | Maximum absolu GERG / HEOS (%) | Hors U GERG / HEOS |
|---|---:|---:|---:|---:|
| 5 % | 3 | −0,01107 / +0,00640 | 0,03056 / 0,01275 | 1 / 0 |
| 10 % | 3 | −0,01331 / +0,01513 | 0,03821 / 0,02205 | 3 / 1 |
| 50 % | 3 | +0,10773 / +0,11220 | 0,17622 / 0,18373 | 3 / 3 |

Le pire écart de densité avec GERG se trouve à 19,589 MPa et 240,072 K (9,997 % H₂). Le calcul dépasse la mesure de 0,44205 kg/m³, pour une incertitude ThermoML de 0,074 kg/m³. Pour la célérité, le pire point des deux modèles se trouve à 0,43980 MPa et 300 K (50,0322 % H₂). Les écarts valent +1,07455 et +1,12035 m/s pour une incertitude de 0,13415 m/s.

Sur les noyaux `af5fb53` et `1d77d9e`, la différence maximale GazFlow/NIST atteint 2,84 × 10⁻¹³ kg/m³ en densité et 1,14 × 10⁻¹³ m/s en célérité. Il s’agit d’un recoupement entre deux implémentations de la même équation. Les 2 940 valeurs de la grille historique NIST restent dans leur seuil relatif de 10⁻⁶. L’alternative charge le couple `Methane-Hydrogen-Beckmueller2021` dans le moteur HEOS de CoolProp 8.1.0, avec le même état gazeux et les mêmes entrées SI. [Grille historique](../cases/gerg-nist-grid/README.md) · [AGA8 C++ NIST](https://github.com/usnistgov/AGA8/tree/3bdb9ab8ff317c618b0b59d1b704c2c86ddc5fce/AGA8CODE/C) · [Équations de Beckmüller, DOI 10.1063/5.0040533](https://www.nist.gov/publications/new-equations-state-binary-hydrogen-mixtures-containing-methane-nitrogen-carbon) · [Implémentation HEOS](https://coolprop.org/coolprop/changelog.html)

Les 400 points ont déjà servi à la revue. La comparaison décrit ces échantillons, avec trois mesures de célérité par mélange à une seule température. La qualification d’une autre équation demande un jeu indépendant de ses données d’ajustement, notamment pour le mélange riche en H₂. Le banc porte sur des gaz binaires homogènes aux points mesurés. Il ne couvre pas les frontières de phase, les mélanges multicomposants ou les propriétés de transport.

## Détente

Le [contrôle expérimental sur H₂ pur](detente-h2/README.md) porte sur 84 valeurs de μ. La transcription du tableau des mélanges reste à vérifier avant toute comparaison quantitative.

L’article de Randelman et Wenzel paru en juillet 1988 décrit des mesures de coefficient de Joule-Thomson pour deux compositions CH₄/H₂. Le banc utilise le cas limite reproductible d’un gaz parfait à composition et capacité thermique constantes. Pour x(H₂) = 0,10, une détente isenthalpique de 10 à 1 MPa conserve 300 K, donne Δh = 0 et μJT = 0 K/Pa, et divise la densité par dix. Ce contrôle indépendant de la relation idéale porte sur le chemin de calcul de l’EOS. La qualification d’une détente réelle exige des données CH₄/H₂ vérifiées avec leurs incertitudes et des températures aval mesurées. [Piste expérimentale, DOI 10.1021/je00053a021](https://doi.org/10.1021/je00053a021)

## Reproduction

La CI rapide lance `python3 -B docs/science/validation/h2-binary-thermophysics/test_binary.py`. Elle contrôle hors réseau le traitement des écarts aux mesures, les unités, un désaccord GERG et le refus d’une détente aux conditions modifiées. L’essai des 400 états se lance séparément.

Depuis la racine du dépôt, disposer de Python 3.10 ou plus récent, de curl, de Poppler (`pdftotext`, version 24.02.0 utilisée) et du service Docker `back`. Le premier appel nécessite l’accès aux sources publiques, sauf si elles sont déjà dans le cache avec les empreintes attendues.

```sh
recette="$(mktemp -d)"
python3 scripts/validate-h2-binary.py prepare --cache "$recette/inputs" --output "$recette/results"
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-core --test gas_validation
docker compose run --rm --no-deps -T \
  -v "$recette/inputs:/inputs:ro" back sh -ec '
    c++ -O2 -std=c++17 -I /inputs oracles/nist-gerg/probe.cpp /inputs/GERG2008.cpp -o /tmp/nist
    /tmp/nist
  ' < "$recette/results/nist.in" > "$recette/results/nist.out"
docker compose run --rm --no-deps -T back \
  cargo run --quiet --locked -p gazflow-core --example h2_binary_properties \
  < "$recette/results/points.jsonl" > "$recette/results/rust.jsonl"
docker compose run --rm --no-deps -T back \
  cargo run --quiet --locked -p gazflow-core --example h2_binary_properties -- --ideal-throttle \
  > "$recette/results/ideal-throttle.json"
python3 -m venv "$recette/venv"
"$recette/venv/bin/python" -m pip install 'CoolProp==8.1.0' 'numpy==2.4.3'
"$recette/venv/bin/python" scripts/validate-h2-binary.py compare \
  --input "$recette/results" --output "$recette/report.json"
```

Le comparateur exige les 400 états normalisés, leurs identifiants, les sorties des deux sondes et la fonction binaire attendue. Il refuse un corpus modifié et tout écart entre les deux implémentations GERG supérieur à 10⁻⁶ en relatif. Les écarts entre modèle et mesure sont consignés sans seuil d’acceptation physique.
