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

## Précision de l’inversion

Une observation sur le [banc C12](../../nominations/c12-day582/README.md)
motive un contrôle ponctuel de la masse volumique du gaz H à 288,15 K.
À 5 000 032,5 Pa, le passage de la pression flottante immédiatement
inférieure à cette pression augmentait la densité molaire de douze unités
du dernier rang. La pente locale prédit un changement d’environ une unité.
La masse volumique des extrémités intervient directement dans les différences
de stock des cellules d’un pas au suivant.

Le [calcul décimal](precision.py) lit les constantes de la version verrouillée
d’`aga8`, vérifie l’empreinte de l’archive et conserve la valeur binaire des
coefficients et des entrées. Il reconstruit les termes purs et de mélange de
l’énergie libre résiduelle à température fixée. Pour un terme
`A δⁿ exp(Σ bₖ δᵏ)`, la contribution à `Z − 1` est ce terme multiplié par
`n + Σ k bₖ δᵏ`, où δ est la densité réduite. La pression est évaluée
en Pa. Le script réinjecte chacune des neuf densités molaires historiques
dans cette équation, puis inverse la pression par la méthode de la fausse
position entre 39 et 40 kg/m³. Une différence centrée à ±10⁻¹² kg/m³
donne la pente de pression dont l’inverse fournit `∂ρ/∂p`.

| Pression centrale (Pa) | Pression recalculée moins demandée à la densité molaire initiale (Pa) | Masse volumique de référence (kg/m³) |
| ---: | ---: | ---: |
| 4 999 994,25 | +4,646 × 10⁻⁹ | 39,104703679907736 |
| 5 000 000,125 | −1,105 × 10⁻⁹ | 39,10475468103222 |
| 5 000 032,5 | +4,075 × 10⁻⁹ | 39,105035730001056 |

Les deux voisins binaires de chaque point complètent l’essai. À la pression
immédiatement inférieure au troisième point, le défaut initial vaut
−5,306 × 10⁻⁹ Pa. Le changement de signe existe déjà avant la conversion
de la densité molaire en masse volumique. Ce contrôle indépendant de
l’algorithme d’inversion partage les coefficients GERG avec le moteur.
Il ne mesure ni l’incertitude du modèle ni le bilan du réseau.

Le script vérifie l’identité après arrondi en binaire64 de deux calculs à
50 et 70 chiffres. Le [test Rust](../../../../../back/crates/gazflow-core/src/gas/eos/gerg.rs)
confronte les neuf valeurs à ces références, exige une diminution de la
somme des erreurs absolues de masse volumique et vérifie les pentes.
Il contrôle aussi la sensibilité de la pression directe à une perturbation
de la densité molaire et les bornes du domaine. Les critères de la grille
NIST demeurent inchangés.

Depuis la racine du dépôt, renseigner le chemin de l’archive Cargo locale.

```sh
python3 -B docs/science/validation/cases/gerg-nist-grid/precision.py "$ARCHIVES/aga8-0.6.1.crate"
```

Dans le conteneur backend, depuis `/app/back`, exécuter les deux contrôles.

```sh
cargo test --locked --release -p gazflow-core --lib gas::eos::gerg
cargo test --locked --release -p gazflow-core --test gas_validation
```

## Contrôle élargi de la densité et de ses variations

Les neuf sondes locales ont motivé le changement. Une seconde grille écarte
leurs pressions et leur température. Le protocole porte sur deux recettes,
le méthane pur et le gaz H NIST1, à 265, 280,15, 305,15, 325 et 345,15 K.
Les dix pressions absolues en kPa valent 125, 1 250, 2 500, 3 750, 6 250,
7 500, 8 750, 12 500, 17 500 et 22 500. Chaque état central est complété
par ses deux voisins binaires immédiats en Pa. Les cent centres et les
deux cents voisins forment un ensemble déterministe de 300 observations.

L’[exemple Rust](../../../../../back/crates/gazflow-core/examples/gerg_precision.rs)
rejoue l’ancienne opération `D × M` sur la sortie directe de `aga8` au drapeau
zéro. Il compare cette valeur à la sortie publique de GazFlow dans le même
exécutable. Le [lecteur](check_inversion.py) vérifie la couverture ordonnée
et les deux arrondis fusionnés. Il refuse un point non fini ou une correction
hors de la garde de premier ordre sur cette grille.

La référence décimale résout l’équation en pression par la sécante entre
deux valeurs de départ fixes, 0 et 300 kg/m³, indépendantes du résultat
Rust. L’arrêt exige un résidu inférieur à 10⁻³⁰ Pa. La pente provient
d’une différence centrée à ±10⁻¹² kg/m³. Les densités voisines sont déduites
par la tangente puis réinjectées dans l’équation. Le résidu doit rester
inférieur à 10⁻¹⁹ Pa. Le contrôle aux précisions de 50 et 70 chiffres exige
que les deux calculs diffèrent de moins de 10⁻³⁰ en unités SI pour chaque
densité et pente. Ces exigences concernent uniquement la reconstruction
décimale.

Deux erreurs absolues sont rapportées à l’espacement binaire64 de la
masse volumique centrale de référence, en unités du dernier rang (ulp).

* Au centre, on confronte la densité calculée à la référence décimale
  avant arrondi de celle-ci en binaire64.
* Sur chaque voisin, on confronte la variation de densité depuis le
  centre à la variation décimale correspondante. Une variation calculée
  nulle reste comptée dans l’erreur. Une variation de signe opposé
  contribue aussi au décompte des inversions de pente.

L’indicateur `smaller_means` exige une moyenne strictement plus faible
pour chacune des deux erreurs et chacune des deux recettes. Le lecteur
conserve le nombre de points détériorés, le pire écart de chaque version,
la plus forte augmentation et l’erreur relative maximale de pente au
centre. Une amélioration moyenne ne garantit aucune amélioration point par
point. Les voisins sont corrélés à leur centre. La grille ne couvre ni les
zones critiques ni toutes les compositions ou phases de GERG. Ces métriques
ne constituent pas des seuils d’acceptation d’une étude hydraulique.

Dans le conteneur backend, depuis `/app/back`, enregistrer les paires dans
un dossier de preuves monté sur `/evidence`.

```sh
cargo run --locked --release -p gazflow-core --example gerg_precision > /evidence/gerg-grid.jsonl
```

Depuis la racine du dépôt avec Python 3.10 ou plus récent, indiquer les
chemins locaux des preuves et de l’archive verrouillée.

```sh
grid=docs/science/validation/cases/gerg-nist-grid
python3 -B "$grid/test_inversion.py"
python3 -B "$grid/check_inversion.py" "$ARCHIVES/aga8-0.6.1.crate" "$EVIDENCE/gerg-grid.jsonl"
```

## Résultats sur 300 états

Les [mesures de précision](precision.json) comparent les deux calculs sur
les mêmes pressions, à 50 centres par gaz et deux voisins par centre.
Les moyennes sont des erreurs absolues en ulp de la densité centrale.

<!-- chiffres:precision -->
| Gaz | Densité avant | Après | Incréments avant | Après | Variations de signe opposé avant et après |
|---|---:|---:|---:|---:|---:|
| Méthane pur | 3,754 | 0,721 | 3,492 | 0,550 | 12 puis 1 |
| Gaz H | 5,441 | 3,058 | 3,285 | 0,613 | 10 puis 2 |
<!-- fin:precision -->

Les quatre moyennes diminuent. L’erreur au centre augmente cependant dans
4 cas sur 50 en méthane et 14 sur 50 en gaz H. Sur les incréments, 9 et
16 écarts augmentent sur 100 respectivement. Les trois inversions de signe
restantes interdisent de conclure à une monotonie stricte entre voisins
numériques. Voir aussi les [bilans sur 582 nœuds](../../nominations/c12-day582/README.md).
La référence décimale partage les coefficients de la bibliothèque. Elle
contrôle le calcul numérique et ne constitue pas un essai expérimental.

## Célérité et détente à enthalpie constante

Sur les mêmes 294 états, le [test des identités](../../../../../back/crates/gazflow-core/tests/gas_validation.rs)
recoupe les propriétés et les dérivées à composition constante. La masse
volumique ρ est celle renvoyée par l’adaptateur, les capacités thermiques sont
massiques. Les relations utilisées sont celles de la [célérité isentropique](https://shepherd.caltech.edu/EDL/PublicResources/sdt/doc/ShockDetonation/ShockDetonation.pdf#page=333)
et du [coefficient de Joule-Thomson](https://chem.libretexts.org/Bookshelves/Physical_and_Theoretical_Chemistry_Textbook_Maps/Supplemental_Modules_%28Physical_and_Theoretical_Chemistry%29/Thermodynamics/Real_%28Non-Ideal%29_Systems/Real_Gases_-_Joule-Thomson_Expansion).

```text
a² = Cp / [Cv (∂ρ/∂p)T]
μJT = (∂T/∂p)h = −[1 + (T/ρ) (∂ρ/∂T)p] / (ρ Cp)
μΔ = [T(p+Δp, h) − T(p−Δp, h)] / (2 Δp)
```

Le test fixe h au centre puis résout les températures des deux côtés
avec le même gaz. Les sécantes représentent 1 176 inversions d’enthalpie.
Les écarts sur μ sont absolus pour rester interprétables près d’un changement
de signe. La conversion de K/Pa vers K/MPa multiplie le résultat par 10⁶.

| Contrôle | Écart maximal | État du maximum | Limite |
|---|---:|---|---:|
| a², relatif | 6,66 × 10⁻¹⁶ | h50-p70-t300 | 10⁻¹⁰ |
| μJT par les pentes, K/MPa | 9,64 × 10⁻¹³ | h50-p1-t350 | 10⁻¹⁰ |
| μΔ avec Δp = 2 000 Pa, K/MPa | 5,02 × 10⁻⁸ | gas-h-nist1-p100-t250 | 10⁻⁵ |
| μΔ avec Δp = 1 000 Pa, K/MPa | 1,26 × 10⁻⁸ | gas-h-nist1-p100-t250 | 10⁻⁵ |

Le maximum sur les sécantes diminue d’un facteur proche de quatre
lorsque le pas est divisé par deux. Les identités et l’inversion partagent
la même équation d’état. Ces chiffres vérifient la cohérence interne.
La [comparaison expérimentale sur H₂](../../h2-binary-thermophysics/detente-h2/README.md)
évalue séparément l’écart aux mesures.

Depuis `back` dans le conteneur de calcul, exécuter
`cargo test --locked --release -p gazflow-core --test gas_validation gerg_acoustic_and_isenthalpic_identities_on_nist_grid -- --exact --nocapture`.
