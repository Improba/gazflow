# GasLib-4197 en relaxation, nomination 1590

**Résultat du 27 décembre 2026.** Sur ce banc, le maximum des écarts
horaires entre 75 et 37,5 s descend à **3,561 Pa** avec des classes de
composition de largeur 0,001. Les deux journées respectent les limites
et le bilan. L'[analyse complète](resultats.json) couvre les 100 728
valeurs de pression de chaque comparaison. La sensibilité au regroupement
des parcelles reste supérieure à 5 Pa.

| Largeur | Écart maximal (Pa) | Maximum à 19 h (Pa) | Durées 75 / 37,5 s (s) | Parcelles max. par conduite | Pic mémoire (Mio) |
|---|---:|---:|---|---|---|
| 0,01 | 20,545 | 20,545 | 558 / 878 | 238 / 274 | 391 / 407 |
| 0,001 | 3,561 | 1,290 | 730 / 1 124 | 978 / 1 569 | 451 / 475 |
| 0,0001 | 3,397 | 1,203 | 2 842 / 3 632 | 2 900 / 3 622 | 901 / 993 |

Les trois lignes utilisent les masses molaires des sources et la reprise
de fusion sur les inventaires molaires. Les deux lignes les plus fines
ont leur maximum au nœud 2099 à minuit. À pas fixé, le changement de
largeur de 0,001 à 0,0001 produit un écart maximal de **10,656 Pa à 75 s**
et **10,866 Pa à 37,5 s**, à 14 h sur la sortie 704. Les 77 minutes de
calcul supplémentaires sur la paire fine apportent un gain de 0,164 Pa
sur l'indicateur temporel. La largeur 0,001 est le compromis retenu pour
la comparaison de pas de cette nomination. Aucun réglage global de
GazFlow ne change pour cette raison.

Les six journées corrigées respectent les contrôles de pression, de
débit et de conservation. Leur défaut de masse maximal recalculé reste
sous 2,04 × 10⁻⁸ kg. La variation physique du stock va de −1 331,571 à
−1 330,767 kg, à consignes fixes. Il s'agit d'une autre étude que la
[restitution automatique](../../../planning/stock59/README.md).

## Plan du diagnostic

La [comparaison à pas global](../convergence58/README.md) laisse un
écart de 20,731 Pa sur la dernière paire, à 19 h au nœud `innode_1758`.
La [sélection temporelle](../../../../model/fenetre59.md) s'appuie sur
les seules journées à 150 et 75 s, avec un seuil fixé à 5 Pa.
Les fenêtres 0 à 2 h, 17 à 19 h et 23 à 24 h couvrent cinq heures.
Les consignes restent celles du témoin à commandes fixes, y compris
la rampe finale. Aucune correction de stock n'est demandée ici.

Le test de journée compare 75 et 37,5 s hors fenêtres, 18,75 et 9,375 s
à l'intérieur. Le maximum porte sur les 100 728 couples de nœud et
d'heure. Le contrôle complémentaire repart d'un même état à 17 h et
intègre trois heures avec quatre plafonds uniformes. Le temps local
repart à zéro, les cumuls de masse de la journée sont conservés.
Le nouvel appel réinitialise le contrôleur de pas et l'historique de
Newton. L'écart au calcul continu à 75 s est publié séparément.

## Résultats et contrôle de l'historique

La journée à 75 s retrouve exactement les 100 728 valeurs horaires
archivées. À 19 h, l'écart de 20,731 Pa au nœud 1758 est aussi mesuré
sur la sortie 704. À l'entrée de la conduite 2239, il atteint déjà
19,181 Pa. On ne peut donc pas l'attribuer à la seule chute de pression
de cette conduite. La reprise à 17 h change elle-même la solution, même
à plafond de pas identique.

| Écart maximal sur les 4 197 nœuds, en Pa | 18 h | 19 h | 20 h |
|---|---:|---:|---:|
| Journée à 75 s et reprise à 75 s | 7,775 | 0,928 | 0,774 |
| Reprises à 75 et 37,5 s | 9,718 | 1,126 | 0,725 |
| Reprises à 37,5 et 18,75 s | 2,968 | 1,208 | 1,320 |
| Reprises à 18,75 et 9,375 s | 1,481 | 2,425 | 1,420 |

Au point de sortie de la conduite, les deux dernières reprises donnent
4 665 320,749 et 4 665 320,754 Pa à 19 h. Le maximum de 2,425 Pa
se situe alors au nœud 246. Les écarts ne diminuent pas à toutes les
heures. Un contrôle limité à la sortie 704 ou à un état de reprise
identique masquerait la sensibilité à l'historique antérieur.

Sur les deux journées affinées pendant cinq heures, 22 maxima horaires
restent sous 2,5 Pa. À 19 h, le maximum passe de 20,731 à **15,789 Pa**
à la sortie 704. À minuit il passe de 3,441 à **11,306 Pa**,
au nœud 2096. L'objectif de 5 Pa échoue donc une deuxième fois.
Les 1 899 et 3 767 pas acceptés ont coûté 916 et 1 790 s sur le poste
partagé. Un échec du contrôle de convergence est distinct d'un refus
du solveur.

Pour la seconde paire de journées, le [sélecteur](indicateurs.py)
conserve les fenêtres initiales et reporte chaque écart supérieur au
seuil sur les six intervalles horaires précédents. Cette profondeur
est un choix d'essai fixé après la première paire. Elle ne représente
pas un temps de transit mesuré. Les intervalles fusionnés vont de 0 à
2 h et de 12 à 24 h. Les heures de sortie, les seuils et les plafonds
restent inchangés. Cette extension exige deux nouvelles simulations
depuis l'origine.

Cette paire donne **15,717 Pa à 19 h et 11,965 Pa à minuit**.
Le coût passe à 1 266 et 2 683 s pour 3 180 et 6 352 pas acceptés.
L'extension de six heures ne justifie donc pas ce surcoût au regard
du seuil de 5 Pa. Un dernier témoin applique les mêmes plafonds fins
dès le départ et pendant les 24 h. Le pas peut être réduit par les
rejets, les changements de régime et les dates imposées. Le qualificatif
« uniforme » désigne uniquement le plafond.

Les plafonds uniformes de 18,75 et 9,375 s donnent 1,476 Pa à 18 h,
1,662 Pa à 19 h et 1,055 Pa à 20 h. Le maximum de **12,530 Pa**
se produit à minuit au nœud 2096. Les 23 autres heures sont sous
3 Pa. Les deux calculs demandent respectivement 4 621 et 9 223 pas
acceptés en 1 727 et 3 775 s. Le seul raffinement du temps ne permet
donc pas ici de conclure à 5 Pa sur toute la journée.

## Transport par parcelles et sensibilité

Sur la paire affinée pendant quatorze heures, à 19 h, les écarts signés
à l'amont et à l'aval de la branche sont très différents. En parcourant
les conduites 2244, 2243, 2235, 2241, 2240 et 2239, la différence de
pression entre les deux grilles passe par les valeurs suivantes.

| Nœud | 2100 | 2099 | sortie 705 | 2098 | 2096 | 2095 | sortie 704 |
|---|---:|---:|---:|---:|---:|---:|---:|
| Écart en Pa | −0,032 | 1,760 | 7,108 | 12,056 | 13,444 | 14,520 | 15,717 |

Une seule parcelle occupe la conduite 2239 dans les deux calculs à
19 h. Les fractions molaires de la case 2 sont 0,228512 et 0,226673.
La règle de fusion par classes de largeur 0,01 peut homogénéiser deux
lots avant leur sortie physique. La conservation de la masse ne suffit
pas à écarter un décalage d'arrivée.

Pour évaluer cette hypothèse, un essai à grille hydraulique inchangée
emploie des classes de largeur 0,0001. Le plafond de ressources passe
de 1 024 à 8 192 parcelles par conduite pour cet essai seulement.
Ce plafond provoque un refus quand l'espace manque. Il ne commande
pas la fusion. Le banc contrôle la capacité de chaque série à chaque
pas et conserve les mêmes seuils physiques et numériques.

Dans le moteur du premier essai, la somme des fractions molaires
calculées pendant une fusion sort de la tolérance de 10⁻¹². Le dernier
pas accepté atteint 28 527,396 s à 75 s (`pipe_409`) et 23 428,125 s
à 37,5 s (`pipe_853`). Ces arrêts sont conservés comme contre-exemples.
Le [nouveau calcul de fusion](../../../../model/sensibilite59.md)
réévalue alors le mélange à partir des quantités molaires. Les données
fournies par l'utilisateur gardent les mêmes conditions d'admission.

Un second facteur concerne les [masses molaires des sources](../../../../model/sensibilite59.md)
dans le critère de correction de composition. La dernière série croise
les deux largeurs et les deux pas 75 et 37,5 s après cette correction,
avec observation horaire des parcelles dans la branche. La série
historique conserve l'ancien critère et l'ancienne fusion. Les deux moteurs utilisent
les mêmes consignes, composition initiale, calendrier et tolérances.
La largeur intermédiaire de 0,001, avec la même capacité de 8 192,
a été ajoutée pour évaluer le coût après le premier essai fin à 75 s.
Il s'agit d'une comparaison exploratoire.

La [suite des essais](../pilotage60/README.md) mesure l'effet de classes
fines limitées à la branche sensible et vérifie séparément le stock.

## Reproduire

Le [manifeste](lanceurs.json) identifie les quatre exécutables. Le
pilote initial part de `6854413b` avec le contrôleur de fenêtres en
cours de développement et la politique Newton de référence. Les six
journées corrigées utilisent la logique de calcul de `64e4b77b`.
L'option intermédiaire a été ajoutée au lanceur après la compilation
des deux autres largeurs. Les commandes ci-dessous reconstruisent les
deux variantes scientifiques à partir des sources publiées. Les
empreintes des binaires dépendent de la compilation.

Les journaux contiennent 46 échecs de pivot interceptés dans la LU
creuse, dont trois pour les six journées corrigées. Les deux refus de
fusion du pilote sont des échecs de simulation distincts. Un code de
sortie nul du lanceur n'établit pas à lui seul la couverture de 24 h.

Préparer les deux exemples instrumentés dans une copie jetable comme
pour [convergence58](../convergence58/README.md#reproduire). Depuis
la racine, ajouter la sonde de la conduite 2239 et la reprise à 17 h.

```bash
d=docs/science/validation/transient/c05
e=back/crates/gazflow-io/examples
patch --fuzz=0 --output="$e/fenetre59.rs" "$e/convergence58.rs" < "$d/fenetre59/fenetre.patch"
patch --fuzz=0 --output="$e/classes59.rs" "$e/fenetre59.rs" < "$d/fenetre59/classes.patch"
patch --fuzz=0 --output="$e/sources59.rs" "$e/fenetre59.rs" < "$d/fenetre59/sources.patch"
```

Dans le conteneur backend, monter le corpus sous `/app/back/dat`, les
fichiers d'amorce et de commande sous `/evidence/reference/s2/inputs`.
L'archive des témoins du lot 58 doit contenir les deux journées sous
`stock/temoins`. Les empreintes de ces journées sont contrôlées avant
utilisation. Respecter le [budget CPU](../../../../../testing/cpu-budget.md).

```bash
set -eu
cd /app/back
d=/app/docs/science/validation/transient/c05
out=/evidence
in=$out/reference/s2/inputs
export RAYON_NUM_THREADS=2 OMP_NUM_THREADS=1 GAZFLOW_MAX_THREADS=2 CARGO_BUILD_JOBS=2
export RUSTFLAGS="-C target-cpu=native"
cargo build --locked --release -p gazflow-io --example sources59
cp target/release/examples/sources59 "$out/sources59"
# Les exemples historiques reprennent la sensibilité et les fusions de 6854413b.
# Dans la copie jetable uniquement, restaurer les fichiers avant compilation.
for f in transient/quality/prediction.rs transient/study/coupling.rs quality/batches.rs
do
  src=crates/gazflow-core/src/$f
  git show "6854413b:back/$src" > /tmp/ancien59.rs
  cp /tmp/ancien59.rs "$src"
done
cargo build --locked --release -p gazflow-io --example fenetre59 --example classes59
b=target/release/examples/fenetre59
python3 -B "$d/fenetre59/indicateurs.py" /archive/traces-gazflow-5a9a71d8.tar.gz "$out"
rejouer1590() {
  STOCKAGE=thermal_relaxation PAS_MAX=$1 "$b" --nomination nomination_hot_1590.scn \
    "$in/i1590.json" "$in/i1590-seed.json" "$out/$2.json" - jour-strict "$d/isolement55/1590act.json"
}
SAUVEGARDE=$out/etat17.json rejouer1590 75 jour75
for h in 75 37.5 18.75 9.375
do
  REPRISE=$out/etat17.json rejouer1590 "$h" "tranche$h"
done
INDICATEURS=$out/ind_jour.json PAS_LOCAL=18.75 rejouer1590 75 local75
INDICATEURS=$out/ind_jour.json PAS_LOCAL=9.375 rejouer1590 37.5 local37.5
python3 -B "$d/fenetre59/indicateurs.py" /archive/traces-gazflow-5a9a71d8.tar.gz "$out" --memoire
INDICATEURS=$out/ind_memoire.json PAS_LOCAL=18.75 rejouer1590 75 memoire75
INDICATEURS=$out/ind_memoire.json PAS_LOCAL=9.375 rejouer1590 37.5 memoire37.5
rejouer1590 18.75 uniforme18.75
rejouer1590 9.375 uniforme9.375
b=target/release/examples/classes59
rejouer1590 75 classes75
rejouer1590 37.5 classes37.5
b=$out/sources59
for h in 75 37.5
do
  CLASSES=temoin rejouer1590 "$h" "temoin$h"
  CLASSES=intermediaire rejouer1590 "$h" "milieu$h"
  CLASSES=fines rejouer1590 "$h" "fines$h"
done
python3 -B "$d/fenetre59/relecture59.py" dat "$out" > "$out/rapport.json"
```

La [relecture](relecture59.py) vérifie séparément les paires sur cinq
heures, quatorze heures et la journée entière, puis les comparaisons
de classes. Les sept verdicts figurent dans `under_5_pa`. Une paire
historique incomplète porte la valeur `null`, avec le refus dans `runs`.
Le code de sortie vaut zéro si la dernière comparaison
respecte le seuil et si tous les contrôles de limites et de bilan passent.
Les chronométrages concernent l'intégration et son instrumentation, hors
départ stationnaire et écriture finale. Ce sont des comparaisons de
discrétisations sur une journée construite à partir de GasLib. Il
manque des mesures synchronisées de terrain pour estimer l'erreur
physique sur ce réseau.
