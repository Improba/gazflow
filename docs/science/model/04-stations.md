# Machines et stations de compression

## Hauteur et puissance d'une machine

La hauteur adiabatique GasLib H est un travail isentropique par unité de masse. La fermeture à l'aspiration utilise le coefficient isentropique κ, la pression absolue p₁ et la masse volumique ρ₁ de l'EOS. Avec e = (κ−1)/κ et r = p₂/p₁, la hauteur en J/kg vaut (p₁/ρ₁)·(rᵉ−1)/e. La quantité p₁/ρ₁ est Z₁ Rₛ T₁ pour le gaz choisi. Le débit volumique d'aspiration est Q₁ = ṁ/ρ₁. La puissance à l'arbre vaut ṁH/η. Les pressions sont absolues et le coefficient κ provient de la même EOS que la masse volumique.

## Température de refoulement

La machine est adiabatique : le premier principe donne h(p₂,T₂) = h(p₁,T₁) + H/η, avec l'enthalpie massique de l'EOS ou de la table de l'étude. GazFlow résout cette équation en T₂ par Newton (pente cp), en partant de la forme T₁·[1 + (rᵉ−1)/η] ; les dérivées de T₂ par rapport à p₁, T₁, p₂ et η suivent du théorème des fonctions implicites, par deux corrections de Newton sur les nombres duaux, comme le mélange à enthalpie constante. L'énergie transmise au gaz est alors exactement la puissance à l'arbre ṁH/η, en permanent comme en transitoire, et le transport thermique reçoit cet état de refoulement. Pour un gaz calorifiquement parfait, la forme fermée est exacte et reste employée telle quelle. Une table sur une seule isotherme ne porte pas la dépendance de l'enthalpie en température et garde aussi la forme fermée. [Code](../../../back/crates/gazflow-core/src/elements/station/state.rs)

Jusqu'en décembre 2026, la température de refoulement était la forme fermée T₁·[1 + (rᵉ−1)/η], exacte seulement pour un gaz parfait à cp constant. En gaz réel, elle ignore l'effet Joule-Thomson et l'écart entre l'exposant en température et κ ; aux pressions de transport, elle surestimait T₂ de 3 à 5 K et l'énergie remise au gaz de 10 à 38 %. Contrôle (GERG-2008, gaz naturel CH₄ 0,89, N₂ 0,02, CO₂ 0,015, C₂H₆ 0,065, C₃H₈ 0,01, comparaison à la variante exacte ci-dessous) :

| Point | Forme fermée | Premier principe (GazFlow) | Exact (s puis h) |
|---|---:|---:|---:|
| 50 → 70 bar, 15 °C, η = 0,80 | 319,95 K | 317,15 K | 317,17 K |
| 40 → 80 bar, 15 °C, η = 0,80 | 354,00 K | 349,33 K | 349,42 K |
| 60 → 84 bar, 30 °C, η = 0,82 | 336,58 K | 332,65 K | 332,66 K |
| 30 → 70 bar, 10 °C, η = 0,80 | 361,67 K | 357,63 K | 357,70 K |
| 70 → 85 bar, 15 °C, η = 0,75 | 309,49 K | 305,29 K | 305,30 K |

L'écart résiduel au calcul exact, de 0,005 à 0,08 K, vient de la hauteur fermée à κ d'aspiration (−0,07 à −0,19 % de la hauteur exacte). Les essais `discharge_temperature_closes_the_first_law_at_transport_pressure` et `discharge_temperature_derivatives_match_finite_differences` (`tests/station_state.rs`) vérifient le point 50 → 70 bar à 0,2 K près, le bilan h₂ − h₁ = H/η à 10⁻⁹ près et les dérivées contre des différences finies. L'essai `real_gas_station_gives_the_gas_its_shaft_power` (`tests/steady_l5c.rs`) vérifie, dans un calcul thermique stationnaire sans refroidisseur, que l'énergie remise au gaz par la station égale la puissance à l'arbre à 0,5 % près.

La perte de charge terminale dynamique du port de refoulement (ζ et diamètre déclarés) est évaluée avec la masse volumique à la pression du port et à la température d'aspiration de la station. Le gaz qui la traverse est en réalité à la température de refoulement, après refroidisseur : la masse volumique est surestimée d'environ T₂Z₂/(T₁Z₁), soit près de 10 % à 50 → 70 bar, et cette perte est sous-estimée d'autant. Les pertes fixes ne sont pas concernées. La correction demande une inconnue locale de plus, la pression interne de refoulement dépendant de cette perte. [Plan §4.5](../../plans/plan-noyau-v2.md) · [Pfetsch et al., §2.3, hauteur et puissance](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf#page=7)

## Point de contrôle GasLib-11

Le fichier de station publie la machine `T_CS2_M4` à l'entrée de `CS01_entry03_N01`. Pour n = 5 200 tr/min et Q₁ = 4 m³/s, les neuf coefficients de la carte de hauteur donnent 39,22017056 kJ/kg. Les neuf coefficients de rendement donnent 0,84043116736. Les deux polynômes sont évalués dans la base (1, Q₁, Q₁²) × (1, n, n²) propre au fichier. [Données GasLib-11](https://gaslib.zib.de/testData.html) · [Format des cartes](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=12)

Le méthane pur à 25 bar absolus et 300 K a une masse volumique de 16,773631547108764 kg/m³ et un coefficient isentropique de 1,3179723028445631 dans le calcul NIST. Avec ces deux valeurs, le calcul indépendant donne un débit de 67,09452619 kg/s, une pression de refoulement de 3 226 574,514 Pa et une puissance de 3 131 081,834 W. La forme fermée donnerait 322,6620233 K au refoulement ; le premier principe avec l'enthalpie GERG donne 322,0693260 K, contre 322,0688577736 K pour la variante exacte ci-dessous. À cette pression, l'écart entre les deux formes n'est que de 0,6 K : ce point ne suffit pas à contrôler la température de refoulement, d'où le tableau ci-dessus. [État NIST methane-p25-t300](../validation/cases/gerg-nist-grid/oracle.json)

## Variante GERG par entropie et enthalpie

**Statut dans le code.** Cette variante exacte (`exact_gerg_compression` dans `station/thermo.rs`) est une fonction de contrôle, testée seule contre le calcul NIST. Elle n’est pas raccordée à la loi de station : aucune option ne l’active dans un calcul. La hauteur et la puissance des stations utilisent la forme isentropique à exposant κ ; la température de refoulement utilise le premier principe décrit plus haut, avec cette hauteur.

À la pression de refoulement spécifiée, la variante résout successivement s(p₂,Tₛ) = s(p₁,T₁) et h(p₂,T₂) = h(p₁,T₁) + H/η, avec H = h(p₂,Tₛ) − h(p₁,T₁). La plage de température est fournie par l’appelant et doit encadrer les deux racines en phase gazeuse homogène. Pour le point ci-dessus, le C++ NIST donne Tₛ = 319,0309179412 K, H = 39 219,2052979161 J/kg et T₂ = 322,0688577736 K. [Calcul indépendant](../../../back/oracles/nist-gerg/compression.cpp)

Le C++ NIST conserve des puissances de température entre deux appels consécutifs lorsque les températures diffèrent d’au plus 1e-7 K. Sur la bissection de cet essai, réutiliser ce cache modifie la hauteur de 0,00000373 J/kg. Le calcul de référence appelle SetupGERG pour chaque observation indépendante. Le seuil de comparaison de 0,000001 J/kg reste identique après cette correction. [Code NIST GERG2008](https://github.com/usnistgov/AGA8/blob/3bdb9ab8ff317c618b0b59d1b704c2c86ddc5fce/AGA8CODE/C/GERG2008.cpp)

Les [commandes et bilans de station](04-station-control.md) définissent les modes et les marges attendus pour la composition des machines.

La [carte du turbocompresseur](turbo-gaslib.md) détaille les polynômes et les marges. La [fiche du piston](piston-gaslib.md) précise les domaines de couple et de taux vérifiables avec le catalogue.

Les [entraînements et le carburant](04a-drives.md) documentent la puissance et la consommation, avec les mesures GasLib-4197 et 582.
