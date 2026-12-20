# Suivi du front de fermeture dans une maille

**Résultat expérimental.** Les seize trajectoires du [protocole décalé](../protocole.md) et les contrôles numériques des [six cas R03](../../r03-web/README.md) satisfont les seuils existants. La première paire de la série A sans frottement donne des rapports d'erreur de 0,415 en pression et 0,414 en débit. Le [premier essai](../README.md) reste refusé avec 0,762 et 0,728. Cette expérience porte sur une autre méthode numérique que TR-BDF2 avec reprises Euler. La [recette web de la méthode intégrée](commande.md#vérifier-linterface-et-les-six-exports) est vérifiée séparément. Les six cas R03 enfreignent toujours la borne physique aval.

## Reproduction et contrôle

Depuis ce dossier, avec Python 3.10 ou plus récent et les dossiers voisins du dépôt, exécuter

```sh
python3 -B -m unittest -v test_suivi
python3 -B mesurer.py
```

[mesurer.py](mesurer.py) charge le [banc décalé historique](../experiment.py) avec le module [transport.py](transport.py) de ce dossier. Le programme contrôle l'identité de la classe testée. Il réutilise le contrat, les deux références et les critères de raffinement de R03. Le [rapport JSON](mesures.json) contient les maxima, les dates et les refus éventuels. Code 0 si tous les contrôles passent. Une divergence décalée donne le code 1. Une anomalie de données ou de contrôle R03 interrompt l'exécution avec diagnostic. Aucune archive de navigation ni dépendance tierce.

Pour contrôler un portage, appeler `mesurer.screen(solver=calcul)`. La fonction `calcul(config, n, dt, threshold)` renvoie la date d'action ou `None` et la liste chronologique des valeurs de `transport.Step`. Les débits instantanés sont en kg/s et les flux intégrés en kg. Les états des deux préfixes sont comparés par valeur. Le solveur calcule la commande depuis sa propre pression aval. Les références ne servent qu'à l'évaluation.

## Discrétisation

On conserve les mailles, les pas, les intégrales aux faces, le frottement et la reconstruction minmod du [prototype initial](../README.md). Deux modifications interviennent.

1. Lors de la fermeture effective, placer un marqueur à l'entrée. Le transporter de cΔt/Δx en unités de maille à chaque pas sur le trajet déplié de longueur 2N. La première moitié suit R vers l'aval, la seconde suit L vers l'amont. Aux parois la famille réfléchie donne la valeur voisine extérieure. Le marqueur ne porte ni amplitude ni état de référence.
2. Lire les deux traces à la limite temporelle gauche. À égalité exacte avec une face ou une coupe, R prend la valeur spatiale droite et L la valeur spatiale gauche. Au pas qui détecte un franchissement on publie l'état ouvert. L'action vaut pour le transport suivant.

Dans la cellule traversée, soient m la moyenne de l'invariant, a et b ses moyennes voisines, w la fraction de largeur à gauche du marqueur. Si 0 < w < 1 et m est strictement entre a et b, reconstruire deux plateaux

    J = signe(b − a) min(|m − a|/(1 − w), |b − m|/w)
    gauche = m − (1 − w) J
    droite = m + w J

Leur moyenne pondérée vaut exactement m et leurs valeurs restent entre les voisines. Un saut séparant deux régions constantes est reproduit exactement si seules les moyennes de cette cellule et de ses voisines sont sollicitées. Dans les autres cellules, aux extrema et sur une face entière, on garde la reconstruction initiale. Les intégrales aux faces sont scindées à la coupe. Aucun nouveau pas de temps, aucune nouvelle maille. Chaque face partage un seul flux de masse intégré.

## Observations

Le tableau donne le maximum des erreurs moyennes spatiales de pression à 8, 12 et 16 s, en Pa. Les deux premières lignes comparent à la projection acoustique exacte. Les deux dernières comparent à la grille double, indisponible au-delà de 256 mailles.

| Série | 32 | 64 | 128 | 256 |
| --- | ---: | ---: | ---: | ---: |
| A sans frottement | 4,702 | 1,950 | 0,815 | 0,336 |
| B sans frottement | 4,623 | 1,907 | 0,783 | 0,326 |
| A avec frottement | 3,397 | 1,361 | 0,567 | n.d. |
| B avec frottement | 3,346 | 1,342 | 0,545 | n.d. |

* Le plus grand rapport, pression et débit confondus, vaut 0,41964 pour une limite de 1/√2. Le défaut relatif de masse par pas reste sous 2,42 × 10⁻¹⁶. Les essais de décroissance turbulente isolée restent satisfaits. Avec frottement, l'autoconvergence du champ ne décèle pas un biais commun aux grilles.
* À 256 mailles sans frottement, le maximum ponctuel aval après 8 s vaut 9,78 Pa pour A et 9,76 Pa pour B. Ce maximum descriptif dépend de la trace choisie. Le premier essai de suivi conservait la convention spatiale amont. Il donnait 1 000 Pa d'erreur lorsque le pas tombait exactement sur le saut, en lisant l'autre côté. La limite temporelle gauche prescrite par le protocole corrige cette lecture sans changer le flux intégré.
* R03 retrouve les trois décisions de fermeture à 6,75, 6,6875 et 6,65625 s et les trois maintiens. Le plus grand rapport de raffinement vaut 0,50672 pour une limite de 0,6. Tous instants confondus, écarts absolus maximaux de 5,858 Pa, 0,000051 kg/s et 1,197 × 10⁻⁶ kg face à la référence dissipative. Face à la limite acoustique, 5,905 Pa, 0,000714 kg/s et 0,000985 kg. Les maxima de pression surviennent à la reprise au demi-pas, sur 64 mailles. La trace temporelle gauche y tombe dans la cellule extrême reconstruite constante. Le défaut relatif de masse par pas reste sous 2,35 × 10⁻¹⁶. Débit amont fermé et dérive du stock sont nuls à la précision calculée.

## Conditions d'emploi et refus

Le domaine étudié est une seule conduite horizontale isotherme de section uniforme, gaz parfait à célérité constante, sans convection. Départ au repos, sortie fermée dès l'origine, consigne amont affine par morceaux, au plus une fermeture amont. [Les tests locaux](test_suivi.py) vérifient les deux orientations du saut, les positions proches d'une face, les extrema, les traces et les refus avant mutation en cas de réouverture, rupture de pente intérieure au pas ouvert, pas nul, rétrograde ou couvrant une traversée complète.

**Contre-exemple hors domaine.** Initialiser artificiellement R à ±154 Pa et L à zéro dans les 32 mailles, puis fermer simultanément les deux extrémités sans frottement. Le saut amont est suivi mais le saut aval est diffusé et se réfléchit numériquement avant son retour physique. L'erreur maximale sur R près de l'entrée jusqu'à 4 s atteint respectivement 59,78, 54,14 et 51,13 Pa aux nombres de Courant 0,25, 1,375 et 2,25. La conservation et la précision locale autour du front suivi ne prouvent donc pas l'exactitude du champ pour plusieurs sauts.

Un portage doit déclarer un intégrateur distinct, refuser les configurations hors domaine, sauvegarder la position du marqueur avec les moyennes des deux invariants et conserver les flux intégrés aux ports. La reconstruction du flux par trapèze des traces instantanées introduirait jusqu'à 6,06 × 10⁻⁶ kg d'écart sur un pas de R03. Le contrôle de production devra confronter les résultats réellement émis par le service aux références et distinguer l'intégrateur dans la provenance, sans annoncer de reprise Euler fictive.

Le [module Rust et sa commande](commande.md) permettent de refaire
le calcul. Ils ne fournissent pas de reprise de session en cours de propagation.
