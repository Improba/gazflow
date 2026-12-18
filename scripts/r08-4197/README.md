# R08 · Réguler un départ de GasLib-4197

Pour recalculer la série A à G sans les journaux historiques, suivre le [rejeu indépendant sans sonde](reproduce.md). Les commandes archivées et leurs lecteurs restent inchangés.

L'expérience compare les deux initialisations stationnaires de C05 sur `hot_2476`. L'état A reprend le réglage tout ouvert. L'état B ajoute uniquement une consigne de pression aval au régulateur `controlValve_116`. Chaque état recharge le réseau sans démarrage à chaud. Le modèle garde le gaz global, la loi de Papay, le maillage de 2 km, les 32 injections hors sources, la référence imposée à `source_11` et les nominations de C05. Aucune intégration temporelle.

## Pourquoi ce départ

Dans le XML, la sortie au plafond le plus bas appartient à un ensemble de quatre nœuds alimenté exclusivement par cet appareil. Le seul débit nominé aval est le soutirage de `sink_926`, 102,770033711 m³ normaux/h. Son intervalle de 131 325 à 152 325 Pa absolus conduit à essayer le milieu, 141 825 Pa, comme consigne à la bride aval. La pression de la sortie reste à mesurer. La commande B est une hypothèse destinée au banc.

Dans le sens direct, les deux pertes fixes de 100 000 Pa restent appliquées. La pression de bride amont doit atteindre au moins 341 825 Pa pour tenir la consigne B. Une marge strictement positive est requise pour identifier la régulation active. Le différentiel interne est la pression amont moins la pression aval moins 200 000 Pa. Il doit rester entre 0 et 12 000 000 Pa. Les bornes des brides sont traitées séparément. La limite amont vaut 151 325 Pa au minimum et celle d'aval 1 101 325 Pa au maximum. Un mode hors limites techniques sur A est conservé dans le relevé.

## Exécution

Fournir au conteneur le corpus GasLib-4197 dans `back/dat`. Depuis la racine du dépôt, définir `DAT` sur ce même corpus côté hôte et `OUT` sur un répertoire existant hors dépôt.

```sh
python3 -B scripts/r08-4197/test_read.py
python3 -B scripts/r08-4197/test_corpus.py "$DAT"
python3 -B scripts/r08-4197/test_islands.py "$DAT"
docker compose run --rm --no-deps -T back cargo test --locked --release \
  -p gazflow-io --test r08_4197 -- --ignored --test-threads=1 --nocapture \
  > "$OUT/r08.log" 2>&1
python3 -B scripts/r08-4197/read.py "$DAT" "$OUT/r08.log" > "$OUT/r08.json"
```

Les deux tests Rust doivent avoir produit leurs enregistrements. Un refus explicite du solveur est une observation valide et son diagnostic est conservé. Une erreur de compilation, une panique ou une paire tronquée invalident la preuve. Le lecteur rend 0 pour un effet local établi, 2 pour une absence de preuve ou un refus du solveur, 1 pour un journal illisible ou incohérent. Conserver journal et rapport quel que soit le résultat. Les sorties de calcul détaillées restent hors dépôt.

## Critères fixés avant essai

- Vérifier les trois empreintes XML et la concordance du réseau, du gaz et de la commande de départ. Le test Rust construit B en ne changeant que la consigne.
- Contrôler les 4 197 pressions et injections, les 4 466 débits orientés, les densités normales des 1 009 sorties et les frontières intérieures des 4 292 cellules des 3 537 conduites. Les pressions de nœud et de conduite sont contrôlées sans tolérance sur les limites publiées.
- Recalculer les bilans nodaux et le bilan total par somme compensée. Leur valeur absolue et l'écart de chaque injection à la nomination, référence comprise, doivent rester sous 10⁻¹² fois le débit massique injecté. La vérification convertit les volumes par les densités locales calculées du gaz et les densités normales publiées aux sources. La sortie du départ est aussi comparée en volume avec une erreur relative maximale de 10⁻¹². Les normes publiées restent soumises aux seuils d'origine.
- Accepter un effet local si A laisse la sortie hors limites avec débit direct et sans détente supplémentaire, et si B régule effectivement en sens direct avec toutes les marges locales non négatives. Vérifier les deux pressions de commande et la perte d'ouverture de A à 1 Pa près, indépendamment des contrôles stricts de limites. Lire les marges de débit en milliers de m³ normaux/h sur la branche à alimentation unique.
- Comparer les violations nodales et de conduite apparues ou résolues dans le reste du réseau. Le succès local n'établit jamais la faisabilité globale. Les autres appareils, la tenue temporelle et la disponibilité d'un réglage réel restent à étudier. Une non-convergence ne prouve aucune impossibilité physique.

Source des données [GasLib](https://gaslib.zib.de/data.html), projet BMWi 0328006, © 2013 FAU Erlangen-Nuremberg, HU Berlin, LU Hannover, TU Darmstadt, University Duisburg-Essen, WIAS Berlin, Zuse Institute Berlin. [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/). Pfetsch et al. (2012), *Validation of Nominations in Gas Network Optimization: Models, Methods, and Solutions*, ZIB-Report 12-41.

## Rejeu après le refus du premier banc

Le journal d'empreinte `a6fcd1812c464ecad56e613fb9cc617e6f8acca79099ae682729e339d92e1115` conserve deux échecs de l'assertion de la ligne 154 après convergence. Le test exigeait à tort que toutes les zones gardent une référence absolue physique une fois les régulateurs sur leur branche active. Ce premier journal ne fournit ni localisation ni valeur des ancrages. Le protocole `r08-islands/v1` conserve les empreintes des commandes A et B, du gaz et du réseau de cette première tentative. Il publie les modes et toutes les références numériques avant de contrôler leur pression.

Le [lecteur indépendant](islands.py) repart de la topologie XML et de la nomination. Il coupe les 103 régulateurs en service sans dérivation et conserve les 17 dérivations. Les stations arrêtées possèdent déjà un chemin externe sans perte. On obtient 39 composantes. Huit n'ont ni référence imposée ni injection ou retrait non nul. Ces huit arbres regroupent 36 nœuds, à l'écart de la référence et de la branche étudiée. Leurs 13 frontières sont exclusivement des régulateurs sans consigne. Aucune injection non nulle n'y est admise.

| Représentant XML | Nœuds | Régulateurs entrants | Régulateurs sortants |
| --- | ---: | --- | --- |
| innode_1256 | 7 | 59 | aucun |
| innode_1492 | 3 | aucun | 69 |
| innode_2274 | 9 | 110 | 100 |
| innode_2823 | 8 | 18 | aucun |
| innode_3133 | 2 | aucun | 40, 78 |
| innode_3139 | 2 | 83 | 81 |
| innode_3204 | 1 | 117 | aucun |
| innode_978 | 4 | 36, 37, 38 | aucun |

Les régulateurs en service interdisent le débit inverse. La conservation impose donc un transfert nul sur six coupures à sens unique. Les deux autres composantes peuvent être traversées. Le lecteur exige alors un débit positif aux deux frontières et interdit tout ancrage. Dans les autres cas, tous les débits de frontière et de l'arbre intérieur doivent être nuls à la tolérance de continuité du solveur, 10⁻¹² fois son échelle de débit. Cette échelle est reconstruite par regroupement des liaisons sans perte et agrégation des injections imposées, référence exclue.

Un débit nul ne suffit pas à décider de l'ancrage. Pour chaque frontière, le lecteur calcule la marge de fermeture D, pression aval moins pression amont augmentée des deux pertes fixes. Dans la [loi de projection](../../back/crates/gazflow-core/src/elements/complementarity.rs), le lien de pression disparaît sur la borne basse seulement lorsque le débit normalisé moins D / 10 101 325 est strictement négatif. L'égalité conserve le lien. Le [contrôle de Newton](../../back/crates/gazflow-core/src/steady/newton.rs) n'a donc besoin d'un niveau de référence libre que lorsque tous les liens sont coupés et qu'aucune masse n'est transférée. Le représentant de chacun de ces arbres est le premier identifiant dans l'ordre lexicographique. Le lecteur exige l'égalité des ensembles attendus et publiés pour chaque état, ainsi qu'une pression d'ancrage positive, finie et cohérente à 1 Pa près.

Les sorties détaillent les huit zones, y compris les débits et marges des coupures et les valeurs des références numériques. Une différence de l'ensemble des ancrages entre A et B est signalée. Leurs pressions sont conventionnelles et restent dans le décompte global des violations. Les exigences de bilan, de service et de marges du départ étudié restent inchangées.

Le [protocole groupé C](group.md) utilise le journal A/B archivé et une cible Rust distincte pour éprouver trois autres départs simultanément.
