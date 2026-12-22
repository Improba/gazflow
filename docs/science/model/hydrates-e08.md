# E08 · Eau libre et hydrates de méthane

## Équilibre d’un mélange de méthane et de dioxyde de carbone

Le [calcul expérimental à deux types de cages](../validation/hydrates-e08/melanges54/README.md)
emploie la composition de la phase gazeuse à l’équilibre, des fugacités
de Peng-Robinson et une correction de solubilité. Le rapport donne les
équations, les paramètres, les refus et les erreurs par publication.
Sur les 29 mélanges d’Ohgaki à 280,3 K, pour les mêmes pressions pures
mesurées, le biais de mélange diminue de +343 à +68 kPa. Le calcul
direct se dégrade sur deux autres séries. Il reste séparé du diagnostic
de risque. La composition de l’alimentation ne remplace pas celle de la
vapeur en équilibre, et l’équilibre ne fournit pas un temps de formation.

## Domaine du diagnostic

La [confrontation à 48 équilibres CH₄ et CO₂](../validation/hydrates-e08/melanges50/README.md) conserve le refus des mélanges. Sur l’isotherme à 280,3 K, employer les pressions pures mesurées conduit la règle étudiée à surestimer les 29 pressions des mélanges.

[Calcul hors ligne](../../../scripts/hydrates-e08/equilibrium.py) · [Sources, contre-exemples et reproduction](../validation/hydrates-e08/README.md)

Les [mesures de dissociation et de rosée](../validation/hydrates-e08/validation40/README.md)
confirment l’intérêt de séparer les deux calculs. Les 22 nouveaux points
dans le domaine sont compatibles avec l’encadrement de dissociation.
Les deux mesures de rosée restent à plus de 4 K des valeurs du prototype.

Ce diagnostic situe des états locaux par rapport à deux températures distinctes. Le point de rosée sur eau liquide est une donnée d’entrée. La frontière gaz, eau liquide et hydrate vient des mesures archivées par le [NIST, SRD 156](https://www.nist.gov/mml/acmd/trc/clathrate-hydrate-database). Le calcul reste indépendant du solveur de réseau. Il ne modifie ni le bilan de masse ni le bilan d’énergie.

L’[essai de calcul de rosée à partir de la teneur en eau](../validation/hydrates-e08/rosee/README.md)
retrouve des écarts allant jusqu’à 13,523 K sur les 28 points comparés.
Le profil continue donc d’exiger un point de rosée fourni avec son incertitude
à la pression locale.

## Hypothèses et entrées

Le scénario est un refroidissement à pression constante, sans retrait de l’eau condensée. Il suppose un gaz sec constitué exclusivement de méthane et une phase aqueuse sans sel ni inhibiteur. Le mot « sec » désigne ici la base de composition hors eau. Ni gaz naturel multiconstituant, ni H₂, ni CO₂, ni solution saline, ni méthanol ou glycol ne sont couverts.

| Champs JSON | Sens et unité |
|---|---|
| `dry_mole_fractions`, `aqueous_phase` | `{"CH4": 1.0}` sur base sèche et `"pure_water"`. Toute autre composition est hors domaine. |
| `pressure_pa_abs`, `pressure_uncertainty_pa` | Pression absolue locale et demi-largeur d’incertitude, en Pa. |
| `temperature_k`, `temperature_uncertainty_k` | Température locale et demi-largeur d’incertitude, en K. |
| `water_dew_point_k`, `dew_point_uncertainty_k` | Point de rosée sur eau liquide du gaz avant refroidissement et demi-largeur d’incertitude, en K. Cette mesure représente l’humidité. Le calcul n’effectue aucune conversion depuis des ppm, un point de givre ou une humidité relative. |
| `dew_pressure_pa_abs`, `humidity_source` | Pression de la mesure de rosée, identique à la pression locale, et référence non vide de la mesure. L’incertitude fournie sur le point de rosée doit déjà inclure les effets de mesure pertinents. |

Les incertitudes d’entrée doivent être finies et strictement positives. La plage de température et celle de rosée, incertitudes comprises, doivent rester entre 273,49 et 284,01 K. L’intervalle de pression doit rester entre 2,722 et 7,919 MPa absolus. Deux sous-domaines sont écartés à cause de désaccords expérimentaux. Toute intersection avec [3,992 · 4,354] ou [5,994 · 6,434] MPa rend les deux états indéterminés. Les bornes proviennent de l’extraction décrite dans la recette.

## Calcul de la frontière

Sur la première branche croissante résolue de la série 569 de Nixdorf et Oellrich, le calcul interpole linéairement $T$ entre les deux pressions nominales entourant $p$. Cette estimation sert au rapport d’écart. Les décisions utilisent un encadrement plus large, sous l’hypothèse explicite de monotonie de la température d’équilibre avec la pression.

Pour $p \pm u_p$, la borne gauche est le dernier point $i$ dont $p_i+u_{p_i}\le p-u_p$. La borne droite est le premier point $j$ dont $p_j-u_{p_j}\ge p+u_p$. La plage retenue est $H=[T_i-u_{T_i}, T_j+u_{T_j}]$. Aucune extrapolation n’est permise. Les champs d’incertitude des fichiers NIST sont utilisés tels quels. L’encadrement inclut l’espacement des mesures. Il ne constitue pas un intervalle de confiance statistique ou une garantie de validité entre les points.

## Interprétation et refus

Soient $X$ l’intervalle de température locale et $D$ celui de rosée. Dans les comparaisons strictes, chaque extrémité est élargie d’un flottant représentable pour éviter qu’un contact arrondi ne devienne une séparation.

1. Le diagnostic exige que $D$ soit strictement au-dessus de $H$. Sinon l’hypothèse d’une première condensation sur eau liquide avant l’entrée dans le domaine des hydrates n’est pas établie.
2. Si $X$ est strictement sous $D$, `condensation_possible` signale un potentiel de condensation dans le scénario de refroidissement. Si $X$ est strictement au-dessus, `above_dew_point` situe le point par rapport à la rosée. Un recouvrement rend les deux réponses indéterminées.
3. Si $X$ est strictement sous $H$, `possible` signale des conditions compatibles avec la stabilité d’un hydrate sous les hypothèses du scénario. Si $X$ est strictement au-dessus, `above_boundary` indique le côté chaud de la plage de référence. Un recouvrement donne `indeterminate` pour les hydrates, même si la condensation est possible.

Le diagnostic ne détermine ni la quantité d’eau libre, ni la présence effective d’hydrates. Il ignore les apports liquides extérieurs, l’historique thermique, la nucléation, les cinétiques, la capillarité et le transport des phases. Il ne simule ni dépôt, ni obstruction, ni écoulement multiphasique. Les résultats ne fondent aucune décision de conduite.

## Repérage par tronçon

Le [lecteur de profils](../../../scripts/hydrates-e08/pipe_profile.py) applique
le même diagnostic à des états locaux fournis à une date commune. Chaque
conduite du réseau est parcourue depuis son extrémité `from`, indépendamment
du sens instantané du débit. Une maille décrit une valeur représentative
déclarée pour tout son intervalle. Le lecteur ne déduit aucune humidité
des seules pressions. Il n’interpole pas entre deux mesures, ne transporte
pas l’eau et ne cherche pas d’extremum à l’intérieur d’une maille.
Une conduite omise reste visible sur toute sa longueur avec un état inconnu.

La [confrontation à trois essais supplémentaires](../validation/hydrates-e08/inversions/qureshi.md)
renforce le motif d’exclusion près de 4,2 MPa. Elle ne modifie aucun seuil.
