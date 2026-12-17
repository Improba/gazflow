# R03, fermeture sur pression calculée et conservation de la masse isolée

## Question et état des preuves

Le témoin B05 de `transient_wave_oracle.rs` compare l’onde libre à la
méthode des caractéristiques sur trois grilles. Le test B04
`the_crossing_is_bracketed_around_the_exact_instant_for_two_imposed_steps`
connaît la date d’un franchissement sur la pression imposée. Le test B04
`a_day_with_a_conditional_maneuver_replays_and_the_trigger_time_survives_the_step`
emploie une pression calculée et choisit son seuil à partir d’un passage
du même moteur. Le train actif B14 confronte les commandes et les
trajectoires entre maillages. Le présent contrôle ajoute une date
indépendante pour un seuil appliqué à une pression **calculée**, une
fermeture physique et une masse isolée déterminée analytiquement.
Il n’emploie aucun réservoir R05.

## Référence physique et critères figés avant exécution

Reprendre le domaine acoustique B05. Conduite horizontale de longueur
L = 1 600 m et diamètre D = 0,8 m, section A = πD²/4. Gaz parfait
isotherme à 320 K, R = 500 J/(kg K), c = √(RT) = 400 m/s. Sans frottement,
sans convection ni échange thermique. Une vanne idéale ouverte relie
la pression amont p₀ = 3 000 000 Pa absolus à l’entrée x = 0. Le débit
de sortie en x = L reste nul. Initialement q = 0 et la pression vaut
p₀ + Δp sin(kx), avec Δp = 1 000 Pa et k = π/(2L).

Les équations de continuité et d’impulsion sont
∂ₜp = −c²/A ∂ₓq et ∂ₜq = −A ∂ₓp.
Avant la fermeture, leur solution vérifie simultanément

* p(x,t) = p₀ + Δp sin(kx) cos(ωt), avec ω = kc = π/8 rad/s.
* q(x,t) = −AΔp/c cos(kx) sin(ωt), positif dans le sens amont vers aval.
* M(t) = A L p₀/c² + 3,2 cos(ωt) kg, par intégration de A p/c².

Au premier passage sous p₀ + Δp cos(ω × 169/64), l’automate ferme la
vanne amont sans délai. Le premier franchissement exact est donc
t★ = 169/64 = 2,640625 s. Il est strictement intérieur à un pas sur
chacune des trois grilles, à mi-pas sur la plus fine. La pression aval
est monotone jusqu’à 4 s et n’est pas imposée. Après fermeture, les deux
débits aux extrémités sont nuls. La masse isolée doit rester celle de la
fermeture. L’effet de la fermeture ne peut atteindre l’extrémité aval
avant t★ + L/c, au-delà de l’essai de 4 s. La valeur de p(L,t) garde donc
la même référence jusqu’au terme. Un second seuil p₀ − 500 Pa doit laisser
la vanne ouverte et le débit d’entrée négatif jusqu’à 4 s.

Les trois grilles reprennent les pas et mailles de B05. Le minimum de
pas du contrôleur vaut la moitié du plafond de la grille, le rapport de
pas maximal vaut 2 et les réductions adaptatives sont désactivées. La
CFL inverse et les tolérances du solveur restent actives. La localisation
demandée vaut le pas complet de chaque grille. Les bornes attendues
se déduisent directement de la position de t★ dans la grille.

| Cellules | Pas maximum (s) | Début du crochet (s) | Constat et fermeture (s) |
|---:|---:|---:|---:|
| 64 | 0,125 | 2,625 | 2,75 |
| 128 | 0,0625 | 2,625 | 2,6875 |
| 256 | 0,03125 | 2,625 | 2,65625 |

Exiger les deux trajectoires complètes à chaque grille, aucun intervalle
non résolu, un seul événement sur le premier essai et aucun sur le second.
Vérifier la pression de part et d’autre du seuil et le redémarrage Euler
après fermeture. Le débit de la vanne et celui des deux faces fermées
doivent alors rester à moins de 10⁻⁹ kg/s de zéro. La pression aval,
le débit amont avant fermeture et le stock au temps effectivement
observé doivent rester dans 1,25 % de leur échelle de perturbation B05,
respectivement 1 000 Pa, AΔp/c kg/s et 3,2 kg. Aux cinq instants communs
de 0,5 à 2,5 s inclus, le maximum d’erreur de chaque signal doit décroître
d’un facteur au moins 1/0,6 par raffinement. Même critère sur le retard
de fermeture et l’erreur de masse isolée par rapport à M(t★).

Comparer séparément la masse retenue à M(t★) et à M(t_action). La borne
de retard de prélèvement est (AΔp/c) × (t_action − t★), en kg. La borne
sur l’erreur totale est cette quantité plus 0,04 kg d’erreur de
discrétisation. La masse doit être constante après fermeture à 10⁻⁷ kg
près. Les bilans de B04 restent exigés, 10⁻¹² du stock par pas et 10⁻¹¹
du stock au cumul final. Toute défaillance reste un résultat négatif.
Aucun ajustement des tolérances sur les sorties.

## Exécution

Le [test analytique](../../../../back/crates/gazflow-core/tests/transient_r03_isolation.rs) utilise les trois grilles. Depuis
`/app/back` dans le conteneur borné, lancer le test seul.

```sh
cargo test --locked --release -p gazflow-core --test transient_r03_isolation \
  -- --test-threads=1 --nocapture
```

Conserver le statut réel et le journal incluant les lignes `R03 `. La
référence est évaluée en forme fermée dans le test. Aucune trajectoire du
moteur ne fixe un seuil et aucun fichier de corpus n’est requis. Les
résultats ne valident ni des pertes de charge industrielles ni la
propagation du front de fermeture jusqu’à l’autre extrémité. Ils ne
constituent pas une validation par mesures synchronisées de terrain.
