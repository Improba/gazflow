# Démarrage

Ce parcours lance GazFlow en local et conduit une première étude.

## Prérequis

- Docker
- Docker Compose

## 1. Récupérer un jeu de données

```bash
./scripts/fetch_gaslib.sh GasLib-11
```

## 2. Démarrer l’environnement

```bash
./scripts/dev.sh
```

## 3. Ouvrir l’application

- Interface : `http://localhost:9000`
- API du serveur : `http://localhost:3001`

L’application s’ouvre sur **Études** (`/`). **Carte** et **Espace d’étude** servent à examiner et modifier un réseau, **Outils** donne accès au transitoire, à N-1, au calage, à l’import et aux archives. Dans l’onglet **Stationnaire**, choisir un gaz prédéfini ou saisir la composition typée acceptée par la requête. L’API emploie la pression absolue et le débit massique signé. [Unités et champs d’entrée](architecture/api-v2.md)

## 4. Valider une nomination

1. Ouvrir **Études** et choisir **GasLib-11**.
2. Dans **Composition du gaz**, sélectionner **G20, méthane pur**. Garder le coefficient des soutirages à **1** et l’option **Respecter les débits nominés**. Choisir **Nomination du jour** ou **Nomination de pointe**, puis **Calculer**.
3. Lire le verdict et le tableau **Configurations examinées**. Il donne les choix retenus, le premier diagnostic de chaque configuration écartée et l’existence éventuelle d’un point vérifié. L’option **Gaz combustible des stations** indique si l’entrée de référence peut fournir aussi le combustible calculé au rejeu. Un résultat faisable comprend un rejeu hydraulique distinct ; les champs de preuve expliquent une infaisabilité certifiée.
4. Enregistrer le JSON ou le ZIP, ou choisir **Voir sur la carte** pour examiner le réseau et l’étude archivée. GasLib-11 s’ouvre sur **Schéma** faute de coordonnées géographiques. Cliquer sur un nœud pour lire sa pression absolue.

| Démonstration avec G20 | Débits nominés aux conditions normales du fichier | Minimum demandé à `exit01` | Résultat vérifié |
|---|---|---|---|
| Jour | 300 000 m³/h en entrée et en sortie | 20 barg | Deux stations en by-pass forcé |
| Pointe | 589 000 m³/h en entrée, 587 000 m³/h en sortie | 46 barg | Deux stations en service |

La recherche démarre à 60 bar absolus sur `entry01`. Pour chaque station, elle peut conserver la commande d’étude ou forcer le by-pass, soit quatre combinaisons au total. Avec le gaz H par défaut, la recherche de pointe peut se terminer sans point vérifié. La faisabilité reste alors ouverte. Les [hypothèses des deux démonstrations](science/validation/nominations/README.md#démonstrations-gaslib-11-dans-linterface) précisent le bilan de combustible et les différences avec la ligne de commande.

Le lien `/?run=<run_id>` ouvre directement une exécution v2 NoVa ou stationnaire. Dans l’onglet **Stationnaire**, choisir un nœud de référence et saisir sa pression absolue avant le calcul. [OpenAPI v2](contracts/openapi-v2.yaml)

## 5. Suivre un calcul transitoire

1. Ouvrir **Transitoire**, choisir le réseau et la référence de pression absolue initiale.
2. Saisir la durée en secondes. **Conditions initiales et profils** permet de fournir les commandes initiales et les profils aux limites si nécessaire.
3. Laisser **Résultats à conserver** vide pour garder chaque pas accepté. Saisir **1** pour obtenir uniquement l’état final ou **24** sur une durée de **86 400 s** pour une sortie par heure, de 1 h à 24 h. Le formulaire accepte de 1 à 10 000 résultats. Chaque instant demandé impose une fin de pas au solveur. Des sorties trop rapprochées peuvent être incompatibles avec son pas minimal. Garder tous les pas pour examiner les pics entre deux sorties.
4. Lancer l’étude et parcourir les résultats avec le curseur. Le compteur distingue les résultats publiés des pas acceptés. En cas d’arrêt, l’archive JSON contient les sorties déjà publiées, le motif et l’instant du dernier pas accepté, même entre deux sorties.

## 6. Importer, modifier et archiver

**Outils → Importer un réseau** accepte les fichiers GasLib ou des couches cartographiques avec leur correspondance typée. Après l’import, **Carte → Éditer** enregistre une topologie typée révisée. La révision est contrôlée par rapport à l’empreinte de la version ouverte.

**Outils → Archives** liste les exécutions v2 récentes. Saisir un identifiant d’exécution pour ouvrir un autre résultat enregistré, ou ouvrir une archive JSON depuis l’ordinateur. Un résultat v1 archivé porte son étiquette de modèle historique.

## Arrêt

```bash
./scripts/stop.sh
```
