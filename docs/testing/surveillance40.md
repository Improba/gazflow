# R12 à R15 sur une seule horloge

[Suite du banc](surveillance42/README.md) · Le nouveau scénario sépare la première réception de son acquittement sur disque et ajoute des voies de contrôle. Les horloges de publication diffèrent. Les résultats ci-dessous restent ceux de l’essai en mémoire.

## Protocole avant première exécution

Trente minutes D01 synthétiques. La clôture de la mesure a lieu à 5 s incluses, la période de validité à 60 s incluses et la file contient trois messages. D04 dispose de 500 ms par cycle et de cinq minutes de prévision. Il compare le débit prévu de la veille à 75 % de ce débit, sur une conduite à 5 995 000 Pa absolus de minimum aval. Aucune variante avec défaut de bilan supérieur à 0,001 kg ne doit être proposée. R14 garde 0,30 kg/s, deux confirmations, 1000 Pa de garde et les bornes du témoin sur inventaires indépendants.

| Minutes incluses | Vérité du scénario |
|---|---|
| 2 à 4 | Perte amont de 0,85 kg/s, inventaire aval manquant à 3 et 4, collecteur interrompu |
| 6 à 8 | Biais de sortie isolé de -1 kg/s |
| 9 | Débit de sortie reçu à 5,001 s |
| 10 à 12 | Perte aval de 0,90 kg/s et accusé perdu à 11 |
| 14 à 16 | Perte amont de 0,85 kg/s entièrement masquée |
| 19 à 21 | Biais commun des deux sorties de -1 kg/s |
| 23 à 26 | Perte amont de 0,85 kg/s pendant une panne de calcul |
| 27 et 28 | Écart de pression de 3000 Pa |

Pour chaque perte, compter la première alarme dans la fenêtre, y compris ambiguë. Délai visé de 120 s depuis la première fin d'intervalle touché, à la détection et chez le destinataire séparément. Viser zéro faux positif et compter chaque minute négative. Vérifier la reprise sans perte de message ni doublon au collecteur et le gel du passé. Conserver les échecs de qualification et les distinguer des tests de non-régression.

## Résultat initial

**Deux pertes repérées sur quatre, aucune reçue en 120 s.** L’épisode de biais commun produit une fausse alarme pendant deux des 17 minutes sans perte. Les deux détections réelles et le faux positif forment trois épisodes distincts. Le rappel vaut 2/4 et la précision par épisode 2/3. Sur les 30 minutes, le bilan conduit à 18 abstentions, 7 minutes sans anomalie de masse détectée, 2 alertes de localisation ambiguë et 3 alertes de section unique, dont les deux fausses.

| Perte | Détection | Publication après détection | Au collecteur | Depuis le début du premier intervalle |
|---|---:|---:|---:|---:|
| Amont, 2 à 4 | 65 s, ambiguë | 85 s | 150 s | 210 s |
| Aval, 10 à 12 | 125 s, aval | 2 s | 127 s | 187 s |
| Amont, 14 à 16 | Aucune, inventaires absents | | | |
| Amont, 23 à 26 | Aucune, confirmation interrompue | | | |

Sur 364 arrivées, une répétition et une correction sont journalisées. La mesure de sortie à la minute 9 arrive 1 ms après la clôture. Il manque ensuite un bilan à la minute 10, ce qui décale la confirmation à 12. La correction arrive après 95 s. Le débit instantané manque à 4 et la pression d’entrée de 10 n’est reçue qu’après 600 ms, trop tard pour D04. La minute 24 est traitée avec 96 s de retard et déclarée périmée. À la minute 25, les stocks reviennent. À 26, un seul bilan consécutif dépasse la garde.

La simulation fournit 27 estimations de pression aval sur 30, avec une erreur maximale de 10,006 Pa arrondie par excès. Sur les 26 prévisions à une minute avec vérité disponible, l’erreur absolue moyenne vaut 43/26 soit 1,654 kg/s pour la veille et 6/26 soit 0,231 kg/s pour la persistance. La pointe de la veille ne se reproduit pas. Le tableau JSON `one_minute_errors_kg_s` contient la minute d’émission puis les deux erreurs absolues. La comparaison emploie la demande réelle du générateur, y compris quand son instrument manque.

La décision hydraulique produit 18 propositions nominales, 9 réduites et 3 indisponibilités. La réduction demandée à la minute 0 prévoit 13,5 kg/s à la minute 5 au lieu des 18 kg/s de la veille. À 11, la proposition nominale prévoit 10 kg/s à 12 contre une demande de 13 kg/s. Sur le premier passage, le plus grand écart absolu de bilan vaut 1,48 × 10⁻¹² kg et le cycle D04 le plus lent dure 9,55 ms arrondies par excès, en profil de développement sur un conteneur limité à deux CPU.

Après saturation, reprise et perte de l’accusé de la minute 11, **30 reçus uniques sur 30** sont présents dans l’ordre. Le collecteur marque les propositions 1 à 3 comme périmées. La détection et la publication dépassent donc chacune leur cible sur au moins une perte malgré la continuité du journal.

## Fonctionnement et limites

Le [module Rust](../../back/crates/gazflow-study/src/surveillance.rs) lit une archive D01 comportant dix voies synthétiques. Le registre accepte désormais les stocks en kilogrammes. Deux horloges distinctes sont enregistrées par événement, mesure et arrivée UTC. Les moyennes portent exactement sur les 60 secondes précédentes. Les échantillons de pression et de stock sont ponctuels. Les écarts-types D01 servent à l’estimateur, les bornes absolues du banc R14 sont spécifiées séparément.

- **R12.** Chaque minute, le débit instantané et la pression d’entrée reçus à l’instant nominal alimentent D02. La pression aval de contrôle reste cachée à cet estimateur. Les deux sondes aval sont ensuite utilisées par R14. La prévision D04 prend les mesures de la veille déjà reçues. Une correction tardive entre au journal sans modifier un résultat émis.
- **R13.** Chaque nouveau cycle compare deux transitoires de cinq minutes à partir de la reconstruction courante. La variante nominale reste prioritaire lorsque les deux trajectoires sont complètes et qu’elle satisfait le plancher aux instants calculés. À défaut, le service peut proposer une réduction, ou constater qu’aucune des deux variantes ne convient. Toute trajectoire incomplète ou hors tolérance de bilan suspend la proposition. Les deux essais et leurs entrées restent consultables après reprise. Une proposition périmée arrive sans consigne. Les débits proposés ne pilotent aucun équipement. Une réduction dégrade le service livré. Ce témoin court n’établit ni la faisabilité du plan J/J+1, ni le gel des pas sur réseau actif, ni une validation humaine.
- **R14.** Cinq secondes après la mesure, le détecteur utilise les données reçues à cette échéance et la prévision nominale de la minute précédente. Un débit manquant, hors fenêtre ou de mauvaise qualité invalide sa section. Les deux mesures de sortie doivent être présentes et compatibles à 0,05 kg/s près. En cas de conflit, l’aval est indisponible. Une perte confirmée et localisée désigne une section candidate. L’origine physique du résidu reste inconnue. Une confirmation avec plusieurs sections candidates est ambiguë. Une information incomplète ou un dépassement non confirmé entraîne une abstention. Un gain de masse inexpliqué entraîne aussi une abstention. Il s’agit d’un bilan dont la borne haute, résidu plus demi-largeur, reste sous −0,30 kg/s, et qui révèle une incohérence de comptage ou de stock. Cette règle, ajoutée après l’audit des études (E-01), ne modifie aucun verdict des bancs 40, 42, 45, 46 et 47. Les seuls gains de ce type apparaissent dans les essais `middle-meters`, à des minutes déjà en alarme ou en abstention. La dérive de pression et l’indisponibilité restent des alarmes séparées.
- **R15.** Les trois premiers messages non acquittés saturent la file. Une tentative supplémentaire ne consomme aucune mesure. La reprise relit le curseur D01 et les trames conservées afin de reconstruire les confirmations sans recalcul hydraulique du passé. Un créneau de plus de 60 s de retard reste visible comme indisponible. Le collecteur de test vérifie l’empreinte des envois répétés et garde la première date de réception. L’instantané JSON et son empreinte détectent une altération accidentelle. Le collecteur reste en mémoire et seule l’instance productrice redémarre. Le stockage de tout le préfixe et sa relecture ont un coût croissant. Le protocole ne couvre ni l’écriture durable sur disque, ni la récupération d’un collecteur perdu, ni la sécurité ou la redondance d’un service en exploitation.

Les [observations](../../back/crates/gazflow-study/examples/surveillance40/scenario.rs) sont construites par bilan discret sur deux volumes, avec des inventaires indépendants de D04. La pression de contrôle suit la même loi analytique que D02. La variation de masse, les pertes et les biais sont injectés dans les comptes d’intervalle. Ce montage ne simule pas la propagation physique d’une fuite. Les chiffres caractérisent le logiciel sur un scénario synthétique unique. Les horloges et les pannes sont simulées, seul le coût du cycle hydraulique est chronométré sur machine.

## Reproduire

Depuis la racine du dépôt, sur un environnement Docker préparé, lancer les six tests d’intégration puis [l’exemple](../../back/crates/gazflow-study/examples/surveillance40.rs).

```bash
docker compose run --rm --no-deps back cargo test --locked --offline -p gazflow-study --test surveillance40
docker compose run --rm -T --no-deps back cargo run --locked --offline -p gazflow-study --example surveillance40 > surveillance40.json
```

Le JSON conserve le journal des arrivées, tous les cycles, les verdicts, les reçus et la notation séparée. Le temps de calcul D04 varie à chaque exécution, ainsi que l’empreinte des messages qui l’incluent.

## Seconde stratégie, critères fixés après le premier essai

Garder le résultat initial et ses seuils. Tester sur les mêmes trente minutes deux ajouts indépendants. D’abord, un collecteur miroir reçoit les mêmes messages 2 s après le calcul, même lorsque le collecteur principal est inaccessible. Il ne libère aucune place sur la file principale. Ensuite un compteur tiers de livraison, disponible après 3 s, doit corroborer au moins une des deux voies locales. Un désaccord entre voies présentes impose une abstention sur cette section. Ne pas traiter la disparition d’une voie locale comme une cause de désaccord si l’autre voie et la livraison concordent.

Avant exécution de la seconde stratégie, prévoir une contre-épreuve neuve à débit moyen de 11 kg/s, stocks constants, avec des épisodes de trois minutes séparés par des minutes neutres. Évaluer une perte aval de 0,9 kg/s avec compteur tiers valide puis manquant, un biais des deux sorties locales et un biais commun des trois voies. Ce dernier doit montrer la limite d’identification si les observations transmises sont identiques à celles d’une perte. Garder visible toute fausse alarme. Une perte sans observations ne doit pas recevoir de localisation.

## Résultat avec contrôle à la livraison et collecteur miroir

**Deux alertes reçues en 67 s sur quatre pertes, dont une ambiguë.** Les deux autres restent sans alarme. Le tableau distingue le rôle de l’information supplémentaire de celui du second destinataire. Le délai part de la fin du premier intervalle perturbé. En remontant au début de cet intervalle, 67 s deviennent **127 s**.

| Stratégie et destinataire | Perte à 2 | Perte à 10 | Pertes reçues sous 120 s | Minutes de fausse alarme | Minutes d’abstention |
|---|---:|---:|---:|---:|---:|
| Initiale, principal | 150 s | 127 s | 0/4 | 2/17 | 18/30 |
| Compteur tiers, principal | 150 s | 67 s | 1/4 | 0/17 | 20/30 |
| Compteur tiers, miroir | 67 s | 67 s | 2/4 | 0/17 | 20/30 |

À la minute 3, le miroir reçoit le diagnostic ambigu après 2 s de publication, contre 85 s pour le principal. À 9, le compteur de livraison corrobore la seule voie locale disponible. Le bilan à 10 et la confirmation à 11 deviennent possibles. À 19, 20 et 21, l’écart entre le compteur et les deux mesures locales empêche toute conclusion aval. Le bilan aval reste aussi indisponible au premier point de reprise. Les abstentions supplémentaires sont le coût de ce contrôle. La panne du calcul à 24 prive les deux destinataires d’une confirmation. Un arrêt prolongé du principal bloquerait encore la file au quatrième message.

La variante ajoute trente mesures et un second envoi par créneau. Les deux destinataires reçoivent chacun trente messages avec les mêmes empreintes par minute. La reprise du producteur conserve la confirmation et la date du premier reçu à 11. Le miroir ne reçoit aucune proposition périmée. Cette comparaison suppose une deuxième voie disponible et des erreurs indépendantes pour la mesure de livraison. Les deux lecteurs partagent le même environnement de test.

### Contre-épreuve sur vingt minutes distinctes

Les stocks sont constants. Le débit moyen entrant vaut 11 kg/s. Le débit ponctuel en fin d’intervalle ne renseigne pas sur sa moyenne.

| Minutes | Vérité et mesures | Résultat par minute |
|---|---|---|
| 1 à 3 | Perte aval de 0,9 kg/s, trois sorties à 10,1 kg/s | Abstention, puis deux alarmes aval |
| 6 à 8 | Même perte, aucune mesure du compteur tiers | Trois abstentions |
| 11 à 13 | Aucune perte, sorties locales à 10,1 kg/s et livraison à 11 kg/s | Trois abstentions pour conflit |
| 16 à 18 | Aucune perte, les trois voies sous-estiment le débit de 0,9 kg/s | Abstention, puis deux fausses alarmes aval |

Le test compare les trames de bilan et les résidus aux minutes 2 et 17. Ils sont identiques. Une alarme de bilan justifie ici la vérification d’une section et de ses instruments. Elle ne permet pas de confirmer une fuite. La seconde trajectoire conserve une perte manquée et un épisode de fausse alerte malgré le compteur tiers. Les créneaux d’amorçage, d’attente de confirmation et de retour de mesure restent visibles dans les résultats détaillés.

Le JSON de l’exemple garde le témoin dans `summary`, la comparaison dans `checked.primary` et `checked.mirror`, et les vingt trames supplémentaires dans `counter`. Les [tests intégrés](../../back/crates/gazflow-study/tests/surveillance40.rs) vérifient les trois parcours et les refus sur archive changée, instantané altéré, mauvais intervalle, réémission contradictoire et file saturée.
