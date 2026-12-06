# Plan d'action : parité « outil d'étude » avec SIMONE

Date : 6 décembre 2026. Fait suite à [plan-ameliorations-2026-12.md](plan-ameliorations-2026-12.md).

## 1. But et périmètre

Un ingénieur d'un transporteur doit pouvoir refaire dans GazFlow une étude qu'il mène aujourd'hui dans SIMONE : stationnaire et transitoire sur son réseau réel, avec des stations et des régulateurs pilotés par consignes et limites, et une journée d'exploitation décrite par profils et manœuvres.

Hors périmètre de ce plan : le temps réel (estimation d'état sur mesures, prévision glissante, détection de fuite), la dynamique mécanique des machines, l'inertie thermique du sol.

## 2. Règles communes

- Celles d'`AGENTS.md` et de la section 2 du plan de décembre restent en vigueur : Docker seulement, aucun test affaibli, aucune tolérance relâchée, aucune donnée inventée, toute loi modifiée a son test et sa fiche `docs/science`.
- Un lot = un agent, une branche, un périmètre de fichiers. Le test d'acceptation est écrit avant le code.
- Un lot qui devient un problème de recherche s'arrête et rapporte. L'échec documenté vaut mieux qu'un contournement.
- Conception des lois et découpage : session principale. Réalisation : agents Sonnet. Opus seulement pour une loi physique ou numérique délicate, et pour la relecture de fin d'étape.
- La suite complète et la matrice de validation tournent une fois par étape, avant fusion sur `main`.

## 3. Étapes

### Étape 1 — Échelle : rendre GasLib-4197 calculable

**1A. Gaz décrit par grandeurs globales (Sonnet).**
Les 11 sources de GasLib-4197 publient masse volumique normale, pouvoir calorifique, masse molaire, pression et température pseudo-critiques et coefficients de chaleur massique, mais aucune composition. Le suivi de qualité doit pouvoir transporter ces grandeurs.
- Loi de mélange à un nœud : pondération par les débits molaires entrants (`ṅ = ṁ / M`) pour `M`, `p_pc`, `T_pc` (règle de Kay), le pouvoir calorifique molaire, les coefficients de chaleur massique molaire et la masse volumique normale.
- Démarche conseillée : représenter chaque source comme un pseudo-constituant du transport existant, plutôt qu'écrire un second transport.
- Équation d'état : la forme pseudo-critique existante (Papay), alimentée par les grandeurs du mélange local.
- Acceptation : (a) mélange de deux sources de masses molaires différentes, grandeurs du mélange exactes à 1e-12 en relatif ; (b) un soutirage en volume normal est converti avec la masse volumique normale du mélange local ; (c) bilan de masse et d'énergie fermé sur un réseau en Y ; (d) import de GasLib-4197 sans l'erreur « requires a composition » ; (e) tentative de stationnaire de bout en bout sur une nomination publiée, avec une pression de référence déclarée comme hypothèse d'étude. Si (e) ne converge pas, publier le diagnostic, sans rien relâcher.

**1B. Régulateur à perte fixe robuste à débit nul (Opus).**
Deux défauts documentés dans `docs/science/limitations.md` : Newton stagne sur un échelon de débit de 0 à 2 kg/s en transitoire, et le stationnaire ne converge pas quand l'écart de pression est à moins d'environ 100 Pa de la perte totale.
- Pistes admises : largeur de régularisation exprimée en débit, déclarée et documentée ; continuation sur cette largeur ; traitement de la saturation par un mode discret explicite. Pas de lissage entre modes.
- Acceptation : les deux cas ci-dessus convergent ; le test à 1 Pa près de la chute totale reste vert sans modification ; l'erreur introduite par la régularisation est bornée et publiée dans la fiche.

**1C. Initialisation du stationnaire à grande échelle (Sonnet, après 1A et 1B).**
Seulement si 1A (e) échoue pour une raison d'initialisation : continuation en charge (débits nominés de 0 à 100 %) avec reprise du point précédent. Acceptation : GasLib-582 et GasLib-4197 convergent depuis l'initialisation par défaut sur les cas où le problème est bien posé.

### Étape 2 — Transitoire d'exploitation

**2A. Pas fixe et résultats à la demande (Sonnet).**
- Vérifier d'abord ce qui existe : la documentation mentionne déjà un TR-BDF2 non adaptatif.
- Mode d'exploitation : pas imposé, deux étages par pas, réduction du pas uniquement sur échec de Newton puis retour au pas imposé. Le mode adaptatif par doublement reste la référence.
- Résultats et bilans calculés sur la grille de sortie demandée seulement.
- Acceptation : écart au mode adaptatif publié sur les cas de `transient_reference` (pression et débit, norme max) ; résultats identiques aux instants de sortie avec et sans calcul à la demande ; temps du banc D14 mesuré avant et après et rapporté, sans assertion sur le temps.

**2B. Reprise après discontinuité (Sonnet, après 2A).**
Après un événement déclaré, pas d'Euler implicite de taille croissante puis retour à TR-BDF2. Acceptation : sur une fermeture instantanée de vanne, le dépassement du plateau passe sous la tolérance du test de caractérisation existant ; le nombre de pas n'augmente pas de plus de 5 %.

**2C. Journée complète à grande échelle (Sonnet, après 1 et 2A).**
24 h sur GasLib-582 puis GasLib-4197 avec un profil de soutirage déclaré. Acceptation : intégration sans arrêt, bilans de masse fermés à la tolérance existante, temps rapporté.

### Étape 3 — Organes pilotés

Conception en session principale avant tout lot : une fiche `docs/science/model` qui fixe la logique de modes.
- Chaque organe pilotable porte une consigne (pression aval, pression amont ou débit) et des limites (pression amont minimale, pression aval maximale, débit maximal, puissance et vitesse pour une station).
- Le mode actif est celui dont la contrainte est la plus restrictive ; le changement de mode est discret, avec hystérésis, hors de Newton, sur le modèle de la fermeture de station déjà en place (`steady/station_modes.rs`).
- Station : enveloppe (pompage, étouffement, puissance, vitesse), recyclage quasi stationnaire quand le point passe sous la ligne de pompage, marche et arrêt par rampe de durée déclarée, gaz combustible.

Lots Sonnet : 3A modes en stationnaire, 3B modes en transitoire, 3C recyclage, 3D rampes de marche et d'arrêt. Acceptation commune : cas d'école à solution analytique où l'organe passe seul de la consigne de débit à la limite de pression, puis revient.

### Étape 4 — Scénarios

- 4A. Profils temporels sur toute grandeur imposée (existant à inventorier d'abord).
- 4B. Événements conditionnels : condition sur une grandeur calculée, action sur un organe, délai, hystérésis ; détection à l'intérieur du pas par réduction du pas.
- Acceptation : une journée type avec trois manœuvres dont une conditionnelle, rejouée de bout en bout ; l'instant de déclenchement est reproductible à la tolérance du pas.

### Étape 5 — Données et preuve

- 5A. Format d'import neutre (tables de nœuds, conduites, organes, consignes), documenté, avec un exemple.
- 5B. Protocole de comparaison à SIMONE sur un sous-réseau réel : grandeurs comparées, tolérances, forme du rapport. Dépend d'un cas fourni par un exploitant ; la demande est à engager tôt.

### Étape 6 — Avance : choix automatique des configurations

Décision d'architecture préalable sur le premier étage en optimisation mixte (voir plan de décembre, A6). Acceptation : un point vérifié par le rejeu sur une nomination publiée de GasLib-582.

## 4. Ordre et parallélisme

1. En parallèle : 1A, 1B, 2A (fichiers disjoints).
2. Puis 1C si nécessaire, 2B, 2C.
3. Relecture Opus de l'étape, suite complète, fusion.
4. Étape 3 après sa fiche de conception ; étape 4 ensuite ; 5A peut avancer dès l'étape 3 ; l'étape 6 est indépendante.

## 5. État

| Lot | État |
|---|---|
| 1A, 1B, 2A | lancés le 6 décembre 2026 |
| autres | à faire |
