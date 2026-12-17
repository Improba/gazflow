# Pertes manquées et localisations ambiguës sur le banc réservé R14

Sur 10 trajectoires et 627 créneaux, 5 pertes sur 7 sont détectées, toutes à 60 s. Une perte observable reste sous le seuil et une perte est exclue des bilans par l’indisponibilité du cycle nominal. Le recalcul ne trouve aucun désaccord entre la règle figée et la décision archivée sur les 627 créneaux. L’alarme de perte ne produit aucun faux déclenchement dans ce corpus, dont 516 créneaux hors période de perte. Le rappel officiel reste **5/7** et la précision **5/5**. Les six pertes dont la section dispose d’au moins un bilan admis sont présentées à titre descriptif, avec cinq détections parmi elles.

## Les deux pertes manquées

| Trajectoire | Perte prescrite et fenêtre inclusive | Observabilité selon le protocole | Constat chiffré |
|---|---|---|---|
| `eval-07`, stable | Aval, 0,13 kg/s, de 1 560 à 2 280 s | 13 bilans admis sur 13 | La borne inférieure va de 0,0300 à 0,0879 kg/s. Même le maximum de la borne supérieure, 0,2213 kg/s, reste sous 0,30 kg/s. Aucun dépassement susceptible de commencer une confirmation. |
| `eval-08`, transition | Amont, 0,93 kg/s, de 1 200 à 1 620 s | 0 bilan admis sur 8. Référence nominale absente sur les huit créneaux, tous couverts par l’alarme d’indisponibilité | Le calcul algébrique rétrospectif sur les seuls débits et inventaires présents donne des bornes inférieures de 0,8377 à 0,8824 kg/s. La règle exige la référence courante et précédente et n’admet aucun de ces bilans. La référence revient à 1 920 s, le premier bilan admis à 1 980 s, après la perte. |

Le premier cas a bien un résidu positif malgré ses bornes d’erreur. Le seuil de décision le laisse sous le niveau d’alarme. Le second met en évidence l’effet de la règle d’admission, distinct d’une absence de débits ou d’inventaires physiques sur le banc. Le calcul algébrique rétrospectif documente cette distinction. Le score reste celui de la règle appliquée pendant le rejeu, et la perte intégralement masquée reste au dénominateur.

## Les deux localisations ambiguës

| Trajectoire | Première alarme et candidats | Motif du deuxième candidat | Première localisation unique |
|---|---|---|---|
| `eval-06`, pointe | 1 980 s. Aval et amont. L’aval, section annotée, a une borne inférieure de 0,4437 kg/s. | Bilan amont indisponible à l’émission. La borne supérieure du milieu est de 0,0408 kg/s. | Aval à 2 700 s, soit 720 s après l’alarme. Premier bilan amont revenu, avec une borne supérieure de 0,0722 kg/s. |
| `eval-10`, stable | 1 500 s. Aval et milieu. L’aval, section annotée, a une borne inférieure de 0,5301 kg/s. | Bilan milieu indisponible à l’émission. La borne supérieure de l’amont est de 0,0437 kg/s. | Aval à 1 800 s, soit 300 s après l’alarme. Premier bilan milieu revenu, avec une borne supérieure de 0,0569 kg/s. |

Les deux ambiguïtés viennent d’un bilan absent parmi les sections concurrentes. Aucune section concurrente observable ne dépasse le seuil avec sa borne supérieure à ces deux premières émissions. La localisation d’une alarme se note à la première émission, ce qui donne **3 localisations uniques exactes et 2 ensembles ambigus contenant la section annotée**. La levée ultérieure apparaît pendant le même épisode et s’ajoute comme information de suivi. Elle est distincte du score initial.

## Méthode reproductible

La [vérification D05](incidents-d05.md) applique le [lecteur](../../scripts/incidents-d05/audit_losses.py) aux deux rejeux et au score recalculés avant la suppression des fichiers temporaires. Pour des archives privées existantes, lancer depuis la racine du dépôt.

```sh
python3 -B scripts/incidents-d05/audit_losses.py "$DOSSIER_PREUVES_D05"
python3 -B -m unittest discover -s scripts/incidents-d05
```

Le répertoire contient les deux diagnostics et le score, ainsi que les observations, annotations et seuils scellés dans `entrees`. Le protocole et le manifeste de référence sont ceux du dépôt. Il compare le bilan recalculé aux valeurs publiées sur toute la grille avec une tolérance de lecture de 2 × 10⁻¹⁰ kg/s. Le seuil de décision reste strictement supérieur à 0,30 kg/s sur la borne inférieure, deux pas de 60 s consécutifs sur la même section. La localisation conserve les sections sans bilan et celles dont la borne supérieure dépasse strictement le seuil. La comparaison des décisions et des candidats est exacte. Le lecteur imprime les comptes, les désaccords éventuels et le détail des sept pertes. Les instants des diagnostics JSON sont exprimés en millisecondes.

Le contrôle évalue une chaîne de trois volumes synthétiques, avec erreurs bornées et pertes injectées. Il établit la conformité de la décision à sa règle sur ces entrées et l’effet des lacunes prescrites. Il ne chiffre ni un seuil de détection physique, ni une probabilité de localisation, ni un taux de faux positifs attendu sur un réseau réel. Le contournement de la règle d’admission, un changement de seuil ou une politique de traitement des pertes simultanées demanderaient un protocole et des essais indépendants. Les sept événements réservés restent dans leur partition initiale.
