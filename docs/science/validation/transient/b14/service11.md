# Trois journées de service sur GasLib-11

Le fichier local `service11.b14` porte la version `gazflow-active-day/v3`.
Il conserve les demandes de la [journée initiale](journee.md) du 11 et
les commandes du [cas de service](../../stations/service.md) au nominal.
Le jeu v1 et le [jeu de calibrage v2](calibrage.md) restent inchangés.
La nouvelle version contient exclusivement les trois variantes du 11
sur la révision `623edf83c276a9aa04fa30afc0c5e5d9ff8516fa5665d49e41a039f1d940ddb7`.
Les commandes sont synthétiques. Le fichier ne contient ni le réseau
ni les résultats du calcul.

Le [raffinement du pas et du maillage](maillage11.md) contrôle les trois journées à six résolutions, y compris les marges et variations de stock.

## Consignes et preuves du banc moteur

Avec s = sin(2πt / 86 400), les retraits prescrits aux heures entières
sont 30,675 f, 52,499 f et 52,499 f kg/s. Les injections imposées à
`entry02` et `entry03` valent 23,288 et 87,373 kg/s. Les autres variables
de la [recette B14](journee.md), dont les limites du réseau et des cartes,
sont conservées. Toutes les valeurs horaires sont reliées linéairement.
Les vitesses ci-dessous sont exprimées en tr/min, les pressions en bar
absolus. CS02 fonctionne en configuration 1, de même que CS01 en service.

| Variante | f | Pression à entry01 | CS01 | CS02 |
|---|---|---:|---|---|
| `nominal` | 1 + 0,01 s | 60 | 4 100 | 5 500 |
| `peak` | 1 + 0,01 s + 0,02 max(0, s) | 60 f | 4 100 | 5 500 × [1 + 0,5 max(0, f − 1)] |
| `outage` | 1 + 0,01 s | 69,25 f | Dérivation forcée | 5 500 |

Toutes les études emploient TR-BDF2 avec pas imposé plafonné à 300 s,
maille maximale de 2 km, tolérances de résolution relative de 10⁻¹⁰
et de continuité de 10⁻¹². Le bilan signé est limité à 10⁻⁷ kg. Le nominal
correspond à l’option de précision du 11 sur v1. Le soutien de
[pression](pointe11.md) en indisponibilité et le soutien de
[vitesse](pointe11-bis.md) en pointe sont de nouvelles commandes.

| Cas du banc | Pas acceptés | Bilan signé, kg | Observation |
|---|---:|---:|---|
| Nominal, précision renforcée | 288 | +5,34024 × 10⁻⁸ | Commandes nominales de service |
| Pointe avec les deux soutiens | 288 | +6,97336 × 10⁻¹⁰ | Minimum de 11 110,60 Pa au-dessus du seuil aux sorties 02 et 03 à 7 h |
| CS01 en dérivation avec soutien de pression | 288 | +1,61440 × 10⁻¹¹ | Minimum de 5 750 Pa sous le plafond d’entry01 à 6 h |

Les deux rejeux du banc sur la pointe réglée sont identiques entre eux,
de même pour l’indisponibilité. Les lectures avec les critères de
`check_active_day.reasons` ne relèvent aucun refus sur ces variantes.
En pointe, la marge minimale de pression haute à `entry02` vaut 18 864,81 Pa,
celle de pression basse à N04 vaut 61 832,80 Pa et celle de pompage de
CS02 vaut 522,10 J/kg. La marge de pression basse aux deux sorties en
indisponibilité vaut 84 535,52 Pa. La conduite restitue au total
683,45 kg en pointe et 2 834,71 kg en indisponibilité. Ces fins de
journée ne permettent pas de conclure à une économie à stock identique.

Ces observations ne requalifient ni les variantes initiales refusées,
ni la pointe avec le seul soutien de pression. Aucune réserve pour
une demande supérieure ou une erreur de mesure n’est démontrée.
Les tests HTTP ci-dessous vérifient séparément le passage par le serveur.

## Fichier et requête de calcul

Le [test d’export](../../../../../back/crates/gazflow-io/tests/support/pointe11.rs)
reprend la structure des études v2 avec `schema_version`, `duration_s`
et `studies` à la racine. Les trois études sont identifiées par
`11-service-nominal`, `11-service-peak` et `11-service-outage`. Chaque
étude fournit `size`, `network_sha256`, `variant`, `candidate_id`,
`description`, `active`, `conditions`, `model` et `boundary_profiles`.
Les trois sorties et la pression d’ancrage ont chacune 25 points,
même si la pression est constante.

La seule pointe ajoute
`boundary_profiles.station_speed_per_s.CS02_N04_N05` avec
`interpolation` valant `linear` et 25 `points` de champs `time_s` et
`value`. Les valeurs sont des tours par seconde, sans arrondi d’affichage.
La machine est `T_CS2_M4_2`, déjà déclarée dans la consigne initiale.
Le serveur conserve les autres commandes et les auxiliaires. Il exige
un profil démarrant à la vitesse initiale d’une station ouverte en
service, restant dans les bornes de la machine, avec des instants
strictement croissants à partir de zéro. Il maintient la dernière
vitesse. Un événement programmé ou conditionnel sur cette même station
entraîne un refus. Le champ absent ou vide ne change pas la sérialisation
historique des profils. Le contrat figure dans
[OpenAPI v2](../../../../contracts/openapi-v2.yaml).

Après comparaison de l’empreinte du réseau à celle du document lu sur
`GET /api/v2/networks/GasLib-11`, envoyer à `POST /api/v2/simulate/transient`
les seuls champs du modèle de l’étude avec `network_id` valant `GasLib-11`,
`delivery` valant `batch`, `duration_s` valant 86 400,
`initial.method` valant `steady`, `initial.conditions` et `boundary_profiles`
recopiés de cette étude. Le serveur lit une requête de calcul. Le fichier
`.b14` est un support de préparation côté client. Les anciennes versions
du navigateur qui vérifient uniquement v1 et v2 ne reconnaissent pas v3.
Omettre la rampe ou la remplacer par des sauts donnerait une autre étude.

## Reproduction

Dans le conteneur backend limité, avec le corpus d’import et un dossier
de sortie vide monté sur `/evidence`, exécuter les commandes depuis
`/app/back`. Le test d’export refuse d’écraser un fichier existant.

```sh
cargo test --locked --release -p gazflow-study --lib schedule::tests:: -- --test-threads=1
GAZFLOW_B14_SERVICE11_OUTPUT=/evidence/service11.b14 cargo test --locked --release -p gazflow-io --test transient_day_active pointe11::speed_support::export_service_days -- --exact --nocapture
GAZFLOW_B14_SERVICE11_FILE=/evidence/service11.b14 cargo test --locked --release -p gazflow-server --test api_v2 service11::replay_service_days -- --ignored --exact --nocapture --test-threads=1
```

Régénérer dans un fichier neuf et comparer les octets. Exécuter le
[test HTTP](../../../../../back/crates/gazflow-server/tests/api_v2/service11.rs)
deux fois à froid, conserver les statuts, et comparer les trois lignes
`B14-SERVICE-HTTP` de chaque journal stderr. La requête passe par le routeur
HTTP en mémoire sans ouvrir de port. Un contre-test impose un événement
concurrent sur CS02. Les contrôles portent sur l’équilibre, la durée,
le bilan, les pressions nodales publiées, les modes et marges des stations,
et le suivi de vitesse de CS02 à 10⁻⁶ tour/s près à chaque pas accepté.
Les contrôles internes des mailles et du combustible restent ceux du
banc B14. Le test exige aussi que la pression constante du nominal
laisse intacte l’empreinte de calcul de la même étude sans ce profil,
et que la suppression de la rampe en pointe change cette empreinte.

L’empreinte du fichier signe les octets d’entrée. L’empreinte serveur
des conditions couvre aussi le calendrier développé, l’état initial,
la durée, le modèle de gaz et la maille. L’empreinte des pas HTTP
signe les observations publiées. Aucune de ces trois empreintes ne doit
être confondue avec celle des états internes du banc moteur.

## Résultats sur le routeur

Le banc a produit le même fichier dans les deux profils de compilation.
Son empreinte SHA-256 vaut
`ece6218a420d164acaf025060afb0b9894f64961a3cc57b76d4084f8b65a76b9`.
Deux exécutions indépendantes du test HTTP optimisé produisent les mêmes
empreintes de pas et les mêmes mesures.

| Variante | Pas acceptés | Marge minimale de pression des nœuds, Pa | Défaut cumulé, kg |
|---|---:|---:|---:|
| Nominal | 288 | 13 951,86 | +5,3402 × 10⁻⁸ |
| Pointe | 288 | 11 110,60 | +6,9734 × 10⁻¹⁰ |
| Indisponibilité | 288 | 5 750,00 | +1,6144 × 10⁻¹¹ |

La pointe et l’indisponibilité puisent dans le stock du réseau. La réussite
de ces trois journées séparées ne qualifie ni leur enchaînement ni les
journées refusées du jeu initial ou du jeu de calibrage. Le contrôle
porte ici sur le routeur en mémoire. La reprise des archives et les droits
sur une autre installation font l’objet d’un essai distinct.

## Reprise sur une seconde installation de test

La [campagne dans le navigateur](../../../../../scripts/test-b14-browser.cjs)
écrit les trois ZIP et les rapports dans un dossier vide indiqué par
`GAZFLOW_B14_ARCHIVES`. Garder son journal dans `F1_LOG`. Utiliser le
fichier de consignes v3 de cette page et vérifier les pièces localement.

```bash
export GAZFLOW_B14_FILE="$PROOFS/service11.b14"
python3 -B -m unittest discover -s scripts/service11 -v
node scripts/service11/test-vitesse.cjs
python3 -B scripts/service11/archives11.py "$GAZFLOW_B14_FILE" "$F1_LOG" "$GAZFLOW_B14_ARCHIVES"
```

Le [lecteur](../../../../../scripts/service11/archives11.py) donne les trois
empreintes des ZIP et les variantes. Pour chaque entrée, fournir au
[parcours protégé](../../../../../scripts/test-b14-return-browser.cjs)
`GAZFLOW_B14_RETURN_ZIP` et `GAZFLOW_B14_RETURN_VARIANT`, ainsi que
`GAZFLOW_SERVICE11_BROWSER_LOG` pour le journal original,
`GAZFLOW_SERVICE11_B14_V1` et `GAZFLOW_SERVICE11_B14_V2` pour les fichiers
historiques intacts. Conserver les exports originaux à côté des ZIP.
Les profils historiques sont essayés avant de rattacher le bon fichier.

Sur la copie pilote du service, les trois variantes se rouvrent à froid.
Le contrôle compare 288 vitesses par variante. Il vérifie la rampe en pointe
et les deux vitesses constantes. Les deux autres fichiers sont refusés
pour chacune des trois variantes, tout comme une archive tronquée et
une modification de durée. Les deux rôles sans droit ne lancent aucun
rejeu. Ce contrôle automatique se distingue de la reprise par un ingénieur.
