# R12 et D02, transfert du débit masqué MFS3 sur H₂-SimNet

[Témoin distinct de débit moyen sur une horloge synthétique](stock-horodate/README.md)

**Le transfert échoue au plafond d’erreur de 0,5 kg/s.** L’erreur maximale atteint 1,173 kg/s à 14,4 s. Sur les 22 223 dates de `up`, la moyenne est de 0,04043 kg/s et l’intervalle couvre 97,35 % des références. Les 2 223 valeurs de pointe sont toutes couvertes.

Le banc réserve la réalisation nominale `up` au complet. Il estime le débit de la branche G3 à partir de la seule pression amont PS1. Les paramètres et l’intervalle sont obtenus sur la réalisation `center`. Les deux trajectoires simulent une décharge à des endroits différents du réseau ramifié. Le débit masqué reste le même port de mesure sur les deux schémas. La [fiche d’essai](protocole.md) fixe le calcul, les seuils et la séparation des données. [Écoulement isentropique et débit critique, NASA Glenn](https://www1.grc.nasa.gov/beginners-guide-to-aeronautics/mass-flow-rate-equations/)

## Résultats sur `up`

| Périmètre | Dates | MAE | MAE du maintien | P95 absolu | Erreur maximale | Couverture |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Trajectoire entière | 22 223 | 0,04043 | 0,94132 | 0,30255 | 1,17297 | 21 633 / 22 223 |
| Pointe à partir de 6,94594 kg/s | 2 223 | 0,00582 | 1,01333 | 0,00584 | 0,00603 | 2 223 / 2 223 |

Les erreurs du tableau sont en kg/s. L’intervalle a une demi-largeur fixe de 0,46228 kg/s. Le biais moyen est de +0,02864 kg/s sur la trajectoire et de −0,00582 kg/s en pointe. À son maximum de débit absolu, à 16 999,2 s, `up` atteint 6,94616 kg/s et l’estimation vaut 6,94032 kg/s. Ce maximum se situe sous le seuil descriptif de pointe de `center`, à 6,95238 kg/s. La couverture de 100 % concerne donc les pointes propres à `up`. Dix-neuf pressions de `up` sortent de la plage de l’ajustement, aucune en pointe.

Après notation, le [diagnostic des dépassements](demarrage.json) relève 44 erreurs absolues supérieures à 0,5 kg/s sur les 67 dates de la première minute, puis 435 sur les 22 156 dates restantes. Le premier dépassement est à 0 s, le dernier à 19 999,8 s, à la fin de la trajectoire.

Le [résultat scellé](resultats.json) conserve le premier verdict, les métriques et les empreintes. Huit tests contrôlent la projection sans cible, le choix du membre brut, l’horloge, le calcul causal et les seuils de notation. La prédiction a pris 0,076 s pour les 22 223 dates sous un quota CPU équivalent à un cœur, hors lecture et écriture des fichiers.

## Provenance et horloge

L’archive publiée contient, sous `MATLAB_SIMSCAPE_Simulation/normality_scenarios/normality_datasets`, un export brut distinct pour `center` et pour `up`. Chaque export a un homonyme de même taille et CRC dans le dossier parent. L’expérience retient la première entrée par offset local, dans `normality_datasets` à côté de l’exporteur. Les exports bruts ont les 10 pressions et 3 débits produits par les scripts `save_model_data_center.m` et `save_model_data_up.m`. Les fichiers de diffusion bruités et propres comportent 12 pressions et 4 débits. L’archive est vérifiée par son SHA-256. [Publication H₂-SimNet V2 et licence CC BY 4.0](https://zenodo.org/records/17871393) · [Article des auteurs](https://doi.org/10.1016/j.dib.2026.112520)

| Membre brut | Offset retenu | CRC-32 | Pas natif | Dates | Dernière date |
| --- | ---: | --- | ---: | ---: | ---: |
| `normality_gest_center.csv` | 481 647 137 | `ec8bfdfc` | 0,8 s | 25 001 | 20 000 s |
| `normality_gest_up.csv` | 485 614 176 | `8333e3aa` | 0,9 s | 22 223 | 19 999,8 s |

Le [certificat de provenance](simnet-inventaire.json) relie les colonnes CSV à leurs variables MATLAB, aux convertisseurs et aux blocs Simscape. PS1 relève la pression absolue à l’entrée de la restriction G3. MFS3 relève le débit signé à sa sortie, vers le réservoir atmosphérique. La restriction fixe de 0,001 m² et le réservoir sont communs aux deux modèles. Le branchement de la décharge, en amont du bloc 453, passe de la sortie de P7 à la sortie de P3. Le lanceur déclare le solveur `ode14x` et des pas cohérents avec les CSV bruts. L’exporteur donne à chaque ligne l’heure simulée de PS1 et associe MFS3 par rang, sans horloge séparée pour le débit. Le journal d’exécution effectif reste absent. [Capteur de débit massique Simscape](https://www.mathworks.com/help/simscape/ref/flowratesensorg.html) · [Restriction Simscape](https://www.mathworks.com/help/simscape/ref/localrestrictiong.html)

## Reproduction

Utiliser Python 3.11+ avec sa bibliothèque standard. Depuis ce dossier, définir `A` comme chemin absolu de l’archive originale et `O` comme chemin d’un dossier de travail encore absent. La notation renvoie 0 si tous les critères passent ou 1 si un verdict est négatif. Une erreur technique rend la commande sans rapport exploitable.

```sh
sha256sum -c protocole.sha256
python3 -B -m unittest -v
python3 -B audit_simnet.py "$A" > "$O-inventaire.json"
cmp simnet-inventaire.json "$O-inventaire.json"
M=$(python3 -B experience.py prepare "$O" "$A")
python3 -B experience.py predict "$O/center.json" "$O/up.json" > "$O/predictions.json"
C=$(python3 -B experience.py commit "$O" "$M")
printf '%s\n' "$C"
python3 -B experience.py score "$O" "$A" "$C" > "$O/resultats.json"
```

Après notation, le diagnostic descriptif de la première minute se reproduit sur les prédictions déjà scellées.

```sh
python3 -B diagnostic_demarrage.py "$O" "$A" "$C" > "$O/demarrage.json"
```

La recopie des fichiers d’entrée suffit au processus de prédiction. Il reçoit `up` sans débit et ne prend aucun chemin vers l’archive. Le processus d’évaluation relit MFS3 après scellement des prédictions. Le premier passage a séparé les processus et leurs entrées sur le même hôte. Le scellement lie les pièces et permet de détecter une modification. La durée de prédiction incluse dans l’artefact peut changer son empreinte au rejeu.

## Limites

Chaque point est une sortie de simulation nominale au temps natif, avec réception immédiate. Les variantes brutes représentent deux réalisations d’un même banc. Le modèle d’estimation utilise une relation locale et une pression aval prescrite. L’intervalle provient de résidus sériels en développement, sans garantie de couverture hors de ces trajectoires. Aucun capteur réel, bruit distribué, défaut de capteur, période de lacune ou transfert vers une autre installation n’est évalué ici. Les conclusions antérieures du [banc `down`](../h2-simnet-d02/physique/README.md), des [variantes perturbées](../h2-simnet-d02/physique/provenance/README.md) et le verdict global de R12 gardent leur portée.
