# C03 · Échanges simultanés entre lots de gaz et mailles de paroi

Dans une conduite sans débit, un lot à 300 K couvre deux parois à 310 et 290 K de même surface. Par symétrie, la chaleur reçue d’un côté compense celle que le lot cède de l’autre. En 600 s, le calcul successif des contacts abaissait sa température à 299,520794 K. Le calcul simultané la maintient à **300 K**, y compris lorsque l’on retourne la conduite. Les deux parois évoluent de 310 à 307,822676 K et de 290 à 292,177324 K.

Le défaut venait de l’emploi immédiat de la température modifiée par le contact précédent. Le bilan énergétique global pouvait fermer malgré le biais. Les [essais de transport](../../../../../back/crates/gazflow-core/tests/transient_dynamic_thermal.rs) imposent donc aussi les températures, le flux net et l’invariance au retournement.

## Témoins à pression imposée

Les témoins isolent le transport du couplage hydraulique. Chaque maille mesure 1 m et reprend le diamètre de 0,6 m et les propriétés de [C03](../c03/README.md). Le sol et le champ lointain sont initialement à 300 K, le champ lointain reste fixe. Le gaz est du méthane idéal à 3 MPa, avec une capacité massique à pression constante de 2 200 J/(kg·K). Débit, pente et travail de pression sont nuls. Le signe positif de Q indique un apport au gaz.

| Configuration | Durée | Q successif | Q simultané | Référence |
| --- | ---: | ---: | ---: | ---: |
| 10 kg à 300 K entre deux parois à 310 et 290 K | 600 s | −10 542,529 J | 0 J | 0 J |
| Deux lots de 2,5 kg à 310 et 290 K sur une paroi à 300 K | 150 s | +61,796 J | 0 J | 0 J |

Pour une paroi partagée, chaque lot voit la moitié de la conductance G de la maille. Les puissances opposées se compensent à chaque instant. La paroi et le sol restent à 300 K. Avec M = 5 kg, la solution de chaque lot est

```text
T±(t) = 300 ± 10 exp(−G t / (M cp))
```

Le test reconstruit G directement à partir du film et du demi-anneau interne de paroi. À 150 s les températures obtenues sont 308,143079 K et 291,856921 K. À 600 s elles sont de 304,396982 K et 295,603018 K. Le contrôle à 30 000 s exerce aussi la subdivision numérique. Les températures doivent suivre la solution à 10⁻¹⁰ K près et le flux intégré net rester inférieur à 10⁻⁷ J en valeur absolue.

Deux essais complémentaires vérifient le découpage d’un lot uniforme de 5 kg en 1 et 4 kg, puis le retournement de trois lots de 1, 7 et 2 kg à 285, 316 et 299 K devant deux parois à 310 et 293 K. Les écarts admissibles sont 10⁻¹⁰ K et 10⁻⁷ J. Le premier essai vérifie aussi le signe d’un échange net non nul. Les résidus absolus des bilans de gaz et de paroi sont contrôlés à 10⁻⁶ J, celui du sol à 10⁻⁵ J.

## Calcul des échanges

Le [transport](../../../../../back/crates/gazflow-core/src/quality/transport/thermal.rs) construit les contacts sur la coordonnée de masse. Pour le lot i et la maille j, la conductance Gᵢⱼ vaut la conductance gaz-paroi de la maille multipliée par la part de sa masse couverte par le lot. Une capacité Cᵢ = mᵢ cpᵢ représente tout le lot, même s’il touche plusieurs mailles. Sa composition et son cp sont gelés après application du travail de pression. La capacité de chaque paroi vient de sa géométrie et du matériau.

Pendant la durée δ de cet échange, les indices a et b peuvent représenter un lot ou une paroi. Les contacts sont réciproques. On obtient le système linéaire suivant.

```text
Cₐ dTₐ/dt = Σᵦ Gₐᵦ (Tᵦ − Tₐ)      dT/dt = A T
λ = maxₐ (Σᵦ Gₐᵦ / Cₐ)             P = I + A / λ
T(δ) = exp(A δ) T(0) = Σₖ Pr(X = k) Pᵏ T(0)     X ~ Poisson(λδ)
```

Les lignes de P sont positives ou nulles et de somme un. Chaque application de P forme donc des moyennes pondérées. Le [noyau radial](../../../../../back/crates/gazflow-core/src/thermal/radial.rs) applique P par contact sans matrice dense. À l’itération k, il crédite une capacité de Gₐᵦ (Tᵦ − Tₐ)/λ joules et débite l’autre d’autant à partir du même état. Il cumule ces incréments avec le poids Pr(X > k), car l’incrément de rang k intervient dans toutes les puissances de rang supérieur. Cette écriture évite de déduire une faible énergie de la différence de deux températures absolues voisines. Chaque lot reçoit son énergie cumulée dans son enthalpie puis retrouve sa température par inversion de l’équation d’état.

Les poids proviennent d’une récurrence de Poisson et d’une somme à rebours. La série s’arrête après le mode dès qu’un terme passe sous 10⁻¹⁸, au plus à l’indice 96. Le calcul divise l’intervalle pour maintenir λδ à 16 au plus par subdivision. Au-delà de 1 024 subdivisions nécessaires par échange, il refuse le pas et indique de le réduire. Quand le maillage entier aligne une paroi et un lot par paire indépendante, la formule exponentielle à deux capacités de C03 s’applique directement. La mémoire et le travail par terme sont linéaires en nombre de lots, de mailles et de contacts.

## Vérification indépendante du système couplé

Le test unitaire `shared_contacts_follow_the_four_modes_of_a_five_capacity_chain` alterne trois lots et deux parois en chaîne isolée. Les cinq capacités valent 100 J/K et chacun des quatre contacts vaut 1 W/K. Pour i de 0 à 4, les modes propres du système à extrémités isolées donnent directement

```text
θₖ = k π / 5        a₁,…,a₄ = 6, −3, 2, 1 K
Tᵢ(t) = 300 + Σₖ₌₁…₄ aₖ cos((i + 1/2) θₖ) exp(−2 (1 − cos θₖ) t / 100)
```

La comparaison porte sur les cinq températures à 10⁻⁶, 25, 150 et 1 000 s avec une tolérance de 10⁻¹¹ K. Le défaut d’énergie doit rester sous 10⁻⁹ J. À 10⁶ s le test exige le refus numérique et des parois intactes.

Ces vérifications portent sur un modèle réduit à capacités gelées. Une température commune par lot demeure une approximation. Le fractionnement avec le sol et l’advection, les variations de cp et le retard du couplage hydraulique imposent encore une étude de convergence. Les cas synthétiques à pression imposée ne valident ni des paramètres de site ni le refroidissement réel d’une conduite fermée. Voir aussi la [conduite scellée et le cycle de trois jours](../c03/README.md).

## Reproduction depuis la racine

```sh
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-core --test transient_dynamic_thermal -- --nocapture
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-core --lib thermal::radial
```
