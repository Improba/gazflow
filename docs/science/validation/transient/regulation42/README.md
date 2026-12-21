# R03 et R05, commande par la pression de cuve

Le [contrôle continu du premier contact](../regulation46/README.md)
encadre désormais les retards de la grille et de la référence historique
ci-dessous pour chaque pointe maintenue. Il conserve les deux refus.

**La réduction à 3 kg/s permet de livrer les 68 kg demandés dans
l'essai A et les 66 kg dans l'essai réservé B. Maintenir la pointe
est refusé dans les deux cas.** L'ouverture de la vanne ne compense
pas immédiatement le soutirage. L'onde met quatre secondes à rejoindre
la cuve.

Les six calculs du 21 décembre 2026 respectent les
[critères numériques](criteres.md). Pourtant, dans chacun des six
cas de maintien, le dernier instant intégralement servi sur la grille
dépasse déjà la date de contact estimée par les caractéristiques.
Il serait donc trop tard pour s'en servir comme échéance de décision.

## Essai A, course de deux secondes

La demande passe de 7 à 3 kg/s à 5 s. Le facteur de Darcy vaut 0,020.
Sur 256 mailles, la commande d'ouverture part à 1,515625 s et la
pleine ouverture est atteinte à 3,515625 s. Le retour à 60 % commence
à 7,546875 s et s'achève à 9,546875 s. La réflexion inverse ensuite
le débit au raccordement de la cuve, jusqu'à −0,779 kg/s sur cette grille.
**La vanne s'ouvre une deuxième fois.** Le mouvement commence à
13,859375 s et s'achève à 15,859375 s. Dans les équations continues,
l'onde associée ne peut atteindre la cuve avant la fin de l'essai.

Dans la référence à 2 048 cellules, les trois ordres partent à
1,498047 s, 7,535156 s et 13,849609 s. La marge au-dessus du minimum
à la fin de l'essai est de 0,998 kg dans la référence, contre 1,284 kg
sur le calcul à 256 mailles. Ce résultat ne garantit aucun service
au-delà des seize secondes simulées.

| Mailles | Pas refusé si maintien (s) | Contact B07 (s) | Minimum en reprise (kg) | Fin en reprise (kg) | Défaut cumulé maximal en reprise (kg) |
|---:|---:|---:|---:|---:|---:|
| 64 | 5,5 à 5,5625 | 5,554791 | 11 238,527 | 11 240,023 | 2,692 × 10⁻¹⁰ |
| 128 | 5,46875 à 5,5 | 5,470749 | 11 238,496 | 11 239,536 | 4,729 × 10⁻¹⁰ |
| 256 | 5,421875 à 5,4375 | 5,436353 | 11 238,484 | 11 239,284 | 3,838 × 10⁻⁹ |

Le premier contact de référence est à 5,412435 s. Même le début du
pas refusé sur la grille fine est tardif de 9,44 ms.

## Essai réservé B, course de quatre secondes

B a été exécuté après le contrôle de A, avec les mêmes plafonds d'erreur.
Le facteur de Darcy passe à 0,030. La demande passe de 7,5 à 3 kg/s à 4 s,
pendant la première ouverture. Sur 256 mailles, la vanne part à 1,3125 s
et arrive à 100 % à 5,3125 s. L'état de reprise doit donc conserver
la position intermédiaire. Le rappel commence à 7,609375 s et s'achève
à 11,609375 s. Le débit vers la cuve reste positif, avec un minimum
de 1,280 kg/s. La deuxième ouverture commence à 15,421875 s et
reste en cours à la fin de l'essai. Les trois ordres de référence
partent à 1,300781 s, 7,601563 s et 15,386719 s.

| Mailles | Pas refusé si maintien (s) | Contact B07 (s) | Minimum en reprise (kg) | Fin en reprise (kg) | Défaut cumulé maximal en reprise (kg) |
|---:|---:|---:|---:|---:|---:|
| 64 | 4,3125 à 4,375 | 4,339432 | 11 238,565 | 11 244,432 | 9,641 × 10⁻¹⁰ |
| 128 | 4,3125 à 4,34375 | 4,324185 | 11 238,540 | 11 244,242 | 3,274 × 10⁻¹⁰ |
| 256 | 4,3125 à 4,328125 | 4,316661 | 11 238,528 | 11 244,096 | 2,401 × 10⁻⁹ |

Le premier contact de référence est à 4,310188 s. Les trois grilles
servent encore la pointe 2,31 ms après cette date. À 256 mailles,
il manque 0,01849 kg sur le pas refusé. Cette masse concerne uniquement
ce pas, dont la durée change avec la grille.

## Écarts absolus maximaux à la référence fine

Les trois premières grandeurs portent sur toute la trajectoire avec
réduction. Les dates comprennent tous les ordres, les fins de course
et le contact sur la branche de maintien.

| Essai | Calcul | Cuve (kg) | Débit de raccordement (kg/s) | Pression après vanne (Pa) | Dates (s) |
|---|---|---:|---:|---:|---:|
| A | Caractéristiques 1 024 | 0,00462 | 0,00467 | 6,35 | 0,00195 |
| A | Euler 64 | 1,02528 | 0,64947 | 1 118,63 | 0,14236 |
| A | Euler 128 | 0,53807 | 0,47153 | 726,09 | 0,05831 |
| A | Euler 256 | 0,28594 | 0,31684 | 460,05 | 0,02392 |
| B | Caractéristiques 1 024 | 0,01031 | 0,00667 | 14,41 | 0,00391 |
| B | Euler 64 | 0,48705 | 0,48622 | 980,86 | 0,17578 |
| B | Euler 128 | 0,29690 | 0,37829 | 729,08 | 0,08203 |
| B | Euler 256 | 0,15079 | 0,27482 | 529,49 | 0,03516 |

Le passage de 1 024 à 2 048 cellules déplace le contact de 5,413783 s
à 5,412435 s pour A et de 4,311269 s à 4,310188 s pour B. Les deux
références placent donc le premier contact avant le début des six pas
refusés. Cet accord ne borne pas l'erreur sur la solution continue.

## Calcul et vérifications

Le [protocole](criteres.md) a été fixé avant les calculs des deux
scénarios. Son empreinte SHA-256 est
`65581c6066ca720362f6975b740ba54de61537c29f2569b75d93955e49f269e1`.
Le [banc Rust](../../../../../back/crates/gazflow-core/tests/regulation42.rs)
utilise la vanne Cv, le réseau transitoire et la cuve B07 du noyau.
La commande à deux seuils et le raccordement des modèles appartiennent
au banc. Une course correspond ici au trajet de 60 % à 100 % ou au
trajet inverse. La mesure de pression est transmise sans retard.
Les deux seuils correspondent à 11 245 et 11 247 kg.

Un pas sans pointe contrôle d'abord l'équilibre avec frottement.
À chaque pas de service, la consigne de position est calculée une fois.
Le banc itère sur le débit de raccordement de la cuve et sur sa pression
finale avec le même Cv. Le passage d'une conduite vers la cuve est une
injection. En sens inverse, le retour vers la conduite s'ajoute à la
demande sur le port de soutirage, puis est déduit de la masse livrée.
La comparaison du gain des deux stocks avec l'apport de la source
moins la livraison élimine cet échange interne.

À la date de décision, l'essai de maintien de pointe progresse sur une
copie du dernier état complet. Un pas refusé ne modifie ni le service
crédité ni le stock ni la position. La date de contact B07 suppose
constant le débit de raccordement trouvé sur le pas. Le crochet de
refus décrit la grille essayée, sans garantie d'encadrer la solution
continue. Le retour à 3 kg/s repart de l'état de décision sur un
solveur neuf, sans réutiliser les facteurs de la branche refusée.

## Référence

Le calcul par caractéristiques emploie les mêmes équations physiques.
Il calcule la commande en nombres de pas de course depuis la masse de
cuve. Il n'appelle ni le solveur de réseau, ni la vanne, ni B07.
Soit Z = c/A = 1 600 Pa/(kg/s). Les deux invariants q ± p/Z sont
transportés sur une cellule avec le terme de Darcy du point de départ.
Pour un invariant reçu w⁻ en tête, la pression après vanne vaut
Z (5 u − w⁻). À l'autre extrémité, le débit vaut w⁺ − M/4.
Le bilan implicite de cuve donne directement
M suivant = [M précédent + Δt (w⁺ − demande)] / (1 + Δt/4).
L'interpolation entre deux masses donne la date de contact de référence.

## Rejeu et portée

Dans le conteneur de validation depuis `back`, sous le
[budget du projet](../../../../testing/cpu-budget.md), exécuter
`cargo test --locked --profile validation -p gazflow-core --test regulation42 -- --include-ignored --nocapture --test-threads=1`.
L'essai ordinaire utilise A sur 64 cellules avec une référence réduite
à 512 cellules. La campagne étendue emploie les deux références et les
trois grilles du protocole.

Ce banc synthétique de seize secondes ne qualifie ni l'actionneur d'un
site ni une loi de frottement variable. Le Cv varie linéairement avec
la position et le débit reste critique. Les effets thermiques, la
dynamique du capteur et les délais de communication sont absents.
Il n'ajoute aucune commande au service HTTP ni à l'interface.
