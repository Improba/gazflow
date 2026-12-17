# Charger et rejouer les journées B14

Avant la [correction du contrôle initial](equilibre-initial.md), la [première campagne](journee.md) refusait les neuf scénarios. Cinq atteignaient 24 h avec un diagnostic d’équilibre initial négatif et quatre échouaient dès la recherche du stationnaire. Vérifier les résultats sur la révision utilisée. Aucun résultat de cette campagne ne constitue une référence validée physiquement.

## Étude dans GazFlow

Ouvrir **Étude transitoire** en HTTPS ou sur localhost. Sélectionner la révision GasLib-11, 40 ou 135 installée avec les équipements `.cs`. Déplier **Journées avec compression** et choisir le fichier `journees.b14` fourni avec l’essai. Il reste sur le poste. Le navigateur vérifie son empreinte SHA-256 et la correspondance avec le réseau lu depuis le serveur.

1. Choisir **Nominal**. Vérifier la station commandée, la pression, la courbe de soutirage et les hypothèses du [banc de 24 h](journee.md). Le chargement remplace les réglages du formulaire, sans lancer de calcul.
2. Choisir **Calculer la journée**. Lire l’état de convergence, les marges, le bilan signé et le stock final. En cas d’arrêt, seul le dernier stock connu peut être affiché. Une rubrique absente reste à vérifier. Si le serveur n’accepte aucun pas, l’interface affiche le motif transmis sans proposer de stock ni de comparaison. Si le service conserve le refus, exporter et rejouer le dossier correspondant.
3. Si le nominal dispose d’états, choisir **Retenir comme référence**, puis **Pointe** et **Calculer la variante**. Sinon, choisir **Pointe** puis **Calculer la journée**. Répéter avec **Indisponibilité**. L’indisponibilité dure toute la journée et modifie l’équilibre initial. Ne pas déduire d’économie de combustible en comparant des quantités livrées ou des stocks différents.
4. Télécharger le **Dossier d’étude ZIP** après chaque calcul enregistré, y compris les refus persistés. Après réouverture de la page, choisir l’archive dans le champ de résultats et cliquer sur **Rejouer le ZIP**. La nouvelle exécution reçoit son propre identifiant.
5. Pour reprendre la saisie manuelle, choisir **Quitter B14 et réinitialiser le formulaire**. Changer de réseau efface aussi les commandes en cours, tout en conservant le fichier sélectionné pour les autres réseaux.

Le formulaire B14 conserve tous les pas acceptés pour disposer des rapports de machines et des pressions nodales publiées. L’interface signale une couverture incomplète, une marge nodale inférieure à −1 Pa, un bilan signé supérieur à 10⁻⁷ kg en valeur absolue ou une station commandée dont la compression et les marges ne sont pas confirmées. La révision est relue avant l’envoi puis confrontée à celle du calcul. Le service désigne le réseau par identifiant lors de l’envoi. Une modification concurrente entre lecture et démarrage peut donc être détectée après le calcul.

Le résumé affiche le stock initial lorsqu’il est disponible. Les intégrations complètes exposent le diagnostic de départ du moteur et ses quatre écarts sans dimension. Le statut d’un calcul interrompu ou d’une archive antérieure peut ne pas contenir ce diagnostic. Conserver le rapport du [contrôle Rust](journee.md) pour les limites de débit, les pressions internes et les contrôles d’ensemble. La signature des frontières HTTP intègre le modèle de gaz et les conditions initiales en plus du calendrier. La comparer entre exécutions HTTP d’une même étude. Le banc Rust direct emploie une autre convention de signature. Les contrôles de rejeu vérifient la reproductibilité, sans établir l’accord avec des mesures.

## Préparer le fichier local

Le fichier contient les commandes et profils des neuf scénarios. Il est généré par le contrôle des entrées du banc. Aucun calcul de gaz ni de demande n’est reproduit dans le navigateur. Les trois jeux de données publics sont requis uniquement pour la génération et le chargement du réseau sur le serveur. Conserver les fichiers produits hors du dépôt.

Avec les [limites CPU de la session](../../../../plans/plan-implementation-simone.md#calcul-multicœur-et-vectorisation) vérifiées, monter dans le conteneur backend le corpus en lecture seule et un **dossier neuf** en écriture sous `/resultats`. Depuis `/app/back`, lancer la commande suivante. Elle refuse d’écraser un fichier existant.

```sh
GAZFLOW_B14_OUTPUT=/resultats/journees.b14 cargo test --locked --release -p gazflow-io \
  --test transient_day_active profiles_keep_the_declared_outages_and_a_running_station \
  -- --exact --nocapture
```

L’empreinte SHA-256 de la première campagne vaut `f15912a3e934b39454fb33df8ed84be3dd886866efdc91c87a4572e4c20ca512`. L’empreinte affichée par le test doit correspondre à celle du lecteur de [fichiers B14](../../../../../front/src/utils/activeDay.ts). Un changement de version ou de plateforme qui modifie les octets impose une revue des valeurs exportées. Une version différente est refusée par le navigateur.

Pour la seconde campagne, utiliser le même corpus de contrôle et un nouveau fichier de destination.

```sh
GAZFLOW_B14_BIS_OUTPUT=/resultats/journees-bis.b14 cargo test --locked --release -p gazflow-io   --test transient_day_active b14_profiles::export_active_studies -- --exact --nocapture --test-threads=1
```

Le SHA-256 attendu pour B14-BIS est `668cdc69dd11a72942cf856fd0a5f9176594f2babbf06fc23928e15a0ff50e71`. Deux générations indépendantes doivent donner les mêmes octets. L’accord porte sur les entrées. Le [contrôle hydraulique](calibrage.md) reste distinct.

## Recette de l’interface

Utiliser un serveur et une base jetables avec les trois topologies installées. Lancer les [tests Vitest](../../../../../front/src/utils/activeDay.spec.ts) dans le conteneur front. Pour la [recette Playwright](../../../../../scripts/test-b14-browser.cjs), employer les mêmes paramètres de connexion que pour A09, avec Chromium et une API locale sans authentification. Définir `GAZFLOW_B14_FILE` avec le chemin du fichier généré. La variable facultative `GAZFLOW_B14_ONLY` restreint le parcours à 11, 40 ou 135. Par défaut, le script demande les neuf calculs et le rejeu sur le même serveur de chaque calcul ayant publié des états. Ces exécutions persistent dans la base.

```sh
node scripts/test-b14-browser.cjs
```

Le script vérifie le rejet d’un fichier altéré, les données réellement envoyées, la révision calculée et l’identité des sorties, du résumé et de l’estampille entre calcul et rejeu. Il publie les refus observés. Son succès atteste le fonctionnement de ce parcours, y compris si un scénario refusé est rejoué à l’identique. Un rejeu après redémarrage du serveur relève d’un essai supplémentaire.
