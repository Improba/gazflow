# Reconstruction d’énergie par intervalle

E04 reconstitue un décompte sur un périmètre de livraison et une grille UTC d’intervalles demi-ouverts `[début, fin[`. Le modèle demande des volumes incrémentaux ou un débit préalablement intégré sur chaque intervalle. Une mesure de pression, de température ou de compressibilité doit représenter le volume correspondant. Pour des conditions variables, découper les intervalles en sous-périodes adaptées avant de sommer. La correction appliquée à des moyennes indépendantes de débit, pression et température ne garantit pas la même intégrale.

## Bases et équations

Pour un gaz sec avec température absolue `T`, pression absolue `p` et facteur de compressibilité `Z`, la quantité de matière vaut `pV/(ZRT)`. La conservation de cette quantité donne le volume à la référence et l’énergie supérieure de l’intervalle.

```text
V_ref = V_mes (p_mes / p_ref) (T_ref / T_mes) (Z_ref / Z_mes)
E_PCS = V_ref × PCS_ref
```

Les volumes sont en m³, les pressions absolues en Pa, les températures en K, `Z` est sans dimension et `PCS_ref` est en kWh par m³ à la base volumique déclarée. Un volume déjà exprimé à cette base entre directement dans le produit. La température de comptage fixe la base du volume. La température de combustion fixe celle du PCS. Les deux doivent être renseignées séparément. Le mode humide, la pression manométrique, le PCI et le changement de base du PCS sont hors du périmètre de cette méthode. Les conditions de référence suivent les jeux utilisés pour les [PCS du moteur](calorific-iso6976.md).

Les facteurs `Z_mes` et `Z_ref` et le PCS proviennent de séries documentées. Le modèle accepte une substitution explicite avec origine, méthode versionnée et motif. Une sortie D02 ou C04 peut servir de substitution sous forme de série préparée et déclarée par l’appelant. Le calcul du volume n’impose aucune valeur par défaut de `Z` et l’énergie requiert un PCS de référence exploitable. Un PCS représentatif d’une période est le quotient des énergies connues par les volumes associés aux mêmes créneaux, si le volume associé est strictement positif. La composition molaire, le Wobbe et les effets d’humidité demandent leurs propres observables.

## Incertitude et couverture

Chaque grandeur positive peut déclarer une borne d’erreur absolue symétrique dans sa propre unité. Les facteurs strictement positifs le restent sur toute leur plage. Le volume admet une borne basse nulle. Pour des intervalles positifs, les produits combinent leurs extrémités de même sens. Pour un quotient, la borne basse emploie le numérateur bas et le dénominateur haut. La borne haute emploie le numérateur haut et le dénominateur bas. Le cumul additionne les bornes par intervalle, y compris si les erreurs d’étalonnage sont corrélées. Le résultat est une enveloppe sous l’hypothèse que chaque valeur vraie appartient à sa plage déclarée. Une borne de source absente donne une borne de résultat inconnue. La méthode ne convertit aucun écart-type D02 en borne absolue.

Les calculs de reconstruction emploient des rationnels exacts avant affichage. Les décimales sont rendues à 28 chiffres significatifs, avec arrondi vers l’extérieur des bornes. Le PCS pondéré et ses bornes utilisent l’énergie et le volume sur les mêmes créneaux. L’enveloppe du rapport est éventuellement large car le numérateur et le dénominateur se partagent des entrées.

Chaque trou figure sur la grille avec les grandeurs manquantes ou jugées mauvaises. Le volume reste disponible si seules les données de PCS manquent. Un vrai zéro rapporté reste distinct d’un intervalle absent. L’énergie intégrale de la fenêtre exige une couverture complète. Le sous-total des intervalles couverts et leurs durées restent disponibles lorsque le total est indéterminé. La méthode s’applique à des décomptes de validation hors ligne. [Recette E04 et comparaisons](../../testing/comptage-e04.md)
