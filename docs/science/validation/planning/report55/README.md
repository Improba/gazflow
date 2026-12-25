# GasLib-582, reporter le défaut de masse d'un pas sur le suivant

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

**Le défaut de masse de J2 passe de 103,74 à 0,85 µg sur le programme qui
était refusé, avec le même seuil de 100 µg.** Les deux programmes passent
tous les contrôles sur les grilles à 100 s et à 90 s, et leur classement
est identique sur les deux. Prix, capteurs et demande restent fictifs.

| Défaut cumulé J2, en µg | Avant, 100 s | Après, 100 s | Avant, 90 s | Après, 90 s |
|---|---:|---:|---:|---:|
| Maintien | 89,22 | −1,21 | **106,73** | −1,12 |
| Hausse | **103,74** | −0,85 | **113,67** | −1,50 |

Le contrôle qui recalcule la masse à partir des densités de conduite donne
les mêmes valeurs à 0,001 µg près. Sur 48 h, le défaut vaut environ −22 µg.
Il vient de J1, qui n'a pas été recalculé.

## La cause et la correction

Le [rejeu précédent](../regimes54/README.md) cumulait des arrondis de même
signe dans la continuité des conduites, 377 pas positifs sur 581. Chaque
pas respectait sa tolérance, la somme dépassait le seuil.

Chaque maille garde maintenant le défaut laissé par ses valeurs publiées.
Le pas suivant l'ajoute à son équation de continuité. Le défaut cumulé
d'une maille se réduit ainsi à celui de son dernier pas. Aucune masse n'est
corrigée après la résolution. [Équation](../../../model/02-pipe.md#report-du-défaut-de-masse)

Le report n'est actif que si la continuité est demandée à 64 epsilon machine
ou moins, sans suivi de la composition du gaz. Avec les réglages par défaut,
l'équation résolue ne change pas. Les journées à 4 197 nœuds suivent
la composition et n'en bénéficient donc pas.

## Le critère, écrit avant la modification

Le [critère](critere.txt) fixe quatre conditions sur les deux grilles.

| Condition | Limite | Résultat |
|---|---:|---:|
| Bilans J1, J2 et 48 h, trois contrôles chacun | 100 µg | 23,6 µg au plus |
| Dates, reprises et bascules | identiques | identiques |
| Écart de pression au rejeu précédent | 0,01 Pa | 1,3 × 10⁻⁸ Pa |
| Écart de débit au rejeu précédent | 10⁻⁶ kg/s | 1,1 × 10⁻¹¹ kg/s |
| Service, stock final et options | contrôles de regimes54 | conformes |

Le [contrôleur](controler.py) réutilise le lecteur de regimes54 sans modifier
ses seuils. Il remplace seulement l'empreinte des trois premières heures,
qui dépend du dernier bit de chaque valeur, par la comparaison de tous les pas.
Les [résultats](resultats.json) conservent les empreintes des journaux.

## Le classement devient lisible

| Majoration entre 3 et 9 h | Programme préféré | Avantage, 100 s | Avantage, 90 s |
|---|---|---:|---:|
| 0 €/kg | Hausse | 37,63 € | 37,64 € |
| 0,02 €/kg | Maintien | 2,99 € | 2,98 € |
| 0,018616 €/kg | Maintien | 0,18 € | 0,17 € |

Les trois choix annoncés à minuit sont confirmés. Le troisième tarif est
proche du point de bascule. Aux deux derniers tarifs, aucun programme ne
domine l'autre dans toute la bande de ±0,002 €/kg.

## Vérifications du noyau

Le [test Rust](../../../../../back/crates/gazflow-core/tests/transient_mass_carry.rs)
suit une conduite sur 600 pas. Le plus grand défaut passe de 12,3 à 2,2 µg
avec Euler implicite et de 17,6 à 1,5 µg avec TR-BDF2. Un état dont le
défaut a une mauvaise taille ou une valeur non finie est refusé. Les
réglages par défaut ne publient aucun défaut.

Le report n'a pas de surcoût mesurable. Trois calculs alternés de la hausse
à 100 s, deux processeurs chacun, durent 91, 86 et 85 s avant et 88, 84 et
83 s après, pour 583 étages dans les deux cas. L'écart est de l'ordre de la
dispersion d'une machine partagée et n'établit aucun gain.

Avec le report seul, un [test existant](../../../../../back/crates/gazflow-core/tests/transient_active_refinement.rs)
échouait à la tolérance relative de 2 × 10⁻¹³ : à la fermeture d'un clapet,
le résidu était déjà à l'arrondi et la recherche linéaire ne pouvait plus le
réduire. Newton peut désormais terminer ce pas, [avec les mêmes critères
d'arrêt](../../../model/07-numerics.md). Le test et ses tolérances n'ont pas
changé. Les journaux publiés ici sont identiques avec cette version finale.

## Reproduire

Construire le banc `replan54` avec [la procédure de regimes54](../regimes54/README.md#reproduire),
sur la version du noyau qui contient ce dossier. Ranger les journaux de
l'ancien et du nouveau noyau dans `AVANT/100`, `AVANT/90`, `APRES/100`
et `APRES/90`. `ARCHIVE` et `STEADY` sont les entrées de cette procédure.

```sh
cd docs/science/validation/planning/report55
python3 -B controler.py AVANT APRES ARCHIVE STEADY ../../../../../back/dat
python3 -B -m unittest discover -v
```

## Limites

- J1, l'archive de minuit et la décision ne sont pas recalculés.
- L'essai compare deux programmes sur une nomination. Il ne cherche pas le
  meilleur programme possible.
- Le report supprime une accumulation d'arrondis. Il ne réduit pas l'erreur
  de discrétisation en temps ou en espace.
- Aucune comparaison à SIMONE ou à des mesures d'exploitation.
