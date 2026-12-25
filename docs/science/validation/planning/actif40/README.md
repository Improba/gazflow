# GasLib-582 · Compression et achats sur deux jours

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

**Sur 48 h, la hausse temporaire de pression économise 150,967 kg de combustible à service identique.** Elle réduit les achats de 75,48 € à prix fixe. Une majoration de deux centimes par kg entre 3 et 9 h les deux jours donne l’avantage au maintien pour 5,62 €. La hausse demande de remplir les conduites pendant les heures chères. Elle déplace 4 055,365 kg d’achats supplémentaires sur ces heures, assez pour inverser le choix malgré la moindre consommation de gaz.

## Résultats des deux plans maintenus sur 48 h

Les deux calculs acceptent 1 152 pas sans rejet. Les 129 sorties, dont 24 à débit positif, reçoivent les mêmes livraisons. Sur 148 608 comparaisons de débit entre plans et 6 192 comparaisons horaires, le plus grand écart vaut zéro. L’écart maximal à la masse demandée par client sur 48 h est de 4,66 × 10⁻¹⁰ kg. La plus faible marge sur les pressions nominées vaut 31 325 Pa à la source 28.

| Grandeur sur 48 h | Maintien | Hausse quotidienne |
|---|---:|---:|
| Masse livrée (kg) | 65 907 418,656 | 65 907 418,656 |
| Énergie livrée (MWh PCS) | 993 738,601 | 993 738,601 |
| Achats (kg) | 65 979 764,818 | 65 979 613,851 |
| Combustible (kg) | 72 346,162 | 72 195,195 |
| Entraînement (MWh PCI) | 981,778 | 979,729 |
| Arbre (MWh) | 263,116 | 262,406 |
| Bilan externe (kg) | +4,523 × 10⁻⁸ | +8,135 × 10⁻⁸ |
| Bilan énergétique (MWh PCS) | +6,819 × 10⁻¹⁰ | +1,227 × 10⁻⁹ |
| Coût à 0,50 €/kg (€) | 32 989 882,41 | 32 989 806,93 |
| Coût avec deux matinées majorées (€) | 33 319 781,23 | 33 319 786,86 |
| Coût avec la seconde matinée majorée (€) | 33 154 831,82 | 33 154 796,89 |
| Intégration et écriture des pas (s) | 178,83 | 186,36 |

Les écarts de coût sont calculés avant arrondi des comptes. Les temps proviennent d’exécutions successives dans Docker sous quota de deux CPU sans affinité. Ils excluent la compilation, l’initialisation et le contrôle externe.

| Défaut de masse, en 10⁻⁸ kg | J1 | J2 seul | 48 h |
|---|---:|---:|---:|
| Maintien, solveur | −1,970 | −2,194 | −4,164 |
| Maintien, recalcul différentiel | −2,127 | −2,351 | −4,478 |
| Hausse, solveur | −2,530 | −4,518 | −7,049 |
| Hausse, recalcul différentiel | −2,688 | −4,675 | −7,363 |

Le défaut du solveur et le recalcul différentiel ont le signe opposé au bilan externe par convention. Les trois contrôles passent pour les deux plans. À 0, 24 et 48 h, le stock global recalculé vaut 34 407 707,096 kg, soit 518 792,382 MWh PCS. Le plus grand écart entre plans par conduite à la clôture est de 2,33 × 10⁻¹⁰ kg. Les totaux avant arrondi coïncident en double précision. Le calcul différentiel sur 48 h voit des baisses de 1,77 × 10⁻⁹ et de 7,99 × 10⁻¹⁰ kg, inférieures à la résolution de 7,45 × 10⁻⁹ kg du stock global. L’essai ne permet donc pas d’affirmer une absence absolue de vidange à cette échelle.

## Réviser le plan à minuit

Avec une majoration limitée à la matinée du deuxième jour, la hausse quotidienne garde 34,93 € d’avance sur le maintien pendant 48 h. Mais à minuit la première manœuvre est déjà passée. Faut-il la répéter ? La [contre-épreuve](revision.json), définie après l’essai précédent et avant le troisième calcul, suppose la majoration annoncée à minuit. Elle conserve la hausse de J1 puis maintient 48 bar pendant tout J2 (`switch`). La prévision est que le maintien sur J2 devient préférable à la seconde hausse sous ce tarif. Un prix constant doit conduire à la décision inverse.

La troisième simulation continue prend 176,16 s pour 1 152 pas sans rejet. Jusqu’à 27 h incluses, les 648 lignes de pas sont identiques à celles du plan à hausse quotidienne. La première différence intervient à 27 h 02 min 30 s, dès le premier pas de la seconde montée. Le calendrier complet est fourni au moteur au départ. Le test vérifie l’effet d’une modification des seules commandes futures et l’intégrité du passé. Il ne démontre ni une reprise depuis un état estimé ni une décision automatique à minuit.

Le [rapport de la révision](contre.json) confirme les deux préférences. Avec le nouveau tarif, renoncer à la seconde hausse ramène la facture de 33 154 796,89 € à 33 154 794,08 €, soit **2,81 € de moins**. Le plan révisé consomme 75,484 kg de gaz de plus, mais évite d’acheter 2 027,682 kg pendant la période majorée. À prix constant la seconde hausse reste préférable pour 37,74 €.

Les 129 sorties conservent leurs livraisons à chaque pas. Le plan révisé consomme 72 270,679 kg de combustible sur 48 h, soit 980,754 MWh PCI en entrée de l’entraînement. Le défaut du solveur atteint +3,399 × 10⁻⁹ kg pour J2 seul et −2,191 × 10⁻⁸ kg sur 48 h. Le recalcul différentiel sur 48 h donne −2,505 × 10⁻⁸ kg. La variation de stock global reste nulle à la précision des totaux et l’écart maximal par conduite à 48 h vaut 2,91 × 10⁻¹¹ kg entre ces deux plans.

## Périmètre du calcul

Le [protocole de 48 heures](protocole.json) prolonge le [rejeu strict de 24 heures](../decision38/README.md#un-nouveau-calcul-à-150-s). Les trois plans partent du même état stationnaire calculé sur la nomination publique `cold_3104`. La station 5 aspire 64 kg/s sur `config_2` avec le compresseur `compressor_1` entraîné au gaz. La pression de la source 28 est imposée à 83,9 bar absolus. Son débit libre couvre la consommation de la station et la variation du stock. Les débits demandés aux sorties restent identiques durant les 48 heures.

* Le plan `hold` maintient la sortie du régulateur 21 à 48 bar absolus.
* Le plan `quarter` monte linéairement de 48 à 48,25 bar entre 3 et 6 h, maintient la consigne jusqu’à 9 h puis revient à 48 bar à 12 h. La même manœuvre se répète le lendemain.

Chaque plan est une seule simulation transitoire en Euler implicite à pas fixe de 150 s. Le [correctif du banc](continu.patch) ajoute les cinq échéances du lendemain et porte l’horizon à 172 800 s. À minuit, le second jour hérite des pressions, débits, densités et du cumul de défaut du premier. Le lecteur vérifie l’égalité exacte de chaque cumul à la somme du cumul précédent et de l’erreur de pas en double précision. Une remise à zéro même inférieure au seuil de bilan échoue à ce contrôle. Les 576 premiers pas doivent aussi reproduire à l’octet près le journal antérieur de chaque plan.

## Contrôles communs à R04, R09 et R11

Le [lecteur](campagne.py) réutilise le [contrôle hydraulique C12](../../nominations/c12-day582/audit_day.py), les [seuils de comparaison et les comptes](../decision38/decision582.py) et le [calcul différentiel du stock](../decision38/oracle582.py). Les tolérances de Newton et de continuité valent 10⁻¹². Les XML et le point de départ sont vérifiés avant le traitement des journaux.

* À chaque pas, vérifier la consigne du régulateur à 1 Pa, le mode de régulation, les limites de pression, la station en compression, le débit d’aspiration, la vitesse, le travail à l’arbre et l’énergie consommée. Les trois circulations indéterminées des liaisons sans perte 61, 71 et 73 restent à zéro et sont signalées.
* Comparer pour chaque sortie le débit au programme puis à l’autre plan à 10⁻⁸ kg/s près. Limiter l’écart entre plans à 10⁻⁶ kg par sortie et par heure. Vérifier la masse livrée à 10⁻⁴ kg près pour chaque sortie et pour leur somme, sur chaque journée et sur 48 h. Le rapport donne les totaux de chaque sortie active et les maxima d’écarts sur toutes les sorties.
* Recalculer le stock des 278 conduites à partir des dimensions XML et des densités du moteur. Sur J1, J2 et le cumul, exiger un stock de clôture au moins égal à celui d’ouverture en kg et en MWh PCS, une variation de 1 kg au plus et des clôtures équivalentes entre plans à 10⁻⁸ en relatif. Le bilan externe, achats moins livraisons, combustible et variation de stock, doit tenir à 10⁻⁴ kg.
* Sur les trois périodes, contrôler à 10⁻⁷ kg la variation du cumul d’erreur du solveur, la somme précise des défauts de pas et la différence entre la variation du stock et les flux nets recalculés. Ce dernier contrôle soustrait d’abord les densités aux extrémités de chaque conduite, en arithmétique décimale à 75 chiffres. Il dépend des états du même moteur.
* Former les bilans d’énergie avec le PCS constant du Gaz H, 54,28006490 MJ/kg. Rapprocher séparément l’intégrale de la puissance d’entrée de l’entraînement du combustible multiplié par son PCI de 48,85402561 MJ/kg. Les seuils énergétiques correspondent à 10⁻⁴ kg converti avec le pouvoir calorifique concerné. Le travail mécanique est mesuré à l’arbre.
* Ne classer les plans qu’après validation de toutes les périodes. Chaque valeur de fin de pas s’applique aux 150 s précédentes. Les 48 créneaux horaires de chaque plan détaillent achats, consommation de gaz, livraison, énergies et stock final. Les achats incluent déjà le combustible. Les comptes reprennent le [tarif fictif](../decision38/hypothese.json) de 0,50 €/kg, diminué de la variation de stock valorisée à ce prix. Aucun coût supplémentaire de manœuvre n’est supposé. L’électricité consommée est nulle. La [majoration fictive](../decision38/sensibilite.json) de 0,02 €/kg s’applique aux achats dont le pas finit après 3 h et au plus tard à 9 h les jours concernés. La préférence reste ouverte jusqu’à deux tolérances du bilan externe valorisées au prix maximal.

## Portée

Le réseau est public. La boucle de circulation, les consignes et les prix sont des hypothèses d’étude. La ligne `fuel_at_base_price_eur` valorise le combustible au prix de base pour information. Le modèle ne rattache pas chaque kg brûlé à une heure d’achat. Le modèle isotherme à 288,15 K emploie une cellule par conduite et du Gaz H homogène. Les bilans PCS dépendent directement des masses vérifiées. Le test ne porte ni sur des mélanges, ni sur un optimum, ni sur la justification de cette circulation en exploitation. Restent à tester un départ depuis un état estimé, une demande variable ou imprévue, la reconfiguration de la station et la confrontation à une carte indépendante. Ce banc ne mesure pas un écart avec SIMONE.

[Reproduction et contre-épreuves](reproduction.md) · [Rapport complet](rapport.json)
