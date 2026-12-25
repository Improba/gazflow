# B05 · Références transitoires indépendantes

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

## Inventaire vérifié sur fichiers

Les pièces originales restent à leurs adresses publiques. [sources.json](sources.json) fige les URL complètes, les révisions, les licences et les SHA-256 des six téléchargements du 16 décembre 2026. Le script recalcule les empreintes, examine le contenu et vérifie que les entrées à t = 0 de chaque paire correspondent à l’état initial correspondant.

```sh
B05=docs/science/validation/transient/b05
python3 "$B05/verifier-sources.py" --fetch
# Avec les six fichiers déjà téléchargés
python3 "$B05/verifier-sources.py" --files /chemin/vers/les/fichiers
```

| Pièce | GasLib-11 | GasLib-40 | Portée |
| --- | --- | --- | --- |
| Frontières TRR154 `.bcd` | 3 pressions constantes, 3 soutirages | 3 pressions constantes, 29 soutirages | Soutirages échantillonnés aux 1 441 instants de 0 à 86 400 s, au pas de 60 s. Pressions d’entrée en bar et débits de sortie négatifs en kg/s. |
| État TRR154 `.state` | 11 nœuds, 11 ouvrages, 96 positions le long des conduites | 40 nœuds, 45 ouvrages, 283 positions le long des conduites | Instant initial unique et profils spatiaux en m. Pression, débit et, selon l’ouvrage, différence de pression ou état de vanne. |
| Résultats CSV PADM | 44 lignes | 28 lignes | Une ligne par configuration d’optimisation et de décomposition. Temps de calcul, objectif, itérations et écarts résumés. Aucune série par objet et horodatage. |

Les deux paires du dépôt des auteurs indiquent une célérité de 340 m/s. La paire GitHub 11 porte la date du 22 décembre 2021 dans les deux fichiers. Son état indique `ISO2`. Pour le 40, les dates de fichier sont le 9 novembre 2021 pour les conditions et le 10 décembre 2021 pour l’état, sans champ `pipemodel`. Le rapport décrit au §2.2 la construction des états stationnaires par le modèle ISO4. La différence entre la métadonnée GitHub 11 et le texte du rapport demande de fixer précisément la fermeture avant toute comparaison. La paire FAU du [rejeu GazFlow à t = 0](../trr154_gaslib11/README.md) possède des empreintes différentes de celles des XML GitHub décompressés. Les deux versions sont donc identifiées séparément. [Données TRR154](https://github.com/TRR154/InstationaryGasNetworks/tree/73cebf521e89187a3583aa1baf173d12214d95fc) · [Rapport TRR154, §2](https://www.trr154.fau.de/wp-content/uploads/2022/01/Report.pdf#page=7)

Les sorties numériques PADM publiées en CSV ne donnent pas la pression, le débit et le stock au même objet et au même temps. Le dépôt fournit le code de calcul, dont les expériences publiées emploient des solveurs tels que KNITRO et CPLEX. Des travaux publiés montrent aussi des distributions de pression sous forme de figures, pour des modèles d’ouvrages et des conditions propres à chaque étude. Sur les fichiers examinés, la référence pour 24 h avec ouvrages actifs reste ouverte. [PADM, code et résultats](https://github.com/RichardKrug/gas-network-opti-padm/tree/5c635952faa3fabf86e6f8fe2bc1d13fa3b5e503) · [Christoph Huck, résultats GasLib-11 et GasLib-40](https://edoc.hu-berlin.de/server/api/core/bitstreams/98526992-5082-457e-a5d1-59f64e44df89/content)

## Propagation sur une conduite sans frottement

[onde-cas.json](onde-cas.json) fixe la conduite horizontale de 1 600 m et 0,8 m de diamètre, à 3 MPa absolus, débit de fond nul. Le gaz idéal isotherme a `c = √(RT) = 400 m/s`. Convection, frottement, ouvrages, transferts thermiques et transport de composition sont hors du cas. Une perturbation de pression de 1 000 Pa à l’extrémité fermée représente 0,0333 % de la pression de fond. La pression de l’entrée est imposée, ainsi que le débit nul de l’extrémité fermée. Les lectures portées au verdict sont la pression intérieure et à l’extrémité fermée, le débit à l’entrée et au milieu, et le stock de la conduite.

Avec `A` la section et `p′` la perturbation, les équations sont
`∂t p′ + c²/A ∂x q = 0` et `∂t q + A ∂x p′ = 0`.
Les variables caractéristiques `w± = p′ ± c q/A` se déplacent à ±c. À l’entrée à pression fixée, la réflexion inverse le signe de la perturbation. À la sortie fermée, elle le conserve. Le [générateur indépendant](onde-reference.py) translate ces variables avec un nombre de Courant de 1 et vérifie chaque pression et débit contre le mode fermé
`p′ = Δp sin(kx) cos(kct)` et `q = −AΔp/c cos(kx) sin(kct)`,
où `k = π/(2L)`. Il calcule la masse totale par l’intégrale analytique `M(t) = A/c² [p₀L + Δp/k cos(kct)]`. Les deux réflexions donnent une période de 4L/c, soit 16 s.

Le [fichier figé](onde-reference.json) fournit 32 instants sur une période de 0,5 s à 16 s. Le test Rust résout ce même problème en boîte spatiale et TR-BDF2 avec les pas de 0,125, 0,0625 et 0,03125 s. Il compare le maximum absolu des résidus sur la grille commune. La projection sur le sinus et le cosinus fondamentaux, sur la période complète, donne l’écart de phase en radians et l’écart relatif d’amplitude. Le stock stationnaire est retranché pour cette projection.

Les limites fixées avant comparaison sont 1,25 % de l’échelle de perturbation pour l’écart ponctuel, 0,0125 rad et 1,25 % pour la phase et l’amplitude. Le maximum d’erreur de chaque signal doit diminuer d’un facteur d’au moins `1/0,6` à chaque raffinement. Ces limites de test concernent uniquement cette onde lisse, sa période et les grilles décrites. L’essai initial à 16, 32 et 64 mailles a été refusé avant le premier pas car la sous-étape TR-BDF2 était sous la CFL inverse. Les trois maillages ont été raffinés à pas inchangé avant de comparer des sorties valides. Les tolérances restent identiques. Les grilles utilisées ont toutes `c Δt/Δx = 2` pour le pas complet.

```sh
B05=docs/science/validation/transient/b05
python3 "$B05/onde-reference.py" > /tmp/onde-reference.json
cmp /tmp/onde-reference.json "$B05/onde-reference.json"
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core \
  --test transient_wave_oracle -- --nocapture
```

Le test peut enregistrer le rapport et les courbes communes dans le fichier indiqué par `GAZFLOW_B05_REPORT` à l’intérieur du conteneur. Les résultats ci-dessous ont été exécutés à partir du dépôt `af5fb53`, avec le code B05 du dossier et une image Docker jetable sans réseau. Les trois calculs atteignent 16 s. Les erreurs des deux points de pression et des deux points de débit sont agrégées par leur maximum dans le tableau.

| Mailles, taille, Δt | Pas | Pression (Pa) | Débit (kg/s) | Stock (kg) | Phase max (rad) | Erreur relative d’amplitude max |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 64 · 25 m · 0,125 s | 128 | 0,2280 | 3,731 × 10⁻⁴ | 7,777 × 10⁻⁴ | 1,575 × 10⁻⁴ | 7,497 × 10⁻⁵ |
| 128 · 12,5 m · 0,0625 s | 256 | 0,0571 | 9,344 × 10⁻⁵ | 1,945 × 10⁻⁴ | 3,950 × 10⁻⁵ | 1,856 × 10⁻⁵ |
| 256 · 6,25 m · 0,03125 s | 512 | 0,0144 | 2,353 × 10⁻⁵ | 4,914 × 10⁻⁵ | 1,000 × 10⁻⁵ | 4,615 × 10⁻⁶ |

Ces résultats vérifient la propagation isotherme linéarisée et la masse intégrée sur le cas construit. La validation des trajectoires avec ouvrages actifs et leur qualification physique restent ouvertes.

## Cha09 · Conduite longue de morgen

L’archive `morgen-1.2.zip` lue sur Zenodo porte le SHA-256 `de7d8f1d526bd5d23cec47f241c5a8ec768d4da830912c5ac904e7fafc0b54f2`. Le fichier `Cha09.net` confirme la longueur de 363 km et le diamètre de 1,422 m. Le fichier `period.ini` donne les quatre soutirages 463,33, 540,55, 386,11 et 463,33 kg/s. `sim_Cha09.m` impose le pas de 20 s. [Archive morgen 1.2, BSD-2-Clause](https://zenodo.org/records/7157808)

Le [cas Cha09 V4 du dépôt](../../cases/v4_morgen_cha09_period/README.md) réutilise la trajectoire morgen versionnée, avec 1 441 instants de 0 à 86 400 s et le SHA-256 `7a549aca04c0f42951a93b9f76edddc084d6e4a74aa8aebeb8c1726521f02b56`. Le rejeu GazFlow à `af5fb53` préserve les 16 comparaisons du contrat au seuil relatif de 1 %. Les écarts relatifs maximaux aux instants comparés sont de 0,5674 % pour la pression aval et 0,0466 % pour le débit injecté. Le noyau journalise **4 factorisations numériques sur 4 320 pas acceptés** et un défaut de stock global cumulé signé de `−6,820898e−9 kg`. La trajectoire morgen stockée fournit deux observables de frontière. Le défaut de stock et le nombre de factorisations restent des diagnostics GazFlow, distincts d’une comparaison de stock à une référence externe.

```sh
docker compose run --rm --no-deps back sh -ec '
  cases=$(mktemp -d)
  cp -r /app/docs/science/validation/cases/v4_morgen_cha09_period "$cases/"
  cargo --config profile.dev.package.gazflow-core.opt-level=2 run --locked --offline \
    -p gazflow-core --example validation_cases -- "$cases"
'
```

## Trajectoires indépendantes sur 24 h

La [recette sur réseaux passifs](reseaux-passifs.md) confronte GazFlow à un deuxième code sur trois grilles, pour les 24 h du 11. Elle conserve le contre-exemple du 40 à frontières brutes et compare séparément un témoin 40 à pressions relevées avec les soutirages TRR154 inchangés.
