# Recoupement GERG et CoolProp HEOS

Sur les 294 états de la grille, le flash pression-température libre de CoolProp 7.1.0 fournit 252 états. Pour chacun, le tableau donne l'écart maximal à la référence NIST du lot L2. Les erreurs sont relatives à la valeur NIST, sauf pour Joule-Thomson, où une différence absolue évite la division par une valeur proche d'un point d'inversion. L'outil compare aussi les dérivées de masse volumique, le coefficient isentropique et la capacité calorifique à volume constant. Le JSON adjacent conserve pour chaque maximum le point, les deux valeurs et l'écart. L'origine conventionnelle de l'enthalpie dépend du modèle.

| Composition | Flashs réussis | Z, % | ρ, % | cₚ, % | c, % | μⱼₜ, K/MPa |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Méthane pur | 42/42 | 0,02894 | 0,03061 | 0,19985 | 0,11644 | 0,01180 |
| Gaz H, NIST 1 | 42/42 | 0,02454 | 0,02662 | 0,23739 | 0,11509 | 0,01308 |
| Gaz B, GU1 | 42/42 | 0,02208 | 0,02376 | 0,13304 | 0,08943 | 0,00882 |
| 10 % H₂ dans CH₄ | 42/42 | 0,10667 | 0,10899 | 0,27407 | 0,03177 | 0,00662 |
| 20 % H₂ dans CH₄ | 42/42 | 0,11121 | 0,11350 | 0,26479 | 0,04699 | 0,01042 |
| 50 % H₂ dans CH₄ | 0/42 | indisponible | indisponible | indisponible | indisponible | indisponible |
| Hydrogène pur | 42/42 | 0,04181 | 0,04179 | 0,20009 | 0,05204 | 0,01870 |

GERG-2008 sert de référence pour le calcul monophasique du noyau. HEOS utilise les équations propres à ses fluides et ses paramètres binaires. Ces modèles peuvent donner des écarts même sur un corps pur. Le seuil relatif de 10⁻⁶ s'applique à la comparaison avec le programme GERG du NIST. [NIST GERG-2008, révision épinglée](https://github.com/usnistgov/AGA8/blob/3bdb9ab8ff317c618b0b59d1b704c2c86ddc5fce/AGA8CODE/C/GERG2008.cpp) · [Modèles de mélanges de CoolProp](https://coolprop.org/fluid_properties/Mixtures.html) · [Hydrogène dans CoolProp](https://coolprop.org/fluid_properties/fluids/Hydrogen.html)

## Diagnostic du mélange équimolaire

À 250 K et 100 000 Pa, le flash libre échoue pendant la recherche de densité pour une composition intermédiaire. Les 42 échecs du mélange équimolaire restent dans le rapport. Deux calculs supplémentaires permettent de caractériser la branche gazeuse à ce seul point.

| Vérification à 250 K | Résultat |
| --- | ---: |
| GERG du NIST, masse volumique | 0,434644652192 kg/m³ |
| HEOS, branche gaz explicitement imposée à 100 000 Pa | 0,434644256393 kg/m³ |
| HEOS, pression évaluée à la densité massique NIST | 100 000,091010 Pa |
| HEOS, dérivée isotherme de p par rapport à ρ sur la branche gaz | 229 940,06 Pa·m³/kg |
| HEOS, capacité calorifique à volume constant sur cette branche | 2 545,88 J/(kg·K) |

Le programme NIST utilise `DensityGERG(0)`. La comparaison porte sur la solution homogène, sans détermination de frontière de phase. Pour le diagnostic HEOS, imposer la phase court-circuite la recherche de stabilité du flash libre. La pente isotherme et la capacité calorifique positives établissent des conditions de stabilité locale. L'équilibre global et une validation indépendante de phase à 50 % H₂ restent ouverts. [Flash de CoolProp 7.1.0](https://github.com/CoolProp/CoolProp/blob/v7.1.0/src/Backends/Helmholtz/FlashRoutines.cpp)

## Reproduction

Avec l'image CoolProp 7.1.0 construite par le lot LV, depuis la racine du dépôt :

```sh
docker run --rm --network none --entrypoint python -v "$PWD:/src:ro" gazflow-lv-coolprop:7.1.0 /src/back/oracles/nist-gerg/compare_heos.py /src/docs/science/validation/cases/gerg-nist-grid
```
