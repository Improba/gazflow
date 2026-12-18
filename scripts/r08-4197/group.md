# R08 · Une seule extension stationnaire à quatre départs

**Trois départs supplémentaires justifient un essai commun.** La présélection utilise les XML de GasLib-4197 et les champs détaillés du [témoin A/B](README.md) sur `hot_2476`. L’état B régule `controlValve_116`. Il a corrigé une sortie et trois conduites sans nouveau dépassement de pression, avec encore 697 nœuds et 2 029 conduites hors limites. La présélection ne démontre aucun effet sur les trois autres départs.

## Sélection avant calcul

Le [lecteur](group.py) retire un seul régulateur à la fois, sans écarter les autres liaisons, même à débit nul. Sur 120 régulateurs, 103 n’ont pas de dérivation interne. Pour 78 de ces 103, un autre chemin subsiste entre les brides. Parmi les 25 coupures restantes, le côté aval contient une source dans quatre cas. Sans source aval, deux cas n’ont aucune sortie, onze en ont plusieurs, huit en ont exactement une.

Pour reproduire le choix de B, on retient un arbre de conduites à soutirage positif sans autre appareil aval. La consigne proposée est le milieu exact des bornes de la sortie, appliqué à la bride aval. On vérifie les débits signés sur l’unique chemin, les branches mortes à débit nul et les bornes de la sortie. On vérifie aussi que cette pression, prise comme niveau commun pour la seule présélection, entre dans les plages des nœuds aval et sous les plafonds des conduites. Le différentiel interne calculé avec la pression amont observée en B et les pertes fixes doit rester admissible, strictement positif, et la bride aval garder une marge au plafond de l’appareil.

| Régulateur | Sortie | Nomination (m³ normaux/h) | Plage de sortie (Pa abs) | Consigne (Pa abs) | Débit du régulateur, min à max (m³ normaux/h) |
| --- | --- | ---: | ---: | ---: | ---: |
| `controlValve_116` | `sink_926` | 102,770033711 | 131 325 à 152 325 | 141 825 | −1 à 15 000 000 |
| `controlValve_17` | `sink_616` | 102,929104267 | 451 325 à 501 325 | 476 325 | −1 à 15 000 000 |
| `controlValve_62` | `sink_349` | 102,847313281 | 201 325 à 351 325 | 276 325 | −1 à 15 000 000 |
| `controlValve_120` | `sink_970` | 296,470226985 | 201 325 à 401 325 | 301 325 | −1 à 10 000 |

Les volumes XML sont exprimés en milliers de m³ normaux/h. Les quatre soutirages et leurs conduites acceptent de −15 000 000 à 15 000 000 m³ normaux/h. Le signe est négatif sur `pipe_656` et `pipe_3449` dans le sens XML, et le débit nul sur `pipe_1166`. Les secteurs, brides amont comprises, sont disjoints. Leur réseau amont reste commun.

Les trois nouveaux régulateurs ont chacun deux pertes fixes de 75 000 Pa. Avec l’amont mesuré en B, leurs différentiels internes aux consignes proposées seraient respectivement de 9,088, 8,939 et 9,129 MPa, dans la plage de 0 à 12 MPa. B laisse ces trois sorties au-dessus de leur plafond et six conduites hors limites, deux sur le départ 62 et quatre sur le 120. Le départ 17 n’a aucune conduite hors limites. La pression de la sortie peut s’écarter de la consigne à cause du relief et des pertes. Les pressions amont doivent aussi être remesurées.

Quatre autres sorties à alimentation unique restent hors de cet essai.

| Départ | Motif |
| --- | --- |
| 28, `sink_178` | Sortie directement sur la bride. Le milieu de 2 501 325 Pa excède le plafond de 2 101 325 Pa. |
| 59, `sink_344` | Soutirage nul et zone à référence flottante en B. |
| 64, `sink_352` | Le milieu de 901 325 Pa coïncide exactement avec le plafond XML de l’appareil. La présélection compare les décimales XML pour distinguer cette égalité de l’arrondi binaire. Aucune tolérance ajoutée aux mesures. |
| 119, `sink_967` | Une vanne supplémentaire, `valve_140`, fait partie de la branche. |

## Expérience et critère d’arrêt

Un seul état C repart à froid du même cas. Le [banc](../../back/crates/gazflow-io/tests/r08_4197_group.rs) reconstruit B, enregistre son empreinte avant ajout et fixe les trois consignes supplémentaires. Le modèle, la référence à `source_11`, la nomination, les pertes et les seuils restent ceux de [A/B](README.md#critères-fixés-avant-essai). Les commandes sont des hypothèses de calcul.

L’effet groupé exige simultanément les quatre régulateurs actifs en débit direct, les quatre consignes de bride à 1 Pa près, une détente interne positive, le service de chaque sortie à 10⁻¹² relatif en volume et toutes les marges locales non négatives. Cela inclut les limites de débit signées, les nœuds, les brides et les pressions intérieures des conduites. Le bilan et le service sur le réseau complet restent obligatoires. Les huit zones à débit potentiellement nul sont réexaminées. Tout changement de l’ensemble des références flottantes ou nouveau dépassement de pression nodale ou de conduite par rapport à B écarte le verdict groupé.

Arrêt après C, même en cas de refus. Le lecteur conserve les échecs du solveur et les écarts observés. Les autres appareils et la faisabilité globale restent à étudier. Aucune conclusion sur une journée, sur un réglage de terrain ou sur les autres sorties.

## Reproduction

Utiliser le corpus externe `DAT`, le journal A/B complet `AB` de SHA-256 `a786d8a7265d48e47744b56d8c45486d8b36cb8d97f146fa9f5009e02acd3295` et un dossier neuf `OUT` hors dépôt. Le lecteur revérifie le journal A/B et le corpus. Un nouveau lancement A/B ne remplace pas ce témoin archivé. Depuis la racine du dépôt, exécuter les contrôles légers avant de lancer C seul.

```sh
a=scripts/r08-4197
python3 -B "$a/test_group.py" "$DAT" "$AB"
python3 -B "$a/group.py" "$DAT" "$AB" > "$OUT/screen.json"
rc=0
docker compose run --rm --no-deps -T back cargo test --locked --release \
  -p gazflow-io --test r08_4197_group c_group -- --ignored --exact --nocapture \
  > "$OUT/c.log" 2>&1 || rc=$?
printf '%s\n' "$rc" > "$OUT/c.status"
python3 -B "$a/group.py" "$DAT" "$AB" "$OUT/c.log" "$OUT/c.status" > "$OUT/group.json"
```

Sans journal C, le lecteur renvoie uniquement la présélection. Avec le journal et le statut, le code 0 exige `group_effect=true`, le code 2 signale un refus ou un critère non satisfait, le code 1 une preuve invalide. Les deux commandes historiques et leur lecteur restent distincts de C. Les données, les mesures détaillées et les journaux restent hors dépôt. Sources et attribution GasLib dans la [fiche A/B](README.md).

Le [refus de C et le témoin D](restart.md) distinguent la sélection des branches, l’échec du solveur au point atteint et les limites techniques du départ 28.
