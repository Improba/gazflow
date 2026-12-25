# C04 · Mélange et qualité du gaz livré

Le calcul transitoire peut auditer les constituants et l’origine massique du gaz livré. Une station de mélange est ici une jonction intérieure du réseau, sans stockage propre. Les flux entrants sont mélangés en moles par constituant. Les conditions hydrauliques, les commandes d’ouvrage et, si activés, les bilans d’enthalpie de C03 s’appliquent normalement. Les limites H₂ d’une étude produisent un diagnostic, sans modifier la répartition des débits ni la commande des organes.

## Déclaration API v2

Dans une commande `POST /api/v2/simulate/transient`, activer `model_options.quality`, fournir `closure.quality` et les recettes molaires identifiables des injections. L’objet suivant s’ajoute au premier niveau de la commande.

```json
{
  "delivery_audit": {
    "injection_nodes": ["a", "b"],
    "mixing_nodes": {"mix": {"maximum_hydrogen_mole_fraction": 0.20}},
    "delivery_nodes": {"out": {"minimum_hydrogen_mole_fraction": 0.00,
                              "maximum_hydrogen_mole_fraction": 0.20}}
  }
}
```

Les identifiants désignent des nœuds existants. `mixing_nodes` désigne des jonctions intérieures et `delivery_nodes` des sorties. Les deux bornes sont facultatives et inclusives, en fractions molaires dans `[0,1]`. Le calcul traite comme égales les valeurs distantes d’au plus 16 epsilon machine afin de tenir compte de la normalisation numérique. Une jonction sans débit significatif ou une sortie sans soutirage sur l’intervalle n’émet pas de mesure pour cet intervalle. Si une frontière devient injectrice à l’inversion, son nœud doit figurer dans `injection_nodes` et sa recette doit être disponible. Le plan de transport peut changer cette recette via `injection_composition_knots`.

`quality.balance.delivery_audit` fournit le rapport du pas physique accepté. `quality.delivery_audit_cumulative` cumule tous les pas acceptés jusqu’à l’échantillon publié. Le résultat terminal `delivery_audit` et la trame terminale WebSocket reprennent ce cumul. Un filtre de publication ne retire pas du cumul les pas intermédiaires. Le rapport reste absent tant qu’aucun pas n’a été accepté. Les exports de résultat et le dossier d’étude conservent les résultats ou les entrées nécessaires au rejeu.

## Mesures et bases

- `delivery.mass_kg`, `component_moles` et `origin_mass_kg` décrivent le prélèvement intégré. Les composants suivent l’ordre GERG. Le traçage suit la **masse** et affecte des parts par nœud injecteur, y compris si plusieurs recettes sont identiques. La provenance du stock initial reste `initial_stock_kg`. Une attribution par source et par constituant demanderait des traceurs supplémentaires. Le traçage commence au point physique d’injection du réseau étudié.
- `gross_energy_j` est l’intégrale du PCS massique multiplié par le débit massique soutiré. `gross_calorific_value_j_kg` est son quotient par la masse livrée. `gross_energy_balance` conserve le stock initial et final, les injections, les soutirages et le combustible sur la même base. Le compte chimique du PCS est distinct du bilan d’enthalpie thermique, qui porte la chaleur, le travail de pression et les flux de station.
- `reference_volume_m3` est l’intégrale du volume à 101 325 Pa absolus et à la température de comptage déclarée. `gross_wobbe_j_m3` contient les valeurs minimale et maximale rencontrées, déterminées à chaque sous-intervalle de front. Quand la méthode volumique est indisponible sur au moins un sous-intervalle, le volume et la plage de Wobbe du bilan cumulé sont `null`. Le calcul ne moyenne pas les indices de Wobbe pour fabriquer un indice représentatif.
- `hydrogen` indique les fractions extrêmes et les durées strictement au-dessus ou au-dessous des bornes, limitées aux intervalles en écoulement. La concentration à la station de mélange utilise le débit entrant. La livraison utilise le gaz effectivement soutiré, après le temps de passage dans le réseau. Les durées suivent le transport et sa quadrature temporelle, sans prétendre dater un signal mesuré.

La référence de combustion (`c25` dans les témoins) est indépendante de la référence volumique (`c15`, 288,15 K). Le calcul existant emploie la méthode ISO 6976, qui part d’une composition molaire connue. Des valeurs globales telles que le PCS, la densité ou l’indice de Wobbe n’identifient pas, en général, cette composition. La voie `delivery_audit` refuse les pseudo-constituants décrits par seules propriétés globales ou une injection active sans recette. Ces diagnostics ne constituent pas une habilitation de comptage ou de facturation. [ISO 6976:2016](https://www.iso.org/standard/55842.html)

## Conservation et reprise

Les parts d’origine suivent les mêmes retraits, transferts et alimentations que les parcelles. Les nœuds mélangent les traceurs en masse avec la matrice des transferts instantanés. Les fusions C02 conservent les masses d’origine et ne fusionnent pas des traceurs significativement distincts. L’audit ajoute à la politique C02 les limites H₂ déclarées, avec les côtés inclusifs appropriés. Si le plafond demandé rend impossible la conservation d’un front de composition ou d’origine, le pas est refusé avec le diagnostic de capacité. Le point de reprise conserve les parts des parcelles et des nœuds, le modèle et le cumul. Un pas refusé ne contribue pas au cumul. La mémoire des traceurs est proportionnelle au nombre de parcelles retenues et de sources déclarées. Les traceurs ajoutent un système de mélange à résoudre lorsque l’audit est activé. Aucun gain de mémoire ou de temps à grande échelle n’est déduit de ces témoins.

Le bilan par source, en kg, compare indépendamment le stock final au stock initial et aux échanges injectés, soutirés et consommés. Le résidu reste visible. Le bilan par constituant suit les moles de chaque espèce, de sorte que le compte de l’énergie chimique demeure additive même si le PCS massique, le volume et le Wobbe évoluent différemment.

## Témoins

Le petit réseau synthétique reçoit d’abord 8 mol/s de CH₄ et 2 mol/s d’H₂ pendant 10 s, puis 6 mol/s et 4 mol/s pendant 10 s. Le gaz parcourt une conduite contenant initialement 0,5 kg de méthane. Les débits imposés sont des calculs à partir des masses molaires, sans mesure de terrain. Le traceur de méthane initial reste distinct du méthane injecté. Le mélange atteint exactement 20 % puis 40 % d’H₂. L’oracle indépendant emploie une translation de masse dans la conduite, l’additivité du PCS molaire et la formule volumique et Wobbe ISO du mélange binaire. Les tests comparent masse livrée, origines, durées après transport, énergie et extrêmes de Wobbe. Un second témoin utilise des recettes identiques pour vérifier qu’elles ne suffisent pas à identifier l’origine.

L’essai avec C03 impose les mêmes flux à deux températures d’injection et avec stockage de chaleur dans la paroi et le sol. Son gaz parfait emploie une capacité calorifique synthétique constante qui reste supérieure à `R` pour les deux recettes pures. Il compare le rapport d’énergie chimique au scénario isotherme et vérifie séparément le bilan d’enthalpie et celui des solides. Le test de réduction C02 choisit un plafond qui empêcherait le maintien d’un franchissement s’il était ignoré et exige le refus du pas.

La référence donne 2,3668972 kg et 138 496 578,095 J à la livraison pendant les 20 s. La conduite contient 0,5 kg. Le premier mélange arrive à 3,777250 s. Après le changement de débit à 10 s, le second mélange arrive à 14,793024 s et le dépassement dure 5,206976 s. Les extrêmes de Wobbe atteignent 45,735597 et 50,671094 MJ/m³ sur la base de comptage définie. Les deux modes de publication HTTP et le rejeu du dossier d’étude retournent le même rapport cumulé dans le témoin de service.

### Compresseur actif, inversion et détente

Le second essai combine C02, C03 et C04 pendant 48 s, en 24 pas Euler de 2 s. Les nœuds `a` et `b` injectent vers `mix` ; `a` reste à 3 MPa absolus et alimente la jonction par un compresseur à piston électrique. Une sortie `e` soutire 22 kg/s à `mix`, ce qui permet à la conduite `mix→d` de s’inverser sans inverser le compresseur. La conduite de 100 m, diamètre intérieur 0,5 m, est divisée en deux mailles. Les paramètres radiaux sont ceux du témoin synthétique C03 avec un sol lointain à 290 K. Les sources `a`, `b`, puis `d` injectent à 297, 310 et 300 K. Le gaz idéal a un `c_p` massique constant de 2 200 J/(kg·K) dans ce domaine de mélanges et sa constante spécifique varie avec la masse molaire. Le cas utilise les tolérances physiques cohérentes avec ce domaine, sans extrapolation de CP au H₂ pur.

À 24 s, la consigne de refoulement passe de 4,20 à 4,18 MPa absolus, `b` passe de 2 à 3 kg/s et de 20 à 40 % molaire d’H₂, et `d` passe du soutirage de 5 kg/s à l’injection de 1 kg/s à 50 % molaire d’H₂. Le moteur électrique entraîne la compression sans soutirage de gaz combustible. Le test vérifie la pression de consigne, le débit direct de la station et la présence du flux d’enthalpie de compression.

L’oracle indépendant conserve sa propre file de moles par kilogramme, initialise son stock à partir de l’état déclaré, et utilise les débits de port et le débit de refoulement **simulés** comme entrées. Il calcule la masse déplacée jusqu’au front et les moles soutirées aux deux sorties. Le travail de pression est recalculé par intégration géométrique des variations de pression aux extrémités de chaque maille. L’enthalpie des injections est recalculée aux températures imposées. Les seuils fixés sur ce témoin sont 10⁻⁷ mol pour la composition livrée, 0,02 J pour le PCS et 10⁻³ J pour le bilan thermique combiné de chaque pas. La reprise sérialise l’état complet à 24 s et compare chaque pas restant au déroulé continu.

L’écart maximal au calcul des moles livrées vaut 1,364×10⁻¹² mol. Le plus grand défaut du bilan gaz, paroi et sol vaut 1,989×10⁻⁵ J. Au changement de régime, le travail de pression vaut −374 574 J et le débit du port de conduite à `mix` vaut −2,471 kg/s. La conduite utilise au plus 26 parcelles. Ces valeurs suivent, depuis le 25 décembre 2026, le stockage par défaut des conduites, la [relaxation thermique avec l’échange de la thermique couplée](../../../model/02-pipe.md#thermique-couplée) ; en stockage isotherme, publié auparavant et toujours obtenu avec `pipe_storage: isothermal`, elles valaient 9,095×10⁻¹³ mol, 2,620×10⁻⁵ J, −375 607 J et −2,096 kg/s, avec 26 parcelles. Le débit au changement de régime est la grandeur la plus sensible à la loi de stockage (+18 %) ; ce témoin ne dispose pas de référence extérieure pour départager les deux valeurs. Les pas repris reproduisent les pas continus. Les débits et pressions utilisés par l’oracle sont des sorties numériques. Le témoin contrôle leur emploi et les bilans couplés dans le réseau synthétique. Il ne valide pas ces trajectoires hydrauliques par une solution externe et ne contient aucune mesure de terrain.

### Reproduire

```sh
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-core \
  --test transient_delivery_audit --test transient_delivery_coupled -- --nocapture
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-server \
  --test api_v2 gas_delivery_audit -- --nocapture
```

## R07 · Date d’arrivée et bilan pendant le changement de composition

Le test `r07_each_delivery_matches_the_displaced_masses_across_a_restart`
complète la commande `transient_delivery_audit` ci-dessus. Il découpe
chacune des deux injections de 10 s en 1, 7 puis 40 parties égales.
À 10 s, l’état est exporté en JSON puis relu pour la seconde injection.
La référence est analytique en masse déplacée. Pour une masse soutirée
M, les premiers 0,5 kg viennent du stock de méthane. Les masses suivantes
proviennent de la première recette dans la limite de 10 q₁, puis de la
seconde. Le temps cumulé au-dessus de 20 % de H₂ est le maximum de zéro
et de t − 10 − 0,5/q₂ en secondes. Les débits q₁ et q₂ sont les sommes
des débits molaires multipliés par les masses molaires de chaque espèce.

Le 20 décembre, les trois découpages passent, soit 96 observations au total,
avec le seuil de 10⁻¹⁰ s pour la durée de dépassement et 10⁻⁵ J pour
l’énergie chimique cumulée. Le contrôle thermique séparé retrouve l’écart
maximal de 0,003544 K sur trois jours au pas de 150 s. Ces témoins
supposent des flux connus. Ils ne mesurent pas la dispersion physique.
Les [incertitudes des propriétés du mélange](../../h2-binary-thermophysics/README.md)
restent distinctes des erreurs de transport.
