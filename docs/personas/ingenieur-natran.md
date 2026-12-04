# Persona — Ingénieure d'études réseau (GRT gaz / Natran)

**Nom** : Camille Reynaud
**Rôle** : Ingénieure d'études réseau, opérateur GRT gaz (transport)
**Date** : septembre 2026 (parcours étude / démo jour–pointe). Le test Camille mild_618 (§9) date de juillet 2026.
**Usage** : ancrer les décisions UX/UI de GazFlow sur un cas d'usage métier réel (validation de nominations — NoVa).

---

## 1. Identité

- **Âge** : 38 ans, 12 ans d'ancienneté dont 8 en étude réseau.
- **Formation** : ingénieure génie énergétique / fluides, spécialisation gaz.
- **Employeur** : un gestionnaire de réseau de transport (GRT) à l'échelle d'un pays — style Natran / GRTgaz / TEGEA. En charge d'une région réseau.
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

## 8. Frustrations actuelles avec GazFlow

### Parcours v2

Camille ouvre **Démo nomination v2** depuis le tableau de bord, choisit la nomination du jour ou de pointe et lance la recherche. Elle peut archiver le rapport avec son estampille et consulter les modes, l’équation active et les marges des stations lorsqu’un rejeu a vérifié la nomination. Dans **Transitoire v2**, elle suit les pas acceptés et récupère la trajectoire effectivement intégrée.

### État produit (septembre 2026)

Le parcours NoVa Camille est livré sur `main`, recentré **étude de tenue pression** :

- **Nav** : deux entrées d'étude (**Tableau de bord**, **Tenue pression**). N-1, calage SCADA, transitoire, Espace d'analyse, import, exports, batch sont sous **Outils**.
- **StudyContextBar** : fil `réseau → nomination → tenue [→ N-1]` et la question d'étude (plus de barre de statut KPI).
- **Tableau de bord** (`/`, titre **Étude**) : CTA **Démo nomination** / charger un réseau, puis carte de verdict. Pas de cartes KPI.
- **Tenue pression** (`/map`) : surface principale. Coloration **écart à la borne contractuelle**, cause compacte, `MapCauseCard` sur un point de livraison sélectionné. Carte vide : on reste sur `/map`.
- **Démo GasLib-11** : **Nomination du jour** (bornes 20–70 barg) et **Nomination de pointe** (68–72 barg sur `exit01`), **mêmes débits**. La démo sélectionne la pointe et lance Valider.
- **Suites après verdict** : `StudyNextSteps` à poids égal (valider l'autre nomination, N-1, dossier d'étude). Le stepper Verdict → Causes → Capacité → Export n'est plus monté.
- **Verdict** explicite (faisable / non faisable / verdict non établi) avec cause actionnable et signature moteur.
- La carte et le panneau de simulation affichent **Calcul non résolu** si le solveur stationnaire ne converge pas ou s'arrête à charge partielle. La carte suspend la coloration des pressions. Un cas N-1 dans l'une de ces situations est marqué **Non résolu**.
- **Nomination** first-class : sélection `.scn`, panneau dédié, import et comparaison.
- **Chaîne unique** carte / Espace d'analyse : `Valider la nomination`, soutirages partagés, réduction capacité, re-validation.
- **Marges pression** contractuelles exposées avec les slips.
- **Capacité par sink** : étude opt-in, réduction par sink ou globale, re-validation **sans perdre la table** (même nomination) ; enregistrer la version réduite ensuite.
- **Enregistrer nomination réduite** : `POST /api/nova/nominations/reduced` (entries mass-balance à débit fixe).
- **N-1** : CTA et page d'analyse exigent que la nomination active soit celle du dernier run validé.
- **Dossier d'étude** exportable (impression / PDF / JSON). C'est un dossier d'étude, pas un agrément.
- **Composition du gaz** dans le panneau de simulation. Les préréglages G20 (méthane pur) et G25 peuvent servir de point de départ pour saisir cinq fractions molaires.

- **Vocabulaire métier** NoVa (nomination, soutirages, réglages équipements, écart de convergence).

### Limites restantes

- **Science GasLib-582** : Newton peut renvoyer `NotSolvedLocal` sur `mild_618` ; IPOPT in-repo (feature `nlp-ipopt`, défaut Docker) cherche alors un point. Ce n'est pas un bug d'interface. `GAZFLOW_NOVA_IPOPT_ESCALATION=off` désactive.
- **Étude capacité** : lit le `.scn` enregistré, pas les soutirages locaux non sauvegardés. Enregistrer la nomination réduite avant de re-étudier ce cas.
- **Pas certifié SIMONE** : outil de simulation comparative, pas un simulateur d'exploitation certifié.
- **Jargon solveur** encore possible sur les écrans périphériques (calage SCADA, transitoire).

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

- Plan d'implémentation associé : `docs/temp/plan-interface-natran-nova.md`
- Audit UX et dialogue persona/designer : transcription de session (juillet 2026)
- Diagnostic NoVa 582 consolidé : `docs/testing/gaslib-582-compressor-diagnosis.md` (synthèse post Phase VII-bis)

### Lecture d’une étude de nomination v2

Pour une nomination faisable, comparer les colonnes de débit demandé et de débit honoré à chaque frontière, y compris celle à pression imposée. Les soutirages ont un signe négatif en kg/s. Pour une capacité, relever la meilleure fraction vérifiée et la première fraction prouvée impossible. Un résultat de recherche locale sans témoin laisse une incertitude entre les essais. Sur une étude N-1, le mode indique si l’exploitation conserve ses réglages ou peut en chercher de nouveaux. [Définitions et tolérances](../science/model/08-nova.md)
