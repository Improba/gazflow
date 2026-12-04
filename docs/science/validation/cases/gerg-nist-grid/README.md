# Grille GERG-2008 NIST (V2)

Le calcul de référence est le C++ fourni par le NIST avec AGA8 Partie 2, au commit
`3bdb9ab8ff317c618b0b59d1b704c2c86ddc5fce`. La sonde appelle `SetupGERG`, `DensityGERG`
avec le drapeau 0, `PropertiesGERG` et `MolarMassGERG`. Seules les sorties numériques
converties en SI sont versionnées. [Publication du NIST](https://pages.nist.gov/AGA8/)

La grille croise 7 pressions absolues (1 à 250 bar), 6 températures (250 à 350 K) et 7
compositions. Elle comprend le méthane, deux recettes de gaz naturel (NIST1 et GU1 du
Tableau 8.1), et les mélanges secs méthane-hydrogène à 10 %, 20 %, 50 % et 100 % H₂.
NIST1 utilise le rapport exact des parts tabulées, dont le total est 100,001 à cause de
l'arrondi du tableau. [Monographie GERG TM15, Tableau 8.1](https://www.gerg.eu/wp-content/uploads/2019/10/TM15.pdf#page=284)

Les 294 états sont comparés sur dix propriétés, avec une tolérance relative de `1e-6`.
La tolérance concerne l'accord entre deux implémentations de GERG, en dehors de
l'incertitude entre la formulation et le gaz réel. Le test vérifie l'empreinte de l'entrée
et confronte le port Rust à la sortie du calcul C++. [Test V2](../../../../../back/crates/gazflow-core/tests/gas_validation.rs)

Pour régénérer la référence, monter le dépôt officiel NIST en lecture seule sous `NIST/`
et exécuter la commande `provenance.command` de `oracle.json` dans l'image Docker Rust.
La commande utilise le C++ de référence sans recourir au code Rust d'`aga8`.
