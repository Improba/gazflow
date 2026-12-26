# GasLib-4197, quelle part du résultat change avec le stockage ?

Le banc sépare trois questions. La matière est-elle conservée à chaque pas ? La conduite retrouve-t-elle son stock de départ ? La pression calculée se stabilise-t-elle quand on raccourcit le pas ? **Une journée peut conserver la matière tout en terminant avec une tonne de moins.** Il faut alors regarder le flux net aux frontières et les consignes utilisées.

## Périmètre du rejeu

Les deux nominations publiques de [composition56](../composition56/README.md) sont celles de GasLib-4197, avec 4 197 nœuds, 4 466 liaisons et 3 537 conduites. Le profil de demande de la journée est synthétique. Le départ applique les commandes [isolement55](../isolement55/README.md) et les actions horaires [2476](../isolement55/2476act.json) ou [1590](../isolement55/1590act.json). Les limites XML restent intactes. Les commandes s’écartent du premier choix CDF dans 79 groupes sur 413. Ce banc distingue donc une **journée pilotée** de la nomination brute et des études à bornes modifiées.

Les [empreintes et paramètres](entrees.json) fixent les entrées, la commande, le calendrier, le modèle et la précision. On change uniquement `pipe_storage` à grille donnée, puis uniquement le pas maximal pour chaque loi. EOS Papay directe, mailles de 2 km au plus, composition prédite et corrigée, TR-BDF2 sans adaptation sur erreur, tolérances relative 2 × 10⁻¹³ et de continuité 10⁻¹⁴. Les réductions de pas sur rejet et l’alignement sur l’heure restent actifs. Plafond de 1 024 parcelles par conduite et largeur de fusion de 0,01. La consigne finale, réglée en isotherme, reste inchangée. Le modèle thermique complet est désactivé. La relaxation agit sur la masse volumique de stockage, avec son propre échange gaz-paroi.

## Moteur corrigé, révision 9293b12c

Le [rapport complet](corrige.json) contient 16 journées de 86 400 s.
Les 1 611 648 pressions horaires et 88 575 débits observés sont dans les
bornes. Le plus grand défaut cumulé recalculé vaut 2,067 × 10⁻⁸ kg,
sous le seuil de 10⁻⁷ kg. Le maximum atteint 825 parcelles par conduite
et 11 739 au total. Le pic résident maximal est de 441,4 Mio. Le binaire
release a l'empreinte `b2f79d5a812ec6ae269d88a58bfdf24ebbfc3c69b9d785a26c9290a9defc99ce`.

Les trois écarts de pression sont calculés aux 24 heures rondes pour les
paires 300 / 150, 150 / 75 et 75 / 37,5 s. Les quatre variations de stock
sont données aux pas de 300, 150, 75 puis 37,5 s.

| Nomination | Stockage | Max. tous nœuds (Pa) | Écart quadratique moyen hors nœuds figés (Pa) | Stock final moins départ (kg) |
|---|---|---|---|---|
| 2476 | Isotherme | 27,17 / 23,57 / 3,10 | 3,703 / 0,331 / 0,226 | −2,29 / 2,17 / 3,37 / 3,72 |
| 2476 | Relaxation | 26,12 / 66,14 / 69,38 | 3,301 / 1,018 / 0,128 | −1 161,29 / −1 154,35 / −1 152,44 / −1 151,71 |
| 1590 | Isotherme | 31,04 / 10,92 / 16,41 | 3,053 / 0,783 / 0,207 | −4,76 / −25,21 / −27,83 / −28,29 |
| 1590 | Relaxation | 93,60 / 21,84 / 24,07 | 2,933 / 0,855 / 0,217 | −1 322,31 / −1 329,46 / −1 331,60 / −1 332,16 |

**Seule la 2476 isotherme passe les deux critères de décroissance.**
Sur les trois autres séries, le maximum de la dernière paire se situe
à `innode_3133`. Les moyennes quadratiques hors nœuds figés décroissent
sur les quatre séries. À 37,5 s, le passage à la relaxation change le
stock final de −1 155,43 kg pour 2476 et de −1 303,87 kg pour 1590.
La différence entre lois dépasse largement celle des deux derniers pas.
La commande finale a été réglée en isotherme. Ce test ne détermine
pas quelle loi représente le mieux la réalité.

À 300 s, les durées mesurées isotherme et relaxation atteignent
444,31 et 434,96 s sur 2476, 440,36 et 447,40 s sur 1590.
Aucune des quatre journées ne respecte le délai de 300 s ni la
restitution à moins de 1 kg. Les douze journées plus fines dépassent
aussi ces deux valeurs. Le verdict d'ensemble reste négatif.

### Écart entre moteurs à entrées et grille identiques

Le [rapprochement des traces](comparaison.json) vérifie les empreintes des
fichiers et des états initiaux. Les écarts de stock sont signés, moteur
corrigé moins référence. Les maxima de pression sont en valeur absolue.
Chaque colonne suit l'ordre 300, 150, 75 et 37,5 s.

| Nomination | Stockage | Maximum tous nœuds (Pa) | Maximum hors nœuds figés (Pa) | Écart de stock final (kg) |
|---|---|---|---|---|
| 2476 | Isotherme | 22,95 / 0,00 / 10,13 / 5,33 | 22,95 / 0,00 / 10,13 / 0,29 | 0,2158 / 0,0000 / 0,0433 / 0,0012 |
| 2476 | Relaxation | 81,73 / 386,42 / 0,00 / 0,29 | 24,01 / 5,74 / 0,00 / 0,29 | −0,0365 / 0,0169 / 0,0000 / −0,0001 |
| 1590 | Isotherme | 93,32 / 41,37 / 42,84 / 18,61 | 16,28 / 4,63 / 1,16 / 0,29 | −0,1025 / 0,0082 / −0,0762 / 0,0001 |
| 1590 | Relaxation | 54,29 / 16,44 / 32,88 / 21,19 | 18,39 / 16,44 / 1,16 / 21,19 | 0,0088 / 1,5129 / −0,0017 / −1,3900 |

Le maximum de 386,42 Pa est observé à 20 h au nœud `innode_3133`.
Un effet subsiste aussi sur des nœuds mobiles. Sur 1590 en relaxation
à 37,5 s, l'écart de 21,19 Pa est localisé à `innode_1758` à 19 h.
Le [premier pas](#diagnostic-séparé-du-premier-pas-et-des-rejets-c4)
peut différer entre moteurs. Les durées sur hôte partagé ne permettent
pas d'attribuer un gain de vitesse à un changement de méthode.

## Première paire de référence, moteur 26714570

Chaque journée dispose d’une part de deux processeurs, avec deux fils Rayon et un fil OpenMP. Au plus deux parts s’exécutent en parallèle sur des cœurs distincts. Les temps et pics mémoire sont ceux du calcul observé sur machine partagée. Les dates, pressions, indicateurs, stocks et débits de tous les pas communs entrent dans une empreinte de trajectoire. Les durées, la mémoire et les quatre nouvelles colonnes de pression et de parcelles sont retirées avant comparaison. L’identité de cette empreinte n’est testée qu’à départ identique, loi par loi. La comparaison entre grilles ne mélange jamais deux versions du moteur.

La [paire 2476 à 300 s](resultats.json) couvre les 86 400 s avec le même stock initial de 33 442 486,803 kg. Le passage à la relaxation réduit le stock final de **1 158,753 kg** à commande identique. Aux 24 heures rondes, les pressions diffèrent de 111,81 Pa en moyenne quadratique et de 615,06 Pa au maximum, à `innode_1758` à 14 h. Cette paire mesure une sensibilité à la loi de stockage. Elle ne permet pas de choisir la loi la plus exacte ni d’établir une convergence.

| Loi | Pas acceptés / rejetés | Parcelles max. par conduite / total au pic | Stock final moins départ (kg) | Défaut maximal (kg) | Durée (s) | Pic (Mio) |
|---|---:|---:|---:|---:|---:|---:|
| Isotherme | 324 / 16 | 174 / 7 147 | −2,504 | 6,74 × 10⁻⁹ | 643,6 | 367,0 |
| Relaxation | 316 / 14 | 183 / 7 006 | −1 161,257 | 7,09 × 10⁻⁹ | 561,4 | 384,0 |

Les deux trajectoires reproduisent celles du 25 sur les champs communs. Les 100 728 pressions horaires par journée et les 3 200 débits de contrôle cumulés respectent leurs bornes. Le stock et la durée manquent les cibles de 1 kg et 300 s pour chaque loi. Les journaux contiennent respectivement quatre et cinq diagnostics de factorisation LU de faer. La [couche d’algèbre linéaire](../../../../../../back/crates/gazflow-core/src/linalg.rs) intercepte ces échecs numériques. Les deux journées ont atteint leur terme.

## Quatre grilles du moteur de référence

Les [seize journées](resultats.json) sont complètes. Les huit trajectoires des deux
premières grilles recoupent les archives du 25 sur les champs communs. Les 1 611 648
pressions horaires et 88 640 débits observés restent dans les bornes. Le maximum
du défaut cumulé recalculé est de 2,35 × 10⁻⁸ kg par excès. Le pic atteint
643 parcelles par conduite et 10 964 au total. Les durées s'échelonnent de
509 à 1 736 s et le pic résident maximal atteint 568,2 Mio.

Les triplets de pression comparent 300 à 150 s, 150 à 75 s, puis 75 à 37,5 s,
aux 24 heures rondes. Les quadruplets de stock sont donnés dans l'ordre des
quatre pas décroissants. Les nœuds figés restent dans le maximum décisif.

| Nomination | Stockage | Max. tous nœuds (Pa) | Écart quadratique moyen hors nœuds figés (Pa) | Stock final moins départ (kg) |
|---|---|---|---|---|
| 2476 | Isotherme | 15,69 / 24,75 / 8,04 | 0,899 / 0,450 / 0,133 | −2,50 / 2,17 / 3,33 / 3,72 |
| 2476 | Relaxation | 383,85 / 320,28 / 69,38 | 1,053 / 0,331 / 0,152 | −1 161,26 / −1 154,37 / −1 152,44 / −1 151,71 |
| 1590 | Isotherme | 53,69 / 10,92 / 42,01 | 1,641 / 0,401 / 0,130 | −4,65 / −25,22 / −27,76 / −28,29 |
| 1590 | Relaxation | 38,24 / 29,41 / 32,16 | 1,387 / 0,401 / 0,237 | −1 322,32 / −1 330,98 / −1 331,60 / −1 330,77 |

Seule la 2476 avec relaxation satisfait les deux décroissances exigées.
Sur la dernière paire isotherme de 1590, le maximum passe de 42,01 à
3,74 Pa si on retire les nœuds figés. Le nœud `innode_3133` détermine
le maximum inclusif. L'écart entre les deux lois de stockage à 37,5 s
reste de −1 155,43 kg pour 2476 et −1 302,48 kg pour 1590 en fin de journée.

## Archives du 25 décembre, deux grilles

Le [rapport de relecture](archive25.json) provient de **huit traces complètes antérieures**. Leur exécutable est identifié par SHA-256, sans preuve de la révision Git exacte. Elles ne sont jamais combinées aux sorties du moteur du 26 décembre. Les temps sont exploratoires, relevés avec trois fils. Les minima portent sur les fins de pas, avec le signe du stock moins le stock initial.

| Nomination | Pas max. (s) | Loi | Pas acceptés | Minimum (kg) | Fin à 24 h (kg) | Temps (s) | Pic (Mio) |
|---|---:|---|---:|---:|---:|---:|---:|
| 2476 | 300 | Isotherme | 324 | −164 882,73 | −2,50 | 303,9 | 367,5 |
| 2476 | 300 | Relaxation | 316 | −164 066,45 | −1 161,26 | 295,4 | 385,2 |
| 2476 | 150 | Isotherme | 609 | −164 884,43 | +2,17 | 385,3 | 369,5 |
| 2476 | 150 | Relaxation | 613 | −164 068,91 | −1 154,37 | 373,9 | 386,2 |
| 1590 | 300 | Isotherme | 325 | −165 497,57 | −4,65 | 299,7 | 366,2 |
| 1590 | 300 | Relaxation | 319 | −164 691,71 | −1 322,32 | 292,0 | 385,1 |
| 1590 | 150 | Isotherme | 601 | −165 494,29 | −25,22 | 394,5 | 370,9 |
| 1590 | 150 | Relaxation | 607 | −164 689,49 | −1 330,98 | 387,1 | 388,6 |

Les huit journées atteignent 86 400 s. Aucune sortie de pression ou de débit n’est signalée. Le défaut maximal reconstruit sur tous les pas vaut 1,29 × 10⁻⁸ kg. La variation de stock suit l’intégrale nette des échanges aux frontières. La cible de restitution à moins de 1 kg échoue déjà en isotherme à 300 s.

Pour la 2476 à 300 s, les minima **aux heures rondes** de −164 439,35 et −163 620,29 kg reproduisent la note de composition56. Les deux minima observés en fin de pas surviennent plus tôt, à 38 100 et 38 037,04 s. La cadence d’observation change donc la valeur du creux.

### Pressions aux 24 heures rondes

| Nomination | Comparaison | Écart quadratique moyen (Pa) | Maximum tous nœuds (Pa) | Maximum hors nœuds figés (Pa) |
|---|---|---:|---:|---:|
| 2476 | Lois à 300 s | 111,81 | 615,06 | 615,06 |
| 2476 | Lois à 150 s | 111,85 | 600,38 | 600,38 |
| 2476 | Isotherme, 300 / 150 s | 0,90 | 15,69 | 15,69 |
| 2476 | Relaxation, 300 / 150 s | 4,07 | **383,85** | 14,93 |
| 1590 | Lois à 300 s | 109,72 | 588,52 | 588,52 |
| 1590 | Lois à 150 s | 109,71 | 587,83 | 587,83 |
| 1590 | Isotherme, 300 / 150 s | 1,71 | 53,69 | 31,07 |
| 1590 | Relaxation, 300 / 150 s | 1,41 | 38,24 | 38,24 |

Sur 2476 en relaxation, `innode_3133` garde entre 20 h et 24 h une pression de 5 484 535 Pa à 300 s et 5 484 919 Pa à 150 s. Les pressions sont aussi figées de 4 h à 11 h. Ce diagnostic applique la définition de composition56, à 0,001 Pa près entre deux heures adjacentes. La trace horaire ne donne ni l’instant exact ni la cause d’une fermeture. Le maximum sur **les 100 728 valeurs**, nœuds figés inclus, reste le critère principal. Deux grilles ne donnent aucune tendance de convergence.

### Pourquoi la 1590 ne recoupe pas exactement composition56

Deux amorces de Newton correspondent aux mêmes commandes. Entre leurs états stationnaires, le maximum d’écart de pression est de 1,38 × 10⁻⁵ Pa, celui de débit de 5,69 × 10⁻¹⁴ kg/s. Pourtant, le stock initial de composition56 dépasse de 769,441 kg celui du 25. Le [calcul par volumes XML et densités des mailles](amorce.py) retrouve la différence à 2 × 10⁻⁹ kg près. Les conduites à débit nul `pipe_2146` et `pipe_2147` contribuent pour +565,845 et +203,704 kg avant les autres contributions. Le [détail](amorce1590.json) localise l’écart sans établir sa cause numérique. Ce calcul compare des différences de masses stationnaires. Il ne remplace pas l’intégration des demi-mailles du bilan transitoire.

Chaque comparaison de lois ou de pas impose un état initial identique, densités comprises. Pour 1590, le contrôleur ne compare pas les fins de journée à celles de composition56. Pour 2476, l’amorce et les stocks initiaux coïncident.

## Contrôles et limites

Le [contrôle Python](controler.py) relit les XML et les champs SI avec les fonctions de [secteurs54](../secteurs54/verifier.py). Il vérifie 23 284 bornes au départ puis recalcule les bornes nodales aux 24 heures et celles des cinq régulateurs observés à chaque pas (1, 80, 86, 91 et 110). Pour les autres débits et les pressions intermédiaires, il dépend des compteurs et listes d’écarts de l’observateur Rust. Les tolérances de mesure du banc restent de 1 Pa et 10⁻⁸ kg/s. Le bilan est recalculé sur chaque pas à partir du stock, de sa valeur initiale et de la masse nette cumulée. Le contrôle exige un défaut absolu d’au plus 10⁻⁷ kg, la couverture de 24 h et les limites à chaque fin de pas. La plus longue durée non observée est consignée. Une excursion entre les fins de pas reste possible.

Le rapport sépare les critères historiques de [restitution et de durée](../isolement55/controler.py) à 300 s de la [comparaison temporelle](../pas55/critere.txt). Les seuils de 1 kg et 300 s sont aussi affichés à titre indicatif aux pas fins. La tendance requiert au moins trois grilles complètes et la décroissance stricte du maximum tous nœuds et de l’écart quadratique moyen hors nœuds figés. Une journée interrompue, absente ou refusée ne valide aucune paire. Les archives ne contiennent pas le nombre de parcelles effectivement atteint. Le nouveau lanceur le mesure à chaque pas. Aucun des deux formats ne fournit le stock ramené à température commune.

Il s’agit d’une comparaison de lois et d’un contrôle numérique interne. La précision sur le terrain, la validité de l’échange thermique et la parité industrielle restent ouvertes.

## Reproduire les deux campagnes

Utiliser deux copies jetables du backend avec ce dossier de validation, l’une à la révision `267145707c10ac1e298268951f7de9a67536036b`, l’autre à la révision `9293b12c58679ed3f3aa4d0b2daa658468002e2d`. Dans chaque copie, prévoir un répertoire de résultats différent pour chaque binaire. Appliquer le [correctif d’instrumentation](relaxation.patch) dans cette copie, sans modifier l’exemple d’origine.

```bash
d=docs/science/validation/transient/c05/relaxation57
e=back/crates/gazflow-io/examples
patch --fuzz=0 --output="$e/relaxation57.rs" "$e/echelle40.rs" < "$d/relaxation.patch"
python3 -B "$d/test_relaxation.py"
```

Dans Docker, utiliser [le budget CPU](../../../../../testing/cpu-budget.md) et monter les sources backend sous `/app/back`, la documentation sous `/app/docs`, les scripts sous `/app/scripts`, le corpus complet en lecture seule sous `/archive`, une sortie neuve sous `/out` et un `dat` temporaire inscriptible sous `/app/back/dat`. Ne jamais écrire dans l’archive. Si le départ contrôlé existe déjà, monter le corpus également en lecture seule sous `/app/back/dat`, les entrées préparées sous `/out/isole`, puis sauter la préparation.

```bash
cd /app/back
export OMP_NUM_THREADS=1 RAYON_NUM_THREADS=2 CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=1 GAZFLOW_MAX_THREADS=2
d=/app/docs/science/validation/transient/c05
b="$PWD/target/release/examples/relaxation57"
cargo build --locked --release -p gazflow-io --example relaxation57
sha256sum "$b"

# Préparation dans le dat temporaire vide uniquement
mkdir dat/Nominations-4197-v1-20220119 /out/isole
for f in GasLib-4197.net GasLib-4197.cs GasLib-4197-v1-20211129.cdf; do
  ln -s "/archive/$f" "dat/$f"
done
STOCKAGE=isothermal python3 -B "$d/secteurs54/preparer.py" /archive dat/Nominations-4197-v1-20220119 /out/cas "$b"
python3 -B "$d/isolement55/isoler.py" /out/cas /out/isole

# Première paire, puis extension en conservant les résultats et les refus
python3 -B "$d/relaxation57/rejouer.py" "$b" /archive /out/isole /out/jours --code 2476 --grids 1
python3 -B "$d/relaxation57/rejouer.py" "$b" /archive /out/isole /out/jours
python3 -B "$d/relaxation57/controler.py" /archive /out/isole /out/jours > /out/resultats.json
```

Le [lanceur](rejouer.py) vérifie les empreintes des XML, de l’amorce, du programme et des commandes. En cas d’écart sur la rampe de préparation, conserver l’amorce différente à part. Seule la nomination dont l’empreinte est conforme peut être rejouée avec `--code`. Une nouvelle série sur une autre amorce doit identifier son propre départ. Une relance avec le même binaire reprend les journées manquantes depuis leur état initial. Le contrôleur retourne 1 et imprime le rapport si un critère échoue ou reste non évaluable. Pour une sélection partielle, utiliser les mêmes options `--code` et `--grids` que pour le lancement.

La relecture historique nécessite les traces originales et l’option `--archive-25 --grids 2`. Le diagnostic `python3 -B amorce.py /archive /depart56 /depart25` utilise le stationnaire `i1590-res.json` de composition56 et la trace `j1590-300-isothermal.json` du 25 avec leurs commandes et amorces. Les données GasLib et les traces brutes ne sont pas versionnées. L’exécutable du 25 a l’empreinte `5d2ee37724a91846c5b3a1c6142a3fc8d585597a60a5845da04d06655c347ef9`. Celui du moteur de référence du 26, compilé en release, a l’empreinte `c8aa27c876ed19e628a592f940eae20a4da0aa5343885c3d5b78010d52504c60`.

Les deux contrôles doivent porter sur les mêmes entrées. Pour le second moteur, reprendre les amorces de la première campagne et remplacer `/out/jours` par `/out/corrige`. Conserver les deux rapports même si le code de retour est 1. Lancer ensuite le [comparateur](comparer.py) sur les deux dossiers complets. Un code de retour nul du comparateur indique que les paires sont comparables. Les verdicts sur les seuils figurent séparément dans les rapports de chaque moteur.

```bash
python3 -B "$d/relaxation57/comparer.py" /archive /out/isole /out/jours /out/corrige > /out/comparaison.json
```

### Diagnostic séparé du premier pas et des rejets C4

À 300 s sur `9293b12c`, le [contrôle de départ](../../../../model/ruptures57.md)
déclenche une reprise Euler dans les quatre cas. Le calendrier ne présente
aucun saut déclaré à zéro. Le résidu relatif de continuité du départ vaut
3,92897 × 10⁻¹³ sur 2476 et 3,93885 × 10⁻¹³ sur 1590. La continuité exigée
dans la journée est de 10⁻¹⁴. Le contrôle par groupe détecte un déséquilibre
de frontière à cette précision. Les deux lois acceptent 300 s au premier pas.
La référence accepte d'abord 75 et 37,5 s sur 2476, puis 150 et 150 s
sur 1590, dans l'ordre isotherme et relaxation. Il faut donc distinguer un
changement de trajectoire numérique d'un changement de sollicitation. La
comparaison entre versions ne sépare pas l'effet de chaque correctif.

Dans une troisième copie jetable du moteur corrigé, préparer le même exemple puis appliquer le [diagnostic temporaire](diagnostic.patch) avant compilation. Le premier mode s’arrête au premier pas accepté. Ses sorties sont réservées au diagnostic et ne doivent jamais être placées dans les dossiers des journées. Le second mode relève les tentatives de la [sentinelle C4](../../b13/README.md#contrôle-des-bascules-le-26-décembre-2026).

```bash
cd /app/back
d=/app/docs/science/validation/transient/c05
f=crates/gazflow-core/src/transient/step_control.rs
patch --fuzz=0 "$f" < "$d/relaxation57/diagnostic.patch"
cargo build --locked --release -p gazflow-io --example relaxation57
for n in 2476 1590
do
  for law in isothermal thermal_relaxation
  do
    FIRST_STEP_ONLY=1 STOCKAGE="$law" PAS_MAX=300 target/release/examples/relaxation57 \
      --nomination "nomination_hot_$n.scn" "/out/isole/i$n.json" "/out/isole/i$n-seed.json" \
      "/tmp/diag-$n-$law.json" - jour-strict "$d/isolement55/${n}act.json"
  done
done
TRACE_C4=1 cargo test --locked --release -p gazflow-core --test transient_station \
  b13_estimators_c4_station -- --ignored --nocapture --test-threads=1
```
