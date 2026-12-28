# Inversion du débit et retour des ondes sur une bifurcation

[Protocole avant calcul](protocole.md) · [Test Rust](../../../../../back/crates/gazflow-core/tests/transient_independant66.rs) · [Solution analytique et décision](controle.py) · [Mesures d'air et recherche de séries synchronisées](laboratoire.md)

**Couvrir la propagation du front permet ici de passer de 336 à 306 pas**
avec les mêmes maxima d'erreur sur les six sondes. Limiter le pas fin
aux seules manœuvres donne une erreur de 251,28 Pa aux extrémités, contre
71,88 Pa sur la grille fine. Dans ces deux cas, l'erreur de stock global
reste inférieure à 10⁻⁷ kg.

La source change de pression à partir de 2 s. Les deux branches fermées
reçoivent respectivement 36 % et 64 % du débit, puis renvoient l'onde
de pression. La solution analytique prédit une inversion du débit à
la jonction à 11 s et un retour de la pression à son niveau initial
aux extrémités à 19 s. Les deux rampes ont une largeur exacte de 1,6 s
entre 10 % et 90 % de leur variation.

## Grilles croisées

Les écarts maximaux absolus par rapport à la solution analytique sont
relevés aux 84 dates communes. Le débit est mesuré au bout du tronc.
Les deux extrémités fermées donnent les mêmes écarts de pression à
l'arrondi affiché. La dernière colonne donne le maximum de l'écart de
stock en kg sur toutes les fins de pas.

| Maille (m) | Pas (ms) | Jonction (Pa) | Extrémités (Pa) | Débit (kg/s) | Stock (kg) |
|---:|---:|---:|---:|---:|---:|
| 50 | 250 | 60,40 | 184,39 | 0,11860 | 3,93 × 10⁻⁹ |
| 25 | 250 | 77,94 | 249,09 | 0,15303 | 3,89 × 10⁻⁹ |
| 25 | 125 | 38,64 | 114,03 | 0,07588 | 4,42 × 10⁻⁹ |
| 12,5 | 250 | 81,87 | 244,11 | 0,16076 | 3,90 × 10⁻⁹ |
| 12,5 | 125 | 47,89 | 148,37 | 0,09404 | 4,42 × 10⁻⁹ |
| 12,5 | 62,5 | 24,65 | 71,88 | 0,04840 | 4,67 × 10⁻⁹ |

Le plancher de TR-BDF2 vaut 213,39 ms à 50 m et 106,69 ms à 25 m.
Le moteur refuse donc les deux pas inférieurs à 250 ms à 50 m et le
pas de 62,5 ms à 25 m, dès le premier intervalle de 0 à 2 s.

Les six erreurs diminuent à chaque division simultanée par deux du pas
et de la maille. À 12,5 m, raffiner le temps seul réduit aussi les
écarts. En revanche, raffiner la maille seule à 125 ms augmente l'erreur
de pression en bout de branche de 114,03 à 148,37 Pa. Sur ce cas, un bon
bilan ne suffit donc pas à sélectionner une grille pour le front.

Sur la grille la plus fine, le débit du tronc passe par zéro dans le
pas de 11 à 11,0625 s. L'interpolation donne 11,000068 s. Les erreurs
maximales sur les débits de départ des deux branches valent 0,01742
et 0,03098 kg/s. Sur les six sondes et les deux fronts, le biais de
phase interpolé ne dépasse pas 0,555 ms. La largeur minimale vaut
1,57716 s aux extrémités. Les 36 intervalles de franchissement sont
uniques et contiennent les dates analytiques. Leur largeur de 62,5 ms
reste très supérieure au biais interpolé.

## Fenêtres de raffinement

Les [fenêtres déduites des temps de vol](arrivees.md) ont été définies
après l'essai limité aux commandes. Toutes les lignes de cette comparaison
emploient des mailles de 12,5 m. Le coût est exprimé en pas acceptés et en
étages implicites. Les maxima portent sur les six sondes à toutes les fins
de pas et sont rapportés à l'amplitude propre de chaque signal.

| Pas fin | Pas | Étages | Erreur maximale | Dépassement | Biais de phase absolu maximal (ms) | Écart maximal de largeur (ms) |
|---|---:|---:|---:|---:|---:|---:|
| Commandes | 204 | 408 | 12,564 % | 10,028 % | 20,794 | 89,434 |
| Arrivées | 288 | 576 | 5,980 % | 4,623 % | 6,587 | 25,302 |
| Propagation | 306 | 612 | 3,594 % | 2,997 % | 0,554 | 22,837 |
| Uniforme | 336 | 672 | 3,594 % | 2,997 % | 0,554 | 22,837 |

* **Commandes**. Le plafond de 62,5 ms expire à 10 s. Le calcul à
  250 ms qui suit dépasse le seuil d'erreur de 5 % aux six sondes.
  Le dépassement des extrema physiques excède également 5 % aux deux
  extrémités. Les seuils de phase et de largeur restent satisfaits.
* **Arrivées**. Les deux branches manquent encore la cible de 5 %
  avec une erreur maximale de 119,61 Pa sur 2 000 Pa. Les intervalles
  à 90 % des deux fronts et aux deux extrémités manquent la date
  analytique, soit quatre cas sur 36. Sur la montée, le passage exact
  à 15,8 s précède le pas observé de 15,8125 à 15,875 s.
* **Propagation**. Inclure les 1,5 s de trajet entre fenêtres coûte 18
  pas supplémentaires. Les six sondes satisfont alors les critères,
  avec 8,93 % d'étages en moins que le calcul uniforme fin. L'économie
  porte sur le nombre d'étages. Elle ne prédit pas la durée d'exécution.

Un contrôle complémentaire compare chaque trajectoire à la grille fine
aux dates communes sans interpolation. L'écart maximal de pression vaut
221,68 Pa pour les commandes, 97,11 Pa pour les arrivées et 2,42 Pa pour
la propagation. Ce dernier écart se produit à 20,5 s, après la reprise
du pas de 250 ms. L'égalité des maxima d'erreur à la solution analytique
ne rend donc pas les trajectoires identiques.

Pour les neuf trajectoires sans vanne, l'écart maximal de stock à la
solution analytique vaut 8,38 × 10⁻⁸ kg. Les maxima du défaut de bilan
par pas et du cumul signé en valeur absolue valent 2,84 × 10⁻¹¹ kg et
1,36 × 10⁻⁹ kg. Le défaut maximal à la bifurcation vaut 4,45 × 10⁻¹⁶ kg/s
au plus. Ces résultats reposent sur une célérité constante, des temps
de propagation connus et un horizon avant le retour au nœud. Un réseau
avec frottement, convection, stockage en relaxation ou stations actives
demande une autre évaluation.

## Vanne à fermeture retardée

Le [complément avec vanne](fermeture.md) ajoute une action différée pilotée
par la pression calculée à la bifurcation. Le seuil est atteint exactement
à 7,0625 s, la fermeture idéale devrait donc avoir lieu à 8,5625 s.
La dernière colonne compare le stock isolé au stock attendu à cet instant
idéal.

| Pas maximal (ms) | Tolérance (ms) | Intervalle observé (s) | Fermeture (s) | Écart de stock (kg) |
|---:|---:|---|---:|---:|
| 250 | 250 | 7 à 7,25 | 8,75 | −0,36816 |
| 125 | 125 | 7 à 7,125 | 8,625 | −0,12272 |
| 125 | 10 | 7,0625 à 7,125, non résolu | 8,625 | −0,12272 |

Dans le dernier cas, l'intervalle de 62,5 ms contient l'instant analytique
mais reste plus large que la tolérance. Le contrôleur le classe bien
comme non résolu. Les trois déclenchements sont uniques. Le délai
effectif entre déclenchement et action est toujours de 1,5 s.
Le débit de la vanne est négatif à la fin du pas précédent puis nul
après l'action. Le débit à la bifurcation s'inverse entre 9 et 12 s.

Pour chaque fermeture effective, l'erreur d'inventaire reste sous
6,5 × 10⁻¹⁰ kg. La différence avec le stock idéal s'explique par le
retard de constat du seuil. La dérive après fermeture ne dépasse pas
1,5 × 10⁻¹¹ kg. Le plafond de reprise s'applique pendant une seconde
au départ, puis à partir de la fermeture. Chaque fenêtre couvre
8 ou 16 pas selon le réglage. Le pas augmente de nouveau après chacune.
Les dates imposées et le rapport maximal de deux sont respectés dans
les trois calculs de 92, 184 et 185 pas.

## Lecture du contrôle

Le [test Rust](../../../../../back/crates/gazflow-core/tests/transient_independant66.rs)
lance chaque grille depuis son propre calcul permanent. Il vérifie les
refus liés au plancher, la séquence des pas, les signes des débits de
part et d'autre de l'inversion et les bilans. Le statut `RunBudget` marque
la fin normale de chaque calcul indépendant limité à une grille.
Le [contrôle Python](controle.py) reconstruit les six signaux et le stock
sans appel au moteur. Il lit les pressions absolues en Pa, les débits
massiques en kg/s et les inventaires en kg.

Pour chaque sonde, les maxima `max_si` portent sur toutes les fins de pas.
Les maxima `common_si` ne retiennent que les 84 dates communes aux grilles.
Les écarts relatifs et dépassements sont rapportés à l'amplitude de chaque
onde, par exemple 2 000 Pa à une extrémité. La montée et l'inversion sont
séparées au milieu du plateau exact, à 9 s à la bifurcation et à 17 s aux
extrémités. Dans chaque fenêtre, le script recense les franchissements
dans le sens attendu à 10 %, 50 % et 90 %. Chaque triplet donne la borne
gauche, la borne droite puis l'instant interpolé en secondes. En cas de
passage manquant ou multiple, la phase et la largeur restent indéterminées.
Le nombre `ambiguous` signale de tels cas et `outside` compte les intervalles
uniques qui ne contiennent pas le franchissement analytique. Ces sondes
ne commandent aucun ouvrage.

Les lignes `V66` contiennent les constats du contrôleur et les écarts de
masse aux deux dates de référence.
Le bloc `valves` du rapport indique si les bornes du pas contiennent la date
analytique. Une tolérance numérique satisfaite ne le garantit pas.

## Options de calcul

Le premier essai sans vanne employait une tolérance relative de Newton de
10⁻¹². À 25 m et 125 ms, deux pas ont dû être réduits à 106,694 ms
après échec de Newton, à 6,125 et 18,125 s. Cette trajectoire est donc
refusée pour la comparaison sur grille imposée. Le rejeu utilise les options
Newton du [témoin B05](../../../../../back/crates/gazflow-core/tests/transient_wave_oracle.rs),
avec une tolérance relative de 10⁻⁸. Les critères physiques restent ceux du
protocole. La variable `GAZFLOW_Y66_STRICT=1` rétablit le réglage initial
pour reproduire ce refus. La tolérance de Newton et la tolérance de
datation d'une commande sont indépendantes.

## Reproduction

Depuis la racine du dépôt, avec l'image backend déjà disponible et le
[lanceur de quota CPU](../../../../testing/cpu-budget.md), puis Python
3.10 ou plus récent et sa bibliothèque standard.

```sh
out=$(mktemp -d)
python3 -B scripts/cpu/budget.py --workers 1 -- env GAZFLOW_Y66=1 \
  cargo test --locked --profile validation -p gazflow-core \
  --test transient_independant66 -- --nocapture > "$out/sortie.log"
cd docs/science/validation/transient/independant66
python3 -B -m unittest -v test_controle
python3 -B laboratoire.py > "$out/laboratoire.json"
python3 -B controle.py "$out/sortie.log" > "$out/rapport.json"
```

Les trois tests Rust et les sept tests Python passent. La dernière
commande renvoie **1** sur les deux variantes qui échouent aux seuils
d'erreur. Le contrôle imprime le rapport JSON complet, puis renvoie 0 si tous les
critères passent, 1 si un critère manque. Une trace incomplète ou incohérente
lève une exception. La liste `failures` concerne la convergence diagonale
et la grille la plus fine. Le champ `window_failures` distingue les trois
variantes à fenêtres. Le champ `versus_fine` donne leurs écarts à la grille
fine. Les [observations de laboratoire](laboratoire.md) sont indépendantes
de ces calculs.
