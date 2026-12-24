# Viscosité des mélanges méthane-hydrogène (V2)

Les 15 points proviennent des tableaux 6 à 10 d'Owuna et al. (2024). Les propriétés mesurées
au viscosimètre capillaire sont exprimées en Pa·s. Les fractions molaires, les températures
et les pressions absolues sont reprises telles que publiées, avec conversion des MPa en Pa.
Les points couvrent 0, 10, 19,97, 50,19 et 100 % H₂, 273 à 324 K et 10,7 à 247,5 bar.
Article : Owuna, Chapoy, Ahmadi et Burgass, *Viscosity of Hydrogen and Methane Blends:
Experimental and Modelling Investigations*, International Journal of Thermophysics 45,
article 119 (2024), CC BY 4.0.
[Article et tableaux](https://doi.org/10.1007/s10765-024-03394-4)

La comparaison associe l'incertitude expérimentale élargie du point à la dispersion de la
corrélation. Pour les trois mélanges, le terme relatif est l'AARD publié de la corrélation LJ.
Pour le contrôle au méthane, il vient de la dispersion LGE. Pour le contrôle en hydrogène
pur, il correspond à la plus grande dispersion publiée pour les trois mélanges étudiés.

| Points, dans l'ordre des identifiants | Incertitudes élargies, µPa·s | Dispersion relative |
|---|---|---|
| 01, 02, 03 | 0,44 / 0,59 / 0,49 | 2,7 % |
| 04, 05, 06 | 0,50 / 0,60 / 0,50 | 2,39 % |
| 07, 08, 09 | 0,64 / 0,69 / 0,78 | 3,15 % |
| 10, 11, 12 | 0,41 / 0,46 / 0,47 | 3,87 % |
| 13, 14, 15 | 0,27 / 0,28 / 0,29 | 3,87 % |

Le seuil par point, en Pa·s, est la somme de l'incertitude élargie convertie et de la
viscosité expérimentale multipliée par la dispersion relative. Le champ
`absolute_tolerance` contient ce seuil total et `relative_tolerance` vaut zéro.
Le harnais et le test Rust comparent donc le même seuil.
[Corrélation LGE](https://doi.org/10.2118/1340-PA)

GazFlow calcule la masse volumique par GERG et injecte le résultat dans LGE ou dans
l'approximation à un fluide de Galliéro. L'écart relatif maximal observé sur les quinze points
est 4,04 %. Depuis l'ajout de la transition continue entre LGE et Lennard–Jones pour moins de
1 % d'H₂, ce résultat est inchangé : le méthane pur reste sous LGE et tous les mélanges mesurés
contiennent au moins 10 % d'H₂. Le cas ne qualifie pas les traces d'H₂, la plage de transition
ni les espèces ajoutées par Svehla (1962) et Chung et al. (1988). Il ne qualifie pas non plus les mélanges à haute teneur en CO₂, les états diphasiques,
ou les plages de composition et de température absentes des mesures.
[Test d'intégration](../../../../../back/crates/gazflow-core/tests/gas_transport.rs)
