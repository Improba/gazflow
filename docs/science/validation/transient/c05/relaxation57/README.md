# GasLib-4197, quelle part du résultat change avec le stockage ?

Le banc sépare trois questions. La matière est-elle conservée à chaque pas ? La conduite retrouve-t-elle son stock de départ ? La pression calculée se stabilise-t-elle quand on raccourcit le pas ? **Une journée peut conserver la matière tout en terminant avec une tonne de moins.** Il faut alors regarder le flux net aux frontières et les consignes utilisées.

## Périmètre du rejeu

Les deux nominations publiques de [composition56](../composition56/README.md) sont celles de GasLib-4197, avec 4 197 nœuds, 4 466 liaisons et 3 537 conduites. Le profil de demande de la journée est synthétique. Le départ applique les commandes [isolement55](../isolement55/README.md) et les actions horaires [2476](../isolement55/2476act.json) ou [1590](../isolement55/1590act.json). Les limites XML restent intactes. Les commandes s’écartent du premier choix CDF dans 79 groupes sur 413. Ce banc distingue donc une **journée pilotée** de la nomination brute et des études à bornes modifiées.

Les [empreintes et paramètres](entrees.json) fixent les entrées, la commande, le calendrier, le modèle et la précision. On change uniquement `pipe_storage` à grille donnée, puis uniquement le pas maximal pour chaque loi. EOS Papay directe, mailles de 2 km au plus, composition prédite et corrigée, TR-BDF2 sans adaptation sur erreur, tolérances relative 2 × 10⁻¹³ et de continuité 10⁻¹⁴. Les réductions de pas sur rejet et l’alignement sur l’heure restent actifs. Plafond de 1 024 parcelles par conduite et largeur de fusion de 0,01. La consigne finale, réglée en isotherme, reste inchangée. Le modèle thermique complet est désactivé. La relaxation agit sur la masse volumique de stockage, avec son propre échange gaz-paroi.

## Rejeu du 26 décembre, moteur 26714570

Les journées sont lancées l’une après l’autre sur deux CPU, avec deux fils Rayon et un fil OpenMP. Les temps et pics mémoire sont ceux du calcul observé sur machine partagée. Les dates, pressions, indicateurs, stocks et débits de tous les pas communs entrent dans une empreinte de trajectoire. Les durées, la mémoire et les quatre nouvelles colonnes de pression et de parcelles sont retirées avant comparaison. L’identité de cette empreinte n’est testée qu’à départ identique, loi par loi. La comparaison entre grilles ne mélange jamais deux versions du moteur.

La [paire 2476 à 300 s](resultats.json) couvre les 86 400 s avec le même stock initial de 33 442 486,803 kg. Le passage à la relaxation réduit le stock final de **1 158,753 kg** à commande identique. Aux 24 heures rondes, les pressions diffèrent de 111,81 Pa en moyenne quadratique et de 615,06 Pa au maximum, à `innode_1758` à 14 h. Cette paire mesure une sensibilité à la loi de stockage. Elle ne permet pas de choisir la loi la plus exacte ni d’établir une convergence.

| Loi | Pas acceptés / rejetés | Parcelles max. par conduite / total au pic | Stock final moins départ (kg) | Défaut maximal (kg) | Durée (s) | Pic (Mio) |
|---|---:|---:|---:|---:|---:|---:|
| Isotherme | 324 / 16 | 174 / 7 147 | −2,504 | 6,74 × 10⁻⁹ | 643,6 | 367,0 |
| Relaxation | 316 / 14 | 183 / 7 006 | −1 161,257 | 7,09 × 10⁻⁹ | 561,4 | 384,0 |

Les deux trajectoires reproduisent celles du 25 sur les champs communs. Les 100 728 pressions horaires par journée et les 3 200 débits de contrôle cumulés respectent leurs bornes. Le stock et la durée manquent les cibles de 1 kg et 300 s pour chaque loi. Les journaux contiennent respectivement quatre et cinq diagnostics de factorisation LU de faer. La [couche d’algèbre linéaire](../../../../../../back/crates/gazflow-core/src/linalg.rs) intercepte ces échecs numériques. Les deux journées ont atteint leur terme.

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

## Reproduire sur la révision 26714570

Utiliser une copie jetable du backend de la révision `267145707c10ac1e298268951f7de9a67536036b`, avec ce dossier de validation. Appliquer le [correctif d’instrumentation](relaxation.patch) dans cette copie, sans modifier l’exemple d’origine.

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

La relecture historique nécessite les traces originales et l’option `--archive-25 --grids 2`. Le diagnostic `python3 -B amorce.py /archive /depart56 /depart25` utilise le stationnaire `i1590-res.json` de composition56 et la trace `j1590-300-isothermal.json` du 25 avec leurs commandes et amorces. Les données GasLib et les traces brutes ne sont pas versionnées. L’exécutable du 25 a l’empreinte `5d2ee37724a91846c5b3a1c6142a3fc8d585597a60a5845da04d06655c347ef9`. Celui du 26, compilé en release, a l’empreinte `c8aa27c876ed19e628a592f940eae20a4da0aa5343885c3d5b78010d52504c60`.
