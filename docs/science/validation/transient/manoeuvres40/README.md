# R03 et R05, autonomie après une pointe de cinq secondes

**Une pointe de 7 kg/s maintenue jusqu'à 6 s est refusée sur les trois
grilles. La ramener à 3 kg/s à 5 s permet de servir les 68 kg demandés
sur 16 s.** Dans les deux cas, le régulateur atteint sa limite de 5 kg/s.
La baisse de demande à la cuve arrive trop tard au régulateur pour
éviter la butée. Il faut quatre secondes à l'onde pour remonter la conduite.

Le [protocole](criteres.md) fixe le scénario, les seuils et une référence
par caractéristiques avant le calcul des trois grilles. Son empreinte
SHA-256 est `1249e87a113b0dbd3716704011436e2ca11869dce272ec76cedf4156430dbec9`.

## Résultats du 21 décembre 2026

| Mailles | Pas (s) | Dernier instant servi à 7 kg/s (s) | Fin du pas refusé (s) | Contact B07 (s) | Butée des deux scénarios (s) | Retour en pression après réduction (s) |
|---:|---:|---:|---:|---:|---:|---:|
| 64 | 0,0625 | 5,5625 | 5,625 | 5,588275 | 5,1875 | 13,75 |
| 128 | 0,03125 | 5,5625 | 5,59375 | 5,566796 | 5,1875 | 13,78125 |
| 256 | 0,015625 | 5,546875 | 5,5625 | 5,555993 | 5,171875 | 13,78125 |

Les trois grilles passent les critères. **Même la borne basse du crochet
est tardive** face à la limite exacte de 5,545177 s. Sur 256 mailles,
le contact B07 accuse un retard de 10,8 ms et la fin du pas refusé
un retard de 17,3 ms. Employer le dernier instant servi par le solveur
comme une garantie d'autonomie conduirait ici à dépasser la limite.
La date de retour en pression, attendue à 13,74992 s, ne s'améliore
pas systématiquement avec le raffinement.

| Mailles | Stock de cuve à 16 s (kg) | Écart maximal de stock aux caractéristiques (kg) | Défaut maximal du bilan global cumulé en reprise (kg) |
|---:|---:|---:|---:|
| 64 | 11 249,2629768 | 0,4387404 | 3,362 × 10⁻¹⁰ |
| 128 | 11 249,2555446 | 0,2361429 | 3,497 × 10⁻¹⁰ |
| 256 | 11 249,2751860 | 0,1246880 | 2,666 × 10⁻⁹ |

L'écart maximal de stock sur la trajectoire après décision de réduction
diminue à chaque raffinement. Il représente 49,9 Pa au plus sur la grille
fine. Le stock à 16 s reste inférieur au départ, comme dans la référence.

## Raccordement et lecture des dates

Le [test Rust](../../../../../back/crates/gazflow-core/tests/manoeuvres40.rs)
couple le réseau transitoire et la cuve B07. À chaque pas il propose
le débit d'entrée de la cuve, simule son stock et résout le réseau
avec la pression finale correspondante. Le débit de sortie mesuré sur
le réseau alimente l'essai suivant. Seule une solution satisfaisant
les deux bilans et la demande peut avancer l'horloge de service.
À 5 s, le calcul conserve l'état complet et essaie les deux décisions
en repartant du même profil dans la conduite.

Le crochet de refus va du dernier pas servi jusqu'à la fin du premier
pas non servi. Dans ce dernier pas B07 donne aussi une date en supposant
constant le débit de raccordement implicite. La cuve est alors au
minimum, avec du gaz encore présent. Cette date intérieure n'est pas
une résolution du réseau sur un pas raccourci. Le crochet discrétisé
ne garantit pas l'encadrement de la solution continue. Les bascules
sont datées au premier état accepté dans le nouveau mode.

## Rejeu et limites

Dans le conteneur de validation, depuis `back`, sous le
[budget de calcul](../../../../testing/cpu-budget.md) du projet, exécuter
`cargo test --locked --profile validation -p gazflow-core --test manoeuvres40 -- --include-ignored --nocapture`.
Le test ordinaire couvre les deux décisions à 64 mailles. Le test étendu
rejoue les trois grilles avec contrôle de la décroissance des erreurs.

Ce banc synthétique sans frottement vérifie un retour d'onde et un
régulateur idéal à action instantanée sur un réseau en série. La cuve
est raccordée par le test aux fonctions publiques du noyau. Aucun nouvel
élément de catalogue ni parcours HTTP n'est livré. La manœuvre correspond
au retour volontaire à la demande de base, sans suivi d'une fermeture
mécanique, d'une loi d'actionneur ou d'une saturation prolongée.
L'essai de 16 s ne valide ni une journée d'exploitation ni un site réel.
