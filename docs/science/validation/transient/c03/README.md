# C03 · Mémoire thermique radiale en conduite

[Contacts simultanés](../paroi53/README.md) · Lorsque plusieurs lots ou mailles se partagent un contact thermique, la symétrie et le bilan sont vérifiés séparément.

La fermeture `thermal.dynamic` ajoute, pour les conduites désignées, une température de paroi et une température de sol par maille hydraulique. Les parcelles de gaz continuent de porter la masse, les moles de chaque constituant et l’enthalpie. L’état de paroi et du sol reste à position fixe, même après inversion de débit. Les conduites qui n’ont pas d’entrée dans `dynamic.pipes` gardent leur échange historique à coefficient `U` et température de sol prescrits. Sans `dynamic`, les anciens résultats sérialisés et leurs estampilles conservent leur structure.

## Hypothèses et paramètres mesurables

Le rayon intérieur `r_i` vient du diamètre hydraulique. Le rayon extérieur de la paroi vaut `r_o = r_i + wall_thickness_m`. Une couronne de sol homogène et isotrope va de `r_o` à `soil_outer_radius_m = r_f`, où la température lointaine est imposée. L’entrée `pipe_ground_temperature_k` est prioritaire sur `ground_temperature_k` pour ce bord. Le rayon `r_f` est un paramètre de fermeture de la couronne et distinct de la profondeur d’enfouissement. Le modèle suppose des transferts radiaux, par maille, sans interaction latérale entre conduites, ni conduction longitudinale. Il ne comprend ni géométrie de surface, ni nappe, ni gel, ni variation d’humidité, ni résistance de contact ou d’isolant distinct. Une étude de site doit déclarer comment le rayon extérieur effectif et les propriétés du sol ont été obtenus.

Les températures représentatives de la paroi et du sol sont placées à `sqrt(r_i r_o)` et `sqrt(r_o r_f)`. Une couche comprise entre les rayons `r_a` et `r_b` a, par mètre, une résistance `ln(r_b/r_a)/(2πk)` en m·K/W et une capacité `π(r_b²−r_a²) ρc_p` en J/(m·K). Le film gaz ajoute `1/(2πr_i h_g)`. Le calcul stationnaire emploie la somme de ces résistances, ce qui donne `U = 1/(πD ΣR)` sur la surface intérieure. Les températures solides initiales viennent du profil stationnaire de conduction pour le gaz initial de chaque maille, sauf si elles sont fournies explicitement.

Le besoin de représenter l’accumulation thermique dans l’environnement est documenté par Chaczykowski. Le modèle à deux capacités de GazFlow constitue ici une discrétisation synthétique de la résistance et de la capacité radiales. Les comparaisons ci-dessous ne reproduisent pas les mesures ou l’installation de cet article. [Chaczykowski, *Applied Mathematical Modelling*, 2010](https://doi.org/10.1016/j.apm.2009.07.017) · [Osiadacz et Chaczykowski, *Chemical Engineering Journal*, 2001](https://doi.org/10.1016/S1385-8947(00)00194-7)

| Champ de `dynamic.pipes.<pipe>` | Unité | Témoin |
| --- | --- | ---: |
| `wall_thickness_m` | m | 0,012 |
| `wall_conductivity_w_m_k` | W/(m·K) | 45 |
| `wall_volumetric_capacity_j_m3_k` | J/(m³·K) | 3 600 000 |
| `soil_outer_radius_m` | m depuis l’axe | 0,9 |
| `soil_conductivity_w_m_k` | W/(m·K) | 1,6 |
| `soil_volumetric_capacity_j_m3_k` | J/(m³·K) | 2 100 000 |
| `gas_film_w_m2_k` | W/(m²·K) | 8 |
| `initial_wall_temperature_k`, `initial_soil_temperature_k` | K absolus, facultatifs | 300 et 295 |

Le diamètre intérieur des témoins vaut 0,6 m. Les valeurs sont des hypothèses synthétiques, sans calibration de matériau ou d’humidité de terrain. Les sept paramètres physiques sont explicites, finis et strictement positifs. Le rayon de sol doit dépasser le rayon extérieur de paroi. Une conduite radiale sans température lointaine est refusée.

## Transport, pilotage et conservation

Le solveur conserve la quadrature hydraulique existante et le travail eulérien de pression `V Δp`. Pendant chaque intervalle de transport, il combine les échanges radiaux à des demi-intervalles autour de l’advection et rapproche la parcelle des cellules qu’elle couvre selon sa fraction d’emprise massique. La paroi et la couronne reçoivent des flux opposés aux échanges qu’elles émettent. Lorsque plusieurs contacts partagent du gaz ou une paroi, le calcul résout [tous les contacts gaz-paroi simultanément](../paroi53/README.md) par exponentielle du système à capacités gelées. La somme de Poisson applique les échanges par contact sans former de matrice dense. Le pas est subdivisé pour que le produit du taux maximal de relaxation par la durée reste inférieur ou égal à 16. Au-delà de 1 024 subdivisions nécessaires dans cet échange, le calcul demande de réduire le pas. Les paires indépendantes sur un maillage aligné gardent la formule analytique à deux capacités. Pour le gaz, `c_p` est évalué par l’EOS à l’état local et la température après transfert est retrouvée par inversion de l’enthalpie. Les erreurs de fractionnement, du gel de `c_p` et du couplage hydraulique retardé demandent un raffinement. Une grande parcelle garde une enthalpie représentative commune à ses intersections. L’incertitude de cette représentation augmente si le front thermique interne à une parcelle devient significatif. Le contrôleur compare séparément les températures de gaz, de paroi et de sol entre essais entier et en deux demi-pas.

`dynamic.conditioners.<node>` chauffe ou refroidit uniquement le gaz injecté de l’extérieur, en amont du mélange nodal. La consigne `target_temperature_k` fixe l’enthalpie demandée avec la composition et la pression d’injection du pas. Les limites de puissance non négatives `max_heating_w` et `max_cooling_w` bornent séparément les deux sens, zéro les désactive. Le thermostat peut suivre une variation de débit, de température ou de recette d’entrée. Il reste inactif lors d’un soutirage. Cette fermeture est instantanée, sans inertie d’échangeur, perte de charge, consommation de combustible ou commande temporelle autonome. Le refroidisseur de station garde sa commande et son compte énergétique propres.

`thermal.balance.radial` publie les stocks de paroi et de sol initiaux et finaux, les échanges paroi vers gaz, paroi vers sol et champ lointain vers sol. Le gaz publie `conditioner_to_gas_j` séparément de l’enthalpie brute d’injection et du travail de station. En ajoutant le bilan du gaz en `u + gz` à ceux des deux solides, l’échange interne s’annule et le résidu combiné dépend des flux de frontière, du conditionnement, des stations et du flux de sol lointain. Les sorties `radial_temperature_k` et `coupled_internal_energy_residual_j` sont présentes lorsque l’étude active une conduite radiale. Le bilan correspond à l’intervalle accepté. Une publication espacée n’est pas à elle seule une série exhaustive de bilans.

Les points de reprise conservent `radial_cells` et l’empreinte des paramètres radiaux, par conduite et en ordre du maillage hydraulique. Ils refusent une histoire radiale absente, tronquée ou incompatible. Une reprise historique sans mémoire reste valide avec une fermeture historique. La température du sol lointain et les consignes de conditionnement sont des conditions d’étude et ne sont pas incluses dans l’empreinte locale des propriétés des conduites. L’estampille d’étude et le journal des conditions restent nécessaires pour rejouer exactement le même scénario.

## Références servant à la recette

- Relaxation analytique avec thermostat de paroi à la limite du réservoir infini. `T_g(0)=310 K`, `T_p=290 K`, `τ=1200 s`, `T_g(τ)=297,357589 K`. Un deuxième contrôle analytique vérifie l’échange entre deux capacités finies, à deux durées couvrant un grand rapport pas sur constante de temps.
- Cycle de trois jours sur une maille, pression de gaz prescrite, sans flux de matière. La température lointaine alterne entre 286 et 300 K toutes les douze heures. Un RK4 indépendant à 2 s résout le circuit complet. Critères avant essai à 150 s : erreur maximale en température inférieure à 0,15 K et réduction de plus d’un facteur deux sur le pas de 600 s. Le test redémarre la même trajectoire à mi-parcours et compare un pas repris avec son homologue continu.
- Conduite scellée pendant un jour avec gaz parfait, capacité à volume constant `c_v = c_p − R`, lointain 286 K, sans injection ni soutirage. Le même circuit indépendant fournit `T`, puis `p = p_initial T/T_initial`. La référence enthalpique est comparée en J/kg à partir de `c_p ∆T`. Les limites au niveau fin sont 3 kPa et 400 J/kg. Le résidu combiné du pas et les erreurs sont publiés pour les trois pas testés.
- Inversion avec détente et changement de composition. Une conduite de 100 m passe d’un débit de prélèvement sortant à l’injection d’hydrogène à la même extrémité et subit une baisse de 4 kPa de la pression imposée. Le test compare les résultats d’une continuation et d’une reprise, le signe du travail de pression, la composition de la parcelle entrante, les bilans de masse et de moles. Avant l’inversion, le chauffage de l’injection est vérifié lorsqu’il sature à 2 kW. Le test vérifie aussi les deux signes de limitation du thermostat.

Le code du circuit de référence utilise la géométrie et les propriétés d’entrée, sans appeler le noyau d’échange de GazFlow. L’essai quantifie l’erreur numérique dans ce modèle réduit. Il ne qualifie ni une chronique de terrain, ni un gel du sol, ni une détente à Mach élevé, ni les mélanges à proximité d’une frontière de phase. Pour les sources à propriétés globales sans composition, la restriction existante exclut le couplage thermique. Le témoin H₂ utilise un mélange détaillé avec EOS idéale.

## Mesures

Depuis le 25 décembre 2026, les mesures hydrauliques suivent le stockage par défaut des conduites, la [relaxation thermique avec l'échange de la thermique couplée](../../../model/02-pipe.md#thermique-couplée) : l'étage hydraulique porte le travail de pression et l'échange du pas au lieu de les recevoir avec un pas de retard. Les valeurs publiées auparavant, en stockage isotherme, sont rappelées pour mémoire ; elles restent celles de `pipe_storage: isothermal`.

Sur le cycle de trois jours, le pire écart parmi les températures du gaz, de la paroi et du sol passe de 0,053456 K à 600 s à 0,003544 K à 150 s (inchangé : la pression y est prescrite). Dans la conduite scellée, la pression reste la grandeur la plus sensible au couplage. Les trois pas passent sous les deux seuils de la recette ; en stockage isotherme, les écarts maximaux dépassaient 3 kPa à 240 et 60 s et seul le pas de 12 s passait. Le plus grand résidu du bilan combiné, au pas de 12 s, vaut 5,11×10⁻⁵ J (4,87×10⁻⁵ J auparavant), sous le seuil de 10⁻⁴ J du témoin. Les incréments du sol sont additionnés avant leur arrondi à la température absolue.

| Pas | Pression maximale en écart au RK4 | Enthalpie spécifique maximale en écart au RK4 | Pour mémoire, stockage isotherme |
| ---: | ---: | ---: | ---: |
| 240 s | 661,94 Pa | 151,01 J/kg | 30 987,96 Pa ; 1 374,07 J/kg |
| 60 s | 176,87 Pa | 41,13 J/kg | 10 045,88 Pa ; 474,24 J/kg |
| 12 s | 36,75 Pa | 8,41 J/kg | 2 289,00 Pa ; 114,88 J/kg |

Pendant l’inversion avec H₂, le plus grand résidu par constituant vaut 4,832×10⁻¹³ mol et le travail de pression vaut −112 944,77 J (1,307×10⁻¹² mol et −112 979,99 J en stockage isotherme). La reprise relit le même état et reproduit le même résultat. Le test TR-BDF2 avec pas adaptatif vérifie le passage d’un chauffage à un refroidissement lorsque la source s’échauffe, ainsi que la continuité du stock de paroi aux pas acceptés. Ce contrôle isole le cumul du conditionnement des difficultés de démarrage : les conditions thermiques initiales sont en équilibre, la température livrée reste à 310 K et la température brute passe de 309,99 à 310,01 K. Un démarrage hors équilibre sur le même cas a demandé un pas inférieur à celui admissible au sens du CFL inverse. Le scénario d’inversion est qualifié à pas imposés.

## Reproduction

Depuis la racine du dépôt, après avoir préparé l’image et le cache Cargo. Aucun jeu de données extérieur n’est requis.

```sh
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-core \
  --test transient_dynamic_thermal -- --nocapture
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-core \
  --lib thermal::radial
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-core \
  --test transient_thermal_coupling --test transient_thermal_transport \
  --test steady_thermal --test steady_quality --test transient_quality_coupling
```
