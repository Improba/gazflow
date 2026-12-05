# Machines et stations de compression

## Hauteur et puissance d'une machine

La hauteur adiabatique GasLib H est un travail isentropique par unité de masse. La fermeture à l'aspiration utilise le coefficient isentropique κ, la pression absolue p₁ et la masse volumique ρ₁ de l'EOS. Avec e = (κ−1)/κ et r = p₂/p₁, la hauteur en J/kg vaut (p₁/ρ₁)·(rᵉ−1)/e. La quantité p₁/ρ₁ est Z₁ Rₛ T₁ pour le gaz choisi. Le débit volumique d'aspiration est Q₁ = ṁ/ρ₁. La puissance à l'arbre vaut ṁH/η. Dans la fermeture du plan, la température de refoulement vaut T₁·[1 + (rᵉ−1)/η]. Les pressions sont absolues et le coefficient κ provient de la même EOS que la masse volumique. [Plan §4.5](../../plans/plan-noyau-v2.md) · [Pfetsch et al., §2.3, hauteur et puissance](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf#page=7)

## Point de contrôle GasLib-11

Le fichier de station publie la machine `T_CS2_M4` à l'entrée de `CS01_entry03_N01`. Pour n = 5 200 tr/min et Q₁ = 4 m³/s, les neuf coefficients de la carte de hauteur donnent 39,22017056 kJ/kg. Les neuf coefficients de rendement donnent 0,84043116736. Les deux polynômes sont évalués dans la base (1, Q₁, Q₁²) × (1, n, n²) propre au fichier. [Données GasLib-11](https://gaslib.zib.de/testData.html) · [Format des cartes](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=12)

Le méthane pur à 25 bar absolus et 300 K a une masse volumique de 16,773631547108764 kg/m³ et un coefficient isentropique de 1,3179723028445631 dans le calcul NIST. Avec ces deux valeurs, le calcul indépendant donne un débit de 67,09452619 kg/s, une pression de refoulement de 3 226 574,514 Pa, une température de 322,6620233 K et une puissance de 3 131 081,834 W. [État NIST methane-p25-t300](../validation/cases/gerg-nist-grid/oracle.json)

## Variante GERG par entropie et enthalpie

**Statut dans le code.** Cette variante exacte (`exact_gerg_compression` dans `station/thermo.rs`) est une fonction de contrôle, testée seule contre le calcul NIST. Elle n’est pas raccordée à la loi de station : aucune option ne l’active dans un calcul, et la hauteur, la puissance et la température des stations utilisent toujours la forme isentropique à exposant κ.

À la pression de refoulement spécifiée, la variante résout successivement s(p₂,Tₛ) = s(p₁,T₁) et h(p₂,T₂) = h(p₁,T₁) + H/η, avec H = h(p₂,Tₛ) − h(p₁,T₁). La plage de température est fournie par l’appelant et doit encadrer les deux racines en phase gazeuse homogène. Pour le point ci-dessus, le C++ NIST donne Tₛ = 319,0309179412 K, H = 39 219,2052979161 J/kg et T₂ = 322,0688577736 K. [Calcul indépendant](../../../back/oracles/nist-gerg/compression.cpp)

Le C++ NIST conserve des puissances de température entre deux appels consécutifs lorsque les températures diffèrent d’au plus 1e-7 K. Sur la bissection de cet essai, réutiliser ce cache modifie la hauteur de 0,00000373 J/kg. Le calcul de référence appelle SetupGERG pour chaque observation indépendante. Le seuil de comparaison de 0,000001 J/kg reste identique après cette correction. [Code NIST GERG2008](https://github.com/usnistgov/AGA8/blob/3bdb9ab8ff317c618b0b59d1b704c2c86ddc5fce/AGA8CODE/C/GERG2008.cpp)

Les [commandes et bilans de station](04-station-control.md) définissent les modes et les marges attendus pour la composition des machines.

La [carte du turbocompresseur](turbo-gaslib.md) détaille les polynômes et les marges. La [fiche du piston](piston-gaslib.md) précise les domaines de couple et de taux vérifiables avec le catalogue.

Les [entraînements et le carburant](04a-drives.md) documentent la puissance et la consommation, avec les mesures GasLib-4197 et 582.
