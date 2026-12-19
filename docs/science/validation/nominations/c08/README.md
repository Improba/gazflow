# C08 Capacité, N-1 et renforcement

`gazflow_study::reinforcement::compare` compare des variantes de conduites sur
plusieurs horizons avec un seul point d’entrée et un seul point de livraison.
La fonction utilise le modèle stationnaire et le vérificateur de nomination
existants. Elle fonctionne sans IPOPT.

## Borne, service et coût

Le calcul de graphe utilise les bornes massiques signées des conduites
et les capacités de l’entrée et de la sortie. Une borne de débit absente
laisse le sens correspondant sans limite dans cette relaxation. Une
coupe finie publie les ouvrages et bornes qui constituent le goulot. Le
graphe relâche les équations de pression, de frottement et les débits
minimaux obligatoires.

Pour chaque horizon et chaque variante, le service évalue le nominal puis
chaque perte simple de conduite choisie. Les indisponibilités sont des retraits
physiques de l’ouvrage. Les bornes de pression aux nœuds, le point de référence,
les gaz et les limites de pression des conduites conservées restent identiques.
Les îlots au repos ne sont pas inclus dans le rejeu hydraulique. Les conduites
désignées pour le N-1 gardent leur identifiant entre variantes.

La marge de réserve utilise le débit demandé `D` multiplié par
`1 + fraction_de_réserve`. Le rejeu essaie le minimum entre ce débit et la
borne de graphe, puis un maillage décroissant de débits positifs avec un budget
explicite. Un essai ne qualifie le service qu’après le rejeu et les contrôles de
pression et de débit. La meilleure livraison vérifiée fournit une borne
inférieure de capacité. Un rejet numérique ou physique sur une commande ne
resserre pas la borne supérieure et ne prouve pas l’impossibilité du débit.

La demande non servie apparaît comme un intervalle. Sa borne basse vaut
`max(0, D - borne_de_graphe)` et sa borne haute vaut
`max(0, D - livraison_vérifiée)`. En l’absence de rejeu réussi, la borne
haute est `D`. La borne basse est nulle quand le graphe ne fournit aucune
borne supérieure. Le pire intervalle N-1 prend le maximum sur chaque
extrémité pour les contingences sélectionnées et le nominal. Les marges de
réserve restent publiées par cas.

Les coûts sont des décaissements en EUR explicitement saisis pour chaque
variante. Un renforcement prend effet à l’horizon qui atteint son année de
mise en service. Son investissement et chaque charge d’exploitation sont
actualisés selon `coût / (1 + taux)^année`. La comparaison présente le coût
et le service séparément sur les mêmes horizons. Aucun prix de défaillance
ou valeur d’un kilogramme non servi n’est présumé.

## Témoin analytique et rejeu

Deux conduites parallèles ont des plafonds de 3 et 5 kg/s. Le renforcement
porte la première à 6 kg/s. Les valeurs du graphe suivent la somme obtenue
en nominal et le débit restant après le retrait d’une conduite. La
[référence figée](cas-r10.json) spécifie géométrie, pressions et résultats
calculés avant rejeu. Sa vérification Python utilise la somme parallèle
et l’actualisation, indépendamment de Rust. Elle vérifie aussi l’ordre de
grandeur des pertes de pression avec l’équation isotherme du gaz parfait
et un facteur de Darcy de 0,04.

| Variante | Nominal | Sans a | Sans b | Demande non servie ferme à 5 ans | Coût à l’année 0 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Initiale | 8 kg/s | 5 kg/s | 3 kg/s | 4 kg/s | 54,84 € |
| Renforcée | 11 kg/s | 5 kg/s | 6 kg/s | 2 kg/s | 105,75 € |

Le [parcours R10 à 8 kg/s](r10/README.md) éprouve séparément les trois
coupes initiales, garde les refus et mesure l’effet de la pression et du
partage hydraulique entre branches.

Les colonnes nominal et N-1 publient les capacités du graphe. Le rejeu de
l’année 5 vise 7,7 kg/s en nominal avec réserve, puis les débits restants
lorsqu’une conduite est retirée. Le débit demandé sans réserve vaut 6 kg/s
à l’année 0 et 7 kg/s à l’année 5. Les calculs gardent une pression d’entrée
de 5 MPa absolus, un minimum de livraison de 4,8 MPa absolus et un maximum
de 5,5 MPa absolus par conduite. Un premier essai exploratoire avec des
conduites quatre fois plus longues n’a vérifié que 5,775 kg/s sur le maillage
du nominal. Les longueurs du témoin figé ont ensuite été choisies à l’aide du
contrôle isotherme de géométrie. Les seuils de pression et les plafonds
massiques annoncés pour chaque variante ont été conservés depuis l’essai
exploratoire. Le contre-témoin fixe séparément la limite de sortie à
4 999 000 Pa absolus pour faire apparaître la différence entre le graphe et le
rejeu avec pression contraignante.

Les témoins utilisent des calculs et des hypothèses synthétiques. Le service
couvre les pertes simples de conduites déclarées sur des réseaux passifs à un
point d’entrée et un point de livraison. Les scénarios avec station, vanne
pilotée, allocations multi-sorties, probabilités de panne et pression
mesurée restent hors du domaine de `reinforcement::compare`.
Un [témoin actif séparé](active/README.md) examine une station à deux
configurations, le combustible, les coupures simples et un changement
de diamètre à coût actualisé. Le point d’entrée passif reste inchangé.

## Projection des données publiques

Le fichier [dérivé](gaslib11-bornes.json) donne la topologie identifiée et les
bornes d’injection et de transit issues de la livraison GasLib-11 du
30 novembre 2021. Les trois sources déclarent une masse volumique normale
de 0,785 kg/m³. Chaque borne de débit normal en milliers de m³ par heure
est convertie par `1 000 × 0,785 / 3 600`. Les valeurs positives de retrait
aux sorties deviennent des injections négatives. Les deux sens des arcs
gardent l’orientation du document. [Données GasLib](https://gaslib.zib.de/data.html)
· [Schéma des connexions](https://gaslib.zib.de/download/schemaDocumentation.pdf#page=74)
· [Publication GasLib](https://doi.org/10.3390/data2040040)

Le réseau publié est attribué au consortium GasLib du projet BMWi 0328006
et fourni sous licence CC BY 3.0. Son en-tête demande de citer Pfetsch et
al., rapport ZIB 12-41. Le fichier dérivé conserve l’empreinte SHA-256 du
document et les données de débit transformées. [Rapport ZIB 12-41](https://optimization-online.org/2012/11/3694/)
· [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)

Pour la projection, seul le corridor passif `entry02, N03, N04, N02, exit01`
est retenu. `pipe05_N02_N04` est ainsi parcourue en sens inverse. La capacité
massique de graphe est 109,0277778 kg/s, limitée par `entry02`, et tombe à
0 kg/s après la perte de l’une quelconque des quatre conduites de ce corridor
isolé. Ce dernier choix omet les voies alternatives, les stations et les
autres nominations du réseau réel. Le jeu public qualifie l’extraction
et les coupes, et le témoin synthétique qualifie le rejeu sous les limites
annoncées. Le point hydraulique GazFlow-582 sur une nomination publiée reste
ouvert dans le [contrôle C07](../c07/README.md).

## Exécution

```sh
c08=docs/science/validation/nominations/c08
python3 "$c08/verifier-cas.py"
python3 "$c08/extraire-bornes.py" back/dat/GasLib-11-v1-20211130.net \
  --check "$c08/gaslib11-bornes.json"
docker compose run --rm --no-deps -T back cargo test --locked --offline \
  -j 3 -p gazflow-study --test reinforcement
```
