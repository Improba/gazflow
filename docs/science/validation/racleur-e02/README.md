# R17 · Deux passages instrumentés sur une boucle à air de Delft

**Une vitesse déduite du débit permet ici de prévoir une arrivée sans utiliser l’heure observée.** Le modèle à pression amont constante annonce la réception à 21,27 s après le premier capteur, contre environ 19,79 s lus sur la figure. Le retard de 1,48 s dépasse la sensibilité de lecture retenue. L’essai met en défaut cette approximation de vitesse constante pour reproduire les deux passages à la précision du graphique. Il ne valide ni une trajectoire en gaz naturel ni une prévision avant lancement.

## Source et séparation des mesures

L’essai provient de la [thèse de Maurice Hendrix à TU Delft](https://research.tudelft.nl/en/publications/experiments-and-modelling-for-by-pass-pigging-of-pipelines/), chapitre 4. La [figure 4.7a, p. 76](https://pure.tudelft.nl/ws/files/68631556/Hendrix_Experiments_and_modelling_for_by_pass_pigging_of_pipelines.pdf#page=91) identifie l’essai de configuration 2 sans dérivation à 0,0089 kg/s. La [section 4.3](https://pure.tudelft.nl/ws/files/68631556/Hendrix_Experiments_and_modelling_for_by_pass_pigging_of_pipelines.pdf#page=87) décrit la boucle horizontale de diamètre intérieur 52 mm alimentée en air. Le capteur aval est à 41,5 m du premier, la sortie à 62 m de ce même premier capteur. Le [modèle simplifié de la section 4.2](https://pure.tudelft.nl/ws/files/68631556/Hendrix_Experiments_and_modelling_for_by_pass_pigging_of_pipelines.pdf#page=82) donne les références d’air de 101 kPa et 1,2 kg/m³ et la limite sans dérivation, équations 4.3 et 4.6.

- Les [entrées de calcul](inputs.json) donnent les grandeurs physiques. Le [préparateur](passage.py) n’accède à aucune date de la figure pour écrire les deux plans. Il refuse un champ de vitesse ou de temps supplémentaire. Les deux plans représentent le même essai. Les capteurs divisent la conduite en deux tronçons de 41,5 et 20,5 m. Le zéro d’altitude est relatif et la rugosité n’intervient pas dans la cinématique. L’horizon numérique de 60 s ne fixe aucune arrivée.
- Les [lectures graphiques](readings.json) servent uniquement à noter la [trace Rust](report.json). Les deux dates cibles et les positions correspondantes sont corrélées. Le capteur aval ne sert pas à recaler la prédiction de sortie. Aucun rapport distance sur temps mesuré ne fournit la vitesse. Les mesures de frottement moyen et de vitesse déduites par les auteurs du trajet complet sont exclues des entrées.

## Deux hypothèses sur la même installation

Sans dérivation, on prescrit au [suivi E02](../../model/pig-tracking-e02.md) la vitesse moyenne de l’air, constante et sans glissement. Le débit massique est divisé par la masse volumique et par la section intérieure, soit `v = ṁ / (ρ π D²/4)`. Le calcul à la densité de référence néglige la compression. Le second calcul fixe la densité amont à `1,2 × (101 + 20) / 101` kg/m³. Les 20 kPa sont l’ordre de grandeur de la surpression au passage du premier capteur indiqué par les auteurs en section 4.4.1. Le second calcul est donc conditionnel à cette observation de départ et à un débit maintenu. La pression fluctue ensuite. Aucun des calculs ne simule les à-coups, le frottement, l’accumulation d’air ou le mouvement mécanique.

L’origine est le front de pression au premier capteur. L’écart de date vaut calcul moins lecture et l’écart de position vaut abscisse calculée à l’heure lue moins abscisse du capteur. L’intégrateur s’arrête à la réception. On ne prolonge pas fictivement la trajectoire après celle-ci.

| Hypothèse | Vitesse imposée | Passage à 41,5 m | Écart de position au passage | Réception à 62 m |
|---|---:|---:|---:|---:|
| Lecture approximative | | 13,50 s | | 19,79 s |
| Densité de référence | 3,492 m/s | 11,88 s | +5,66 m | 17,75 s |
| Densité amont | 2,915 m/s | 14,24 s | −2,14 m | 21,27 s |

## Lecture et reproductibilité

Le texte situe la montée aval vers 16 s sur l’horloge du graphique. Cette valeur ne donne pas la durée depuis l’amont. À la page 91 du PDF, un rendu Poppler avec `pdftoppm -f 91 -l 91 -singlefile -scale-to 2400 -x 80 -y 700 -W 1490 -H 680 -png` donne un axe de 0 à 25 s entre les colonnes 217 et 1 339 du cadrage. Les marqueurs verticaux amont et sortie sont centrés vers 339 et 1 227 et le front aval rouge vers 945. Pour chaque cible, soustraire la colonne amont puis multiplier par 25/1 122 s. Le PDF consulté a pour SHA-256 `12b1b190cceed3f39dc35e1c7c59d68aaf4e78b39e0fd110e3ad35f62a4cc708`.

Une variation de lecture de cinq pixels dans les deux sens sur chacun des deux repères d’une durée donne au pire 0,223 s de variation, à échelle fixe. Ce choix de sensibilité graphique ne quantifie ni l’incertitude instrumentale, ni le décalage entre le passage physique et le signal de pression, ni la précision du débit. Les écarts de temps gardent le même signe sous cette variation pour chacun des deux plans. La publication ne livre pas ici une série brute synchronisée de positions. Ce contrôle rétrospectif sur un essai connu constitue un témoin discriminant et ne fournit aucune statistique de performance sur des trajets réservés.

Dans le conteneur backend, depuis `/app/back`, choisir un répertoire temporaire accessible en écriture pour `PREUVE`. Le pilote Rust ouvre uniquement les plans. La dernière commande de calcul ouvre ensuite les lectures. Les tests relisent la trace publiée et incluent des perturbations de la vérité, du plan et du résultat.

```bash
D=../docs/science/validation/racleur-e02
python3 -B "$D/passage.py" > "$PREUVE/plans.json"
cargo run --offline --locked --quiet -p gazflow-study --example track_pig_e02 -- --r17 "$PREUVE/plans.json" > "$PREUVE/report.json"
cmp "$D/report.json" "$PREUVE/report.json"
python3 -B "$D/passage.py" --score "$PREUVE/report.json"
python3 -B -m unittest discover -s "$D"
```
