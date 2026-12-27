# C05 · Une journée sur GasLib-4197

[Raffinement local et restitution automatique du stock sur la 1590 en relaxation](pilotage60/README.md)

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

[Durée totale et reproductibilité à deux et quatre threads](stabilite46/README.md)

[Temps par étape du solveur sur 4 197 nœuds](profil46/README.md) · Étude modifiée, 325 fins de pas.

[Rejeu sur les 4 197 nœuds avec commandes et limites modifiées](echelle40/README.md). Le changement du point de départ sépare ce cas de la comparaison des deux politiques ci-dessous.

[Chemins minimaux pour réalimenter le secteur 110](repair/README.md), variantes conditionnelles sur 17 nominations.

**Critère de couverture.** Les deux politiques doivent atteindre 86 400 s depuis le même état initial, produire les 24 sorties horaires détaillées et satisfaire chacune le bilan de masse final en valeur absolue à 10⁻⁷ kg. L’audit exige le succès des processus, les mesures mémoire et la concordance entre les pas observés et le rapport final. Les dépassements de pression restent visibles même si l’intégration réussit.

## R08 · Réplication de conduites indépendantes

Le [test analytique](../../../../../back/crates/gazflow-core/tests/transient_r08_replication.rs)
assemble dans une seule résolution N conduites avec chacune sa propre
pression amont. Les N − 1 vannes qui les relient restent fermées.
Chaque conduite horizontale de 3 000 m et de section 0,25 m² comprend
deux cellules. Le gaz idéal à 300 K vérifie RT = 150 000 J/kg.
L’inertie locale est conservée, sans frottement ni convection.

Avec t en secondes et u = x/L, le profil initial lance un déstockage.
La pression amont décroît de 5 Pa/s et la sortie prélève 5 kg/s.
La solution exacte des équations de continuité et de quantité de
mouvement est

```text
p(x,t) = p₀ − 5t                         Pa absolus
q(x,t) = 4,975 + 0,025u                  kg/s
M(t) = 750 p(x,t) / 150 000 = p(x,t)/200 kg
```

Le débit ne varie pas dans le temps et la pression est uniforme en
espace. La différence entre entrée et sortie vaut −0,025 kg/s, soit
−90 kg par heure. Avec p₀ = 3 000 000 Pa, le stock passe de 15 000 à
12 840 kg en 24 h par conduite. Les équations discrètes d’Euler
implicite sur ce profil affine reproduisent cette référence à l’arrondi
et à la précision de résolution près.

Le test fait croître N de 1 à 2 puis 8 sur 2 h et répète la série sur
24 h. À chaque heure il vérifie toutes les pressions aux nœuds et aux
points de maillage à 0,001 Pa près, les débits à 10⁻⁹ kg/s près et
l’absence de transfert entre conduites. Le stock global doit retrouver
à 10⁻⁶ kg près la somme analytique et N fois le résultat de la conduite
seule. Le résidu de bilan est limité à 10⁻⁸ kg par pas et 10⁻⁷ kg en
cumul. L’observateur exige un pas et un étage par heure sans réduction
ni rejet, même si la série conserve uniquement le dernier état.

La tolérance relative de résolution de ce test analytique vaut 10⁻¹⁴.
La tolérance de continuité reste à 10⁻¹². Ces réglages sont propres
au banc et ne changent pas ceux des études utilisateur. À 10⁻¹² de
tolérance relative, le résidu du pas à 21 h pour deux conduites vaut
1,032 × 10⁻⁸ kg, avec un cumul de 1,092 × 10⁻⁷ kg. Réduire la seule
tolérance de continuité à 10⁻¹³ ne suffit pas. Avec les deux tolérances
à 10⁻¹³, huit conduites dépassent la limite au pas de 6 h. Avec le
réglage retenu, les maximums absolus sur les 80 relevés horaires du banc,
contrôle dissymétrique inclus, valent 3,069 × 10⁻¹⁰ kg par pas et
3,418 × 10⁻⁹ kg en cumul, arrondis par excès.

Le contrôle dissymétrique relève de 20 000 Pa une seule des trois
pressions initiales et sa consigne. Seule la conduite centrale gagne
100 kg. Omettre sa référence de pression doit faire échouer la
validation stationnaire. Supprimer une liaison physique doit déclencher
le refus de connexité de la topologie. Le cas de gaz piégé dans un
calcul transitoire reste distinct.

Depuis `/app/back` dans le conteneur limité, lancer
`cargo test --locked -p gazflow-core --test transient_r08_replication -- --test-threads=1`.
Ces tests ordinaires ne requièrent pas le corpus. Leur similitude
hydraulique ne préjuge ni du respect des pressions sur GasLib-4197,
ni de la mémoire, du temps de calcul ou du transport de composition
sur ce réseau.

## Pressions du scénario tout ouvert

Le minimum de pression aux 808 pas du calcul sans réduction vaut
91,12888 bar absolus. Or, dans le fichier de réseau contrôlé, 689 sorties,
une source et un nœud interne ont tous un plafond de 71,01325 bar
absolus ou moins. Ces 691 nœuds dépassent donc leur plafond de plus de
20 bar à chaque pas. Pour les autres nœuds, le plafond est de
101,01325 bar, et le maximum observé de 101,04224 bar. Tous les planchers
restent sous les pressions calculées. Le nombre d’autres dépassements
varie de 7 à 13. Leurs identifiants ne se déduisent pas du seul décompte.

Le plancher le plus haut et le plafond le plus bas imposent un écart
d’au moins 50,39 bar. Le champ calculé s’étend sur moins de 10 bar à
chaque pas. Une simple translation du champ ne suffit donc pas. Le
[contrôle local de détente](../../../../../scripts/r08-4197/README.md)
compare deux initialisations stationnaires avec les mêmes soutirages.
Il ne s’agit pas d’une seconde journée ni d’une qualification terrain.

## Périmètre du calcul

Le [test](../../../../../back/crates/gazflow-io/tests/transient_day_4197_global.rs) emploie la topologie, le catalogue et la nomination GasLib-4197 `hot_2476`. Le [cas tout ouvert](../../../../../back/crates/gazflow-io/src/v2/gaslib/study.rs) fixe les commandes, la pression de référence à la borne supérieure de la source au plus grand débit nommé et le gaz des 32 injections hors sources par proximité dans le graphe. Ce sont des hypothèses d’étude. Chaque source porte un pseudo-constituant décrit par des grandeurs globales avec la loi pseudo-critique de Papay. Aucune composition moléculaire détaillée n’est qualifiée ici.

Le [profil](../../../../../back/crates/gazflow-io/tests/support/day_profile.rs) module les soutirages de ±10 % par une sinusoïde échantillonnée chaque heure et interpolée linéairement. Le débit de la source de référence absorbe le bilan. Les conversions des volumes normaux utilisent le mélange local. TR-BDF2 avance par pas imposés de 300 s au plus avec réductions possibles et mailles de 2 km au plus. Les 3 537 longueurs de conduite du fichier XML donnent 4 292 cellules en arrondissant chaque longueur divisée par 2 km à l’entier supérieur. L’audit vérifie ce total. Chaque conduite est représentée par une colonne de transport non vide. Si le maximum par conduite vaut M, le nombre total de parcelles doit donc se situer entre 3 536 + M et 3 537 × M. Les états conservés sont les sorties horaires. L’observateur parcourt chaque pas accepté.

| Politique | Traitement des parcelles |
|---|---|
| `raw` | Transport usuel sans la réduction C02. La règle usuelle de fusion des compositions identiques à la tolérance du moteur reste active. |
| `reduced` | [Réduction C02](../c02-quality-memory/README.md) avec classes de largeur 0,01 en fraction molaire et capacité de 256 parcelles par conduite. Aucun seuil d’espèce déclaré pour ce gaz global. |

Une capacité atteinte ne prouve pas qu’une nouvelle insertion a été refusée. Consulter la cause d’arrêt émise par le solveur. Un code 137 seul ne distingue pas un arrêt externe d’un épuisement mémoire.

## Reproduction

Depuis la racine, contrôler les trois SHA-256 avant de lancer un calcul. Le test Rust réémet les empreintes des fichiers lus dans le conteneur. L’absence d’un fichier fait échouer le test, y compris hors CI.

```sh
A=docs/science/validation/transient/c05
python3 -B "$A/audit.py" back/dat
python3 -B -m unittest discover -s "$A"
```

Respecter le [budget CPU commun](../../../../plans/plan-implementation-simone.md#calcul-multicœur-et-vectorisation). Précompiler la cible en mode release dans Docker avec `--no-run`. Lancer ensuite séparément les deux commandes ci-dessous dans deux conteneurs Linux neufs, depuis `/app/back`, avec le même exécutable et le corpus en lecture seule. Fixer la mémoire à 12 Gio, `CI=1`, OpenMP et BLAS à un fil, Rayon et le quota Docker au même budget disponible, au plus quatre CPU. Vérifier l’affinité, les quotas et l’absence d’autre charge GazFlow avant chaque départ.

```sh
cargo test --locked --release -p gazflow-io --test transient_day_4197_global \
  gaslib4197_global_gas_day_integrates_without_stopping -- --ignored --exact --nocapture
cargo test --locked --release -p gazflow-io --test transient_day_4197_global \
  gaslib4197_global_gas_day_with_parcel_reduction -- --ignored --exact --nocapture
```

Conserver pour chaque lancement un journal neuf réunissant les deux flux sans préfixes, le code de sortie réel, la révision, l’empreinte du binaire et les limites effectives. Relever séparément le pic du conteneur (`memory.peak` en octets sous cgroup v2) et `memory.events` avant sa suppression. Le groupe inclut les autres processus du conteneur et le cache de fichiers. Le maximum de `VmHWM` lu dans `/proc/self/status` à chaque pas ne couvre que le processus de test jusqu’au dernier relevé. L’audit conserve son plus grand relevé en Kio, même en cas de baisse ultérieure. Le délai `elapsed_s` va du début de l’initialisation au relevé, hors import, compilation et démarrage du conteneur.

Depuis la racine, avec les chemins et statuts réels dans les quatre variables ci-dessous, comparer les deux journaux. Pour un seul passage, omettre la seconde ligne d’options et choisir le mode correspondant.

```sh
python3 -B "$A/audit.py" back/dat \
  --mode raw --log "$RAW_LOG" --exit-code "$RAW_STATUS" \
  --compare-reduced "$REDUCED_LOG" --reduced-exit-code "$REDUCED_STATUS"
```

Le champ `numerical_pass` de la paire exige deux réussites. La section `common` limite les pics et les délais à la dernière heure détaillée commune. Elle compare à chaque heure commune le stock, le bilan, les extrema des pressions nodales et les violations par empreinte des couples (nœud, sens du dépassement). Les heures où les décisions diffèrent sont publiées, sans interpolation ni seuil d’équivalence ajouté. `outside_node_steps` additionne les dépassements sur tous les pas acceptés, indépendamment de leur durée. Il ne donne ni une durée ni un nombre de nœuds distincts. Deux réussites numériques ne démontrent ni la faisabilité du scénario ni l’équivalence physique des trajectoires.

## Traces historiques

Le 7 décembre, la version qui conservait chaque état complet a été tuée après 3 h 25 de calcul et 45,8 Go résidents. Les décomptes de 8 591 parcelles à 1 h et 44 714 à 6 h illustraient le coût de la rétention. Le banc actuel ne conserve que les sorties horaires.

Le 16 décembre, les deux processus ont été arrêtés sur demande, avec le code 137. Les préfixes ne sont pas des états de reprise et précèdent les contrôles d’identité et de séquence ajoutés à l’audit. Aucune journée complète n’est établie par ces traces.

| Trace | Dernier instant (s) | Pas | Heures | Pic de parcelles | Maximum par conduite | Pic observé (Kio) | Maximum de nœuds hors pression |
|---|---:|---:|---:|---:|---:|---:|---:|
| `raw` | 12 850 | 60 | 3 | 24 299 | 298 | 146 448 | 701 |
| `reduced` | 56 186,24675 | 238 | 15 | 7 409 | 175 | 255 204 | 702 |

Au dernier horaire commun, 10 800 s, les maxima observés depuis le départ sont de 20 301 et 4 329 parcelles, 256 et 61 par conduite, 123 540 et 103 840 Kio, respectivement. Dans les deux cas, jusqu’à 701 nœuds sortent des bornes publiées et la pire marge atteint −9,1965 MPa. Les délais observés de 208,70 s et 56,35 s sur poste partagé ne constituent pas une mesure de performance isolée.

## Refus à 256 parcelles du 17 décembre 2026

Sur la base `4d975b4` avec le banc C05, le processus `reduced` s’est terminé
avec le code 101 après 324 pas acceptés et 22 sorties horaires. La première
observation à 256 parcelles dans une conduite date de 81 150 s. Le dernier
état accepté, à 81 225 s (22 h 33 min 45 s), contient 8 635 parcelles.
L’essai suivant sur [81 225,000000000 s, 81 236,309929367 s] échoue dans
`pipe_1213` avec le motif
`limit of 256 parcels reached without an admissible inlet merge`. Cette
conduite relie `innode_1253` à `innode_1252` sur 2,10164899338 km, avec un
diamètre de 150 mm. Le message établit que le lot entrant à cet instant
ne peut rejoindre son voisin selon la règle C02. Il ne donne ni les
fractions molaires ni le sens d’entrée qui ont provoqué ce refus.

Le rapport de la tentative indique un résidu hydraulique normalisé de
1,02 × 10⁻¹⁴ et un déséquilibre relatif de masse de 1,59 × 10⁻¹⁶.
L’équation de quantité de mouvement de `pipe_2581[1]`, citée parce qu’elle
porte le plus grand résidu, satisfait la tolérance. La limite atteinte
concerne la représentation du gaz en parcelles. Le conteneur ne signale
aucun événement OOM. Le pic du groupe vaut 388 620 288 octets, le maximum
résident observé du processus 342 056 Kio, et le délai au dernier état
accepté 177,944 s. Ces mesures portent sur un seul passage en profil
optimisé avec quatre CPU autorisés, Rayon à quatre fils et 12 Gio de limite.

Le défaut de bilan cumulé à cet instant vaut +8,408 × 10⁻⁹ kg et le plus
grand défaut absolu d’un pas 1,859 × 10⁻⁹ kg. Il reste 5 175 s à calculer.
**Le critère de journée est refusé.** Les pressions nodales mesurées vont
de 9,112888 à 10,104224 MPa absolus. À chaque pas, entre 698 et 702 nœuds
sortent des limites, avec une pire marge de −9,254691 MPa et 227 110
dépassements cumulés sur les pas. Le scénario tout ouvert échoue donc aussi
au contrôle des pressions, indépendamment de la capacité des files.

L’empreinte SHA-256 du binaire est
`de902b3802f9993c93bf9697dd2bc78311166cb089ed55ad72234af7bb0fe3eb`,
celle du journal complet
`459ee445da5595ad2cef6df83e27b0c01fabd5989bc2fc06bc28848b72cf9706`.

## Journée sans réduction du 17 décembre 2026

Sur la même archive de `4d975b4` avec le test C05, le même exécutable et
les trois mêmes fichiers GasLib que pour le témoin à 256, le calcul
`raw` a atteint 86 400 s et produit les 24 sorties horaires détaillées.
Il a accepté 808 pas, rejeté 629 tentatives et effectué 586 réductions de
pas. Les 4 292 cellules ont requis 2 831 résolutions d’étage. Le défaut
de masse final est de +3,646 × 10⁻⁸ kg, le plus grand défaut absolu sur
un pas de 2,031 × 10⁻⁹ kg. Le contrôle individuel réussit. La paire reste
refusée puisque le témoin à 256 s’arrête à 81 225 s.

Le dernier stock de conduite vaut 89 044 258,12 kg. Le maximum atteint
806 433 parcelles sur le réseau et 13 511 dans une seule conduite. Le
maximum résident relevé aux pas acceptés est de 2 400 044 Kio. Le groupe
de processus atteint 2 980 433 920 octets, sans épuisement de mémoire.
Les pressions vont de 9,112888 à 10,104224 MPa absolus. À chaque pas,
entre 698 et 704 nœuds sont hors limites. On en compte 701 à la fin.
Le scénario tout ouvert ne permet donc pas de conclure à un service
admissible. Cette observation ne tranche pas la faisabilité d’autres
commandes sur le réseau.

| Mesure à la dernière heure commune, 79 200 s | Sans réduction | À 256 |
| --- | ---: | ---: |
| Durée depuis le départ (s) | 21 701,44 | 172,77 |
| Maximum résident observé aux pas (Kio) | 2 392 264 | 328 764 |
| Maximum de parcelles | 665 860 | 8 573 |

Les ensembles de dépassement par nœud et sens coïncident aux 22 sorties
horaires communes. Les écarts absolus maximaux à ces dates atteignent
74,064 kg pour le stock, 10,316 Pa pour la pression minimale et 5,469 Pa
pour la pire marge. L’accord des ensembles ne garantit ni l’égalité des
pressions ni l’absence d’écart entre deux relevés.

Le temps écoulé au dernier état sans réduction, 34 664,00 s, inclut une
suspension de 423,66 s après le pas 668 et des périodes de partage CPU
à partir du relevé 786. Seules les 22 h communes ci-dessus précèdent ces
changements. Ce passage isolé ne mesure pas un gain de vitesse sur 24 h.

Empreinte SHA-256 du binaire `de902b3802f9993c93bf9697dd2bc78311166cb089ed55ad72234af7bb0fe3eb`.
Empreinte SHA-256 du journal `bff894c93d08e08eeae7b4dcbc98abfebd79f5bec91a6d2ab8106c836f75a936`.
