# Démarrage adaptatif du modèle multicouche

Le [cas en écoulement du 27 décembre](radial58.md#limite-observée-au-démarrage-adaptatif)
part d'une conduite horizontale de 100 m, diamètre intérieur 0,6 m, pression
amont 3 MPa et soutirage aval 0,1 kg/s. Le gaz parfait a pour constantes
$R=500$ et $c_p=2\,200$ J/(kg K). Le gaz injecté est à 310 K et le bord
extérieur à 286 K. Les 2 cellules de paroi, 2 de revêtement et 16 de
sol, le film et le schéma radial Euler implicite restent ceux du témoin.

## Pourquoi les grilles d'origine échouent

Un calcul isotherme établit le débit initial. Les échanges démarrent
brusquement à $t=0$. TR-BDF2 compare un pas entier à deux demi-pas, avec
un minimum d'étude de 0,1 s et un maximum de 4 s. Le gaz qui refroidit
fait varier la célérité pendant le pas.

| Maille axiale | Premier refus historique | Résultat actuel au plus petit pas admissible |
| --- | --- | --- |
| 100 m | Un étage reçoit 0,111639456 s alors qu'il faut dépasser 0,111639968 s. | Erreur normalisée 518,927284 à 0,762326150 s. |
| 10 m | Erreur normalisée 41,869625. | Erreur normalisée 41,869625 à 0,1 s. |

Le [contrôleur](../../../back/crates/gazflow-core/src/transient/step_control.rs)
recalcule le pas à partir du rapport entre plancher de l'étage refusé et
durée reçue. En thermique adaptative, il conserve cette borne pour les
essais suivants issus du même état. Il autorise au plus six reprises CFL
pour TR-BDF2 et trois pour Euler. Chaque nouvel étage vérifie encore la CFL
inverse. À 100 m le calcul parvient ainsi à mesurer l'erreur locale. Sur les
deux grilles fixes, le refus à 0 s reste justifié.

## Choix explicites dans la bibliothèque Rust

La méthode [RefinementStudy::thermal_start_grid](../../../back/crates/gazflow-core/src/transient/adaptation.rs)
calcule avant toute simulation le nombre de mailles par conduite à partir
de la durée minimale déclarée. Pour un pas adaptatif $h_{\min}$, la cible
de longueur est

$$
\Delta x_\mathrm{cible}=2\times0{,}8\times c_{\min}\times f\times h_{\min},
\qquad f=\frac{1-1/\sqrt{2}}{2}\quad\text{pour TR-BDF2}.
$$

Pour Euler, $f=1/2$. La célérité minimale est celle du gaz de référence
aux pressions imposées du permanent, avec la loi de stockage choisie.
L'estimation nécessite au moins une pression imposée. Le facteur 0,8
est celui du [maillage usuel](../../../back/crates/gazflow-core/src/transient/mesh.rs).
Cette projection conserve un découpage demandé plus fin et les conduites
à quantité de mouvement algébrique sur une seule maille. Elle ne garantit
ni la précision ni l'admissibilité de toutes les étapes.

`RefinementStudy::thermal_start(departure, max_cells, max_steps)` exécute
un seul rejeu avec ce maillage. Il recalcule le permanent à la limite
gauche du calendrier et initialise les masses, parcelles et profils
radiaux sur la grille retenue. L'empreinte inclut le maillage, le type de
départ et la première proposition de pas. Les budgets du témoin sont
512 mailles axiales au total et 2 000 pas acceptés. Un dépassement
interrompt le calcul. Le rejeu complet garde les états de chaque pas,
y compris les profils radiaux, ce qui augmente la mémoire requise.

- `ThermalDeparture::Coupled` résout le permanent avec le même échange que
  le transitoire. Les températures du gaz décroissent vers l'aval.
  Le test compare la température aval initiale à
  $286+24\exp[-100/(0{,}1 c_p R_{\rm th})]=289{,}2822$ K à 0,01 K près.
  Le passage des moyennes de mailles aux parcelles mobiles peut encore
  exciter de petites oscillations.
- `ThermalDeparture::Isothermal` conserve le départ brutal. Le gaz est à
  310 K partout à l'origine. Dans les deux cas, chaque profil radial
  initial correspond à la conduction stationnaire entre le gaz local et
  le bord extérieur.

Les deux résolutions utilisent `TransientConfig.initial_step_s` pour
proposer dès le départ la durée minimale fixée dans
`solver.step_control.min_seconds`. Le premier réglage est facultatif et la
proposition par défaut reste le maximum de l'étude. Une valeur hors des
bornes déclarées est refusée. Le moteur ne réduit jamais de lui-même
le minimum d'étude. Avec le même choix de durée, les deux découpages
initiaux, 100 m et 10 m, aboutissent à une grille identique. Le test
vérifie cette égalité avant d'exécuter chaque rejeu.

## Mesures et contrôles

Le plafond d'erreur normalisée reste 1. La tolérance relative vaut
$10^{-4}$. Les seuils absolus restent $10^{-6}$ kg/m³, $10^{-6}$ kg/s
et $10^{-3}$ K. Chaque pas accepté présente une estimation, y compris le
premier. Les tests contrôlent la masse par pas, le cumul et l'écart de
stock entre parcelles et hydraulique à $10^{-7}$ kg, l'enthalpie et
l'énergie interne du gaz à $10^{-4}$ J, chaque matériau et le total
gaz et solides à $10^{-3}$ J. Les stocks de solides sont contigus.

| Départ sur 20 s | Minimum déclaré | Mailles | Pas acceptés / rejets | Étages | Erreur max. | Défaut de masse max. par pas | Défaut gaz et solides max. par pas |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Couplé | 0,01 s | 96 | 47 / 11 | 348 | 0,993514 | 4,59 × 10⁻¹² kg | 1,86 × 10⁻⁵ J |
| Brutal | 0,002 s | 477 | 1 321 / 311 | 9 792 | 0,998763 | 5,76 × 10⁻¹² kg | 6,01 × 10⁻⁴ J |

Le plancher CFL ramené au pas entier atteint respectivement 0,008220 s
et 0,001599 s aux instants acceptés. Par rapport à l'état initial, les
variations maximales de pression aval et de débit amont valent 0,0912 Pa
et 0,0000720 kg/s au départ couplé, 24,15 Pa et 0,03052 kg/s au départ
brutal. Le premier calcul conserve une petite perturbation. Ces deux
départs correspondent à des stocks et des profils initiaux différents.
Leur écart ne mesure donc pas une erreur de discrétisation.

Pour le départ brutal, on contrôle aussi les premières 20 ms, avant
l'arrivée en aval de l'onde émise à l'amont. À cet instant, la solution
acoustique linéarisée à source de chaleur uniforme donne, au premier
ordre en temps,

$$
\dot p_\mathrm{aval}=-\frac{R(310-286)}{(c_p-R)A R_{\rm th}},
\qquad
\dot q_\mathrm{amont}=-\frac{A}{c}\dot p_\mathrm{aval}.
$$

Avec la section $A=\pi(0{,}3)^2$ m², la résistance totale par mètre
$R_{\rm th}=0{,}22847$ m K/W et la célérité adiabatique $c=447{,}87$ m/s,
les pentes sont −109,27 Pa/s et +0,068985 kg/s². Le test exige moins
de 5 % d'écart relatif sur les deux variations à chaque date de cette
courte fenêtre. À 20 ms, un calcul arrêté à cette date donne −2,18543 Pa
et +0,00137961 kg/s. Cette vérification analytique locale et les bilans
internes ne mesurent pas l'erreur globale sur 20 s. Aucune mesure sur
réseau gazier instrumenté n'intervient dans le témoin.

## Coût et reproduction

Le passage long a pris 90,57 s hors compilation sur poste partagé, avec
un quota Docker de deux CPU et un seul test en cours. Après 77 s de
calcul, la mémoire résidente observée atteignait 675 488 Kio. Ce relevé
ponctuel ne donne pas le pic sur toute l'exécution. Les neuf tests courts
du fichier ont pris ensemble 0,90 s. Le maillage fin est coûteux, et les
311 rejets du départ brutal montrent que l'adaptation reste sollicitée sur
ce transitoire.

Le relevé utilise la base Git `6854413b` avec les modifications locales
du lot, Rust 1.88.0 et le profil `validation`. Les empreintes SHA-256 de
ce passage permettent d'identifier les entrées et le binaire.

| Source | SHA-256 |
| --- | --- |
| Test et données synthétiques dans `transient_multilayer.rs` | `b6b9f76b03a2276a217d151a42cba5575ac3620d945c8240b609853cef665fa9` |
| Exécutable du test | `19e749c41ae0142e8afa190a4e9c8277e990400202bf1a7c05c3dae3bb61ca45` |

Le [test Rust](../../../back/crates/gazflow-core/tests/transient_multilayer.rs)
contient les entrées. Le calcul complet du départ brutal est séparé des
tests rapides pour son coût. Depuis la racine du dépôt, exécuter les deux
commandes suivantes.

```sh
docker compose run --rm --no-deps -T back cargo test --locked --profile validation \
  -p gazflow-core --test transient_multilayer --test transient_adaptation57 -- --nocapture
docker compose run --rm --no-deps -T back cargo test --locked --profile validation \
  -p gazflow-core --test transient_multilayer -- --ignored --nocapture
```
