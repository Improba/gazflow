# C12 et B13 · Reprise à la fin de la minute gelée

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

Cette expérience compare deux calculs des [huit scénarios C12](c12.md) à
un seul CPU. Le candidat doit restituer les mêmes sorties, les mêmes
décisions et les mêmes coûts que le recalcul. Les seuils de la recette C11
et le cas de refus `strict` sont conservés. Le code est réservé à la
fonctionnalité Cargo `c12-prefix`, désactivée par défaut. Aucun service
ne conserve de point de reprise entre deux études.

## Domaine

Chaque scénario effectue les deux recherches C11 avec un budget de 32
transitions et un candidat par recherche. Les deux commandes peuvent
diverger dès la deuxième minute. Le dernier instant commun de la famille
est donc 60 s, même si deux de ses candidats peuvent coïncider davantage.
Les sept premières variantes utilisent les mêmes seuils. La huitième
impose une tolérance de 0,1 kg pour le rapprochement du calendrier et du
stock au lieu de 1 kg. Elle ouvre sa propre famille et paie le calcul
initial de ses six pas.

Le [noyau expérimental](../../../../back/crates/gazflow-core/src/transient/prefix.rs)
est limité à un gaz idéal direct, trois nœuds, trois arcs, des mailles
d’au plus 1 km et 180 s à pas imposé TR-BDF2 de 10 s au plus. Le début
doit comporter exactement six pas détaillés de 10 s sans rejet, réduction,
changement de mode, redémarrage, saut à la coupure ou essai supplémentaire.
Les événements conditionnels, l’adaptatif, les sorties à la demande, le
transport de composition et la thermique sont refusés. Le contrôleur
vérifie l’absence d’historique de parcelles et d’état thermique. Une
expérience sur le mélange nécessitera de conserver et de contrôler ces
états en plus. La fermeture de la vanne à 120 s est traitée par
l’intégrateur habituel.

## Preuves et comptabilité

1. La [famille](../../../../back/crates/gazflow-study/src/planning/prefix.rs)
   lie le réseau, le modèle complet de départ, les sources, les bornes
   de stock, le premier créneau verrouillé, le budget et les seuils. Une
   seconde empreinte lie ces paramètres à l’état initial effectif, au
   diagnostic d’équilibre, à la fermeture physique et au calendrier des
   deux premiers nœuds temporels, limite gauche incluse. La suite du
   plan peut changer. Le rapport C11 conserve sa propre empreinte du
   calendrier complet.
2. Le noyau ne mémorise que les échantillons acceptés et déjà remis à
   l’observateur. Il conserve le dernier pas, le prochain pas proposé,
   le nombre d’étages et les valeurs nécessaires au redémarrage, dont le
   plancher de Courant, les modes et les cumuls. Les champs du contrôleur
   incompatibles avec une reprise dans ce domaine doivent être inactifs.
   L’empreinte du point de reprise lie ces pas, l’historique sérialisé et
   les paramètres. Les facteurs numériques de Newton restent en mémoire,
   partagés en lecture seule. La structure de maillage est reconstruite.
   Les facteurs ne sont ni sérialisés ni inclus dans l’empreinte.
3. Avec reprise, le contrôleur vérifie l’empreinte avant toute restitution.
   Les six échantillons passent à nouveau dans l’observateur ordinaire,
   dans le même ordre et aux mêmes temps. Celui-ci reconstitue le journal,
   les extrema avec leurs dates et emplacements, les couvertures et les
   bilans. Le premier calcul hydraulique propre à la branche commence à
   60 s. Une interruption d’intégration invalide la session.
4. Le lecteur compare les empreintes des pas détaillés et des diagnostics
   chaînés, le bilan à 60 s et le bilan final, la liste des instants
   acceptés, le nombre de rejets et les rapports complets C11. Il
   reprend aussi le [contrôle indépendant](../../../../scripts/c12/cases.py)
   des achats, du service, de l’écart de bilan et du stock. Toute
   divergence invalide la paire. Le candidat guidé de `strict` doit rester
   refusé sans économie publiable. Une interruption numérique ou externe
   empêche de conclure sur le temps.
5. Le témoin `ordinary` exécute la voie C11 habituelle dans le même binaire.
   Le témoin instrumenté `full` recalcule et vérifie le préfixe à chaque
   passage. Le mode `reuse` le calcule deux fois sur les seize candidats.
   Il doit restituer 14 × 6 = 84 pas acceptés et éviter 168 résolutions d’étage.
   Le compteur d’étages de la trajectoire comprend les étages du préfixe.
   Seul `solved_stages` en déduit les étages réutilisés. Les deux modes
   mesurés paient les contrôles d’identité. Les temps incluent les
   recherches et l’observation des pas.

## Reproduction

Utiliser le conteneur borné de [C12](c12.md#exécution), avec la capacité
hôte mesurée avant la réservation, le dépôt et les scripts montés, et un
répertoire de journaux persistant vide. Les seuls prérequis sont les
sources Rust du projet et `scripts/c12/{cases,campaign,prefix}.py` avec
`scripts/cpu/budget.py`. Le jeu d’entrée est généré localement, sans
corpus externe ni IPOPT. Depuis `/app/back`, exécuter successivement les
commandes suivantes.

```bash
cargo test --locked --release -p gazflow-study --features c12-prefix --test multi_period_planning c12_prefix -- --nocapture --test-threads=1
cargo build --locked --release -p gazflow-study --features c12-prefix --example c12_prefix
D=/app/scripts/c12
python3 -B -m unittest discover -s "$D" -v
python3 -B "$D/prefix.py" /out/prefix.jsonl --binary target/release/examples/c12_prefix --rounds 2 > /out/prefix-summary.json
python3 -B "$D/prefix.py" /out/prefix.jsonl
```

Le [lanceur](../../../../scripts/c12/prefix.py) vérifie le quota Docker et
l’affinité, épingle chaque enfant au même CPU et fixe Rayon et les
bibliothèques natives à un fil. Un seul enfant est actif. Le délai
maximal est de 20 s par processus, avec 256 Mio de réserve mémoire
et au moins 128 Mio disponibles pour le calcul au lancement. Les
contrôles négatifs changent séparément le seuil externe, la tolérance
du solveur, le profil initial, le réseau, le premier tarif ou le
contrôleur. Le témoin ordinaire, ces six refus attendus et une paire de
chauffe sont exclus des statistiques. L’ordre de chaque paire mesurée
alterne. Deux paires constituent un contrôle exploratoire.

Le résumé distingue le temps interne du lot, la durée de processus
incluant les échanges JSON, le temps CPU et le maximum de mémoire
résidente. `history_json_bytes` mesure la taille sérialisée des six
pas détaillés. Il exclut les facteurs et la mémoire auxiliaire. Ce
banc ne qualifie ni la reprise durable B11, ni le transport de mélange,
ni les réseaux à 135, 582 ou 4 197 nœuds. Il ne chiffre aucun gain de
production.

## Premier passage du 17 décembre 2026

Le binaire optimisé a parcouru les huit variantes dans un conteneur
limité au CPU 0, quota 1 et plafond mémoire de 4 Gio, sur un poste
partagé. Après une paire de chauffe, **deux paires mesurées** ont
alterné l’ordre des essais. Chaque mesure couvre les deux recherches
de chacune des huit variantes.

| Mesure par lot | Recalcul intégral | Reprise à 60 s |
|---|---:|---:|
| Médiane du calcul instrumenté (ms) | 22,305 | 18,442 |
| p95 et maximum du calcul (ms) | 23,515 | 18,529 |
| Médiane de bout en bout (ms) | 26,101 | 23,661 |
| Médiane CPU du processus (ms) | 24,013 | 20,370 |
| Pic résident maximal (Kio) | 18 896 | 18 896 |
| Étages réellement résolus | 592 | 424 |
| Pas restitués depuis l’historique | 0 | 84 |

Le calcul interne inclut la recherche des plans, les intégrations,
les contrôles et la construction des preuves. La durée de bout en bout
va du lancement du processus à la constatation de sa fin. Elle inclut
la lecture de l’entrée et la sérialisation des résultats, hors lecture
du journal par Python. Avec deux mesures, le p95 au rang supérieur est
le maximum. L’historique de six pas représente 18 622 octets en JSON par
famille, hors facteurs. Les pics résidents identiques ne permettent pas
d’en déduire le coût mémoire marginal.

Les deux modes reproduisent le rapport C11 ordinaire. Les empreintes
des sorties détaillées, des diagnostics et des bilans concordent entre
modes. Les sept paires économiquement comparables conservent leurs
décisions. Dans `strict`, le plan guidé atteint les 360 kg demandés et
reste refusé pour un écart de 0,583 kg contre 0,1 kg autorisé. Aucune
économie n’est affichée pour cette paire.

Les six contre-épreuves ont chacune obtenu le refus attendu. Les
douze tests Python C12 ont réussi, y compris les contrôles d’altération
du journal, des extrema et des compteurs. Le calcul et le processus
complet ont été plus courts avec reprise dans ce passage. Le faible
effectif et les autres charges du poste ne permettent pas une décision
de performance en production.

| Preuve | SHA-256 |
|---|---|
| Binaire | `ce805a5b87c240b1a2dd979a3631ee2a8608ddd95a1b8a1f69f1619d9770d9a1` |
| Journal de campagne | `46681a279feedda6ff1f3b35bb5d621bc7cb06ef83d034d650f029317adc4d7f` |
| Résumé | `8297c7cfdf83f1e17bc15d03caf53f8df73d851c98415096d608d645e1309221` |
| Rapports économiques et hydrauliques C11 | `2749ecfaa222fd66934296352cea6e6d7269526ea4c27df6f933c24b9dfc5f51` |
| Preuve commune des trajectoires et contrôles | `dab5a0ce86f3f0b48d6d1f20cb99ab66ff862e2a20aed85c7117ad4dd534110d` |
