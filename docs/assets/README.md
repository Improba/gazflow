# Origine des illustrations

Le [suivi sur sept jours](stock-semaine.svg) est généré par [science_figures.py](../../scripts/science_figures.py) à partir des journées de la [répétition](../science/validation/transient/b13/pointes/campagne/stock/cycle7.json) et du [pilotage](../science/validation/transient/b13/pointes/campagne/stock/pilotage/pilotage.json). La grille adaptative est plafonnée à 1 800 s pour les deux courbes.

[Accueil](../../README.md) · [Démarrage](../quickstart.md) · [Dossier scientifique](../science/README.md)

Le [graphique de prévision](prevision-index.svg) utilise les [84 heures de pannes simulées](../testing/prevoir45.md).
Le [générateur](../../scripts/forecast-d03/prevoir45/bilan.py) contrôle les nombres de cibles.

## Captures de GazFlow

La [capture du tube](tube-azote.png) montre les quatre voies accessibles
dans le [parcours Chromium](../../scripts/test-tube-browser.cjs) à 310,60 ms.
Les pressions proviennent de la solution idéale. La ligne Acier reprend
les [baisses précalculées](../science/validation/transient/e06/tube49/paroi/README.md)
avec frottement et échange thermique. Les baisses mesurées proviennent de
[l’essai 11 de Munkejord et al.](../science/validation/transient/e06/tube49/mesures/README.md)
sous CC BY 4.0.

La [comparaison de cuve](decharge-comparaison.png) montre les deux
hypothèses thermiques de [l’exemple air](../science/validation/transient/e06/cuve/etude/air.json)
à 21 s. La [ligne de surveillance](ecart-comptage.png) provient de la
cinquième clôture de [0-late-registers](../testing/surveillance47/README.md).
La [fiche locale](exercice-rupture.png) illustre la géométrie seule sur GasLib-11.
Le [parcours Chromium](../../scripts/test-vessel-browser.cjs) lit la fiche
d’exercice, contrôle les deux exports de cuve et affiche le reçu local.

La [disponibilité des bilans](disponibilite-bilans.png) montre les clôtures
sans bilan après amorçage dans `0-late-registers.result.json`. Le parcours
[Chromium](../../scripts/test-passation40-browser.cjs) vérifie séparément les
quatre fenêtres du [banc d’index](../testing/surveillance46/README.md).

[Contrôle des index](index-compteurs.png) · Fichier `0-multiple-registers.result.json`
après reprise du [journal de comptage](../testing/surveillance45/README.md).
La capture du scénario fictif provient du test Chromium du parcours de relève.

[Relève sur deux tronçons](surveillance.png) · Vue locale de `backup-out.json`
après reprise des [trente minutes synthétiques](../testing/surveillance42/README.md).
La date du 2 janvier 1970 correspond au départ fictif du scénario après
une journée d’historique. La capture est issue du [contrôle dans Chromium](../../scripts/test-passation40-browser.cjs).

[La semaine ajustée](stock-168h.png) montre les sept tranches lues dans Chromium à partir du fichier complet de 1 092 pas.

[Stock sur 48 h](stock-48h.png) est une capture Chromium du [contrôle de reprise](../testing/passation40/rejeu.md),
sur la sortie CLI du rejeu continu de GasLib-135. Le premier écart de pression
est indisponible faute de champ nodal publié à l’instant initial.

Les captures GasLib-11 proviennent de la [recette Chromium en français](../../scripts/test-calculation-browser.cjs) du 21 décembre 2026 à 1 440 × 960 pixels. La seconde isole le panneau du verdict, sur toute sa hauteur. La capture GasLib-40 date du 20 décembre 2026, sur la [révision fb7224f](https://github.com/Improba/gazflow/commit/fb7224f746c7a8897af318920b8d4b5046235a4c).
L’interface utilise le serveur local et les résultats de ses calculs.
Les scénarios sont des études de démonstration. Les valeurs affichées
ne sont pas des mesures d’exploitation.

| Capture | Comment la retrouver | Ce qu’il faut lire |
|---|---|---|
| [Formulaire GasLib-11](nomination-gaslib11.png) | [Étude de réseau](../quickstart.md#4-valider-une-nomination), **Charger le jour**, déplier **Calcul en ligne de commande** | Gaz G20, coefficient 1 et paramètres à télécharger |
| [Marges en pointe](marges-nomination.png) | **Charger la pointe** et **Vérifier la nomination** | La contrainte de nomination à `exit01`, les limites réseau et les six débits |
| [Pression sur GasLib-40](pression-gaslib40.png) | [Journées avec compression](../science/validation/transient/b14/interface.md), fichier B14 de la première campagne, **Nominal**, calcul, puis panneau **Analyse des résultats** sur `sink_12` | Le creux de la pression absolue et les 288 pas acceptés |

La capture GasLib-40 nécessite les équipements et le fichier de campagne
correspondant à la révision du réseau. L’empreinte est publiée dans
[le protocole de rejeu](../science/validation/transient/b14/interface.md).
Le calcul utilise la [correction du contrôle initial](../science/validation/transient/b14/equilibre-initial.md#contrôle-des-journées-originales-après-correction).
Les identifiants d’exécution changent au rejeu. Les captures sont à reprendre
si le parcours ou les résultats évoluent.

Réseaux et données de départ issus de [GasLib](https://gaslib.zib.de/),
sous licence [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/).
© 2013 FAU Erlangen-Nuremberg, HU Berlin, LU Hannover, TU Darmstadt,
University Duisburg-Essen, WIAS Berlin, Zuse Institute Berlin.
Schmidt et al., [Data 2(4), 40 (2017)](https://doi.org/10.3390/data2040040).
GazFlow produit le schéma, les scénarios d’étude et les résultats affichés.

## Graphiques produits à partir des rapports

- [Écarts de débit entre pas imposés](raffinement-debit.svg) reprend les maxima
  des débits signés sur deux grilles de lecture du [raffinement B13](../science/validation/transient/b13/pointes/raffinement.md).
  Chaque écart absolu en kg/s est multiplié par mille pour l’afficher en g/s.
- [Détente sans frottement](detente-sonique.svg) montre trois démarrages du
  même calcul en azote sur [2 048 cellules](../science/validation/transient/e06/detente/amorcage/raffinement-heos.json).
  Chaque groupe a son échelle depuis zéro. Les maxima de pression sont
  ceux des écarts absolus sur les états acceptés. Les temps portent sur
  les dix passages communs à 2 bar. [Interprétation](../science/validation/transient/e06/detente/amorcage/raffinement-heos.md).
- [Deux décharges de cuve](decharge-cuves.svg) joint les calculs aux dates
  des [symboles numérisés](../science/validation/transient/e06/cuve/points.json)
  de Dutton et Coverdill. Les [hypothèses et résultats](../science/validation/transient/e06/cuve/README.md)
  distinguent l’erreur de lecture des écarts de modèle.
- [Mesures masquées](mesures-masquees.svg) compare les champs `common_mae`
  et `previous_snapshot_mae` du [rapport à deux boucles](../science/validation/series/d02-dynamic/coupled-result.json).
  Chaque grandeur a sa propre échelle, de zéro à l’erreur du maintien.
- [Durée sur GasLib-135](temps-gaslib135.svg) utilise le champ `simulate_ms`
  des [42 mesures](../science/validation/benchmarks/d14-full-networks/reemploi.json).
  La paire zéro sert de chauffe. Sur chaque série de vingt temps triés, la
  médiane est la moyenne des rangs 10 et 11 et le 95ᵉ centile est le rang 19.
  [Paramètres, versions et mesures du processus](../science/validation/benchmarks/d14-full-networks/reemploi.md).
- [Triangle](triangle-simone.svg) reprend `within_reading` des
  [écarts calculés](../science/validation/transient/osiadacz_triangle/comparison.json)
  pour Colebrook-White, une maille par conduite et 180 s par pas.
  La figure représente les décomptes de la [comparaison avec les tracés publiés par Pambour et al.](../science/validation/transient/osiadacz_triangle/protocol.md).

[Stock entre deux relevés horaires](stock-horaire.svg). Les 49 valeurs de la simulation
à pas de 75 s sont celles de la [pointe de 1 %](../science/validation/transient/b13/pointes/README.md).
La référence du graphique est la masse de gaz à 22 h.

Le [générateur SVG](../../scripts/science_figures.py) est appelé par le
[contrôle documentaire](../science/validation/coherence.md). Celui-ci
compare les graphiques aux rapports locaux sans relancer les simulations.
