# B14-BIS. Recherche stationnaire distincte sur 11 et 40 nœuds

La [première campagne](journee.md) reste refusée. Le présent crible conserve
sa topologie, ses orientations d'arcs, ses bornes, ses cartes, son gaz et sa
modulation horaire. Il examine des commandes sur des états stationnaires à
froid avant de fixer une nouvelle journée. Ces points ne sont ni des valeurs
cibles de la trajectoire ni des mesures.

## Domaine fixé avant la recherche de 24 h

- Sur le 11, CS01 comprime depuis `entry03` vers `N01`, et CS02 depuis
  `N04` vers `N05`. En indisponibilité, CS01 reste en dérivation et CS02
  en compression. La première pointe atteignait la borne de pression en
  amont de CS02 et violait les minima de `exit02` et `exit03`. La pression
  d'alimentation peut être relevée pendant l'indisponibilité pour compenser
  la perte de CS01. Une réduction proportionnelle des retraits et de
  l'injection `entry03` allège le transfert sans réduire `entry02`, proche
  de son débit minimal de 21,80556 kg/s. La source `entry01` à pression
  prescrite équilibre le réseau, combustible compris.
- Sur le 40, la station 4 alimente `innode_4` depuis `source_3`. La station 5
  reste en dérivation à la sortie de `source_2`, même si cette injection
  devient nulle. L'orientation des conduites reste celle du fichier. Un
  débit négatif dans une conduite réversible ne rend pas une compression
  inversée admissible. L'étude conserve les cinq autres stations en
  dérivation et relève les débits signés de chaque station.

| Réseau et variante | Pression absolue d'ancrage en bar | Facteur appliqué aux débits de base | Vitesses en tr/min | Réglages |
|---|---|---|---|---:|
| 11, service | 59 / 60 / 61,5 | 1 / 0,98 / 0,96 / 0,94 | CS01 à 3 900 ou 4 100, CS02 à 5 500, 5 200 ou 4 900 | 72 |
| 11, indisponibilité | 60 / 63 / 65 / 67 / 69 | mêmes facteurs | CS02 à 5 500, 5 200 ou 4 900 | 60 |
| 40, service | 60 | 1 / 0,95 sur les 40 % initiaux | Station 4 à 7 000, 6 500 ou 7 500 | 6 |
| 40, indisponibilité | 60 | mêmes facteurs, sauf `source_2` nulle | mêmes vitesses | 6 |

Les combinaisons de la première campagne figurent dans chaque série à titre
de témoins. Le crible examine 0 h, 6 h puis 18 h, avec arrêt au premier
refus. La pointe couvre 1, 1,03 et 0,99 fois les retraits de base.
L'indisponibilité couvre 1, 1,01 et 0,99. Le nominal est une sollicitation
distincte sur 24 h. Le crible aux trois valeurs de pointe ne prouve pas sa
tenue entre les points.

La [lecture du crible](screen.py) distingue les commandes qui passent les
contrôles B14 de celles qui présentent aussi une marge de pression
strictement positive, un débit positif aux deux ports des stations actives,
une consigne de vitesse effectivement tenue et des marges strictement
positives de pompage, d'étouffement et de puissance. L'appariement impose
le même facteur de débit dans les deux configurations et, pour le 40,
la même vitesse. Les couples sont classés par minimum de marge de pression
décroissant, puis par minimum de marge au pompage décroissant. Les indices
les plus bas départagent les égalités. Une absence de couple strict demande
une nouvelle recherche déclarée séparément.

## Reproduction du crible

Dans le backend Docker limité, avec le même corpus que pour la première
campagne, conserver les deux flux et le code retour du test.

```sh
cargo test --locked --release -p gazflow-io --test transient_day_active \
  calibration::stationary_candidates -- --ignored --exact --nocapture --test-threads=1
```

Depuis la racine, lire le journal avec
`python3 -B docs/science/validation/transient/b14/screen.py "$CRIBLE"`.
Le succès du processus de recherche atteste sa couverture. Il ne garantit
pas qu'une commande satisfasse les contraintes.

## Premier crible à pression constante

Le 17 décembre 2026, 144 réglages ont été examinés. Au premier rejet,
les contrôles suivants sont omis et le candidat reste rejeté. Le
[lecteur du journal](screen.py) confirme qu'aucun couple ne passe.

| Groupe | Réglages | Départs conformes | Trois instantanés conformes |
|---|---:|---:|---:|
| 11, service | 72 | 4 | 0 |
| 11, indisponibilité | 60 | 4 | 0 |
| 40, service | 6 | 6 | 3 |
| 40, indisponibilité | 6 | 6 | 0 |

Sur le 11, les quatre réglages de service acceptés à 0 h échouent à
résoudre l'état de pointe à 6 h. En dérivation, l'indice 56 (69 bar,
facteur 0,96, CS02 à 4 900 tr/min) franchit la borne de pompage à 18 h
avec une marge de −1 358,69 J/kg. Sur le 40 en indisponibilité, les six
conditions à 18 h échouent à froid sur le rendement adiabatique du groupe
4. Ce constat est compatible avec une intégration qui atteint 24 h
depuis l'état initial. Un échec de la résolution stationnaire isolée ne
démontre pas une infaisabilité de la trajectoire.

## Deuxième crible, pression de soutien

Ce crible conserve les bornes, le profil de demande et le domaine de
compression du premier. Les tolérances de Newton du 11 passent à 10⁻¹⁰
pour le résidu relatif et 10⁻¹³ pour la continuité afin d'examiner le
bilan cumulé avec une résolution plus précise. Le seuil d'acceptation du
bilan reste à 10⁻⁷ kg. Les réglages du solveur du 40 restent inchangés.

- Sur le 11, l'étude porte sur 550 réglages en service et 250 en dérivation.
  Les cinq facteurs vont de 0,94 à 0,98 par pas de 0,01. Les dix couples de
  vitesses en service et les cinq vitesses restantes en dérivation sont
  énumérés dans [le crible](../../../../../back/crates/gazflow-io/tests/support/b14_calibration.rs).
  L'ancre au départ varie par pas de 0,5 bar de 56 à 61 bar en service et
  de 65 à 69,5 bar en dérivation. Ensuite, par pas de 0,25 bar, la pression
  peut diminuer de 0 à 1,5 bar à −1 % de demande, augmenter de 0 à 1,5 bar
  à +1 % et de 0 à 4 bar à +3 %. Les valeurs à 70 bar ou plus sont exclues.
- Sur le 40, 33 réglages par configuration combinent onze pressions fixes
  de 55 à 65 bar par pas de 1 bar et trois vitesses de la station 4,
  6 500, 7 000 ou 7 500 tr/min. Le facteur reste à 1 sur les 40 % initiaux.

Lancer le filtre `calibration::pressure_controls` à la place de
`calibration::stationary_candidates`, puis lire le nouveau journal avec
`python3 -B docs/science/validation/transient/b14/pressure_screen.py "$SOUTIEN"`.
Les trois ou quatre niveaux de demande doivent tous disposer d'une pression
compatible. Le lecteur impose une pression croissante ou constante avec la
demande et les mêmes règles de classement que pour le premier crible.
Le 40 conserve explicitement la même pression dans les deux configurations.
Les horaires intermédiaires sont calculés par interpolation linéaire de la
pression en fonction du facteur de demande, puis les nœuds horaires sont
interpolés linéairement dans le temps. Ces consignes anticipées n'impliquent
aucune commande en boucle fermée. L'indisponibilité ne sollicite jamais le
niveau +3 %.

### Contrôles de sélection et lecture des deux campagnes

Le lecteur du second crible exige les 866 indices et refuse les combinaisons
répétées. Il reconstruit les pas de pression attendus à chaque niveau, y
compris l'exclusion de 70 bar. Il refuse un arrêt prématuré, une omission
après une première réussite ou une poursuite après un niveau entièrement
refusé. La présence d'un point stationnaire admissible à chaque niveau ne
suffit pas si aucune série de pressions croissantes ou constantes ne les
relie.

Les journaux de la [première campagne](journee.md) conservent le préfixe
`B14`. Les journées distinctes portent le préfixe `B14-BIS`. Les journaux
stationnaires seuls ne constituent jamais une journée. Le
[lecteur des journées distinctes](check_calibrated.py) reprend les critères
numériques de la première campagne et contrôle la liste des groupes
commandés et l'identifiant du réglage. Sur le 11 et le 40, les commandes
du nominal et de la pointe coïncident à modulation de demande donnée.
Le 11 en dérivation permet un changement de pression et de vitesse, à
facteur de débit inchangé. Sur le 40, seule l'injection de la source 2
est coupée en indisponibilité, à modulation de demande nominale.

Le journal des six études du 11 et du 40 se lit avec `--scope pair`.
Celui des trois études du 135 se lit avec `--scope 135`. Par défaut, les
neuf essais sont exigés. Un rejeu à froid demande de nouveaux processus
et de nouveaux journaux. La comparaison porte sur les lignes complètes
après exclusion du temps de calcul. Depuis la racine du dépôt, exécuter
les contrôles suivants en remplaçant les variables par les chemins locaux.

```sh
A=docs/science/validation/transient/b14
python3 -B -m unittest discover -s "$A"
python3 -B "$A/check_calibrated.py" "$PETITS" --scope pair
python3 -B "$A/check_calibrated.py" "$GRAND" --scope 135
python3 -B "$A/check_calibrated.py" "$PETITS" "$GRAND" --replay "$REPETITS" "$REGRAND"
```

Le code 1 du lecteur indique au moins un refus. Le code 2 signale un
journal incomplet, incohérent, illisible ou un rejeu différent. Toute
conclusion positive sur la matrice exige les neuf cas, les deux exécutions
Rust réussies par groupe et le lecteur complet avec rejeu à zéro.

## Fichier local des neuf études distinctes

Le [générateur V2](../../../../../back/crates/gazflow-io/tests/support/b14_profiles.rs)
matérialise les mêmes conditions initiales et consignes que le banc. Il
reconstruit l'horaire à partir des 25 valeurs de pression et de chaque
profil de soutirage. Il refuse une commande non représentée, y compris
une injection variable, un événement ou une transition incompatible.
Chaque étude porte son propre modèle, ses tolérances, la révision du
réseau, les groupes attendus en compression et l'identifiant du candidat.
Le libellé décrit les consignes et ne préjuge pas du résultat du moteur.

Pour générer le fichier dans le conteneur backend limité, monter en
écriture un répertoire local sur `/resultats`. Le fichier de destination
doit être neuf. Conserver le fichier et son empreinte en dehors du dépôt.

```sh
GAZFLOW_B14_BIS_OUTPUT=/resultats/journees-bis.b14 cargo test --locked --release \
  -p gazflow-io --test transient_day_active b14_profiles::export_active_studies \
  -- --exact --nocapture --test-threads=1
```

Le format `gazflow-active-day/v2` est distinct de la première campagne.
Un fichier préparé avec succès atteste les entrées contrôlées. La tenue de
la journée, les marges et le rejeu nécessitent toujours les calculs décrits
ci-dessus.

La V2 est réservée aux trois réseaux issus des sources publiques dont
les empreintes sont contrôlées à l'import. Un refus de préparation du
135 est un résultat du banc et reste dans la matrice. Une hypothèse
d'entraînement différente modifierait le réseau, sa révision et le
statut de la preuve. Un éventuel essai dérivé exige une désignation
distincte, une empreinte et un rapport propres. Il ne peut remplacer
un témoin refusé dans le fichier V2 ni dans le décompte des neuf études.

## Choix figés avant les nouvelles journées

Le 17 décembre 2026, le second crible stationnaire a donné les résultats
suivants. Le classement du 11 précède tout calcul transitoire de ces
nouvelles commandes.

| Réseau | Configuration | Essais | Départs conformes | Réglages stricts |
|---|---|---:|---:|---:|
| 11 | service | 550 | 39 | 28 |
| 11 | dérivation de CS01 | 250 | 41 | 38 |
| 40 | service | 33 | 30 | 24 |
| 40 | indisponibilité de la source 2 | 33 | 33 | 0 |

**Réseau 11.** Parmi 211 paires admissibles, la première du classement
est 237 en service et 66 en dérivation. La paire 237 et 67 a les mêmes
deux minima. La règle des indices la place en deuxième position. Les
pressions ci-dessous sont absolues en bar et les débits de base sont
multipliés par 0,95, sauf à `entry02`. Les valeurs des deux marges sont
des minima sur les seuls états stationnaires sélectionnés.

| Indice | CS01 en tr/min | CS02 en tr/min | −1 % | Base | +1 % | +3 % | Pression (Pa) | Pompage (J/kg) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 237 | 4 000 | 5 100 | 58,25 | 59 | 59,5 | 61 | 108 507,90 | 133,91 |
| 66 | dérivation | 4 900 | 67,25 | 68 | 68,75 | sans objet | 125 000,00 | 1 710,42 |

**Réseau 40.** Le second crible ne produit aucune paire stricte. Les
33 essais en indisponibilité échouent à −1 % lors de l'évaluation du
rendement adiabatique de la station 4 à froid. Ils n'ont donc pas de
marge de pression calculée à ce niveau. L'injection nulle à `source_2`
est à sa borne inférieure admissible et les 33 départs la respectent.
Le crible exige des marges strictement positives pour les pressions et
les régimes des groupes actifs. Il maintient la tolérance de 10⁻⁶ kg/s
sur les bornes de débit, y compris à la source indisponible.

L'indice 16, à 60 bar et 7 000 tr/min avec 40 % des débits de la
nomination, est reconduit en tant que témoin de la première campagne.
Un test compare exactement les conditions, l'horaire sérialisé et les
options des deux versions. Ce témoin n'ajoute aucune paire au crible.
Le diagnostic distinct `calibration::outage_40_from_initial` part de
l'équilibre à 0 h pour amorcer séparément les résolutions à 6 h et
18 h, sans changer les contrôles ni amorcer les journées avec un état
ultérieur. Sur la première campagne transitoire, les 864 pas du 40
tenaient la vitesse demandée, avec des minima de 63,09216 kg/s en
sortie et de 0,141863 kg/s de combustible. Les réserves minimales
valaient 32 912,95 J/kg au pompage, 7 818,11 J/kg à l'étouffement et
1 497 432,61 W sur la puissance. Le refus de l'équilibre initial
reste consigné pour cette première version.

Dans le backend Docker limité, lancer les tests ordinaires, puis chaque
filtre séparément avec un journal neuf. Un refus est attendu sur le
témoin public 135 et doit être lu dans son rapport.

```sh
cargo test --locked --release -p gazflow-io --test transient_day_active
cargo test --locked --release -p gazflow-io --test transient_day_active \
  calibration::outage_40_from_initial -- --ignored --exact --nocapture --test-threads=1
cargo test --locked --release -p gazflow-io --test transient_day_active \
  calibration::days_11_40 -- --ignored --exact --nocapture --test-threads=1
cargo test --locked --release -p gazflow-io --test transient_day_active \
  active135::days_135 -- --ignored --exact --nocapture --test-threads=1
```
