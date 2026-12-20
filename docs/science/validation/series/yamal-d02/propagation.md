# Reconstruction causale d’un soutirage entre deux lectures

Cette [variante expérimentale](propagation-protocole.md) utilise les sept
canaux autorisés dans [l’essai initial](README.md). L’état de départ est
estimé sur la première ligne reçue. Contrairement au
[contre-essai conditionné](comparison.md), aucun état complet extérieur
ni calendrier de soutirage n’est fourni au modèle.

Le point à vérifier est le suivant. Deux soutirages ayant les mêmes valeurs
aux extrémités d’une période de 24 min peuvent déplacer des masses très
différentes. Les lectures de pression et de débit reçues à la fin de la
période permettent-elles d’estimer cette différence et de retrouver le
débit aux sections cachées ? Le calcul conserve le stock de chaque volume
et ajuste deux paramètres de la courbe de soutirage sur la période écoulée.

Le choix de la méthode est postérieur à la première notation de Yamal D02.
Les cibles sont déjà connues des évaluateurs. Les résultats restent donc
exploratoires, même avec séparation des fichiers. Les deux verdicts
précédents sont conservés sans changement.

## Reproduction

Utiliser Python 3.12 standard, un seul processus. Reprendre les variables
`D`, `F`, `O`, les observations et les prédictions scellées du
[premier passage](README.md). Vérifier les sources puis écrire le nouveau
flux dans un fichier distinct.

```sh
(cd "$D" && sha256sum --check frozen.sha256 && sha256sum --check propagation.sha256)
python3 -B -m unittest discover -s "$D" -p test_propagation.py -v
time python3 -B "$D/propagate.py" < "$F/observations.jsonl" > "$F/propagation.jsonl"
sha256sum "$F/propagation.jsonl"
```

Conserver l’empreinte obtenue avant l’ouverture des références par le
programme de notation.

```sh
CHECK=b98430e299c66affb9d899d661fa59cb3eceedc3349900c170c8692a455cfb5b
python3 -B "$D/score_propagation.py" "$F" "$O" "$CHECK" > "$F/propagation-report.json"
```

Le [rapport de la notation unique](propagation-report.json) porte
l’empreinte SHA-256
`3a568367f98b84a6e2c3c9294cf330f7f5c086141fb7d121acd9010bbafe06f8`.
Les [empreintes du protocole et du code](propagation.sha256) ont été
fixées avant le calcul des 60 dates. L’estimateur seul a pris 3,858 s
sur un cœur sous Linux avec Python 3.12.3, lancement et écritures inclus.

## Premier résultat

**Les six cibles passent les critères de cette exploration.** Les trois
débits progressent sur les deux rampes. Chaque MAE commune compare les
56 mêmes dates au maintien du dernier résultat instantané antérieur.
Les maxima et demi-largeurs moyennes concernent les 58 restitutions.

| Cible | MAE maintien | MAE propagation | Maximum absolu | Indice du maximum | Demi-largeur |
|---|---:|---:|---:|---:|---:|
| p20 (Pa) | 10 112 | 139,57 | 353,40 | 54 | 4 915 |
| p60 (Pa) | 33 701 | 116,45 | 424,35 | 0 | 4 927 |
| p101 (Pa) | 65 174 | 213,85 | 986,89 | 24 | 4 967 |
| q20 (kg/s) | 7,037 | 0,0679 | 0,2122 | 13 | 1,485 |
| q60 (kg/s) | 7,143 | 0,0333 | 0,1228 | 58 | 1,481 |
| q101 (kg/s) | 7,029 | 0,0589 | 0,2770 | 39 | 1,514 |

Le détecteur initial, conservé sans changement, a identifié les quinze
décalages du bon canal et aucune fausse alerte. L’absence de pression à
l’indice 24 explique l’âge de 1 440 s de l’ancre au moment de la plus
grande erreur de pression. La restitution est suspendue à 25 et 49.
Le plus grand écart absolu entre variation de stock et intégrale des
flux aux frontières vaut 2,57 × 10⁻⁹ kg au plus par période publiée ou
propagée. Il s’agit du bilan du modèle, sans mesure du stock vrai.

### Erreur absolue moyenne par rampe en kg/s

| Cible | Montée, ancienne fenêtre | Montée, propagation | Descente, ancienne fenêtre | Descente, propagation |
|---|---:|---:|---:|---:|
| q20 | 0,7012 | 0,0477 | 1,1768 | 0,0424 |
| q60 | 0,6661 | 0,0586 | 1,3322 | 0,0480 |
| q101 | 0,9915 | 0,0588 | 2,0578 | 0,1119 |

À q101, la baisse d’erreur sur la rampe descendante est la plus grande.
L’inertie, la mémoire d’état et la forme du soutirage changent ensemble.
Cette comparaison ne permet donc pas d’attribuer l’amélioration à un
seul de ces mécanismes.

Les intervalles couvrent les 58 valeurs de chacune des six cibles,
avec des demi-largeurs qui dépassent largement les erreurs observées.
Le plus petit rapport déterminant sur trace au carré des deux modes
est 0,000678 environ. Cette valeur faible invite à distinguer qualité des
sorties et identification des courbes internes. Les deux modes peuvent être
mal séparés et la régularisation influe alors sur la solution. Chaque
rampe ne fournit que trois dates. Il faudra une trajectoire indépendante
pour vérifier la généralisation et la calibration des intervalles.
