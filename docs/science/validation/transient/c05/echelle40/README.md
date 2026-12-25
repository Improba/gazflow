# R08 · GasLib-4197 avec commandes et limites dérivées

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

L’étude applique la nomination publique `hot_2476` aux **4 197 nœuds, 4 466 liaisons et 4 292 cellules** de GasLib-4197. Elle mesure les écarts par rapport au CDF et aux valeurs techniques publiées sur tout le réseau. Le 28 dessert `sink_178`. Le 110 et le 100 alimentent en série les quatre sorties du secteur 110, derrière les vannes 413, 421 et 422 fermées. [GasLib-4197 v1](https://gaslib.zib.de/data.html)

## Lecture stricte des données

En lecture stricte, la sélection CDF impose au 28 et au 110 une dérivation interne que le réseau déclare indisponible. `sink_178` n’a aucun autre accès et aucune conduite pour le déstockage. Le secteur de 29 nœuds du 110 ne possède aucune injection et ses trois autres accès sont fermés. La première décision par groupe, avec la 375 ouverte, laisse cinq sorties à soutirage positif sans chemin d’alimentation. Activer les 28 et 110 suffit à rétablir les chemins dans cette approximation de graphe. Ce contrôle ne calcule aucun débit ni aucune pression. L’identifiant `valve_22` du CDF est absent du réseau. [Certificats de coupure](../../../../../../scripts/r08-4197/structural.md) · [Choix minimaux](../repair/README.md)

Sur l’ensemble du corpus, les 2 859 cas sont exclus à l’équilibre ou en cycle journalier avec restitution du stock isolé. Si la période commence avec du stock mobilisable et peut finir avec moins de gaz, 16 nominations `cold` restent indécises au contrôle local de 24 h. Le cas `hot_2476` reste exclu, car son soutirage à la sortie 178 est positif. La qualification de ces 16 cas exige leurs conditions initiales et leurs propres bilans. [Nominations](../../../../../../scripts/r08-4197/nominations.md) · [Autonomie par déstockage](../../../../../../scripts/r08-4197/inventory.md)

## Choix de calcul

Le modèle conserve les gaz par grandeurs globales des onze sources, l’EOS de Papay, 281,15 K, la viscosité fixée à 1,1 × 10⁻⁵ Pa·s, la gravité et le frottement de Colebrook-White. Les 32 sorties injectantes conservent leurs débits et empruntent un gaz source par proximité. Les bornes publiées en volume normal sont converties à la densité normale publiée de la source dont elles relèvent ou, ailleurs, à la densité normale du méthane calculée par GERG-2008 à 273,15 K et 101 325 Pa. La composition des sorties est recalculée par le moteur pour convertir leur nomination. Aucun fonctionnement en compression n’est simulé dans ce cas. [Hypothèses du cas initial](../../../../../../back/crates/gazflow-io/src/v2/gaslib/study.rs)

L’état historique N12 sert d’amorce. On repart de ses fermetures et consignes, puis on essaye onze pressions pour `source_11`, de 45 à 95 bar relatifs par paliers de 5 bar. Les onze résolutions convergent. Les cinq conduites restant hors plafond entre 45 et 65 bar relatifs sont à débit nul dans le même îlot. Le palier de 55 bar relatifs réduit les dépassements à 69 nœuds et 5 conduites. À 45 bar relatifs, des sources et sorties passent sous leurs pressions minimales. Cette recherche est exploratoire et discrète. La [campagne N12](../../../../../../scripts/r08-4197/transit.md) documente les réglages de départ.

À 55 bar relatifs, on ajoute ensuite des consignes aux régulateurs 16, 68 et 85 et on ramène celle du 110 à 27,000 bar absolus. La solution fournit 0,23318699 kg/s au secteur 110 et 0,19758907 kg/s au 28. L’audit ramène les dépassements à 51 plafonds nodaux, 5 plafonds de conduite et 3 minima de débit signé. Une fermeture simultanée des 1 et 2 sans référence supplémentaire est refusée à `innode_1`. Une tentative avec référence explicite est refusée à la zone 689 derrière le 31. Le solveur a émis des diagnostics de factorisation sur certaines tentatives. Ces refus valent pour les réglages et amorces essayés.

La variante retenue ajoute une référence de 69 bar absolus à `innode_2823`, dans un îlot de huit nœuds sans nomination. Elle transmet un débit nul et élimine les cinq dépassements de conduite et sept dépassements nodaux de l’îlot. Le banc ferme les régulateurs 8 et 12, arrête les stations 1, 2, 3, 5, 6 et 7, et modifie les consignes des régulateurs 15, 16, 84, 87 et 91. Les consignes respectives valent 42,0, 43,2, 43,0, 17,2 et 17,5 bar absolus. La tentative qui applique seulement les nouvelles consignes aux 16 et 84, en gardant les mêmes fermetures, est refusée derrière le 31. L’ensemble retenu est explicité dans [les commandes](commandes.json).

| Régime calculé | Plafonds nodaux dépassés | Plafonds de conduite dépassés | Minima de débit dépassés |
| --- | ---: | ---: | ---: |
| Palier intermédiaire, consignes 16, 68, 85 et 110 | 51 | 5 | 3 |
| Commandes retenues, valeurs d’origine | 38 | 0 | 1 |
| Commandes retenues, bornes d’étude | 0 | 0 | 0 |

La pression de `sink_670` vaut 49,4785 bar absolus pour un plafond publié de 13,01325 bar. Le régulateur 1 est en dérivation interne disponible et débite −0,0236975 kg/s, pour un minimum publié nul. Dans l’essai dérivé, le plafond de la première sortie passe à 50 bar absolus et le minimum signé du second appareil à −1 kg/s. Le manifeste couvre **38 plafonds nodaux et une borne de débit**. L’audit distingue en outre 106 écarts de commande ou de sens observé portant sur 85 des 413 groupes CDF sélectionnés, dont les changements sur le 28 et le 110.

| Ouvrage | Débit massique (kg/s) | Pression amont (bar abs) | Pression aval (bar abs) |
| --- | ---: | ---: | ---: |
| 28 | 0,19758783 | 37,47597 | 12,01325 |
| 110 | 0,23318699 | 48,49089 | 27,00000 |
| 100 | 0,23318699 | 27,00000 | 11,56325 |

Les brides extérieures de 421 et 422 sont respectivement à 7,10529 et 7,10641 bar absolus. Ces valeurs entrent dans les plages indicatives du [calcul local](../repair/README.md), établi avec un gaz homogène. Côté secteur, les pressions valent 11,55014 et 11,55199 bar absolus. L’ouverture d’une vanne changerait donc l’équilibre hydraulique. Les deux vannes restent fermées dans le scénario retenu.

Le résidu nodal maximal vaut 1,28 × 10⁻¹¹ kg/s et le défaut de débit livré maximal vaut 6,40 × 10⁻¹² m³ normaux/h. L’écart entre le débit de `source_11` et sa nomination est inférieur à 1,17 × 10⁻¹² kg/s. Les références `innode_2274` et `innode_2823` ont un débit net nul. Le résidu maximal de quantité de mouvement des conduites vaut 8,69 × 10⁻⁸ Pa. Les valeurs utilisées pour ajuster les limites proviennent de ce calcul.

## Audit et limites de la preuve

Le [lecteur](audit.py) reprend la topologie, les pressions et les débits nominés des fichiers XML épinglés. Il contrôle la couverture, la continuité sur chaque nœud, la livraison et les débits nommés sur toutes les frontières, y compris au débit résultant de `source_11`. Les autres références de pression doivent rester sans apport net. Pour contrôler le calcul des conduites, le lecteur reprend les densités calculées par le moteur et recalcule séparément le frottement de Colebrook-White par dichotomie et le résidu de quantité de mouvement avec gravité. Cette vérification couvre les 4 292 cellules. Elle réutilise la densité du moteur et ne valide pas indépendamment son modèle de gaz. Les seuils de l’audit sont 1 Pa pour les bornes, 10⁻⁸ kg/s pour les limites de débit et 0,1 Pa pour le résidu des équations des conduites. La tolérance du bilan et du service vaut 10⁻¹² fois le débit massique total injecté.

La conformité aux **bornes d’origine** est vérifiée avant le rejeu sous les bornes d’étude. Le nouveau calcul retrouve exactement les pressions, débits et injections du premier, et l’audit d’étude l’accepte. [Manifeste des bornes d’étude](bornes.json) Les écarts de commande sont tous rapportés vis-à-vis du même premier choix par groupe, dont les décisions qui ferment ou forcent un sens. Le [relevé CDF](ecarts-cdf.json) conserve les 413 références et les écarts par ouvrage. Les bornes élargies sont obtenues à partir du cas déjà calculé et arrondies au palier suivant de 1 bar ou 1 kg/s. Il s’agit d’un scénario dérivé, ajusté sur un point calculé. Les valeurs d’étude n’ont aucune valeur de qualification des ouvrages. Elles permettent de distinguer le succès du calcul, son domaine d’admission déclaré et les écarts que révélerait le corpus d’origine.

Le [banc passif de substitution](../../../benchmarks/gaslib4197-passive/README.md) relève d’un autre protocole. Il conserve 4 197 nœuds et retire 132 organes actifs, remplacés par des conditions aux coupures. Il teste la taille du système et l’hydraulique passive. Le présent scénario conserve les 4 466 liaisons, modélise les régulateurs et garde les nominations originales à toutes les sorties.

## Transitoire journalier

L’essai démarre de l’état accepté sous limites d’étude. Il applique la modulation sinusoïdale C05 à ±10 % aux soutirages, avec valeurs horaires et interpolation linéaire. Les injections imposées et la pression de `source_11` sont conservées. Le calcul utilise TR-BDF2, des pas d’au plus 300 s, et la réduction à 256 parcelles par conduite. Les pressions nodales et les plafonds de conduite sont contrôlés à chaque fin de pas acceptée. À **15 900 s**, première échéance où ce contrôle échoue, deux nœuds sont sous leur minimum d’étude. Les minima de pression sont ceux du corpus d’origine. Ce résultat écarte la tenue en pression de la journée.

Le calcul atteint **86 400 s et les 24 échéances horaires** en 302 pas acceptés, avec 10 rejets et 614 étages implicites. L’intégration prend 263,06 s sous quota de deux CPU. Le bilan cumulé interne signé vaut +7,514 × 10⁻⁸ kg, sous le seuil final C05 de 10⁻⁷ kg. Le défaut interne absolu maximal d’un pas vaut 2,687 × 10⁻⁹ kg. La somme compensée du stock publié, de l’opposé des échanges cumulés et de l’opposé du stock initial donne un défaut final de +4,983 × 10⁻⁸ kg. La même reconstruction passe au-dessus de 10⁻⁷ kg en valeur absolue à 82 fins de pas, avec un maximum de 3,407 × 10⁻⁷ kg à 5 381,25 s. Ces écarts sont mesurés sur les valeurs publiées en double précision. Le seuil C05 s’applique au cumul interne à l’échéance finale.

Au total, 212 fins de pas sortent des bornes d’étude. On observe jusqu’à six nœuds sous minimum et 17 au-dessus du plafond. Les 17 dépassements de plafond sont encore présents à 24 h. Toutes les conduites restent sous leur plafond aux fins de pas. Le débit du 110 évolue entre 0,20985 et 0,25657 kg/s.

Par rapport au départ, le stock baisse de **556,249 t** à son minimum à 33 300 s. Il dépasse ensuite le stock initial de 432,796 t à 76 200 s et termine à **+316,224 t**. Le bilan numérique et la variation du stock répondent à deux questions différentes. Le résultat couvre la journée et son bilan de masse, avec un refus en pression et un stock final différent du départ. Le contrôle temporel porte sur les fins de pas. Il n’établit pas un audit par client ou par équipement aux étages implicites. [Synthèse numérique](resultats.json) · [Observations des 302 fins de pas](pas-journee.json)

![Stock et nœuds en défaut de pression aux 302 fins de pas](journee.svg)

Les sous-pressions apparaissent sur 114 fins de pas, de 4 h 25 à 13 h 40.
Les surpressions apparaissent sur 98 fins de pas, de 16 h à 24 h. Ces
horaires délimitent les observations. La date de franchissement exact entre
deux pas reste inconnue. Le [script de tracé](figure.py) utilise uniquement
les observations publiées. Pour le rejouer, exécuter `python3 -B figure.py > journee.svg`
depuis ce répertoire.

## Reproduction

Depuis la racine du dépôt, définir `DAT` sur le corpus local intact et `OUT` sur un répertoire absolu neuf. L’archive contient l’amorce hydraulique issue de N12, avec 4 197 pressions, 4 466 débits et 755 valeurs aux faces intérieures. Son SHA‑256 est `5efe07df74dd493e01e1eb97aeabdc60807fcea7d95fb5182cafbff0fc67ada5`. On peut également la reconstruire avec `python3 -B "$a/amorce.py" "$N12_LOG"` à partir du journal de la [reproduction historique](../../../../../../scripts/r08-4197/transit.md#reproduction).

```sh
a=docs/science/validation/transient/c05/echelle40
python3 -B "$a/audit.py" "$DAT"
gzip -dc "$a/amorce-n12.json.gz" > "$OUT/amorce-n12.json"
```

Le [banc Rust](../../../../../../back/crates/gazflow-io/examples/echelle40.rs) s’exécute dans le conteneur backend sous quota. Les entrées et le corpus restent en lecture seule. La commande accepte en dernier argument facultatif les modifications de bornes, puis `jour` pour tenter le profil C05 à 24 h. L’audit conserve séparément les refus du solveur, les dépassements d’origine et ceux sous limites d’étude.

```sh
docker compose run --rm --no-deps -T -v "$OUT:/preuve" back bash -c '
  set -eu
  cargo build --locked --release -p gazflow-io --example echelle40
  bin=target/release/examples/echelle40
  a=/app/docs/science/validation/transient/c05/echelle40
  "$bin" "$a/commandes-55.json" /preuve/amorce-n12.json /preuve/etape-55.json
'
python3 -B "$a/amorce.py" "$OUT/etape-55.json" > "$OUT/amorce-55.json"

docker compose run --rm --no-deps -T -v "$OUT:/preuve" back bash -c '
  bin=target/release/examples/echelle40
  a=/app/docs/science/validation/transient/c05/echelle40
  "$bin" "$a/commandes-intermediaires.json" /preuve/amorce-55.json /preuve/intermediaire.json
'
python3 -B "$a/amorce.py" "$OUT/intermediaire.json" > "$OUT/amorce-intermediaire.json"

docker compose run --rm --no-deps -T -v "$OUT:/preuve" back bash -c '
  set -eu
  bin=target/release/examples/echelle40
  a=/app/docs/science/validation/transient/c05/echelle40
  "$bin" "$a/commandes.json" /preuve/amorce-intermediaire.json /preuve/original.json
  "$bin" "$a/commandes.json" /preuve/amorce-intermediaire.json /preuve/rejeu.json "$a/bornes.json"
'
python3 -B "$a/audit.py" "$DAT" "$OUT/original.json" > "$OUT/audit-original.json"
python3 -B "$a/audit.py" "$DAT" "$OUT/rejeu.json" --verdict > "$OUT/audit-rejeu.json"
DAT="$DAT" E40_ORIGINAL="$OUT/original.json" E40_REPLAY="$OUT/rejeu.json" \
  python3 -B -m unittest discover -s "$a" -v
```

Pour le transitoire, ajouter `jour` après le manifeste et écrire le résultat dans un fichier distinct.

```sh
docker compose run --rm --no-deps -T -v "$OUT:/preuve" back bash -c '
  bin=target/release/examples/echelle40
  a=/app/docs/science/validation/transient/c05/echelle40
  "$bin" "$a/commandes.json" /preuve/amorce-intermediaire.json /preuve/jour.json "$a/bornes.json" jour
'
python3 -B "$a/audit.py" "$DAT" "$OUT/jour.json" > "$OUT/audit-jour.json"
```

Le verdict de l’audit sous les bornes publiées est négatif. L’option `--verdict` rend 2 sur un point refusé. Une trace de calcul refusée peut être exploitée même lorsque le processus Rust a produit son JSON sans erreur de lancement.

Les huit contrôles dédiés passent, ainsi que les régressions Python des secteurs, coupures et stocks, et Clippy strict sur le banc Rust.
