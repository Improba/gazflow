# E02 · Suivi cinématique d’un racleur

[Étude Rust](../../../back/crates/gazflow-study/src/pig_tracking.rs) · [Recette R17 et données publiques](../../testing/pig-tracking-e02.md)

Ce calcul hors ligne décrit un point matériel sur les conduites physiques d’un `Network` validé. La vitesse du racleur est fournie en entrée. La géométrie, l’identité et les extrémités des ouvrages sont lues dans le réseau. L’étude ne modifie aucun état hydraulique. Elle ne calcule ni poussée, ni glissement, ni pertes de pression, ni arrêt mécanique. Une vitesse nulle traduit une pause prescrite. Une inversion du débit de gaz, à elle seule, ne détermine pas une inversion du racleur.

## Grandeurs et équations

L’origine des temps est le lancement. Chaque palier donne une échéance `until_s` en secondes et une vitesse signée `speed_m_s` en m/s, constante depuis l’échéance précédente. Les dates croissent strictement. Le premier mouvement va du nœud de lancement vers l’intérieur de la conduite choisie. Une vitesse positive poursuit le trajet dans son sens initial. Un changement de signe entre deux vitesses non nulles inverse le sens physique sur la conduite courante, même après une pause.

Pour une conduite de longueur $L$ en mètres, $x$ est l’abscisse depuis l’extrémité `from`. Soit $d=+1$ vers `to` et $d=-1$ vers `from`. Pour une vitesse prescrite non nulle $v$, le temps jusqu’au prochain nœud est

$$
\tau = \begin{cases}
(L-x)/|v| & d=+1,\\
x/|v| & d=-1.
\end{cases}
$$

Le calcul avance de $h=\min(\tau,t_{\mathrm{fin}}-t)$, avec $x'=x+d|v|h$ et $D'=D+|v|h$. La distance cumulée $D$ inclut les retours. Au passage d’un nœud, le calcul fixe l’abscisse à 0 ou $L$ et cumule la distance restante. Le temps inutilisé du palier est reporté sur la conduite suivante. Les paliers nuls conservent $x$ et $D$. Une progression non représentable en double précision est refusée.

La trace conserve le départ, les passages de nœuds, les fins de palier et le dernier point connu. À un nœud, la position porte l’identifiant de la conduite d’arrivée. La conduite suivante reçoit son abscisse selon son orientation déclarée, indépendamment de celle de l’ouvrage précédent. Une arrivée à la réception demandée termine le calcul, même au milieu d’un palier.

## Décisions et observabilité

- Le nœud et la conduite de lancement sont fournis. Le nœud de réception doit être distinct. Son nom ne sélectionne aucun chemin.
- Le passage à l’ouvrage suivant est examiné uniquement si le mouvement se poursuit au-delà du nœud. Un arrêt exactement au nœud puis une inversion permettent de repartir dans la conduite d’arrivée.
- S’il ne reste qu’un ouvrage après exclusion de la conduite d’arrivée, le calcul le suit uniquement s’il s’agit d’une conduite physique. Tout autre ouvrage, y compris un raccord court ou une vanne, termine le suivi avec `unsupported`. Une extrémité sans suite donne `dead_end`.
- Si plusieurs ouvrages sont possibles, le suivi exige une observation indiquant le nœud, la conduite d’arrivée et la conduite de départ à l’instant exact du départ. Les deux conduites doivent être distinctes et incidentes au nœud. Sans cette information, `ambiguous` restitue les candidats dans l’ordre des identifiants, y compris les équipements dont le franchissement serait hors domaine.
- L’horodatage est comparé à la valeur de calcul en secondes, sans interpolation, ni tolérance instrumentale, ni décalage d’horloge. Les observations sont strictement ordonnées et comprises dans l’horizon. Une observation décalée, future ou correspondant à un autre sens ne lève pas l’ambiguïté. Un retour à la même bifurcation exige un nouveau témoin. `used_observations` recense les indices de routage utilisés, à partir de zéro. Les autres observations ne valident pas la trajectoire.
- Le suivi s’arrête avec `cycle` avant un nouveau parcours de la même conduite dans le même sens en l’absence d’inversion. Le calcul ne suppose aucun nombre de tours. `horizon` signifie que la vitesse n’est plus renseignée. Seul `received` identifie une arrivée cinématique à la réception.

La liste des ouvrages adjacents ne tient compte ni des positions de vannes, ni des contraintes de diamètre, ni des rayons de courbure. L’unicité d’un chemin dans le graphe ne certifie pas sa franchissabilité. Pour comparer à une opération observée, il faudrait au minimum une abscisse curviligne étalonnée, des capteurs de passage synchronisés, une vitesse indépendante et la preuve du parcours. Les mesures réelles bruitées ou retardées nécessitent un modèle d’incertitude distinct.
