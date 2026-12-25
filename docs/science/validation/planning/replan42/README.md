# GasLib-582 à compression active, reprise à minuit

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

**Une sauvegarde à 21 h et trois pressions simulées suffisent ici pour retrouver le stock de minuit.** La pression baisse de 48 à 47,90 bar absolus entre 21 h et 24 h. Le stock diminue de 770,345 kg. Conserver l’état de 21 h masquerait cette baisse. Le rejeu des trois dernières heures reproduit les 72 pas de J1 à l’octet près en 13,55 s.

## Ce qui est connu à la coupure

Le [protocole](protocole.json) reprend le [banc actif40](../actif40/README.md) et la nomination publique `cold_3104`. La station 5 aspire 64 kg/s sur `config_2` et brûle du gaz. La source 28 à 83,9 bar couvre le combustible et les mouvements de stock. Le modèle isotherme à 288,15 K emploie du Gaz H homogène et une cellule par conduite. Les commandes et les prix sont fictifs.

Le premier processus s’arrête à 24 h. La consigne du régulateur 21 suit la hausse matinale d’actif40 jusqu’à 21 h. Les 288 pas jusqu’à midi sont identiques à ceux de `quarter` d’actif40. Le nouveau jalon de 21 h raccourcit le segment constant qui commençait à midi. Les arrondis changent dès 12 h 02 min 30 s. La référence gelée à minuit est donc **le nouveau J1 complet** de 576 pas. Son empreinte est fixée dans le [contrôle](controle.py).

La copie de l’état du solveur à 21 h contient les pressions, les débits, les profils de conduite, les modes et les cumuls. Elle est exacte par construction. L’estimateur reçoit cette copie et trois observations de la pression aval `innode_416` à 22, 23 et 24 h. Le [générateur](mesures.py) ajoute respectivement +20, −40 et +35 Pa. L’acquisition et la réception coïncident. Toute réception postérieure à la décision est refusée. Le journal de J1 reste inaccessible au processus d’estimation.

## Un seul paramètre estimé

La rampe est supposée linéaire et son heure de début connue. Pour chaque observation, on note *x* la fraction écoulée des trois heures. La variation de pression estimée vaut la somme des *x* fois les écarts à 48 bar divisée par la somme des *x²*. L’arrondi au millier de pascals donne la consigne de fin. Les trois résidus doivent rester inférieurs ou égaux à 100 Pa en valeur absolue. La consigne admissible est comprise entre 47,75 et 48,25 bar.

Le régulateur reste dans son mode de régulation. Sa pression aval renseigne directement la consigne. **La dernière mesure arrondie seule donnerait ici la même consigne.** La reconstruction exacte des autres grandeurs tient à cette grille connue et au fait que la vérité simulée et l’estimation partagent le même modèle, le même maillage et les mêmes soutirages. Ce banc ne valide ni une estimation générale de réseau, ni la récupération d’un état initial incertain, ni l’assimilation de capteurs de terrain.

| Erreur absolue à 24 h | État de 21 h conservé | Rejeu estimé |
|---|---:|---:|
| Maximum sur 567 pressions hors capteur (Pa) | 10 006,595 | 0 |
| Maximum sur 586 débits d’entrée (kg/s) | 0,077049 | 0 |
| Maximum sur 278 débits de sortie de conduite (kg/s) | 0,077049 | 0 |
| Stock total (kg) | 770,345 | 0 |

Le [rapport](rapport.json) donne 4 790 009,64 Pa avant arrondi et un résidu maximal de 40 Pa après arrondi. Un [témoin complémentaire](temoin.json), ajouté après le premier rejeu, réutilise la même sauvegarde et le même bruit, avec une pression constante à 48 bar. Le modèle parcourt les 72 pas en 17,64 s et retrouve les mêmes erreurs de persistance à la précision du tableau. Les [sept entrées invalides](refus.py) sont rejetées avant toute production d’état, y compris une observation de 23 h reçue une seconde après minuit.

## Deux nouveaux calculs à partir de minuit

Chaque processus de J2 relit la même archive issue du rejeu estimé. Le point stationnaire C12 sert à revérifier le réseau et les commandes fixes. Le solveur transitoire reçoit directement le `TransientState` de 24 h, avec son cumul de défaut. L’état de reprise est dynamique. Le contrôle lie les empreintes des fichiers et des états en sortie et en entrée, vérifie les profils de conduite puis contrôle chaque addition au cumul de défaut, y compris au premier pas de J2.

Les deux plans ramènent la pression à 48 bar à 3 h de J2. Le plan `hold` la maintient ensuite. Le plan `quarter` répète la hausse de J1 à 48,25 bar à 6 h, la maintient jusqu’à 9 h et revient à 48 bar à midi. Le tarif constant vaut 0,50 €/kg. Dans la variante annoncée à minuit, les achats de J2 entre 3 et 9 h coûtent 0,02 €/kg de plus. Le classement porte uniquement sur J2, passé identique. Le combustible est déjà inclus dans les achats. La variation de stock est valorisée au prix de base. Le coût de manœuvre est supposé nul et la station ne consomme pas d’électricité.

**À prix fixe, la hausse fait économiser 37,74 € sur J2. Avec la majoration, le maintien économise 2,81 €.** La hausse consomme 75,484 kg de combustible en moins, mais déplace 2 027,682 kg d’achats supplémentaires sur les six heures majorées. Les décisions utilisent les montants avant arrondi. L’effet est faible au regard du coût total et sensible aux hypothèses sur les manœuvres.

| Résultat sur J2 | Maintien | Hausse |
|---|---:|---:|
| Masse livrée (kg) | 32 953 709,328 | 32 953 709,328 |
| Livraison (MWh PCS) | 496 869,300 | 496 869,300 |
| Achats (kg) | 32 990 660,234 | 32 990 584,750 |
| Combustible (kg) | 36 180,561 | 36 105,077 |
| Entraînement (MWh PCI) | 490,991 | 489,966 |
| Travail à l’arbre (MWh) | 131,593 | 131,238 |
| Coût net à prix fixe (€) | 16 494 944,94 | 16 494 907,20 |
| Coût net avec majoration (€) | 16 659 895,61 | 16 659 898,43 |
| Bilan externe (kg) | +1,468 × 10⁻⁸ | +3,764 × 10⁻⁸ |
| Défaut cumulé du solveur sur J2 (kg) | −8,898 × 10⁻⁹ | −3,514 × 10⁻⁸ |
| Intégration et écriture des pas (s) | 129,08 | 159,22 |

Les deux journaux coïncident sur les 72 premiers pas de J2. Chaque reprise accepte 576 pas de 150 s sans rejet. Les 129 sorties, dont 24 à débit positif, présentent les mêmes débits à chaque pas et les mêmes masses à chaque heure. La plus faible marge de pression nominée est de 31 325 Pa à la source 28. Les durées sont celles d’une seule exécution séquentielle dans Docker sous quota de deux CPU sans affinité, hors compilation, initialisation, écriture de la sauvegarde et contrôle externe. À eux seuls, le rejeu estimé et les deux calculs de J2 totalisent 301,85 s. Si la péremption de 60 s de D08 s’appliquait à cette séquence, il faudrait actualiser l’état avant toute approbation.

## Contrôles de conservation

Le [lecteur C12](../../nominations/c12-day582/audit_day.py) vérifie à chaque pas les limites XML, les pressions nominées, les débits, le fonctionnement de la station, les masses nodales et le bilan de chaque conduite. Les trois circulations indéterminées des liaisons sans perte 61, 71 et 73 restent à zéro. La tolérance de service vaut 10⁻⁸ kg/s par sortie au pas et 10⁻⁶ kg par sortie et par heure entre plans. L’écart par sortie et sur le total est plafonné à 10⁻⁴ kg sur J1, J2 et les 48 heures.

À la différence d’actif40, la coupure survient en pleine manœuvre. Le [protocole](protocole.json) exige la restitution du stock de départ à 48 h en masse et en énergie PCS, dans la bande de 1 kg, avec un écart relatif entre plans inférieur ou égal à 10⁻⁸. Le déficit à minuit est porté au bilan et doit être reconstitué durant J2. Ce test ne satisfait donc pas une obligation de restitution quotidienne à 24 h. Pour chaque journée et le cumul, le contrôle exige un bilan externe à 10⁻⁴ kg près et trois défauts à 10⁻⁷ kg près, selon le [calcul différentiel](../decision38/oracle582.py) d’actif40. Le PCS constant lie les bilans d’énergie et de masse. La puissance d’entrée de l’entraînement est aussi rapprochée du combustible au PCI.

Le stock passe de 34 407 707,096 kg à 34 406 936,751 kg à minuit, soit une baisse de 11,615 MWh PCS. Les deux plans restituent les 770,345 kg en J2. Les stocks à 48 h coïncident avec le départ à la précision des totaux. Le calcul différentiel détecte encore une baisse inférieure à 2 × 10⁻⁹ kg dans chaque cas, sous la résolution du total en double précision. Le plus grand écart entre les deux stocks finaux par conduite vaut 2,33 × 10⁻¹⁰ kg. Sur 48 h, le plus grand bilan externe en valeur absolue atteint 6,87 × 10⁻⁸ kg, le plus grand défaut du solveur 6,56 × 10⁻⁸ kg et le plus grand défaut différentiel 6,87 × 10⁻⁸ kg.

## Borne sur le coût et portée

À prix terminal égal au prix de base, le bilan de masse fait disparaître la variation de stock du coût net. Les achats facturés au tarif de base couvrent au moins les livraisons après correction du stock, à la tolérance de livraison et de bilan près. Une borne optimiste suppose une consommation de combustible nulle et aucun achat variable à la source 28 pendant les six heures majorées. Les injections positives fixes des autres sources restent soumises à la majoration, déduction faite de leur tolérance de débit. Cette borne ignore les contraintes hydrauliques qui pourraient la rendre inaccessible. Elle n’établit aucun optimum.

| Tarif de J2 | Borne inférieure (€) | Meilleur coût moins la borne (€) |
|---|---:|---:|
| Constant | 16 476 854,66 | 18 052,54 |
| Matinée majorée | 16 538 500,01 | 121 395,61 |

Le périmètre couvre une décision simulée sur deux programmes avec révision du prix. La demande ne change pas. Il reste à tester une mesure tardive admise après recalage, une décision en cours de J2, une reconfiguration de station et l’approbation par rôle. Il n’y a pas de comparaison chiffrée à SIMONE.

[Reproduction](reproduction.md) · [Rapport complet](rapport.json) · [Témoin](temoin.json)
