# R12 · Observation et prévision sur un profil analytique

Le [registre R12](../plans/plan-implementation-simone.md#registre-des-23-usages) prescrit, en repli de la campagne sur séries publiques, un état hydraulique analytique à capteur caché et une demande périodique sur plusieurs journées de 24 h. Cette recette utilise le modèle de [D01](replay-d01.md), la configuration de [D02](estimation-d02.md), les méthodes de [D03](forecast-d03/README.md) et les limites du banc [D04](anticipation-d04-protocole.json). Aucun fichier de mesure public ni jeu déjà ouvert n'est lu.

**Cinq réussites sur cinq avec la protection en cas de conflit.** La fenêtre
d’origine satisfait deux réalisations. L’erreur maximale sur les cinq
passe de 376,56 à 140,91 Pa. Cette comparaison porte sur la pression
d’une conduite simulée. Elle ne modifie pas le [refus sur le débit G3](../science/validation/series/h2-simnet-transfert/README.md).

## Profil et déroulement

Le [test Rust](../../back/crates/gazflow-study/tests/r12_periodic_fallback.rs) génère 4 320 états à la minute, sur trois jours physiques. La phase de départ est avancée de 173 min et le bruit de pression utilise la graine 913. Les mêmes fonctions périodiques prescrivent le débit aval et la pression amont. L'oracle calcule ensuite la pression à chaque position avec la relation analytique quadratique de D01. L'archive D01 remise à l'estimateur et au prévisionniste contient l'amont, le milieu et le soutirage dans leurs révisions livrées. Elle ne contient aucune série aval de pression. Le code de comparaison reçoit séparément la vérité aval une fois les estimations ou prévisions émises.

- **D01 et D02.** Le rejeu traite le retard, le doublon, la correction et les trous. Le calage médian reçoit le préfixe de 120 min et reste figé au début de la notation. Les pertes de pression couvrent les minutes 1 800 à 1 805 incluses, les pertes de débit les minutes 2 300 et 2 301. Le biais de +900 Pa apparaît à la minute 2 160. Le contrôle réinstancie aussi l'horloge depuis un checkpoint sérialisé à cet instant et compare le journal et les états suivants. La variante sans aucune ancre de pression expose seulement le débit.
- **D04.** Le modèle reconstruit l'état avec D02 puis lance les variantes nominale et +40 % pour 15 et 60 min. Le cas périodique sans bruit exécute 47 émissions horaires à partir de la 24e heure, jusqu'à la 70e heure incluse. Le code vérifie pour chaque nœud du profil la correspondance avec la mesure D01 de la même minute de la veille, son identifiant et sa disponibilité à l'émission. Une modification artificielle de cible et une correction tardive laissent l'émission initiale identique. Une émission suivante utilise la correction dès réception. Le parcours de refus appelle la même API avec une archive dégradée. Il vérifie l'âge inclusif de 60 000 ms, l'expiration à 60 001 ms, l'absence de pression, le conflit sous biais, la perte de débit et l'historique incomplet. Deux créneaux sautés hors délai de rattrapage restent signalés. Les deux créneaux rattrapés retrouvent les états, historiques et fenêtres du parcours continu.
- **D03.** Un [test Python autonome](../../scripts/forecast-d03/test_r12_periodic_fallback.py) soumet le débit analytique, échantillonné à l'heure sur 38 journées, à l'API D03 existante. Il utilise les paramètres du plan D03 et une période de sélection synthétique du 15 à la fin de décembre 2024. Les valeurs sont reçues deux heures après le début du créneau. La période réservée dure du 1er au 7 janvier 2025 et comporte une variante décalée de +2 kg/s le 1er janvier. Les résultats incluent la meilleure méthode choisie avant la période réservée, avec des scores sur les créneaux communs et les cohortes de pointe. L'essai modifie les étiquettes du 1er janvier et vérifie l'égalité de tout le préfixe d'émissions jusqu'à la première émission de cette date, y compris les intervalles. D03 opère ici sur un débit numérique en kg/s. D04 emploie la référence causale précédente à la minute de sa propre API.

Les critères D02 d'origine restent exécutoires. Les deux méthodes doivent battre la persistance sur l'intersection, couvrir au moins 90 % des pressions aval et rester sous un maximum de 175 Pa pour l'instantané et 300 Pa pour la fenêtre. La fenêtre publie les deux premiers états de la lacune de pression en les signalant. Elle refuse les quatre suivants et les deux états sans débit. Les contrôles D04 conservent 500 ms, 1 000 Pa, 10⁻¹² kg/s et 0,001 kg pour le budget, l'écart de pression nominale, l'écart de demande périodique et le résidu massique. La demande périodique est testée à l'égalité exacte. L'avance ou le retard du premier franchissement nominal est limité à 60 s au pas numérique.

## Résultats

Le témoin R12 confirme le parcours causal de prévision, les refus et la reprise. La fenêtre D02 d'origine échoue au critère maximal sur cette réalisation indépendante. Le seuil et le profil sont conservés.

| D02, pression aval cachée | Instantané | Fenêtre causale | Persistance |
| --- | ---: | ---: | ---: |
| MAE sur 4 191 points communs | 38,018 Pa | 35,171 Pa | 110,277 Pa |
| Biais, toutes restitutions disponibles | +23,653 Pa | +24,852 Pa | +19,384 Pa sur points communs |
| Erreur absolue maximale | 116,748 Pa | **307,959 Pa** | 892,965 Pa sur points communs |
| Couverture de l'intervalle nominal à 95 % | 100 % | 100 % | |
| Demi-largeur p95 | 1 912,064 Pa | 2 723,144 Pa | |
| Restitutions sur 4 200 | 4 192 | 4 194 | |
| Temps p95 par appel, profil de développement | 7,771 µs | 32,042 µs | |

Les deux estimateurs détectent les 2 158 instants de biais où les deux pressions et le débit sont disponibles. La pire erreur à la minute 2 304 apparaît avec une pression fraîche, juste après la perte de débit des minutes 2 300 et 2 301 et toujours sous biais médian. L'estimation vaut 5 992 178,385 Pa, pour une vérité de 5 991 870,425 Pa et une demi-largeur de 700,593 Pa. Aux deux instants sans débit, seule la pression amont peut ancrer le modèle. Le calcul de fenêtre pondère fortement ces ancres à une sonde face aux ancres à deux sondes sous conflit. Le [repli sur l’instantané en cas de conflit](../science/model/d02-fenetre-conflit.md) s’applique à six instants et ramène le maximum à 125,308 Pa sur cette même réalisation, devenue jeu de développement. Les [résultats comparatifs](observation-prevision-r12-developpement.json) comprennent les temps des deux variantes lors d’une seconde exécution.

**Rejeu du 24 décembre 2026.** La fenêtre corrige désormais le carré moyen de ses résidus par `n/(n − 2)`, car la droite consomme deux degrés de liberté. Le rejeu de ce profil ne change que les demi-largeurs de la fenêtre. La demi-largeur p95 passe de 2 707,374 à 2 723,144 Pa (+0,58 %), celle de la minute 2 304 de 695,665 à 700,593 Pa et celle de la minute 4 022 avec repli de 2 415,297 à 2 429,509 Pa. Les erreurs, la couverture, les détections de biais, les six minutes de repli et les verdicts des seuils sont identiques. Le tableau ci-dessus et les résultats comparatifs portent les valeurs rejouées. Le [relevé de référence](observation-prevision-r12-resultats.json) reste celui du premier lancement, avec l’ancienne valeur de 2 707,374 Pa.

D04 produit 188 fenêtres complètes. Les 2 820 nœuds de demande et de pression amont retrouvent exactement le profil indépendant à 24 h. La pression aval des horizons nominaux à 60 min présente une MAE de 0,869 Pa, un biais de +0,110 Pa et un maximum absolu de 1,665 Pa sur 2 820 échantillons. Le bilan massique maximal vaut 4,33 × 10⁻⁹ kg. Les 24 premiers franchissements des fenêtres nominales à 60 min concordent au pas numérique près. La variante de pointe avance ou ajoute deux franchissements parmi les couples d'horizons comparés. Le maximum mesuré sur les 47 cycles continus est 140,472 ms. Les deux tests D04 réussissent.

D03 sélectionne la persistance à la même heure la veille, dont la MAE, le biais et la largeur d'intervalle sont nuls sur les 168 heures périodiques réservées. La persistance de la semaine précédente est aussi exacte. Le 1er janvier perturbé, la méthode sélectionnée présente une MAE de 2 kg/s, un biais de −2 kg/s et une couverture de 0 sur 24. Sur les 24 pointes de la variante, sa MAE atteint 1,167 kg/s et son intervalle couvre 10 valeurs. Les 745 émissions du préfixe sont identiques avec ou sans perturbation future. Le test D03 réussit avec ces constats, y compris le défaut de couverture en jour atypique.

### Une correction réagit-elle à temps ?

La [variante expérimentale](forecast-d03/variation.md) ramène la MAE du
jour perturbé de 2 à 0,25 kg/s et couvre 21 heures sur 24, avec des
intervalles de largeur nulle. Elle arrive trop tard sur une pointe de
trois heures. Sur les [séries ODRÉ](forecast-d03/variation-odre.md), la
MAE des pointes augmente dans neuf cas sur dix. Les décisions initiales
et les prévisions D04 restent inchangées.

## Rejouer

Dans le conteneur backend, depuis `/app/back`, exécuter le test Rust. Dans le dépôt, exécuter le test Python avec la bibliothèque standard.

```sh
cargo test --locked -p gazflow-study --test r12_periodic_fallback -- --nocapture
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s scripts/forecast-d03 \
  -p test_r12_periodic_fallback.py -v
```

Le premier lancement Rust a échoué au critère D02 de la fenêtre. Le test de référence vérifie désormais la reproduction de cet échec à la minute 2 304. Un second test vérifie les seuils initiaux sur le candidat. Pour vérifier seuls les refus, la reprise et la prévision D04, ajouter le filtre `d04_` avant `-- --nocapture`. Le test Rust émet une ligne JSON par section. Le [relevé de référence](observation-prevision-r12-resultats.json) conserve les chiffres non arrondis du premier lancement. Le test Python fournit les quatre méthodes, le seuil de pointe, les dénominateurs et les intervalles évalués. Les mesures de temps de la preuve concernent le profil de développement sous Docker à deux CPU partagés. Elles excluent la persistance sur disque.

## Comparaison D02 sur cinq réserves

Le protocole conserve les seuils, les dénominateurs, la fenêtre de 240 s et les deux restitutions avec diagnostic en début de lacune. Figer le code et les critères avant l’ouverture de cinq couples distincts `graine_u64:phase_minute`. Les phases sont comprises entre 0 et 1 439. Publier l’empreinte SHA-256 du fichier de clés et l’identité de la révision candidate. À l’ouverture, rejouer les deux méthodes sur chaque clé, y compris après un échec. Conserver les lignes JSON des deux politiques avec la position de l’erreur maximale et ses diagnostics. La fenêtre historique publie son verdict sous `window_gate_passes`. Le candidat doit réussir séparément chaque tirage sous les critères initiaux.

```sh
GAZFLOW_R12_RESERVE="$CLE_SCELLEE" cargo test --locked -p gazflow-study \
  --test r12_periodic_fallback d01_d02_ -- --nocapture
```

## Résultats des cinq tirages après gel

Les [relevés complets](observation-prevision-r12-reserves.json) contiennent
les cinq couples, dans l’ordre du tirage. Les deux estimateurs ont traité
les mêmes 4 320 états par réalisation. Aucun tirage n’a été écarté.
Les instants initiaux du calage sont exclus de la notation. Les deux maxima
portent sur les 4 194 sorties de la fenêtre. La moyenne porte sur les
4 191 dates communes à la persistance, à la fenêtre et à l’instantané.
Toutes les erreurs du tableau sont en Pa.

<!-- chiffres:reserves -->
| Tirage | Phase (min) | Maximum initial | Maximum protégé | Erreur moyenne absolue protégée | Persistance |
|---|---:|---:|---:|---:|---:|
| 1 | 930 | 181,14 | 129,10 | 34,89 | 117,89 |
| 2 | 663 | 376,56 | 134,31 | 35,28 | 124,48 |
| 3 | 692 | 360,91 | 140,91 | 35,05 | 124,71 |
| 4 | 1195 | 344,73 | 133,03 | 34,90 | 112,37 |
| 5 | 204 | 127,39 | 127,39 | 35,18 | 110,79 |
<!-- fin:reserves -->

Le [repli en cas de conflit](../science/model/d02-fenetre-conflit.md)
s’active six fois par tirage. Les fenêtres protégées couvrent toutes
les cibles disponibles. Cette couverture à 100 % ne garantit pas
la calibration des intervalles. Les cinq séries modifient phase et bruit
dans la même famille synthétique. Le biais et les interruptions restent
aux mêmes dates. La fréquence des échecs ne se transpose pas à un réseau.
La variante D03 avec un jour atypique conserve sa couverture nulle.

Pour chaque tirage, affecter à `CLE_SCELLEE` la graine décimale du champ
`fixture.seed`, puis le caractère `:` et la phase `fixture.phase_minutes`.
Conserver les entiers de 64 bits sans conversion en flottants.
L’empreinte des cinq chaînes terminées chacune par LF est
`afa886fbc1537daeffae8db174a4cdda387d9c1a16419ff51ea82d85b2fbc384`. Les sources du test,
du dossier `gazflow-study/src` et le verrou Cargo ont été contrôlés
avant et après les exécutions. L’empreinte du relevé de leurs SHA-256 est
`748133ea02bb21209ff6991704c491100d49080aa653b15f968ce07564809199`. Le test reproduit
localement les séries en mémoire. Le code de l’estimateur n’accède
qu’au rejeu des observations. Ces tirages sont désormais connus.

Le rejeu du 24 décembre 2026 avec la fenêtre corrigée par `n/(n − 2)`
utilise les cinq clés publiées, d’empreinte `afa886fb…` retrouvée. Le
tableau ci-dessus est inchangé : maxima, erreurs moyennes et persistance
sont identiques, ainsi que les minutes de repli et les verdicts. Seules
les demi-largeurs de la fenêtre augmentent. La demi-largeur p95 passe
de 2 699,117 à 2 717,755 Pa, de 2 743,553 à 2 758,229 Pa, de 2 701,102
à 2 722,043 Pa, de 2 711,614 à 2 728,708 Pa et de 2 747,027 à
2 764,769 Pa, soit +0,53 % à +0,78 %. Les [relevés complets](observation-prevision-r12-reserves.json)
restent ceux de l’exécution après gel, liés à l’empreinte des sources
d’alors.

Le test en mémoire ne qualifie ni la journalisation persistante du plan approuvé ni un cycle chaque minute pendant trois jours. Le modèle reste une conduite horizontale isotherme quasi stationnaire à vérité analytique imposée. L'incertitude D02 concerne l'état initial et les intervalles D03 la demande à l'heure. La prévision hydraulique D04 n'a pas d'intervalle de confiance probabiliste.
