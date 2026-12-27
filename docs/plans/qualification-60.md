# Lot 60, réduction des coûts et contrôle des écarts

Les quatre axes sont évalués séparément. Un essai complémentaire combine
le raffinement des parcelles et la consigne retenue par le pilote de stock.
Les essais conservent les contre-exemples des lots précédents et respectent
les [budgets de calcul](../testing/cpu-budget.md). Les données publiques
servent à comparer des simulations. Il manque des mesures synchronisées
de terrain pour évaluer la précision physique sur ces réseaux.

| Axe | Implantation et critère de décision |
| --- | --- |
| Transport | Enregistrer le raffinement par conduite dans la reprise. Choisir la zone sur le couple historique à 75 s, puis figer cette sélection. Sur 1590 en relaxation, comparer les 100 728 pressions horaires à celles des classes fines, séparément à 75 et 37,5 s. Viser moins de 5 Pa sur chaque paire et contrôler séparément l'écart temporel. Suivre le nombre de parcelles, les bilans et la durée. |
| Stock | Partager la correction du pilote avec un adaptateur de simulations externes. Sur la même nomination, classes uniformes 0,001, ne modifier que la pression finale de source_11, après 23 h. Viser 0,05 kg à 75 s en quatre itérations au plus. Confirmer à froid et exiger moins de 1 kg à 37,5 s à consigne inchangée. Contrôler toutes les limites et le bilan à chaque pas (10⁻⁷ kg). |
| Newton | Sélectionner Auto par défaut avec repli en référence hors du domaine établi. Vérifier les décisions et l'identité des sorties. Mesurer par paires sur D14, en distinguant accélération et bruit de mesure. |
| Thermique | Mutualiser les coefficients radiaux, observer sans conserver tous les états, comparer le contrôleur amorti au témoin à 20 s. Garder les tolérances, la grille spatiale et le suivi acoustique du démarrage. Mesurer les rejets, le nombre d'étages, le coût et les écarts physiques. |

Les [recettes](../science/validation/transient/c05/pilotage60/README.md)
précisent les entrées, les contrôles de relecture et les limites des essais
sur GasLib-4197. Les autres résultats sont consignés dans les fiches
[Newton](../science/model/newton60.md) et [thermique](../science/model/demarrage60.md).

## Résultats

Les quatre changements sont implémentés. Le raffinement sur six heures
de transit échoue à 5,190 Pa. L'extension à 24 h passe les trois
comparaisons. Le pilote de restitution atteint la cible en deux corrections
et le rejeu à pas fin, avec le même moteur et sans recalage, donne un
déficit de 0,760 kg à classes uniformes.

Le [contrôle croisé](../science/validation/transient/c05/pilotage60/README.md#contrôle-croisé-sans-nouvelle-correction)
reprend la consigne obtenue et affine 120 conduites. Les déficits valent
0,0418 kg à 75 s et 0,8094 kg à 37,5 s. L’écart maximal entre les deux
grilles atteint 3,793 Pa sur 100 728 comparaisons horaires. L’écart aux
classes uniformes plus grossières atteint encore 10,844 Pa.

Les 80 paires Newton reproduisent les trajectoires. Le départ thermique
amorti réduit les rejets de 311 à 137. Les cibles de durée sur D14 et
GasLib-4197 restent ouvertes. La [matrice](../science/validation/README.md#qualification-du-lot-60)
distingue ces observations des validations sur mesures.
