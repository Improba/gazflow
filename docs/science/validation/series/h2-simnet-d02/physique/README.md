# R12 · Reconstruction par relations physiques sur H₂-SimNet

La reconstruction de PS2 satisfait les deux critères sur le scénario `down`.
La reconstruction de MFS4 améliore l’erreur moyenne et échoue au seuil de
couverture de 90 %. Le scénario avait déjà été évalué avec le modèle D02.
Cette expérience de développement ne qualifie aucun des deux capteurs sur
une série indépendante ou sur un réseau réel.

| Canal | MAE | MAE du maintien | Couverture | Demi-largeur médiane | Demi-largeur p95 | Verdict de développement |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| PS2 | 401,57 Pa | 39 736,07 Pa | 99,40 % | 1 354,94 Pa | 1 354,94 Pa | Deux critères satisfaits |
| MFS4 | 0,40121 kg/s | 0,82408 kg/s | 89,81 % | 0,79164 kg/s | 2,01431 kg/s | Couverture insuffisante |

Le modèle de pression applique à PS7 la différence imposée par la source
nominale Simscape. Les identifiants de blocs permettent de suivre le chemin
dans `simulink/systems/system_root.xml`. Le capteur 51 est sur l’entrée de
la source 239 et le capteur 318 sur sa sortie. La rampe 241 pilote la
source. Les blocs 57 et 319, les tags S2 et S7, le sous-système 462 et
`save_model_data_down.m` relient ces deux capteurs aux colonnes du CSV.
Les pressions PS7 du test restent dans la plage mesurée en calibration.
La rampe se prolonge au-delà de la plage de calibration au cours des 15 000
instants. L’essai utilise donc une extrapolation de commande fixée par le
schéma. La MAE de PS2 est voisine de celle qu’on attend du bruit de PS7 seul.

Pour MFS4, le bloc 196, son convertisseur 199, le tag M4, le sous-système
462 et le script d’export relient la mesure à l’entrée de la conduite P6.
Les deux prédicteurs de débit exploitent respectivement la perte de
pression dans P6 (bloc 108, PS10 et PS5) et dans la chaîne amont P4 + P7
(blocs 106 et 221, PS3/PS12 et PS4/PS9). Les pertes observées sortent de la
plage du régime de calibration sur les 15 000 instants. La demi-largeur
moyenne passe de 0,730 à 1,592 kg/s après le changement de régime à 17 000 s.
La couverture passe de 100 % à 49,03 % et le biais de −0,034 à −1,581 kg/s.
Au total, 13 471 instants sur 15 000 sont couverts, soit 29 de moins que le
seuil. Le p95 de l’erreur absolue atteint 2,203 kg/s. L’incertitude estimée
à partir de la calibration ne suffit pas pour la baisse de la pression du
réservoir qui débute à 17 000 s. Le schéma place ce changement dans la
rampe du bloc 439 du sous-système 12. Il ne fait pas partie des entrées du
modèle de débit. Le résultat et le seuil restent tels qu’ils ont été fixés.

## Correction de lecture du schéma après notation

Le protocole scellé regroupe PS4 et PS9 au même nœud. La vérification
du schéma montre que la restriction 172 sépare ces deux capteurs.
Leur moyenne reste une approximation empirique. PS3 et PS12 partagent
bien le même nœud. Le protocole original, les prédictions et le verdict
sont conservés sans modification. Le [contrôle du bilan](bilan/README.md)
précise quelles mesures complémentaires permettraient de déterminer MFS4.

## Séries complémentaires disponibles dans l’archive locale

`center` et `up` restent écartés. Leurs modèles ne comportent que dix voies
de pression et trois de débit, alors que les CSV en annoncent douze et
quatre. La correspondance requise pour MFS4 manque. [Contrôle D01](../../h2-simnet/README.md).

L’archive contient des séries de perturbation `anom_gestdown`, dont
`constant_segment/leakG3.csv` et `constant_segment/startdelayC1.csv`.
Le modèle `Anomalous_HNetwork_gest_down.slx` conserve les connexions
pertinentes des modèles de pression et de débit, ainsi que les valeurs de
la rampe 241. Les données de chaque cas restent à relier au modèle et aux
commandes effectivement appliquées. Ces cas ont été repérés dans l’archive
sans ouvrir leurs cibles. Ils pourraient servir d’essais de transfert avec
modification de régime une fois cette provenance établie, à condition de
réserver les cibles avant développement et de contrôler séparément les
segments communs au nominal et les segments réellement perturbés. Les
versions bruitée et propre d’une même simulation ne constituent qu’une
seule réalisation. Aucune autre série n’a été qualifiée ni notée ici.

La [vérification de provenance](provenance/README.md) examine les modèles,
les scripts et le répertoire de l’archive sans lire les cibles. Le schéma
générique montre la commande G3 à 1 s et le démarrage de C1 à 10 s.
Le lien entre ces commandes et les deux fichiers manque. Les scénarios
restent hors qualification indépendante.

## Reproduction

Utiliser Python 3.10+ avec la bibliothèque standard. Le code reprend les
contrôles D02 pour les entrées, la grille UTC, les unités et la notation.
Suivre la [conversion D01](../../h2-simnet/README.md) pour préparer les
fichiers autorisés et le fichier réservé à l’évaluateur. Depuis la racine
du dépôt, remplacer `out` par le répertoire de conversion.

```sh
export OMP_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 MKL_NUM_THREADS=1
case_dir=docs/science/validation/series/h2-simnet-d02
physique="$case_dir/physique"
python3 -B -m unittest discover -s "$physique" -v
python3 -B "$physique/predict.py" "$out/down/calibration.json" \
  "$out/down/observations.json" "$out/physique" "$case_dir/predict.py"
cmp "$out/physique/seal.json" "$physique/seal.json"
python3 -B "$physique/evaluate.py" "$out/physique" \
  "$out/down/withheld.json" "$case_dir/score.py" > "$out/verdict-physique.json"
cmp "$out/verdict-physique.json" "$physique/verdict.json"
```

Deux exécutions ont produit les mêmes prédictions, modèle, scellé et
verdict à l’octet près. Une modification du CSV a été rejetée avant
l’ouverture des cibles. Les cinq tests ciblés passent. Le
[protocole](protocole.md) et le [scellé](seal.json) ont été fixés avant la
notation. Le [verdict numérique](verdict.json) couvre les 15 000 instants
entiers, indépendamment du statut d’extrapolation.
