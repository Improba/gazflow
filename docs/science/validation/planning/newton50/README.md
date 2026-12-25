# Raffinement final de Newton sur les réseaux actifs

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

**Les 24 sorties aux réglages par défaut gardent les mêmes empreintes.**
Sur les huit parcours à continuité resserrée, les modes restent identiques
et le maximum du défaut de masse cumulé diminue. Un parcours demande une
factorisation de plus. Les essais portent sur deux petits réseaux fictifs
pendant trois minutes chacun. Ils ne mesurent ni le gain de précision sur
le terrain ni le coût d’une journée complète.

## Quand le solveur intervient

La [règle de calcul](../../../model/07-numerics.md#précision-proche-de-larrondi)
réserve le travail supplémentaire sur les réseaux actifs aux demandes
`continuity_tolerance ≤ 64 ε` (environ 1,42 × 10⁻¹⁴). La valeur par défaut
est 10⁻¹². La règle reprend le seuil utilisé pour les pas passifs, en
l’appliquant ici au bilan local. Cela permet de traiter un [défaut de
continuité répété](../replan49/README.md#pourquoi-le-défaut-persiste)
sans modifier l’intégrateur, les critères d’arrêt ni la sommation des flux.
Les tolérances de C suffisent à activer le calcul sur E et F.

La dernière correction réutilise la direction qui confirme la convergence.
Elle peut coûter un assemblage différentié, un contrôle des ancrages et
deux lectures des résultats hydrauliques sans détail pour comparer les modes.
La diminution requise porte sur le mérite global du système, qui peut
baisser sans améliorer chaque terme. Au refus, le solveur conserve la
solution déjà convergée et son rapport. Une correction acceptée compte
pour une itération. Le rapport public ne distingue pas les motifs de refus
de cette correction facultative. Les échecs du solveur et les contrôles
physiques de l’état retenu gardent leur portée habituelle.

## Refuser une commutation numérique

Le [test](../../../../../back/crates/gazflow-core/tests/transient_active_refinement.rs)
isole d’abord un clapet idéal entre une source à 30 bar et un soutirage.
Les pressions sont égales, la référence de débit vaut 1 kg/s. La correction
de bilan réduit le débit de 2 × 10⁻¹⁸ kg/s. Deux positions de départ
permettent de distinguer la correction d’un débit passant et le passage
à la frontière de coïncidence. Dans le second cas, la demande vaut la
tolérance relative multipliée par la référence, moins 10⁻¹⁸ kg/s.

Sur sept couples de tolérances, quatre activent l’essai. À mode inchangé,
ces quatre calculs consomment leur unique itération autorisée et annulent
le défaut. Ils refusent tous de franchir la frontière. Les trois autres
couples conservent le débit initial dans les deux cas, notamment à
`65 ε` de continuité. Les quatorze calculs utilisent chacun une factorisation.
Le test vérifie le mode, le débit, le bilan du rapport et la norme du pas.

## Conserver les changements physiques

Le clapet alimente la sortie en parallèle d’une conduite. Le soutirage
passe de 2 à 28 kg/s et revient à 2 kg/s, ce qui ouvre puis bloque le
clapet. Sur le second réseau, un régulateur en série précède la conduite.
La source passe de 2 999 000 à 3 001 000 Pa puis revient à sa pression
initiale. Le régulateur quitte la pleine ouverture, tient 3 000 000 Pa
puis revient à la pleine ouverture. Les deux conduites de 1 km ont
quatre mailles de 250 m. Le gaz parfait est à 300 K.

À partir du même stationnaire, six pas imposés de 30 s appliquent
successivement la valeur basse, trois fois la haute et deux fois la basse.
Les deux étages TR-BDF2 reçoivent la même consigne pour chaque pas.
Le test exige les deux commutations aux pas 2 et 5, l’absence d’autre
signal de changement, le respect des trois normes de Newton et un défaut
absolu de bilan inférieur ou égal à 10⁻⁸ kg par pas et en cumulé.

Le tableau donne le maximum de la valeur absolue du cumul sur les six
pas en **10⁻¹² kg**, puis les nombres d’itérations et de factorisations
sur le parcours. La flèche va de la [révision 4183e1a](baseline.txt)
au [moteur avec raffinement](current.txt). Les couples indiquent la
tolérance relative puis celle de continuité.

| Organe | Intégrateur | Tolérances | Défaut maximal | Itérations | Factorisations |
|---|---|---|---:|---:|---:|
| Clapet | Euler | 2 × 10⁻¹³, 10⁻¹⁴ | 0,842 → 0,257 | 24 → 28 | 30 → 30 |
| Clapet | Euler | 10⁻¹¹, 64 ε | 1,461 → 0,842 | 21 → 25 | 27 → 27 |
| Clapet | TR-BDF2 | 2 × 10⁻¹³, 10⁻¹⁴ | 0,763 → 0,738 | 40 → 46 | 50 → 51 |
| Clapet | TR-BDF2 | 10⁻¹¹, 64 ε | 1,482 → 0,837 | 33 → 38 | 45 → 45 |
| Régulateur | Euler | 2 × 10⁻¹³, 10⁻¹⁴ | 1,401 → 1,104 | 11 → 16 | 17 → 17 |
| Régulateur | Euler | 10⁻¹¹, 64 ε | 1,401 → 1,104 | 11 → 16 | 17 → 17 |
| Régulateur | TR-BDF2 | 2 × 10⁻¹³, 10⁻¹⁴ | 1,807 → 0,472 | 22 → 30 | 34 → 34 |
| Régulateur | TR-BDF2 | 10⁻¹¹, 64 ε | 1,807 → 0,472 | 22 → 30 | 34 → 34 |

Une correction ne factorise pas de matrice supplémentaire. En revanche,
l’état transmis à l’étage suivant peut en changer le coût. À réglages
par défaut, les quatre parcours gardent au total 80 itérations et
116 factorisations. Le comptage ne mesure pas le temps de calcul.

## Reproduction

Dans le conteneur backend limité à deux CPU, depuis `/app/back`, utiliser
le profil de test standard sans option Cargo supplémentaire. Conserver les
deux journaux hors dépôt et séparer les cibles Cargo ou forcer la recompilation
de la bibliothèque entre les deux mesures. La première mesure utilise les
sources de `4183e1a` avec le seul fichier de test ajouté à l’identique.
La seconde utilise le moteur courant. Comparer les lignes de sortie
à partir de `regulator=`. Chaque `trace` est le SHA-256 de la concaténation
des six solutions sérialisées par `serde_json`. Les valeurs exactes
dépendent de la plateforme et de la version inscrite dans le modèle.

```sh
set -eu
export RAYON_NUM_THREADS=2 CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=1
echo '26f1951c85109afe71b2dee231bc5afa8acc8b0049c01ea90fe5ddfdc5a63bd0  crates/gazflow-core/tests/transient_active_refinement.rs' | sha256sum -c -
cargo test --locked --offline -p gazflow-core --test transient_active_refinement physical_changes -- --nocapture
```

Sur le moteur courant, exécuter également les refus et les tests de Newton.

```sh
cargo test --locked --offline -p gazflow-core --test transient_active_refinement
cargo test --locked --offline -p gazflow-core --lib steady::newton
```

### Reproduire le correctif historique de la campagne 49

Utiliser la [procédure de la campagne 49](../replan49/reproduction.md)
dans une copie jetable de **4183e1a** pour toutes les variantes historiques.
Les variantes C et D utilisent la bibliothèque intacte. Pour E et F,
appliquer le correctif de Newton sur une seconde copie de cette même
révision. Le contrôle ci-dessous, depuis la racine de la copie intacte,
vérifie les deux empreintes du [protocole E](../replan49/protocole_e.json)
sans modifier les sources. La procédure historique applique ensuite le
correctif dans la seconde copie avant compilation.

```sh
set -eu
file=back/crates/gazflow-core/src/steady/newton.rs
lot=docs/science/validation/planning/replan49
echo "7039dbd65d92fecdbb4fa371aca660f24fd40c4b7aaa6a19eae19670f7947f66  $file" | sha256sum -c -
tmp=$(mktemp -d)
patch --batch --fuzz=0 -s -o "$tmp/newton.rs" "$file" < "$lot/newton.patch"
echo "f15ccb6b5d30bc1e7555dd4c3c07ba965caa80e4d39578f9d9d449410b70bd9c  $tmp/newton.rs" | sha256sum -c -
```
