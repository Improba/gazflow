# GasLib-582, la demande change de pointe et le régulateur s'ouvre

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

**Avec la pointe à 6 h, les trois choix annoncés à minuit restent les meilleurs des deux programmes. Avec la même demande journalière mais une pointe à 9 h, les deux programmes sortent de la grille requise.** Le second cas ne permet pas de valider un choix économique.

Ce rapport conserve les résultats du moteur de cette campagne. Le
[contrôle suivant](../bilan52/README.md) rejoue les quatre réalisations
avec les mêmes états de départ et une somme compensée. Il distingue le
franchissement du seuil de masse du refus lié à la grille.

## A, la décision résiste à la grille plus fine

La [réalisation à 150 s](rapport.json) livre 20 231,25 kg supplémentaires en J2 contre 4 028,55 kg prévus à 300 s. Les deux programmes livrent les mêmes quantités par sortie et par heure. Leurs stocks à 48 h satisfont les contrôles de masse et d'énergie. Aucun changement de mode n'apparaît aux instants communs avec la référence à 300 s.

| Majoration entre 3 et 9 h | Choix nominal et minimax | Avantage réalisé face à l'autre plan |
|---|---|---:|
| 0 €/kg | Hausse comme la veille | 37,74 € |
| 0,02 €/kg | Maintien | 2,81 € |
| 0,018616 €/kg | Maintien | 0,00566 € |

Le plus grand défaut de bilan du solveur atteint **9,794 × 10⁻⁸ kg** sur J2 avec la hausse. Le calcul différentiel indépendant donne 9,697 × 10⁻⁸ kg. La marge au seuil de 10⁻⁷ kg reste faible.

Le classement reste fragile près du seuil. Pour A, la majoration de bascule passe de 0,01861565 €/kg en prévision à 0,01861321 €/kg en réalisation. **Un calcul rétrospectif** à +0,018614 €/kg, dans la bande annoncée mais distinct des trois tarifs fixés avant les réalisations, donne un contre-exemple. La prévision choisit la hausse avec un avantage de 0,003345 €. La référence préfère le maintien de 0,001608 €. Le [test](test_preuves.py) vérifie les signes à partir des achats et du stock. Ces écarts dépassent le plancher comptable de 0,000104 € sans garantir une précision hydraulique de cet ordre.

### L'erreur augmente en pointe

Sur les [288 dates communes](suivi.json), l'erreur absolue moyenne du soutirage de `sink_122` est de 0,188 kg/s, contre 0,265 avec la dernière mesure reçue et 0,281 avec la veille reconstruite. À 6 h, la dernière mesure fait mieux avec 1,003 kg/s d'erreur contre 1,25 pour la prévision.

| Erreur de stock J2 (kg) | Prévision moyenne | Persistance moyenne à partir de minuit | Veille reconstruite moyenne | Prévision maximale |
|---|---:|---:|---:|---:|
| Maintien | 245,60 | 1 251,41 | 1 093,54 | 1 537,58 |
| Hausse | 245,61 | 817,34 | 589,56 | 1 531,39 |

Les deux maxima prévisionnels surviennent à 6 h 10. Avec la hausse, le stock figé à minuit a une erreur maximale légèrement plus faible, 1 530,62 kg. Le classement économique correct aux trois prix coexiste avec ces erreurs d'état.

## B, la pointe tardive force deux changements de mode

Le [relevé de grille](grille.json) situe la première ouverture complète de `controlValve_6` vers 8 h 13 min 52 s dans les deux réalisations. Le régulateur retrouve sa consigne vers 11 h 13 min 52 s avec la hausse et cinq minutes plus tard avec le maintien. Ce sont les premières dates publiées dans les nouveaux modes. L'instant physique exact du basculement reste inconnu.

Chaque réalisation termine J2 avec **578 pas acceptés et deux tentatives rejetées** au lieu de 576 pas sans rejet. Le [contrôle de pas](../../../../../back/crates/gazflow-core/src/transient/step_control.rs) reprend l'intervalle lors d'un changement de mode. Les journaux n'indiquent aucune réduction pour non-convergence de Newton. Passer à un pas maximal de 75 s serait incompatible avec le plancher de Courant inverse initial de 81,901 s sur `pipe_275[1]`.

Le premier instant décalé survient à 116 031,899 s depuis le début de J1 au lieu de 116 100 s. Le [lecteur strict](controle50.py) s'arrête. Il manque 34 dates attendues pour le maintien et 36 pour la hausse. Les deux trajectoires se recalent à 9 h, puis à midi.

### Le bilan échoue aussi sur les durées réelles

Le [diagnostic complémentaire](diagnostic.json) conserve le refus. Il contrôle chaque pas accepté sur sa durée effective. Le maintien s'écarte des modes de la référence de 49 sur 29 dates communes, la hausse sur 28. Les trois contrôles de bilan restent distincts.

| Défaut de masse sur J2 (kg) | Maintien | Hausse |
|---|---:|---:|
| Cumul du solveur | **1,00727 × 10⁻⁷** | 9,95180 × 10⁻⁸ |
| Somme des défauts au pas | **1,00727 × 10⁻⁷** | 9,95180 × 10⁻⁸ |
| Bilan différentiel indépendant | 9,97024 × 10⁻⁸ | 9,84732 × 10⁻⁸ |

Les deux premières valeurs du maintien dépassent le seuil de 10⁻⁷ kg. Le bilan sur 48 h reste sous le seuil pour les deux programmes. Les horloges différentes empêchent la comparaison de chaque pas simultané exigée par le protocole. Avec les flux de fin de pas répartis au prorata de leur chevauchement avec chaque heure, l'écart de livraison par sortie et par heure culmine à 1,16 × 10⁻¹⁰ kg. La différence journalière est nulle. Chaque programme livre 20 228,987 kg supplémentaires. Les durées inégales changent la quadrature par rapport à A.

Sur les 271 dates communes au maintien et à sa prévision, l'écart de stock atteint 8 480,78 kg à 9 h 30. Sur les 270 dates communes à la hausse et à sa prévision, il atteint 8 394,66 kg à la même heure. À 9 h, l'erreur de demande atteint 5,25 kg/s.

À titre de diagnostic rétrospectif, la différence de coût brut du maintien moins la hausse vaut +37,63 € à prix fixe, −2,99 € avec la majoration de 0,02 €/kg et −0,1766 € avec celle de 0,018616 €/kg. Les signes suivent les trois choix prévisionnels. **Aucun gain ni regret n'est validé pour B.**

## Un changement de référence déplace l'erreur à minuit

Le [rapport A](rapport.json) retrouve les mesures de 49F à l'octet près. Les pressions mesurées sont celles des régulateurs en service et le soutirage suit sa consigne. Les prévisions de F ont donc été réutilisées. Le raffinement fait baisser de 7,69 kg le stock de référence à minuit. Il explique à lui seul le passage de 10,48 à 2,78 kg d'erreur absolue. La qualité de l'estimateur n'a pas changé.

| Erreur à minuit | Stock (kg) | Pression cachée maximale (Pa) | Débit d'entrée maximal (kg/s) | Débit de sortie maximal (kg/s) |
|---|---:|---:|---:|---:|
| Persistance nominale de 21 h | 1 062,32 | 9 756,43 | 0,62897 | 0,62887 |
| Persistance de l'état estimé à 21 h | 1 360,76 | 9 756,43 | 0,39460 | 0,39460 |
| Reprise enrichie, référence à 150 s | 2,78 | 36,02 | 0,00330 | 0,00324 |
| Même reprise, référence à 300 s | 10,48 | 36,02 | 0,00118 | 0,00118 |

Les maxima portent sur les erreurs absolues de 566 pressions non mesurées, 586 débits d'entrée et 278 débits de sortie de conduite. La reprise reste meilleure que les deux persistances pour le stock et la pression. Les quatre limites d'exactitude de 42 sont dépassées.

## Le moteur intégré reproduit les témoins à 300 s

Les exemples de [E](../replan49/rapport_e.json) et [F](../replan49/rapport_f.json) reprennent respectivement les entrées de C et D. Le moteur intégré utilise les tolérances de ces essais, avec 2 × 10⁻¹³ sur le résidu relatif et 10⁻¹⁴ sur la continuité. Le [manifeste](provenance.json) distingue la source exécutée du correctif expérimental de 49. Les témoins C et D restent les références pour les modes.

Le [comparatif des journaux](comparaison.json) retrouve les **2 160 pas** des dix calculs distincts de E et F à l'octet près. Les choix, mesures et archives sont identiques. Les rapports coïncident hors durées. Le plus grand défaut absolu du solveur à 48 h reste de 3,651 × 10⁻⁸ kg. La comparaison aux essais C et D ne révèle aucun changement de mode. Cette identité concerne ces trajectoires et ces options.

## Expérience à deux grilles

La [campagne 49](../replan49/README.md) utilisait la même grille temporelle pour produire les mesures simulées et pour prévoir J2. Ici, les branches partent de la même archive à 18 h. La référence passe à **150 s** et les prévisions restent à **300 s**. Les deux conservent une cellule par conduite, le Gaz H à 288,15 K et GERG-2008 direct. Ce raffinement change la discrétisation temporelle, sans fournir un modèle physique indépendant.

Sur la nomination `cold_3104`, le régulateur 21 passe de 48 à 47,9025 bar absolus entre 21 h et minuit, le 18 de 61 à 61,02 bar. Le surplus de demande à `sink_122` atteint 0,25 kg/s à 21 h après une rampe de trois heures. Le calcul à minuit reçoit les deux pressions et le soutirage de 22 h et 23 h, bruités, à 22 h 30 et 23 h 55. La mesure de minuit arrive à 0 h 05. Le [filtre](mesures50.py) l’écarte.

Deux programmes reviennent aux pressions nominales à 3 h, puis `hold` maintient 48 bar sur le régulateur 21 et `quarter` répète la veille. La pression de ce dernier atteint 48,25 bar à 6 h, reste au palier jusqu'à 9 h et revient à 48 bar à midi. Les deux prévisions prolongent le surplus estimé jusqu'à 3 h, puis l'annulent progressivement à 6 h. La station 5 aspire 64 kg/s. La source 28 à 83,9 bar couvre le combustible et les mouvements de stock.

### Deux demandes de même intégrale

Les deux profils de demande ont été fixés avant les réalisations. Le [premier](protocole.json) isole le changement de grille par rapport à 49. Le [second](protocole_b.json) transfère 5 kg/s de la consigne de 6 h à celle de 9 h. Entre les points, le soutirage varie linéairement.

| Surplus à `sink_122` (kg/s) | Minuit | 3 h | 6 h | 9 h | Midi | 24 h |
|---|---:|---:|---:|---:|---:|---:|
| Prévision commune | 0,251 | 0,251 | 0 | 0 | 0 | 0 |
| A, pointe à 6 h | 0,25 | 0,25 | 1,25 | 0,25 | 0 | 0 |
| B, pointe à 9 h | 0,25 | 0,25 | −3,75 | 5,25 | 0 | 0 |

L'intégrale continue du supplément de J2 vaut 20 250 kg dans les deux réalisations. Les bilans utilisent le débit en fin de pas d'Euler implicite. À pas constant sur les rampes affines, la différence de quadrature vaut la demi-durée du pas multipliée par la différence entre le dernier et le premier débit. Pour les demandes de référence à pas constant, cela donne −18,75 kg à 150 s et −37,50 kg à 300 s. Comparer les surplus intégrés par chaque solveur inclut donc une différence de convention temporelle.

### Choix à minuit

Le [classement](choix50.py) ne lit que les deux prévisions. Le prix fictif de base vaut 0,50 €/kg pour les achats et le stock. Seuls les achats entre 3 et 9 h portent une éventuelle majoration. À service égal, l'écart de coût hors majoration est celui du combustible valorisé au prix de base, au défaut de bilan près. Le [contrôle](controle50.py) vérifie indépendamment l'écart sur achats et stock. Les frais de manœuvre sont nuls.

Le troisième tarif reprend le seuil de bascule prévisionnel de 49F arrondi au millionième d'euro par kilogramme. C'est un test de sensibilité ciblé. Pour chaque majoration, le calcul minimax compare aussi les pires regrets dans la bande de ±0,002 €/kg, bornée à zéro. Le regret est le surcoût face au meilleur des deux programmes. Les deux réalisations de chaque scénario partagent l'état réel simulé à minuit. Les prévisions utilisent l'état estimé. Les profils sont connus du concepteur du banc, sans être accessibles au processus de classement.

### Contrôles et limites

Chaque journal est lu sur sa grille native. Le lecteur C12 vérifie le réseau actif, la station, les 278 conduites et les 129 sorties. Le changement de pas à 18 h est pris en compte dans chaque intégrale. Chaque consigne de livraison doit être respectée à 10⁻⁸ kg/s près, l'écart horaire par sortie entre plans à 10⁻⁶ kg près. Sur J1, J2 et 48 h, le bilan externe est limité à 10⁻⁴ kg. Le cumul du solveur, la somme des défauts au pas et le défaut indépendant calculé à partir des variations de densité sont chacun limités à 10⁻⁷ kg en valeur absolue. La restitution du stock de départ à 48 h, en masse et en énergie PCS, reste exigée à la résolution du total publié, dans la bande de 1 kg, avec un écart relatif maximal de 10⁻⁸ entre plans.

Pour A, le [suivi](suivi50.py) compare le stock, les pressions cachées, les débits et le soutirage aux 288 fins de pas communes de J2. Il compare aussi l'état de minuit figé, la veille reconstruite avec les seules informations disponibles à minuit, et pour le soutirage la dernière lecture reçue. Le maximum de pression est pris sur 566 nœuds à chaque instant. Les comparaisons à ces dates ne couvrent pas les extrema entre deux observations.

Ces essais restent synthétiques, sur une nomination et deux commandes. Ils ne mesurent ni l'erreur relative à des données terrain, ni l'optimalité d'un plan général, ni l'écart à SIMONE.

[Reproduction](reproduction.md) · [Provenance](provenance.json) · [Tests du banc](test_scenarios.py) · [Tests des résultats](test_preuves.py)
