# GasLib-582, replanifier à minuit avec des mesures tardives

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

**Campagne historique sur `4183e1a`.** Cette page conserve les refus et les résultats des copies d’essai. Pour le moteur actuel, voir la [règle de raffinement](../newton50/README.md) et le [rejeu à pas de temps distincts](../replan50/README.md). Ne pas réappliquer le correctif historique au moteur actuel.

**Sur cette journée simulée, la hausse de pression économise 37,74 € à prix fixe. Avec une majoration de 0,02 €/kg le matin, conserver 48 bar économise 2,81 €.** Pour valider à la fois les prévisions et les réalisations face à une demande imprévue de 20 212,50 kg sur J2, nous avons testé un [raffinement expérimental de Newton](newton.patch) appliqué à une copie du moteur. Les refus obtenus avec le moteur inchangé restent publiés.

La décision correcte cache une erreur d'état. À minuit, le rejeu à une pression s'écarte du stock de référence de 1 840 kg. Deux pressions et le soutirage ramènent l'écart à 10,48 kg dans ce cas et à 65,29 kg dans un second essai.

## Une demande et deux consignes mal connues

L'essai prolonge [replan42](../replan42/README.md) sur la nomination publique `cold_3104`. La station 5 aspire 64 kg/s. La source 28 à 83,9 bar absolus couvre le combustible et les mouvements de stock. Le même moteur GERG-2008 direct simule la référence et les prévisions avec du Gaz H à 288,15 K. Le pas fixe de 300 s reprend la grille C12. Les deux calculs gardent une cellule par conduite. Les écarts proviennent des entrées et de l'état estimé. La demande additionnelle, les commandes, les mesures et les tarifs sont fictifs.

**La dernière archive exacte date de 18 h.** Auparavant le régulateur 21 monte de 48 à 48,25 bar entre 3 et 6 h, reste au palier jusqu'à 9 h et revient à 48 bar à midi. Le scénario de référence ajoute à `sink_122` une rampe de 0 à 0,25 kg/s entre 18 et 21 h puis maintient ce surplus jusqu'à 3 h de J2. L'estimateur conserve la nomination initiale. À 21 h, son stock est donc déjà incertain.

De 21 h à minuit, les pressions des régulateurs 21 et 18 évoluent linéairement de 48 et 61 bar à 47,9025 et 61,02 bar. L'estimateur ignore la seconde variation et ajuste uniquement la première à partir de la pression aval `innode_416`. Les pressions de 22 h et 23 h arrivent à 22 h 30 et 23 h 55, bruitées de +20 et −40 Pa. La lecture de minuit arriverait à 0 h 05. Le [filtre](mesures.py) l'écarte avant la transmission. Une mutation de cette valeur ne change pas les données reçues.

## La pression s'améliore, l'erreur de stock s'aggrave

Le rejeu à une pression ajuste une rampe connue par moindres carrés puis arrondit la consigne au millier de pascals. Il obtient 4 790 214 Pa puis 4 790 000 Pa. Le résidu maximal de 126,67 Pa dépasse les 100 Pa de replan42. Le banc exploratoire autorise 200 Pa avant simulation et conserve le refus historique dans son rapport. En décalant la seconde réception à minuit plus une seconde, le programme Rust refuse l'estimation avant toute sortie.

À 21 h, l'erreur de stock est déjà de 297,25 kg. De 21 h à minuit, le stock simulé de référence **augmente de 1 367,26 kg**. Le modèle à une pression prévoit une baisse de 770,35 kg.

| Erreur absolue à minuit | Persistance de l'état nominal de 21 h | Persistance de l'état réel simulé de 21 h | Rejeu à une pression |
|---|---:|---:|---:|
| Stock (kg) | 1 070,01 | 1 367,26 | 1 840,36 |
| Maximum sur 567 pressions cachées (Pa) | 9 756,43 | 9 756,43 | 2 171,02 |
| Maximum sur 586 débits d'entrée (kg/s) | 0,62684 | 0,39438 | 0,62684 |
| Maximum sur 278 débits de sortie (kg/s) | 0,62684 | 0,39438 | 0,62684 |

La première colonne conserve l'état nominal prédit à 21 h depuis l'archive de 18 h. La deuxième suppose une sauvegarde à 21 h qui n'est pas accessible à l'estimateur. Les quatre seuils d'exactitude de replan42 sont dépassés. L'écart entre les erreurs de débit de la première et de la dernière colonne est inférieur à 10⁻¹² kg/s.

## Deux pressions et le soutirage améliorent la reprise

Après avoir vu cet échec, nous avons fixé un [protocole complémentaire](protocole_b.json) avant deux nouveaux rejeux de six heures. Le premier reprend la référence connue. Le second inverse les perturbations. Le débit demandé à `sink_122` est inférieur à la nomination de 0,15 kg/s à 21 h puis de 0,25 kg/s à minuit. Les deux pressions atteignent 48,065 et 60,9855 bar.

Aux mêmes heures d'acquisition et de réception, le calcul reçoit aussi la pression aval `innode_382` et le soutirage de `sink_122`, avec des erreurs de +30 et −20 Pa puis +0,005 et −0,003 kg/s. Il conserve les deux ajustements de pression sans arrondi et exige un résidu maximal de 100 Pa. Il applique la moyenne du surplus mesuré dès 21 h, après une rampe depuis 18 h. Il ne voit donc pas la baisse supplémentaire du second cas. Le résidu maximal de pression vaut 32 Pa dans les deux cas.

| Erreur à minuit | Premier cas | Perturbation inversée |
|---|---:|---:|
| Stock avec persistance nominale de 21 h (kg) | 1 070,01 | 742,20 |
| Stock avec reprise enrichie (kg) | **10,48** | **65,29** |
| Maximum sur 566 pressions cachées, persistance (Pa) | 9 756,43 | 6 504,27 |
| Maximum sur les mêmes pressions, reprise enrichie (Pa) | **36,02** | **110,39** |
| Maximum sur les débits d'entrée, reprise enrichie (kg/s) | 0,00118 | 0,04903 |
| Maximum sur les débits de sortie de conduite, reprise enrichie (kg/s) | 0,00118 | 0,04720 |

Les [deux reprises](rapport_b.json) passent les bilans J1. Elles améliorent le stock et la pression par rapport à la persistance nominale et à celle de leur propre état reconstruit à 21 h. Elles restent au-delà des seuils d'exactitude de replan42. L'ajout de capteurs et la suppression de l'arrondi sont testés ensemble. Ces deux cas ne permettent pas d'isoler leurs contributions.

## Décision de J2

À l'intérieur d'une paire, les plans partagent le même état à minuit et ramènent les deux pressions à 48 et 61 bar à 3 h. Ensuite `hold` maintient ces valeurs. `quarter` répète la hausse matinale de la veille sur le seul régulateur 21. Les deux prévisions conservent les soutirages publics. Le [classement](choix.py) n'ouvre que les deux journaux prévisionnels. Lors de chaque campagne complète, son empreinte est enregistrée avant les deux réalisations. D et F réutilisent des réalisations déjà calculées. Chacune repart du même état simulé de référence à minuit, inaccessible au processus d'estimation. Dans cette référence, le surplus atteint 1,25 kg/s à 6 h, revient à 0,25 kg/s à 9 h et s'annule à midi, par interpolation linéaire. Les scénarios sont écrits à l'avance dans le [protocole](protocole.json) et le banc. Cette séparation des entrées vérifie la causalité du calcul, sans constituer un essai à l'aveugle.

Le coût de J2 valorise les achats et la variation de stock à 0,50 €/kg. Seuls les achats entre 3 et 9 h portent une éventuelle majoration. À service égal, la différence de coût hors majoration vaut celle du combustible multipliée par 0,50, au défaut de bilan près. Le choix utilise cette identité. Le [contrôle](controle.py) recalcule les montants à partir des achats et du stock. Les frais de manœuvre sont nuls.

Le regret est le surcoût face au meilleur des deux plans. Pour chaque majoration annoncée, on examine aussi une bande de ±0,002 €/kg, bornée à zéro. L'écart entre les deux coûts étant affine, son minimum et son maximum sont atteints aux extrémités. La règle minimax choisit le plan dont le pire regret est le plus faible. Un plan domine si son coût est inférieur aux deux extrémités, au-delà de la tolérance numérique. Ce calcul concerne l'incertitude de prix uniquement.

## Trois refus avec le moteur inchangé

Les deux réalisations livrent 32 973 921,828 kg en J2. Le supplément de 20 212,50 kg est calculé par Euler au bout de chaque pas, soit 37,50 kg de moins que l'intégrale continue de la rampe. Sur 48 h les deux intégrales valent 24 300 kg. Les écarts de débit entre plans sont nuls au pas et à l'heure dans chaque paire. La marge de pression nominée minimale vaut 31 325 Pa à la source 28.

| Défaut signé du solveur à 48 h (kg) | Maintien prévu | Hausse prévue | Maintien réalisé | Hausse réalisée |
|---|---:|---:|---:|---:|
| [Premier essai](rapport.json) | **2,378 × 10⁻⁷** | **1,375 × 10⁻⁷** | **1,092 × 10⁻⁷** | 8,784 × 10⁻⁸ |
| [C, Newton resserré](rapport_c.json) | **2,099 × 10⁻⁷** | 9,149 × 10⁻⁸ | 8,124 × 10⁻⁸ | 6,165 × 10⁻⁸ |
| [D, estimation enrichie](rapport_d.json) | **1,368 × 10⁻⁷** | 9,598 × 10⁻⁸ | Reprise de C | Reprise de C |

Les dépassements de 10⁻⁷ kg sont en gras. Le maintien prévu échoue aussi sur J2 seul, avec 1,616 × 10⁻⁷ kg dans les deux premiers calculs et 1,092 × 10⁻⁷ kg dans D. Les sommes des défauts par pas et les bilans différentiels indépendants confirment les refus. La contribution des deux défauts de bilan externe de J2 à l'écart de coût réalisé du premier essai est bornée par 6,37 × 10⁻⁸ €. Cette borne ne couvre pas l'erreur hydraulique.

C reprend les sept calculs. Les deux tolérances de 10⁻¹² passent à 2 × 10⁻¹³ sur le résidu relatif et 10⁻¹⁴ sur la continuité. Les deux réalisations deviennent recevables. La hausse consomme 75,484 kg de combustible en moins. La décision prévisionnelle reste refusée.

### Pourquoi le défaut persiste

Le [calcul décimal indépendant](diagnostic.json) sépare sur J2 les cellules (+1,613 × 10⁻⁷ kg) et les nœuds (−1,229 × 10⁻⁹ kg). La différence entre le cumul du solveur et la somme décimale de ses défauts par pas ne vaut que 5,36 × 10⁻²³ kg en valeur absolue. La conduite `pipe_1` contribue à elle seule pour +8,928 × 10⁻⁸ kg. Sur 144 pas de l'après-midi, 143 défauts du solveur sont positifs.

Pendant les 36 derniers pas, aucune densité de conduite publiée ne varie. Au dernier pas, `pipe_1` conserve un débit d'entrée de −2,300 × 10⁻¹² kg/s pour un débit de sortie nul. Divisé par l'[échelle de continuité](../../../../../back/crates/gazflow-core/src/transient/pipe.rs) de 24 633 kg/s, le résidu vaut 9,34 × 10⁻¹⁷, sous la tolérance de 10⁻¹⁴. Il reste sous la marge d'arrondi de 4,38 × 10⁻¹¹ kg/s que le [contrôle du solveur](../../../../../back/crates/gazflow-core/src/assembly/system.rs) soustrait avant de vérifier le résidu rapporté aux termes dynamiques. Des écarts locaux acceptés et de même signe s'accumulent ainsi sur la durée.

## Réviser la prévision après une meilleure reprise

La [variante D](rapport_d.json) recalcule l'état de minuit avec les observations enrichies de B et les tolérances de C. Les deux nouvelles prévisions maintiennent le surplus estimé de 0,251 kg/s jusqu'à 3 h, puis le ramènent à zéro à 6 h. Elles prévoient 4 028,55 kg de supplément en J2. L'erreur de demande passe de 20 212,50 à 16 183,95 kg. Le déstockage prévu de 1 059,54 kg approche les 1 070,01 kg réalisés. La prévision à une seule pression annonçait au contraire une reconstitution de 770,35 kg.

Les deux réalisations sont celles de C, déjà connues. Cette comparaison rétrospective mesure la sensibilité de la prévision et du classement au changement d'estimateur. Elle n'ajoute aucune réalisation indépendante. Pour chaque tarif, le choix provisoire reste celui de C.

## E, une correction de Newton réservée à la copie d'essai

Le [correctif expérimental](newton.patch) autorise un raffinement déjà disponible sur les pas implicites passifs proches de la précision machine. Ici il s'applique aux pas avec organes actifs et à la paire exacte de tolérances de C. Il réutilise la direction calculée lorsque Newton s'apprête à s'arrêter. L'état corrigé doit conserver des pressions positives, rester convergé après réassemblage et améliorer le critère du solveur. Les autres voies de sortie de Newton sont inchangées. Aucun défaut n'est soustrait des résultats.

La [première étape](hold.json) a rejoué les deux états à minuit et le maintien prévisionnel. Sur 48 h son défaut passe de +2,099 × 10⁻⁷ à −2,059 × 10⁻⁸ kg. Le contrôle indépendant retrouve −2,365 × 10⁻⁸ kg. Les modes des 23 régulateurs et de la station coïncident à chaque pas avec ceux de C. Le résidu de consigne de la station est contrôlé séparément. Le changement de stock par calcul différentiel est de −1,39 × 10⁻⁹ kg, invisible sur le total publié.

Le [rejeu complet E](rapport_e.json) satisfait les seuils de service, de stock et de bilan. Sur les sept journaux, les 1 512 pas ne présentent aucun changement de mode par rapport à C. À 48 h, le plus grand défaut absolu atteint 3,524 × 10⁻⁸ kg pour le solveur et 3,290 × 10⁻⁸ kg pour le bilan différentiel. Cette réussite n'efface pas l'erreur d'estimation du stock à minuit.

| Tarif réalisé | Choix à minuit | Regret de ce choix | Regret en répétant la veille | Regret du maintien |
|---|---|---:|---:|---:|
| 0,50 €/kg | Hausse | 0 € | 0 € | 37,74 € |
| 0,52 €/kg entre 3 et 9 h, 0,50 ailleurs | Maintien | 0 € | 2,81 € | 0 € |

Les choix nominal et minimax coïncident. Leurs regrets nuls portent sur les deux tarifs annoncés. Dans la bande de 0,018 à 0,022 €/kg, le maintien aurait un pire regret de 1,25 € et la hausse de 6,86 €. Le meilleur choix change donc à l'intérieur de cette bande.

Les prévisions E ont pris 82,13 et 82,69 s en série, contre 69,45 et 70,50 s en parallèle pour C. Les réalisations de E ont pris 73,17 et 70,40 s en parallèle, contre 89,17 et 78,55 s pour C. Ce sont des mesures uniques d'intégration et d'écriture sur poste partagé, avec un quota de deux CPU par conteneur. Elles ne permettent pas d'attribuer un surcoût ou une accélération au correctif.

## F, estimation enrichie et correction de Newton

La [variante F](rapport_f.json) reprend les prévisions de D sur la copie corrigée de E. L'erreur de stock à minuit est de 10,48 kg et celle de pression cachée de 36,02 Pa. Le résidu maximal des capteurs vaut 32 Pa. L'erreur de demande sur J2 reste de 16 183,95 kg. Les prévisions prennent 75,04 et 71,87 s en parallèle. Aucune divergence de mode n'apparaît. Le plus grand défaut prévisionnel à 48 h vaut 3,651 × 10⁻⁸ kg pour le solveur et 3,444 × 10⁻⁸ kg pour le bilan différentiel.

**Les deux décisions sont conservées et les contrôles passent.** F réutilise les réalisations de E, déjà disponibles au moment de l'enregistrement du choix. Le processus de classement ne lit que les prévisions F. Ce résultat montre que le classement résiste à cette mise à jour des entrées dans le scénario connu. Un autre profil de demande ou un changement de maillage reste à éprouver sur J2.

## Périmètre du contrôle

Le lecteur [C12](../../nominations/c12-day582/audit_day.py) vérifie les limites du réseau et des stations, les pressions nominées, les bilans nodaux et ceux des 278 conduites. Seule la consigne de débit de `sink_122` est adaptée sur une copie de la nomination en mémoire. Chaque plan doit livrer les 129 sorties aux consignes de son scénario, à 10⁻⁸ kg/s près par pas. Les écarts entre plans doivent rester sous 10⁻⁶ kg par sortie et par heure. Le bilan externe est contrôlé à 10⁻⁴ kg et les trois défauts cumulés à 10⁻⁷ kg pour J1, J2 et les 48 h. Le stock, en masse et en énergie PCS, doit retrouver à 48 h au moins son niveau initial à la précision du total publié, dans la bande C12 de 1 kg. L'écart relatif entre plans est limité à 10⁻⁸. Aucune restitution à minuit n'est imposée. Le calcul différentiel reste publié pour rendre visibles les écarts sous la résolution du total.

Les essais restent limités à deux plans et à des perturbations synthétiques, sans validation terrain ni comparaison chiffrée avec SIMONE. Le correctif n'est pas activé dans le produit.

[Reproduction](reproduction.md) · [Tests du banc](test_controle.py) · [Contrôles des rapports](test_rapports.py)
