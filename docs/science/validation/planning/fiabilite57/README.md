# Une marge de pression résiste-t-elle au raffinement et aux scénarios ?

[Plan S6](../../../../plans/calcul-validation-26.md) · [Programme hors ligne](../../../../../scripts/fiabilite57/decision.py) · [Tests construits](../../../../../scripts/fiabilite57/test_decision.py)

La question porte sur une borne **à un nœud, en fin de chaque pas accepté**, sur le calcul transitoire entier. Le programme conserve les cas refusés. La conformité en continu, l'état à l'instant initial, les autres nœuds, les limites de fonctionnement des équipements et la sécurité d'une installation sont hors du verdict.

## Lire la marge

Pour une borne basse, on prend la plus petite pression absolue publiée, puis on retranche le seuil. Pour une borne haute, on retranche au seuil la plus grande pression. L'unité est le Pa. Un résultat négatif indique un dépassement. Le rapport donne l'instant du premier extrême sur chaque grille.

Le [plan](plan.json) fixe les températures de la fermeture thermodynamique et les lois de stockage. Le programme calcule toutes les combinaisons. La première de chaque liste définit le cas nominal. Chaque combinaison conserve sa propre marge et ses propres écarts numériques. L'effet de la température se lit à loi nominale et celui du stockage à température nominale. L'enveloppe prend aussi en compte les interactions observées dans les autres combinaisons.

Sur trois pas maximaux décroissants à maillage constant, on relève les extrêmes $p_1,p_2,p_3$. On conserve $e_t=|p_3-p_2|$ si les différences successives gardent leur signe et décroissent en valeur absolue. Un dernier écart au plus égal à $10^{-5}$ Pa est toléré pour les arrondis. Trois tailles maximales de maille facultatives donnent de même $e_x$ au pas de temps le plus fin. Il faut donc trois ou cinq calculs par combinaison. Avec une seule taille, `space_checked=false` et la sensibilité spatiale reste inconnue. Les tailles prescrites ne prouvent pas que chaque conduite change effectivement de nombre de cellules. Pour le diagnostic par conduite, voir [le raffinement local du noyau](../../../model/adaptation57.md).

Pour chaque combinaison $i$, on élargit la marge de la grille fine $m_i$ de chaque côté de $e_{t,i}+e_{x,i}+u$. Le terme $u$ est une tolérance de mesure choisie à l'avance, en Pa. L'enveloppe va du minimum de toutes les bornes basses au maximum de toutes les bornes hautes. Les champs `lower_case` et `upper_case` identifient les combinaisons responsables. Les derniers écarts mesurent une sensibilité observée. Ils ne bornent pas mathématiquement l'erreur et peuvent être petits si les grilles ratent toutes le même front. Aucune probabilité ni indépendance des contributions n'est supposée.

| Décision | Lecture |
|---|---|
| `satisfied` | La borne inférieure de l'enveloppe atteint ou dépasse zéro. |
| `violated` | La borne supérieure reste strictement négative. |
| `uncertain` | La décision dépend des conditions ou de la précision. |
| `insufficient` | Au moins un contrôle a échoué. Les résultats disponibles restent inspectables. |

L'essai construit part de 42,51, 42,35 puis 42,31 bar pour un minimum demandé de 42 bar. Avec un autre scénario décalé de −0,35 bar et une tolérance de mesure nulle, la marge va de −0,08 à +0,35 bar. Le cas nominal seul donnait +0,31 bar. La décision est incertaine.

## Reproduire sur GasLib-11

Depuis `back/`, avec le [moteur et le corpus local](../../../../quickstart.md#calculer-en-ligne-de-commande) disponibles, lancer les calculs en série. L'option `--engine` accepte le chemin du binaire. L'entrée `study` est relative au fichier du plan. La commande ne modifie aucun fichier d'étude.

```bash
python3 -B ../scripts/fiabilite57/decision.py \
  ../docs/science/validation/planning/fiabilite57/plan.json > marge.json
python3 -B -m unittest discover -s ../scripts/fiabilite57
```

[L'épreuve](study.json) étend à 900 s le [cas transitoire](../../../../testing/calcul-transient.json) de 60 s. Le front de pression ne parvient pas à la sortie dans les 60 s initiales. Le signal passe ici de 40,2 à 39,9 bar à 300 s, revient à 40,2 bar à 600 s et conserve cette valeur jusqu'à la fin. Deux stations sont en dérivation. La géométrie est celle de GasLib-11. Les sollicitations sont construites. Le seuil et la tolérance de mesure sont des hypothèses d'exercice. Les listes du plan remplacent les températures, le stockage, les pas plafonds imposés et les tailles de maille du cas de départ. Le moteur publie toutes les fins de pas. Les journaux détaillent chaque empreinte d'entrée, version du moteur, grille et date extrême. Un résultat produit le code 0, un plan invalide le code 2 et une couverture insuffisante le code 3. Toujours lire `decision` avant d'utiliser la marge.

Les dates de `output_times_s` restent des arrêts hydrauliques obligatoires en mode `all_steps`. L'audit vérifie que chaque date positive demandée est publiée. L'instant initial reste hors des extrema. Les empreintes des conditions aux limites doivent être identiques à température et maillage fixés, y compris entre lois de stockage. Le contrôle refuse aussi un calendrier ou un réseau incohérent, des unités autres que les Pa absolus, une trajectoire incomplète et les pas réduits par le solveur.

Pour une même combinaison physique, les déclenchements doivent avoir le même ordre et les intervalles correspondants une intersection commune. Les actions retardées conservent leur ordre, leurs simultanéités et leur position avant, à ou après l'horizon. Un franchissement non résolu, une fermeture par inversion (`below_suction` ou `bypass_closed`) ou un changement d'équation active en station rendent la comparaison insuffisante. La surveillance reste discrète. Un changement de signe entre deux observations avec retour avant la suivante peut échapper au contrôle. Une loi, un maillage ou une température unique ne quantifie aucune incertitude sur cet axe.

## Examiner un raffinement local du noyau

La [seconde commande](../../../../../scripts/fiabilite57/raffinement.py) lit une campagne Rust sérialisée. Elle compare la pression au nœud demandé, aux dates communes exactes, et confronte ce changement au maximum du réseau publié par S5. Elle conserve le motif d'arrêt, les alertes sur les événements et les minima de toutes les trajectoires. Un budget épuisé ou moins de trois grilles donnent le code 3. La commande ne délivre aucun verdict de conformité. Le maillage local et le plafond temporel changent ensemble, on ne peut donc pas ajouter cet écart à des contributions spatiales et temporelles séparées.

Dans le conteneur de test, depuis `back/`, choisir un nouveau chemin pour l'export. Le test refuse de remplacer un fichier existant.

```bash
GAZFLOW_REFINEMENT_AUDIT=/tmp/s5.json cargo test --locked --profile validation \
  -p gazflow-core --test transient_adaptation57 ramp_selects_one_pipe
python3 -B ../scripts/fiabilite57/raffinement.py /tmp/s5.json d min 2999000
```

Sur la [rampe de contrôle](rampe.json), les deux maillages donnent une marge minimale de −537,21 et −540,93 Pa à 8 s. Les 12 dates communes font apparaître jusqu'à 227,35 Pa d'écart au nœud `d`. Le budget d'essais est épuisé. La proximité des deux minima ne suffit pas à valider la trajectoire.

## Résultats du 26 décembre sur GasLib-11

Le [rapport complet](decision.json) contient 30 calculs effectués avec la CLI de la révision `9293b12c`. Conserver l'arrêt à 900 s change l'empreinte de requête par rapport à une liste de dates vidée. Sur ce cas, cette date coïncide avec l'horizon et tous les extrema sont reproduits. Les 30 atteignent 900 s. À 288,15 K, les minima isothermes pour des pas de 30, 15 et 7,5 s valent 4 013 924,35, 4 013 831,22 et 4 013 852,61 Pa. Les deux dernières différences sont de signes opposés. Le même phénomène se produit à 283,15 et 293,15 K. Le plan complet renvoie donc `insufficient` et le code 3.

Le [plan réduit à la relaxation](relaxation.json) montre ce que l'on peut conclure à modèle fixé. Relancer la commande avec ce second fichier donne le [rapport de 15 calculs](decision-relaxation.json). Les écarts à 288,15 K sont de 83,76 Pa en temps et 0,39 Pa en espace. La marge nominale est de +13 372,31 Pa. En incluant les trois températures, les deux derniers écarts de chaque cas et les 1 000 Pa choisis pour la mesure, elle va de +12 231,05 à +14 501,59 Pa. Les températures de 293,15 et 283,15 K déterminent respectivement les deux bornes. La décision `satisfied` de ce sous-ensemble ne résout pas le refus du plan complet.
