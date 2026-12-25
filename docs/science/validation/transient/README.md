# Références transitoires

**Note du 25 décembre 2026.** La loi de stockage par défaut des conduites est désormais la [relaxation thermique](../../model/02-pipe.md#stockage-à-relaxation-thermique). La ligne B03 et les fiches C03, C04, couplage56, B02 et B04 ont été recalculées avec elle ; les autres références de ce tableau, calculées auparavant, l'ont été en stockage isotherme ou fixent cette loi ([état des fiches](../README.md#choisir-une-vérification)).

Quand un pas échoue, la réponse HTTP et l’archive conservent les déclenchements déjà observés, le nombre de pas de reprise Euler acceptés et les réductions de pas après échec de Newton. À 400,001 s, la dernière milliseconde impossible à intégrer laisse intacts les états et le déclenchement du cas témoin de 400 s. Une date d’action programmée après le dernier pas accepté ne prouve pas l’exécution de cette action. Le flux terminal expose le bilan et la couverture. Les diagnostics détaillés se consultent dans le résultat archivé.

| Scénario | Référence disponible | Comparaison GazFlow |
| --- | --- | --- |
| [Conduite longue Cha09](../cases/v4_morgen_cha09_period/README.md) | Trajectoire numérique reproductible avec morgen 1.2, pression de sortie et débit injecté sur 24 h. | V4 réussie sur les 16 points, avec les mêmes fermetures. |
| [Réservoir idéal B07](b07-reservoir.md) | Inventaire analytique à débits constants et enveloppes affines. | Premier contact à 3 600 s sur le cas R05, saturation, coupure, reprise et masse non servie. |
| [Réseaux passifs B05](b05/reseaux-passifs.md) | Volumes finis et Radau, pressions et débits publics TRR154, 289 sorties par journée. | Débits des deux ports, pressions libres, stock, phase et amplitude sur 11 et 40. Échec explicite sur le 40 brut, essai distinct à pressions relevées. |
| [Onde de pression B05](b05/README.md) | Caractéristiques du modèle linéarisé et intégrale analytique du stock. | Pression, débit, masse, phase et amplitude sur 32 instants communs et trois couples de pas et maille. |
| [Station C4 B03](b03-c4-station-restart.md) | Paliers analytiques et deux raffinements. | Puissance et débit vérifiés sur les paliers. Avec le stockage par défaut (relaxation thermique, 25 décembre 2026), huit rejets et retards de 2,04 et 7,43 s pour les deux bascules ; quatre rejets en stockage isotherme (retards publiés auparavant : 9,62 et 15,28 s). |
| [Régulateur C5 B02](b02-c5-pressure-slope.md) | Pression imposée par morceaux, deux bascules attendues. | Référence à pas imposé vérifiée. L’adaptatif atteint 14 400 s avec quatre rejets et deux bascules. Deux raffinements quantifient les écarts à la fin de la rampe. |
| [GasLib-11 TRR154](trr154_gaslib11/README.md) | État initial de la distribution FAU, méthode ISO4 décrite par les auteurs et conditions aux limites sur 24 h. | Comparaison à l’intégrale analytique et écarts descriptifs aux valeurs initiales ISO4, sous les modes publiés. La trajectoire après t=0 demande une référence indépendante. |
| [Triangle d'Osiadacz](osiadacz_triangle/README.md) | Entrées publiées, pressions Osiadacz à ±0,01 bar, débits Pambour et SIMONE à ±0,3 Sm³/s. | [343 points par configuration comparés à SIMONE](osiadacz_triangle/simone.md). Référence V4 partielle. La qualification de L6 attend les paramètres de fermeture et la base massique. |

L’[inventaire des sources TRR154 et PADM pour 11 et 40 nœuds](b05/README.md) sépare scénarios d’entrée, états initiaux et résultats agrégés. La validation indépendante des 24 h avec ouvrages actifs reste ouverte.

Les [témoins synthétiques L6](l6-synthetic.md) couvrent les ordres observés, le bilan de masse, les ondes, les changements de mode et l’inversion de débit.

## Extrema et bilan sur pas acceptés (A03)

Le module Rust [transient::balance](../../../../back/crates/gazflow-core/src/transient/balance.rs) s’alimente dans le rappel de `simulate_observed`, avant le filtre des sorties. Il conserve séparément l’état initial et les extrema de chaque grandeur avec leur instant et leur localisation. Sa mémoire dépend de la topologie, sans historique des pas. À valeur égale, il retient le premier instant, puis l’identifiant et l’indice dans le profil. Ces extrema discrets ne garantissent pas la valeur continue entre deux pas.

Les grandeurs hydrauliques viennent de l’état accepté, même en dehors de la grille publiée. Les débits d’entrée des ouvrages et de sortie des conduites sont distincts. Les rapports locaux fournissent les débits de sortie et de combustible des stations et leurs marges [depuis B06](../stations/b06.md). Le service d’étude fournit le stock initial à l’accumulateur avant le premier pas. Il somme les masses des deux demi-volumes de chaque maille du profil initial. En cas de mélange, les densités de part et d’autre d’une même jonction peuvent différer. Un profil incomplet laisse la valeur indisponible. Un appel direct à l’accumulateur ou un ancien dossier peut aussi omettre le stock initial. Cette observation à zéro reste distincte des pas acceptés. La couverture dénombre les pas complets, partiels et dépourvus de valeurs par grandeur. Un arrêt anticipé se lit indépendamment, par comparaison du dernier instant accepté à l’horizon demandé.

La somme signée et la somme absolue utilisent le défaut de stock de chaque pas, sans sommer les cumuls. Une reprise conserve le même accumulateur et ramène les instants locaux à l’horloge d’étude. Seule la première répétition éventuelle de la borne de reprise est ignorée. L’appelant reste responsable de garantir que le point de reprise est le bon.

- Le témoin construit donne 105 Pa à 3 s, malgré l’état initial de 110 Pa, une tentative rejetée à 120 Pa et un deuxième 105 Pa à 4 s. Le calcul s’interrompt à 4 s sur 6 s. Les résidus +2, −3 et +1 kg donnent 0 kg signé et 6 kg absolus.
- Le test d’intégration sur réseau maillé compare le bilan en mémoire limitée à un balayage de la trajectoire complète à pas imposé puis adaptatif. Le contrôle porte sur les extrêmes, les couvertures et les deux sommes. Il s’agit d’une vérification du traitement des sorties. Le champ `summary` expose le bilan dans les réponses transitoires, les archives et la dernière trame du flux, y compris pour un calcul interrompu. Il est absent si l’initialisation échoue. Le stock initial reste indisponible dans ces réponses. Le contrôle ODRÉ confronte les extrema nodaux aux sorties complètes sur cinq paires de journées.

```sh
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core --lib transient::balance
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core --test transient_imposed_step
```
