# Continuité de service sur banc isolé D09

## Critères fixés avant essai

Le [protocole chiffré](../../scripts/d09/criteres.json) concerne le binaire de développement Linux sur une conduite fictive et des arrivées simulées. La recette crée une base protégée et des identités temporaires. Elle ne s’adresse à aucune installation. Les délais mesurés sont des objectifs de laboratoire, hors compilation.

| Mesure | Verdict attendu |
| --- | --- |
| Charge du consommateur B11 | Une journée ODRÉ en calcul avec au moins deux blocs durables et huit études simultanément en attente. Chaque soumission est acceptée en cinq secondes au plus. |
| Reprise après arrêt forcé | Vingt secondes au plus jusqu’à la première consultation protégée sur la copie restaurée. Retour à une journée complète en 180 s au plus, attente du bail de 60 s incluse. Aucune modification du bail. |
| Couverture | Deux tentatives pour la journée interrompue. Mêmes empreintes de blocs, mêmes pas, mêmes 24 sorties horaires et même bilan que la journée continue. Les huit études en attente restent identifiables. |
| Perte de données | Aucun job, bloc ou événement d’audit de l’instantané absent ou modifié lors de sa restauration. Une soumission volontaire après la capture doit manquer. Compter séparément ses traces et les blocs produits entre capture et panne. Rendre la période manquante visible avant de la resoumettre. |
| Accès | Démarrage sans registre refusé sur la copie protégée. Lecture anonyme et écriture par un lecteur refusées, y compris après restauration. |
| Décision synthétique | Exiger quatre refus sans effet puis une unique approbation autorisée. Retrouver la révision et les cinq événements d’audit dans la capture, la copie hors ligne et le service restauré. |
| Révisions | Modifier le réseau pendant le calcul, refuser une soumission sur l’ancienne empreinte puis restaurer la topologie. Les demandes figées conservent leurs entrées. Modifier la limite de fraîcheur du point de pression D07, vérifier son effet puis revenir au réglage initial. Refuser un changement d’unité incohérent. |
| Collecte | Après interruption du processus au paquet 40, reconstruire le rejeu complet sur une copie de la même source en dix secondes au plus. Attendre 105 paquets, 100 identifiants et une archive identique au parcours continu. Refuser une source ou une configuration modifiée pendant l’arrêt. |

La charge vise le consommateur unique du serveur. Aucun plafond d’admission ou d’occupation disque de la file n’est déduit. La journée représente du temps simulé. La restauration d’une copie après arrêt du premier processus qualifie le secours à froid sur ce banc. La réplication continue, la bascule automatique, la tenue pendant plusieurs jours réels et la disponibilité industrielle restent ouvertes.

## Rejouer

Le banc utilise [la file durable B11](campaigns-b11.md), [les permissions et sauvegardes D06](access-and-restore-d06.md), [le témoin D07](connecteurs-d07.md) et la conduite du corpus A02. L’horizon incomplet et le créneau absent suivent le principe de visibilité des manques du [banc cyclique D04](anticipation-d04.md). Les créneaux D09 sont des calculs transitoires B11 indépendants. Ils ne sollicitent pas la reconstruction d’état D02 ou les prévisions D04.

Dans un conteneur backend Linux jetable sans réseau externe, monter les sources, les scripts, les contrats et les fixtures du même état du dépôt. Appliquer le [budget CPU partagé](../plans/plan-implementation-simone.md#calcul-multicœur-et-vectorisation). Utiliser Python 3.11 ou ultérieur et un chemin de rapport neuf. Depuis `/app/back`, lancer les commandes suivantes.

```bash
python3 -B -m unittest discover -s /app/scripts/d09 -v
cargo build --offline --locked -p gazflow-server --features nlp-ipopt --bin gazflow-back
cargo build --offline --locked -p gazflow-study --example replay_d07
python3 -B /app/scripts/d09/continuite.py \
  target/debug/gazflow-back target/debug/examples/replay_d07 /tmp/d09.json
python3 -B /app/scripts/d09/admission.py /tmp/d09.json
python3 -B /app/scripts/d09/decision.py /tmp/d09.json
python3 -B /app/scripts/d09/rapprochement.py /tmp/d09.json
python3 -B /app/scripts/d09/test_rapprochement.py /tmp/d09.json
```

Le script lance uniquement ses processus enfants dans un répertoire temporaire, avec des ports attribués par le système et des identités jetables. Une interruption du lecteur est injectée immédiatement après l’écriture du curseur D07. Un second processus contrôle l’empreinte des données, du préfixe et de la correspondance, puis relit la source depuis l’origine. Ce rejeu complet nécessite un historique conservé. Le délai `connector.restart_s` va du contrôle du curseur à la lecture des résultats, une fois le service revenu. La correspondance change entre deux collectes, pendant que le serveur fonctionne. Le rapport D09 v2 vérifie aussi qu’une ingestion attestée avant la sauvegarde peut être publiée vers le collecteur simulé après restauration.

La référence et le calcul interrompu utilisent le profil ODRÉ rampe, un pas maximal de 60 s et des cellules de 1 000 m. Après observation du deuxième bloc ou d’un bloc ultérieur, le banc soumet huit études de cinq minutes, puis augmente d’un mètre l’altitude d’un nœud du réseau synthétique. Il exige HTTP 409 pour l’ancienne empreinte et remet le réseau à sa version initiale avant la sauvegarde. Un neuvième créneau est soumis après celle-ci. Le script arrête brutalement son serveur privé durant le calcul de la journée. Il utilise les commandes de maintenance D06 pour restaurer une base distincte et laisse expirer le bail B11 sans le modifier.

## Décision synthétique et audit

Avant la charge, un éditeur temporaire produit directement une archive de cinq minutes avec les entrées de `slot-0`. Cette exécution distincte ne passe pas par la file B11. Le lecteur et l’éditeur ne peuvent pas approuver (403). Le validateur ne peut ni imposer l’auteur dans la requête (400), ni approuver une autre empreinte (409). Le banc relit la décision encore vide après chaque refus. Il exige ensuite l’accord du validateur sur la bonne révision (200).

Dans `approved_decision`, les cinq identifiants HTTP sont confrontés au journal lu par l’administrateur. L’auteur, le rôle, la route, le statut, l’heure et la référence de l’approbation doivent correspondre. La route journalisée est un modèle sans identifiant d’étude. Le lien avec l’archive est établi par la ligne d’approbation et son identifiant d’audit unique. Le banc recalcule la révision D06 à partir des empreintes binaires du JSON exact et du ZIP. Il compare aussi l’empreinte de la décision, des événements et du résultat décodé avant sauvegarde, dans les deux copies SQLite puis après redémarrage, sans approuver à nouveau.

La relecture D10 contrôle toute approbation annoncée. Elle accepte les anciens rapports sans décision. Pour exiger le nouveau témoin, lancer aussi `decision.py`. Le rapport permet de relever des contradictions internes. Sans les fichiers SQLite temporaires, il ne permet pas de refaire l’extraction ni d’authentifier le producteur. Cette décision automatisée sur banc n’engage personne et ne vaut aucune approbation métier des plans D08.

## Lire la preuve

Le rapport JSON est écrit aussi en cas d’échec contrôlé. Consulter d’abord `passed`, `stage`, `failure` si présent et les objectifs `criteria`. Les empreintes des exécutables et du fichier de critères, ainsi que l’affinité CPU, identifient le banc. Les délais proviennent de l’horloge monotone du pilote. Le temps de file des créneaux repose sur les secondes Unix entières du serveur.

| Champ | Interprétation |
| --- | --- |
| `inventory`, `loss_after_capture` | L’inventaire compare chaque ligne des tables de jobs, de blocs et d’audit dans l’instantané, la source arrêtée et la copie restaurée avant son ouverture au service. Les identifiants absents sont ceux de la source. Une restauration peut réattribuer un identifiant d’audit postérieur à la capture. Conserver l’origine de chaque journal. |
| `coverage_at_restart` | Le statut `running` peut survivre à l’arrêt jusqu’à la fin du bail. La dernière seconde du dernier bloc durable est la seule couverture observée à la réouverture. Le reliquat n’est pas assimilé à un résultat acquis. |
| `gap_at_restart`, `slots` | Le créneau accepté après la capture manque à la reprise. Le pilote conserve la demande et son empreinte en dehors de SQLite, signale le trou, puis la resoumet deux fois avec la même clé et exige une seule exécution sur la nouvelle base. Aucun rattrapage autonome n’est déduit. |
| `reference`, `resumed` | Les empreintes portent sur les blocs complets, y compris les temps et sorties, puis le résultat terminal, hors identifiant de l’exécution. Le contrôle exige les mêmes entrées et les mêmes bilans. |
| `read_recovery_s`, `day_recovery_s` | Du signal d’arrêt au premier accès autorisé au calcul ou au constat de convergence de la journée. La restauration, les contrôles d’inventaire et le test de démarrage sans registre sont inclus. |

## Admission et reprise, mesure du 17 décembre 2026

**Une seule exécution instrumentée par version.** Sur cette étude synthétique en profil debug avec `nlp-ipopt`, les 13 admissions de la version corrigée respectent le plafond de cinq secondes. Le travail de calcul de l’empreinte est déplacé au démarrage et reste dans le délai de reprise. Les mesures ne suffisent pas à établir un percentile de latence ou un gain global. Une exécution antérieure sans instrumentation avait relevé un maximum de 6,535 s sans pouvoir l’attribuer à une requête.

| Mesure en secondes | Avant | Après | Plafond |
| --- | ---: | ---: | ---: |
| Démarrage du premier serveur jusqu’à l’annonce HTTP | 0,021 | 7,330 | 15 pour la sonde |
| Démarrage du serveur restauré jusqu’à l’annonce HTTP | 0,020 | 6,825 | 15 pour la sonde |
| Empreinte du binaire, premier processus | 6,262 | 7,306 | |
| Empreinte du binaire, processus restauré | 6,690 | 6,800 | |
| Admission la plus lente | 6,301 | 0,01921 | 5 |
| Panne jusqu’à la lecture autorisée du préfixe | 0,056 | 6,866 | 20 |
| Panne jusqu’à la journée complète, bail inclus | 64,972 | 64,048 | 180 |
| Reprise de la collecte D07 | 0,097 | 0,101 | 10 |

Les deux versions utilisent le même pilote, les mêmes critères, le même connecteur, une affinité sur les processeurs 0, 1, 3 et 6, un seul consommateur et une compilation terminée avant chaque mesure. La sonde de démarrage chronomètre la création du processus jusqu’à la détection de l’annonce HTTP, avec sondage toutes les 20 ms. Le délai de lecture après panne démarre avant l’arrêt forcé et inclut le démarrage du serveur restauré.

### Coût de chaque admission vu par le client

| Processus et demande | Avant, ms | Après, ms |
| --- | ---: | ---: |
| Initial, `reference` | 6 279,525 | 14,697 |
| Initial, `cold` | 18,791 | 19,207 |
| Initial, `slot-0` | 12,833 | 14,287 |
| Initial, `slot-1` | 12,511 | 13,745 |
| Initial, `slot-2` | 12,016 | 12,909 |
| Initial, `slot-3` | 11,801 | 14,544 |
| Initial, `slot-4` | 12,042 | 15,851 |
| Initial, `slot-5` | 15,215 | 13,270 |
| Initial, `slot-6` | 12,489 | 13,078 |
| Initial, `slot-7` | 12,822 | 12,281 |
| Initial, `slot-after-snapshot` | 12,506 | 13,346 |
| Restauré, nouvelle soumission de `slot-after-snapshot` | 6 300,669 | 14,548 |
| Restauré, doublon volontaire de `slot-after-snapshot` | 18,694 | 10,427 |

Avec `RUST_LOG=info,gazflow_admission=debug`, le serveur journalise les durées cumulées sans identifiant de tâche ni contenu soumis. Le [pilote](../../scripts/d09/continuite.py) corrèle les marqueurs en ordre d’arrivée sur ce banc à client unique synchrone. Les deux sections de `admission_observations` donnent le démarrage, le temps de calcul de l’empreinte et la chronologie de chaque soumission acceptée. Les champs de `server_us` détaillent le passage au traitement bloquant, l’accès au réseau et à sa révision, l’obtention de l’identité binaire, la sérialisation et l’empreinte des entrées, la validation de l’étude, l’écriture durable puis la relecture du ticket. Les durées SQLite englobent l’attente du verrou. Le reste du temps client, `outside_handler_s`, inclut entre autres le protocole HTTP et les contrôles d’accès.

Avant correction, les premières admissions ont attendu respectivement 6 263 570 et 6 283 346 µs dans l’obtention de l’identité binaire. Les validations ont pris 1 053 et 1 105 µs, les écritures 4 373 et 4 658 µs. L’identité est commune au consommateur et au traitement HTTP. Un appel peut attendre la fin d’un calcul commencé par un autre fil. La durée d’attente et celle du calcul partagé peuvent donc se chevaucher et ne se somment pas.

Le binaire serveur initialise désormais l’identité une seule fois avant d’ouvrir l’écoute HTTP. Il réutilise le même SHA-256 de l’image en cours d’exécution, lu sous Linux via `/proc/self/exe`. Les commandes de sauvegarde et de restauration ne le calculent pas. Une empreinte indisponible continue d’empêcher l’admission durable. Sur les 13 admissions après correction, la lecture de cette identité a pris au plus 3 µs. Le [contrôle de non-régression](../../scripts/d09/admission.py) refuse l’initialisation tardive pour chacun des deux processus, vérifie l’empreinte observée par rapport au binaire fourni au banc et conserve le verdict D09. Il échoue sur le témoin avant et réussit après.

### Identité des résultats et limites

Dans les deux essais, quatre blocs étaient durables lors de la panne, couvrant 3 780 s. La copie a restitué exactement ses dix tâches, 96 blocs et 18 entrées d’audit. Le même créneau manque dans les deux essais. Le lien avec une écriture du journal n’est pas établi par ces anciens rapports. Les deux tentatives de la journée ont abouti à 92 blocs, 1 463 pas et 24 sorties sur 86 400 s. Les empreintes des blocs et du résultat final sont identiques entre référence et reprise et entre les deux versions. Le rejeu D07 produit la même empreinte sur 105 paquets et 100 événements uniques. Les entrées figées incluent l’identité du serveur et diffèrent donc entre les deux binaires. Les empreintes des inventaires doivent coïncider entre capture et restauration à l’intérieur de chaque essai.

| Objet | SHA-256 |
| --- | --- |
| Critères inchangés | `a352dd76056d6dc167071e14443e66981ce4786320422a13d19b9fcbe77ef1c3` |
| Serveur instrumenté avant | `ec4d98ed1647b9a910d056d9df7027ff8322507d2524530a1330b98db1f51137` |
| Serveur instrumenté après | `4ce825989d0cdd1f7b820911dcfa2ef0581e584a1873775640a803c9bf6ec8c6` |
| Blocs de la journée | `9e75bef0916e00912952f380cbdd5047d0b78e0e956719feb53bd9b91963c5fe` |
| Résultat hydraulique | `eaec882150de1839c492dd6babd85c037a6d3aef7dbf6f979bc42745f5d5ab62` |
| Rejeu D07 | `e2fd69fc7c1c02732c15f5d2864f33fc005540c6ab9294424d0bb4fa1b451827` |

## Rapprocher les écritures postérieures à la capture

La perte simultanée d’une tâche et d’un audit ne suffit pas pour les associer. Dans le rapport D09 du 17 décembre 2026 de SHA-256 `635fe80fd092e743e5bb7e7ea7355a9284e6b290897b9eb18bdd2249c94b7023`, la capture contient 10 tâches et 25 audits. La source arrêtée en contient 11 et 26. La tâche `slot-after-snapshot` est absente à la reprise puis soumise deux fois. L’écriture 26 manque aussi. Ce rapport ne garde pas l’identifiant HTTP de la soumission. Son association avec l’écriture 26 reste donc indémontrée.

Le [lecteur complémentaire](../../scripts/d09/rapprochement.py) rend le code 1 pour cette preuve historique, le code 2 en cas de contradiction et le code 0 pour un rapprochement complet. Le [contre-test](../../scripts/d09/test_rapprochement.py) modifie uniquement des copies en mémoire. Le contrôle complémentaire s’ajoute à la recette D09 et à D10.

* Le banc dispose du pilote resté en mémoire et des deux bases privées arrêtées. Il garde l’identifiant de la tâche, l’empreinte de la demande, le SHA-256 des entrées figées par le serveur et le reçu `X-Gazflow-Audit-Id`. La route auditée ne contient pas la clé de tâche. Le reçu permet de confronter la réponse à la ligne du bon journal. Un même numéro peut être réutilisé après restauration, par exemple pour le premier accès anonyme refusé. `job_reconciliation` distingue les deux origines.
* Avant la réémission, le banc exige une absence HTTP 404 sur la copie, une source à zéro tentative en attente, une décision et son journal inchangés, un reçu et une demande concordants. Deux POST identiques doivent ensuite donner deux reçus distincts mais une seule tentative de calcul. Après la mesure des délais, la même clé avec un autre calendrier doit provoquer un conflit HTTP 409 sur le champ `id`. Le résultat doit rester inchangé. Aucune approbation n’est réémise.
* Un exploitant peut conserver ses propres demandes et reçus hors de la base. Un administrateur peut lire le journal de l’instance active. Si la source est perdue, son contenu postérieur à la capture reste inconnu. Faute de reçu, de source exploitable ou de certitude sur une exécution ou une décision, suspendre toute nouvelle émission et toute publication concernée, puis instruire l’écart. Conserver les deux journaux séparément. Ne jamais recréer une ligne d’audit ni redonner une approbation sur la seule foi d’un numéro.

Ce témoin concerne une tâche de calcul locale sans effet externe. Les empreintes permettent de détecter des contradictions internes. Elles n’authentifient pas un rapport et ne démontrent aucune garantie de livraison unique à un système tiers.

## Retour arrière

Conserver la source arrêtée, la capture et la liste externe des demandes tant que le rapprochement des écritures est incomplet. Bloquer les publications si la protection, un inventaire ou une empreinte diffère. Pour revenir à la topologie précédente, soumettre son contenu en indiquant l’empreinte du réseau courant. Après un conflit, relire la révision active. Pour les correspondances, reprendre le fichier vérifié de la collecte précédente et relancer un rejeu neuf. Si un autre binaire est requis, reprendre sa sauvegarde compatible et requalifier le préfixe. B11 vérifie le binaire avant de reconstruire les calculs interrompus. Ne pas supprimer les baux ou réécrire les tables pour accélérer la reprise.

Lors de l’essai complémentaire du 18 décembre 2026, le reçu 26 de la source correspond à la tâche postérieure à la capture. Le reçu 26 de l’instance restaurée appartient à un contrôle anonyme. La nouvelle soumission, sa répétition et le conflit sont identifiés par les reçus 37 à 39. Les sept contradictions introduites séparément dans des copies du rapport sont rejetées.
