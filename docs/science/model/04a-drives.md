# Entraînements GasLib et bilan carburant

## Puissance à l’arbre

Pour un entraînement en marche, la marge est la puissance maximale à sa vitesse et à son ambiance, diminuée de la somme des puissances à l’arbre des machines reliées à cet entraînement. Les machines qui partagent le même arbre tournent à une vitesse commune. Le calcul rapporte la marge signée en W. Une valeur négative indique un dépassement de capacité. [Humpola, §3.2, équations (3.37) à (3.39)](https://edocs.tib.eu/files/e01dh14/791337804.pdf#page=59)

| Type du catalogue `.cs` | Abscisses du polynôme de puissance maximale | Forme et résultat du catalogue |
| --- | --- | --- |
| `gasTurbine` | Vitesse `n` en tr/min et température ambiante `T` en °C | Neuf coefficients, avec trois termes en `n` par puissance de `T`. Résultat en kW. |
| `gasDrivenMotor` | Vitesse `n` en tr/min | Trois coefficients pour `1, n, n²`. Résultat en kW. |
| `electricMotor` | Vitesse `n` en tr/min et, pour la forme à neuf termes, température ambiante `T` en °C | Les deux formes précédentes sont admises. Une série à neuf termes incomplète provoque une erreur d’import. |

Pour la forme à neuf termes, on évalue `(a1 + a2·n + a3·n²) + (a4 + a5·n + a6·n²)·T + (a7 + a8·n + a9·n²)·T²`. Le code convertit les tr/s en tr/min et la température absolue de l’appelant en °C au moment d’évaluer la courbe. Il multiplie ensuite le résultat par 1 000 pour livrer des W. Le schéma déclare les coefficients sous un type XML générique et précise les unités des arguments et de la réponse dans les annotations. Une température d’ambiance est requise pour la forme à neuf termes. Il faut une courbe de puissance calibrée pour obtenir une marge. Les fichiers de mesure restent disponibles pour contrôler cette courbe. [Schéma GasLib, CompressorStations.xsd](https://gaslib.zib.de/documentation.html)

## Apport d’énergie et retrait de gaz

Pour un entraînement à gaz, le polynôme `b1 + b2·P + b3·P²` prend la puissance mécanique `P` en kW et renvoie la puissance chimique d’alimentation en kW. Le débit massique de combustible vaut cette puissance, convertie en W, divisée par le PCI massique du mélange à la prise de gaz. Le cas fournit la composition pour le calcul ISO 6976, ou un PCI massique déclaré et traçable en J/kg. La température de combustion de référence n’est pas fournie par le cas : le code la fixe à 0 °C (`CombustionTemperature::C0`) pour le PCI du gaz carburant d’une station (`law.rs`). Le calcul distingue l’arrêt, où la consommation vaut zéro, de la marche à puissance nulle, où l’ordonnée à l’origine du polynôme peut représenter une consommation de ralenti. La loi de station applique l’arrêt à tout entraînement dont la puissance d’arbre est nulle, notamment à débit nul : la courbe de puissance maximale n’est alors pas évaluée, ce qui évite l’erreur de vitesse nulle d’un compresseur à piston. [Schéma GasLib, type driveType](https://gaslib.zib.de/documentation.html) · [Humpola, équation (3.39)](https://edocs.tib.eu/files/e01dh14/791337804.pdf#page=59)

Pour un moteur électrique, le cas doit déclarer que sa courbe de consommation représente une puissance d’entrée électrique ou fournir un rendement dans `]0, 1]`. Avec un rendement déclaré, la puissance électrique vaut la puissance mécanique divisée par ce rendement. Le débit de gaz combustible est nul. Dans tous les cas en marche, le calcul refuse une puissance d’entrée inférieure à la puissance mécanique demandée.

Le prélèvement à l’aspiration donne `débit refoulé = débit entrant − débit combustible`. Avec une alimentation sur un nœud distinct désigné par `fuelGasVertex`, la masse de gaz de compression est conservée entre entrée et sortie et le combustible est un retrait à ce nœud. Le bilan applique chaque débit combustible une seule fois après agrégation par entraînement. [Schéma GasLib, Gas.xsd](https://gaslib.zib.de/documentation.html) · [Humpola, §3.2](https://edocs.tib.eu/files/e01dh14/791337804.pdf#page=59)

## Points de contrôle

| Jeu public et entraînement | Point publié | Valeur publiée | Valeur du polynôme |
| --- | --- | ---: | ---: |
| GasLib-4197, `compressorStation_8/drive_1`, turbine | 4 778 tr/min, −5 °C | 11 260 kW à l’arbre | 11 260,222 kW |
| Même turbine | 6 825 tr/min, 25 °C | 10 325 kW à l’arbre | 10 324,859 kW |
| Même turbine | 10 500 kW à l’arbre | 46 215 kW de combustible | 46 215 kW |
| GasLib-582, `compressorStation_5/drive_2`, moteur à gaz | 250 tr/min | 6 600 kW à l’arbre | 6 600 kW |
| Même moteur | 7 000 kW à l’arbre | 20 621 kW de combustible | 20 621 kW |

Pour les seize mesures de puissance maximale de la turbine GasLib-4197, l’écart absolu maximal de l’ajustement est de 0,865 kW. Le point à −5 °C distingue aussi les conventions d’unité et de classement des coefficients. Pour l’entraînement historique `P_CS2_M4` de GasLib-11, les coefficients publiés donnent 25 000 kW de combustible à 8 000 kW mécaniques et 5 000 kW au ralenti. Ce fichier ne contient pas les mesures associées. Les catalogues examinés de GasLib-11, 24, 40, 135, 582 et 4197 contiennent 73 turbines et un moteur à gaz. Les deux formes du moteur électrique et son bilan sont contrôlés par des essais synthétiques. [Jeux de test GasLib](https://gaslib.zib.de/testData.html) · [Archives GasLib](https://gaslib.zib.de/data.html)

Données de stations GasLib, CC BY 3.0. [GasLib-4197-v1-20211129.cs](https://gaslib.zib.de/download/data/GasLib-4197-v1-20211129.cs) · [GasLib-582-v2-20211129.cs](https://gaslib.zib.de/download/data/GasLib-582-v2-20211129.cs) · [Pfetsch et al., ZIB-Report 12-41](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf)
