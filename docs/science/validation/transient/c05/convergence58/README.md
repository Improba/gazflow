# GasLib-4197, quelle pression conserve une poche sans stockage ?

## Campagne du 27 décembre 2026

Avec le noyau `5a9a71d8`, les **quatre séries sur quatre** respectent les
deux critères de décroissance stricte. Les deux lois gardent les mêmes
commandes et le même départ à chaque pas maximal. Le [rapport complet](campagne.json)
porte sur 16 journées de 86 400 s. Chaque comparaison porte sur les pressions
aux 24 heures rondes. Les colonnes donnent dans l'ordre 300 contre 150,
150 contre 75 puis 75 contre 37,5 s.

| Cas | Écart maximal, 100 728 valeurs (Pa) | Écart quadratique moyen hors nœuds figés (Pa) | Dernier maximum |
|---|---:|---:|---|
| 2476 isotherme | 27,166 / 11,582 / 3,101 | 3,703 / 0,331 / 0,226 | `innode_3167` |
| 2476 relaxation | 26,122 / 7,881 / 4,212 | 3,301 / 1,018 / 0,128 | `innode_1758` |
| 1590 isotherme | 31,038 / 10,921 / 3,732 | 3,053 / 0,783 / 0,207 | `innode_1405` |
| 1590 relaxation | 43,789 / 21,841 / 20,731 | 2,933 / 0,855 / 0,291 | `innode_1758` |

La décroissance est faible sur la dernière paire de 1590 en relaxation.
Le maximum de 20,731 Pa se produit à 19 h. Ces mesures n'établissent ni
l'ordre asymptotique de la méthode ni une borne sur les extrema entre
heures rondes. Sur ce cas, l'écart de stock entre les deux dernières
grilles vaut +0,832 kg. Le raffinement des pressions ne garantit pas la
restitution du stock.

Les [contrôles de poche](poches.json) portent sur 17 715 pas acceptés.
Les deux débits mesurés sont nuls, les pressions des deux extrémités de
la poche coïncident et aucune remontée n'est observée. Le dépassement du
majorant calculé aux fins de pas reste inférieur à 6,45 × 10⁻⁷ Pa. Pour
la 2476 en relaxation à 75 s, la hausse de 9,766 Pa du pilote disparaît
sur les 1 172 pas du rejeu. Les contrôles de limites et de bilan passent
sur les seize journées. Le défaut cumulé recalculé culmine à 1,91 × 10⁻⁸ kg.
Les journaux signalent 110 échecs de pivot de la bibliothèque Faer,
interceptés par le solveur sur les seize journées. Les tentatives de
résolution et les pas acceptés sont comptés séparément.

Le [lanceur](lanceur.json) identifie le binaire et les entrées. Sur
Intel Core Ultra 7 155H, sous Docker, deux campagnes disposent chacune
de deux CPU distincts et de deux fils Rayon. Le [mélange direct](../../../../model/transport58.md)
et la compilation native sont employés ensemble. Le délai des journées
à 300 s va de **279,90 à 296,52 s** contre 434,96 à 447,40 s lors de la
campagne précédente. Le chronomètre couvre l'intégration transitoire et
les observations, hors préparation stationnaire et écriture du JSON.
Les essais ne séparent pas le gain algorithmique,
les options de compilation et la charge du poste. La marge de 3,48 s
du cas le plus lent est trop faible pour garantir le délai. Les grilles
plus fines prennent entre 399,85 et 1 202,76 s.

Le contrôleur historique conserve son verdict global `gates_pass: false`
et son code de retour 1. Les commandes gelées ne restituent pas le stock
à moins de 1 kg. Les [quatre réglages à 300 s](../stock58/README.md)
ont leurs propres preuves. Le [test croisé](test_resultats.py) relie les
empreintes des trois rapports et vérifie séparément les seuils.

## Point de départ

Les [seize journées du 26 décembre](../relaxation57/corrige.json)
à la révision `9293b12c` montrent deux plateaux de pression au nœud
`innode_3133`, de 4 h à 11 h puis de 20 h à 24 h aux heures observées.
Le maximum des écarts entre 75 et 37,5 s est sur ce nœud dans les trois
séries qui échouent au critère de décroissance.

| Nomination | Stockage | Écart maximal de pression, tous nœuds, en Pa | Lieu du maximum entre 75 et 37,5 s |
|---|---|---|---|
| 2476 | Isotherme | 27,17 / 23,57 / 3,10 | `innode_3167`, 2 h |
| 2476 | Relaxation | 26,12 / 66,14 / 69,38 | `innode_3133`, 20 h |
| 1590 | Isotherme | 31,04 / 10,92 / 16,41 | `innode_3133`, 4 h |
| 1590 | Relaxation | 93,60 / 21,84 / 24,07 | `innode_3133`, 20 h |

Ces écarts comparent les plafonds de pas 300 / 150, 150 / 75 et 75 / 37,5 s
sur les 100 728 couples de nœud et d'heure de chaque paire. Les archives
ne donnent ni la pression à chaque étape intermédiaire ni le mode des
régulateurs aux fins de pas. La différence de 21,19 Pa à `innode_1758`
à 19 h provient d'une [comparaison entre moteurs à même pas](../relaxation57/README.md).
Ce nombre ne mesure pas la convergence temporelle.

## Témoin physique et diagnostic du réseau

La poche comprend `innode_4`, `resistor_27` et `innode_3133`. Elle
n'a ni source, ni soutirage, ni volume de conduite. Deux régulateurs
quittent la poche vers les nœuds 987 et 1785. Ils sont en service sans
consigne avec deux pertes fixes de 1 bar chacun. Le débit positif sort de
la poche. À débit nul, la fermeture impose une borne supérieure sur la
pression de la poche. La [loi de maintien](../../../../model/ruptures57.md#départ-dun-étage-avec-correction-de-composition)
donne, à chaque étage accepté, les pressions absolues en Pa suivantes.

```text
p_limite = min(p_987, p_1785) + 200 000
p_3133 = min(p_3133 au début de l'étage, p_limite)
```

Le [diagnostic](diagnostic.py) vérifie la provenance et les seuils
de [relaxation57](../relaxation57/README.md). Il contrôle les deux débits
à 10⁻⁸ kg/s près, le régime observé, l'égalité des deux pressions de la
poche et l'absence de remontée à la résolution de 0,001 Pa du détecteur
de [composition56](../composition56/controler.py). Cette résolution
diagnostique ne modifie aucune tolérance du solveur. Les transitions sont
bornées par deux observations consécutives, y compris au départ.
La date exacte d'une fermeture reste inconnue.

Le minimum cumulé de `p_limite` aux **fins de pas** et de la pression initiale
est un majorant de la pression retenue. Un minimum plus bas peut avoir
été atteint par le trapèze de TR-BDF2. Un excès au-dessus du majorant ou
une remontée après un minimum est donc une incohérence. Le maintien de
ce majorant ne garantit pas la capture du minimum continu. Le diagnostic
vérifie aussi l'égalité avec la limite de chaque régulateur déclaré à la
frontière de fermeture. Les pas d'Euler de cette série sans adaptation
ont un seul étage implicite, ce qui permet de contrôler directement la
projection du début à la fin de chaque pas d'Euler.

## Contre-exemple du 27 décembre 2026

Le [pilote 2476 en relaxation à 75 s](pilote.json) utilise une version
intermédiaire non publiée. La correction de composition y change seulement
l'amorce de Newton. La pression de référence reste celle du début de
l'étage, y compris pour BDF2 qui repart de l'état du trapèze. Le contrôle
supplémentaire des contacts à débit nul est encore absent. L'empreinte
SHA-256 du binaire est
`bac819cf3b6e1136b9fd56de801a742280531679d3238321e9821fd2730c33d3`.

Les régulateurs 40 et 78 ont des débits nuls aux 1 172 fins de pas.
Le régulateur 40 reste fermé. Au premier minimum, le 78 quitte la
frontière de fermeture entre 11 550 et 11 625 s. Au second minimum,
**la pression de la poche remonte de 9,766 Pa** avant que le 78 quitte
cette frontière. Cet excès sur le minimum observé subsiste jusqu'à 24 h.

| Instant (s) | Limite de 78 (Pa) | Pression de 3133 (Pa) | Mode de 78 |
|---|---:|---:|---|
| 69 000 | 5 484 529,829 | 5 484 529,829 | Frontière |
| 69 075 | 5 484 539,595 | 5 484 539,595 | Frontière |
| 69 150 | 5 484 557,287 | 5 484 539,595 | Fermé |

Cette journée atteint 86 400 s avec 12 rejets. Les limites tiennent et le
défaut cumulé maximal de matière vaut 1,604 × 10⁻⁸ kg. La variation de stock
de −1 152,441 kg et la durée de 976,84 s dépassent les cibles historiques.
Le journal comporte six échecs de factorisation LU interceptés par la
[couche d'algèbre linéaire](../../../../../../back/crates/gazflow-core/src/linalg.rs).
La relecture du pilote avec `diagnostic.py` retourne 1 à cause de la
remontée de pression.

Sur le témoin analytique, l'amorce placée exactement à la frontière du
régulateur borné en débit donnait 56 bar pour 55 bar attendus. La
[vérification de la poche](../../../../model/ruptures57.md#départ-dun-étage-avec-correction-de-composition)
de `5a9a71d8` restaure les 55 bar dans ce test. Les quatre tests unitaires
de `transient::study::tests` passent, y compris le maintien de la pression
après le trapèze, la régulation en aval, le débit positif et le by-pass.
Le pilote reste hors des séries de raffinement de `5a9a71d8`.

## Reproduire

Reprendre la [préparation de relaxation57](../relaxation57/README.md#reproduire-les-deux-campagnes)
avec les amorces du 26 et le corpus XML contrôlé. Dans la copie jetable,
depuis la racine du dépôt, appliquer les deux correctifs d'instrumentation.

```bash
d=docs/science/validation/transient/c05
e=back/crates/gazflow-io/examples
patch --fuzz=0 --output="$e/relaxation57.rs" "$e/echelle40.rs" < "$d/relaxation57/relaxation.patch"
patch --fuzz=0 --output="$e/convergence58.rs" "$e/relaxation57.rs" < "$d/convergence58/poche.patch"
python3 -B "$d/convergence58/test_diagnostic.py"
```

Dans le conteneur backend, les XML sont montés en lecture seule sous
`/archive` et dans `dat`, les commandes et amorces sous `/out/isole`.
Le [budget CPU](../../../../../testing/cpu-budget.md) s'applique.

```bash
cd /app/back
export RAYON_NUM_THREADS=2 OMP_NUM_THREADS=1 GAZFLOW_MAX_THREADS=2 CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=1
d=/app/docs/science/validation/transient/c05
b="$PWD/target/release/examples/convergence58"
cargo test --locked --release -p gazflow-core --lib transient::study::tests::
cargo test --locked --release -p gazflow-core --test transient_discontinuities a_regulator_can_trap
cargo test --locked --release -p gazflow-core --test regulation_contract closed_regulator_feeding_a_zone_without_storage
RUSTFLAGS='-C target-cpu=native' cargo build --locked --release -p gazflow-io --example convergence58
sha256sum "$b"
python3 -B "$d/relaxation57/rejouer.py" "$b" /archive /out/isole /out/jours
python3 -B "$d/convergence58/diagnostic.py" /archive /out/isole /out/jours/j*.json > /out/poches.json
python3 -B "$d/relaxation57/controler.py" /archive /out/isole /out/jours > /out/comparaison.json
```

Le diagnostic accepte aussi une seule journée instrumentée. Son code de
retour porte sur la couverture, les limites, le bilan et la poche aux
fins de pas. Seul le contrôleur de relaxation57 compare les grilles entre
elles. Il distingue la décroissance stricte du maximum tous nœuds inclus,
celle de l'écart quadratique moyen hors nœuds figés, la restitution à moins
de 1 kg et la durée inférieure à 300 s. Conserver les rapports en cas
d'échec. Ne pas regrouper des journées de versions différentes.

Le témoin à deux nœuds compare le solveur à une loi analytique. Les journées
sur le grand réseau sont des contrôles numériques internes à demande
synthétique. Elles ne constituent pas une validation sur réseau instrumenté.
