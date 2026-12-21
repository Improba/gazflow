# GasLib-135, combien de temps prend le moteur local ?

Les empreintes historiques de cette campagne précèdent la correction du stock.
Utiliser la révision `0f47d54` pour retrouver les sorties du moteur à l’identique.

La comparaison initiale ci-dessous décrit le premier binaire. Le moteur réutilise
désormais les [états directs identiques](../../../../../model/01-gas.md#réutiliser-une-évaluation-directe).

Les enveloppes `gaslib135-r001-1800-15.json`,
`gaslib135-r1-1800-15.json`, `gaslib135-r5-1800-15.json` et
`gaslib135-r10-1800-15.json` correspondent aux pointes de 0,01 %, 1 %,
5 % et 10 %. Elles utilisent la révision GasLib-135 du catalogue local
`8ad00a5844050f5a129b01439edeba835d613c2f136888bf4afab5a3fa87d4b5`.

Le générateur convertit les débits de `nomination_1` avec la masse
volumique de référence D14, soit 0,7174442220849301 kg/m³. Les 104 débits
massiques, la pression absolue de 6 MPa à `source_1` et les 29 stations
en dérivation forcée reproduisent le SHA-256 des conditions initiales D14
`b3dcfda7d31c61c6d772ab049a0ac9cc1fc9a006c674fa91c0c21e0c26f0da76`.
Chaque profil explicite 0 h, 12 h et 24 h. Les dates horaires ajoutent les
arrêts de 1 h à 24 h par la même interpolation linéaire. Les autres paramètres
reprennent TR-BDF2 avec doublement adaptatif, un plafond de 1 800 s,
un minimum demandé de 15 s, une maille maximale de 2 km, le méthane à
288,15 K et le frottement de Colebrook-White.

## Écarts avec le banc D14

- La CLI utilise GERG direct par défaut. La variante demande la même table
  de pression que D14. Les deux gardent l’assemblage séquentiel du service. D14 utilise une table GERG isotherme
  de 121 points et demande l’assemblage parallèle.
- Le catalogue CLI transforme les bornes de débit déclarées sur le réseau
  avec ses densités par défaut. D14 les convertit avec les densités du
  banc. Les injections et soutirages imposés dans les enveloppes conservent
  les valeurs massiques de D14.
- `output_mode: requested` demande les résultats complets uniquement aux
  dates horaires. D14 calcule et conserve les sorties détaillées à chaque
  pas accepté. Le mode CLI peut être changé en `all_steps` en conservant
  les mêmes dates d’arrêt.
- La commande inclut le chargement du catalogue, l’initialisation
  stationnaire, la synthèse de limites de pression et l’écriture du résultat
  JSON. Le chronomètre part avant le lancement du binaire et s’arrête à sa sortie.
  La construction de l’image, la compilation et le démarrage du conteneur sont exclus.

## Comparaison de la table et du calcul direct

Les premières commandes en mode direct, avant l’ajout de l’option, ont
pris 30,23 s sur la rampe calme et dépassé 90 s à 1, 5 et 10 %. Les trois
délais dépassés correspondent à une interruption externe. Ces tentatives
ne renseignent ni sur la convergence finale ni sur l’écart numérique.

La comparaison suivante utilise un seul exécutable optimisé avec IPOPT.
Chaque processus dispose de deux CPU partagés sans affinité réservée.
Deux séries peuvent tourner simultanément dans le plafond de quatre CPU.
Une exécution directe par cas sert de référence numérique. Le temps est
une observation isolée. Avec la table, une chauffe précède trois mesures,
dont on publie la médiane. Le programme contrôle l’identité des réponses
hors identifiant d’exécution pour ces quatre passages. Les résultats
temporels sur un poste partagé ne démontrent pas un gain constant.

[Relevé et empreintes des fichiers](cli.json)

| Hausse | Pas acceptés dans chaque mode | Direct, un passage (s) | Table, médiane (s) | Table, étendue après chauffe (s) |
|---|---:|---:|---:|---:|
| 0,01 % | 48 | 37,104 | 4,875 | 3,172 à 5,476 |
| 1 % | 61 | 122,451 | 8,184 | 7,683 à 8,432 |
| 5 % | 79 | 168,667 | 10,339 | 8,782 à 12,745 |
| 10 % | 90 | 128,797 | 13,600 | 12,542 à 16,249 |

| Hausse | Écart maximal de pression (Pa) | Débit amont (kg/s) | Débit aval (kg/s) | Stock (kg) |
|---|---:|---:|---:|---:|
| 0,01 % | 0,002106 | 0,0000000002 | 0,0000000002 | 0,155582 |
| 1 % | 0,002226 | 0,0000000214 | 0,0000000214 | 0,156559 |
| 5 % | 0,003067 | 0,0000000675 | 0,0000000679 | 0,158755 |
| 10 % | 0,003966 | 0,0000001018 | 0,0000001107 | 0,158212 |

**Décision sur ce témoin.** La table ramène le processus complet sous 10 s
en médiane sur les deux premières rampes. Les deux autres demandent plus de
10 s. Le calcul à 60 bar abs sur `source_1` dépasse la borne de pression de
`source_3` dès la première fin de pas et chaque pas présente un dépassement,
dans les deux modes. La pire marge est proche de −4,29 bar. La convergence
ne valide donc pas la journée. [Essai avec une autre consigne](consigne.md)

Les écarts sont calculés séparément sur les 24 sorties horaires. Ils ne
mesurent ni une erreur physique sur le terrain ni l’écart maximal entre
ces dates. La comparaison directe et la table partagent le modèle GERG,
le maillage et l’intégrateur. Les deux séries utilisent la même machine
Intel Core Ultra 7 155H que le banc. L’empreinte du binaire est consignée
pour vérifier que les deux bras emploient bien le même exécutable.

## Reproduire sur une installation locale

Reprendre les [étapes du banc D14](reproduction.md) pour les fichiers
GasLib et le relevé `record.json` d’une simulation de la campagne initiale.
Le document `net135.json` est la réponse de `GET /api/v2/networks/GasLib-135`
sur le catalogue qui servira au lancement. Le [générateur](preparer_d14.py)
vérifie l’empreinte des conditions massiques et celle du fichier de nomination.

Exécuter depuis `back/` dans le conteneur avec le [binaire optimisé](../../../../../../quickstart.md#calculer-en-ligne-de-commande).
Le dossier `out` doit être neuf et accessible en écriture. Les fichiers d’entrée
sont explicites. Le [comparateur](mesurer_cli.py) ajoute uniquement
`request.gerg_isothermal_table = true` dans le second bras. Chaque appel
est limité à 360 s pour cette expérience.

```sh
support=../docs/science/validation/transient/b13/pointes/campagne
out=/results/cli
python3 -B "$support/preparer_d14.py" dat/GasLib-135.scn /results/record.json /results/net135.json --out "$out"
python3 -B "$support/mesurer_cli.py" target/release/gazflow-back "$out" direct
python3 -B "$support/mesurer_cli.py" target/release/gazflow-back "$out" pressure_table
python3 -B "$support/mesurer_cli.py" "$out" > "$out/comparaison.json"
```

Le contrôle porte sur les pressions aux 135 nœuds, les débits aux deux
extrémités des ouvrages et le stock aux 24 dates communes. Ne pas confondre
les écarts entre deux évaluations de GERG, les [écarts de pas de temps](README.md)
et les [écarts de minima](../minima.md). Une marge de pression négative
reste un dépassement même lorsque les deux calculs convergent.

## Le banc et le moteur local résolvent-ils bien la même journée ?

Pour les quatre rampes, comparer le premier passage chronométré de la CLI
avec table au premier passage chronométré du banc à 1 800/15 s. Aux 24
dates communes, les 135 pressions nodales, les 170 débits amont signés
et le stock sont identiques après lecture JSON. Les nombres de pas
acceptés coïncident aussi. Cette égalité ne compare ni les valeurs entre
ces dates, ni tous les champs internes, ni le coût des deux chemins.

Depuis ce dossier, le répertoire `runs` contient les [exports du banc](reproduction.md).
On peut vérifier la correspondance avec
`python3 -B comparer_banc.py "$out" "$runs"`.

## Vérifier le mode direct avec cache exact

Le [second chronomètre](cache_cli.py) reprend les quatre requêtes directes
du premier banc et la journée calme avec table. Il compare la totalité de
chaque sortie JSON avec la sortie initiale du même mode, après lecture et
sérialisation à clés triées. Seul l’identifiant d’exécution est retiré.
Aucun arrondi ni seuil de comparaison ne s’applique. Le
[relevé](cache-cli.json) donne les empreintes des requêtes, du moteur et
des sorties ainsi normalisées.

Le premier cas direct est exécuté trois fois, sans écarter le premier
passage. Les autres cas font chacun l’objet d’une mesure isolée. Les
chronomètres incluent le chargement, l’équilibre, la simulation et
l’écriture. Les deux binaires sont mesurés à des moments distincts sur
une machine partagée. Les variations de durée ne s’attribuent pas
intégralement au cache. Pour reproduire la comparaison, conserver dans
`$out` les dossiers de la première campagne et exécuter avec le nouvel
exécutable depuis `back` dans le conteneur.

```sh
python3 -B "$support/cache_cli.py" target/release/gazflow-back "$out" /results/second > /results/cache-cli.json
```

| Hausse | Mode | Premier binaire (s) | Avec le nouveau binaire (s) |
|---|---|---:|---:|
| 0,01 % | Direct | 37,104 | 30,679 |
| 1 % | Direct | 122,451 | 63,408 |
| 5 % | Direct | 168,667 | 99,693 |
| 10 % | Direct | 128,797 | 147,113 |
| 0,01 % | Table | 4,875 | 3,402 |

Les sept sorties du nouveau binaire correspondent à leur référence. En
direct à 0,01 %, les durées vont de 28,991 à 33,563 s. Avec une hausse de
10 %, le passage direct dure 14,2 % de plus. Sur le contrôle avec table,
la durée reste dans la plage initiale. La table suit un chemin distinct du
cache. Les médianes concernent la journée avec table du premier binaire
et la journée calme en direct du nouveau binaire. Les autres nombres
correspondent à un seul passage chacun.

Sur ce réseau la température est fixe, mais la pression varie sur de
nombreuses cellules pendant le calcul. Un état très proche d’un état
précédent demande toujours une inversion si les pressions diffèrent.
La vitesse du [banc avec compression](../../../../planning/cache42/README.md)
ne se transpose donc pas à chaque scénario.
