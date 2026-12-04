# Vérification du NLP stationnaire NoVa

## Cas école à seuil

Le réseau synthétique contient une source à 4 000 000 Pa absolus, une station électrique à piston et une conduite horizontale de 20 000 m, de diamètre intérieur 0,4 m et de rugosité 0,0001 m. La livraison exige 2 kg/s et une pression d’au moins 4 400 000 Pa absolus. La consigne initiale est de 4 200 000 Pa. Le gaz idéal a un coefficient massique de 500 J/(kg·K), une capacité calorifique de 1 750 J/(kg·K) et une température de 300 K. Le frottement utilise la limite pleinement rugueuse de Colebrook. [Conventions](../../../model/00-conventions.md) · [Loi des conduites](../../../model/02-pipe.md)

À débit fixé, le seuil est la racine carrée de la somme de la pression minimale de livraison au carré et de la perte de Weymouth en Pa². Le calcul indépendant donne un refoulement de 4 403 102,266949 Pa absolus. L’évaluation du travail de compression isentropique, divisé par le rendement adiabatique de 0,8 et multiplié par le débit massique, donne 36 504,037732 W à l’arbre. La phase 2 obtient 4 403 102,267000 Pa et 36 504,037737 W. Le test impose une relance indépendante avec les commandes dérivées, un contrôle des pressions et du débit de l’unique ancre, puis le classement `NotFound` du problème où la station est plafonnée à 4 300 000 Pa. Le meilleur itéré de ce second problème conserve ses coordonnées, ses commandes et les écarts de phase 1. [Calcul indépendant dans le test](../../../../../back/crates/gazflow-core/tests/nova_nlp.rs)

## Équations et dérivées

Chaque frontière nominée a une variable de débit. L’ancre de la simulation initiale sert à initialiser et à normaliser le calcul. Sa pression est une variable du NLP et son débit respecte l’intervalle nominé comme aux autres frontières. Les bilans nodaux incluent le carburant et sont posés sur chaque nœud d’origine, y compris au sein d’un groupe contracté. Les débits des branches sans perte restent explicites dans ces bilans. Les lois des organes proviennent de l’assemblage stationnaire. La forme contrainte fixe les modes discrets, puis remplace la consigne de chaque organe en service par ses marges physiques. Une résistance à perte imposée satisfait une égalité quadratique sur la différence de pression et une contrainte dissipative sur le produit du débit par cette différence. [Modèle GasLib des résistances](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=10)

La première phase minimise la somme des écarts normalisés non négatifs aux bornes d’exploitation. La seconde fixe ces écarts à zéro et minimise la puissance mécanique ou le gaz combustible. Pour une complémentarité, les deux marges restent non négatives et leur produit est borné successivement par des valeurs décroissantes. La dernière valeur est le carré de la plus petite tolérance normalisée de pression, de débit ou de rejeu. Les résidus finaux sont jugés par la simulation indépendante. Un résultat local d’Ipopt conserve le statut calculé, même si sa phase économique échoue et que le candidat revient au point de phase 1. Seul le vérificateur indépendant peut déclarer une nomination faisable. [Plan §4.8](../../../../plans/plan-noyau-v2.md#48-validation-de-nomination-nova)

Les gradients et la Hessienne du lagrangien sont assemblés avec des duaux d’ordre 2 par bloc local. La Jacobienne et le triangle inférieur de la Hessienne ont une structure creuse précalculée, fournie à Ipopt via l’interface C. Les Hessiennes sont analytiques sur les branches actives différentiables. Aux coins d’une loi par morceaux, le code reprend la branche déterministe du noyau. Les états proches d’un changement de branche sont revérifiés avec les lois exactes de simulation. [Interface C d’Ipopt](https://coin-or.github.io/Ipopt/INTERFACES.html)

Le chemin idéal direct différentie ses propriétés analytiquement. Pour un gaz non idéal, le NLP utilise les dérivées de l’interpolant EOS retenu, dans son domaine calibré. Les stations en série et les mélangeurs parallèles exigent un axe thermique. Le dossier de calcul garde la spécification de l’interpolant, ses fractions sources et l’empreinte du NLP. Le cas de la conduite à clapet teste une recherche sur table GERG puis un rejeu à EOS GERG directe. L’empreinte et la tolérance de la simulation de vérification sont distinctes. Le GERG direct n’expose pas dans ce noyau les dérivées nécessaires à une Hessienne analytique de toutes les lois. Il reste disponible pour la vérification avec sa propre chaîne de calcul.

```bash
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core \
  --features nlp-ipopt --test nova_nlp -- --nocapture
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core \
  --features nlp-ipopt --lib nova::nlp
```
