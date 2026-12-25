# Choisir une étude dans GazFlow

[Accueil](../README.md) · [Démarrage pas à pas](quickstart.md) · [Modèles et preuves](science/README.md)

Pour une première étude, partir de la demande à servir. Vérifier ensuite
si le réseau tient dans la durée et si les jours comparés rendent le même
service. Conserver la révision, les conditions de départ et les diagnostics.

## Vérifier une livraison

**Étude de réseau** propose le calcul stationnaire et la validation de nominations (NoVa). Le calcul stationnaire demande une référence de pression absolue et des conditions de débit explicites. NoVa distingue une nomination vérifiée par un rejeu hydraulique, une infaisabilité prouvée et une recherche sans point vérifié.

Le journal de l’étude donne les décisions évaluées et leurs diagnostics. L’option de combustible permet à l’entrée de référence de couvrir aussi le gaz combustible des stations calculé au rejeu.

Pour reproduire les deux démonstrations GasLib-11, sélectionner **G20, méthane pur** et suivre le [parcours de démarrage](quickstart.md#4-valider-une-nomination).

**Comparer les nominations**, **Capacité par sortie** et **Indisponibilités N-1** utilisent les nœuds, les nominations et les ouvrages du réseau. Les pressions des champs guidés sont affichées en bar absolus. La configuration JSON reste disponible en unités de l’API. [Parcours et vérifications](testing/parcours-etude.md).

Les [stations de compression](science/model/04-station-control.md#niveaux-de-modélisation) peuvent utiliser une consigne libre, une enveloppe générique ou un catalogue détaillé. Les puissances simplifiées excluent la consommation de l’entraînement.

## Suivre les pressions et le stock au fil du temps

Depuis le résultat de **Étude de réseau**, **Simuler une journée** ouvre le même réseau dans l’étude transitoire, y compris après réouverture depuis les archives. Le calcul demande une nouvelle configuration.

La [chronologie transitoire](testing/transient-timeline-b09.md) traduit une journée locale en secondes écoulées. Elle accepte des profils de débit et de pression, des compositions, des manœuvres programmées et des déclenchements sur seuil.

Dans **Étude transitoire → Options avancées → Paramètres physiques et numériques**, préciser le gaz, la température, le maillage et les pas lorsque l’étude le demande. **Appliquer les paramètres** met à jour le modèle de la journée. L’éditeur JSON conserve l’accès aux autres options. [Saisie et recette](testing/transient-timeline-b09.md#paramétrer-le-modèle-sans-json)

**Étude transitoire** intègre le système d’Euler 1D, avec ou sans suivi de température et de composition. Par défaut, le stockage des conduites suit une [relaxation thermique](science/model/02-pipe.md#stockage-à-relaxation-thermique) : célérité adiabatique pour une manœuvre rapide, retour vers l’isotherme pour une variation lente. Par défaut également, la vue et l’archive conservent tous les pas acceptés. Le champ **Résultats à conserver** permet de choisir des sorties régulières ou l’état final seul. Les résultats incluent la pression absolue et le linepack. Dupliquer une journée permet de modifier le soutirage et de comparer les pressions aux mêmes instants. Le bilan localise aussi les extrema des pas acceptés entre deux sorties.

Le panneau **Stations sur les pas acceptés** distingue débit livré, débit de combustible et minima par contrainte, y compris hors grille. La vue calcule les marges aux bornes du réseau sur les seules sorties publiées. Les bornes de nomination sont examinées séparément dans la recette GasLib-11. Le [parcours ODRÉ](quickstart.md#comparer-deux-journées) illustre la différence sur une conduite fictive.

Le dossier d’étude ZIP permet le rejeu hydraulique sur une installation vierge. Il nomme la loi de stockage des conduites ; un dossier antérieur qui ne la nomme pas est rejoué en stockage isotherme. [Produire les trois dossiers de démonstration](science/validation/demo/README.md)

Le volet **Autonomie d’un réservoir** de l’étude transitoire calcule le premier contact avec une limite, la variation de stock et le déficit de soutirage d’un réservoir idéal autonome. Le dossier local permet de relire les paramètres et de relancer le calcul. [Hypothèses et témoin R05](science/validation/transient/b07-reservoir.md)

Dans [Analyse des résultats](testing/transient-analysis-b10.md), sélectionner un dépassement pour retrouver son instant et son ouvrage. Les vues par chemin, les courbes XY, la carte temporelle et la table CSV utilisent les sorties détaillées disponibles.

## Comparer les journées avec compression

[Lire la courbe de pression sur GasLib-40](quickstart.md#exemple-de-lecture-sur-gaslib-40) · [Préparer les fichiers et vérifier le calcul](testing/etude-b14.md)

Dans **Étude transitoire → Journées avec compression**, charger le fichier vérifié de la campagne B14 ou B14-BIS et choisir l’un des trois scénarios synthétiques sur GasLib-11, 40 ou 135.

Le volet indique la campagne et affiche les consignes horaires. Pour B14-BIS, il indique aussi le réglage de chaque étude. Lire le diagnostic d’équilibre initial, le statut, les marges et le dernier stock disponible.

Transmettre les ZIP et le fichier de campagne d’origine pour que le second ingénieur puisse retrouver la variante à partir des entrées archivées, y compris après un refus. Après le rejeu, l’adresse permet de rouvrir le résultat sur le même serveur. Joindre de nouveau le fichier `.b14` après rechargement pour retrouver la variante. [Guide de contrôle et de rejeu B14](testing/etude-b14.md)

Avec le fichier B14 v1 vérifié sur GasLib-11, **Précision renforcée** permet d’essayer la tolérance relative de 1e-10. Le résultat et son rejeu indiquent ce réglage. Les critères du banc s’appliquent à chaque calcul. [Guide B14](testing/etude-b14.md)

Le fichier **B14-SERVICE** propose trois journées sur GasLib-11. Sur la pointe, **Consignes horaires et provenance** affiche aussi le profil de vitesse de CS02. Pour retrouver le réglage de la journée après rejeu du ZIP, joindre le fichier de cette campagne. [Guide B14](testing/etude-b14.md)

Pour comparer deux journées, retenir un calcul comme référence puis sélectionner le nœud observé dans la variante. Le [rapport de comparaison](testing/etude-b14.md) conserve le plus grand écart aux instants publiés en commun.

## Préparer le transport de demain

Dans **Planification → Plan de transport J/J+1**, charger un état daté et les nominations. Une prévision D03 émise avant le début de J peut compléter les soutirages. Geler la référence, puis essayer une renomination ou l’indisponibilité d’un ouvrage. Vérifier que tous les pas concordent jusqu’à la coupure. Si une ancienne étude ne permet pas cette vérification, rejouer les plans avant de comparer leurs coûts.

Avec un état stationnaire en qualité et des données économiques déclarées, l’écart C09 est disponible quand le service de chaque client et le stock sont comparables. Le dossier exporté conserve les variantes et la révision pour le rejeu. [Recette du plan](testing/transport-plan-c10.md)

Le volet **Comparer deux plans sur 49 h** du plan J/J+1 lit le rapport GasLib-40 et son empreinte transmise séparément. Il montre la coupure, le service contrôlé, les stocks, le combustible et le motif du coût indisponible. [Produire le rapport de reprise](science/validation/planning/plan49.md#relire-le-rapport-dans-gazflow)

Le plan J/J+1 accepte l’état estimé sur la conduite du banc D04 après rejeu D07. Un plan convergé peut être archivé pour décision dans le catalogue. [Recette sur état estimé](testing/transport-plan-d08.md)

Les [campagnes transitoires](testing/campaigns-b11.md) peuvent être lancées en ligne de commande via le serveur local. La file SQLite garde les entrées, les blocs et les bilans. La reprise après perte du processus vérifie le préfixe par recalcul.

## Examiner un écart de comptage

Dans **Étude transitoire**, utiliser **Lire les résultats** pour ouvrir
le [journal de relève](quickstart.md#vérifier-une-relève-après-interruption).
Repérer le tronçon, l’heure physique du début de l’incident et celle de
réception du message. Si le bilan est indisponible, examiner les index
et la cohérence des débits avant de conclure.

| Indication | Lecture |
|---|---|
| Interruption du bilan | Un terme manque. Le bilan ne permet pas de trancher. |
| Écart persistant des débits | Vérifier les mesures, en particulier les erreurs partagées entre instruments. |
| Alarme | Examiner la localisation et le délai depuis le début physique de la perte simulée. |

Sur les [35 rejeux](testing/surveillance47/README.md), les douze pertes
sans alarme produisent un écart reçu après 127 s. Cet écart ne compte
pas comme une détection dans le délai de 120 s.

Si le support local est perdu, [restaurer le journal](testing/reprise49/README.md)
et vérifier les événements disponibles après la copie. Le rejeu complet
demande une autre source pour les entrées plus récentes.

## Préparer un exercice de rupture

Pour [décrire une ouverture](quickstart.md#préparer-un-exercice-de-rupture),
choisir le sens du tracé et le point kilométrique. Sur un même diamètre
local, une ouverture de 10 % du diamètre représente 1 % de la section.
Relire la fiche exportée sur la même révision du réseau. Elle contient
la géométrie de l’exercice et ne déclenche aucun calcul hydraulique.

Pour étudier la première onde de détente, utiliser le [banc d’azote](quickstart.md#suivre-une-onde-de-détente-en-tube-isolé).
La comparaison aux mesures concerne uniquement le tube expérimental.
Pour s’entraîner à interpréter une pression réfléchie, utiliser séparément
l’[exercice sur un banc d’air](science/validation/transient/e06/retours47/exercice.md).
Ses signaux sont synthétiques et indépendants de la fiche du réseau.

## Examiner une fermeture ou un risque d’hydrates

Pour comparer la dépressurisation d’une cuve avec et sans apport de chaleur,
ouvrir **Étude transitoire → Décharge de cuve**. [Exporter la demande et relire le résultat](quickstart.md#comparer-deux-décharges-de-cuve).
Le temps de passage dépend des hypothèses thermiques de la cuve seule.

Pour examiner la propagation d’une fermeture, ouvrir **Étude transitoire**,
puis **Fermeture sur une conduite isolée**. Charger l’exemple de fermeture, modifier
le seuil si nécessaire et calculer. Vérifier séparément la limite basse,
l’instant de fermeture et le stock final. Cette [méthode par caractéristiques](science/validation/transient/ondes/suivi/commande.md)
concerne une conduite idéale au repos. Le solveur de réseau reste distinct.

Pour repérer les tronçons où des hydrates sont possibles, ouvrir
**Dossiers → Archives d’étude** et charger le [profil de 20 km](science/validation/hydrates-e08/profil.json).
Le filtre des cas indéterminés distingue les mesures manquantes des
désaccords expérimentaux. La [préparation du profil](science/validation/hydrates-e08/README.md#localiser-les-états-sur-le-réseau)
nécessite des états locaux en méthane et eau pure. Ce repérage ne prédit
pas une obstruction.

## Préparer et modifier le réseau

Les rubriques **Réseau**, **Faisabilité**, **Planification** et **Dossiers** couvrent les imports GasLib, cartographiques et [par tables CSV](architecture/import-tables.md), le réexport des tables, l’étude N-1, la capacité, le calage sur des mesures, la comparaison, les études en série et les archives. Chaque calcul v2 publie son identifiant et son estampille. Les archives JSON historiques restent consultables avec leur indication de version.

Les minima d’entrée GasLib déclarés à 0 bar sont présentés pour décision avant l’import. La revue liée au fichier d’origine est exportable et les valeurs appliquées sont conservées dans la révision du réseau. [Recette GasLib-39](testing/corpus/README.md#gaslib-39-diagnostic-des-bornes-à-zéro)

Dans **Carte et révisions → Éditer**, ajouter des ouvrages, séparer une conduite et comparer le brouillon aux [révisions conservées sur le serveur](testing/network-editor-b08.md). Deux onglets permettent de travailler sur les connexions ou les coordonnées.

**Carte et révisions** affiche le réseau et les résultats archivés dans Cesium et en schéma.

Le schéma s’ouvre automatiquement si des coordonnées géographiques manquent. L’édition d’un réseau vérifie l’empreinte de la version ouverte.

## Retrouver une étude et contrôler les accès

Depuis le résultat de la nomination, **Ouvrir dans les archives** retrouve directement l’étude.

La liste des études récentes accepte le repère abrégé affiché à l’écran, un fragment ou l’identifiant complet.

Le champ JSON des **Archives d’étude** permet aussi de consulter la synthèse déclarative du lecteur indépendant pour la [comparaison GasLib-40 à demande inchangée](science/validation/transient/b14/choix40.md).

Le [mode protégé](testing/access-and-restore-d06.md) demande un jeton personnel à l’ouverture. Le rôle apparaît dans le volet de navigation. Dans **Archives**, l’équipe peut examiner puis approuver la version exacte d’un résultat. Par défaut, une base neuve est locale et anonyme. Réserver son accès à un environnement isolé.

En mode protégé, les commandes de calcul, d’enregistrement et d’approbation suivent les droits indiqués par le serveur. Les pages de préparation et les résultats restent consultables. [Rôles et accès](testing/access-and-restore-d06.md)
