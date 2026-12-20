# R08 · 4 224 nœuds en composantes indépendantes

**Journée refusée à 4 224 nœuds.** Les 24 pas ont été calculés, les
pressions et le stock retrouvent leurs références. Le pire défaut de bilan
sur un pas vaut 1,345 × 10⁻⁸ kg pour une limite de 10⁻⁸ kg. Changer la
précision de résolution rétablit le cumul sans rétablir le critère par pas.
Les deux modes de sortie donnent le même verdict. Au palier précédent,
512 nœuds, les deux modes satisfont les critères sur 24 h.

## Ce que contrôle la réplication

Le [test Rust](../../../../../back/crates/gazflow-core/tests/transient_r08_replication.rs)
assemble **un seul système implicite** à N conduites. Les N − 1 vannes
fermées assurent la connexité de la topologie sans transférer de gaz.
Chaque conduite a ses propres conditions aux limites. Chaque pression
locale doit suivre la même solution quand N croît. La masse totale doit
retrouver à la fois la valeur analytique et N fois la masse d’une conduite
simulée seule. Le [cas initial](../c05/README.md#r08--réplication-de-conduites-indépendantes)
conserve son contrôle dissymétrique sur trois conduites.

Le [protocole](protocole.md) fixe le nouveau profil, les paliers, les
sorties et les seuils avant mesure. Son SHA-256 est
`621ba7066458a30b76b26cc054cdca8c6a114115e8cb52b9e0cc7c10a209be78`.

## Référence avec variation du débit et de la masse volumique

Une conduite horizontale de longueur L = 3 600 m et de section A = 0,25 m²
comprend deux cellules. Le gaz idéal de référence a R = 512 J/(kg·K)
et T = 256 K. Avec h = t/3 600 et u = x/L, le champ exact vaut

```text
p(h,u) = 3 145 728 − 16 384 h − u          Pa absolus
ρ(h,u) = p(h,u) / 131 072                 kg/m³
q(h,u) = 5 + h/4 + (u − 1)/32             kg/s
M(h)   = 900 p(h, ½) / 131 072            kg par conduite
```

Le calcul reçoit le champ initial puis les deux seules rampes de pression
amont et de débit aval. Le déstockage est de 112,5 kg par conduite et par
heure, car q(h,0) − q(h,1) = −1/32 kg/s. La continuité locale
A ∂ρ/∂t + ∂q/∂x = 0 en découle aussi point par point. La chute de 1 Pa
accélère le gaz selon ∂q/∂t = −A ∂p/∂x = 1/14 400 kg/s². Ce cas conserve
l’inertie locale sans convection ni frottement. Ces champs affines
vérifient également les différences finies et les moyennes des deux
cellules en Euler implicite. Plusieurs constantes exactes en base deux
facilitent le contrôle du cumul. Ce choix ne teste pas la sensibilité
à toutes les représentations numériques.

## Mesures du 20 décembre 2026

Le tableau reprend les seize points du protocole à 10⁻¹⁴. Les deux modes
donnent les mêmes maxima absolus et le même stock final pour chaque paire.
Les deux dernières colonnes donnent les maxima absolus sur tous les pas
de l’horizon, y compris les heures sans diagnostic détaillé.

| h | Conduites | Final (s) | Final (Kio) | Horaire (s) | Horaire (Kio) | Pas (kg) | Cumul (kg) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 | 1 | 0,000121 | 5 288 | 0,000114 | 5 468 | 8,015 × 10⁻¹² | 9,621 × 10⁻¹² |
| 2 | 16 | 0,001163 | 5 820 | 0,001177 | 5 900 | 2,728 × 10⁻¹¹ | 5,434 × 10⁻¹¹ |
| 2 | 256 | 0,016337 | 9 096 | 0,013140 | 9 316 | 6,912 × 10⁻¹⁰ | 8,222 × 10⁻¹⁰ |
| 2 | 2 112 | 0,105844 | 35 604 | 0,106601 | 35 620 | 6,403 × 10⁻⁹ | 6,548 × 10⁻⁹ |
| 24 | 1 | 0,000781 | 5 420 | 0,000421 | 5 576 | 6,396 × 10⁻¹¹ | 6,103 × 10⁻¹⁰ |
| 24 | 16 | 0,006949 | 5 912 | 0,006624 | 6 660 | 1,113 × 10⁻⁹ | 9,336 × 10⁻⁹ |
| 24 | 256 | 0,063718 | 9 064 | 0,071394 | 17 740 | 3,260 × 10⁻⁹ | 2,752 × 10⁻⁸ |
| 24 | 2 112 | 0,646409 | 36 528 | 0,757866 | 105 140 | **1,345 × 10⁻⁸** | **1,906 × 10⁻⁷** |

Le [second protocole](precision.md), fixé après le premier refus, conserve
les mêmes seuils. Son SHA-256 est
`b78e4800586f7a8477409abee915503df6c103c0163a6abfe9de804a8cdfeff2`.
Chaque réglage donne 14 acceptations et deux refus. Les six refus
concernent les mêmes 2 112 conduites sur 24 h. Les chiffres ci-dessous
sont les deux reprises de ce palier.

| Tolérance relative | Final (s) | Final (Kio) | Horaire (s) | Horaire (Kio) | Pas (kg) | Cumul (kg) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 10⁻¹⁵ | 0,722435 | 36 540 | 0,756102 | 105 252 | **1,345 × 10⁻⁸** | 9,223 × 10⁻⁸ |
| 5 × 10⁻¹⁶ | 0,757891 | 36 828 | 0,784008 | 105 440 | **1,345 × 10⁻⁸** | 6,618 × 10⁻⁸ |

À 4 224 nœuds sur 24 h, le stock passe de 45 619 192,749 kg à
39 916 792,749 kg. Sur les 48 points, l’écart maximal entre le stock
calculé et N fois le calcul unitaire est nul en double précision.
Les maxima absolus contre la solution analytique sont inférieurs à
7,46 × 10⁻⁹ kg pour le stock, 4,66 × 10⁻¹⁰ Pa pour les pressions,
3,56 × 10⁻¹⁵ kg/m³ pour les masses volumiques et 1,96 × 10⁻¹⁴ kg/s
pour les débits. Le pire défaut de continuité d’une cellule est inférieur
à 1,25 × 10⁻¹⁴ kg/s. Aucun rejet de pas ni aucune réduction.

Le [bilan du moteur](../../../../../back/crates/gazflow-core/src/transient/study.rs)
retranche de la variation de stock la masse nette aux frontières.
L’écart maximal sur cette masse nette atteint 1,3155 × 10⁻⁸ kg au
réglage initial. À 24 h, le débit d’entrée de 10,96875 kg/s a un
espacement binaire de 2⁻⁴⁹ kg/s. Un écart de ce seul ordre, de même
signe sur les 2 112 entrées pendant 3 600 s, représenterait
1,351 × 10⁻⁸ kg. Ce calcul explique la sensibilité du seuil absolu.
Il ne localise pas la cause du défaut entre résolution locale et
sommation des flux. Un diagnostic futur devrait comparer les deux
termes du bilan à partir des flux de chaque composante en précision
étendue.

Ces 4 224 nœuds appartiennent à 2 112 paires indépendantes. Les mesures
ne qualifient ni le couplage des secteurs, ni les mélanges, ni la
faisabilité d’une nomination sur [GasLib-4197](../c05/README.md).

## Reproduction

Dans le conteneur Linux du projet, depuis `/app/back`, limiter Docker à
deux CPU partagés et 6 Gio. Fixer Rayon à deux fils, OpenMP et BLAS à un.
Le corpus externe est inutile. Laisser `R08_CASE` et `R08_PRECISION`
absents de l’environnement avant la première commande. Exécuter chaque
commande séparément pour garder son statut.

```sh
cargo test --locked --release -p gazflow-core --test transient_r08_replication
R08_PRECISION=initial cargo test --locked --release -p gazflow-core \
  --test transient_r08_replication -- --ignored --nocapture
cargo test --locked --release -p gazflow-core \
  --test transient_r08_replication -- --ignored --nocapture
R08_PRECISION=strict cargo test --locked --release -p gazflow-core \
  --test transient_r08_replication -- --ignored --nocapture
```

Les quatre tests ordinaires passent, y compris le nouveau profil court
et un contrôle de refus. Les trois commandes suivantes lancent les
tolérances 10⁻¹⁴, 10⁻¹⁵ puis 5 × 10⁻¹⁶. Chaque recette étendue exige
seize objets JSON préfixés par `R08`, tous avec `pass=true`, et un code
de sortie nul. Sur cette version les trois commandes renvoient le code
101 avec deux objets `pass=false` chacune. Les tableaux proviennent du
rejeu des trois réglages avec le même exécutable Rust 1.88.0 de SHA-256
`f12a70385f1ee8a0df2a5eddc347ebbe4e6516a232b1acd925bd39b7b506e37d`.

Chaque objet décrit un processus neuf.
Le pic `VmHWM` en Kio inclut le calcul de référence unitaire préalable
et les allocations du banc. Le temps écoulé inclut la construction du
réseau, la validation, la résolution et les contrôles horaires.
Il exclut la référence unitaire, la compilation et le démarrage du
processus. Un passage unique sur poste partagé ne permet pas de déduire
un gain de vitesse.

Dans les deux modes le banc examine l’état à toutes les heures.
En mode final, seule la dernière heure comporte les diagnostics détaillés
et reste dans la série. En mode horaire, toutes les heures comportent ces
diagnostics et restent dans la série. Les vérifications couvrent les deux
nœuds, les trois points de conduite, les débits nuls des liaisons et les
bilans, même hors des sorties conservées.

Le [diagnostic des arrondis](echelles.md) examine les sommes et la
normalisation des inconnues. Aucun des deux essais ne rétablit le bilan
sur le grand réseau. Les seuils de la recette restent inchangés.
