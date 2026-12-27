# Coût du démarrage thermique brutal

Le [témoin de démarrage](demarrage59.md) impose dès l'origine les échanges
thermiques sur une conduite de 100 m en débit. Le permanent initial reste
isotherme à 310 K. La cible de 20 s, le pas initial et minimal de 2 ms,
le plafond de 4 s, le maillage de 477 mailles axiales et les 20 cellules
radiales par maille sont communs aux calculs. La vérification acoustique
des 20 premières millisecondes et tous les contrôles de masse et d'énergie
par pas restent actifs.

## Trois changements séparables

1. Pour un [échange multicouche](../../../back/crates/gazflow-core/src/thermal/multilayer/contacts.rs),
   toutes les mailles d'une conduite partagent la géométrie, les capacités et
   la durée de l'étage. La réduction radiale des résistances est donc calculée
   une fois par échange. Les seconds membres de température restent distincts.
   Les contacts avec les parcelles et les flux de chaque maille sont encore
   résolus ensemble. Les coefficients sont locaux à cet appel. Aucun facteur
   ne passe à l'essai suivant, même si sa durée est identique.
2. [`RefinementStudy::thermal_start_observed`](../../../back/crates/gazflow-core/src/transient/adaptation.rs)
   fournit à l'observateur l'état initial et chaque échantillon accepté.
   Seuls les arrêts du calendrier d'entrée et la fin restent dans la série.
   Les indicateurs, le maximum du plancher CFL et le budget utilisent tous
   les pas. Un observateur peut avoir reçu un préfixe avant un échec.
   Pour ce banc sans arrêt intermédiaire, la série contient un seul état
   final. Les parcelles et les diagnostics d'événements peuvent encore
   occuper une mémoire croissante.
3. [`ThermalGrowth::Damped`](../../../back/crates/gazflow-core/src/transient/step_control.rs)
   modifie la proposition suivant un pas TR-BDF2 thermique accepté. Pour
   l'erreur normalisée $E$, le facteur devient $0{,}9 E^{-1/3}$ au lieu de
   $0{,}9 E^{-1/2}$ avec `ThermalGrowth::Standard`. Les deux facteurs sont
   bornés ici entre 0,5 et 2, avec 2 pour une erreur nulle. L'amortissement
   vise les variations rapides de l'erreur près des fronts acoustiques.
   Il figure dans l'empreinte des entrées. L'ordre retenu pour l'estimation
   du couplage reste un, avec un pas entier comparé à deux demi-pas, le
   seuil $E \leq 1$ et la réduction usuelle après refus. Le calcul historique
   `thermal_start` garde la série complète et la proposition standard.

### Arrêt proche du plancher

Un premier essai de l'option amortie, arrêté à 20 ms, a laissé 3,193299 ms
à parcourir après 16,806701 ms. L'erreur de 1,107331 interdisait un pas
unique et deux pas auraient exigé au moins 4 ms. Cette impasse concerne
le choix de la dernière partition. Le passage à 20 s sans arrêt imposé
à 20 ms n'avait pas rencontré ce refus.

Lorsque la proposition amortie est inférieure à deux fois le minimum
physique courant et qu'il reste de quoi loger deux à quatre pas au minimum,
la proposition suivante partage à égalité le temps restant entre ce nombre
de pas. Le minimum courant tient compte de la CFL inverse. Chaque essai
reste soumis à ses propres limites, à la mesure d'erreur et aux éventuels
refus. Le test atteint ainsi les 20 ms et reste dans la bande acoustique
de 5 % pour chaque pas accepté. Cette anticipation ne garantit pas
l'existence d'une partition admissible pour un autre calendrier.

## Résultats à 20 s

La référence initiale utilise la base `f8748cbd` avec affichage des cinq
grandeurs finales. Les trois essais suivants utilisent le même
exécutable du lot, avec partage des coefficients radiaux. Chaque test
est exécuté seul, hors compilation, sous Docker avec un quota de deux
CPU et le profil `validation`. Le poste est partagé et chaque variante
est chronométrée une fois.

| Variante | États conservés | Pas acceptés / rejets | Étages | Durée | Pic de mémoire résidente |
| --- | ---: | ---: | ---: | ---: | ---: |
| Référence initiale | 1 321 | 1 321 / 311 | 9 792 | 77,17 s | ≥ 611 468 Kio |
| Coefficients partagés, historique complet | 1 321 | 1 321 / 311 | 9 792 | 79,302 s | 769 012 Kio |
| Suivi au fil des pas, proposition standard | 1 | 1 321 / 311 | 9 792 | 71,038 s | 14 084 Kio |
| Suivi au fil des pas, proposition amortie | 1 | 1 375 / 137 | 9 072 | 63,887 s | 13 944 Kio |

Le premier relevé mémoire correspond à `VmHWM` observé avant la fin
du calcul. Les trois autres proviennent de `wait4` après terminaison
de chaque processus. Le suivi avec proposition standard réduit le pic de
mémoire de 98,17 % par rapport à l'historique complet sur le même binaire,
soit une division par 54,6. À historique complet, le passage de 77,17 à
79,302 s ne montre aucun gain de temps lié aux coefficients partagés.
Les indicateurs numériques du tableau suivant et les cinq valeurs finales
sont identiques à la précision affichée sur les trois premières lignes.

Avec l'amortissement, 54 pas acceptés supplémentaires s'accompagnent
de 174 refus en moins. La baisse atteint donc 56 % sur les rejets et
7,35 % sur les étages. Le temps mesuré baisse de 17,21 % par rapport
à la référence initiale, de 19,44 % par rapport à l'historique complet
du même binaire et de 10,07 % par rapport au suivi standard.
Un premier essai amorti avant l'équilibrage des derniers pas avait pris
59,92 s et 13 872 Kio. Les temps sur poste partagé restent indicatifs.

| Mesure | Référence | Proposition amortie |
| --- | ---: | ---: |
| Erreur normalisée maximale | 0,998763 | 0,999275 |
| Plancher CFL maximal ramené au pas entier | 0,001598602 s | 0,001598602 s |
| Défaut maximal de masse par pas | 5,76 × 10⁻¹² kg | 6,30 × 10⁻¹² kg |
| Défaut maximal gaz et solides par pas | 6,01 × 10⁻⁴ J | 5,55 × 10⁻⁴ J |
| Amplitude maximale de pression aval | 24,1474 Pa | 24,1366 Pa |
| Amplitude maximale de débit amont | 0,0305171 kg/s | 0,0305661 kg/s |

| Valeur à la même date finale | Référence | Optimisé | Écart absolu | Borne de comparaison |
| --- | ---: | ---: | ---: | ---: |
| Pression aval (Pa) | 2 999 988,372144 | 2 999 988,568056 | 0,195911 | 0,24 |
| Débit amont (kg/s) | 0,123717815 | 0,123673569 | 4,42 × 10⁻⁵ | 3 × 10⁻⁴ |
| Stock de gaz (kg) | 547,547690329 | 547,547693793 | 3,46 × 10⁻⁶ | 10⁻⁴ |
| Gaz dans la dernière maille (K) | 309,827432437 | 309,827437030 | 4,59 × 10⁻⁶ | 10⁻³ |
| Première cellule de paroi en amont (K) | 303,03004530057 | 303,03004530141 | 8,39 × 10⁻¹⁰ | 10⁻⁵ |

Les écarts sont calculés avant arrondi. Les bornes de comparaison ont
été fixées avant lecture des résultats optimisés. Pour la pression et le
débit, elles valent environ 1 % des amplitudes du témoin. Pour le stock et
les températures, elles portent sur l'écart de deux solutions à 20 s,
indépendamment des contrôles de conservation par pas. Les maxima de
pression et de débit sont calculés sur des grilles temporelles différentes.
Cette comparaison au même code ne borne ni l'erreur de phase ni l'écart
maximal entre deux trajectoires sur tout le transitoire. La vérification
acoustique porte seulement sur le début du calcul et la validation
expérimentale reste ouverte.

## Reproduction

Le [banc Rust](../../../back/crates/gazflow-core/tests/transient_multilayer.rs)
compare sur 60 ms les sorties sérialisées à chaque pas, les indicateurs
et le maximum du plancher CFL avec et sans conservation des échantillons
intermédiaires. En proposition standard, il vérifie leur égalité exacte,
les deux dates conservées à 20 et 60 ms et la même empreinte du calcul.
Une limite d'un pas en option amortie arrête la tentative à 2 ms.

Depuis la racine du dépôt, exécuter les trois passages longs séparément
pour distinguer leurs coûts. Les trois variantes du code actuel partagent
les coefficients radiaux.
Pour mesurer la référence initiale sans ce partage, exécuter le premier
passage long sur la révision `f8748cbd`. Ce test historique affiche les
maxima et le nombre de pas, sans les cinq valeurs finales ajoutées ici.

```sh
docker compose run --rm --no-deps -T back cargo test --locked --profile validation \
  -p gazflow-core --test transient_multilayer --test transient_adaptation57 \
  --test radial_multilayer --test transient_multilayer_time -- --nocapture
for test in abrupt_start_to_twenty_seconds streamed_start_to_twenty_seconds damped_start_to_twenty_seconds
do
  docker compose run --rm --no-deps -T back cargo test --locked --profile validation \
    -p gazflow-core --test transient_multilayer "$test" -- --ignored --nocapture
done
```
