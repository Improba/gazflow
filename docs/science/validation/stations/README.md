# Validation L5c des réseaux GasLib complets

La comparaison de faisabilité V4 conserve toutes les conduites et stations. Les points GasModels simplifiés concernent les pressions absolues, les transferts et les bilans du réseau. Les cartes des machines, la puissance à l’arbre et le combustible relèvent des essais d’enveloppe GazFlow publiés séparément. [Plan du lot L5c](../../../plans/plan-noyau-v2-lots.md#5c--station-et-commande)

## Choix de l’adaptateur

GasModels.jl est épinglé à la version 0.13.4. Son lecteur natif des archives ZIP fixe `directionality=2` et le rapport de compression minimal à 0 pour les stations des fichiers GasLib-40 et 135. Dans WPGasModel, cette combinaison introduit une variable binaire. Sur les deux archives, Ipopt signale `MOI.UnsupportedConstraint{VariableIndex, ZeroOne}` avant le calcul. Les deux exemples MatGas livrés séparément avec GasModels, `gaslib-40-E.m` et `gaslib-135-F.m`, convergent localement avec un point primal faisable. Ils emploient leurs propres débits, constantes de gaz et coefficients de frottement. [Lecteur GasLib](https://github.com/lanl-ansi/GasModels.jl/blob/v0.13.4/src/io/gaslib.jl) · [Contraintes WPGasModel](https://github.com/lanl-ansi/GasModels.jl/blob/v0.13.4/src/form/wp.jl) · [Exemples distribués](https://github.com/lanl-ansi/GasModels.jl/tree/v0.13.4/examples/data/matgas)

L’adaptateur MatGas construit un cas à partir des trois fichiers publics désignés. Il relève leurs empreintes SHA-256, convertit les pressions de nomination en Pa absolus avec 101 325 Pa comme référence déclarée pour le `barg`, puis intersecte les bornes nodales et les bornes de nomination. Les quatre jeux de test ont chacun une altitude uniforme. Pour chaque conversion de débit normal en débit massique, il utilise la masse volumique normale commune explicitement présente à toutes les entrées de l’instance. Les injections des nœuds de pression sont calculées et contrôlées dans l’intervalle publié par le fichier .net. Leur valeur initialement nominée reste disponible dans le cas. [Jeux de test GasLib](https://gaslib.zib.de/testData.html) · [Pfetsch et al., §2.2 et §2.3](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf#page=5)

Les conduites utilisent l’équation isotherme de Weymouth avec gaz idéal, sans terme convectif ni dénivelé. On fixe le produit `Rₛ T` et on calcule le facteur de Darcy pleinement rugueux par `1/[−2 log₁₀(ε/(3,7D))]²`. Le lecteur natif GasModels emploie le logarithme naturel dans son ajustement de frottement et peut prendre une moyenne de plusieurs densités normales. L’adaptation explicite évite ces différences dès la conversion. Un compresseur idéal actif impose un débit positif et un rapport de pression dans l’intervalle dérivé des bornes d’aspiration et de refoulement. Le modèle WP de cette comparaison ne reproduit ni les cartes des machines ni la consommation de carburant. Son fichier exemple représente l’absence de borne de puissance par la sentinelle `1e100`. Les by-pass internes explicitement déclarés peuvent être modélisés en raccords sans perte avec la plage de débit signée publiée. Un contrôle indépendant recalcule en SI les résidus de conduite et de continuité, les bornes de pression et de débit et le sens des stations actives. [Résistance Weymouth dans GasModels](https://github.com/lanl-ansi/GasModels.jl/blob/v0.13.4/src/core/data.jl) · [Test et vérificateur de l’oracle](../../../../back/oracles/gasmodels/)

## Premier écart de modélisation sur le by-pass

Le modèle de référence GasLib associe au by-pass d’un groupe de compression l’égalité des pressions et autorise un débit de signe quelconque dans la plage déclarée. Dans GasLib-135, le cas pandapipes de L4 donne par exemple −23,3096927 kg/s sur `compressorStation_27` dans le sens déclaré `sink_44` vers `innode_23`. La limite brute est ±10 000 milliers de m³ normaux/h. Un clapet unidirectionnel dans ce by-pass ferait disparaître le transfert observé. La compression active est unidirectionnelle dans la formulation WPGasModel utilisée ici. [Cas L4, données des coupes signées](../cases/v4_pandapipes_gaslib135/reduction.json) · [Pfetsch et al., §2.3, renvoi à (12)](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf#page=6) · [Pfetsch et al., arcs inverses en bypass](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf#page=16)

## Replays de référence

Dans les deux cas, on fixe chaque entrée à sa borne supérieure publiée de 8 101 325 Pa. Les soutirages de `nomination_1` sont conservés. Les injections des entrées sont calculées dans les limites du fichier .net. Toutes les stations sont maintenues dans le réseau et placées en by-pass interne signé. Aucune décision CDF n’est sélectionnée pour ces deux études. Le gaz idéal synthétique est défini par `Rₛ = p₀/(ρ₀ T₀)`, une température de 288,15 K et un rapport des capacités thermiques de 1,3. L’ambiance et le PCI n’interviennent en mode by-pass. Les bornes d’aspiration et de refoulement d’une station active s’appliquent en compression. Les plafonds de pression nodaux et des conduites demeurent contrôlés en by-pass.

| Jeu complet | GazModels d’après le contrôle SI | GazFlow v2 à froid, pire équation | Écart absolu maximal de pression | Écart absolu maximal de débit |
| --- | --- | --- | ---: | ---: |
| [GasLib-40](v4_gasmodels_gaslib40/case.json), 40 nœuds, 39 conduites, 6 stations | Faisable. Résidu Weymouth adimensionné 1,003e-9 | 5 itérations. Quantité de mouvement `pipe_18[1]`, −68 387,40 Pa², soit 1,042e−9 après normalisation. Bilan relatif 5,72e−17 | 0,007533 Pa à `sink_12` | 2,50e-7 kg/s sur `pipe_27` |
| [GasLib-135](v4_gasmodels_gaslib135/case.json), 135 nœuds, 141 conduites, 29 stations | Faisable. Résidu Weymouth adimensionné 7,78e-14 | 8 itérations. Quantité de mouvement `pipe_28[1]`, +0,348297 Pa², soit 5,307e−15 après normalisation. Bilan relatif 1,04e−16 | 1,17e-7 Pa à `sink_48` | 5,89e-10 kg/s sur `pipe_7` |

Les résidus de quantité de mouvement en Pa² sont normalisés par le carré de la pression de référence.

Sur GasLib-40, la pression minimale est de 2 559 539,60 Pa et les injections des sources 1 à 3 sont 162,522943, 150,490142 et 161,257749 kg/s. Sur GasLib-135, la pression minimale est de 5 809 059,34 Pa et les injections des sources 1 à 6 sont 120,799531, 123,825869, 70,152060, 51,179588, 198,736678 et 298,806275 kg/s. Cinq stations de GasLib-135 sont traversées en sens inverse. La station 27 donne −23,31983187 kg/s dans son sens déclaré. Les comparaisons portent sur toutes les pressions et tous les débits, à 0,1 % relatif avec un plancher de 1e-9 kg/s pour le débit.

Le candidat distinct qui fixe uniquement `source_1` à 6 500 000 Pa, conserve les débits nominés aux autres frontières et commande toutes les stations en compression idéale sans cap de puissance a donné `LOCALLY_INFEASIBLE` pour 40 et 135. Ce statut d’Ipopt ne fournit pas de certificat global. Ce candidat est reproductible en sélectionnant `--anchor source_1=6500000` sans option `--bypass`.

## Régénération

Les archives et les empreintes des trois fichiers .net/.cs/.scn proviennent des jeux GasLib publics. Le constructeur reçoit le répertoire où les fichiers sont enregistrés sous les noms `GasLib-N.net`, `GasLib-N.cs` et `GasLib-N.scn`. Le lot de référence réutilise le conteneur Julia épinglé, incluant la correction d’export SI des débits de `short_pipe`. L’amplitude par unité était auparavant renvoyée brute par le convertisseur SI upstream pour ce type. Sur GasLib-40, la station 2 était alors exportée à 0,0817708333 au lieu de 16,3541666667 kg/s. Le bilan SI indépendant détecte directement cet écart d’un facteur 200.

```bash
docker build --tag gazflow-lv-gasmodels:0.13.4 \
  --file back/oracles/gasmodels/Dockerfile back/oracles
for size in 40 135; do
  stations=6
  sources=3
  if [[ "$size" == 135 ]]; then stations=29; sources=6; fi
  args=()
  for ((i=1; i<=stations; i++)); do args+=(--bypass "compressorStation_$i"); done
  for ((i=1; i<=sources; i++)); do args+=(--anchor "source_$i=8101325"); done
  id="v4_gasmodels_gaslib$size"
  output="docs/science/validation/stations/$id"
  python3 back/oracles/gasmodels/prepare_gaslib.py back/dat "$size" \
    "${args[@]}" --temperature-k 288.15 --cp-over-cv 1.3 > "$output/case.json"
  back/oracles/run.sh gasmodels "$id" --generated-on 2026-12-04 > "$output/oracle.json"
  python3 back/oracles/gasmodels/verify_stationary.py "$output/case.json" "$output/oracle.json"
done
docker compose run --rm --no-deps back cargo test --locked -p gazflow-io --test l5c_gaslib
```
