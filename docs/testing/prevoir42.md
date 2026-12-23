# R12 D03 · Prévision horaire causale sur ODRÉ

**Le candidat est refusé dans les 28 comparaisons série et scénario.** En réception horaire, il dépasse l’erreur de la persistance et celle de la veille sur chacune des cinq séries complètes. Les références simples restent préférables sur cette réserve.

L’essai prévoit la consommation agrégée du créneau d’une heure qui commence à l’émission. Les valeurs sont exprimées en MWh PCS à 0 °C par créneau. Il reprend les trois références du [protocole D03](forecast-d03/README.md) et applique les critères de prévision du [registre R12](../plans/plan-implementation-simone.md#registre-des-23-usages). La prévision est disponible en ligne de commande.

## Émettre une prévision

Depuis la racine du dépôt, avec Python 3.11 ou supérieur et les données de fuseaux IANA :

```sh
python3 -B scripts/forecast-d03/prevoir42/cli.py predict mesures.csv \
  --issue 2026-11-12T10:00:00Z
```

Le CSV contient une série, avec exactement les colonnes `debut_utc,reception_utc,mwh`. Le début du créneau est une heure entière en UTC. La réception peut être fractionnaire et doit arriver au plus tôt à la fin du créneau. Les doublons et les valeurs non finies ou négatives sont refusés. Les valeurs reçues après l’émission sont ignorées. L’ordre des lignes est libre.

```csv
debut_utc,reception_utc,mwh
2026-11-12T07:00:00Z,2026-11-12T09:00:00Z,987.5
2026-11-12T08:00:00Z,2026-11-12T10:00:00Z,1041.0
```

La sortie JSON donne les quatre prévisions et leurs bornes, le début et la fin de la cible, la dernière mesure reçue, le mode utilisé et les dernières réceptions de mesure et de calage utilisées par chaque méthode. Une prévision ou des bornes absentes valent `null`. L’historique court de l’exemple autorise le repli sur la persistance, sans intervalle. Prévoir au moins six semaines d’observations pour alimenter les profils et le calage. Le calendrier repose sur l’heure locale de Paris. Les heures civiles doublées ne servent jamais d’ancre saisonnière. Le modèle utilise les week-ends et les jours fériés fixes du calendrier D03.

La méthode robuste prend la médiane des observations disponibles les plus récentes, jusqu’à douze, dans les 42 derniers jours, à la même heure civile et avec un type de jour comparable. Au besoin, elle élargit la recherche par type de jour, puis utilise la persistance si la dernière valeur est âgée de 24 h au plus. Elle ajoute la médiane des huit résidus les plus récents, avec au moins quatre échantillons couvrant au plus 24 h. Le terme est borné à ±35 % du profil, atténué avec une demi-vie de 48 h après quatre heures sans mesure et supprimé au-delà de 96 h. Le candidat s’abstient après sept jours sans mesure. Les méthodes de référence affichent leur propre disponibilité et la fraîcheur des entrées.

À chaque émission, l’intervalle empirique de niveau nominal 90 % utilise les erreurs absolues déjà reçues, avec au moins 48 erreurs sur 28 jours glissants. Le programme mémorise la prévision émise avant d’intégrer son résidu. La borne basse est ramenée à zéro si nécessaire. Les conditions de dépendance temporelle, de changement de niveau et de données manquantes limitent la couverture observée.

## Campagne de novembre 2026

Le [plan figé](../../scripts/forecast-d03/prevoir42/plan.json) fixe les régimes, le calendrier, les seuils et les critères avant l’ouverture des valeurs de novembre. La campagne utilise les trois jeux publics de [distribution nationale](https://odre.opendatasoft.com/explore/dataset/conso-jour-nat-eldgrd-grt/), [distribution régionale](https://odre.opendatasoft.com/explore/dataset/courbe-de-charge-eldgrd-regional-grtgaz-terega/) et [centrales](https://odre.opendatasoft.com/explore/dataset/conso-horaire-cccg-nat/). Elle ajoute la Bretagne et le Grand Est, deux trajectoires hors Teréga absentes des comparatifs D03 précédents. Les lignes incomplètes, provisoires ou ambiguës au changement d’heure sont exclues par le lecteur D03. Les 720 émissions du mois sont conservées par série, y compris si aucune valeur ne permet d’évaluer la prévision.

- **Chronologie.** Amorce en juillet 2026, sélection de la meilleure référence simple sur septembre et octobre, vérification hors sélection en novembre. En sélection, une méthode de référence doit couvrir au moins 95 % des cibles reçues au premier minuit de novembre. Les références retenues sont classées sur leur intersection. Les prévisions de novembre continuent à intégrer les mesures au fur et à mesure des réceptions simulées. Le seuil de pointe est le 95e centile du niveau horaire de 2025, fixé séparément pour chaque série. Les deux jours atypiques sont les 1er et 11 novembre.
- **Références.** Persistance de la dernière mesure reçue, même heure civile la veille, même heure civile la semaine précédente. Le score de chaque comparaison porte sur les seules paires cible, référence et candidat disponibles. Chaque dénominateur est publié. En réception différée, la veille stricte peut être indisponible par construction.
- **Réception et pertes.** Réception deux heures après le début du créneau ou 24 h après la fin de la ligne publique. Chaque régime est rejoué avec deux suppressions permanentes de mesures, de 12 h et de 72 h, dont les cibles restent dans le score si elles sont présentes dans les exports. Les scores pendant la perte et sur les 48 h suivantes sont conservés. Les heures de réception chez le producteur ou dans une station de conduite sont inconnues. Le portail indique une cadence mensuelle pour la distribution régionale. Les deux délais simulés représentent le rejeu de télémesures éventuelles.
- **Témoins négatifs.** Pour chaque série, remplacer les valeurs dont la réception excède la date de coupure par `5 × valeur + 500`, puis refaire le même calcul après les avoir toutes supprimées. Les points, bornes, réceptions et abstentions doivent rester identiques jusqu’à la coupure du 11 novembre. Les tests ajoutent le profil périodique exact, la réception à l’instant inclusif d’émission, le retard, l’heure civile répétée et l’abstention sur mesure périmée.
- **Décision.** Exiger, par série et scénario, 95 % de cibles sur la grille et 95 % de prévisions appariées avec la référence parmi ces cibles. Le candidat doit réduire strictement l’erreur absolue moyenne totale. L’erreur ne peut pas augmenter en pointe, les jours atypiques ou pendant les pertes. Il faut au moins vingt paires en pointe et une couverture globale d’au moins 85 %, avec des intervalles sur au moins 95 % des cibles. Les critères sont des seuils de l’essai sur agrégats, sans garantie statistique ou d’exploitation.

## Résultats sur la réserve

Pour les cinq séries complètes, le tableau donne la MAE sur les 720 heures de novembre 2026 avec réception horaire. La veille désigne la même heure civile la veille. Les valeurs sont en MWh PCS par créneau d’une heure.

| Série | Persistance | Veille | Candidat | Couverture du candidat |
| --- | ---: | ---: | ---: | ---: |
| Distribution hors Teréga | 3 905,4 | 3 409,1 | 5 102,7 | 88,2 % |
| Île-de-France | 879,6 | 897,4 | 1 455,3 | 88,3 % |
| Bretagne | 220,8 | 259,5 | 284,7 | 81,5 % |
| Grand Est | 493,4 | 476,2 | 747,5 | 88,6 % |
| Centrales | 892,3 | 2 190,7 | 2 742,1 | 88,5 % |

Le candidat bat la référence sélectionnée sur sept des vingt cas complets en MAE totale. En Bretagne avec réception horaire, l’erreur passe de 373,9 à 283,2 MWh sur les 714 paires avec le profil de la semaine précédente. La couverture tombe sous 85 % et aucune heure ne franchit le seuil de pointe. Dans le Grand Est, les 27 pointes horaires font passer l’erreur de 437,9 à 978,4 MWh face à la veille. Les centrales comptent 252 pointes et l’erreur y passe de 605,7 à 2 294,3 MWh face à la persistance. La distribution hors Teréga, l’Île-de-France et la Bretagne comptent respectivement quatre, neuf et zéro pointes en régime horaire sans pertes, sous les vingt paires requises.

Avec réception différée, toutes les comparaisons avec la veille stricte ont zéro paire. La référence sélectionnée est la semaine précédente pour les sept séries. Sans pertes, le candidat réduit la MAE de cette référence sur quatre des cinq séries complètes. En Bretagne, la MAE augmente de 373,9 à 394,3 MWh sur 714 heures appariées. En Grand Est, la couverture est de 82,2 %. La distribution hors Teréga, l’Île-de-France et les centrales dépassent l’erreur de la référence sur les deux jours atypiques pris ensemble. La comparaison directe avec la persistance reste accessible dans les scores.

Sur les cinq séries complètes, le candidat émet aux 84 heures des deux pertes, dans chacun des deux régimes. En réception horaire, la veille fournit 36 paires sur ces 84 heures. Face à la référence sélectionnée, l’erreur pendant les pertes augmente pour la distribution hors Teréga, l’Île-de-France, le Grand Est et les centrales. En réception horaire, les centrales passent de 936,5 à 5 967,3 MWh et la Bretagne de 320,4 à 241,9 MWh. Les verdicts considèrent aussi la couverture, les pointes et les dénominateurs du mois.

L’export de novembre ne fournit aucune ligne définitive pour la distribution Teréga nationale ni pour la composante Teréga de l’Occitanie. Pour ces deux séries, les six seules cibles de la grille proviennent du dernier jour gazier d’octobre. Le modèle s’abstient lorsque la dernière donnée dépasse sept jours. Leurs 714 heures sans cible sont comptées dans chaque scénario. Les témoins de retrait et de mutation sont informatifs sur les cinq autres séries et préservent les 410 émissions comparées par série, avec 481 ou 487 mesures futures effectivement modifiées ou supprimées. Les deux séries à six cibles n’ont aucune mesure tardive dans ce témoin.

L’audit indépendant a relu 20 160 émissions. Il vérifie l’unicité des créneaux, la non-utilisation des réceptions futures, les heures masquées et les erreurs appariées du journal. Sous deux CPU partagés dans Docker, les p95 de calcul étaient compris entre 40 et 490 µs pour le candidat, entre 12 et 123 µs pour les trois références ensemble et entre 53 et 649 µs pour le cycle chronométré avec ingestion. Le maximum du cycle était de 3,30 ms.

## Reproduire

Les trois exports historiques de 2023 à 2025 et les exports de janvier à octobre 2026 sont ceux du [protocole D03-26](forecast-d03/resultats26.md#reproduire-sans-modifier-le-gel). Avec leurs chemins absolus dans `HIST` et `INTER` et un chemin hors dépôt dans `PREUVE`, exécuter :

```sh
S=scripts/forecast-d03/prevoir42
mkdir -p "$PREUVE"
python3 -B -m unittest discover -s "$S" -v
python3 -B "$S/cli.py" fetch "$PREUVE/novembre"
python3 -B "$S/cli.py" evaluate "$HIST" "$INTER" "$PREUVE/novembre" "$PREUVE/rejeu"
```

La commande `evaluate` vérifie les empreintes des neuf exports, enregistre `scores.json` et `previsions.jsonl.gz`, puis renvoie `0` si tous les critères passent ou `1` en cas de refus. Une erreur de lecture ou de contrat renvoie `2`. Employer des répertoires neufs pour le téléchargement et le rejeu afin de préserver les traces. La performance se mesure selon le [budget CPU partagé](cpu-budget.md). Les temps par émission excluent le chargement, l’écriture des preuves et le calcul des scores. Le temps d’ingestion est relevé séparément, de même que le calcul du candidat et des trois références. Les mesures sont indicatives.

Le modèle n’utilise aucune météo, nomination, mesure de pression ni donnée à un point de livraison. Les exports définitifs servent à l’évaluation avec des réceptions simulées. L’horizon couvre le prochain créneau uniquement.

Les empreintes de l’extraction utilisée et de ses preuves sont conservées ci-dessous. Le téléchargement d’un export révisé peut produire des octets différents. Pour reproduire cette campagne à l’identique, utiliser la copie d’archive correspondant aux trois empreintes. Le journal est reproductible à environnement Python et compression identiques. Les temps de calcul dans les scores varient d’un rejeu à l’autre.

| Pièce | SHA-256 |
| --- | --- |
| `novembre/centrales.csv` | `501c679ae1c83e6f12c3db16600e6959b79e9920cf7f1462821fd1f8714bae6e` |
| `novembre/distribution.csv` | `c7c9205ed4808c8161707bf880a6f68f6938c33c9d20f3f060d51435e1cbb817` |
| `novembre/regional.csv` | `b33092ef3285c9e82e0e3e7008e9d0345beff09aa4e01201c7028c66a7718bd7` |
| Manifeste du gel | `6231de4feb2c907a40de731becf6ee4a99c4df074df4f61bbbc99f80602f70c8` |
| Journal compressé | `4befe950504223bc3bba02b14d49349c680ca619adc4f55f8f9f80fc58dc36f2` |
| Scores de la première campagne | `9f18dbc445f09c96d0da1f816516fa2f6fb97e7113423c1940bb98e2bac4a46d` |

## Repli par sélection en ligne sur une seconde réserve

La seconde méthode choisit pour chaque émission parmi persistance, veille et semaine. Pour comparer les méthodes actuellement disponibles, elle ne prend que les créneaux des sept derniers jours où ces méthodes avaient émis une prévision et où la consommation est déjà reçue. Le choix minimise l’erreur absolue moyenne avec au moins 48 erreurs communes. En dessous de ce seuil ou en cas d’égalité, l’ordre est persistance, veille, semaine. Au-delà de 48 heures sans donnée et en présence d’une autre référence, la persistance sort de la sélection. Après sept jours sans donnée, le repli s’abstient. L’intervalle empirique de 90 % est calé sur les erreurs déjà reçues du repli émis.

La [seconde réserve figée](../../scripts/forecast-d03/prevoir42/repli-plan.json) couvre les 744 heures de décembre 2022. L’export va de janvier 2021 à décembre 2022. Les données de 2021 fixent le seuil de pointe. L’amorce débute en août 2022 et la meilleure référence fixe se choisit sur octobre et novembre 2022. Les deux dates atypiques sont les 25 et 31 décembre. Les délais simulés, les durées des pertes et les critères de décision sont repris de la première campagne. Les règles du repli ont été figées avant lecture des fichiers 2021–2022, après examen des résultats de novembre 2026.

Le premier rejeu renvoie le code `2` et s’arrête à la lecture sur une incohérence entre la somme horaire et le total journalier pour les Pays de la Loire le 29 juin 2021. Cette région ne figure pas dans le plan. Le rejeu projeté renvoie le code scientifique `1`. Il utilise une projection de l’export régional sur les seuls couples opérateur et région fixés dans le plan. La ligne rejetée, les exports sources et leurs empreintes sont conservés. Les valeurs des séries évaluées et les critères du lecteur restent intacts. Le contrôle des totaux s’applique à toutes les lignes de la projection. Avant l’ouverture des scores, le journal a été complété pour inclure la dernière réception utilisée dans le classement des références. Les règles de sélection et les seuils restent ceux du plan initial. Les deux gels sont conservés.

### Résultats de décembre 2022

**Le repli franchit les critères dans trois cas sur 28 et échoue au critère global.** Il améliore la MAE de la référence sélectionnée sur 21 cas. En réception horaire sans pertes, seuls Teréga et Bretagne passent. En réception différée sans pertes, seules les centrales passent. Les 14 cas avec pertes sont refusés. Les sept séries contiennent chacune 744 cibles et le repli produit une valeur pour chacune des émissions.

| Cas accepté | Référence sélectionnée | MAE de référence | MAE du repli | MAE en pointe réf. → repli | Couverture du repli |
| --- | --- | ---: | ---: | ---: | ---: |
| Teréga, horaire | Veille | 410,61 | 410,36 | 966,66 → 966,66 | 88,3 % |
| Bretagne, horaire | Persistance | 230,23 | 225,55 | 355,08 → 330,30 | 90,3 % |
| Centrales, différée | Semaine | 3 501,73 | 1 790,61 | 1 938,02 → 1 885,38 | 94,8 % |

Ces trois comparaisons comptent chacune 744 paires. Leurs pointes en comptent respectivement 32, 103 et 272. Les différences de MAE sont mesurées en MWh PCS par créneau d’une heure. En réception différée sans pertes, l’Île-de-France illustre le critère de pointe. La MAE générale baisse de 3 943,3 à 2 825,0 MWh face à la semaine précédente. Sur 97 pointes, l’erreur monte de 3 659,1 à 3 775,0 MWh. La couverture globale vaut 74,3 %. Sur l’ensemble des scénarios, 20 couvertures sont sous le minimum de 85 %.

Pendant les pertes, l’erreur du repli dépasse celle de la référence dans neuf cas sur quatorze. En Bretagne avec réception horaire, elle passe de 626,4 à 912,0 MWh sur les 84 paires avec la persistance. La distribution hors Teréga améliore l’erreur en perte avec réception différée, de 19 700,2 à 17 331,9 MWh sur les 84 paires avec la semaine. Certaines références saisonnières disparaissent avec les pertes. Les cas qui les sélectionnent peuvent n’avoir que 660 paires au lieu de 744, sous les 95 % exigés. Chaque verdict tient aussi compte du risque de pointe, de la couverture et des jours atypiques.

L’audit indépendant a relu 20 832 émissions. Les sept témoins négatifs conservent leurs 361 sorties jusqu’à la coupure, avec 505 à 511 valeurs futures modifiées ou supprimées par série. Sous deux CPU partagés dans Docker, le p95 du calcul incrémental propre au repli va de 127 à 482 µs selon le cas. Le maximum relevé vaut 24,94 ms. Ce temps inclut la réception des erreurs et le choix de la référence. Le calcul des références elles-mêmes est mesuré dans la première campagne.

Les séries nationales et régionales se recouvrent. Les deux réserves portent sur des dates disjointes et les méthodes ont des critères d’essai communs. Les résultats restent propres aux agrégats, aux fenêtres et aux délais simulés. Ils ne constituent ni un essai à un point de livraison ni une validation en exploitation.

Le même CSV qu’en première campagne permet d’émettre avec le repli :

```sh
python3 -B scripts/forecast-d03/prevoir42/repli.py predict mesures.csv \
  --issue 2022-12-12T10:00:00Z
```

Pour reproduire la seconde réserve, créer un répertoire `BRUT` avec les exports de 2021 et 2022 des trois jeux précédents. Utiliser l’API CSV ODRÉ de chaque jeu avec les paramètres ci-dessous. Le dossier `BRUT` doit contenir `distribution.csv`, `regional.csv` et `centrales.csv`. Comparer les empreintes des fichiers bruts au relevé de la campagne.

```sh
mkdir "$BRUT"
while read -r fichier dataset; do
  curl --fail --silent --show-error --get \
    --data-urlencode "where=date >= date'2021-01-01' and date < date'2023-01-01'" \
    --data-urlencode 'order_by=date,operateur' --data-urlencode 'use_labels=false' \
    "https://odre.opendatasoft.com/api/explore/v2.1/catalog/datasets/$dataset/exports/csv" \
    --output "$BRUT/$fichier.csv"
done <<'ODRE'
distribution conso-jour-nat-eldgrd-grt
regional courbe-de-charge-eldgrd-regional-grtgaz-terega
centrales conso-horaire-cccg-nat
ODRE
(cd "$BRUT" && sha256sum centrales.csv distribution.csv regional.csv > source.sha256)
S=scripts/forecast-d03/prevoir42
python3 -B "$S/repli_sources.py" "$BRUT" "$PREUVE/projection-2022"
python3 -B "$S/repli.py" evaluate "$PREUVE/projection-2022" "$PREUVE/rejeu-2022"
```

| Pièce | SHA-256 |
| --- | --- |
| Manifeste du gel initial du repli | `08f77f5c4a22c44d41b728845f66623625f99bdbafe2e08d5d8f5e5e913d1ae5` |
| Manifeste du gel du rejeu projeté | `4d84b87cb2925db37a822a266867079ec0822e5c92e7ce127aaf211dcc58b80c` |
| Export centrales brut | `a8636097975c06e230ce06c9c00fc5ae8127f078c7c510631d2f3180dd4e5323` |
| Export distribution brut | `a3fa1afa038b21ef94f10375c1b776e3a172dd24187a8058fc78b5bf9daa587d` |
| Export régional brut | `d1ed540c51534201ae21c78abc4c85240d18933a0089cb87109f02f6c604118d` |
| Export régional projeté | `ab4681f11825529fe9157eabdbf873a1be0bae87b8fac5610916d45399bcb7f1` |
| Journal compressé du repli | `0c4bd813481ce4d69f1b81e45b89acd07191eedc161412913a7e0ce2363d73a8` |
| Scores du repli | `b5db6e2ec64f9a5b02f0ba7a4d5362568fcdbcfbcc87b7f778c8e735ef70c0b3` |
