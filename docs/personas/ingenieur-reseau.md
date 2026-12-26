# Persona : ingénieure d'études réseau (transport de gaz)

**Nom** : Camille Reynaud
**Rôle** : Ingénieure d'études réseau, gestionnaire de réseau de transport de gaz
**Date** : décembre 2026 pour le parcours d’étude et les deux démonstrations, juillet 2026 pour le test Camille (§9).
**Usage** : ancrer les décisions UX/UI de GazFlow sur un cas d'usage métier réel (validation de nominations — NoVa).

---

## 1. Identité

- **Âge** : 38 ans, 12 ans d'ancienneté dont 8 en étude réseau.
- **Formation** : ingénieure génie énergétique / fluides, spécialisation gaz.
- **Employeur** : un gestionnaire de réseau de transport (GRT) à l'échelle d'un pays. En charge d'une région réseau.
- **Localisation** : siège d'études, bureau individuel, double écran, pas sur le terrain.

## 2. Mission quotidienne

Camille **valide les nominations** des expéditeurs (shippers) contre la capacité du réseau de transport :

- Réceptionner les nominations day-ahead (quantités entry/exit par point frontière : PIR entrée, PRA/PRE sortie).
- Vérifier la **faisabilité physique** : pressions aux points de livraison ≥ bornes contractuelles, capacités des canalisations respectées.
- **Certifier ou refuser** une nomination, avec justification.
- Préparer l'**analyse N-1** : la nomination reste-t-elle faisable si un ouvrage critique tombe (compresseur, canalisation) ?
- Produire un **rapport de certification** joint à sa décision.

## 3. Objectifs et priorités

1. **Verdict rapide** : « cette nomination tient-elle ? » → réponse binaire en quelques secondes.
2. **Cause actionnable** : si non, quels points de livraison sont en déficit, de combien, et pourquoi (compresseur saturé, chemin sans source de pression, vanne fermée).
3. **Levier de négociation** : débit max faisable par sink, pour renegotier une nomination réduite avec l'expéditeur.
4. **Traçabilité** : un export prêt à joindre au dossier de certification.
5. **Débit** : beaucoup de nominations par jour → l'outil doit lui faire gagner du temps, pas lui en faire perdre.

## 4. Ce qu'elle manipule (vocabulaire métier)

- **Nomination** : ensemble entry/exit (quantités en Nm³/h ou Nm³/s) par point frontière.
- **Bornes pression contractuelles** : pression minimale à tenir aux PRA/PRE (points de livraison), pression maximale admissible.
- **PIR / PRA / PRE** : points d'interconnexion, de raccordement, de livraison.
- **Contingence N-1** : perte d'un ouvrage critique (compresseur, canalisation, source).
- **Capacité** : débit max qu'un tronçon ou un point peut transporter sous contraintes pression.
- **Linepack** : stockage gaz dans les canalisations (pour le transitoire).
- **Calage SCADA** : ajustement du modèle sur les mesures terrain.

## 5. Ce qui ne l'intéresse pas (vocabulaire solveur à éviter)

- Résidu Newton, itérations, Jacobien, paliers de continuation.
- Modes « libre / vérifier / optimiser » dans le jargon solveur.
- La liste des 582 pressions nodales en sortie.
- Les organes listés comme « equipment_states » sans lien avec son diagnostic.

## 6. Compétences techniques

- À l'aise avec : outils SIG réseau, tableurs, PIPESIM/Synergi/Myriam (selon l'opérateur), lecture de schémas P&ID, fichiers `.scn` / GasLib.
- Pas développeuse : ne lit pas le JSON de bench, n'ouvre pas un terminal.
- Lit l'anglais technique ; préfère le français pour l'UI métier.

## 7. Contexte d'usage

- **Environnement** : bureau, double écran, navigateur Chrome/Edge récent.
- **Fréquence** : quotidienne, plusieurs sessions par jour, 15-40 min par session.
- **Interruptions** : fréquentes (appels expéditeurs, opérateurs terrain) → doit pouvoir reprendre une session à l'identique.
- **Données** : réseaux de taille moyenne à grande (jusqu'à ~600 nœuds type GasLib-582).

## 8. Parcours d’étude v2

### Contrôler une demande de transport

Une nomination commerciale française définit une quantité en kWh à 25 °C par point et par sens, sur la journée gazière de 6 h à 6 h le lendemain. Dans GazFlow, Camille examine un **état hydraulique**. Avant de passer d’une quantité journalière à un débit, elle vérifie le profil temporel, le pouvoir calorifique, les conditions de référence et le sens des échanges. L’application ne programme pas les quantités commerciales.

Quand un collègue transmet les [tables de GasLib-39](../architecture/import-tables.md#transmettre-les-minima-de-pression-revus),
Camille charge les CSV avec leur annexe JSON. Elle relit les six minima,
leur unité et la pression atmosphérique de référence dans le reçu puis dans
les révisions. Pour justifier une hypothèse, elle demande la décision initiale
et la topologie dont l’empreinte est affichée. Les nominations sont transmises
séparément.

Camille compare les débits demandés et calculés point par point. En pointe sur GasLib-11, elle relève **0,27679 bar** de marge sur la nomination à `exit01`. Elle distingue cette exigence des limites du réseau et vérifie les points sans borne. Elle exporte le tableau CSV, avec la révision du réseau et l’identifiant du calcul. Sur un grand réseau, elle peut rechercher un point par son nom.

Pour une étude à commandes fixées, elle passe dans **Stationnaire**, choisit la pression, ajoute les débits et choisit les commandes de station. Sur le catalogue local, elle transmet les paramètres grâce à [Calcul en ligne de commande](../quickstart.md#calculer-en-ligne-de-commande). Une étude protégée reste dans le circuit d’archivage et de validation du serveur.

Si elle reprend les [options explicites](../quickstart.md#calculer-un-régime-stationnaire)
d’une journée, Camille vérifie le stockage et le couplage de composition dans
l’estampille du transitoire. Deux états stationnaires identiques peuvent
précéder des évolutions différentes.

Avant de retenir une variante, Camille compare le nombre de nœuds bornés au nombre de nœuds du réseau, puis vérifie la couverture de l’horizon. Dans **Étude transitoire**, elle exécute [le fichier de calcul](../testing/calcul-transient.json) avec [le moteur local](../quickstart.md#calculer-en-ligne-de-commande) puis ouvre le résultat avec **Lire les résultats**. Elle relève le premier dépassement, la pire marge et l’heure du stock minimal. Si le détail manque, elle conserve le fichier initial et relance avec davantage de sorties autour du creux. Une dernière pression dans les limites ne suffit pas pour conclure sur la journée.

Pour explorer plusieurs variantes à température et composition fixes, Camille peut activer **Table GERG isotherme**. Elle contrôle la provenance du résultat et compare les marges qui conditionnent son choix à une exécution directe. Elle conserve les deux configurations avec la même révision du réseau.

Si la recherche reste indéterminée, Camille relève les commandes testées et les causes de rejet avant de modifier une hypothèse. Si le bilan est impossible, elle vérifie le déficit et les points concernés. Elle peut retrouver le diagnostic original dans les détails de l’étude. Les archives conservent la distinction entre les deux verdicts.

### Préparer le lendemain

Conserver les états horaires, ouvrir le résultat et comparer les tranches
de 24 h dans **Quel stock reste-t-il le lendemain ?**. Une perte de stock
sur le deuxième jour peut apparaître malgré le retour à la masse initiale
le premier soir. Repérer le nœud où la pression a le plus varié, vérifier
sa borne, les débits et les commandes de station. Rejouer sans réinitialiser
le réseau. Pour une journée gazière décalée, utiliser les dates de l’étude
et vérifier les heures de changement de consigne.
Pour une relève sur plusieurs jours, saisir la tolérance de stock de
l’étude en kg. Noter le premier écart et le premier retour observés aux
échéances de 24 h. Feuilleter les semaines pour identifier les jours sans
mesure. Un retour dans la bande n’efface aucune journée déficitaire.

[Cas pratique](../quickstart.md#vérifier-le-stock-du-lendemain)

### Préparer une consigne de formation

Camille choisit le réseau du formulaire, puis le sens de parcours. Un
[exercice de rupture](../quickstart.md#préparer-un-exercice-de-rupture)
peut traverser plusieurs conduites contiguës. Elle vérifie le repère du
tronçon et l’unité du diamètre du trou avec le formateur. La fiche locale
ne crée aucun ordre réseau. Les courbes de décharge de cuve et les alertes
de comptage ne prédisent pas les conséquences de cet exercice.

### Distinguer le passage d’un front et une mesure de pression

Dans le [banc d’azote](../quickstart.md#suivre-une-onde-de-détente-en-tube-isolé),
Camille vérifie le côté de la coupure et les distances aux capteurs.
Elle compare la baisse mesurée et la baisse calculée à une date commune.
Dans le [rapport autonome](../science/validation/transient/e06/tube49/mesures/README.md#ouvrir-le-rapport-hors-ligne),
elle passe de PT215 à PT206 pour vérifier si l’apport du modèle avec
acier se retrouve à tous les capteurs. Elle relève le nombre de points
après réflexion avant d’interpréter un écart moyen.
Elle identifie les capteurs que l’onde ne peut pas atteindre dans la fenêtre.
Elle sépare ce calcul sur un tube idéal de la fiche du réseau et exclut
toute déduction d’un temps d’intervention sur site.

### Distinguer une cuve d’une conduite

Camille ouvre [Décharge de cuve](../quickstart.md#comparer-deux-décharges-de-cuve).
Elle confirme les pressions absolues et la section effective, compare les temps
de passage, puis transmet le JSON d’entrée et le rapport. Si elle connaît
la conductance totale de la paroi, elle la saisit en W/K et vérifie que
la température de paroi peut être supposée constante et égale à celle du
gaz au départ. Sinon elle traite la troisième courbe comme un test de
sensibilité et consigne la valeur choisie. Sur l’exemple à 20 W/K, le
passage à la cible est plus tardif que dans les deux cas de référence.
Si l’étude dépend de
la propagation d’une onde dans plusieurs branches ou d’une rupture de conduite,
elle écarte ce résultat.

### Étudier une fermeture et partager les résultats

Camille vérifie d’abord une fermeture sur une conduite isolée horizontale.
Elle charge l’exemple de fermeture et repère sur la courbe le premier
relevé sous la limite. Elle le compare à l’instant de fermeture de la vanne. Elle exporte l’étude, abaisse le seuil
et vérifie si le délai, la pression minimale et le stock changent.
Elle utilise ensuite le calcul de réseau pour étudier une installation
avec plusieurs ouvrages. Les résultats des deux méthodes restent séparés.

Lorsque Camille réduit la fenêtre, la page conserve toute la largeur disponible. Le bouton en haut à gauche rouvre la navigation et celui de droite donne accès aux dossiers.

Camille joint au dossier le rapport comparatif du nœud qui motive sa décision. Elle vérifie la date de l’écart maximal et le nombre d’instants réellement comparables.

Sur le serveur protégé, Camille ouvre sa session avec son jeton d’édition. Après le calcul, elle choisit **Ouvrir dans les archives** et communique l’adresse de l’étude ou son **Identifiant complet**. Sa collègue, habilitée à valider, consulte le rapport et les limites dans **Archives**, relève l’empreinte et approuve cette version. Camille peut ensuite retrouver la décision, son auteur et le numéro du journal. Un fichier importé isolément ne peut recevoir cette approbation.

Camille ouvre **Faisabilité → Étude de réseau** sur GasLib-11, sélectionne **G20, méthane pur** avec un coefficient de 1, choisit la nomination du jour ou de pointe et lance la recherche. Le résultat distingue un point vérifié, une preuve structurelle d’infaisabilité et une recherche sans point vérifié. Les démonstrations couvrent une nomination du jour avec les stations en by-pass et une pointe qui demande de la compression. Camille peut lire les décisions et les diagnostics dans **Configurations examinées**. Dans **Carte et révisions**, le réseau sans coordonnées s’ouvre sur **Schéma**. Camille sélectionne un nœud pour lire la pression du rejeu vérifié et consulte les modes des ouvrages dans **Résultats**.

Les résultats portent un identifiant et une estampille de modèle. Camille peut envoyer ce lien à un collègue ou télécharger le JSON ou ZIP. Camille relève la marge minimale de pression, la sortie concernée et le nombre de sorties contrôlées. Elle distingue les bornes du réseau des minima de la nomination. Elle ouvre ensuite **Capacité par sortie** ou **Indisponibilités N-1** sur le même réseau et vérifie les paramètres de l’étude complémentaire. Dans **Archives d’étude**, elle recherche le résultat par réseau ou par identifiant avant de transmettre le dossier. Dans **Étude transitoire**, Camille peut garder tous les pas acceptés ou saisir **24** dans **Résultats à conserver** pour examiner une journée heure par heure. En cas d’arrêt, le dernier pas accepté peut être postérieur au dernier résultat affiché.

Pour estimer la tenue d’un stock isolé, Camille ouvre **Autonomie d’un réservoir**. Elle prépare les phases de demande et les limites de stock du modèle idéal, puis relève le premier contact et le déficit de soutirage. Elle transmet le dossier local à sa collègue, qui rouvre les paramètres et relance le calcul. L’étude reste autonome.

En reprenant la nomination depuis les archives, Camille choisit **Simuler une journée**. Elle contrôle la révision du réseau et renseigne les consignes puis le calendrier de la journée.

Sur la conduite de recette, Camille ouvre **Paramètres physiques et numériques** pour renseigner le gaz, la température, les mailles et les bornes du pas. Elle applique les réglages, puis relit le nombre de pas et les paramètres du calcul publié avant de comparer deux résolutions. Les options spécialisées restent accessibles dans le JSON du modèle. [Exemple de saisie](../testing/transient-timeline-b09.md#paramétrer-le-modèle-sans-json)

Avant d’accepter une hausse de 10 %, Camille ouvre **Capacité par sortie** sur ce réseau, vérifie la nomination, choisit la sortie et indique 1,10. Elle relève la plus grande fraction vérifiée et les essais restés indéterminés. Pour évaluer la perte d’une station, elle choisit **Indisponibilités N-1** et précise si les commandes peuvent être réajustées.

Dans **Plan de transport J/J+1**, Camille vérifie l’heure d’origine de son état et charge les nominations. Elle importe une prévision D03 émise avant J pour les soutirages laissés sans nomination, puis gèle les consignes antérieures à la coupure. Pour une renomination ou une indisponibilité, elle vérifie la concordance de tous les pas jusqu’à la coupure, le stock final et les limites rencontrées. Avec une reconstruction stationnaire en qualité, elle renseigne les prix, les retraits suivis et les charges de chaque variante. Elle lit le motif d’un écart C09 indisponible, par exemple un report de livraison à un client ou un stock final appauvri en énergie PCS. Elle rejoue le plan après une modification avant de comparer les nouveaux résultats. Elle peut transmettre les références de calcul et retrouver les résultats de la file depuis le dossier exporté. [Recette du plan J/J+1](../testing/transport-plan-c10.md)

Camille examine les sorties directement dans le plan et exporte le dossier avant de changer d’écran. Sa collègue retrouve l’étude dans les archives par le nom du réseau. La carte lui indique la dernière sortie effectivement publiée.

Sur GasLib-40, Camille reçoit le rapport de reprise de 49 h et son empreinte par un canal séparé. Dans **Comparer deux plans sur 49 h**, elle retrouve l’heure répétée, la coupure commune et les contrôles du service pour chaque conduite. Elle compare le stock de clôture et les estimations de combustible. Le motif d’absence du coût accompagne le résultat qu’elle transmet. [Reprise du rapport GasLib-40](../science/validation/planning/plan49.md#relire-le-rapport-dans-gazflow)

Pour la comparaison des deux commandes de la station sur GasLib-40, Camille ouvre le fichier de relecture dans **Archives d’étude**. Elle contrôle la couverture des masses horaires et des débits de fin de pas, puis lit ensemble les plages de combustible et le stock final des deux conduites. Pour vérifier l’origine des valeurs, elle rapproche les empreintes des consignes et des deux journaux avec le lecteur indépendant.

Pour le diagnostic R23, Camille ouvre le profil JSON dans **Archives d’étude**. Elle filtre les tronçons où les hydrates sont possibles, puis ceux qui restent indéterminés. Pour chacun, elle relève le nom de la conduite, les distances, les mesures disponibles et le motif éventuel. Elle conserve le fichier original pour documenter l’étude hors ligne. [Lecture d’un profil R23](../testing/hydrates-e08-profile.md)

Sur la conduite de recette D08, Camille utilise l’état estimé au début de J depuis les observations normalisées D07. Elle vérifie la fraîcheur à la décision et la version des nominations, puis archive sa sélection pour que le validateur ouvre le résultat correspondant. [Recette sur état estimé](../testing/transport-plan-d08.md)

Dans **Carte et révisions → Éditer**, Camille place une dérivation et vérifie les composantes isolées avant de raccorder le nouvel ouvrage. Elle annule une séparation de conduite, vérifie les écarts et enregistre la révision. Elle peut rouvrir le réseau initial depuis un autre navigateur relié au même serveur. Elle vérifie séparément les conditions aux limites de sa simulation.

Camille peut récupérer les tables CSV d’un réseau importé. Elle contrôle les hypothèses du reçu et distingue le débit réel à l’aspiration d’une machine du débit aux conditions normales aux frontières.

Pour une topologie GasLib qui déclare un minimum d’entrée à 0 bar, Camille identifie l’ouvrage et ses nœuds. Elle renseigne une décision d’après la source convenue et conserve la revue avec la topologie. Elle peut reprendre cette revue pour les autres nominations du même réseau.

Sur un serveur protégé, Camille peut préparer un brouillon et examiner ses diagnostics avec le rôle Lecture. Elle retrouve les révisions dans la carte et les archives de résultats dans les dossiers. Les commandes de validation de nomination et d’approbation correspondent au rôle Validation.

Camille utilise l’enveloppe générique pour une préétude. Elle réserve la décision sur les machines et leur combustible aux configurations détaillées documentées.

Sur un réseau avec compression, Camille contrôle dans **Stations sur les pas acceptés** le débit livré et le débit de combustible. Pour une contrainte active entre deux sorties, elle note la configuration, le sujet, l’instant et le nombre de pas en dépassement. Elle vérifie la couverture avant de conclure.

Pour reprendre une journée B14 ou B14-BIS, Camille vérifie le réseau, charge le fichier du banc dans **Journées avec compression** et relève la campagne et son empreinte. Pour un cas B14-BIS, elle vérifie le réglage, les consignes horaires de pression au réseau et la grandeur pilotée à chaque station en service. Elle compare ces commandes aux modes effectivement observés. Elle distingue l’équilibre de départ calculé par le moteur de la convergence à l’échéance et contrôle le dernier stock connu. Si un scénario est refusé, elle relève le motif et conserve son identifiant avec les autres résultats. Sa collègue reçoit le ZIP, le fichier de consignes d’origine et le rapport du banc. Elle rejoue le calcul, fait vérifier la correspondance des entrées dans GazFlow et retrouve le libellé et le motif même sans état publié. Elle peut rouvrir le résultat à son adresse sur le même serveur et joindre de nouveau le fichier de consignes pour retrouver le libellé de la variante. [Guide de reprise B14](../testing/etude-b14.md)

Sur GasLib-11 avec le fichier B14 v1 vérifié, Camille peut activer **Précision renforcée** avant de calculer la variante. Elle note la tolérance relative de 1e-10 avec le libellé et le verdict. Sa collègue retrouve ce réglage en joignant le fichier d’origine après rejeu du ZIP.

Pour la pointe **B14-SERVICE**, Camille relève la vitesse programmée de CS02 dans **Consignes horaires et provenance**. Elle contrôle dans le résultat si le bilan de station atteste le suivi de la consigne sur tous les pas acceptés. Sa collègue retrouve cette consigne après rejeu avec le ZIP et le fichier de campagne correspondant.

Camille sélectionne une marge négative, retrouve le nœud à cet instant sur la carte temporelle puis contrôle la valeur dans la table exportée. Pour une station, elle distingue la trajectoire des points publiés et les butées des autres pas acceptés. Elle remet les deux bilans dans le rapport comparatif.

Dans une journée à changement d’heure, Camille contrôle le fuseau, choisit les deux décalages si une heure est répétée et relit les instants physiques des manœuvres. Elle compare la masse prescrite à la durée réelle du jour et conserve l’origine UTC dans le dossier.

Pour isoler l’effet du profil de soutirage, Camille retient la journée comme référence, la duplique et lisse les transitions. Elle examine les différences de saisie, place le curseur à une heure commune, puis relève le nœud et l’instant du maximum avant réduction. Elle conserve la grille de sortie, vérifie que les deux révisions sont identiques et distingue les marges aux bornes du réseau sur les sorties publiées des marges de la nomination GasLib-11, conservées dans le rapport de recette. Pour faire reproduire ce calcul, elle utilise le dossier d’étude ZIP et conserve le résultat JSON d’origine comme témoin.

Le résultat fournit des éléments pour l’étude comparative. La qualification des conditions contractuelles et des données d’exploitation reste du ressort du gestionnaire. [Règles de qualification des verdicts](../science/model/08-nova.md) · [Démarrage](../quickstart.md)

### Reprendre une surveillance interrompue

Si le support est perdu, Camille demande au responsable de la relève
de [restaurer la copie vérifiée](../testing/reprise49/README.md). Elle
identifie le dernier reçu restauré et les acquittements en attente avant
d’examiner les entrées encore disponibles pour le rejeu.

Camille ouvre les [relevés partiel et final](../testing/surveillance42/README.md)
dans **Transitoire**. Avant de conclure à une nouvelle perte, elle rapproche
les minutes consécutives, le tronçon désigné et les indications de dérive.
Elle contrôle si la proposition était encore valable quand son collègue
l’a reçue. Le nombre d’acquittements en attente renseigne sur la transmission.
Une minute indéterminée ne renseigne pas sur l’absence de perte.

Sur une [relève avec index](../testing/surveillance45/README.md), Camille
vérifie quel point contredit les débits et quelles minutes n’ont pas pu
être contrôlées. Elle distingue une erreur d’index de la perte de données
sur le tronçon. Elle recherche l’origine des mesures avant d’interpréter
deux signaux concordants comme des confirmations indépendantes.

Camille déplie **Voir les interruptions par tronçon**. Elle repère la plus
longue période sans bilan, puis compare ses clôtures UTC à celles de la relève.
Elle distingue un bilan inexploitable, un reçu tardif et un cycle encore sans
reçu. Pour la remise de poste, elle peut joindre le [diagnostic des deux
tronçons](../testing/surveillance46/README.md) au fichier d’origine.

En cas d’[écart persistant des débits](../testing/surveillance47/README.md),
elle rapproche les deux minutes de mesure et les stocks aux trois clôtures.
Elle vérifie si les compteurs partagent une source avant d’ouvrir une enquête.
La mention du tronçon oriente la vérification des instruments.

## 9. Critère de succès (le test Camille)

> « Je charge une nomination transport et je lis le verdict. Si le calcul est non résolu, je le vois sur la carte et dans le panneau. Quand le calcul à pleine charge converge et indique un déficit, je peux consulter la marge du point de livraison, lancer l'étude de capacité, revalider une nomination réduite, puis lancer N-1 et exporter le dossier d'étude. »
>
> **Sans jamais ouvrir un JSON, ni scroller une liste de 582 pressions, ni lire le mot "résidu".**
>
> La **démo réunion** (GasLib-11, jour / pointe) est le parcours court pour une salle. Le parcours ci-dessus décrit l'étude transport, dont le résultat dépend du calcul et du scénario.

## 10. Citation représentative

> « L'outil expose le moteur de calcul, pas mon métier. Je sens un front collé sur un solveur, pas un outil d'ingénieur réseau. Je veux qu'il me dise ce que je dois décider, pas ce que le solveur a calculé. »

---

## Référence

- Audit UX et dialogue persona/designer : transcription de session (juillet 2026)
- Diagnostic NoVa 582 consolidé : [diagnostic historique (Phase VII-bis)](../archive/v1/diagnostics/gaslib-582-compressor-diagnosis.md)

### Lecture d’une étude de nomination v2

Pour une nomination faisable, comparer les colonnes de débit demandé et de débit honoré à chaque frontière, y compris celle à pression imposée. Les soutirages ont un signe négatif en kg/s. Pour une capacité, relever la meilleure fraction vérifiée et la première fraction prouvée impossible. Un résultat de recherche locale sans témoin laisse une incertitude entre les essais. Sur une étude N-1, le mode indique si l’exploitation conserve ses réglages ou peut en chercher de nouveaux. [Définitions et tolérances](../science/model/08-nova.md)
