# E05 et R20. Distribution à basse pression

[Maille basse pression entre deux détendeurs](cascade/README.md), inversion et comparaison de deux diamètres.

**Portée.** Cinq essais stationnaires vérifient les débits de branches, les profils
de pression en Pa absolus, les états de deux détendeurs et la sélection dans un
catalogue discret sous trois demandes. La référence est analytique. Les relevés
de Cracovie motivent le choix du dénivelé et le contrôle de signe de la pression
relative. Ils ne permettent pas de mesurer la précision de GazFlow sur ce réseau.

## Résultats du 17 décembre 2026

Les cinq essais Rust passent sur les 18 configurations prévues, sans essai
ignoré ni filtré. Les sept contrôles Python de la référence passent aussi.
Les unités et le profil exponentiel de la colonne ont fait l'objet d'une
seconde vérification indépendante.

| Essai | Configurations contrôlées | Résultat dans les tolérances annoncées |
|---|---:|---|
| Arbre | 2 | Partage de 8 g/s par sortie dans les deux orientations. La branche inversée porte un débit signé négatif. |
| Maille | 1 | Les deux chemins transportent 6,207708 et 9,792292 g/s. Les pressions à mi-parcours coïncident avec la cible commune. |
| Colonne | 4 | Dans les deux sens et sur les deux maillages, la pression absolue diminue et la pression relative à l'air local augmente. Les vingt pressions intérieures des deux profils raffinés respectent leurs cibles. |
| Détente | 2 | Les deux détendeurs régulent à 8 g/s. À 16 g/s seul le premier régule, le second s'ouvre complètement. |
| Diamètres | 9 | Six demandes intégralement servies et trois refus de pression aval. Les plus petits diamètres admissibles sont 63, 75 puis 90 mm. |

Pour chaque pression et chaque débit vérifiés, l'écart absolu est au plus
de 0,02 Pa et de 10⁻⁸ kg/s respectivement. Ces bornes proviennent des
assertions réussies. Le journal ne donne pas les maxima exacts. La preuve
porte sur les configurations synthétiques décrites ci-dessous.

## Recherche et recevabilité

K. Kogut, P. Narloch, K. Kapusta et E. Zięba, *Fuels* 6(4), 82, 6 novembre
2025, [DOI 10.3390/fuels6040082](https://doi.org/10.3390/fuels6040082),
[article et tableaux](https://www.mdpi.com/2673-3994/6/4/82),
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Consultation
le 17 décembre 2026. [Extrait transcrit](krakow.csv) du §2.1 et de la
ligne « Measurement » du tableau 4. Les deux valeurs sont associées aux
altitudes en mètres et les décimales sont conservées. L'empreinte porte sur
cet extrait. La page HTML de l'éditeur n'est pas archivée ici.

Le point A est situé environ 1 100 m après C, 38 m plus haut. La pression
publiée passe de 2,600 à 2,788 kPa, soit +188 Pa. La discussion des densités
de l'air et du gaz suggère une lecture relative à l'air local. Le tableau
seul ne fixe pas cette référence. Aucun relevé B n'est donné sur cette ligne.
Les indications de dispersion des capteurs du tableau 3 concernent d'autres
identifiants. Il manque la série synchronisée des soutirages et des conditions
atmosphériques, la correspondance complète des capteurs, le détail hydraulique
par branche et l'incertitude propre à ce couple. Aucun débit volumique de
l'article n'est converti en débit massique sans base thermodynamique connue.
Le cas au repos ci-dessous reprend la hauteur, la longueur arrondie et une
pression relative choisie de 2,6 kPa. Il n'y a ni ajustement aux mesures ni
critère numérique de validation sur ces deux relevés.

## Protocole figé avant calcul du moteur

[Référence Python](reference.py) en arithmétique décimale à 36 chiffres,
sans dépendance au code GazFlow. Le [tableau de cibles](expected.json)
est arrondi en nombres flottants pour les [tests Rust](../../../../../back/crates/gazflow-study/tests/distribution_e05.rs).
Aucun aléa. Les équations sont les solutions fermées des
[lois isothermes](../../../model/02-pipe.md) dans les sous-domaines suivants.
Le gaz parfait de référence a R = 500 J/(kg·K), T = 26,85 °C = 300 K et
cp = 1 750 J/(kg·K). La composition CH₄ sert au calcul de transport. Les
valeurs de R et cp sont prescrites pour ce gaz fictif. La convection est
désactivée. Les quatre premiers essais imposent λ = 0,02 et μ = 10⁻⁵ Pa·s.

À plat, la loi intégrée donne
`p_amont² − p_aval² = λ (L/D) RT (q/A)²`, avec `A = πD²/4`, q positif
dans le sens physique de l'écoulement. Le signe stocké suit l'orientation
de la conduite. Les diamètres sont les diamètres intérieurs. La référence
convertit les millimètres en mètres et les grammes par seconde en kilogrammes
par seconde par division par 1 000. Le test Rust fournit directement les
débits SI. Les pressions des conditions aux limites restent absolues.

| Cas | Sollicitations | Observables libres attendues |
|---|---|---|
| Arbre | Injection de 16 g/s, tronc 100 m × 90 mm, deux branches 100 m × 75 mm, sorties à 103 325 Pa | 8 g/s par sortie, jonction à 103 388,452 Pa et tête à 103 490,371 Pa. Inverser le stockage d'une branche change le signe de son débit |
| Maille en losange | Tête à 103 925 Pa, deux chemins de 2 × 100 m, diamètres 75 et 90 mm, soutirage de 16 g/s | Partage proportionnel à D^(5/2), soit 6,207708 et 9,792292 g/s. Les pressions aux deux milieux valent 103 886,996 Pa et la sortie 103 848,978 Pa |
| Colonne au repos | 1,1 km, diamètre 75 mm, altitude de 227 à 265 m, pression au pied 103 925 Pa, débit nul | Profil exponentiel sur 1 et 11 mailles, dans les deux orientations, sommet à 103 667,134 Pa |
| Détente en cascade | Tête à 104 525 Pa, consignes 104 000 et 103 400 Pa séparées par 300 m × 75 mm | À 8 g/s les deux régulent, entrée du second à 103 810,649 Pa. À 16 g/s le second est grand ouvert et la pression aval tombe à 103 240,511 Pa |

La colonne suit `p(z) = p₀ exp(−9,80665 Δz/(RT))`. La pression de l'air
est une entrée synthétique calculée séparément avec R = 287 J/(kg·K),
T = 300 K, et 101 325 Pa au pied. Les conversions du noyau passent de
0,026 bar relatif à 1,03925 bar absolu en bas. Au sommet, avec 100 887,399 Pa
d'air, on attend 2 779,735 Pa relatifs, soit une hausse de 179,735 Pa.
Employer partout l'atmosphère du pied inverserait ce signe. Le banc refuse
une pression absolue non positive. GazFlow ne prédit pas l'atmosphère locale.

### Catalogue de diamètres

La comparaison [C08](../../nominations/c08/README.md) examine une conduite
horizontale de 300 m pour chaque diamètre disponible, avec 103 925 Pa à
l'entrée et un minimum de 103 325 Pa à la sortie. La rugosité k est 0,1 mm.
La référence utilise la branche turbulente de Nikuradse
`λ = [−2 log₁₀(k/(3,7D))]⁻²`. Le moteur emploie la viscosité du mélange.
Les scénarios sont indépendants, sans réserve, sans avarie et sans coût.
Le tableau donne les pressions absolues analytiques en Pa.

| Année | Débit en g/s | 63 mm | 75 mm | 90 mm | Minimum retenu |
|---|---:|---:|---:|---:|---:|
| 0 | 8 | 103 424,827 | 103 725,210 | 103 848,324 | 63 mm |
| 5 | 12 | 102 796,189 | 103 474,930 | 103 752,398 | 75 mm |
| 10 | 16 | 101 909,580 | 103 123,518 | 103 617,954 | 90 mm |

Chaque couple est évalué une fois à la demande entière. Les trois refus
doivent identifier la pression du nœud aval et restituer la pression
calculée. Aucune conclusion sur la quantité livrable à débit réduit ou sur
un optimum économique. Ce catalogue est une énumération dans le test. Le
choix automatique dans une étude utilisateur reste à traiter séparément.

## Contrôles et reproduction

Les écarts absolus sont contrôlés point par point à 0,02 Pa et 10⁻⁸ kg/s,
sans moyenne. La tolérance de pression vaut deux fois celle du contrôle
d'exploitation à 0,01 Pa et reste sous 0,01 % de la marge de 600 Pa.
Le seuil de débit est celui du rejeu C08 et vaut moins de deux millionièmes
du plus petit débit non nul de la maille. Les modes et diamètres doivent
correspondre exactement. Les valeurs imposées ne comptent que comme
contrôles d'entrée. Une pression en mbar présentée comme des Pa dans une
copie des cibles est détectée. Un calcul sans solution réelle positive
échoue explicitement.

Depuis la racine, dans l'environnement Docker préparé, exécuter les deux
contrôles séparément.

```bash
docker compose run --rm --no-deps back python3 -B /app/docs/science/validation/distribution/e05/test_reference.py
docker compose run --rm --no-deps back cargo test --locked -p gazflow-study --test distribution_e05 -- --nocapture
```

Empreintes SHA-256 avant exécution du moteur.

```text
4f5c1d26395c5135d183b691c7504d4d64d955baf72afb299d22ac89f03d4e29  reference.py
1915c47400cec00f6fee1c90f6e686e04e44169e2e1393bae950dac495e45f30  expected.json
2445eb12b51833a4fb060f3c4ce01a5f27480db31967fed630c4710ef22e6f77  krakow.csv
```

## Variation de la demande et du stock

Le [témoin transitoire](rampe.md) prolonge le contrôle de l’arbre. Depuis
le répertoire de travail du conteneur de développement du serveur, lancer

```sh
cargo test --locked -p gazflow-study --test distribution_ramp --test distribution_e05 -- --nocapture
```

Le 20 décembre, les cinq contrôles stationnaires et le test transitoire
passent. Sur 360 pas, les deux branches ont la même pression et le même
débit réorienté dans les tolérances prévues. Les fins de palier donnent
12, 6 et 8 g/s par sortie pour les deux orientations. Par rapport au stock
initial, la plus grande variation observée atteint 0,88003 g. Le test
reconstruit le stock depuis les pressions aux extrémités de chaque cellule.
Il vérifie l’écart avec la masse nette intégrée par le solveur. La réponse
transitoire réelle des réseaux de distribution reste à confronter à des
mesures synchronisées.
