# R08 · Boucle de mélange à une seule alimentation

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

La [grille de pression 1590](../nomination50/pression.json) conservait six refus
du mélange stationnaire à demande égale. La [sonde](sonde.patch) examine deux
de ces refus et un témoin convergent. Le [rejeu](resultats.json) concerne les
16 réglages de cette nomination. Le calcul de la journée et le choix de
consigne restent documentés [avec la nomination](../nomination50/README.md).

## Pourquoi une sortie nominée à zéro intervient-elle ?

Un soutirage nul en `sink_666` n’interdit pas aux ports du nœud de transporter
un débit. Dans les trois derniers systèmes de mélange sondés, une boucle
fortement connexe contient ce nœud. Aucune injection locale, un seul apport de
`sink_668` vers `innode_2030`, à 1,5354 × 10⁻²⁸ kg/s. Sa présence suffit
mathématiquement pour fixer la composition de la boucle, même si sa grandeur
est inférieure à la précision du bilan hydraulique. **On ne peut en déduire
ni sens d’écoulement fiable sur le terrain ni composition mesurée.**

La [relecture](diagnostic.py) vérifie la connexité dans les deux sens et résout
par élimination rationnelle deux systèmes pour une concentration unitaire en
amont. Le premier additionne exactement les débits binaires des ports. Le second
prend les coefficients déjà divisés et arrondis par le moteur, puis les traite
comme des rationnels exacts. La différence mesure la perte à l’assemblage,
avant les erreurs éventuelles de factorisation. Dans les [enregistrements](diagnostic.json),
chaque nœud donne son identifiant, les débits entrant et sortant et l’apport
molaire local. Chaque arc donne l’origine, la destination, le débit reçu,
le total entrant et leur rapport.

| Variation à la source 11 (Pa) | Appel du mélange | Nœuds | Réponse aux débits bruts | Réponse aux coefficients arrondis en `sink_666` | Calcul historique |
|---:|---:|---:|---:|---:|---|
| −20 000 | 3 | 7 | 1 | −0,0004759 | Concentration invalide |
| −22 500 | 6 | 10 | 1 | −10,8754 | Échec de factorisation |
| −45 000 | 25 | 10 | 1 | 0,5349 | Convergence |

À −20 000 Pa, la part d’entrée de 2,573 × 10⁻¹⁰ est encore multipliée par
4,950 × 10⁻¹¹ à la confluence suivante. À −22 500 Pa, le rapport entre le
débit de retour et le débit entrant vaut exactement 1 après arrondi, bien
que la part extérieure soit positive (6,791 × 10⁻¹⁷). La valeur 0,5349 du
témoin convergent concerne la réponse d’une concentration avant normalisation.
Un facteur commun aux constituants s’annule à la conversion en fractions molaires.
Il ne s’agit donc pas d’une erreur de 46,51 % sur la composition publiée.

## Domaine du correctif

Dans le [mélange stationnaire](../../../../../../back/crates/gazflow-core/src/quality/mixing.rs),
après un échec du système de mélange ou des concentrations invalides,
un parcours itératif de Kosaraju cherche les composantes fortement connexes
d’au moins deux nœuds atteignables depuis une injection. Chaque bloc
substitué reçoit tous ses apports extérieurs d’un seul nœud amont atteignable,
sans source locale. Les sommes de débits reçus doivent être finies et
retrouver les dénominateurs. Le travail de graphe est linéaire en nombre de
nœuds et de transferts. Il n’est pas déclenché en cas de succès.

Pour un constituant, la concentration de chaque nœud est une moyenne pondérée
de celles de ses prédécesseurs. Si le maximum du bloc dépassait la
concentration d’entrée, tous les prédécesseurs d’un maximum devraient
atteindre ce même maximum. En remontant les arcs jusqu’à l’entrée, on
obtient une contradiction. Le raisonnement vaut aussi pour le minimum.
Les égalités à la concentration amont donnent donc l’unique solution du
bloc, pour chaque constituant. La seconde tentative inscrit ces égalités
dans la matrice. Elle conserve tous les débits physiques pour les bilans.

Aucun seuil ne coupe un petit débit. Sans entrée traçable, avec plusieurs
parents ou une source locale, le bloc garde les équations initiales. Une
seconde tentative en échec rapporte les deux erreurs. Il n’y a ni troisième
tentative ni modification du transport transitoire. La bibliothèque de
factorisation peut écrire son erreur de pivot sur la sortie d’erreur avant
que le moteur ne l’intercepte. Un calcul déjà accepté peut aussi souffrir
d’arrondi sans déclencher le correctif.

## Vérification de la grille

Le [comparateur](comparer.py) vérifie que les dossiers d’entrée enregistrés
(modèle et paramètres numériques inclus) sont identiques. Il conserve les
motifs de refus et compare aux anciennes sorties les empreintes des dix
objets `result` déjà obtenus. L’empreinte porte sur l’encodage JSON compact
à clés triées de l’objet complet, sans le temps de calcul. Le
[contrôle des pressions](../nomination50/pression.py) relit les nominations,
le service, les stations et les bornes, indépendamment du moteur.

* La résolution aboutit pour les 16 réglages. L’écart maximal au service
  vaut 6,651 × 10⁻¹¹ kg/s. Les dix anciens résultats restent identiques.
* De −15 000 à −50 000 Pa, les 15 départs satisfont les limites d’étude.
  Cela inclut les cinq départs auparavant refusés à −20 000, −22 500,
  −37 500, −40 000 et −50 000 Pa. Chacun conserve 39 violations d’origine.
* À −100 000 Pa, le refus numérique laisse apparaître **six pressions
  inférieures au minimum**. La sortie 309 est à 4 973 212 Pa contre
  5 001 325 Pa requis. On compte 45 violations d’origine. Ce départ reste
  refusé. Aucun des 16 départs ne respecte le réseau publié.

Ce contrôle stationnaire ne valide pas 24 h de fonctionnement. Les trois
points de la nomination 0685 sont relus pour les besoins de l’audit
historique et exclus du comparatif.

## Reproduction

Dans l’environnement Docker de [nomination50](../nomination50/README.md),
deux cœurs partagés, sans affinité, préparer trois exemplaires distincts du
binaire `echelle40`. Compiler dans chaque copie depuis le dossier `back`
avec `cargo build --offline --locked --release -p gazflow-io --example echelle40`.
Garder une cible séparée par copie ou forcer la recompilation du noyau.

1. Pour le témoin, remettre uniquement `back/crates/gazflow-core/src/quality/mixing.rs`
   à la révision `4183e1a` (SHA-256 `39d2cde93fd760cc52f42fb138adff1dc14936b31ae3a93ed1e37bf64c00b897`).
   Obtenir le dossier `/old` par [rejouer.sh de nomination50](../nomination50/rejouer.sh)
   avec ce témoin. Conserver les entrées, l’amorce et les sorties de la grille.
2. Appliquer [sonde.patch](sonde.patch) au témoin avec `patch -p1` depuis la racine
   de sa copie. Vérifier le SHA-256 du fichier instrumenté
   (`608a4e7eea15e59ccd81ebf9a7bbd9b611269a5cad37f7a5d8c41e613065409d`).
   Conserver le binaire instrumenté sous `/binaires/sonde`.
3. Compiler le moteur corrigé sans sonde sous `/binaires/apres`. Le SHA-256
   de `mixing.rs` du rejeu final est `7834559a8fb5d0df40f3cb74896f40b4523d564febb0e19d76df124ebed8d23e`
   et celui de `echelle40.rs` est `4005517d1132f1b9c4dfcc018293cbe80e78e636030f217036f39dd5b41fbb6e`.

Depuis `/app/back`, avec les données GasLib et les nominations 2476, 1590
et 0685 sous `dat`, exécuter dans un dossier de sortie `/new` vide.

```sh
d=/app/docs/science/validation/transient/c05/melange50
bash "$d/rejouer.sh" /old /new /binaires/sonde /binaires/apres
python3 -B -m unittest discover -s "$d" -v
cargo test --locked --offline -p gazflow-core --lib quality::mixing
```

Les deux dernières commandes ne nécessitent pas l’archive GasLib.
