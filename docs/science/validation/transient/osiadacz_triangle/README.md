# Réseau triangulaire d'Osiadacz

A. J. Osiadacz, *Simulation and Analysis of Gas Networks*, E. & F. N. Spon, Londres, 1987, ISBN 0-419-12480-2. Les notices consultées donnent la référence de l'ouvrage et un aperçu limité. Les valeurs d'origine et une série temporelle exploitable pour ce cas n'ont pas été retrouvées dans ces accès. [Notice Open Library](https://openlibrary.org/books/OL15035571M/Simulation_and_analysis_of_gas_networks) · [Aperçu de l'édition américaine](https://books.google.com/books/about/Simulation_and_Analysis_of_Gas_Networks.html?id=cMxTAAAAMAAJ)

## Reproduction publiée par Pambour et al.

Le modèle de Pambour, Bolado-Lavin et Dijkema compare ses pressions aux résultats attribués à Osiadacz, à Ke et Ti et à SIMONE. La figure 4 et les tableaux 4 et 5 donnent les paramètres ci-dessous pour la reproduction de Pambour. [Pambour et al., §4.1](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf#page=12)

| Conduite | Diamètre (m) | Longueur (km) |
| --- | ---: | ---: |
| 1 → 3 | 0,600 | 80 |
| 1 → 2 | 0,600 | 90 |
| 2 → 3 | 0,600 | 100 |

L'entrée 1 est maintenue à 50 bar. Le calcul part d'un état stationnaire avec des retraits de 20 et 40 Sm³/s aux nœuds 2 et 3. La figure 5 donne les profils sur 24 h. Le tableau 5 indique 273,15 K et 1,01325 bar comme conditions de référence des volumes, une densité relative de 0,6 et une température de gaz de 278 K. Les paramètres du modèle comprennent une maille par conduite, un pas de 180 s et une rugosité de 0,012 mm. L'article attribue à Osiadacz dix mailles par conduite et un facteur de frottement constant de 0,012. [Pambour et al., §4.1, tableaux 4 et 5 et notes 9 à 11](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf#page=12)

La figure 6 donne une comparaison graphique des pressions calculées. L'article précise que ses figures de débit et d'inventaire ne disposent pas de résultats correspondants d'Osiadacz. Aucune courbe n'a été convertie en seuil chiffré V4. L'adaptateur morgen actuel impose les frontières à des nœuds terminaux orientés et ne représente pas ce triangle tel que publié. En l'état, cette fiche conserve les données de l'article et laisse ouverte la comparaison V4 de pression et de débit. [Pambour et al., §4.1, figures 5 à 8](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf#page=13)
