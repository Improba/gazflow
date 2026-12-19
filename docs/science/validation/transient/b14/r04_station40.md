# R04, travail et limites sur les trois journées originales du 40

## Périmètre et critères avant lecture complète

Le [contrôle de station](station40.md) et le [service aux sorties](service40.py)
restent obligatoires. La présente extension se limite à B14 v1, aux trois
variantes inchangées de GasLib-40 et au moteur de publication `ce23221`
en profil release avec IPOPT compilé. Aucun appel à IPOPT n’est requis.
Le réseau compte 39 conduites, cinq stations en dérivation forcée et une
station en compression à vitesse imposée. Il ne contient aucun régulateur
de pression distinct. Les limites sont contrôlées à chaque pas publié,
sans extrapoler entre instants. Le [cas de régulation](../b05/regulateur-r03.md)
et les [essais de saturation et de changement de mode](../../stations/b06.md)
conservent leurs propres critères.

Le contrôle relie la révision moteur et les empreintes des neuf parcours
au fichier B14, aux trois ZIP et aux trois exports d’API. Il vérifie
l’identité des trois XML locaux grâce aux empreintes publiées dans
[reference40.py](reference40.py). Le réseau JSON du ZIP est distinct
de sa sérialisation typée interne. Chacune a une empreinte propre.
Le lecteur vérifie les extrémités, pertes, prises de combustible et
bornes des six stations, la configuration, les coefficients de la machine
et de la turbine 4 et les unités de vitesse. Il exige le départ stationnaire,
le verdict d’équilibre positif et les quatre écarts dans les tolérances
du solveur. Les exports ne contiennent pas le profil complet de station à
zéro seconde. La première observation détaillée est celle de 300 s.

Pour ce jeu, les débits normaux du réseau sont en milliers de m³ par heure
à 101 325 Pa et 273,15 K. Le calcul utilise 0,785 kg/m³ normaux et
40 % de la nomination à la source 3. La température indiquée dans le
réseau pour cette source est 0 °C. La fermeture B14 fixe séparément
288,15 K à l’aspiration, un gaz idéal, κ = 1,3, une ambiance de 15 °C
et un PCI de 50 MJ/kg. Ce PCI est une hypothèse du banc. Le lecteur ne
le déduit pas de la valeur calorifique volumique du fichier réseau.

Le calcul indépendant de [la station 4](reference40.py) ferme le bilan
de combustible à la pression d’aspiration publiée. Sur la base du débit
livré prédit et de cette pression, le lecteur recalcule Q en m³/s réels.
Les [polynômes de machine](../../../model/turbo-gaslib.md) prennent Q et
7 000 tr/min. Ils donnent H en kJ/kg et le rendement η. Le travail
spécifique d’arbre vaut 1 000 H/η en J/kg. Multiplié par le débit
livré en kg/s, il donne la puissance d’arbre en W. La température
de refoulement vaut 288,15 K plus le travail spécifique divisé par cp.
Le [plafond de turbine](../../../model/04a-drives.md) dépend de la vitesse
en tr/min et de l’ambiance en °C. La consommation chimique est une
quadratique de la puissance d’arbre en kW. Ces courbes publiques ne sont
pas des mesures de site. Aucune valeur de refoulement, de puissance ou
de débit livré issue du calcul n’ajuste la prédiction.

Chaque comparaison de pression conserve 1 Pa, chaque comparaison de débit
massique 10⁻⁶ kg/s. Pour les grandeurs supplémentaires, l’écart maximal
admis est 10⁻⁸ fois la plus grande des valeurs entre 1 unité SI et le
module de la référence. Pour la vitesse, l’échelle reste 11 600/60 tr/s.
Il faut retrouver les treize marges de la station 4 et les deux marges de
débit de chacune des cinq dérivations. Aucun mode inattendu, dépassement
ou manque n’est accepté. Seule la consigne de vitesse est active. Chaque
minimum de marge est relié au premier pas correspondant dans la synthèse,
avec son unité, son sujet et ses comptages. Le bilan station vérifie les
deux ports, le combustible et le débit livré. Le bilan réseau additionne
dans l’ordre les résidus publiés, exige l’identité des cumuls signé et
absolu et borne le module du premier à 10⁻⁷ kg comme en [B14](journee.md).

L’énergie à l’arbre rapportée par la somme des puissances de fin de pas
multipliées par 300 s est un indicateur sur la grille. Les étapes internes
TR-BDF2 manquent pour en faire une intégrale du moteur. L’état interne
n’est pas disponible pour refaire la quadrature spatiale du stock. Le
lecteur ne valide ni la pression d’aspiration, ni la trajectoire hydraulique
par une seconde simulation, ni l’efficacité d’une installation réelle.

## Résultat de la relecture du 18 décembre 2026

**Accord local sur les trois journées du 40.** Les trois trajectoires
conservent la consigne de la station 4 et les cinq dérivations aux
864 instants publiés. Le lecteur a contrôlé 5 184 états de station,
19 872 valeurs de marge et 25 056 débits aux sorties. L’équilibre initial
est déclaré et les quatre écarts publiés sont admissibles. Les trois
journées satisfont le seuil sur le cumul signé des résidus réseau.

| Variante | Travail spécifique à l’arbre (kJ/kg) | Somme à droite (GJ) | Réserve d’arbre min. (kW) | Débit livré min. à la station 4 (kg/s) | Cumul signé réseau (kg) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Nominale | 19,403 à 19,418 | 105,806 | 1 497,43 | 63,09216 | −2,025 × 10⁻⁹ |
| Pointe | 19,387 à 19,417 | 105,767 | 1 497,52 | 63,09216 | +1,092 × 10⁻¹⁰ |
| Indisponibilité | 18,783 à 18,806 | 102,446 | 1 535,98 | 63,09417 | −4,228 × 10⁻¹⁰ |

Les valeurs du tableau sont arrondies. Sur les 864 points, les plus
petites marges de pompage et d’étouffement recalculées valent respectivement
32,913 et 7,818 kJ/kg. Les écarts absolus maximaux avec la publication sont
inférieurs à 5,14 × 10⁻⁶ W à l’arbre et à 1,35 × 10⁻⁵ W pour l’entrée
chimique. Ils restent sous 2,59 × 10⁻⁶ Pa au refoulement et
1,21 × 10⁻¹³ kg/s pour le combustible et le débit livré. Le plus grand
écart de débit aux sorties du réseau est inférieur à 3,91 × 10⁻¹⁴ kg/s.

La faible différence de puissance teste deux implémentations de la même
loi, conditionnées par une même pression amont. Il n’y a ni mesure de
puissance indépendante sur site ni essai de franchissement d’une butée
dans ces journées. Le fonctionnement de la station 4 reste à vitesse
constante. Les six autres études de la campagne ne sont pas acceptées
par ce résultat. Le rapport global F1 conserve `all_checks_passed=false`.

## Reproduction et contre-épreuves

`TRANSPORT` désigne le répertoire du parcours F1 qui contient
`v1-report.json`, `v1-ui.log`, `v1.b14` et le sous-répertoire `v1/`
des ZIP et exports nommés par leurs empreintes. Depuis la racine du dépôt,
exécuter le [lecteur](r04_station40.py) avec les fichiers
`GasLib-40.net`, `GasLib-40.cs` et `GasLib-40.scn` en lecture seule.

```sh
D=docs/science/validation/transient/b14
python3 -B -m unittest discover -s "$D" -p test_r04_station40.py -v
python3 -B "$D/r04_station40.py" "$TRANSPORT" back/dat
```

Le code de sortie 0 indique l’accord dans ce périmètre, 1 un écart de
calcul ou de décision et 2 une preuve manquante ou incompatible. Les
[six tests synthétiques](test_r04_station40.py) vérifient un cas fermé,
le sens des ports en dérivation et les refus sur consommation, puissance,
conditions normales, unités, coefficients permutés, sujet de marge,
horodatage et comptage. Leurs données sont indépendantes des 864 points.

| Pièce | SHA-256 |
| --- | --- |
| Protocole avant évaluation, 68 premières lignes du présent document, UTF-8 et LF | `2434d860f9b56015251e771d359f7fff607afb69480715ca83346ca163fcd826` |
| Lecteur exécuté | `3ad71fa3d8ecfee97ef412ecc140392e530cbb08085928fa62080fe2b14b9964` |
| Binaire de publication | `7239699002f47e85538c43e6318f8176aad0f148a27b34fcd9a5bb57dd484aa6` |
| Rapport F1 d’entrée | `a163803daf96cb840fd9203a8e56cc57d630e84482be69371136ecc1b5cbcc40` |
| Rapport du lecteur R04 | `8fa406d2fb35f7e3b46fae7b8f469cc55aa2596a79ee42ed35c0ee6b1fed5ff2` |

Ces empreintes identifient la lecture des fichiers conservés. Une nouvelle
exécution des trajectoires peut modifier les identifiants et les durées.
