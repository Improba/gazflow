# R08 · Bilan détaillé du pas de 16 h

Le diagnostic porte sur le cas à 4 224 nœuds de la [réplication](README.md),
aux trois tolérances de Newton et dans les deux modes de sortie.
Le rejeu applique les [critères](protocole.md) d’origine à la référence
`2561f0a` et au moteur avec correction de Newton en fin de convergence
et sommation compensée des flux aux limites.

## Résultat de la référence à 16 h

Les six essais donnent la même décomposition du pas de 15 h à 16 h.
Sur chacune des 2 112 conduites, le débit d’entrée est de
8,968749999999996 kg/s, deux unités du dernier bit sous la référence.
Le débit au milieu est inférieur d’une unité du dernier bit. Le débit
aval et le prélèvement imposé coïncident à 9 kg/s.

| Grandeur signée sur le pas | Masse (kg) |
| --- | ---: |
| Injections amont moins référence | −2,701199 × 10⁻⁸ |
| Prélèvements aval moins référence | 0 |
| Variation de stock reconstruite moins référence | +5,091128 × 10⁻⁹ |
| Flux nets aux ports moins flux nets aux nœuds | 0 |
| Somme des résidus locaux intégrés sur 3 600 s | +3,210312 × 10⁻⁸ |
| Arrondi des termes et de la somme du stock | −4,741882 × 10⁻⁹ |
| Arrondi du débit net global intégré | +1,391527 × 10⁻⁸ |
| Bilan publié par le moteur | +1,344597 × 10⁻⁸ |

Le maximum du résidu de continuité du pas vaut 2,222181 × 10⁻¹⁵ kg/s
sur une cellule. Les résidus ont le même signe et leur somme intégrée
égale le défaut global avant arrondi des réductions. L’erreur sur le
débit amont contribue à ces résidus, tout comme l’écart de variation du
stock. Les deux arrondis globaux compensent une partie de ce défaut. Le
pas reste au-dessus de 10⁻⁸ kg.

Le diagnostic attribue le défaut global aux valeurs exportées et à
leur réduction. La portée se limite à cette journée synthétique de
conduites hydrauliquement indépendantes.

## Vérification de la correction sur 24 h

Les six journées corrigées passent les contrôles du banc et du lecteur
externe. Les deux modes de sortie donnent les mêmes bilans, aux 24 dates
de chaque réglage. À 16 h, les débits aux trois points valent exactement
leurs références sur toutes les conduites. Le résidu local maximal vaut
1,735 × 10⁻¹⁸ kg/s et la somme sur l’heure vaut +2,638 × 10⁻¹¹ kg.
Cette masse correspond à l’écart entre l’aire de section nominale de
0,25 m² et sa valeur calculée en binaire64, 0,24999999999999997 m².

| Tolérance de Newton | Heure du pire pas de référence | Pas de référence (kg) | Cumul de référence (kg) | Pas corrigé (kg) | Cumul corrigé (kg) |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 10⁻¹⁴ | 22 h | 1,351 × 10⁻⁷ | 1,289 × 10⁻⁶ | 6,779 × 10⁻⁹ | 7,386 × 10⁻⁹ |
| 10⁻¹⁵ | 18 h | 6,924 × 10⁻⁸ | 3,433 × 10⁻⁷ | 6,779 × 10⁻⁹ | 7,386 × 10⁻⁹ |
| 5 × 10⁻¹⁶ | 16 h | 3,210 × 10⁻⁸ | 1,205 × 10⁻⁷ | 2,638 × 10⁻¹¹ | 6,331 × 10⁻¹⁰ |

Le tableau donne les maxima absolus reconstruits par le lecteur externe
sur 24 h. Le cumul de référence dépasse 10⁻⁷ kg aux trois réglages. Après
correction, le pire pas aux deux premiers réglages survient à 10 h. Le
moteur corrigé publie un maximum de 6,781 × 10⁻⁹ kg par pas et de
7,451 × 10⁻⁹ kg au cumul sur les six essais. À 16 h son bilan vaut
+2,910 × 10⁻¹¹ kg après arrondi de la variation de stock.

## Méthode

Pour chaque pas, le banc relève les masses volumiques initiales et finales
aux trois points de chaque conduite, les trois débits de fin de pas et
les deux injections nodales signées. Les 2 111 liaisons restent fermées
et le banc est dépourvu de combustible. Pour une cellule, avec les
indices G et D dans le sens de la conduite et Δt = 3 600 s,

```text
∆M_cellule = (A ∆x / 2) [(ρ_G − ρ_G,ancien) + (ρ_D − ρ_D,ancien)]
r_cellule = ∆M_cellule − ∆t (q_G − q_D)
B_ports = ∆t somme(q_amont − q_aval)
B_nœuds = ∆t somme(injection_amont + injection_aval)
∆M − B_nœuds = somme(r_cellule) + (B_ports − B_nœuds)
```

La référence à 16 h donne 8,96875 kg/s à l’amont, 8,984375 kg/s
au milieu et 9 kg/s à l’aval. La variation de masse totale vaut
−237 600 kg. Les signes indiquent un apport positif et un prélèvement
négatif aux nœuds. Le terme `B_ports − B_nœuds` mesure la fermeture entre
les débits calculés des conduites et les injections aux nœuds.
L’[assemblage](../../../../../back/crates/gazflow-core/src/assembly/structure.rs)
recalcule l’injection d’un nœud de pression amont à partir du débit de la
conduite. Au nœud aval, il conserve le prélèvement imposé. L’écart entre
le débit au port aval et le prélèvement contribue donc à ce terme.

Le lecteur utilise des fractions exactes des valeurs binaires64
exportées, dont l’aire de section `π d² / 4` telle que calculée par le
moteur. Il calcule aussi les deux réductions binaires64 séquentielles
dans leur ordre d’origine et les compare aux sorties du moteur. Le
résidu local est reconstruit à partir des états exportés. Son maximum
est comparé au maximum de continuité publié par le moteur au même pas.
Le lecteur contrôle le bilan de chaque pas, le cumul signé depuis
l’origine, la masse nette aux frontières et la continuité avec les
seuils du protocole. Les autres critères restent vérifiés par le banc.

## Reproduction

Depuis `/app/back` dans le conteneur du projet, en profil optimisé et sous
le quota de deux CPU du [protocole](protocole.md), exécuter d’abord le
banc ordinaire.

```sh
cargo test --locked --release -p gazflow-core --test transient_r08_replication
```

Puis relever les 24 pas de chacun des six essais dans un journal. Le
[lanceur](../../../../../scripts/r08-replication/run_balance_trace.sh)
active le relevé pour la grande journée et recueille le verdict de
chaque essai dans un nouveau processus.

```sh
bash /app/scripts/r08-replication/run_balance_trace.sh > bilan-r08.log 2>&1
```

Depuis la racine du dépôt, passer le journal au [lecteur Python](../../../../../scripts/r08-replication/balance_trace.py).
Il exige 2 112 relevés par pas et un verdict par calcul, contrôle les
identités du bilan et vérifie l’égalité des deux modes de sortie.
Le rapport donne le détail à 16 h, l’heure du pire pas reconstruit,
les maxima et le cumul final. L’option `--require-accepted` exige le
respect de tous les seuils par le banc et le calcul externe.

```sh
python3 scripts/r08-replication/balance_trace.py back/bilan-r08.log
```
