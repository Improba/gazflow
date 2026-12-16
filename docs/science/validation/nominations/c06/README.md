# NoVa C06 · choix d’architecture et essai R09

Décision C06. Conserver l’énumération Rust et le rejeu hydraulique dans GazFlow. Autoriser un moteur de classement mixte facultatif derrière un contrat de données versionné. Pour cette recette, SciPy appelle HiGHS hors du cœur de calcul. IPOPT reste le moteur non linéaire facultatif du chemin NoVa existant. Ce lot livre un exemple de validation et ne change ni l’API ni les dépendances des crates.

## Frontière des responsabilités

1. La formulation construit les domaines des choix à partir du réseau, des alternatives déjà validées et des indisponibilités. La nomination, le modèle, les tolérances, les prix et les données de l’étude appartiennent à l’appelant. Une approximation de débit ne vaut que pour la formulation qui la déclare.
2. Le solveur mixte rend une combinaison candidate et un état de résolution de son propre modèle. Le contrat du prototype `gazflow-c06-candidate/v1` contient `case_sha256` (SHA-256 hexadécimal des octets de l’étude), `scenario` et `choices` (identifiant du groupe vers identifiant de l’alternative). L’étude résout elle-même ces identifiants en `Switch` et en commandes complètes. Le rejeu refuse un identifiant inconnu ou indisponible. Les débits auxiliaires restent au premier étage. Le prototype Rust reçoit l’enveloppe JSON, contrôle la version, l’empreinte sur les octets lus et le scénario avant l’énumération. Seule la référence exhaustive peut demander toutes les configurations.
3. Le calcul stationnaire essaie le point continu correspondant aux commandes. `nova::verify` rejoue ce point avec le modèle et la nomination de l’étude et vérifie notamment les pressions absolues, injections signées, limites d’ouvrages et enveloppes. Seul `VerifiedPoint` fournit un point vérifié. Le classement économique à service égal ne retient que ces points.

Un premier point vérifié est un résultat d’exploitation sous les conditions de l’étude. Une borne d’optimalité globale demanderait une relaxation démontrée et un objectif comparable au coût rejoué. Pour cette recette, le statut du modèle mixte, les refus d’un point hydraulique et les échecs de convergence ne démontrent aucune impossibilité physique globale. Les contradictions de masse ou de topologie prouvées indépendamment gardent leur portée dans le moteur existant.

## Référence, budget et repli

La référence utilise le vrai `nova::enumerate::enumerate_choices`, son ordre stable et le même rejeu que la voie mixte. Le rappel parcourt l’ensemble admissible du témoin même après réussite. Il publie `examined`, `remaining`, les verdicts et le meilleur coût vérifié. Dans le prototype, une alternative résout un seul point stationnaire sous commandes fixées. Le périmètre exhaustif est celui des configurations disponibles du témoin.

Les deux voies disposent de deux rejeux au plus par scénario. Le premier étage peut appeler HiGHS jusqu’à deux fois, avec 128 nœuds de branchement et une seconde par appel. La recette fixe un fil de calcul, la graine HiGHS à zéro et un écart relatif d’optimalité du modèle nul. Le temps est un plafond de diagnostic et peut dépendre de la machine. Un candidat refusé ou indéterminé est exclu des propositions suivantes de cet essai. Après exhaustion, plafond ou sortie invalide, le rapport conserve le motif. Pour une intégration future, l’énumération reprend les choix encore non essayés avec le budget restant. Un budget épuisé conserve la trace des choix restants et des cas indéterminés.

Sans SciPy ou avec `--without-milp`, la recette restitue directement la référence Rust bornée. Aucun module Python natif, solveur MILP ou IPOPT n’est appelé sur cette voie. L’exemple sait résoudre le témoin par le chemin stationnaire de base. Cette capacité de repli ne donne pas au chemin stationnaire de base les fonctions d’optimisation continue d’IPOPT sur des nominations plus générales.

## Réseau témoin et résultats

[Cas synthétique versionné](cas-r09.json). Trois nœuds, une station et une conduite de 10 km. Pression à l’entrée 3 MPa absolus, consigne station 4,2 MPa absolus. Demande à la sortie 40 kg/s (`−40 kg/s` en injection signée). Deux machines alternatives à piston et moteur électrique, courbes nominales identiques et coûts fixes fictifs 12 et 15 unités. Le coût représente une décision d’exploitation de ce témoin, indépendamment de la puissance calculée. Le débit positif `q_i` de chaque alternative sert au premier étage. Le modèle impose `Σx_i = 1`, `Σq_i = 40 kg/s` et `0 ≤ q_i ≤ 60 kg/s × x_i`, avec `x_i` binaire et fixé à zéro en cas d’indisponibilité. Il minimise le coût entier puis l’identifiant par ordre lexicographique. Les 60 kg/s sont un paramètre du modèle de classement, sans interprétation en enveloppe hydraulique certifiée.

| Scénario | Rejeux exhaustif / mixte | Meilleur coût vérifié | Observation hydraulique |
| --- | ---: | ---: | --- |
| Nominal | 2 / 1 | 12 | Les deux machines assurent le même service, sortie à 4 076 138,065 Pa absolus |
| Machine économique indisponible | 1 / 1 | 15 | Même pression et même débit livrés par la machine de secours |
| Pression terminale minimale de 4,3 MPa absolus | 2 / 2 | Aucun | Marge de pression −223 861,935 Pa pour les deux points |
| Deux machines indisponibles | 0 / 0 | Aucun | Domaine discret vide pour cette station |
| Puissance de la machine économique plafonnée à 1 MW | 2 / 2 | 15 | Le point 12 plafonné chute sous sa pression terminale requise de 3,9 MPa, avec −629 750,588 Pa de marge. Le point 15 est vérifié |

Chaque point retenu livre 40 kg/s. Les limites de 5 MW par moteur du cas nominal utilisent une courbe constante dont le coefficient est exprimé en kW. La voie mixte économise un rejeu dans le cas nominal. Ce cas ne mesure ni mise à l’échelle, ni gain de temps sur des réseaux GasLib, ni économie sur un coût réel.

## Déploiement et traçabilité

Le banc a été exécuté sous Linux x86-64, Python 3.12.3, NumPy 2.4.3, SciPy 1.17.1 et HiGHS embarqué 1.12.0. Les rapports portent l’empreinte de la fixture, les versions Python et solveur, le budget, l’ordre des propositions et les résultats de rejeu. Une distribution embarquée devrait aussi figer les empreintes des roues et de l’image, conserver l’inventaire réel des bibliothèques liées et leurs avis de licence. [SciPy 1.17.1](https://pypi.org/project/scipy/1.17.1/) · [NumPy 2.4.3](https://pypi.org/project/numpy/2.4.3/) · [Source de `milp` utilisée](https://github.com/scipy/scipy/blob/v1.17.1/scipy/optimize/_milp.py)

HiGHS 1.12.0 porte la licence MIT. SciPy porte une licence BSD et l’artefact Python comprend d’autres composants dont il faut vérifier les avis, avec ceux de NumPy, à partir de la roue retenue. Un exécutable HiGHS externe peut être envisagé après revue du paquet choisi, en conservant le contrat de données. Le prototype évite de distribuer les roues et garde les conditions propres à GazFlow. [Licence HiGHS 1.12.0](https://github.com/ERGO-Code/HiGHS/blob/v1.12.0/LICENSE.txt) · [Licence SciPy 1.17.1](https://github.com/scipy/scipy/blob/v1.17.1/LICENSE.txt) · [Conditions GazFlow](../../../../../LICENSING.md)

L’image Debian Bookworm actuelle installe `coinor-libipopt-dev`. Son paquet 3.11.9 documente notamment la Common Public License 1.0, tandis que la branche amont 3.14 porte l’EPL 2.0. Un examen de distribution doit donc partir de la version et des solveurs linéaires réellement livrés. Le binaire de recette construit sans `nlp-ipopt` n’a pas de dépendance dynamique à IPOPT. [Paquet Debian Bookworm](https://packages.debian.org/bookworm/coinor-libipopt-dev) · [Avis du paquet Debian](https://metadata.ftp-master.debian.org/changelogs/main/c/coinor-ipopt/coinor-ipopt_3.11.9-2.3_copyright) · [Licence amont 3.14](https://github.com/coin-or/Ipopt/blob/stable/3.14/LICENSE)

## Reproduire et contrôler

Depuis la racine du dépôt, après préparation de l’image de développement `back`. Le compilateur Rust tourne dans Docker. Les résultats restent dans un dossier temporaire. La première commande Python avec `-S` contrôle l’absence de SciPy. La seconde isole le cas où l’étage mixte est désactivé explicitement.

```sh
c06=docs/science/validation/nominations/c06
out="$(mktemp -d)"
export C06_REPO="$PWD"
docker compose run --rm --no-deps -T back cargo build --locked \
  -p gazflow-core --no-default-features --example c06_nova_replay
docker compose run --rm --no-deps -T back cargo test --locked \
  -p gazflow-core --no-default-features --example c06_nova_replay
cat > "$out/replay" <<'SH'
#!/bin/sh
set -eu
exec docker compose run --rm --no-deps -T back target/debug/examples/c06_nova_replay \
  "/app/${1#"$C06_REPO/"}" "$2" "$3" "$4"
SH
chmod +x "$out/replay"
python3 -S "$c06/compare.py" "$out/replay" "$out/unavailable.json"
python3 -S "$c06/compare.py" "$out/replay" "$out/disabled.json" --without-milp
python3 -m venv "$out/venv"
"$out/venv/bin/python" -m pip install --only-binary=:all: scipy==1.17.1 numpy==2.4.3
OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 "$out/venv/bin/python" \
  "$c06/compare.py" "$out/replay" "$out/mixed.json"
python3 "$c06/check.py" "$out/mixed.json" "$out/unavailable.json" "$out/disabled.json"
```
