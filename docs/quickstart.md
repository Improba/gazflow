# Démarrage

Ce parcours lance GazFlow en local et conduit une première étude.
Sans Docker, installer plutôt l’[application de bureau](../deployment/README.md#application-de-bureau) et passer à l’étape 4.
Pour aller plus loin, [choisir une autre étude](parcours.md) ou
[examiner les hypothèses du calcul](science/README.md).

[Aller directement au moteur de calcul](#calculer-en-ligne-de-commande)

## Prérequis

- Docker
- Docker Compose

## 1. Récupérer un jeu de données

```bash
./scripts/fetch_gaslib.sh GasLib-11
```

## 2. Démarrer l’environnement

```bash
./scripts/dev.sh
```

## 3. Ouvrir l’application

Sur un [serveur protégé](testing/access-and-restore-d06.md), saisir le jeton personnel dans l’application via HTTPS ou en boucle locale. Il reste en mémoire dans cet onglet. Le bouton de déconnexion ou le rechargement efface la session. En mode protégé, **Étude transitoire** restitue les résultats en fin de calcul. Pour approuver une version, ouvrir **Dossiers → Archives d’étude**, consulter le rapport et les limites, puis cocher la confirmation et choisir **Approuver cette version** avec le rôle de validation ou d’administration.

- Interface : `http://localhost:9000`
- API du serveur : `http://localhost:3001`

L’application s’ouvre sur **Étude de réseau** (`/`). Sur petit écran, le menu se replie et libère toute la largeur pour l’étude. Après ouverture d’un réseau, la navigation conserve son identifiant en mémoire pour les autres formulaires. Les paramètres propres à l’étude restent à renseigner. Un calcul archivé ou un dossier de plan utilise les données de son propre dossier. Un réseau demandé absent du catalogue impose une nouvelle sélection.

| Votre question | Où aller |
| --- | --- |
| Les débits demandés sont-ils possibles ? | **Faisabilité → Étude de réseau → Nomination** |
| Que change une deuxième nomination ou la perte d’un ouvrage ? | **Comparer les nominations** ou **Indisponibilités N-1** |
| Combien peut-on livrer à une sortie ? | **Capacité par sortie** |
| Comment évoluent la pression et le stock au cours de la journée ? | **Planification → Étude transitoire** |
| Combien de temps tient un réservoir idéal autonome ? | **Étude transitoire → Autonomie d’un réservoir** |
| Comment préparer une variante à partir d’un état daté ? | **Plan de transport J/J+1** |
| Où vérifier le tracé ou modifier un ouvrage ? | **Réseau → Carte et révisions** |
| Comment relire un calcul ou retrouver sa décision ? | **Dossiers → Archives d’étude** |

L’API emploie la pression absolue et le débit massique signé. [Unités et champs d’entrée](architecture/api-v2.md)

Dans le rôle Lecture, choisissez **Reprendre une étude** ou utilisez le dossier en haut à droite sur mobile. Retrouvez le calcul par son réseau, son type, son état ou une partie de son identifiant. **Examiner les pressions** ouvre les résultats d’une nomination ou d’un régime stationnaire. Une approbation concerne la version affichée.

## 4. Valider une nomination

Une nomination commerciale française porte sur des quantités journalières en kWh à 25 °C par point et par sens. Ici, on étudie un état du réseau en kg/s. Pour passer de l’énergie au débit, il faut préciser le profil dans le temps, le pouvoir calorifique et les conditions de référence.

1. Ouvrir **Étude de réseau** et choisir **GasLib-11**.
2. Dans **Composition du gaz**, sélectionner **G20, méthane pur**. Garder le coefficient des soutirages à **1** et l’option **Respecter les débits nominés**. Choisir **Nomination du jour** ou **Nomination de pointe**, puis **Vérifier la nomination**. Les boutons **Charger le jour** et **Charger la pointe** préparent ces valeurs sans lancer le calcul.
3. Lire le verdict puis la marge de pression aux sorties lorsque les bornes du réseau sont disponibles. Relever le nom de la sortie et le nombre de points couverts. Examiner ensuite le tableau **Configurations examinées**. Il donne les choix retenus, le premier diagnostic de chaque configuration écartée et l’existence éventuelle d’un point vérifié. L’option **Gaz combustible des stations** indique si l’entrée de référence peut fournir aussi le combustible calculé au rejeu. Un résultat faisable comprend un rejeu hydraulique distinct ; les champs de preuve expliquent une infaisabilité certifiée.
4. Enregistrer le JSON ou le ZIP, ou choisir **Voir sur la carte** pour examiner le réseau et l’étude archivée. GasLib-11 s’ouvre sur **Schéma** faute de coordonnées géographiques. Cliquer sur un nœud pour lire sa pression absolue.

Pour étudier le même réseau sur 24 h, choisir **Simuler une journée** sous le verdict. Ce lien reste disponible à la réouverture du résultat si le réseau correspond toujours et que vous avez le droit de calculer. Vérifier les réglages de la nouvelle étude.

| Démonstration avec G20 | Débits nominés aux conditions normales du fichier | Minimum demandé à `exit01` | Résultat vérifié |
|---|---|---|---|
| Jour | 300 000 m³/h en entrée et en sortie | 20 barg | Deux stations en by-pass forcé |
| Pointe | 589 000 m³/h en entrée, 587 000 m³/h en sortie | 46 barg | Deux stations en service |

La recherche démarre à 60 bar absolus sur `entry01`. Pour chaque station, elle peut conserver la commande d’étude ou forcer le by-pass, soit quatre combinaisons au total. Avec le gaz H par défaut, la recherche de pointe peut se terminer sans point vérifié. La faisabilité reste alors ouverte. Les [hypothèses des deux démonstrations](science/validation/nominations/README.md#démonstrations-gaslib-11-dans-linterface) précisent le bilan de combustible et les différences avec le banc scientifique `nominated_study`. Le moteur `gazflow-back run` reprend les hypothèses du formulaire.

### Interpréter le verdict

Pour le jour, à `exit02`, la marge au minimum du réseau vaut
48,00709 − 40 = **8,00709 bar**. Les trois sorties sont couvertes.

[En pointe](assets/marges-nomination.png), lire deux contrôles distincts.

- **Réseau aux sorties**. À `exit02` et `exit03`, 42,46157 bar absolus moins 40 donnent **2,46157 bar**. Les entrées restent visibles dans le tableau. La marge de 0,39833 bar à `entry02` concerne le plafond réseau à une entrée.
- **Nomination**. À `exit01`, le minimum demandé de 46 barg correspond à 47,01325 bar absolus avec la [référence atmosphérique du modèle](science/model/00-conventions.md). La pression atteint 47,29004 bar absolus. L’écart est donc **0,27679 bar**.

**Points nominés** classe les points par marge de pression de la nomination.
La mention **Non fournie** indique une limite absente. Une marge négative
reste affichée avec la tolérance disponible. **Tous les points en CSV**
exporte aussi les points masqués par le filtre. Les débits sont signés en
kg/s, les pressions absolues, marges et tolérances en Pa. Le séparateur
est le point-virgule et la virgule marque les décimales.

- **Nomination vérifiée** indique qu’une configuration a passé le rejeu hydraulique.
- **Infaisabilité démontrée** exige une preuve dont il faut lire les hypothèses.
- **Faisabilité indéterminée** laisse la question ouverte. Lire les essais dans **Configurations examinées**. Les commandes de chaque station apparaissent avec le motif de rejet. **Décisions et diagnostic** et **Journal technique de la recherche** conservent les termes d’origine du moteur.

Pour voir la différence, lancer la pointe avec **Gaz H** à coefficient 1.
Dans le budget de la démonstration, la recherche ne trouve aucun point
vérifié. Ensuite, choisir **Charger le jour** et porter le coefficient à **2**.
Cette fois, les injections maximales sont insuffisantes avant même de
couvrir le combustible. Le déficit atteint environ **65,41667 kg/s**.
Déplier **Justification du moteur** pour retrouver la valeur et la tolérance.
Ces deux essais ont des hypothèses différentes.

[Critères de vérification et portée des preuves](science/model/08-nova.md)

### Vérifier une modification de la demande

- **Comparer les nominations** confronte deux demandes sur le même réseau. Vérifiez le gaz, la nomination et la référence de pression de chaque cas. Pour lire le résultat, distinguez un point vérifié, une infaisabilité établie et une recherche indéterminée.
- **Capacité par sortie** demande une nomination, une sortie et un facteur maximal. Avec 1,10, le moteur explore des soutirages allant jusqu’à 110 % du nominal. La part vérifiée reste une valeur testée. Elle ne garantit aucune capacité supérieure.
- **Indisponibilités N-1** étudie les ouvrages sélectionnés séparément. Pour les commandes figées, imposez une pression positive par composante et saisissez les débits signés en kg/s. Les commandes réajustables, la comparaison et la recherche de capacité demandent le moteur IPOPT.

Les formulaires de ces trois études utilisent des pressions absolues en bar. **Configuration JSON** conserve les pressions en Pa et donne accès aux paramètres détaillés. Pour modifier la méthode d’un calcul, vérifiez les paramètres incompatibles dans la configuration. Les choix propres au calcul ne suivent pas le réseau vers une autre page.

Le lien `/?run=<run_id>` ouvre une exécution v2 NoVa ou stationnaire. Si vous modifiez les paramètres, relancez le calcul avant de lire les nouvelles marges.

### Calculer un régime stationnaire

1. Sur GasLib-11, choisir **Stationnaire** puis **G20, méthane pur**. Sélectionner `entry01` à **60 bar abs**.
2. Choisir **Ajouter un débit**, sélectionner `exit01` et saisir **−2,5 kg/s**. Un soutirage est négatif dans ce formulaire. Le débit de la référence de pression équilibre le réseau.
3. Choisir **Toutes en dérivation**, puis **Calculer le régime**. Cette commande explicite convient à cet exemple. Pour les autres études, choisir chaque commande selon l’état réel de la station. Les réglages de compression en service passent par **Injections et commandes des organes**.
4. Vérifier la convergence et les pressions. Un équilibre convergé ne garantit pas la satisfaction d’une nomination. [Exemple stationnaire](testing/calcul-steady.json)

Dans **Options explicites (JSON)**, vous pouvez reprendre les trois objets
`model_options`, `solver_options` et `closure` d’une étude. Le formulaire
transmet aussi `pipe_storage` et `composition_coupling`. Ces deux options
décrivent le transitoire et ne modifient pas l’équilibre stationnaire.
Pour reproduire une journée ancienne, utiliser le
[dossier de rejeu](contracts/study-v1/README.md#lecture-des-versions-antérieures).

### Calculer en ligne de commande

Depuis la racine du dépôt avec Docker, le réseau de l’étape 1 et Docker Compose,
lancer directement la [pointe](testing/calcul-pointe.json). L’option `-T`
préserve le flux JSON. Cette commande compile le moteur si nécessaire.
Le service web et le navigateur peuvent rester fermés.

```bash
docker compose build back
docker compose run --rm --no-deps -T back cargo run --quiet --locked -p gazflow-server --features nlp-ipopt --bin gazflow-back -- run - < docs/testing/calcul-pointe.json > resultat.json
```

Pour enchaîner des études, compiler une fois en mode optimisé. Réutiliser
ensuite le binaire du volume de compilation, ici sur le stationnaire.

```bash
docker compose run --rm --no-deps -T back cargo build --release --locked -p gazflow-server --features nlp-ipopt --bin gazflow-back
docker compose run --rm --no-deps -T back target/release/gazflow-back run - < docs/testing/calcul-steady.json > resultat.json
```

**Depuis l’interface**, ouvrir [Calcul en ligne de commande](assets/nomination-gaslib11.png)
et choisir **Télécharger calcul.json**. Ce fichier décrit le formulaire
actuel, y compris les changements intervenus après le dernier verdict.
Remplacer le fichier d’entrée dans les commandes ci-dessus. Avec un
binaire déjà installé dans le chemin de recherche, se placer dans `back/`
et utiliser `gazflow-back run calcul.json` ou `gazflow-back run - < calcul.json`.
La commande `gazflow-back --help` rappelle les options. Sans argument, le
binaire démarre le serveur.

**Pour le transitoire**, dans **Étude transitoire**, préparer la journée puis
télécharger le calcul comme ci-dessus. Pour un premier essai, reprendre
[l’exemple de 60 s](testing/calcul-transient.json) avec le binaire optimisé.

```bash
docker compose run --rm --no-deps -T back target/release/gazflow-back run - < docs/testing/calcul-transient.json > resultat.json
```

Dans **Étude transitoire**, sélectionner `resultat.json` puis **Lire les résultats**.
Vérifier la révision du réseau et la couverture. À 60 s, la pression imposée
à `entry01` est revenue à 40,2 bar abs. À 30 s, elle était de 39,9 bar abs
pour une borne basse de 40 bar abs. La marge de **−0,10 bar** subsiste dans
le bilan des six pas malgré l’unique sortie finale. Le code de sortie est 0.
Pour inspecter le détail, conserver tous les pas lors d’un nouveau calcul.
Une modification du calendrier peut aussi changer les pas du solveur.

| Code du moteur | Lecture |
|---|---|
| 0 | Convergence stationnaire ou transitoire, ou nomination vérifiée. Examiner les marges. |
| 3 | Calcul mal posé, non convergé ou recherche sans point vérifié. Lire le diagnostic dans le résultat. |
| 4 | Infaisabilité démontrée. Lire les hypothèses de la preuve. |
| 2 | Entrée refusée, par exemple si une empreinte diffère. Vérifier le fichier et le catalogue. |
| 1 | Environnement indisponible ou erreur interne. Vérifier les messages du moteur et la présence d’IPOPT pour NoVa. |

Les codes **0, 3 et 4** produisent un résultat JSON sur la sortie standard.
Conserver ce fichier même si le code vaut 3 ou 4. Lire `result.status`
en stationnaire et en transitoire ou `result.outcome.verdict` pour une nomination.
Le champ `replay` contient le rejeu hydraulique d’une nomination vérifiée.
Les codes **1 et 2** signalent l’erreur sur la sortie d’erreur.

La commande `run` traite un calcul par fichier de 2 Mio maximum et utilise le
catalogue GasLib installé sous `back/dat/`. Les deux nominations de
démonstration sont intégrées au binaire. Les empreintes identifient le
réseau et la nomination référencée. Si les données ont changé, vérifier
la révision et préparer un nouvel export. Le moteur ne consulte pas la
base du serveur et n’y crée aucune archive. En mode protégé, utiliser
le service authentifié. [Format et traçabilité](architecture/api-v2.md#calcul-local)

### Rétablir le stock par les consignes des sources

Depuis la racine du dépôt, essayer ce [réseau à deux entrées](science/validation/planning/stock59/case.json).
Le fichier contient le réseau et une étude transitoire de 180 s. Le calcul
garde les 60 premières secondes, puis ajuste les deux débits pour retrouver
le stock initial à moins de 0,01 kg près.

```bash
docker compose run --rm --no-deps -T back cargo run --quiet --locked -p gazflow-server --bin gazflow-back -- stock - < docs/science/validation/planning/stock59/case.json > stock.json
```

Dans `stock.json`, vérifier `accepted` avant de reprendre `planning.program`.
Le code 0 exige une confirmation à 10 s puis à 5 s sur cet exemple.
Le code 3 conserve les essais et le motif de refus. Lire `verification`
pour savoir si les mêmes consignes passent sur la grille plus fine.

Pour modifier la cible, fixer `request.target_stock_kg` en kg. La tolérance
`request.stock_tolerance_kg` est positive et plafonnée à 1 kg.
La [recette de replanification](science/validation/planning/stock59/README.md#réviser-une-prévision)
montre comment augmenter la demande future sans changer les décisions passées.

**Deux rapports portent le nom `stock.json`.** Pour la commande locale
ci-dessus, le verdict global est `accepted`. Le champ `planning.verified`
désigne le rejeu de réglage et peut être renseigné même si la vérification
à pas fin échoue. Le [banc GasLib-4197](science/validation/transient/c05/pilotage60/README.md)
utilise un lanceur dédié et publie son verdict dans `decision.verified`.
Ce rapport retrace les essais du pilote externe. Pour lancer la commande
locale, utiliser le fichier d’entrée `case.json`.

### Vérifier une relève après interruption

Le [banc de surveillance](testing/surveillance42/README.md) crée les fichiers
de sept scénarios avec Docker. Pour une requête locale, la commande
`gazflow-back replay-shift requete.json journal.sqlite 24` s’arrête après
la 24e action. Pour reprendre, retirer le nombre et conserver les deux
fichiers. Rediriger chaque sortie vers un JSON distinct.

Ouvrir **Transitoire**, choisir le JSON de résultat puis **Lire les résultats**.
Vérifier la première réception, les acquittements en attente et les minutes
indéterminées. Le navigateur lit ce relevé localement. Un plan périmé n’a
plus de consigne. Aucune action sur le réseau n’est possible depuis cette vue.

#### Reprendre après perte du disque

Suivre la [procédure de copie du journal](testing/reprise49/README.md)
avant de simuler la perte. Restaurer dans un répertoire neuf depuis la
dernière copie validée et son repère externe. Sur le banc, la copie
contient 24 actions et un acquittement est en attente. Consulter d’abord
ce point de reprise, puis rejouer les 38 actions suivantes si elles sont
disponibles. Vérifier la présence de 30 reçus uniques à la fin du rejeu.

#### Distinguer une perte d’une incohérence de mesure

Ouvrir les [relevés avec et sans index](testing/surveillance45/README.md)
dans **Transitoire**. Comparer les deux fichiers de la série `0-multiple`
aux minutes 15 à 17. Dans le fichier avec index, trois contradictions
empêchent de conclure à une perte. Dans `0-late-registers.result.json`,
regarder les minutes 4 et 5. Une lecture arrivée trop tard rend les deux
contrôles intermédiaires impossibles. Un index compatible ne garantit
pas que les mesures soient indépendantes.

#### Combien de temps manque-t-il un bilan ?

Dans `0-late-registers.result.json`, ouvrir **Voir les interruptions par tronçon**.
À 00 h 06 le contrôle d’index peut reprendre. Pour calculer la variation de
stock, il faut aussi disposer de l’état précédent. Le bilan reste donc
indisponible jusqu’à la clôture de 00 h 06 incluse. La deuxième interruption
va de 00 h 10 à 00 h 12. Chaque tronçon totalise six minutes sans bilan sur les
19 après amorçage. Les mêmes minutes coïncident en amont et en aval.

Pour obtenir les dates en JSON, lancer depuis la racine du dépôt la commande
suivante en remplaçant le chemin du fichier.

```sh
python3 -B docs/testing/surveillance46/auditer.py rapport essais/0-late-registers.result.json
```

Le [diagnostic de disponibilité](testing/surveillance46/README.md) indique la
borne de fin exclue. La vue affiche la dernière clôture incluse.

Avec un [journal neuf](testing/surveillance47/README.md), consulter
**Écart persistant des débits, à vérifier** sur la ligne d’un bilan
indisponible. Contrôler les débits et les stocks sur deux intervalles,
puis la provenance des compteurs. Le verdict peut rester **Indéterminé**.
Un ancien journal conserve les décisions de sa version.

## Accélérer un calcul GERG avec une table

Commencer en **mode direct**. À température et composition fixes, le moteur
réutilise automatiquement les [états GERG strictement identiques](science/model/01-gas.md#réutiliser-une-évaluation-directe)
pendant l’intégration. Il n’y a aucun réglage à ajouter dans le JSON.

Pour comparer avec une table, dans **Étude transitoire**, ouvrir **Options avancées**, puis **Paramètres physiques et numériques**.
Avec GERG-2008 à température et composition fixes, activer **Table GERG isotherme**
et **Appliquer les paramètres**. En ligne de commande, ajouter
`"gerg_isothermal_table": true` dans `request`. Ce réglage est facultatif.
L’exemple de 60 s ci-dessus utilise le gaz parfait et doit garder l’option désactivée.

La table interpole les propriétés du gaz entre 1 et 250 bar absolus.
Au-delà de cet intervalle elle extrapole. Elle est établie à la température
du gaz ; le stockage à relaxation thermique, par défaut, y ajoute l’écart de
température de chaque maille sans autre réglage. Vérifier la mention de la table
dans le bilan et conserver le calendrier, le maillage et les commandes
pour refaire le calcul en mode direct. Comparer les marges, le stock et les
instants critiques. Pour [approfondir un creux de stock](science/validation/transient/b13/pointes/minima.md#repérer-une-date-à-examiner-dans-son-propre-fichier),
conserver toutes les fins de pas.
[Protocole de comparaison du moteur local](science/validation/transient/b13/pointes/campagne/cli.md)

## 5. Suivre un calcul transitoire

1. Ouvrir **Étude transitoire**, choisir le réseau et la référence de pression absolue initiale.
2. Saisir la durée en secondes. Dans **Demande au cours de la journée**, choisir le nœud de soutirage et saisir la demande positive en kg/s. **Options avancées** donne accès aux autres conditions et au modèle.
3. Laisser **Résultats à conserver** vide pour garder chaque pas accepté. Saisir **1** pour obtenir uniquement l’état final ou **24** sur une durée de **86 400 s** pour une sortie par heure, de 1 h à 24 h. Le formulaire accepte de 1 à 10 000 résultats. Chaque instant demandé impose une fin de pas au solveur. Des sorties trop rapprochées peuvent être incompatibles avec son pas minimal. Le bilan signale les extrema entre deux sorties. Conserver tous les pas pour examiner la forme détaillée du pic.
4. Lancer l’étude et parcourir les résultats avec le curseur. Le compteur distingue les résultats publiés des pas acceptés. En cas d’arrêt, l’archive JSON contient les sorties déjà publiées, le motif et l’instant du dernier pas accepté, même entre deux sorties.

5. Pour un calcul avec stations, ouvrir **Stations sur les pas acceptés** puis déplier chaque ouvrage. Vérifier le nombre de pas par mode et la couverture de chaque débit. Relever l’instant de la marge minimale et celui du premier dépassement éventuel. Une mise en butée peut respecter la contrainte. Les anciens résultats peuvent ne contenir que les rapports des sorties publiées.

### Régler le modèle et le pas

Dans **Options avancées → Paramètres physiques et numériques**, choisir le gaz, l’équation d’état et la température en kelvins. Définir la longueur maximale de maille en mètres ou, sur une seule conduite, le nombre de mailles. Choisir l’intégrateur et les bornes du pas en secondes. Cliquer sur **Appliquer les paramètres** avant de calculer. Le champ **Modèle et recettes d’injection (JSON)** donne accès aux options spécialisées.

Le stockage des conduites n’a pas de champ dans le formulaire. Le calcul emploie la [relaxation thermique](science/model/02-pipe.md#stockage-à-relaxation-thermique) par défaut. Pour un calcul isotherme, ajouter `"pipe_storage": "isothermal"` dans `model_options` du JSON. L’estampille du résultat nomme la loi employée. [Exemple sur une conduite de 1 600 m](testing/transient-timeline-b09.md#paramétrer-le-modèle-sans-json)

### Tester une enveloppe générique

Dans les conditions initiales du transitoire, l’objet suivant est la commande d’une station. L’insérer sous son identifiant dans `stations` en conservant les autres conditions du réseau. Les débits sont massiques, le rapport est sans dimension et la puissance est en watts.

```json
{
  "command": "simplified",
  "configuration_id": "courbe-essai",
  "setpoint": {"quantity": "outlet_pressure_pa_abs", "value": 4500000},
  "model": {
    "kind": "generic",
    "adiabatic_efficiency": 0.8,
    "envelope": [
      {"ratio": 1, "min_kg_s": 1, "max_kg_s": 16, "max_power_w": 2000000},
      {"ratio": 2, "min_kg_s": 3, "max_kg_s": 8, "max_power_w": 1000000}
    ]
  }
}
```

Pour un essai libre, remplacer le modèle par `{"kind": "free"}` et nommer la nouvelle configuration. Le résultat affiche le rapport et la puissance de préétude. Pour l’énergie consommée ou la vérification d’une nomination, utiliser le catalogue détaillé.

### Vérifier le stock du lendemain

Ouvrir un résultat transitoire avec **Lire les résultats**. Le tableau
**Quel stock reste-t-il le lendemain ?** compare les tranches entières de
24 h déjà calculées, à compter de l’état initial. Sur une étude de 48 h,
conserver au moins les échéances 24 h et 48 h. Le tableau s’ouvre sur les tranches les plus récentes.
Feuilleter les jours par groupes de sept. Un jour civil de 23 h ou de 25 h
nécessite de relire les heures du calendrier séparément.

Une variation négative correspond à du gaz prélevé sur le stock. La dernière
colonne donne le plus grand écart en valeur absolue entre pressions des mêmes
nœuds, en gardant son signe. Elle exige deux sorties publiées. La synthèse
initiale peut fournir la masse de départ sans contenir chaque pression.
Dans ce cas, la première comparaison de pression est indisponible.

Pour la [quinzaine avec reprise](science/validation/transient/b13/pointes/campagne/stock/quinzaine.md#ouvrir-les-quatorze-jours-dans-le-navigateur),
ouvrir `lecture-out.json` et entrer **2 619** kg sans séparateur de milliers
dans le champ de tolérance. La bande est centrée sur la masse initiale.
Le premier écart apparaît à J8 puis le stock revient dans la bande à J9.
Le constat porte sur toutes les échéances disponibles, même en consultant
la première semaine. Essayer ensuite 30000 kg pour voir l’effet du seuil.
Ce choix sert à relire le résultat. Il ne modifie aucune consigne.
Une échéance absente empêche de conclure sur ce jour.
Pour [ajuster les consignes des sources](#rétablir-le-stock-par-les-consignes-des-sources),
utiliser séparément la commande locale `stock` avec son fichier de pilotage.

[Exemple sur 14 jours](assets/stock-336h.png) · [Exemple sur 48 h](assets/stock-48h.png) · [Générer la journée ou la semaine pour la CLI](science/validation/transient/b13/pointes/campagne/stock/grilles.md)

### Comparer deux journées

1. Dans **Réseau → Importer un réseau → GasLib**, charger la [conduite fictive](testing/corpus/synthetic/odre/conduite.net) en conservant la pression atmosphérique de 101 325 Pa. Dans **Étude transitoire**, choisir le réseau importé puis **Charger la journée ODRÉ**.
2. Cliquer sur **Calculer la journée**. Sur les données du 14 mars 2025, consulter le maximum de pression nodale au nœud aval à 2 h 01. Il dépasse de 72,46 mbar le maximum des 24 sorties horaires. Seule la forme du profil de consommation provient de données publiques. Le réseau et les pressions sont ceux de l’étude fictive. Cet écart a été relevé en stockage isotherme, avant le 25 décembre 2026, et n’a pas été recalculé avec la relaxation thermique par défaut.
3. Choisir **Retenir comme référence** puis **Dupliquer la journée**. Dans **Transitions**, sélectionner **Paliers lissés sur 10 min**, puis **Calculer la variante**. Le curseur commun affiche la pression des deux études et leur différence aux instants communs. Les écarts d’extrema portent sur tout le réseau et requièrent deux horizons complets. Conserver la même grille pour isoler l’effet du profil. La marge de pression affichée utilise les bornes du réseau aux sorties publiées. Pour connaître les marges de la nomination GasLib-11 aux points de livraison, consulter la [recette A10](science/validation/demo/README.md).
4. **Dossier d’étude ZIP** télécharge les entrées, la version du moteur et les calendriers. Sélectionner ce fichier sur la page **Étude transitoire** d’une seconde installation puis **Rejouer le ZIP**. L’adresse de la page permet de rouvrir le résultat du rejeu sur cette installation, y compris son motif en cas de refus du calcul. La lecture d’un **Résultat JSON** ouvre le fichier sans recalcul. Après rechargement, sélectionner de nouveau le JSON local pour le consulter. Les anciens résultats peuvent ne pas avoir de bilan ni de dossier de rejeu.

### Étudier l’autonomie d’un réservoir

Dans **Étude transitoire**, ouvrir **Autonomie d’un réservoir**. Saisir le volume, la température, la constante du gaz et le stock initial, puis renseigner l’enveloppe et les phases. Les débits demandés d’injection et de soutirage s’expriment en kg/s et sont positifs ou nuls. **Charger le témoin R05** préremplit un cas synthétique.

Choisir **Calculer la tenue**, puis lire le premier contact, le stock final et le déficit cumulé. Le témoin atteint le plancher à 3 600 s et cumule 1 200 kg non servis à 4 000 s. Avec 2 kg/s aux deux ports sur 4 000 s, le résultat reste à l’équilibre et indique une tenue d’au moins 4 000 s. Sur un serveur protégé, le calcul exige Édition ou Administration. **Exporter le dossier réservoir** conserve les paramètres et le résultat dans un JSON local. **Rouvrir les paramètres du réservoir** recharge la saisie avant un nouveau calcul sur le service. [Modèle et limites du témoin](science/validation/transient/b07-reservoir.md)

### Programmer une journée datée

Dans **Étude transitoire**, cocher **Journée gazière datée**. Choisir la date, le début local et le fuseau. Pour le 25 octobre 2025 à 06 h dans `Europe/Paris`, la fin locale du lendemain à 06 h se situe à 90 000 s. Dans **Chronologie des manœuvres**, les deux passages du 26 à 02 h 30 correspondent à 73 800 s (UTC+02:00) et 77 400 s (UTC+01:00). Vérifier le décalage et l’intégrale du soutirage avant de lancer le calcul. Un organe commandé doit exister dans le réseau. La [recette complète](testing/transient-timeline-b09.md) ajoute une action retardée sur franchissement d’un seuil.

### Contrôler une journée avec compression

Dans **Journées avec compression**, charger le fichier `.b14` d’origine de la campagne sur la révision GasLib-11, 40 ou 135 du banc. L’empreinte des octets doit être reconnue par GazFlow. Sur le 40, les deux fichiers B14 et B14-BIS ne sont pas interchangeables. Vérifier la campagne, choisir **Nominal** et ouvrir **Consignes horaires et provenance** pour contrôler les soutirages et les pressions imposées. Pour B14-BIS, relever le réglage de l’étude et la consigne de chaque station en service. Lancer **Calculer la journée**. Si des états sont publiés, retenir le nominal comme référence et lancer **Pointe** puis **Indisponibilité**. Déplier le diagnostic d’équilibre initial et relever le verdict ou son absence. Contrôler la durée atteinte, les marges, le bilan et le stock. Noter le motif et l’identifiant d’un refus. Pour reprendre l’étude, utiliser **Rejouer le ZIP**, puis joindre le **Fichier de consignes .b14 du dossier**. Le bandeau indique la variante quand une seule requête correspond. Après rechargement de la page, joindre de nouveau le fichier pour retrouver le bandeau. [Guide B14](testing/etude-b14.md)

Sur GasLib-11 avec le témoin B14 v1 intact, choisir la variante, puis activer **Précision renforcée (tolérance relative 1e-10)** avant le calcul si nécessaire. Désactiver l’option pour retrouver la tolérance de référence de 1e-8. **Quitter B14 et réinitialiser le formulaire** revient à la préparation d’origine. Un calcul avec précision renforcée reste soumis aux mêmes contrôles et peut être refusé.

Sur GasLib-11 avec le fichier **B14-SERVICE**, choisir une des trois journées. Pour **Pointe**, lire la vitesse horaire de CS02 en tr/min dans **Consignes horaires et provenance**, puis vérifier le suivi de la consigne dans le bilan de station. Le modèle et les tolérances proviennent du fichier. Après rejeu du ZIP, joindre les consignes B14-SERVICE d’origine pour retrouver le réglage affiché. [Guide B14](testing/etude-b14.md)

#### Exemple de lecture sur GasLib-40

Avec le [fichier de campagne B14 v1](testing/etude-b14.md) de la révision
GasLib-40, choisir **Nominal** puis **Calculer la journée**. Dans **Analyse
des résultats**, sélectionner le nœud `sink_12` et **Courbes XY**. Garder
la pression nodale absolue en ordonnée et le temps écoulé en abscisse.

![La courbe de pression de sink_12 descend jusqu’au creux du matin, puis remonte avant de décroître en fin de journée.](assets/pression-gaslib40.png)

[Agrandir la courbe](assets/pression-gaslib40.png)

Le curseur est à 24 h. Pour retrouver le creux, revenir à **7 h 40**,
soit 27 600 s depuis le départ. Le minimum enregistré vaut environ
**51,402 bar absolus** (5 140 219 Pa). Les 288 sorties décrivent une journée
synthétique. Une valeur plus basse entre deux sorties reste possible.
Ces valeurs ont été relevées le 20 décembre 2026 en stockage isotherme et
n’ont pas été recalculées avec la relaxation thermique par défaut.
La butée affichée au-dessus de la courbe concerne la commande de la machine.
Elle ne mesure pas la marge de pression du nœud.

[Origine de la capture](assets/README.md) · [Contrôles du pas et du maillage](science/README.md#vérifier-la-résolution-numérique)

### Préparer et comparer deux jours de transport

Pour préparer deux journées, ouvrir **Plan de transport J/J+1**. Charger l’état daté et les nominations de J et de J+1. Pour compléter les nœuds sans nomination, utiliser **Prévision de soutirage datée** avec la prévision préparée pour cette révision. Vérifier sa date d’émission et la durée physique de chaque journée. Avec une reconstruction stationnaire en qualité, renseigner **Hypothèses de coût** puis fournir les charges propres à chaque variante. Fixer la coupure, geler la référence et modifier les consignes futures. Lire **Passé jusqu’à la coupure**, les contraintes observées, le stock final et la couverture de l’estimation d’énergie. Si le passé ne peut pas être vérifié à la coupure, rejouer les plans pour contrôler aussi les pas entre les sorties. Si l’écart de coût manque, lire son motif sous le coût alloué. Choisir **Examiner les sorties** pour lire un résultat dans le plan sans relancer le calcul. Avant de quitter, choisir **Exporter le dossier calculé** pour conserver les requêtes et les variantes. À la réouverture, cliquer sur **Relire les calculs** pour comparer les résultats retrouvés dans la file. [Entrées et recette](testing/transport-plan-c10.md)

Une masse de gaz identique en clôture peut contenir une énergie PCS différente. L’écart de coût exige que les deux stocks concordent aussi en énergie PCS. Après modification d’une variante, **Rejouer les plans** calcule les nouveaux résultats. Le tableau indique entre-temps qu’il présente le dernier dossier calculé.

Pour relire les deux plans du banc GasLib-40, ouvrir **Comparer deux plans sur 49 h**, joindre le rapport du lecteur et saisir l’empreinte SHA-256 reçue séparément. Cliquer sur **Lire le rapport 49 h**. Retrouver la coupure après J, l’écart de stock final B moins A, les résultats de service et le motif du coût indisponible. **Provenance du rapport** donne les empreintes des consignes, du réseau et des journaux. [Rapport GasLib-40](science/validation/planning/plan49.md#relire-le-rapport-dans-gazflow)

Sur le banc D04/D07, charger l’état estimé à l’ouverture de J, puis vérifier sa validité à l’instant de décision. Les nominations et la prévision portent leur date d’émission. **Archiver pour décision** rejoue la sélection convergée et ouvre son résultat dans le catalogue pour examen. [Parcours D08](testing/transport-plan-d08.md)

Les liens vers le calcul archivé et la carte apparaissent après vérification. La carte précise l’instant de la dernière sortie publiée. Il peut précéder la fin demandée.

### Suivre un dépassement

Choisir le **Nœud observé** avant de cliquer sur **Exporter le rapport comparatif**. Le bloc `pressure_comparison` reprend le nœud, le nombre d’instants communs, les deux pressions absolues en Pa et leur écart signé et absolu au plus grand écart. L’instant est exprimé en secondes écoulées.

Dans **Analyse des résultats**, ouvrir une contrainte. Les onglets conservent l’objet et l’instant sélectionnés. Vérifier le temps et la provenance, puis choisir **Carte temporelle**, **Courbes XY** ou **Table et groupes**. Si l’instant provient du bilan hors grille, lire le minimum dans le résumé puis cliquer sur **Revenir aux sorties publiées** pour consulter les détails réellement disponibles. Le bouton **Exporter le rapport comparatif** conserve les bilans et la couverture des événements des deux variantes.

## 6. Importer, modifier et archiver

**Réseau → Importer un réseau** accepte les fichiers GasLib, des couches cartographiques avec leur correspondance typée ou des tables CSV. Pour essayer **Tables CSV**, sélectionner ensemble les onze fichiers de [l’exemple GasLib-11](testing/corpus/synthetic/tables-gaslib-11). Examiner les hypothèses signalées et cliquer sur **Exporter les tables CSV** pour récupérer le réseau et ses conditions stationnaires. Après l’import, **Carte et révisions → Éditer** enregistre une topologie typée révisée. La révision est contrôlée par rapport à l’empreinte de la version ouverte.

Si **Minima d’entrée à vérifier** s’affiche pour une topologie GasLib, contrôler la source des bornes avec le fournisseur. Confirmer l’interprétation 0 barg ou saisir un minimum absolu confirmé pour chaque ouvrage. L’export de la revue permet de reprendre ces décisions avec la même topologie et la même pression atmosphérique. Le reçu indique les valeurs d’origine et les minima appliqués. [Recette GasLib-39](testing/corpus/README.md#gaslib-39-diagnostic-des-bornes-à-zéro)

Pour transmettre le réseau converti, décompresser le ZIP et joindre
`inlet_pressure_review.json`, si présent, aux fichiers CSV dans **Tables CSV**.
Contrôler la ligne de chaque ouvrage sous **Déclaration externe**.
Les pressions sont déjà en Pa absolus. La [déclaration](architecture/import-tables.md#transmettre-les-minima-de-pression-revus)
ne contient pas le texte de justification initial. Conserver les nominations
`.scn` et la revue GasLib initiale séparément.

En mode protégé, les rôles Lecture et Validation retrouvent l’historique et les diagnostics dans **Carte et révisions → Révisions**. Ils peuvent exporter les tables et examiner les résultats. Pour lancer NoVa ou approuver une version des Archives, utiliser le rôle Validation ou Administration. [Droits de l’interface](testing/access-and-restore-d06.md)

Sélectionner le réseau dans **Carte et révisions → Éditer**. Avec **Ajouter un nœud**, créer un point, puis vérifier quelle composante se retrouve sans référence de pression. Dans **Ajouter un ouvrage**, raccorder ce point au réseau. Contrôler les bornes en pression absolue et les coordonnées. Essayer de séparer une conduite puis cliquer sur **Annuler la dernière action**. Comparer le brouillon à la version chargée. **Enregistrer la révision** modifie le réseau courant pour les études suivantes. Rouvrir une ancienne révision permet de la comparer et de la modifier avant enregistrement.

**Dossiers → Archives d’étude** liste les calculs récents. Rechercher par réseau, type, état, repère abrégé ou fragment d’identifiant. Depuis la nomination, **Ouvrir dans les archives** ouvre le résultat affiché. Déplier **Identifiant complet** dans l’étude sélectionnée pour obtenir la référence à transmettre. Coller cette référence pour ouvrir un autre résultat enregistré, ou ouvrir une archive JSON depuis l’ordinateur. Un résultat v1 archivé porte son étiquette de modèle historique. Si le serveur refuse une nouvelle demande transitoire, le résultat précédent reste disponible dans les archives. Il disparaît de la page pour que ses données ne soient pas attribuées à la demande refusée.

Pour lire la comparaison GasLib-40 à demande inchangée, sélectionner le JSON produit par le lecteur indépendant dans **Lire un fichier JSON GazFlow**. La synthèse locale présente la préférence déclarée ou le motif du classement ouvert. Les quantités affichées viennent du fichier. Ouvrir **Provenance déclarée** pour retrouver les empreintes des consignes et des deux journaux à vérifier avec le lecteur indépendant. [Protocole GasLib-40](science/validation/transient/b14/choix40.md)

Pour relire un **profil eau libre et hydrates R23**, sélectionner le JSON du diagnostic hors ligne dans le même champ. Relever les distances depuis l’origine de la conduite, l’état de l’eau libre et celui des hydrates. Filtrer par état des hydrates ou par conduite et consulter le motif des tronçons indéterminés. **Provenance déclarée** reprend le modèle et l’empreinte des observations indiqués dans le fichier. [Exemple et scénario de lecture](testing/hydrates-e08-profile.md)

## Arrêt

```bash
./scripts/stop.sh
```

## Préparer un exercice de rupture

Dans **Étude transitoire**, choisir le réseau du formulaire, puis ouvrir
**Préparer un exercice de rupture** sous les actions de la journée.
Choisir la première conduite dans le sens souhaité, puis ajouter les tronçons
contigus. Le point kilométrique initial est au milieu de la première conduite.
Saisir le nouveau point depuis le départ du tracé. Vérifier le tronçon obtenu
et la distance dans le sens de référence du réseau. Préciser le temps de
l’exercice, le diamètre du trou en mm ou en pourcentage du diamètre local
et la contre-pression en bar absolus.

Choisir **Exporter la fiche**, puis **Relire une fiche** avec la même révision.
Ces opérations restent locales. La fiche du formateur est indépendante des
commandes de la journée. [Contrôles de géométrie et limites](science/validation/transient/e06/README.md#préparer-le-tracé-dun-exercice).
Le calcul hydraulique de rupture sur ce réseau reste refusé.

## Suivre une onde de détente en tube isolé

1. Dans **Étude transitoire**, ouvrir **Onde de détente en tube isolé**.
   Le tube de 123,308 m contient de l’azote idéal à 51,3 bar absolus.
   La coupure est située à 61,654 m du fond gauche. Les positions des
   capteurs sont elles aussi mesurées depuis ce fond.
2. Choisir **Calculer la détente**. Les capteurs situés aux deux fonds
   voient arriver le front à 179,74 ms. Le premier retour à la coupure
   borne la série à 310,60 ms. Déplacer le curseur pour lire les quatre
   pressions et la masse totale sortie des deux côtés.
3. Choisir **Charger les capteurs SINTEF** puis relancer le calcul.
   Les quatre positions sont maintenant sur la moitié droite. À partir
   de 181,18 ms, les cartes comparent la baisse depuis l’état initial
   à la baisse mesurée lors de l’essai 11. Au dernier point, vérifier
   l’écart à PT215. La baisse idéale atteint 35,56 bar, la mesure 20,13 bar
   et le [calcul avec paroi en acier](science/validation/transient/e06/tube49/paroi/README.md)
   20,82 bar. Cette troisième valeur est précalculée sur le tube de l’essai.
   Le fichier de rapport inclut les séries de référence. La commande
   `tube` recalcule uniquement la solution idéale.
   Modifier la saisie efface le rapport. Les observations
   ne sont proposées que pour les paramètres et l’ordre exacts de l’essai.
4. Choisir **Entrée du tube** pour obtenir les paramètres SI et
   **Rapport du tube** pour conserver aussi les séries et, le cas échéant,
   les observations. La CLI renvoie les grandeurs calculées.
5. Pour comparer les **16 capteurs** et exporter les séries au format CSV,
   générer le [rapport autonome](science/validation/transient/e06/tube49/mesures/README.md#ouvrir-le-rapport-hors-ligne).
   Le rapport ouvre le capteur PT215 au dernier instant.

Depuis la racine du dépôt, avec `tube.json` dans le dossier courant,

```bash
docker compose run --rm --no-deps -T back cargo run --quiet --locked -p gazflow-server --bin gazflow-back -- tube - < tube.json > resultat-tube.json
```

**Autre essai.** Recharger l’exemple azote. Placer la coupure à 10 m,
garder les fonds comme seuls capteurs en saisissant `0 ; 123,308` et
relancer. Le front n’atteint pas le fond droit avant l’arrêt. La mention
**Hors fenêtre** ne préjuge pas de la pression plus tard.

[Exemple JSON](science/validation/transient/e06/tube49/azote.json) · [Hypothèses](science/validation/transient/e06/tube49/README.md) · [Écarts à l’essai](science/validation/transient/e06/tube49/mesures/README.md)

## Comparer deux décharges de cuve

Dans **Étude transitoire → Décharge de cuve**, choisir **Comparer les décharges**.
Déplacer le curseur à 21 s. La pression de la cuve isolée thermiquement est
déjà passée sous 1,5 bar absolu. La cuve à température constante est encore
au-dessus. **Entrée CLI** enregistre `cuve.json`. **Rapport de cuve** conserve
aussi les deux séries. Modifier une entrée efface le résultat affiché.

Pour rejouer le fichier téléchargé, depuis le dépôt sur un poste de calcul local,
placer `cuve.json` dans le dossier courant et lancer la commande suivante.

```sh
docker compose run --rm --no-deps -T back cargo run --quiet --locked -p gazflow-server --bin gazflow-back -- vessel - < cuve.json > resultat-cuve.json
```

Pour tester une paroi à température fixe, cocher **Ajouter l’échange thermique fini**,
saisir **20 W/K**, puis relancer le calcul. À 21 s, lire environ 254 K
et 1,85 bar absolu sur la troisième courbe. Le gaz remonte ensuite en
température. Avec ces hypothèses, le passage à 1,5 bar prend 24,37 s.
La conductance UA s’applique à toute la cuve. Un coefficient en W/(m²·K)
doit être multiplié par la surface d’échange en m².

Le fichier d’entrée ajoute le champ facultatif `"wall_conductance_w_k": 20`.
Sa valeur doit être strictement positive. Omettre le champ pour conserver
les deux courbes de référence seules. [Fichier prêt à rejouer](science/validation/transient/e06/cuve/etude/air-paroi.json).

[Exemple air et vérification](science/validation/transient/e06/cuve/etude/README.md) ·
Cette étude autonome ne simule pas la rupture d’un ouvrage.

## Vérifier une fermeture automatique

Dans **Étude transitoire**, ouvrir **Fermeture sur une conduite isolée**,
puis **Charger l’exemple de fermeture** et **Calculer la conduite isolée**.
Sur les 64 mailles du témoin, la pression calculée déclenche la fermeture à
6,75 s. La courbe de marge indique un premier relevé sous la limite
à 6,5 s, avant la fermeture. Le minimum aval reste inférieur à la limite basse. Abaisser le seuil
à 29,9925 bar absolus puis relancer. La vanne reste ouverte et l’infraction
de pression persiste. Exporter le dossier de chaque variante avant de
modifier la saisie. Le [cas et son domaine physique](science/validation/transient/ondes/suivi/commande.md)
sont aussi disponibles en ligne de commande.
