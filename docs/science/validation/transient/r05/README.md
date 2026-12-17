# R05 · Réservoir idéal alimentant une résistance sans volume

Ce banc synthétique étudie la rétroaction entre le [réservoir autonome B07](../b07-reservoir.md) et un réseau stationnaire à deux nœuds. Le stock, la pression absolue et les masses échangées sont observés séparément. La pression aval commande le soutirage dans un premier essai. Dans un second, le réseau reçoit uniquement la demande admise par le réservoir.

Les [critères définis avant essai](criteres.md) contiennent la solution analytique et les seuils. Le [programme Rust](../../../../../back/crates/gazflow-study/examples/reservoir_r05.rs) ne modifie aucun réglage par défaut. Le service HTTP de réservoir reste autonome.

## Couplage

Le nœud `tank` impose la pression absolue fournie par la [loi de stock](../../../model/11-reservoir.md). Le nœud `load` fixe soit une pression absolue, soit une injection massique négative. À chaque résolution, `PreparedSteady` calcule le débit du lien `port`, orienté de `tank` vers `load`, et les injections aux deux nœuds. Le réservoir reçoit une alimentation extérieure positive ou nulle et compte positivement la masse soutirée. Le réseau injecte cette même masse au nœud `tank`.

La [résistance locale](../../../model/02-pipe.md) ne stocke aucune masse. Cette hypothèse permet de contrôler le bilan combiné avec le débit effectivement livré à l’aval. Pour le pas de durée `h`, le résidu en kg vaut `m_fin − m_début − m_injecté − h × injection_aval`. Une conduite de volume non nul imposerait de prendre en compte sa propre variation de stock.

### Pression aval fixée

Le banc appelle deux fois le solveur stationnaire par pas. Il calcule le débit initial, puis avance provisoirement le stock sur un demi-pas à ce débit. Il résout le réseau à la nouvelle pression et applique le débit obtenu sur tout le pas en repartant du stock initial. Seul ce dernier transfert entre dans le bilan. L’alimentation externe vaut zéro.

Le pas est refusé si une résolution hydraulique échoue, si un débit exigerait un retour de gaz ou excéderait la capacité, si le stock disponible est insuffisant ou si la pression calculée passe sous la pression aval. Le contrôle porte sur les évaluations discrètes du banc. Le programme ne cherche pas l’instant exact d’égalisation et ne simule aucun écoulement inverse.

### Débit demandé

Le banc appelle B07 avec la demande et l’alimentation constantes. Si la saturation modifie le débit en cours de pas, il demande une subdivision au contact. Sur les intervalles admissibles, le débit servi est constant et le stock varie linéairement ou reste fixe. La pression du stock à mi-pas et le débit servi déterminent alors la pression aval. La demande non servie reste visible. Une coupure puis une reprise sont vérifiées dans les tests.

À 3 600 s, le témoin R05 atteint 7 200 kg d’après le bilan analytique. Le contact ne constitue pas un manque instantané de 1 200 kg. Ce déficit s’accumule pendant les 400 s restantes avec une demande de 5 kg/s et une livraison de 2 kg/s. L’intervalle temporel publié décrit la résolution de restitution du contact.

## Reproduction

Depuis la racine du dépôt, sur le banc Docker isolé, exécuter les tests du réservoir autonome puis ceux du couplage.

```sh
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core --test reservoir
docker compose run --rm --no-deps back cargo test --locked -p gazflow-study --example reservoir_r05
docker compose run --rm --no-deps -T back cargo run --locked -p gazflow-study --example reservoir_r05 > r05.json
```

Le JSON donne les trois chroniques à pression aval fixée dans `pressure_control` et le témoin de 4 000 s dans `fixed_demand`. Les champs `start` et `end` décrivent le réservoir aux bornes du pas. Les valeurs de `network` décrivent le réseau à mi-pas. Les masses sont propres à chaque pas et les temps de contact sont comptés depuis le départ de l’étude. Le premier contact de la chronique est le premier champ `contact` renseigné.

## Mesures du 17 décembre 2026

Les quatre tests de l’exemple Rust et le contrôle Clippy avec avertissements bloquants ont réussi. L’export du banc contient 28 pas pilotés par pression et 10 pas à débit demandé. Les essais de coupure, reprise, équilibre et refus sont exécutés dans les tests Rust. Le JSON ne contient pas leurs trajectoires.

Le [contrôle Python indépendant](verifier.py) relit les nombres décimaux du JSON avec une précision de calcul de 55 chiffres. Il évite la formule hyperbolique utilisée dans les tests Rust. Sur la branche décroissante, la dérivée de la loi de débit donne `m″ = κ² (m − 8000)`. Les conditions initiales donnent `m(0) = 18000` et `m′(0) = −6000 κ`, d’où

```text
m(t) = 8000 + 2000 exp(κt) + 8000 exp(−κt)
0 ≤ t < ln(2)/κ ≈ 558,17 s
```

L’horizon de 240 s reste avant l’égalisation. La référence à cet instant vaut 16 632,612167 kg et 2 494 891,825 Pa absolus. Les écarts signés sont calculés avant arrondi, résultat du banc moins référence.

| Pas | Stock à 240 s (kg) | Écart de stock (kg) | Écart de pression (Pa) | Rapport des erreurs de stock |
| ---: | ---: | ---: | ---: | ---: |
| 60 s | 16 636,039458 | +3,427292 | +514,0938 | s.o. |
| 30 s | 16 633,431630 | +0,819464 | +122,9196 | 4,182 |
| 15 s | 16 632,812480 | +0,200314 | +30,0471 | 4,091 |

Les deux rapports dépassent trois. À 15 s, les écarts maximaux de stock et de pression sont ceux de la dernière ligne. Ils restent sous 1 kg et 150 Pa. Le pas de 60 s dépasse ces deux limites réservées au pas fin. La baisse d’erreur observée décrit ces maillages temporels et cet horizon.

Sur les 38 pas, la vérification des signes et des quantités livrées réussit. La plus grande différence absolue entre chute de pression calculée et loi sans lissage vaut 1,7581 × 10⁻⁶ Pa au plus. Le bilan de masse recalculé sur les valeurs décimales exportées présente un résidu absolu maximal de 2,50 × 10⁻¹² kg par pas et 7,545 × 10⁻¹² kg en cumul. L’arrondi des nombres exportés explique que ce recalcul puisse différer légèrement du résidu binaire publié par le moteur.

À débit demandé, le premier contact est signalé à 3 600 s dans l’intervalle de restitution de 3 599,95 à 3 600 s. Le débit livré est alors encore de 5 kg/s sur le pas qui s’achève. Il tombe à 2 kg/s sur le dernier pas. À 4 000 s, le stock vaut 7 200 kg et la pression 1 080 000 Pa absolus. Les cumuls valent 8 000 kg injectés, 18 800 kg livrés et 1 200 kg non servis. Les écarts de stock, de pression du réservoir et de bilan sont nuls sur les dix pas exportés.

Les [écarts pas à pas](ecarts.csv) conservent les valeurs publiées et les écarts signés, dont le résidu cumulé depuis l’origine de chaque chronique. Pour les reproduire à partir de `r05.json`, utiliser Python 3 sans dépendance externe.

```sh
R05=docs/science/validation/transient/r05
python3 -B "$R05/verifier.py" r05.json > r05-ecarts.csv
diff -u "$R05/ecarts.csv" r05-ecarts.csv
```

Le vérificateur contrôle les tolérances sur chaque chronique avant émission du CSV. Une comparaison textuelle exacte du CSV peut révéler des différences d’arrondi entre environnements. L’empreinte SHA-256 du JSON vérifié lors de cet essai est `bfc905521c954f1db709f594ec2cba6f34eb42bf73f8f594d6699a2d2e97d4d1`.

## Limites de la preuve

Le test de bilan vérifie le transfert numérique. La comparaison à la trajectoire intégrée vérifie la mise en œuvre de la loi idéale sous les hypothèses du banc. Les [mesures de Castier et al.](https://data.mendeley.com/datasets/7vny6sh8j2/1) et [l’étude de Jawad et al.](https://doi.org/10.1016/j.psep.2019.11.032) portent sur deux enceintes reliées, remplies d’air ou d’hélium avec évolution de température. Ici la température reste imposée et une seule enceinte évolue. Aucune mesure de cette publication ne sert d’étalonnage ni de validation expérimentale.

Le dispositif ne représente ni l’inertie et les ondes d’une conduite, ni les échanges thermiques réels, ni la géologie, les puits et les lois de délivrabilité d’un stockage souterrain. Il ne qualifie pas un réseau industriel. L’intégration du stockage dans une étude transitoire générale reste ouverte.
