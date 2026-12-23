# Démonstration reproductible des dossiers d’étude

La recette A10 vérifie trois dossiers `gazflow-study/v1` par l’API v2. Le serveur source calcule et exporte chacun des dossiers. Un deuxième serveur doté d’une base et d’un catalogue vierges importe le ZIP, reconstruit le réseau et recalcule le transitoire. Les deux installations utilisent le même binaire. Les identifiants locaux changent et le résultat hydraulique complet doit rester identique.

| Dossier | Entrées | Calendrier et restitution |
|---|---|---|
| `gaslib11-jour.zip` | `nomination_jour`, deux stations en by-pass forcé, commandes figées du témoin G20 | Maintien de 1 800 s, Euler implicite à pas imposés de 300 s, une cellule par conduite, tous les pas publiés |
| `gaslib11-pointe.zip` | `nomination_pointe`, deux stations en service, configurations et vitesses figées du témoin G20 | Même calendrier que le jour. Vérification du mode et du débit positif des deux stations |
| `odre-centrales.zip` | Profil horaire public des centrales du 14 mars 2025, appliqué à la conduite fictive A02 | 24 h en paliers, Euler implicite à pas imposés de 60 s, mailles de 1 000 m, sorties horaires |

Les deux maintiens GasLib-11 vérifient le calcul à commandes fixes et le rejeu à froid. Les débits des nominations restent constants pendant ces maintiens. Pour la pointe à `exit01`, le rapport examine la borne basse nominée de 4 701 325 Pa absolus. La marge y vaut 27 678,95 Pa. La borne du réseau seul vaut 4 000 000 Pa absolus et la marge au même point vaut alors 729 003,95 Pa. La vue transitoire utilise les bornes du réseau. Le dossier ZIP rejoue les conditions hydrauliques. Conserver aussi la nomination et le rapport pour vérifier les exigences de livraison.

Le cas ODRÉ sert à contrôler la réduction des sorties sur une journée. Son débit est construit à partir d’une série de consommation publique. Les pressions sont calculées sur une conduite fictive. [Corpus et preuve A02](../../../testing/corpus/synthetic/odre/README.md)

## Témoin NoVa du front

Le test séparé `capture-nova` reprend les options de l’écran **Études**. Il sélectionne **G20, méthane pur**, un coefficient de soutirage de 1 et l’option **Respecter les débits nominés**. Pour chaque station, la recherche d’origine examine la commande d’étude et le by-pass forcé. Son départ à 60 bar absolus sur `entry01` est une initialisation de recherche. Le maintien transitoire emploie la pression absolue effectivement vérifiée avec GERG direct et les commandes publiées dans `outcome.replay_controls`.

| Témoin figé | Pression imposée à `entry01` (Pa absolus) | Pression vérifiée à `exit01` (Pa absolus) | SHA-256 des commandes |
|---|---:|---:|---|
| Jour | 6 251 734,007 | 4 972 627,576 | `81a753e584cd1d3fd2ca0925375c3c001e85bbb7a5a8392a9708556a47d62c87` |
| Pointe | 6 383 497,681 | 4 729 003,950 | `f4cb08d10ae7ab058c9defe2d74ef6cdd890d8c30b35f942f2a6aac9514dca6e` |

L’empreinte porte sur l’objet JSON `controls` encodé en UTF-8, avec les clés triées et sans espaces de séparation. Les témoins conservent les valeurs intégrales, les références des fichiers XML du front et les marges NoVa accompagnées de leurs tolérances. En pointe, les commandes placent les deux stations en configuration `1`. Elles imposent respectivement les vitesses de `T_CS2_M4` (58,988345 s⁻¹) et de `T_CS2_M4_2` (71,779637 s⁻¹). Le combustible stationnaire de référence vaut 0,436111 kg/s. Pour le jour, les deux commandes sont `forced_bypass` et le combustible est nul. [Témoin jour](commandes/gaslib11-jour-commandes.json) · [Témoin pointe](commandes/gaslib11-pointe-commandes.json) · [Démo originale](../nominations/README.md#démonstrations-gaslib-11-dans-linterface)

## Exécuter la recette

Utiliser Python 3.10 ou plus récent depuis la racine du dépôt. Démarrer deux serveurs A08 avec le même binaire. Le serveur source dispose du corpus GasLib-11 installé par `scripts/fetch-import-corpus.sh`. Le serveur de destination démarre avec une base distincte et un répertoire de données vide. Le couplage IPOPT est nécessaire pour le test NoVa séparé. Les rejeux transitoires lisent les commandes figées et passent directement à l’intégration hydraulique.

Vérifier la démo originale et produire de nouveaux témoins, si nécessaire.

```sh
python3 scripts/validate-demo-studies.py capture-nova \
  --source http://127.0.0.1:3001 --output /tmp/gazflow-a10-capture
```

Effectuer la recette de production et de rejeu avec les témoins documentés.

```sh
python3 scripts/validate-demo-studies.py verify \
  --source http://127.0.0.1:3001 --destination http://127.0.0.1:3002 \
  --output /tmp/gazflow-a10
```

Utiliser `--commands /tmp/gazflow-a10-capture` pour valider une autre capture explicite. L’option `--case jour|pointe|odre` permet d’isoler un essai. Utiliser une nouvelle base de destination à chaque invocation. Les trois ZIP réussis et le rapport `recette-a10.json` sont produits dans le répertoire de sortie. Une divergence dans un cas est consignée et donne un code de sortie non nul. Les autres cas restent évalués.

## Contrôles et portée

- Le script vérifie les SHA-256 des pièces du ZIP, l’intégralité du calendrier accepté et les instants publiés. Il exige un rejet HTTP 400 après modification d’une pièce dans une copie, sans nouvel identifiant de calcul. Il compare le dossier régénéré sur le deuxième serveur et les résultats des deux serveurs, y compris les contraintes actives, les marges publiées et le bilan intégral. Les identités locales de calcul et de réseau sont vérifiées séparément.
- Les trois requêtes initiales sont en temps relatif. Le dossier fixe la date UTC à la publication. Le rejeu doit reproduire exactement cette date et sa provenance. La comparaison vérifie cette origine avant de la reporter sur une copie de la réponse initiale. Un calendrier invalide ou différent et toute différence de résultat restent bloquants.
- Les limites et marges des stations sont contrôlées dans le détail des pas publiés, complet pour GasLib-11. Les marges de la nomination NoVa s’appliquent au témoin stationnaire. Le rapport donne l’écart de pression entre ce témoin et le maintien ainsi que la marge transitoire observée aux bornes basses des soutirages. Depuis [B06](../stations/b06.md), la recette confronte les extrema des débits de sortie et de combustible, les modes, les minima par contrainte et leurs dates au balayage intégral. Elle contrôle aussi les extrema normalisés et la couverture des marges.
- La conduite ODRÉ est calculée en sorties complètes puis horaires sur le même calendrier. Le balayage de la pression aval doit retrouver le maximum accepté à 7 260 s, supérieur au maximum horaire. L’archive horaire contient le calendrier accepté complet et le bilan intégral. Ce maximum aval est vérifié sur la trajectoire complète, car le bilan de pression nodale porte sur l’ensemble des nœuds. La recette compare aussi les bilans intégraux des deux restitutions.
- GasLib-39 relève du diagnostic A04 séparé. Les dix nominations partagent un réseau avec six bornes `pressureInMin` à zéro en bar. La lecture s’arrête à `CV_E.pressureInMin` avant tout calcul. [Diagnostic d’import GasLib-39](../../../testing/corpus/README.md#gaslib-39-diagnostic-des-bornes-à-zéro)

## Recette automatisée

La commande ci-dessous démarre deux processus dans un conteneur temporaire. Le second a un catalogue vide et sa propre base SQLite. Les ports 3001 et 3002 restent internes au conteneur. Le serveur lit la variable `GAZFLOW_PORT` et garde le port 3001 par défaut. Sur une révision propre avec les données GasLib-11 installées, exécuter depuis la racine du dépôt.

```sh
mkdir -p /tmp/gazflow-demo
GAZFLOW_BUILD_REVISION="$(git rev-parse HEAD)" docker compose run --rm --no-deps -T \
  -v /tmp/gazflow-demo:/evidence back sh /app/scripts/demo-studies.sh /evidence
```

La CI nocturne conserve le rapport, les trois dossiers et les témoins obtenus par la recherche NoVa séparée. La commande de rejeu utilise les commandes versionnées. Elle rejette le lot si le résultat diverge entre installations, si un dossier altéré est accepté, ou si une borne basse de soutirage est violée sur les six pas GasLib-11. Sur le premier essai, la plus petite marge en pointe vaut 27 678,95 Pa en sortie `exit01`. Cette marge est propre à la nomination de démonstration et au maintien sur trente minutes.

## Sources des dossiers

Les commentaires des ZIP de cette recette indiquent les crédits. Les six pièces du serveur et leurs empreintes sont conservées à l’identique.

- [GasLib-11](https://gaslib.zib.de/), [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/). © 2013 FAU Erlangen-Nuremberg, HU Berlin, LU Hannover, TU Darmstadt, University Duisburg-Essen, WIAS Berlin, Zuse Institute Berlin. Réseau traduit en JSON SI. Les nominations de démonstration et leurs commandes sont propres à GazFlow. Schmidt et al., [GasLib, A Library of Gas Network Instances](https://doi.org/10.3390/data2040040), Data 2(4), 40, 2017.
- [ODRÉ, centrales à cycle combiné](https://odre.opendatasoft.com/explore/dataset/conso-horaire-cccg-nat/), producteur cité dans le [manifeste](../../../testing/corpus/synthetic/odre/manifest.json), [Licence Ouverte 2.0](https://www.data.gouv.fr/pages/legal/licences/etalab-2-0). Profil horaire des centrales du 14 mars 2025, extrait le 16 décembre 2026, normalisé et appliqué à une conduite fictive dont la demande moyenne vaut 12 kg/s.
