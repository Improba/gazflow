# B07 · Réservoir agrégé et temps de tenue

Le module Rust public `gazflow_core::reservoir` simule le stock d'un réservoir indépendant, à volume fixe, rempli d'un seul gaz idéal parfaitement mélangé et maintenu à température constante. Il calcule la pression absolue, les quantités transférées, les demandes de débit non satisfaites et le premier instant auquel une limite est atteinte. L'appelant fournit des demandes successives à débit constant. Une coupure puis une reprise s'expriment par des changements de demande entre phases. Un [banc séparé](r05/README.md) étudie le couplage à deux nœuds reliés par une résistance sans volume.

## Loi et limites d'exploitation

Avec le stock `m` en kg, le volume `V` en m³, la température `T` en K et la constante spécifique `R` en J/(kg·K), la pression absolue vaut `p = mRT/V`. Les noeuds d'inventaire de l'enveloppe sont strictement croissants. Le premier et le dernier définissent le domaine d'exploitation. La borne inférieure est positive et représente un stock résiduel. Un seuil de pression peut être saisi comme stock équivalent `pV/(RT)`. Ce modèle idéal ne représente ni l'échange thermique, ni la pression nécessaire à un transfert, ni le comportement d'un gaz réel. [Équation d'état du gaz idéal, NASA Glenn](https://www.nasa.gov/aeronautics/aeronautics-stem/bga/equation-of-state-ideal-gas/)

Les capacités d'injection et de soutirage sont des magnitudes non négatives interpolées linéairement entre noeuds. Chaque débit réalisé est plafonné par la capacité considérée. À la borne minimale, le soutirage est limité au débit d'injection disponible si le stock devrait diminuer. À la borne maximale, l'injection est limitée au soutirage réalisé si le stock devrait augmenter. Le stock reste continu et les transferts bruts vérifient `Δm = m_injecté − m_soutiré`. Les sorties donnent également les masses demandées et non admises à l'injection ou non servies au soutirage par différence avec les transferts réalisés.

Le premier contact compte comme contrainte, y compris si le débit demandé positif égale la capacité et reste entièrement servi. Une demande nulle ne déclenche pas de contrainte de débit. Une borne de stock atteinte est signalée même si le débit net devient nul. Les demandes de la phase qui atteint la limite déterminent les contraintes simultanées rapportées. L'absence de premier contact signifie que le calcul ne l'a pas atteint dans l'horizon fourni.

## Calcul du premier contact

Pour une phase, le modèle coupe chaque segment de l'enveloppe aux intersections entre la capacité et la demande de chaque port. Entre deux valeurs de stock ainsi délimitées, le débit net suit `v(m) = v₀ + b(m−m₀)`. Pour `b = 0`, la durée entre `m₀` et la borne atteignable `m₁` vaut `(m₁−m₀)/v₀`. Sinon, elle vaut `ln(v(m₁)/v₀)/b` lorsque les vitesses ont le même signe. Une vitesse nulle ou opposée à la cible indique un équilibre asymptotique avant cette cible ou à celle-ci. Le calcul n'annonce donc pas de franchissement fondé sur les seuls instants de sortie. L'intégrale des débits bruts utilise la moyenne analytique du stock sur chaque segment de la trajectoire.

Le résultat donne l'instant calculé et un intervalle à la résolution de restitution demandée, centré sur l'instant calculé et limité à l'horizon. Un contact déjà présent au début d'une phase porte l'instant de cette phase. Le calcul refuse une résolution plus petite que sa capacité de représentation en temps flottant. L'intervalle localise le contact pour les données du modèle. Il ne chiffre pas l'incertitude sur les débits, les capacités et la loi de pression.

## Références et contrôles

Le jeu R05 de Castier, Vechot, Soares et Jawad (version 1, 12 janvier 2020, CC BY 4.0, DOI `10.17632/7vny6sh8j2.1`) décrit des séries de pression et de température dans deux enceintes initialement déséquilibrées, avec de l'air ou de l'hélium. Les deux enceintes et la conduite de liaison sont thermiquement isolées. Les mesures de ce transfert couplé ne servent pas à calibrer l'enveloppe ni à valider la trajectoire du réservoir isotherme. La sélection des références repose sur les métadonnées et le protocole public. Aucune série de cette publication n'est utilisée par les tests. [Jeu Mendeley Data](https://data.mendeley.com/datasets/7vny6sh8j2/1) · [Article associé](https://doi.org/10.1016/j.psep.2019.11.032)

Le témoin R05 part de 18 000 kg avec 2 kg/s injectés et 5 kg/s demandés. Le bilan `18 000 − 3t = 7 200` fixe le premier contact à 3 600 s. Avec `V = 1 000 m³`, `R = 500 J/(kg·K)` et `T = 300 K`, les pressions initiale et minimale attendues valent 2 700 000 et 1 080 000 Pa absolus. À 4 000 s, le résultat de référence donne 8 000 kg injectés, 18 800 kg soutirés, 1 200 kg non servis et 7 200 kg en stock.

Un second cas fixe le premier contact avec la limite de soutirage à 10 000 kg. Au-delà du contact, `dm/dt = 2 − m/2000`. Après `2000 ln(2)` secondes, le stock attendu vaut 7 000 kg. Les autres contrôles couvrent la coupure et la reprise à partir d'un équilibre, le bilan des deux débits quand ils dépendent du stock, la saturation haute et le retour au soutirage, l'approche asymptotique d'une borne et les données hors domaine.

```sh
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core --test reservoir
```

## Utilisation par HTTP

La route `POST /api/v2/studies/reservoir` appelle le même service Rust que le calcul autonome. Elle ne modifie aucun réseau. Le résultat ne crée pas de dossier transitoire et la demande de gaz non servie ne se propage pas à un nœud hydraulique. Les phases commencent à la fin de la précédente. Les quantités intégrées sont propres à chaque phase. La valeur `first_constraint: null` indique l’absence de contact dans l’horizon fourni.

Depuis la racine du dépôt, après avoir démarré le serveur, rejouer le [cas R05](reservoir-r05.json).

```sh
curl -fsS -H 'Content-Type: application/json' \
  --data-binary @docs/science/validation/transient/reservoir-r05.json \
  http://localhost:3001/api/v2/studies/reservoir
```

## Du calcul à la reprise de l’étude

Dans **Étude transitoire**, ouvrir **Autonomie d’un réservoir**, puis
**Charger le témoin R05** et **Calculer la tenue**. Le [contrôle dans
le navigateur](../../../../scripts/test-reservoir-browser.cjs) utilise
l’URL du front local dans `GAZFLOW_FRONT_URL`. En mode protégé, fournir
les jetons éphémères d’édition et de lecture dans
`GAZFLOW_D06_EDITOR_TOKEN` et `GAZFLOW_D06_READER_TOKEN`. Lancer
`node scripts/test-reservoir-browser.cjs` avec Playwright disponible.

Le 18 décembre 2026, le volet sur la copie de travail et le serveur de
`ce23221` ont donné le premier contact à 3 600 s et un défaut de
livraison de 1 200 kg à 4 000 s. L’export des paramètres puis sa
réouverture reproduisent le calcul. Le second scénario équilibré ne
touche aucune limite avant la fin. Un dépassement de capacité numérique
rend 400 et retire l’ancien résultat. Le rôle Lecture ne peut lancer le
calcul, y compris par la route directe qui rend 403. Ce cas ne valide
ni la courbe réelle pression-stock ni le couplage à un réseau.
