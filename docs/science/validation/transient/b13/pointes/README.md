# Que vaut une simulation avec un pas maximal d’une heure ?

**À retenir.** Contrôler une journée aux seules heures rondes peut masquer un creux. À 1 %, le calcul fin descend de 139,64 kg sous les relevés voisins. À 10 %, les deux méthodes adaptatives s’arrêtent à midi avec les réglages du banc.

[Mesures, diagnostics et empreintes](mesures.json) · [Test initial B13](../README.md) · [Méthode numérique](../../../../model/07-numerics.md)

Le réseau GasLib-135 comporte ici 29 stations forcées en dérivation. Les soutirages augmentent linéairement jusqu’à midi, puis reviennent à leur valeur initiale à minuit. On change seulement la hauteur de la pointe. L’essai utilise le moteur publié dans f20088e avec un lanceur local dérivé du [banc D14](https://github.com/Improba/gazflow/blob/f20088ebd23ad72e844e9d8746efd49087753e98/back/crates/gazflow-io/benches/d14_full_networks.rs). La variante traite le multiplicateur des injections négatives comme un paramètre. Les trois valeurs sont 1,0001, 1,01 et 1,10. Le lanceur calcule les empreintes des résultats hors chronométrage.

## Temps de calcul avec un plafond de 3 600 s

Cinq mesures après chauffe, deux fils sur le poste partagé, en alternant l’ordre des méthodes. Le processus comprend notamment l’initialisation, l’export et les vérifications. Le seuil de 2 s porte sur la simulation. Les durées de ce tableau ne valent pas pour le cas de référence à 300 s.

| Pointe | Méthode | Simulation médiane en s | Étendue en s | Sous 2 s | Processus médian en s |
| --- | --- | ---: | ---: | ---: | ---: |
| 0,01 % | Doublement | 0,766 | 0,748 à 0,883 | 5/5 | 0,958 |
| 0,01 % | Embarqué | 0,278 | 0,274 à 0,293 | 5/5 | 0,461 |
| 1 % | Doublement | 2,280 | 2,157 à 2,385 | 0/5 | 2,526 |
| 1 % | Embarqué | 1,567 | 1,450 à 1,642 | 5/5 | 1,923 |

À 1 %, seul l’estimateur embarqué reste sous 2 s de simulation sur les cinq essais. Le processus complet ne passe sous 2 s que trois fois sur cinq. Autoriser 3 600 s ne force pas un pas d’une heure. Les pas acceptés vont de 662 à 3 600 s pour le doublement et de 149 à 2 400 s pour l’embarqué, en secondes arrondies. Les empreintes des trajectoires complètes, des sorties et des états finaux concordent entre les passages de chaque configuration.

## Précision aux 24 heures communes

Le [protocole numérique B13](../README.md) impose une comparaison sans interpolation sur les 135 pressions, 170 débits et le stock de gaz du réseau. Les écarts absolus maximaux face au pas fixe de 75 s doivent rester dans 100 Pa, 0,01 kg/s et 10 kg. Le défaut de bilan à 24 h doit rester dans 1 g. Ces critères servent à comparer deux discrétisations. Ils ne mesurent pas la précision face au terrain.

| Pointe | Plafond en s | Méthode | Pas acceptés / rejetés | Pression en Pa | Débit en kg/s | Stock en kg | Bilan en g | Critères respectés |
| --- | ---: | --- | ---: | ---: | ---: | ---: | ---: | --- |
| 0,01 % | 3600 | Doublement | 24 / 0 | 0,0615 | 0,00000252 | 0,0403 | 0,0034 | oui |
| 0,01 % | 3600 | Embarqué | 24 / 0 | 0,3191 | 0,00001423 | 0,1514 | 0,0040 | oui |
| 0,01 % | 300 | Doublement | 288 / 0 | 0,0003 | 0,00000007 | 0,0002 | 0,0114 | oui |
| 0,01 % | 300 | Embarqué | 288 / 0 | 0,0015 | 0,00000010 | 0,0010 | 0,0070 | oui |
| 1 % | 3600 | Doublement | 40 / 6 | 0,5667 | 0,00003325 | 3,4860 | 0,0050 | oui |
| 1 % | 3600 | Embarqué | 60 / 9 | 1,2060 | 0,00004844 | 4,7260 | 0,0173 | oui |
| 1 % | 300 | Doublement | 288 / 0 | 0,0291 | 0,00000683 | 0,0209 | 0,0097 | oui |
| 1 % | 300 | Embarqué | 290 / 2 | 0,1218 | 0,00001200 | 0,1039 | 0,0040 | oui |
| 10 % | 3600 | Doublement | - | - | - | - | - | incomplet |
| 10 % | 3600 | Embarqué | - | - | - | - | - | incomplet |
| 10 % | 300 | Doublement | - | - | - | - | - | incomplet |
| 10 % | 300 | Embarqué | - | - | - | - | - | incomplet |

Les deux références à pas imposé, 150 s et 75 s, doivent couvrir toute la journée sans réduction, avec un bilan conforme. Leurs écarts mutuels doivent rester dans le quart des trois seuils. Elles servent aux deux plafonds.

| Pointe | Pression en Pa | Débit en kg/s | Stock en kg | Référence suffisante |
| --- | ---: | ---: | ---: | --- |
| 0,01 % | 0,0003 | 0,00000007 | 0,0002 | oui |
| 1 % | 0,0291 | 0,00000683 | 0,0209 | oui |
| 10 % | 0,3100 | 0,00005865 | 0,2006 | oui |

## Pourquoi les calculs à 10 % s’arrêtent-ils à midi ?

À midi, la pente de la demande change de signe. Sur les quatre tentatives, l’erreur locale normalisée dépasse 1 au plus petit pas autorisé par le banc, 60 s. Elle vaut 1,806 pour le doublement et environ 18,78 pour l’embarqué. La durée d’une simulation interrompue est exclue de la comparaison des performances.

**Diagnostic complémentaire, décidé après ces échecs.** Un seul paramètre change pour les calculs adaptatifs à 10 %. Le pas minimal demandé passe de 60 à 15 s. Le maillage, les tolérances, les seuils et les deux références restent identiques. Chaque configuration est exécutée une fois. Le plancher de 60 s appartient au banc D14. La valeur par défaut de [StepControl](../../../../../../back/crates/gazflow-core/src/options.rs) dans le moteur est de 0,1 s.

| Plafond en s | Estimateur | Durée pour 24 h en s | Pas acceptés / rejetés | Écart maximal de stock en kg | Décision |
| ---: | --- | ---: | ---: | ---: | --- |
| 300 | Doublement | 21,923 | 314 / 12 | 0,178 | Critères numériques respectés, budget dépassé |
| 3 600 | Doublement | 6,346 | 81 / 20 | 11,585 | Seuil de 10 kg et budget dépassés |
| 300 | Embarqué | - | - | - | Arrêt à midi |
| 3 600 | Embarqué | - | - | - | Arrêt à midi |

Pour l’embarqué, la [réserve prévue pour le doublement](../../../../model/07-numerics.md#plancher-inverse-de-courant-et-réemploi-des-facteurs) porte le minimum effectif à 19,856 s. L’erreur normalisée y atteint encore environ 6,21 aux deux plafonds. Dans cette première série, le seul calcul à 10 % qui passe les critères numériques emploie le doublement avec le plafond de 300 s. Il reste bien au-dessus des 2 s. Ces diagnostics ne changent ni les refus de la première série ni la méthode par défaut.

Le [raffinement du 21 décembre](raffinement.md) ajoute les plafonds de 900 et 1 800 s, une référence de 37,5 s et un contrôle de la sensibilité au maillage. Il conserve les seuils de la première série.

## Ce que les valeurs horaires peuvent masquer

Sur la seule trajectoire de référence à 75 s, on mesure de combien le minimum ou le maximum intérieur de chaque heure sort de l’intervalle entre les deux valeurs horaires. Le tableau donne le plus grand dépassement pour chaque grandeur. Le calcul porte sur 23 heures entières, de 1 h à 24 h, car le relevé ne contient pas l’état à 0 h. Aucune interpolation. Des extrema plus brefs que 75 s peuvent aussi échapper au relevé.

| Pointe | Pression en Pa | Débit en kg/s | Stock en kg |
| --- | ---: | ---: | ---: |
| 0,01 % | 0,1327 | 0,00001839 | 1,4310 |
| 1 % | 12,9797 | 0,00179425 | 139,6406 |
| 10 % | 176,7771 | 0,01463734 | 1119,1857 |

![Creux de stock sur la pointe de 1 % entre 21 h et 22 h](../../../../../assets/stock-horaire.svg)

À 21 h 38 min 45 s, le stock de la trajectoire à 75 s descend 139,64 kg sous le plus bas des deux relevés horaires. Ce creux entre 21 h et 22 h est supérieur aux écarts de 3,49 et 4,73 kg mesurés aux heures communes entre méthodes et référence sur cette même journée.

Ces dépassements mesurent l’information perdue à l’affichage horaire. Ils sont calculés indépendamment de l’écart numérique de chaque méthode. Un bilan de masse correct ne suffit pas à garantir la précision du stock à chaque instant.

## Reproduire les essais

Les [mesures](mesures.json) identifient le moteur `f20088e`, les fichiers d’entrée, les deux lanceurs et les trajectoires. Le poste partagé utilise un Intel Core Ultra 7 155H, un quota de deux CPU sans affinité et deux fils Rayon. Le calcul utilise un gaz tabulé fixe, 3 533 cellules, 141 conduites et 29 dérivations forcées. La courbe de demande est construite pour le banc. Aucun temps de SIMONE à conditions identiques n’est disponible.

1. Préparer une copie de travail de la révision mesurée et le jeu de données selon le [protocole D14](../../../benchmarks/d14-full-networks/README.md). Conserver le présent répertoire de scripts à part. Appliquer le [correctif du lanceur](lanceur.patch) au seul fichier `back/crates/gazflow-io/benches/d14_full_networks.rs` de la copie avec `patch --fuzz=0 back/crates/gazflow-io/benches/d14_full_networks.rs < lanceur.patch`. Le moteur reste inchangé. Vérifier le SHA-256 du fichier obtenu avec `launcher_60.overlay_sha256`.
2. Dans le conteneur de développement, depuis `back`, compiler avec `cargo bench --locked -p gazflow-io --features nlp-ipopt --bench d14_full_networks --no-run`. Utiliser le binaire annoncé par Cargo. Le banc requiert `sha256sum`. Les empreintes supplémentaires sont calculées en flux après la simulation.
3. Dans un conteneur borné à deux CPU, exécuter les calculs en série. Pour chaque facteur parmi `1.0001`, `1.01` et `1.10`, lancer les références sans adaptation à 150 puis 75 s. Lancer ensuite les deux estimateurs adaptatifs à 3 600 puis 300 s. Utiliser un dossier neuf par calcul et renseigner les variables du bloc suivant. La valeur `doubling` sélectionne la branche par défaut, `embedded` la paire embarquée.

```sh
export RAYON_NUM_THREADS=2 GAZFLOW_D14_WORKERS=2
export OMP_NUM_THREADS=1 MKL_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1
export GAZFLOW_D14_DATASET=GasLib-135 GAZFLOW_D14_STUDY=transient GAZFLOW_D14_SCENARIO=published
export GAZFLOW_D14_OUTPUT_EVERY=3600 GAZFLOW_D14_ON_DEMAND=0
GAZFLOW_D14_RAMP_FACTOR="$factor" GAZFLOW_D14_MAX_STEP="$step" \
GAZFLOW_D14_ADAPTIVE="$adaptive" GAZFLOW_D14_ESTIMATOR="$method" \
GAZFLOW_D14_DUMP="$dest/samples.json" "$D14_BINARY" --bench > "$dest/record.json"
```

Utiliser `adaptive=0` pour les pas fixes et `adaptive=1` pour les autres. Le code de sortie 1 peut signaler un dépassement de durée ou une erreur du solveur. Examiner `outcome` et la présence de la trajectoire complète. Regrouper les quatre bras par facteur et plafond. Les clés de la fonction `compare` du [lecteur B13](../audit.py) sont `fine`, `coarse`, `default` et `embedded`. Lui transmettre les échantillons des 24 heures exactes et les valeurs absolues des bilans de fin de journée. Conserver les bras incomplets dans les diagnostics. Le lanceur historique à un fil garde ses contrôles propres.

4. Pour chaque méthode ayant terminé avec le plafond de 3 600 s, écarter une chauffe puis conserver cinq répétitions dans l’ordre alterné, doublement en premier lors de la première paire mesurée. Le temps de simulation est le champ `duration_ms`. Le temps du processus va du lancement à la fin de l’exécutable. Le premier script de collecte a ignoré les répétitions et s’est terminé en erreur après écriture de la matrice. Une commande séparée a réalisé les répétitions manquantes. Les trajectoires, signatures et mesures de la matrice initiale ont été relues séparément.
5. Pour le diagnostic à 10 %, dans la copie du lanceur modifié, remplacer uniquement `min_seconds: 60.0,` par `min_seconds: 15.0,`. Vérifier l’empreinte `launcher_15.overlay_sha256`, recompiler et relancer les quatre configurations adaptatives. Garder les références initiales.
6. Appliquer `python3 -B extrema.py /chemin/vers/samples.json` aux sorties de chaque référence à 75 s. Le [lecteur](extrema.py) vérifie la grille, les identifiants et les valeurs finies. Il calcule les écarts sur les débits signés. Les options `--by-id` et `--windows fichier.csv` détaillent les résultats. Tout écart strict, même d’arrondi, est compté. Pour vérifier le lecteur, lancer `python3 -B -m unittest discover` dans ce répertoire.

Les 24 instants de comparaison et les 23 intervalles d’observation ne renseignent ni les variations plus rapides que le pas fin ni les marges sur un réseau avec compression active. Les [échecs sur les manœuvres](../README.md) limitent également l’usage de l’embarqué.
