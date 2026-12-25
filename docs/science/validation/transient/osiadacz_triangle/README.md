# Réseau triangulaire d'Osiadacz

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

A. J. Osiadacz, *Simulation and Analysis of Gas Networks*, E. & F. N. Spon, Londres, 1987, ISBN 0-419-12480-2. Les notices consultées donnent la référence de l'ouvrage et un aperçu limité. Les valeurs d'origine et une série temporelle exploitable pour ce cas n'ont pas été retrouvées dans ces accès. [Notice Open Library](https://openlibrary.org/books/OL15035571M/Simulation_and_analysis_of_gas_networks) · [Aperçu de l'édition américaine](https://books.google.com/books/about/Simulation_and_Analysis_of_Gas_Networks.html?id=cMxTAAAAMAAJ)

Le [rejeu face aux courbes attribuées à SIMONE](simone.md) compare
343 points par configuration sur 24 h. Le stock dépend des paramètres
pseudo-critiques, non renseignés dans la fiche d’origine. Conserver la
référence V4 partielle et les résultats des deux hypothèses.

## Reproduction publiée par Pambour et al.

Le modèle de Pambour, Bolado-Lavin et Dijkema compare ses pressions aux résultats attribués à Osiadacz, à Ke et Ti et à SIMONE. La figure 4 et les tableaux 4 et 5 donnent les paramètres ci-dessous pour la reproduction de Pambour. [Pambour et al., §4.1](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf#page=12)

| Conduite | Diamètre (m) | Longueur (km) |
| --- | ---: | ---: |
| 1 → 3 | 0,600 | 80 |
| 1 → 2 | 0,600 | 90 |
| 2 → 3 | 0,600 | 100 |

L'entrée 1 est maintenue à 50 bar. Le calcul part d'un état stationnaire avec des retraits de 20 et 40 Sm³/s aux nœuds 2 et 3. La figure 5 donne les profils sur 24 h. Le tableau 5 indique 273,15 K et 1,01325 bar comme conditions de référence des volumes, une densité relative de 0,6 et une température de gaz de 278 K. Les paramètres du modèle comprennent une maille par conduite, un pas de 180 s et une rugosité de 0,012 mm. L'article attribue à Osiadacz dix mailles par conduite et un facteur de frottement constant de 0,012. [Pambour et al., §4.1, tableaux 4 et 5 et notes 9 à 11](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf#page=12)

Les retraits de la figure 5 suivent des segments linéaires entre 0, 4, 12, 20 et 24 h. Les valeurs sont respectivement 20, 30, 10, 30 et 20 Sm³/s au nœud 2, et 40, 50, 30, 50 et 40 Sm³/s au nœud 3. [Pambour et al., figure 5](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf#page=13)

[`reference-input.json`](reference-input.json) donne à L6 la géométrie, le modèle, le pas et l'interpolation des conditions de Pambour. La topologie suit les orientations du tableau 4. Le datum commun est choisi à zéro pour les conduites horizontales de la référence du §4.1, avant l'étude d'inclinaison du §4.2. Les pressions en bar employées dans les équations d'état sont lues en absolu. Les retraits restent positifs et sont exprimés en volume standard. En débit massique, il faudra appliquer `ṁ = −ρₙ Q` aux frontières de retrait. [Pambour et al., §3.1, §4.1 à §4.2 et équation (A.3)](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf)

## Fermetures et données nécessaires au rejeu V4

- **Pambour.** Le §4.1 utilise le système isotherme STE du §3.2, qui conserve l'accumulation dans la continuité et néglige l'inertie locale et convective dans la quantité de mouvement. La perte de pression repose sur les débits, la compressibilité et le frottement moyennés par tronçon. L'équation (10) décrit l'EOS de Papay, qui demande `p_c` et `T_c`. Le tableau 5 indique la densité relative 0,6 et l'état standard, sans chiffrer les deux paramètres critiques ni donner de composition ou de corrélation qui les détermine. La masse volumique standard `ρₙ` et la constante spécifique `R` utilisées dans les équations (A.1) et (A.3) ne sont pas chiffrées non plus. Le §3.1 présente Colebrook-White (6), son approximation de Hofer (8) et la correction d'efficacité (9). Le §4.1 donne la rugosité mais ne précise pas le choix entre les deux lois ou la valeur de l'efficacité. [Pambour et al., §3.1, §3.2, tableau 5 et annexe A](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf)
- **Osiadacz.** Les notes 9 et 10 attribuent 10 tronçons par conduite et un facteur de Darcy constant de 0,012 aux courbes d'Osiadacz. Le §4.1 suggère que le frottement et le traitement de la compressibilité expliquent une partie de l'écart, sans spécifier la loi de compressibilité, ses paramètres ni le pas d'intégration d'origine. Le pas de 180 s du tableau 5 appartient à la reproduction de Pambour. Le livre d'Osiadacz reste la source à consulter pour ces paramètres. [Pambour et al., §4.1 et notes 9 et 10](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf#page=11)
- **SIMONE.** Les figures 6 à 8 permettent des lectures graphiques indépendantes. Le §4.1 ne documente pas la version ni les fermetures utilisées pour ces courbes. [Pambour et al., §4.1](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf#page=11)

## Extraction des pressions de la figure 6

[`figure-6-osiadacz.csv`](figure-6-osiadacz.csv) contient 49 instants à 30 minutes d'intervalle et les pressions en bar pour les nœuds 2 et 3. [Le script d'extraction](extract_figure_6.py) sélectionne les deux tracés vectoriels rouges pointillés identifiés par la légende Osiadacz, puis lit le début et les extrémités de leurs 48 segments de Bézier. Il étalonne l'abscisse sur 0 à 24 h et l'ordonnée sur les sept lignes de grille de 50 à 47 bar. Au rendu à 180 dpi, les 3 bar occupent environ 374 pixels. Un pixel vaut environ 0,008 bar. Le CSV est arrondi au centième de bar et sa tolérance de lecture graphique est de ±0,01 bar. Elle ne quantifie ni l'écart de la reproduction publiée à l'ouvrage original, ni un seuil d'accord avec GazFlow. [Pambour et al., figure 6, p. 684 du journal](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf#page=14)

```bash
python3 extract_figure_6.py pambour.pdf > figure-6-osiadacz.csv
```

Le script utilise PyMuPDF 1.21.1. Le PDF universitaire utilisé avait pour SHA-256 `27e9412fd28c529505a9ad1f184809687647f242a53a8d66126bd644c54ca9ee`.

Sur ces mêmes 49 instants, la pression attribuée à Osiadacz diffère de celle du modèle Pambour de jusqu'à 0,40 bar au nœud 2 (6 h) et de jusqu'à 0,44 bar au nœud 3 (22 h). Ces écarts sont calculés sur les courbes publiées et servent à caractériser les divergences, sans fournir de seuil de validation. [Pambour et al., figure 6](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf#page=14)

## Débits Pambour et SIMONE

[`figures-7-8-pambour-simone.csv`](figures-7-8-pambour-simone.csv) conserve 13 instants espacés de 2 h. Pour chaque source, la figure 7a donne le **débit moyen le long de chaque conduite**, et la figure 8a le débit injecté au nœud 1. Les colonnes `pambour_*` suivent les traits continus du modèle des auteurs. Les colonnes `simone_*` suivent les traits mixtes de SIMONE. Les mesures sont en Sm³/s. Le §4.1 précise qu'Osiadacz n'a pas fourni ces résultats. [Pambour et al., figures 7a et 8a](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf#page=14)

Une plage de 60 Sm³/s occupe environ 372 pixels à 180 dpi, soit 0,162 Sm³/s par pixel. Les valeurs sont arrondies à 0,1 Sm³/s, avec une tolérance de lecture de ±0,3 Sm³/s. Les sommets retenus sont à moins d'une seconde des heures nominales. Les courbes de débit de conduite ne se comparent qu'à des débits moyennés sur les conduites dans L6.

```bash
python3 extract_figures_7_8.py pambour.pdf > figures-7-8-pambour-simone.csv
```

Le dépôt institutionnel diffuse la version éditeur sous Taverne. Cette fiche conserve les données numériques relevées, les unités, les sources et l'extracteur. Le PDF et les figures restent accessibles auprès du dépôt institutionnel. [Notice universitaire et conditions d'accès](https://research.rug.nl/en/publications/an-integrated-transient-model-for-simulating-the-operation-of-nat/)

Ce scénario reste une **référence V4 partielle** dans la matrice. L6 dispose des entrées publiées et des contrôles graphiques, mais la qualification attend des fermetures et une base massique documentées. Le fichier d'entrée reste en dehors du harnais des cas exécutables.

## Reproduction de Hafsi, Ayed et Elaoud

Le §4.2 reprend la géométrie triangulaire et donne les paramètres de sa propre équation d’état linéaire. Les équations (1) et (2) utilisent un frottement de Darcy. La température est de 278 K, la masse molaire de 16,04 g/mol et la masse volumique de conversion des retraits de 0,7096 kg/m³. Le coefficient de frottement imprimé est 0,001. Les paramètres de compressibilité sont α = −1,9025 × 10⁻⁸ Pa⁻¹ et β = 0,9929 pour Z(p) = αp + β. [Hafsi, Ayed et Elaoud, équations (1) et (2), §4.2, tableaux 1 et 2, figures 5 à 7](https://www.scientificbulletin.upb.ro/static/pdfs/rez387_675315.pdf)

À l’équilibre, l’intégrale de p/Z(p) entre les pressions aval et amont vaut λRLṁ|ṁ|T/(2D A²), avec R spécifique. Sur trois conduites de même diamètre et de même frottement, la somme des pertes sur la boucle fixe le partage des débits. Avec les deux retraits publiés (14,192 et 28,384 kg/s), le calcul indépendant donne 22,40908, 20,16692 et 5,97492 kg/s dans les conduites 1, 2 et 3. L’écart maximal avec le tableau 2 est de 0,000485 kg/s. Le bilan de ce tableau donne lui-même des écarts de 0,0003 et 0,0006 kg/s aux sorties.

| Pression à t = 0 | Valeur issue de l’équation (2) et du λ imprimé | Courbe rouge des auteurs | Écart |
|---|---:|---:|---:|
| Nœud 2 | 49,9012 bar | 48,99 bar | +0,91 bar |
| Nœud 3 | 49,8915 bar | 48,91 bar | +0,98 bar |

L’incertitude de lecture retenue est ±0,04 bar. À 120 dpi, un pixel vertical représente environ 0,010 à 0,013 bar. La sélection couvre trois colonnes et tient compte de l’épaisseur du trait. La légende couvre la courbe au nœud 2 à 14 h, d’où une case vide. Les paramètres imprimés échouent au contrôle de pression dès l’état initial. La cause de l’écart reste ouverte. Les débits du tableau restent un contrôle distinct. [Relevé des figures 6 et 7](hafsi-figures-6-7.csv) · [Calcul et extraction reproductibles](check_hafsi.py)
