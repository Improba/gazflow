# Jusqu’où suit-on la détente dans un tube isolé ?

[Comparaison aux 16 capteurs](mesures/README.md) · [Influence du frottement et de la paroi en acier](paroi/README.md)

Sur le [témoin d’azote idéal](azote.json), les deux fronts atteignent les
fonds fermés à **179,74 ms**. Ils reviennent aux lèvres à **310,60 ms**.
À cette date, les deux ouvertures ont libéré **5,695 kg** sur les 9,841 kg
initiaux. Le calcul s’arrête dès le premier retour à une lèvre, y compris
lorsque l’ouverture décentrée laisse un côté encore partiellement au repos.

Le [banc analytique](../../../../../../back/crates/gazflow-study/src/tube.rs)
suppose un tube droit de section constante, fermé aux deux bouts avant
une coupure instantanée de pleine section. Les deux lèvres débouchent
librement et indépendamment à la même contre-pression. Le gaz initialement
uniforme et au repos se détend sans frottement ni échange de chaleur.
La paroi est rigide. Le modèle ignore la dynamique d’ouverture, les jets
extérieurs, les branches, les changements de phase et les effets de gaz réel.
**Ce témoin mathématique ne qualifie aucune rupture réelle.**
Le [refus du moteur de réseau](../README.md) reste en vigueur.

La [comparaison avec les seize capteurs de l’essai 11](mesures/protocole.md)
étudie séparément l’effet de la réflexion sur les baisses de pression.

## Rejouer le témoin

Depuis la racine du dépôt, sur un poste autorisé au calcul local.

```sh
docker compose run --rm --no-deps -T back sh -ec '
  cargo test --locked -p gazflow-study --lib tube::tests
  cargo run --locked -q -p gazflow-server --bin gazflow-back -- tube ../docs/science/validation/transient/e06/tube49/azote.json
'
```

La commande `gazflow-back tube fichier.json` et
[`POST /api/v2/studies/tube`](../../../../../contracts/openapi-v2.yaml)
acceptent les sept champs suivants, sans champ supplémentaire. Le corps
JSON est limité à 16 Kio. En mode protégé, utiliser le service authentifié.
Toutes les pressions sont absolues.

| Champ | Unité | Domaine |
|---|---|---|
| `length_m` | m | Longueur L > 0 |
| `opening_m` | m | Abscisse b depuis le fond gauche, 0 < b < L |
| `diameter_m` | m | Diamètre intérieur D > 0 |
| `pressure_pa_abs` | Pa | Pression initiale p₀ > 0 |
| `temperature_k` | K | Température initiale T₀ > 0 |
| `back_pressure_pa_abs` | Pa | Contre-pression strictement entre 0 et p₀ (5/6)⁷ |
| `sensors_m` | m | 1 à 8 abscisses distinctes de 0 à L inclus, sauf b |

Les données doivent être finies. Les échelles de calcul positives
(pression, masse, durée, débit, etc.) doivent rester représentables en
double précision normalisée. Ces contrôles numériques ne vérifient pas
l’applicabilité de la loi de gaz parfait à l’azote réel.

Le rapport `isolated_tube_first_return/v1` donne 121 échantillons
équidistants, bornes incluses. Le premier représente l’état initial.
Les pressions suivent l’ordre des capteurs. Les instants `arrival_s`
et `reflection_s` indiquent le passage géométrique du front direct et du
front réfléchi **au capteur**, indépendamment du pas d’affichage.
Au fond, ils coïncident. Sur le côté long, ces dates peuvent dépasser
`horizon_s`. Elles restent des repères géométriques propres à ce côté.
Aucune pression ni masse cumulée n’est prolongée au-delà de la fenêtre
commune. Un front continu ne donne pas une date de franchissement
d’un seuil instrumental.

| Abscisse du témoin (m) | Arrivée (ms) | Retour au capteur (ms) | Pression en fin de calcul (bar abs) |
|---:|---:|---:|---:|
| 0 | 179,74 | 179,74 | 15,7912 |
| 30,827 | 89,87 | 252,75 | 15,4180 |
| 77,0675 | 44,94 | 282,77 | 14,9559 |
| 123,308 | 179,74 | 179,74 | 15,7912 |

## De l’ouverture au premier retour

On fixe γ = 7/5 et R = 8,31446261815324 / 0,0280134 J/(kg·K).
La célérité initiale vaut a₀ = √(γRT₀), la densité ρ₀ = p₀/(RT₀)
et la section A = πD²/4. Sur chaque côté de longueur ℓ, l’axe local
part de la lèvre vers le fond. Pour une abscisse globale q, on pose
X = |q − b|/ℓ et τ = t a₀/ℓ. La célérité réduite c = a/a₀ suffit pour
calculer p = p₀ c⁷ et ρ = ρ₀ c⁵.

- Jusqu’à τ = X le gaz est au repos, c = 1.
- Dans [l’éventail initial](../detente/amorcage/ideal.md), c = (5 + X/τ)/6.
  La vitesse réduite est v = 5(c − 1). À la lèvre, v = −c et c = 5/6
  dès l’ouverture. D’où la pression sonique p₀ (5/6)⁷, soit 14,3169 bar
  absolus sur le témoin.
- Le premier front réfléchi suit dX/dτ = v − c depuis X = τ = 1.
  Sa position vaut X = 6τ^(2/3) − 5τ. La fonction y²(6 − 5y) décroît
  strictement de 1 à 0 pour y = τ^(1/3) entre 1 et 6/5. Son inversion
  fournit la date du retour au capteur. À X = 0, on obtient τ = 216/125.

La fenêtre commune finit donc à t = (216/125) min(b, L − b)/a₀.
Jusqu’à cette date, le débit sortant de **chaque** lèvre reste égal à
A ρ₀ a₀ (5/6)⁶, soit 9,16773 kg/s sur le témoin. La masse initiale vaut
A L ρ₀. Le champ `discharged_mass_kg` cumule deux fois le débit d’une
lèvre multiplié par le temps écoulé.

## Célérité dans la zone réfléchie

On reprend [l’hodographe du tube droit](../rupture40/methode.md) avec
0 ≤ s ≤ r ≤ 1/6, c = 1 − r − s et z = rs/c. La primitive de position
s’y simplifie en posant d = r − s.

```text
τ = (1 + 6z + 6z²)/c³
X = 1 − d K                  K = 5τ − (1 + c + 2z)/c²
```

À τ fixé, une seule inconnue suffit. En posant u = τ c³, la racine
positive ou nulle est z = (u − 1)/(3 + √(3 + 6u)). On remplace ensuite
d² par (1 − c)² − 4cz et on cherche d² K² = (1 − X)² entre la célérité
au front τ^(−1/3) et 1. K est positif dans le domaine. Le calcul du
carré permet de garder la borne 1 même si d² devient négatif dès que
l’on dépasse le fond.

L’unicité se lit dans les relations caractéristiques de l’hodographe.
Sur une ligne de temps constant, ds/dr = −τᵣ/τₛ avec τₛ ≥ τᵣ > 0
pour r ≥ s. Ainsi dc/dr = τᵣ/τₛ − 1 ≤ 0, strictement négatif hors du fond,
et dX/dr = −2c τᵣ < 0. La célérité croît donc du front vers le fond.
Les deux inversions utilisent chacune 52 dichotomies sur un intervalle
de largeur au plus 0,2. La précision effective reste limitée par
l’arrondi des opérations en double précision.

## Contrôles numériques

Les tests Rust confrontent le témoin à la [primitive en r et s](../rupture40/retour.py)
et vérifient trois points rationnels de cette solution, dont le fond.
Ils vérifient aussi la continuité avec l’éventail au retour du front,
la symétrie par inversion du tube, les dates hors fenêtre, les refus et
la conservation de l’ordre des capteurs. La tolérance relative de
2 × 10⁻¹³ sur les valeurs de référence laisse une marge pour les
arrondis des puissances et des inversions.

Un autre test reconstruit ρ = ρ₀ (p/p₀)^(5/7) depuis le profil de pression.
Il intègre Aρ par la règle de Simpson en séparant les zones au front
direct ou réfléchi, avec 128 panneaux par zone. À trois abscisses de
coupure et six dates, il compare **de chaque côté** le stock intégré
augmenté de la moitié du rejet total au stock initial de ce côté.
Le résidu toléré vaut 10⁻¹⁰ du stock initial local. Cette marge tient
compte de l’erreur de quadrature. La masse du profil et le débit à la
lèvre sont calculés séparément. Ces contrôles vérifient les équations
sous les hypothèses choisies. Pour juger de leur pertinence physique,
la [comparaison aux mesures](mesures/README.md) porte sur les baisses
de pression de la moitié droite. Le calcul à deux sorties ne représente
pas la masse réellement rejetée par le dispositif à une seule sortie.
