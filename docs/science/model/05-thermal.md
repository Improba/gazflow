# Température et enthalpie en régime stationnaire

Le calcul associe une température à chaque nœud et une température moyenne à chaque cellule de conduite. Il utilise la même équation d’état pour la masse volumique, l’enthalpie et la capacité thermique. Les pressions sont absolues (Pa), les températures en K, les débits massiques en kg/s et les puissances en W.

## Conduites

Avec l’abscisse orientée dans le sens effectif du débit, la conservation de l’énergie s’écrit

    |ṁ| d(h + gz)/dx = π D U (T_sol − T).

La température du sol et le coefficient global U sont constants par conduite. Pour une cellule horizontale de gaz idéal à capacité thermique constante, en posant N = π D U L/(|ṁ| c_p), l’écart de température au sol est multiplié par exp(−N) entre les deux extrémités. Sa moyenne spatiale vaut l’écart amont multiplié par (1 − exp(−N))/N. Cette moyenne intervient dans le pas hydraulique suivant. Le code emploie expm1 et le développement limité de ces coefficients aux petits N.

Pour un gaz réel, une première inversion donne la température adiabatique à la pression aval pour h_aval = h_amont − g Δz. La variation de température adiabatique est répartie linéairement dans la cellule. Le profil exponentiel avec cette source fournit le flux de chaleur indépendant et une première température de sortie. L’itération locale ajuste la capacité thermique à la sécante d’enthalpie à la pression aval. Le raffinement spatial contrôle l’approximation du profil de pression et de l’effet Joule-Thomson. À débit nul, une cellule en échange avec le sol prend la température du sol. Une cellule adiabatique immobile garde une température représentative pour l’évaluation hydraulique et la conduite figure dans `unconstrained_pipes`, sans température de sortie annoncée. [Intégration de la conduite](../../../back/crates/gazflow-core/src/thermal/pipe.rs)

## Mélange, détentes et compression

À chaque nœud, la somme des débits entrants multipliés par leur enthalpie d’arrivée, injections extérieures comprises, détermine l’enthalpie du mélange sortant. Les pressions locales donnent les températures par inversion de h(p,T). L’équation de mélange utilise les débits massiques effectifs, jusqu’au débit nul. Un nœud sans apport conserve sa température représentative et figure dans `unconstrained_nodes`. Le sens et le poids des arcs sont recalculés après chaque résolution hydraulique. Les vannes et régulateurs adiabatiques transmettent l’enthalpie. Une diminution de pression peut ainsi refroidir le méthane et réchauffer l’hydrogène pour les conditions du cas de référence. [Système de mélange](../../../back/crates/gazflow-core/src/thermal/mixing.rs) · [Détente contre CoolProp](../validation/cases/v2_isenthalpic_throttle)

La station en service fournit la température de refoulement calculée avec la machine et le refroidisseur déclaré. La puissance transmise au flux livré est ṁ_sortie (h_refoulement − h_aspiration). Lorsque la station consomme du gaz, le bilan comptabilise séparément l’enthalpie du débit prélevé au nœud combustible. Dans le cas électrique à 8 kg/s, le gaz passe de 300 à 337,5 K. Le refroidisseur réglé à 310 K ramène la puissance nette reçue par le gaz de 525 à 140 kW. [Essai sur la station et son nœud aval](../../../back/crates/gazflow-core/tests/steady_l5c.rs)

## Couplage avec la pression et les débits

Le champ initial est à la température de référence de la requête. À débits et pressions fixés, le noyau résout le système amont creux en enthalpie, amortit les changements de température, puis recalcule les pressions et débits avec les températures locales. Les tolérances absolues de changement de température (nœuds et cellules) et de pression (nœuds et intérieurs de conduite) doivent être satisfaites ensemble. Le noyau contrôle de nouveau le transport au dernier point hydraulique. La précision absolue d’une pression dépend aussi de la tolérance du solveur hydraulique intérieur. Une requête qui épuise le budget d’itérations retourne un diagnostic de non-convergence. [Boucle de résolution et options](../../../back/crates/gazflow-core/src/thermal/mod.rs)

La requête fournit une température pour chaque injection positive. La température du sol peut être commune ou propre à une conduite. Le coefficient U vient en priorité de la requête par conduite, puis de l’élément réseau et enfin de la valeur commune explicitement déclarée. Un sol est requis sur les conduites en échange. Le bilan signé rapporte les apports aux entrées, les retraits aux sorties et au port combustible, le transfert depuis le sol, le gain d’énergie potentielle et la puissance nette des stations.

Sur la conduite horizontale de 10 km et 0,5 m de diamètre du test, 10 kg/s de méthane idéal entrent à 50 bar et 320 K, le sol est à 280 K et U vaut 0,8 W/(m² K). Le calcul couplé donne environ 49,900 bar à la sortie, contre 49,906 bar en isotherme à 290 K. Ce cas fixe la rugosité effective par un coefficient de Darcy de 0,012 et c_p à 2 200 J/(kg K). Le résultat dépend du gaz, du débit et des conditions thermiques. [Essais du réseau](../../../back/crates/gazflow-core/tests/steady_thermal.rs) · [Convergence du maillage en gaz réel](../../../back/crates/gazflow-core/tests/thermal_l7a_local.rs)

Le modèle suppose une seule phase gazeuse, un mélange instantané aux nœuds et un sol imposé. L’inertie du sol, les hydrates, les échanges transitoires avec la paroi et l’énergie cinétique du jet au travers d’un organe sont hors périmètre.
