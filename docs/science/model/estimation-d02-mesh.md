# D02 · Estimation hors ligne dans un réseau à une maille

Le module `gazflow_study::state_estimation::mesh` étend la [reconstruction en conduite unique](12-offline-estimation.md). Il utilise un `Network` de GazFlow, une configuration `MeshModel` figée, des `EstimationOptions` et les observations déjà reçues dans le [rejeu D01](../../testing/replay-d01.md). La [recette R12](../../testing/estimation-d02-mesh.md) masque deux pressions et tous les débits de conduite.

## Domaine et observabilité

Le réseau actif est horizontal, connexe, constitué de conduites passives, avec une seule maille indépendante ou sans maille. Chaque conduite reçoit un coefficient connu strictement positif `K` en Pa²/(kg/s)². Les diamètres et longueurs décrivent la topologie d’essai, le module ne déduit pas `K` de la géométrie. Le statut des conduites reste fixe sur tout le rejeu, fenêtre historique incluse. Une modification de topologie impose de séparer les périodes et de recommencer l’historique.

Pour chaque nœud, on déclare exactement un rôle d’injection externe. Le nœud de référence équilibre le réseau. Aux autres nœuds, l’injection est soit nulle par construction, soit mesurée en kg/s, positive si le gaz entre. Les instruments de pression absolue constituent un registre distinct. Le module vérifie la position déclarée par chaque capteur et son unité canonique. Les nœuds de mélange sans soutirage doivent être explicitement identifiés. Une injection inconnue ne devient jamais un zéro implicite.

La conservation fixe les débits d’un arbre. Sur une maille, elle laisse libre une circulation, fixée par la loi de perte. La pression au carré reste alors définie à une constante additive près. Une mesure de pression absolue ponctuelle suffit à l’identifier dans le modèle exact. La méthode temporelle peut extrapoler cette constante via la pression de référence si le dernier ancrage est assez récent. Cette extrapolation est signalée. Une mesure d’injection manquante bloque les deux méthodes, même si d’autres méthodes inverses pourraient exploiter une redondance de pressions. Le module n’infère aucune injection manquante.

Une conduite hors service est retirée avant la construction de l’arbre. Si un îlot est séparé du nœud de référence, la construction échoue en citant un nœud de l’îlot. Le module refuse aussi une seconde maille indépendante ou des ouvrages actifs. Ces restrictions délimitent la méthode et ne constituent pas une analyse générale du rang d’un réseau instrumenté.

## Calcul des débits et des pressions

Pour une conduite orientée de `i` vers `j`, la loi est `p_i² − p_j² = K q |q|`. À chaque nœud, la somme des débits sortants moins les débits entrants égale l’injection externe. Les pressions sont absolues en Pa. Les débits signés suivent les orientations du réseau.

1. Un parcours en largeur depuis la référence donne un arbre couvrant. Le calcul remonte les injections des feuilles jusqu’à la racine pour obtenir un débit particulier `q₀`, en fixant à zéro le débit de l’éventuelle conduite hors arbre.
2. Sur la maille, le vecteur `c` contient les signes de parcours et vaut zéro sur les branches. Tout débit satisfaisant le bilan s’écrit `q = q₀ + x c`. La somme `Σ cᵢ Kᵢ qᵢ |qᵢ|` est strictement croissante en `x` car chaque terme de la maille l’est. Elle change de signe entre les bornes opposées de module `max |q₀ᵢ|` sur cette maille. Une dichotomie de 64 itérations au maximum donne la circulation.
3. En suivant l’arbre, on calcule `Δ_i = p_ref² − p_i²`. Chaque sonde utilisable fournit une estimation de référence `sqrt(p_mes² + Δ_i)`. La pression de référence est ajustée par la fonction de Huber du module D02, puis éventuellement par sa régression linéaire locale causale. Les pressions reconstruites valent `sqrt(p_ref² − Δ_i)`.
4. Le résultat fournit le débit d’équilibrage, les pressions aux nœuds, les débits des seules conduites actives et les résidus maximaux des bilans nodaux et des lois de conduite. Les seuils de la recette contrôlent ces résidus sur le banc. Une pression reconstruite non positive ou non finie entraîne un refus de l’état entier.

## Qualité et incertitude

Le rejeu applique les révisions selon leur date de réception. La fenêtre ne prend que des dates où une pression et toutes les injections mesurées coexistent. Les valeurs mauvaises, manquantes ou agrégées sont exclues. Une pression d’incertitude nulle est également exclue. Les sondes suspectes reçoivent un écart-type triplé. La liste `excluded_sensors` porte sur l’instant courant. L’âge porte sur le dernier ancrage effectivement calculable.

Pour chaque injection mesurée, deux résolutions avec perturbations opposées d’un écart-type donnent les variations de débit et de perte de pression au carré. On additionne les plus grandes amplitudes par capteur. Pour une transformation `p' = sqrt(p² ± Δ)`, l’échelle propagée vaut `(p σ_p + σ_Δ/2)/p'`. La référence robuste utilise les réglages D02, Huber à 1,5 et discordance à quatre écarts-types combinés. Une discordance élargit l’intervalle et reste visible pour toute fenêtre qui l’utilise. L’âge ajoute une échelle linéaire réglable.

Ces sensibilités locales et les demi-largeurs nominales de 1,96 fois l’échelle ne sont ni des bornes rigoureuses ni une covariance calibrée. Les incertitudes sur les coefficients, le modèle et la topologie ne sont pas estimées. Les offsets sont supposés corrigés avant le rejeu si une calibration indépendante existe. La recette laisse le biais injecté sans correction pour observer le comportement robuste. Aucune calibration des conduites ou des capteurs n’est apprise pendant cette estimation.

Le calcul ne modélise ni variations de stock, ni dynamique thermique ou de qualité, ni consignes de stations. Les bornes d’exploitation des équipements ne sont pas évaluées. La preuve se limite à l’étude synthétique hors ligne.
