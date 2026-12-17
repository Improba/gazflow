# R05, une journée avec reprise au minimum d’inventaire

Cette expérience complète le [banc arrêté au premier contact](../README.md).
Le réservoir, la conduite distribuée, le gaz idéal, le frottement nul,
les commandes de départ et les trois grilles restent identiques. Le
[protocole](criteria.md) indique les équations, le choix de réalimentation,
un contre-exemple et les seuils fixés avant l’intégration.

Le contact à 5 400 s ne signifie pas que le stock est nul. Le réservoir
contient alors 7 200 kg et la conduite 3 600 kg. Poursuivre la commande
de déstockage est interdit. L’essai passe à 8 kg/s d’alimentation au
contact, puis à 5 kg/s à 10 800 s. L’objectif est de maintenir le retrait
aval de 5 kg/s sur les 86 400 s, soit 432 000 kg livrés, et de retrouver
27 000 kg dans les deux ouvrages réunis. Un simple équilibrage de la masse
journalière avec 5,2 kg/s après contact serait insuffisant pendant le
premier écho de pression.

Le [test Rust](../../../../../../../back/crates/gazflow-study/examples/reservoir_pipe_r05/day24.rs)
repart de l’état accepté complet. Il vérifie l’identité du profil et
des stocks avec le relevé précédent, l’instant et la nature du premier
contact. La phase de reprise doit déclarer précisément le même contact
à l’origine locale de B07. Le stock doit ensuite augmenter strictement
et la borne haute rester inaccessible sur ce pas même si tout le débit
injecté restait dans le réservoir. Cette dérogation ne concerne que le
départ déjà vérifié au minimum. Un contact intérieur reste interdit.
L’exécution usuelle de `reservoir_pipe_r05` conserve ses sept chroniques
initiales. Aucune route serveur ne change.

Le [lecteur](verify24.py) appelle le contrôle du banc initial sur tout le
préfixe de déstockage. Il reconstruit ensuite, pour chaque grille, les
pressions et débits de tous les points de la conduite à partir de la
solution analytique du contact et de la commande prévue. Aucune valeur
mesurée dans la sortie du calcul ne sert d’entrée à la récurrence.
Le lecteur contrôle le calendrier, le contact, la reprise, les deux
stocks, les masses de chaque port, les bilans par pas et en cumul.
La fermeture du stock total seule ne suffit pas pour l’acceptation.

## Reproduction

Depuis `/app/back` dans le conteneur limité, monter un répertoire vide
sur `/evidence`. Les fichiers sont créés sans droit d’écrasement. Aucun
corpus externe ni solveur IPOPT n’est requis.

```sh
cargo test --locked --release -p gazflow-study --example reservoir_pipe_r05 -- --test-threads=1
GAZFLOW_R05_DAY_OUTPUT=/evidence/day24.json cargo test --locked --release -p gazflow-study --example reservoir_pipe_r05 day24::export_24h -- --ignored --exact --nocapture --test-threads=1
GAZFLOW_R05_DAY_OUTPUT=/evidence/day24-replay.json cargo test --locked --release -p gazflow-study --example reservoir_pipe_r05 day24::export_24h -- --ignored --exact --nocapture --test-threads=1
```

Depuis la racine du dépôt, avec les fichiers de sortie accessibles
aux mêmes chemins, lancer les vérifications indépendantes.

```sh
A=docs/science/validation/transient/r05/pipe/day24
python3 -B "$A/test_verify24.py"
python3 -B "$A/verify24.py" /evidence/day24.json --replay /evidence/day24-replay.json
```

Une erreur de calcul, un contrôle refusé ou des octets différents au
rejeu empêchent de conclure. La réussite concerne uniquement cette
commande et ce modèle. Après une discontinuité de débit, les pas de
75 à 300 s ne résolvent pas le premier aller-retour acoustique de
51,64 s. Le calcul en caractéristiques discrètes vérifie le schéma.
L’analyse continue séparée justifie la commande entre les sorties.
Aucun résultat n’est extrapolable tel quel à un stockage souterrain
ou à la dynamique d’une installation réelle.

## Résultats sur le banc de décembre 2026

Les deux sorties sont identiques octet par octet. Leur empreinte SHA-256
est `4d112ddc5e7c9d77e2d37e1ff1cbaaef3a527907aec22210fd1b3a1c58c1e455`. Le contrôle indépendant
retrouve les 288, 576 et 1 152 pas sur les trois grilles. Au contact
à 5 400 s, le réservoir contient 7 200 kg et la conduite 3 600 kg.
Sur chacune des trois grilles, 432 000 kg entrent et 432 000 kg sont
livrés sur la journée. Les stocks à 86 400 s retrouvent respectivement
18 000 et 9 000 kg à moins de 10⁻⁸ kg près. Le contre-exemple à apport
constant après le contact reste écarté par l’analyse continue.
