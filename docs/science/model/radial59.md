# Pas thermique indépendant dans le réseau multicouche

La [conduction radiale du réseau](radial58.md) peut employer un pas thermique
plus court que le pas hydraulique et un schéma d'ordre deux pour les sources.
Le pas des manœuvres, les débits aux ports et les instants de passage des
fronts sont fournis par les mêmes calculs qu'auparavant.

## Activation et reprise

Dans la bibliothèque Rust, sélectionner les conduites avec
`DynamicThermalInput.multilayer`, puis choisir une durée maximale pour
l'intégration de leurs sources.

```rust
use gazflow_core::thermal::multilayer::TimeIntegration;
dynamic.multilayer_time = Some(TimeIntegration::Sdirk2 { max_step_s: 7.5 });
```

Le choix `BackwardEuler { max_step_s }` raffine aussi le temps avec le
schéma précédent. Sans cette option, chaque demi-intervalle de transport
utilise une seule résolution Euler implicite. Les conduites à coefficient
global ou deux capacités gardent leur traitement. Comme la géométrie
multicouche, le choix temporel est sérialisable pour la traçabilité et
refusé en entrée JSON d'étude. Un littéral Rust qui renseigne tous les
champs de `DynamicThermalInput` doit ajouter `multilayer_time: None` pour
conserver le choix historique. `DynamicThermalInput::default()` le fait
automatiquement.

Chaque demi-intervalle de sources de durée $D$, avant ou après le déplacement
des parcelles, est découpé en $n=\lceil D / d_{\max}\rceil$ parties égales.
La limite demandée doit être strictement positive et finie. Le solveur refuse
plus d'un million de parties par demi-intervalle. La commande et les
pressions de l'étage restent fixes. Le calcul du travail emploie la dérivée
de pression de l'étage. La température et la capacité du gaz sont
réévaluées à chaque sous-pas. Aucun état de sous-pas supplémentaire n'est
nécessaire à la reprise. Il faut refournir les mêmes réglages pour reproduire
la même trajectoire.

## Équations et bilan

Sur un sous-pas de durée $d$, les contacts et le travail de pression par
unité de temps $W_p$ sont fixés. À chaque itération calorique, on utilise
une capacité $C_p$ constante par parcelle. Le système est alors affine.
L'équation du gaz est

$$
 C_p \dot T_p = W_p - \sum_j
 \frac{L f_{pj}}{R_0}(T_p-T_{j,0}).
$$

Chaque cellule de solide reçoit le flux entrant moins le flux sortant.
On note $Y$ le vecteur des températures et $F(Y)$ sa dérivée. L'algorithme
[SDIRK2](../../../back/crates/gazflow-core/src/thermal/multilayer/time.rs)
réutilise l'élimination implicite des profils et des parcelles. Avec
$\gamma=1-1/\sqrt{2}$ et $b=(1-\gamma)/\gamma$, il calcule

$$
Y_1=Y_0+\gamma d F(Y_1),\qquad
Y_2=Y_1+\gamma d F(Y_2),\qquad
Y_+=Y_1+b(Y_2-Y_1).
$$

Pour ce système affine, cette écriture équivaut aux deux étages SDIRK2.
Sur un mode de valeur propre $\lambda$, avec $z=\lambda d$, le facteur
d'amplification vaut

$$
 R(z)=\frac{1+(1-2\gamma)z}{(1-\gamma z)^2}
     =1+z+\tfrac12 z^2+O(z^3).
$$

Le schéma est L-stable. Les modes de diffusion très rapides s'amortissent
lorsque $z$ tend vers $-\infty$. Le facteur peut changer de signe. Pour
chaque conduite, le calcul vérifie que les températures linéarisées du
gaz et des solides restent dans l'intervalle des températures initiales,
bord externe compris, élargi par les extrema de $W_p d/C_p$ et zéro.
Une vérification locale complète ce contrôle. Lorsque toutes les faces
de paroi d'une parcelle restent stationnaires à l'arrondi près aux deux
résolutions et après extrapolation, le gaz doit rester entre sa température
initiale et son équilibre forcé

$$
T_{p,\infty} = \frac{W_p + \sum_j G_{pj}T_{j,0}}{\sum_j G_{pj}},
\qquad G_{pj}=L f_{pj}/R_0.
$$

Cette borne autorise le passage de la température de paroi sous l'effet
du travail de pression. Elle ne s'applique pas aux parois mobiles en
température.

Si l'extrapolation sort de ces bornes au-delà de l'arrondi, le calcul
conserve $Y_1$ et reprend la durée restante $(1-\gamma)d$ en Euler implicite.
Ce repli d'ordre un ne tronque aucun flux. Ce contrôle global de la
conduite ne garantit pas la monotonie de chaque mode.

La première itération emploie $m_p c_p$ au départ. Pour éviter qu'un fort
échange avec une capacité variable fasse dépasser l'équilibre au moment
de l'inversion d'enthalpie, on compare le changement d'enthalpie prédit à
celui de la loi calorique. Si leur différence en valeur absolue, divisée
par $C_p$, dépasse $10^{-10}$ K, on reprend depuis les mêmes profils et le
même bilan avec la capacité sécante

$$
C_p = m_p\frac{h(P_p,T_{p,+})-h(P_p,T_{p,0})}{T_{p,+}-T_{p,0}}.
$$

La pression et la composition de la parcelle restent fixes dans cette
évaluation. Seule l'itération convergée est retenue. Une capacité invalide
ou un défaut persistant après seize itérations provoque un refus.

Pour chacun des quatre flux et des trois variations de stock, les deux
intégrales Euler de durée $\gamma d$ sont combinées en $Q_1+bQ_2$. Lors
du repli, les deux intégrales effectivement retenues sont simplement
additionnées. Chaque parcelle reçoit le travail complet $W_p d$ et cède à
la paroi la chaleur calculée avec ces mêmes poids. Le solveur inverse
ensuite l'enthalpie mise à jour avec son équation d'état. Le bilan
`thermal.balance.multilayer` indique le nombre de sous-pas sur toutes les
conduites sélectionnées (`substeps`) et le nombre de replis
(`limited_substeps`). Les compteurs nuls sont omis à la sérialisation.

## Vérification temporelle des sources à forçage imposé

Le [banc Rust](../../../back/crates/gazflow-core/tests/transient_multilayer_time.rs)
fait avancer le transport de quatre intervalles de 120 s sans débit aux ports.
Une conduite de deux mètres a deux mailles de même longueur. Les parcelles
de 0,5, 1 et 0,5 kg occupent respectivement la première moitié de la
première maille, les deux demi-mailles centrales et la dernière demi-maille.
Le gaz part à 330, 295 et 280 K, les trois solides de chaque maille à 301
et 287 K. Le bord lointain est à 286 K. Les résistances et les capacités
de la [coupe de référence](../validation/transient/radial57/protocole.md)
emploient une cellule par matériau. À 3 MPa, le témoin utilise une loi
calorique synthétique $h(T)=2200T+2(T-300)^2$ en J/kg pour $T$ en kelvins.
Les termes de travail imposés correspondent à +50 et −30 Pa/s. Ces
forçages servent à isoler l'intégration thermique. Ils ne représentent
pas une évolution de pression calculée en conduite fermée.

La référence RK4 indépendante reconstruit les résistances, les capacités et
les neuf équations de température à partir des données physiques. Elle
intègre aussi les quatre flux. La comparaison de ses pas de 0,25 et 0,125 s
doit donner moins de $10^{-10}$ K et $10^{-6}$ J aux quatre échéances.
Les écarts au pas de 0,125 s sont mesurés séparément sur les treize
grandeurs. Chaque maximum doit donner un ordre observé
$\log_2(e_d/e_{d/2})$ entre 1,85 et 2,15 sur chaque paire, sans repli.

Le 27 décembre 2026, les ordres observés vont de 2,0123 à 2,0238 sur la
première paire et de 2,0054 à 2,0113 sur la seconde. Les tableaux donnent
les maxima par famille de températures et les écarts sur les intégrales
cumulées. Les quatre intervalles de transport sont identiques sur les
trois grilles. Aucune des trois exécutions ne déclenche de repli.

| Pas thermique | Gaz (K) | Paroi (K) | Revêtement (K) | Sol (K) |
|---:|---:|---:|---:|---:|
| 30 s | 0,015522 | 2,264 × 10⁻⁴ | 2,129 × 10⁻⁴ | 3,089 × 10⁻⁸ |
| 15 s | 0,003836 | 5,567 × 10⁻⁵ | 5,257 × 10⁻⁵ | 7,644 × 10⁻⁹ |
| 7,5 s | 0,000954 | 1,381 × 10⁻⁵ | 1,308 × 10⁻⁵ | 1,902 × 10⁻⁹ |

| Pas thermique | Gaz vers paroi (J) | Paroi vers revêtement (J) | Revêtement vers sol (J) | Sol vers extérieur (J) |
|---:|---:|---:|---:|---:|
| 30 s | 14,1913 | 1,59179 | 0,368632 | 5,140 × 10⁻⁵ |
| 15 s | 3,50684 | 0,392717 | 0,091274 | 1,274 × 10⁻⁵ |
| 7,5 s | 0,87200 | 0,097686 | 0,022718 | 3,171 × 10⁻⁶ |

## Réseau avec compression, mélange et inversion

Une variante du [témoin C02/C03/C04](../validation/transient/c04-delivery/README.md#compresseur-actif-inversion-et-détente)
conserve les 24 pas Euler hydrauliques de 2 s et les mêmes commandes.
Elle applique SDIRK2 avec un plafond de 0,25 s aux profils multicouches
de deux mailles axiales, chacune comprenant deux cellules de paroi, deux
de revêtement et seize de sol. Le [test de livraison](../../../back/crates/gazflow-core/tests/transient_delivery_coupled.rs)
exige au moins huit sous-pas par pas hydraulique, sans repli. Il contrôle
la consigne de refoulement, l'apport d'enthalpie de la station, le travail
de pression, les constituants et l'énergie sur chaque pas. Il compare
aussi les douze pas suivant l'inversion à la reprise depuis 24 s.
La référence des quantités livrées utilise les débits de port simulés.
Le moteur électrique ne consomme pas de gaz combustible.

Sur les 48 s, les douze pas après reprise reproduisent les pas continus.
Le défaut maximal du bilan gaz et solides vaut 5,494 × 10⁻⁶ J par pas
et l'écart maximal des quantités livrées à la référence atteint
1,364 × 10⁻¹² mol. À l'inversion, le travail de pression est de
−374 573,15 J et le débit à l'entrée de la conduite de −2,472 kg/s.
Le [témoin historique](radial58.md) garde son défaut de 2,942 × 10⁻⁶ J.
Ces défauts de conservation ne mesurent pas l'erreur de température.

## Autres contrôles et limites

- Une solution analytique met en évidence la limite des seules bornes
  globales. À 310, 262 et 310 K, les trois parcelles laissent les deux
  parois à 286 K par compensation exacte. Les masses sont multipliées
  par $30/(7\,2200\,R_0)$ pour que chaque écart à la paroi soit multiplié
  par $\exp(-7)$ en 30 s. Sans contrôle local, $R(-7)=-0{,}204158$ ferait
  changer de signe les écarts à chaque demi-pas, tout en respectant les
  bornes globales. Les deux replis Euler conservent le signe mais laissent
  un écart de 0,07287 K à la paroi après 60 s au lieu de 0,000020 K.
  Au pas thermique de 1 s, le test exige une erreur inférieure à
  $10^{-6}$ K par rapport à la solution analytique, sans repli. La
  détente de contrôle à −2 500 Pa/s autorise le gaz initialement à 287 K
  à refroidir au-dessous de 286 K.
- Le témoin raide réduit les trois masses de gaz d'un facteur un million.
  Les deux sous-pas de 30 s font passer un gaz à 260 ou 330 K au voisinage
  de la paroi initialement à 286 K. Les essais à capacité constante et
  variable contrôlent le repli, le sens de l'échange, la chaleur transférée
  et un écart final à 286 K inférieur à $10^{-5}$ K.
- Le contrôle de reprise impose 0,1 kg/s pendant 7 s puis inverse le
  débit pendant 8 s avec une injection à 50 % molaire d'hydrogène. Le pas
  thermique maximal vaut 0,7 s. Les bilans de masse, de constituants,
  d'enthalpie et de couches sont contrôlés à chaque intervalle. Le point
  de reprise JSON et le calcul continu doivent donner le même état et le
  même bilan après inversion.
- Le repos uniforme, le refus des pas invalides et la lecture d'un bilan
  sans compteurs complètent ces vérifications internes. Le raffinement
  des sources ne démontre ni l'ordre du réseau hydraulique couplé, ni la
  précision spatiale de la coupe, ni un accord à des observations de terrain.

## Reproduction

```sh
docker compose run --rm --no-deps -T back cargo test --locked --profile validation \
  -p gazflow-core --test transient_multilayer_time --test transient_multilayer \
  --test transient_dynamic_thermal --test transient_delivery_coupled \
  --test radial_multilayer -- --nocapture
```
