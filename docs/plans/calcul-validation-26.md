# GazFlow, six chantiers de calcul et de validation

Plan du 26 décembre 2026 établi sur `26714570`. La comparaison porte sur des études publiques, des calculs de référence indépendants et des cas construits. Les anciennes performances ne qualifient pas les lois actuelles. Ce programme complète [les lots existants](plan-implementation-simone.md). Il ne modifie pas les seuils déjà publiés.

## Ordre et responsabilités

1. Figer les cas témoins, leurs sources, les options et les sorties attendues avant de choisir une variante. Identifier les dossiers antérieurs par leurs conventions de stockage et de couplage.
2. En parallèle, isoler le traitement des événements (S1), préparer les entrées de grande échelle (S2), instrumenter le calcul (S3), construire les couches thermiques (S4), préparer le raffinement (S5) et écrire le contrôle des décisions (S6). Une personne par fichier. Les tests de référence et le suivi des calculs sont distincts du choix des modèles.
3. Vérifier les modules séparément, puis leurs interactions. S2 compare le moteur courant aux références antérieures. S5 fournit à S6 les écarts de discrétisation. S1 fournit les instants ou intervalles non résolus. S4 doit être qualifié séparément avant tout changement du modèle courant. S3 conserve une voie de référence.
4. Relire le diff, vérifier documentation, contrats et reproductibilité. Intégrer seulement les fonctions validées dans leur domaine. Garder les expériences non concluantes identifiées comme telles, avec procédure de reprise et cause de refus.

## S1. Discontinuités et changements de régime

- Reproduire le défaut sur un saut de débit au départ et le distinguer d’un saut déclaré en cours de calcul. Comparer à l’intégrale exacte d’un débit constant par morceaux. Pour 2 kg/s pendant 120 s, exiger 240 kg de matière entrante dans le modèle à frontière imposée, indépendamment du bilan interne du solveur.
- Définir les valeurs à gauche et à droite de la rupture. Ne pas lisser la commande pour faire passer le test. Reconstruire l’historique de l’intégrateur après changement de loi. Contrôler le double comptage après reprise et les débits de signe opposé.
- Traiter les bascules résolubles au plus près de la frontière et borner les autres par l’intervalle réellement calculé. Examiner les planchers de Courant, le redémarrage Euler, le retard, le franchissement et le maintien de la pression d’un tronçon isolé. Conserver les cas C1, C4, C5 et les conduites courtes comme contre-épreuves. Ne promettre aucune localisation plus fine sans témoin.

## S2. Qualification des grands réseaux

- Partir des deux nominations publiques 1590 et 2476 de GasLib-4197, commandes et révisions décrites dans [composition56](../science/validation/transient/c05/composition56/README.md). Vérifier que les fichiers et l’amorce correspondent aux commandes. Garder le scénario brut et les limites modifiées distincts.
- À service, commande, maillage et couplage identiques, faire varier séparément stockage isotherme et relaxation, puis pas maximal. Commencer à 300 s, comparer à 150 s puis à 75 et 37,5 s lorsque la durée et les capacités de transport le permettent. Séparer bilans de conservation, variation du stock réel, stock ramené à température commune si disponible, pression, extrema, événements, nombre de pas et parcelles.
- Exiger l’échéance 86 400 s, des contrôles non vides et les seuils du banc de référence. Une seule paire isole une sensibilité au modèle. La convergence nécessite au moins trois grilles et les nœuds isolés doivent rester dans le bilan. Consigner empreintes, version, paramètres, durée et mémoire. Un arrêt ne valide pas la journée. Aucune correction de commande pendant la comparaison.

## S3. Newton, TR-BDF2 et coût du calcul

- Mesurer sur le banc D14-135 les assemblages, factorisations, résolutions, rejets, états thermodynamiques, temps et mémoire. Comparer séparément les changements d’algorithme et les optimisations de calcul exactes. Étudier l’actualisation de la tangente par étage et les interpolations répétées. Revenir au calcul complet en cas de perte de convergence ou de contexte modifié.
- Comparer le doublement de pas, référence, et l’estimation embarquée sur régime régulier et raide. Contrôler l’erreur face à une trajectoire raffinée et le traitement des discontinuités. Garder le contre-exemple de l’estimateur brut et la protection des fronts. L’estimateur local ne borne pas l’erreur globale.
- Rejouer les cas de référence sans changer cibles, sorties ou précision. Viser une journée en moins de 5 s à deux fils, puis 2 s. Les décisions de performance demandent 20 paires alternées après chauffe sur hôte dédié, médiane, p95 et mémoire. Les temps d’un poste partagé restent exploratoires. Mesurer l’intérêt du SIMD après profilage et préférer le partage du préfixe pour les campagnes. Pas de GPU sans mise en évidence d’un noyau dominant et d’un gain transferts compris.

## S4. Thermique radiale et confrontation expérimentale

- Conserver le modèle historique. Ajouter une résolution radiale optionnelle de la paroi, du revêtement et du sol par volumes finis cylindriques, avec capacités, résistances de contact et conditions au loin explicites. Exiger conservation, état uniforme, sens des flux, résistance stationnaire exacte et reprise cohérente. Évaluer une discrétisation réduite face à une référence fine.
- Comparer après échelon à 1 h, 1 j, 7 j et 30 j. Faire varier le maillage et le pas indépendamment. Documenter les hypothèses, notamment l’absence d’humidité ou de stratification. Contrôler l’effet de l’incertitude sur les échanges.
- Rechercher des mesures ouvertes avec géométrie, conditions initiales et chronologie connues. Consigner les licences et séparer réglage et validation par essai entier. Faute de mesures adaptées, publier la comparaison analytique et numérique et laisser ouverte la qualification expérimentale. Un essai en cuve ne valide pas le sol.

## S5. Adaptation de l’espace et du temps

- Distinguer le plancher de stabilité du critère de précision. Détecter pression, gradient de composition, front et manœuvre. Raffiner localement dans un budget borné en vérifiant la faisabilité temporelle. Préserver les dates imposées et la topologie métier.
- Comparer à un maillage uniforme plus fin à temps communs. Vérifier conservation de masse, origine des lots et énergie en cas de remappage. Si l’état ne peut pas être transféré de manière conservative, recalculer depuis les conditions initiales. Conserver les états de référence et refuser le mélange d’historiques de maillages incompatibles.
- Tester au repos, sur une rampe, un front et une conduite courte. Rapporter l’indicateur, le budget épuisé ou le motif d’arrêt. Un raffinement spatial sans nouvelle estimation du pas ne valide pas une manœuvre rapide.

## S6. Incertitudes et fiabilité de la décision

- Construire une commande hors ligne reproductible, documentée, à partir de résultats de calcul et de scénarios de sensibilité. Distinguer erreur de discrétisation observée, variabilité des paramètres, alternatives de modèle, précision des mesures et lacunes de couverture. Comparer unités, réseau, horizon et calendrier. Conserver les cas non convergés.
- Améliorer la décision en comparant chaque marge à une enveloppe conservatrice. Distinguer satisfaction sur tous les cas testés, dépassement systématique, décision incertaine et couverture insuffisante. Une pression minimale de 42,31 bar pour 42 bar requis, avec 0,04 bar numériques et 0,35 bar paramétriques, ne suffit pas à confirmer la marge. Ne pas annoncer d’intervalle de confiance sans loi et calibration.
- Tester le changement d’unité, le signe, les limites basses et hautes, les dates absentes, les doublons, les scénarios refusés et la convergence non monotone. Donner une démonstration reproductible avec données publiques ou construites, une sortie lisible par machine et les cas qui déterminent les extrêmes.

## Vérification et livraison

Le [budget CPU](../testing/cpu-budget.md) est partagé par toutes les campagnes. Sur le poste de référence, deux parts de deux processeurs au maximum, tests Rust séquentiels, bibliothèques natives à un fil, Docker pour les compilations. Les mesures de vitesse décisives sont isolées. La saturation initiale du disque a conduit à nettoyer les produits de compilation débogage régénérables des volumes inactifs et les copies de travail temporaires. Conserver les entrées, les traces originales et les preuves de validation. Ne pas versionner le corpus.

Pour chaque lot, conserver un test négatif, le témoin positif, les limites observées, les commandes et les résultats. Vérifier les tests Rust ciblés, les contrôles Python, la cohérence des renvois scientifiques et Clippy. Comparer avant intégration les options par défaut, le rejeu des études historiques et les refus. Une décision sur un usage ne vaut que pour les conditions testées.

## Exécution et décisions du 26 décembre

Le moteur de départ est `26714570`. Les mesures appariées proviennent de `24633380`. La revue croisée a conduit à `9293b12c` pour la composition au départ et l'historique de Newton, puis à `8bc25bb1` pour l'audit hors ligne. Les fiches ci-dessous donnent les commandes de reproduction et les jeux de données. Le doublement de pas, le stockage par relaxation et le maillage des études existantes restent les réglages de référence.

| Lot | Résultat et preuve | Limite et suite à donner |
|---|---|---|
| [S1](../science/model/ruptures57.md) | La consigne de 2 kg/s pendant 120 s ajoute les 240 kg attendus. La vérification à deux demi-pas après reprise débloque la fermeture B13. | La [sentinelle C4](../science/validation/transient/b13/README.md#contrôle-des-bascules-le-26-décembre-2026) dépasse quatre rejets dans deux configurations. Sur C10, le cumul à la tolérance de continuité de 10⁻¹² dépasse le critère complémentaire de 10⁻⁷ kg. Garder ces deux contrôles. |
| [S2](../science/validation/transient/c05/relaxation57/README.md) | 16 journées sur chaque moteur, aux mêmes départs. Le pire défaut de bilan du moteur corrigé atteint 2,067 × 10⁻⁸ kg. La 2476 isotherme passe les deux tests de décroissance. | Trois séries restent non monotones tous nœuds inclus. Les cibles de restitution à 1 kg et de durée à 300 s ne sont pas atteintes. Examiner les instants de fermeture et l'écart de pression à 19 h sur la 1590 avant tout recalage des commandes. |
| [S3](../science/model/newton57.md) | Correction du cache de densité. Sur 20 paires par estimateur après chauffe, la prédiction réduit la durée médiane des rapports appariés de 12,92 % et 13,47 % à échantillons identiques. | Option expérimentale. La meilleure médiane vaut 6,232 s, au-dessus des cibles de 5 et 2 s. Répliquer sur machine isolée et sur d'autres régimes avant de modifier Newton par défaut. |
| [S4](../science/validation/transient/radial57/README.md) | Module Rust autonome. L’erreur maximale normalisée de l’échelon passe de 0,370 % à 0,033 % entre 18 et 144 cellules. Sur [Leeds](../science/validation/transient/radial57/leeds.md), l’écart absolu moyen est de 0,058 K pour 756 observations. | Eau en laboratoire. Résoudre le front, qualifier le flux au bord externe et la conservation couplée gaz-paroi avant raccordement au réseau. |
| [S5](../science/model/adaptation57.md) | Raffinement local borné et nouveau calcul depuis le permanent. Sur la rampe, l'erreur de débit passe de 0,781 à 0,795 kg/s en affinant seulement l'espace puis à 0,544 kg/s en divisant aussi le pas par deux. | Pas de transfert d'état en cours de calcul. Maintenir le refus des grilles temporellement infaisables et examiner la largeur du front résiduelle. |
| [S6](../science/validation/planning/fiabilite57/README.md) | L'audit hors ligne termine les 30 calculs GasLib-11. Les trois séries isothermes non monotones rendent la réponse globale insuffisante. | La marge entre 12,23 et 14,50 kPa ne vaut que pour la relaxation aux paramètres étudiés. Étendre les grilles ou les cas de mesure avant une décision plus large. |

Les essais de réseau utilisent des géométries et des nominations publiques avec des sollicitations construites. Il manque encore une trajectoire indépendante de réseau gaz instrumenté réunissant géométrie, pressions, débits, températures et commandes synchronisées. Aucune conclusion de parité industrielle ou de performance relative à SIMONE ne découle de ces essais.

Le [contrôle d'architecture](../../back/crates/gazflow-core/tests/architecture.rs) a détecté une lecture d'environnement dans l'expérience S3. Le banc de mesure choisit désormais la politique et la transmet explicitement à chaque étude. Le noyau reste indépendant du processus appelant. La vérification inclut l'isolation de deux caches, les deux tests d'architecture et la reproduction des quatre empreintes et comptes de calcul D14.

L'essai de [livraison C11](../science/validation/planning/c11-service.md) a mis en évidence une attente devenue obsolète après S1. Les deux clients reçoivent désormais chacun les 60 kg prévus par minute. Les déficits opposés de 35,355 g sont conservés comme contre-exemple indépendant pour le registre de livraison.
