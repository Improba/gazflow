# Restituer un stock de gaz par des rampes aux entrées

Le [pilote de gazflow-study](../../../back/crates/gazflow-study/src/planning/pilotage.rs)
règle les consignes futures d'une étude transitoire. Il cherche la masse de gaz
demandée dans l'ensemble des conduites à l'instant `duration_s`. Le champ
`target_stock_kg` fixe cette masse en kg. Son omission demande de retrouver
le stock initial. La [recette en ligne de commande](../validation/planning/stock59/README.md)
ajoute au réglage un contrôle à pas plus fin.

## Trois écarts différents

Pour une commande $u$, le solveur donne le stock $M_k$ et la masse nette
$Q_k$ entrée pendant le pas accepté $k$, combustible déduit selon le modèle
de station. Le pilote publie trois grandeurs en kg.

| Champ | Définition | Utilisation |
|---|---|---|
| `stock_change_kg` | $M_N-M_0$ | Variation physique de l'inventaire à l'horizon |
| `stock_error_kg` | $F(u)=M_N-M_\star$ | Écart signé à la cible, de valeur absolue strictement inférieure à `stock_tolerance_kg`, au plus 1 kg |
| `max_balance_error_kg` | Plus grand défaut absolu sur les pas, les cumuls du moteur et les cumuls recalculés | Contrôle indépendant de la cible, au plus `balance_tolerance_kg`, plafonnée à $10^{-7}$ kg |

Le [contrôle](../../../back/crates/gazflow-study/src/planning/pilotage/verification.rs)
recalcule à chaque pas $M_k-M_0-\sum_{j=1}^k Q_j$ en sommant les flux avec
compensation d'arrondi. Il conserve aussi le défaut de chaque pas et son
cumul signé dans le maximum. Retrouver la masse demandée ne suffit donc
jamais à établir la conservation. Le calcul du bilan réutilise la quadrature
hydraulique du moteur. Il ne valide ni une mesure terrain ni les bilans
énergétique et par constituant.

## Sensibilités et répartition de la correction

Chaque commande désigne un point existant d'une rampe linéaire de pression
absolue en Pa ou d'injection en kg/s sur un nœud d'entrée. L'instant précédent
de ce profil doit atteindre ou dépasser la date de gel `frozen_until_s`.
Les instants, les états initiaux, le modèle et les autres consignes restent
fixes. La première intégration sert de témoin et doit déjà satisfaire les
limites d'exploitation et de bilan.

À chaque itération, le [calcul de la correction](../../../back/crates/gazflow-study/src/planning/pilotage/correction.rs)
déplace séparément chaque commande $u_i$ dans les deux sens de 0,1 % de sa
plage déclarée $s_i=u_i^{max}-u_i^{min}$. Les bornes de la consigne et
celles du réseau limitent la perturbation. Les deux réponses admissibles
donnent la pente sécante $g_i$ en kg/Pa ou en kg/(kg/s). À une borne ou si
un essai échoue, l'état courant remplace l'essai manquant et la direction
indisponible est bloquée. Une pente nulle ou indisponible fige cette
commande pendant l'itération. Le rapport associe chaque pente aux essais
et garde les refus.

Pour un programme initial $u^0$, des poids $w_i>0$ et un programme courant
$u$, la correction propose un vecteur $v$ en minimisant

$$
\frac12\sum_i w_i\left(\frac{v_i-u_i^0}{s_i}\right)^2
\quad\text{sous}\quad F(u)+\sum_i g_i(v_i-u_i)=0,
\qquad l_i\leq v_i\leq h_i .
$$

Le déplacement est rapporté à la capacité de réglage déclarée. Pour chaque
valeur du multiplicateur $\lambda$, la solution par commande est
$u_i^0+\lambda g_i s_i^2/w_i$, ramenée dans $[l_i,h_i]$. La réponse
linéarisée est croissante au sens large. Une dichotomie sur le multiplicateur
permet la saturation d'une entrée et la redistribution aux autres. Quand
le zéro est inaccessible, le pilote essaie l'extrémité la plus proche.

Le modèle linéaire sert uniquement à préparer l'essai. Le transitoire complet
décide de son admissibilité. Seule une diminution stricte de $|F|$ peut
remplacer le programme courant. En cas d'échec, le pilote divise le
déplacement par deux jusqu'à huit fois. Il peut aussi essayer chaque
entrée isolément si la correction conjointe entière échoue. Il s'arrête dès
l'atteinte de la cible, au premier blocage ou au budget fixé. Avec $n$
commandes, une itération demande au plus $2n$ perturbations, neuf essais
conjoints et $n$ essais individuels. Les rejeux de référence, de confirmation
et de contrôle fin s'ajoutent à ce coût. La recherche est locale. Elle ne
certifie ni optimalité économique, ni impossibilité globale en cas d'échec.

## Limites d'exploitation et commandes figées

Le contrôle porte sur l'état initial et sur **chaque fin de pas acceptée**,
même si l'étude ne publie que des instants choisis. Il compare les pressions
nodales et les injections aux bornes des nœuds. Il vérifie le débit d'entrée
des ouvrages et le débit à chaque point de conduite. Il applique aussi le
plafond de pression de la conduite à tous ses points et la limite de
différentiel des vannes à la valeur absolue de la différence des pressions,
même vanne fermée. Le moteur signale les violations de limites techniques
des régulateurs et d'enveloppe des stations. Ces violations, un clapet ou
un régulateur hors loi, une intégration interrompue ou un événement
conditionnel non résolu écartent l'essai.

Les limites supplémentaires de station portent sur la puissance mécanique
totale aux arbres et, si demandé, le combustible en kg/s. Le pilote utilise
la somme des entraînements ou le point de compression simplifié pour la
puissance. Un modèle simplifié actif ne permet pas de vérifier une limite
de combustible. Un départ par profils fournis permet de reconstituer le
débit d'un nœud à partir des extrémités des conduites qui le desservent.
Si ces données manquent pour un débit borné ou si le réseau comporte une
station ou un régulateur, il faut un départ stationnaire afin de vérifier le
régime initial des organes. Des excursions entre les instants
contrôlés restent possibles.

La date de gel doit appartenir à la grille acceptée, ou valoir zéro.
L'empreinte du passé comprend l'état initial puis les échantillons
sérialisés, les diagnostics et les bilans jusqu'à cette date incluse.
Elle doit être identique à celle du témoin à grille inchangée. Le pilote
sérialise puis relit le programme retenu, le rejoue **depuis l'origine**
et compare l'empreinte de toute la trajectoire et du rapport d'essai.
Le champ `verified` désigne uniquement cette confirmation sur la grille
de réglage. Le contrôle plus fin de la commande locale garde le maillage
effectif et les consignes. Le rapport donne le plus grand pas accepté sur
l'étude et sur la seule partie postérieure au gel (`max_step_after_freeze_s`).
Ces deux mesures permettent de repérer une réduction limitée au passé
déjà exécuté. Un refus à pas plus fin conserve la proposition
pour diagnostic et interdit de conclure à son acceptation sur les deux
grilles.

L'option de compilation `c12-prefix` permet la reprise des sondes et des
corrections dans le [domaine restreint de C12](../../../back/crates/gazflow-core/src/transient/prefix.rs).
Le noyau vérifie notamment trois nœuds et trois liaisons, 180 s de calcul,
un gaz parfait sans transport, six pas fixes de 10 s en TR-BDF2 jusqu'à
60 s, sans reprise Euler ni rejet. Une session locale commence à la
première sonde. Elle est liée aux entrées du calcul et limitée à 16
passages. Les observations des six pas sont réinjectées dans l'ordre.
Une inéligibilité, une interruption ou une empreinte de préfixe différente
désactive la reprise et entraîne un nouvel essai depuis l'origine.
`prefix_reused_steps` et `prefix_fallbacks` permettent de distinguer ces
situations. Le cas de référence à deux conduites ne réutilise aucun état.

## Replanifier une demande

La fonction `replan` prend le programme antérieur et sa copie révisée.
Elle n'autorise que des changements de soutirages futurs à des nœuds de
sortie. Une rampe qui commencerait avant la date de gel est exclue. Les
dates des points, les consignes d'entrée, les événements, la grille et
l'état initial du programme de départ doivent rester identiques. La
fonction rejoue l'ancien programme sous la requête et sur le réseau
fournis, vérifie l'empreinte du passé puis recalcule les sensibilités
autour des consignes antérieures. Un nouveau contrôle sur grille fine
reste nécessaire. Cette procédure ne recale pas l'état sur des mesures et
ne recherche pas de solution à partir d'une trajectoire déjà hors limites
d'exploitation.

## Nature des preuves

Les [tests d'intégration](../../../back/crates/gazflow-study/tests/pilotage.rs)
confrontent les sensibilités et une répartition à saturation à l'intégrale
analytique de rampes sur le [réseau synthétique](../validation/planning/stock59/case.json).
Sur les 120 dernières secondes, augmenter une consigne finale de 1 kg/s
ajoute 60 kg. Pour charger 120 kg de plus que le stock initial avec une
demande finale de 3 kg/s, les entrées doivent finir à 5 kg/s au total.
La pondération 1 et 3 donnerait 3,25 et 1,75 kg/s. Le plafond de 3 kg/s
impose 3 et 2 kg/s, puis 3 et 2,25 kg/s après relèvement de la demande à
3,25 kg/s. Cet exemple vérifie le partage et le bilan de masse.

Le contrôle de station à moteur à gaz compare la puissance à l'expression
isentropique du gaz parfait à rendement fixé et le combustible à la courbe
de l'entraînement. Les autres contrôles relèvent du rejeu interne ou de
l'étude du pas. Ces essais ne mesurent pas la disponibilité industrielle
des sources ni la précision sur un réseau instrumenté.

Dans le conteneur backend, depuis `/app/back`, les commandes suivantes
vérifient le mode courant et la reprise expérimentale.

```bash
cargo test --locked -p gazflow-study --test pilotage --test multi_period_planning
cargo test --locked -p gazflow-study --lib planning::pilotage
cargo test --locked -p gazflow-study --features c12-prefix --test pilotage --test multi_period_planning
```
