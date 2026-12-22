# E06 · Transitoires rapides et refus hors domaine (R21)

## Rupture sur un réseau ramifié

Le [banc de méthane à 51,3 bar](ramifie54/README.md) simule une ouverture
simultanée de deux lèvres, des tés et un échange thermique avec l’acier.
À masse initiale identique, la géométrie à trois bras rejette 44,9 g de
plus que le tube droit dans les 310,6 premières millisecondes.
Le [modèle](ramifie54/methode.md) fonctionne hors du solveur de transport.
Les mesures de vérification portent sur un tube droit à l’azote.
Il manque une mesure indépendante sur le réseau ramifié pour R21.

## Autres essais

[Convection dépendant du débit](branches53/README.md) · Sur vingt branches, les 24 passages sont tardifs. La [cuve à conductance finie](cuve/echange53/README.md) reste une étude distincte.

[Décharge d’air sur vingt branches](branches50/README.md) · [Sensibilité aux échanges thermiques](branches50/thermique.md). Ni les 24 délais ni leur évolution avec l’ouverture ne suffisent à valider une rupture en réseau.

[Onde de détente en tube isolé](tube49/README.md) · [Comparaison après réflexion avec les 16 capteurs de l’essai 11](tube49/mesures/README.md) · [Paroi en acier et azote réel](tube49/paroi/README.md)

[Comparer les temps de décharge d’une cuve](cuve/etude/README.md) · [Retours d’onde sur cinq réseaux d’air](retours47/README.md)

[Calcul acoustique indépendant des pertes visqueuses et thermiques](ondes46/README.md) · Faibles perturbations dans deux réseaux ramifiés en air.

[Premier saut et retour sur un té et deux croix](te46/README.md) · Le sens du retour dépend de la terminaison du bras court. Les courbes superposées ne départagent pas les deux modèles.

[Mesures publiques sur les réseaux ramifiés et conditions manquantes](sources46.md)

Le [tube en acier](detente/thermique40/README.md) sert à comparer 42 délais
et 13 absences de franchissement sur azote. Le [calcul de deux lèvres](rupture40/README.md)
examine séparément la réflexion et les masses rejetées en gaz parfait.
La comparaison sur le tube ne mesure pas la qualité du calcul sur les branches.

[Comparaison graphique sur méthane et argon](detente/groves/README.md) · [Refus et limites du moteur](../../../limitations.md)

**Le domaine des accidents reste non validé.** La recette R21 vérifie le refus de déclarations incompatibles et le diagnostic du solveur. Les comparaisons des premiers passages sur azote portent sur des témoins autonomes. Le moteur de réseau reste sans validation expérimentale de trajectoire de rupture.

Un [banc autonome de décharge de cuve](cuve/README.md) calcule la
transition sonique et le retour à l’équilibre en gaz parfait. Le choix
thermique change la confrontation aux mesures. Le banc ne modélise pas
la propagation d’une onde dans une conduite.

La [comparaison spatiale et les bilans de décharge sonique](detente/trajet/README.md) séparent la conservation numérique du désaccord mesuré à distance.

Le [banc de démarrage](detente/amorcage/README.md) explique un écart de
pression à la sortie en l’absence de frottement. L’onde analytique
améliore le calcul du minimum mais peut dégrader les délais. Elle ne
représente pas l’ouverture réelle du disque.

## Préparer le tracé d’un exercice

Le [retour d’expérience de GAZ-SYSTEM, congrès SIMONE 2024, page 5](https://www.liwacom.com/fileadmin/Congress2024/Paper_08_2024_Vienna_A_training_system_for_gas_dispatchers_based_on_SIMONE_in_the_online_version_Maciej_Szeniawski_Gaz-System.pdf#page=5)
décrit le choix du tracé, de l’abscisse, du diamètre de l’ouverture et de la
pression aval. Il distingue le travail du formateur et les symptômes
présentés à l’élève.

La [fiche locale](../../../../quickstart.md#préparer-un-exercice-de-rupture)
couvre la préparation géométrique. Elle ne contient aucune évolution de
pression. Elle n’est pas un fichier d’échange SIMONE. Le chargement d’une
archive de résultats ne change pas le réseau choisi pour cette fiche.

- Le [lecteur](../../../../../front/src/utils/ruptureExercise.ts) accepte
  jusqu’à 128 conduites régulières contiguës, sans cycle. Il exclut les
  organes ponctuels et laisse une marge de saisie de 1 mm autour des
  extrémités pour ne pas attribuer une rupture de nœud à un tronçon.
- L’abscisse s’exprime en km depuis l’origine du tracé, cumulée sur les
  longueurs des conduites. Pour une conduite parcourue à rebours, le
  lecteur retranche l’abscisse locale de sa longueur pour revenir au
  sens enregistré. Le sens hydraulique du débit n’est pas supposé.
- Le diamètre du trou, strictement positif, ne dépasse pas celui de la
  conduite. Un diamètre égal à 10 % du diamètre intérieur représente
  1 % de la section géométrique. Ce rapport ne fournit ni coefficient
  de décharge, ni surface effective d’une tuyère, ni débit.
- La fiche JSON `gazflow-rupture-exercise/v1` est limitée à 64 Kio.
  L’identifiant et l’empreinte du réseau chargé doivent correspondre.
  Le format et la géométrie sont vérifiés de nouveau à la lecture.
  La fiche n’est pas signée. Protéger les identifiants du réseau et les
  paramètres de l’exercice lors d’un partage.
- Le [test Chromium](../../../../../scripts/test-vessel-browser.cjs) choisit
  une conduite, exporte, efface et recharge la fiche puis refuse une
  révision différente sans soumettre de simulation. Les [tests du tracé](../../../../../front/src/utils/ruptureExercise.spec.ts)
  incluent le sens inversé, les cycles, les jonctions et les unités.

![Exercice sur GasLib-11 à mi-longueur d’une conduite de 55 km](../../../../assets/exercice-rupture.png)

Pour aller plus loin il faudrait prédire les pressions aux capteurs du
réseau après l’ouverture et les confronter à des mesures réservées. Les
[essais de retour](retours47/README.md) précisent pourquoi les comparaisons
sur le premier front ne suffisent pas.

## Périmètre scientifique

Les [limites du modèle](../../../limitations.md) retiennent une conduite intacte, un gaz monophasique et un régime subsonique. La thermique suppose un faible nombre de Mach. Les [essais acoustiques](../l6-synthetic.md) et les [références B05](../b05/README.md) ne qualifient ni choc compressible, ni rupture, ni changement de phase. Le classement d’un signal en anomalie sur le banc D05 ne valide aucune loi physique d’accident.

Une commande rapide peut appartenir au domaine de calcul. Sa durée seule ne permet pas de trancher. Pour une [maille inertielle](../../../model/02-pipe.md), le calcul du plancher de pas vérifie aux deux extrémités que la célérité isotherme `c_T` est finie et strictement supérieure à la valeur absolue de la vitesse du gaz. Le contrôle porte sur l’état évalué. Il ne garantit pas la détection d’un choc ou d’une transition de phase sur toute la trajectoire. Les mailles à quantité de mouvement algébrique n’ont pas cette borne d’onde.

Chaque étage implicite doit aussi pouvoir tenir dans l’intervalle disponible avec une durée supérieure à `Δx / (2 min|λ|)`. Cette contrainte dépend du maillage et des caractéristiques du modèle. Un rejet pour ce motif ne démontre aucun accident. Réciproquement, la convergence ne qualifie pas un calcul hors domaine.

## Confrontation indépendante

Le [témoin analytique de détente](detente/README.md) fournit une première
comparaison aux temps de passage mesurés sur cinq capteurs d’azote.
L’hypothèse sonique à la sortie dépasse le domaine du solveur de réseau.
La [variante en gaz réel](detente/gaz_reel.md) mesure la sensibilité à la loi d’état. Les deux études sont autonomes et le domaine reste inchangé.

## Références expérimentales examinées

Les notices et publications sont complétées par un [audit du classeur
original de l’essai 11](azote/README.md). Ses 52 voies regroupent 1 468 263
mesures. Les horloges de pression intérieure et de température du fluide
ne coïncident qu’à 400 instants. Une comparaison par numéro de ligne
mélangerait donc des temps distincts. L’audit porte sur les données et leur
métrologie. Il ne valide aucune trajectoire calculée. Le classeur brut
reste hors dépôt.

La [comparaison en tube](tube49/mesures/README.md) utilise les seuls
capteurs de pression, sur 51 dates par capteur. Pour étendre cet essai
au réseau, distinguer deux configurations. Une onde de compression
qui entre dans un té depuis un réservoir vérifie la transmission du
choc. Une décharge par une ouverture sur un réseau déjà pressurisé
vérifie la détente, les retours des branches et la masse rejetée.
Le [relevé des bancs ramifiés](sources46.md) précise les données qui
manquent pour cette seconde configuration.

| Référence publique | Observation utile | Limite de transposition |
| --- | --- | --- |
| [Hydrogène sous pression dans un té, 2023](https://www.sciencedirect.com/science/article/pii/S0957582023001210) | La rupture du disque met en communication un réservoir d’hydrogène et un té initialement rempli d’air. Des courbes de pression sont comparées sur le tronc et la branche. | Le choc se propage dans l’air en aval. Pour étudier la détente côté conduite, il faudrait mesurer la chute de pression dans des branches contenant le gaz comprimé avant la rupture. |
| [Castier et al., données v1, 2020](https://data.mendeley.com/datasets/7vny6sh8j2/1) et [Jawad et al., 2020](https://doi.org/10.1016/j.psep.2019.11.032) | Pressions et températures dans deux réservoirs reliés, avec de l’air ou de l’hélium. L’étude traite les échanges avec les parois. | Le [réservoir autonome de GazFlow](../../../model/11-reservoir.md) impose une température et un volume fixes. Le transfert entre deux réservoirs avec variations thermiques sort de cette représentation. |
| [Munkejord et al., données SINTEF, 2020](https://zenodo.org/records/3928227) et [analyse des auteurs](https://www.sintef.no/en/publications/publication/0198cc679abc-c685034e-8c7e-4a5e-92c6-96ba7303a304/) | Mesures de pression et de température en tube. Les essais 3 et 4 concernent du CO₂ initialement à 4,04 MPa et 10,2 °C puis 12,54 MPa et 21,1 °C respectivement. L’essai témoin 11 emploie de l’azote à 5,13 MPa et 10,0 °C. | Les auteurs relèvent des écarts de plateau de pression entre mesures et calcul à l’équilibre en présence de deux phases. Même pour le témoin, il faudrait vérifier la compatibilité des frontières, de la thermique et du régime sur tout l’intervalle retenu. |
| [Log et al., 2025](https://www.sintef.no/en/publications/publication/0198cc97c0e7-08a4c390-91e0-4aae-88f6-6bfe9e7eb670/) | Forts gradients de température dans l’espace et le temps, indices de CO₂ solide. | Les modèles examinés par les auteurs ne restituent pas tous ces gradients. GazFlow ne représente pas de phase solide. |
| [Almeida, essai 04 à l’air comprimé, figure 6.26](https://archivum.grupomarista.org.br/pergamumweb/vinculos/000093/000093dc.pdf#page=190) et [article de 2021](https://doi.org/10.22161/ijaers.810.13) | Réseau isolé du compresseur, purge par VB3, cinq pressions, [plans cotés](https://archivum.grupomarista.org.br/pergamumweb/vinculos/000093/000093dc.pdf#page=255) | Débitmètre retiré. La durée approximative d’ouverture manuelle ne donne pas une mesure synchronisée de la section de passage. |

Pour l’essai 04, la [comparaison publiée](https://archivum.grupomarista.org.br/pergamumweb/vinculos/000093/000093dc.pdf#page=223)
ajuste l’axe des temps. Il faudrait établir l’origine temporelle des
mesures avant de noter des retards. La loi d’ouverture supposée dans le
calcul des auteurs ne peut pas servir de commande mesurée indépendante.
Les sources consultées ne donnent pas les séries brutes synchronisées.
Aucun verdict supplémentaire sur la dynamique d’accident n’en découle.

Le banc SINTEF fournit la référence la plus détaillée de cette sélection. La [description expérimentale de Munkejord et al., §2 et §4](https://sintef.brage.unit.no/sintef-xmlui/bitstream/handle/11250/2770324/Munkejord2020doc_publisert.pdf?sequence=1) décrit un tube d’environ 61,67 m, de diamètre intérieur 40,8 mm, fermé à une extrémité et muni d’un disque de rupture à l’autre. Les mesures rapides regroupent 16 capteurs de pression échantillonnés à 100 kHz et 23 thermocouples à 1 kHz. L’incertitude estimée sur la pression atteint 60 kPa. Pour l’essai 8, les auteurs estiment à environ 30 ms la réponse des thermocouples lors de la chute initiale. La cadence d’acquisition ne suffit donc pas à établir la précision de l’instant de changement de phase. Le dispositif de décharge sort déjà des lois d’ouvrages qualifiées.

Toute extension exige une revue d’expert indépendante et un essai représentatif documenté. Avant confrontation, il faut vérifier les conditions initiales et aux limites, les unités et références de pression, la géométrie, les échanges aux parois, la composition et les phases, les horloges, la bande passante et l’incertitude des mesures. Il faut fixer à l’avance les observables et seuils, réserver des essais indépendants du calage, puis vérifier les bilans de masse et d’énergie et la convergence en espace et en temps. Aucun seuil d’acceptation physique supplémentaire n’est fixé ici.

## Recette logicielle

Depuis la racine du dépôt, sur le banc Docker isolé, exécuter le [test d’API](../../../../../back/crates/gazflow-server/tests/rapid_transient_domain.rs).

```sh
docker compose run --rm --no-deps back cargo test -p gazflow-server --test rapid_transient_domain
docker compose run --rm --no-deps back cargo test -p gazflow-study scheduled_actions_preserve_their_commands_on_round_trip
```

Le test utilise un routeur en mémoire et une conduite fictive horizontale de 1 000 m sur une maille, de diamètre intérieur 0,5 m. Le gaz parfait est au repos à 300 K et 5 MPa absolus, avec `R = 500 J/(kg·K)`. L’intégration est en Euler implicite. Les critères sont les suivants.

| Entrée | Résultat exigé |
| --- | --- |
| Témoin de 10 s | Convergence jusqu’à 10 s. |
| Ajout de `closure.phase` valant `two_phase`, ou de `liquid_volume_fraction` valant 0,1 dans un point du profil initial | HTTP 400. La raison identifie le champ et rappelle l’exigence d’un gaz monophasique. |
| Événement programmé avec `action` valant `rupture` | HTTP 400. La raison précise l’hypothèse de conduite intacte. |
| Champ inconnu sans lien avec le domaine ou action inconnue | Erreur de schéma avec le nom fautif. |
| Horizon réduit à 0,2 s au repos | Diagnostic `ill_posed` avec `inverse CFL` et `pipe[1]`. Le plancher de pas vaut environ 1,291 s pour cette maille. |
| Profil initial artificiel à 1,1 fois la célérité isotherme | Diagnostic `ill_posed` avec `subsonic isothermal characteristic speed` et `pipe[1]`. |

Les trois déclarations hors domaine sont refusées à la lecture en modes direct et flux et lors de la soumission en file durable. Il ne doit rester ni tâche ni résultat archivé. Ces champs supplémentaires restent interdits quelles que soient leurs valeurs. Seule l’action programmée littérale `rupture` reçoit ce motif particulier. Il n’y a aucune déduction automatique à partir d’une courbe, d’un nom d’ouvrage ou d’un commentaire.

Le [test de conversion des événements](../../../../../back/crates/gazflow-study/src/schedule.rs) relit puis sérialise chaque action du contrat, `open`, `close`, `regulate` et `station`. L’objet JSON doit rester identique, commandes comprises.

Les deux diagnostics du moteur arrivent dans une réponse HTTP 200 qui peut être archivée. Le test exige dans les deux cas zéro pas accepté, aucun dernier instant accepté et une liste de sorties vide. Ce critère vise des refus dès l’état initial. Si une étude s’interrompt plus tard, ses pas déjà acceptés restent distincts de la suite non calculée.

## Restitution du motif

La [page transitoire](../../../../../front/src/pages/TransientV2Page.vue) présente l’erreur HTTP dans une alerte via [le formateur](../../../../../front/src/utils/importError.ts), qui conserve le champ et la raison. Le diagnostic terminal alimente le [résumé](../../../../../front/src/components/TransientSummary.vue) même quand aucun pas n’a été accepté.

Le [parcours Chromium](../../../../../scripts/test-e06-browser.cjs) requiert un serveur jetable en boucle locale qui sert le front et l’API sur la même origine, ainsi que Playwright et Chromium dans le conteneur de recette. Il réutilise la [conduite fictive de 20 km](../../../../testing/corpus/synthetic/odre/conduite.net) si son empreinte est présente ou l’importe dans la base de banc. En mode protégé, définir `D06_TEST_DIRECTORY` sur le répertoire temporaire contenant le fichier `editor.token`. En mode local anonyme, omettre cette variable. Définir `PLAYWRIGHT_MODULE` si le module est installé hors du chemin de recherche de Node.

```sh
GAZFLOW_FRONT_URL=http://127.0.0.1:9000 node scripts/test-e06-browser.cjs
```

Le parcours demande d’abord le mode `two_phase` et exige le motif du refus HTTP 400, sans identifiant ni résumé de calcul. Après retrait de la déclaration et réduction de l’horizon à 0,2 s, le résumé doit mentionner `inverse CFL at tube[1]` et l’absence de pas accepté. L’archive correspondante doit être lisible.

Le test rouvre cette archive puis demande une `rupture`. Le nouveau refus doit afficher son propre motif, retirer l’ancien résumé, ses actions d’export et le lien du calcul précédent. Une lecture séparée de l’archive précédente doit toujours renvoyer le même diagnostic. Le mode protégé utilise le calcul direct, le mode anonyme utilise le flux.
