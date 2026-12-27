# Calcul et validation du 27 décembre 2026

Ce lot reprend les limites du [26 décembre](calcul-validation-26.md). Les essais
utilisent les mêmes critères que les témoins. Les nominations de GasLib sont
publiques. Les manœuvres, les conditions de sol et la demande horaire sont
construites. Ces essais ne mesurent aucun écart à des observations de terrain.

## Bilan

| Chantier | Preuve obtenue | Limite restante |
|---|---|---|
| [Pression de poche et raffinement](../science/validation/transient/c05/convergence58/README.md) | Les quatre séries respectent les deux critères et la poche ne présente plus de remontée à débit nul. | Le maximum de la dernière paire sur 1590 en relaxation atteint encore 20,731 Pa. |
| [Transport](../science/model/transport58.md) | Les quatre témoins à 300 s terminent en 279,90 à 296,52 s. | La compilation native et la charge du poste interviennent dans la mesure. |
| [Restitution](../science/validation/transient/c05/stock58/README.md) | Les quatre réglages à 300 s restituent le stock à moins de 25 g, avec préfixes inchangés. | Les programmes initiaux échouent à ce critère et le réglage ne couvre pas les autres grilles. |
| [C4](../science/validation/transient/b13/README.md#reprise-des-bascules-le-27-décembre-2026) | Les quatre variantes respectent le budget de quatre rejets. | L'écart de datation observé atteint 60,84 s. |
| [Newton](../science/model/newton58.md) | Le noyau expose la politique de prédiction et garde le repli de référence. | Le gain de cette option concerne le domaine hydraulique testé. |
| [Thermique](../science/model/radial58.md) | Le réseau conserve et restitue les profils multicouches et vérifie les bilans. | Le démarrage adaptatif en écoulement reste refusé sur le contre-exemple et la qualification terrain reste ouverte. |

## Ordre et critères de décision

1. **Régulation et pas de temps.** Distinguer la pression de départ d'un
   étage de l'amorce de Newton après correction du gaz. Reproduire sur une
   poche sans stockage les deux côtés du seuil et l'égalité à débit nul.
   Relever pressions et débits de part et d'autre des régulateurs sur le
   pilote 2476. Revoir la décision d'isoler une zone uniquement lorsque les
   équations complètes restent satisfaites.
2. **Coût du transport.** Profiler le premier intervalle horaire, conserver
   les fronts et les bilans par constituant. Exploiter l'ordre des liaisons
   sans stockage quand il existe. Comparer à un mélange prédéterminé et
   garder la résolution générale sur recyclage. Relever durée, mémoire,
   rejets et parcelles. Les mesures d'un profil instrumenté servent au
   diagnostic. Le délai s'évalue sur la journée entière sans ces sondes.
3. **Raffinement à commandes fixes.** Rejouer 2476 et 1590 en isotherme et
   relaxation à 300, 150, 75 et 37,5 s. Contrôler 86 400 s, limites et bilan
   de chaque pas à 10⁻⁷ kg. Comparer aux heures communes les quatre grilles.
   Exiger la décroissance stricte du maximum sur tous les nœuds, y compris
   les nœuds figés, et de la moyenne quadratique sur les nœuds mobiles.
4. **Restitution à 300 s.** Fixer les commandes jusqu'à 23 h et modifier
   uniquement la dernière pression de la source 11. Rejouer chaque essai
   depuis le départ du témoin avec le même exécutable. Vérifier tout le
   préfixe, les bornes initiales, les bilans et un écart de stock final
   strictement inférieur à 1 kg. Mesurer séparément le délai de 300 s.
   Conserver les échecs et les consignes. Aucune de ces commandes ajustées
   n'entre dans l'étude à commandes fixes.
5. **C4 et C5.** Vérifier les deux estimateurs sous les deux lois sur C4,
   puis la rampe C5. Conserver le plafond de quatre rejets, contrôler les
   changements de mode, la couverture de l'estimation, les étages et les
   trajectoires sur pas et maillages distincts.
6. **Newton.** Rendre le choix explicite dans la bibliothèque. Vérifier la
   compatibilité des facteurs, les cas exclus et la remise à zéro. Comparer
   les séries avec la référence sans instrumentation. Les paires D14 sur
   poste partagé ont valeur exploratoire.
7. **Sol multicouche.** Coupler le profil radial fixe aux parcelles mobiles
   avec un échange commun. Vérifier l'énergie du gaz et des couches, les
   deux sens d'écoulement, les matériaux et conditions initiales, l'erreur
   locale et la reprise. Séparer cas analytique, bilan interne et essai de
   réseau avec compression et mélange.

## Exécution et publication

Le [budget CPU](../testing/cpu-budget.md) limite la campagne à deux parts de
deux CPU, deux fils Rayon par part et un fil pour les bibliothèques natives.
Les tests compilés utilisent Docker. Les traces volumineuses restent hors
du dépôt. Les rapports portent les empreintes des données et de l'exécutable.
La [matrice](../science/validation/README.md) et les
[limites](../science/limitations.md) distinguent couverture et qualification.
