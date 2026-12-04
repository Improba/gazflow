# Viscosité des mélanges méthane-hydrogène (V2)

Les 15 points proviennent des tableaux 6 à 10 d'Owuna et al. (2024). Les propriétés mesurées
au viscosimètre capillaire sont exprimées en Pa·s. Les fractions molaires, les températures
et les pressions absolues sont reprises telles que publiées, avec conversion des MPa en Pa.
Les points couvrent 0, 10, 19,97, 50,19 et 100 % H₂, 273 à 324 K et 10,7 à 247,5 bar.
[Article et tableaux](https://doi.org/10.1007/s10765-024-03394-4)

La comparaison associe l'incertitude expérimentale élargie du point à la dispersion de la
corrélation. Pour les trois mélanges, le terme relatif est l'AARD publié de la corrélation LJ
pour la composition considérée (2,39 %, 3,15 % et 3,87 %). Pour le contrôle au méthane, il vaut
2,7 % d'après la dispersion LGE (Lee et al.). Pour le contrôle en hydrogène pur, on utilise
3,87 %, la plus grande dispersion publiée pour les trois mélanges étudiés. Ce contrôle
supplémentaire borne les points mesurés ci-joints. La comparaison emploie la somme de
l'incertitude instrumentale absolue et de ce terme relatif.
[Corrélation LGE](https://doi.org/10.2118/1340-PA)

GazFlow calcule la masse volumique par GERG et injecte le résultat dans LGE ou dans
l'approximation à un fluide de Galliéro. L'écart relatif maximal observé sur les quinze points
est 4,04 %. Le cas ne qualifie pas les mélanges à haute teneur en CO₂, les états diphasiques,
ou les plages de composition et de température absentes des mesures.
[Test d'intégration](../../../../../back/crates/gazflow-core/tests/gas_transport.rs)
