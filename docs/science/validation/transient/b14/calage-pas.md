# Calage des pas imposés avant une rupture

Le contrôleur garde le pas proposé par sa règle locale si le reste peut contenir un nombre entier de pas entre le plancher projeté et le plafond de l'étude. Si cette première découpe laisse un reste impossible sous ces bornes, il cherche une autre découpe avant d'avancer. Le calcul du plancher à chaque état, le plafond, les limites de ratio et les contrôles d'acceptation restent ceux de l'étude. Ce changement porte sur les pas imposés.

## Découpe et portée

Pour un premier pas `x` autorisé et `n` pas égaux `h` dans le reste, la durée doit satisfaire `T = x + n h`. Les valeurs de `x` et de `h` doivent appartenir à leurs intervalles disponibles, et `x/R ≤ h ≤ R x` au raccord avec le premier pas. Pour un nombre entier `n` donné, ces inégalités bornent `x`. Leur intersection donne une découpe concrète. Les bornes du total croissent avec les valeurs réalisables de `x` et `h`. On déduit directement le plus petit `n` à essayer à partir de la borne haute, puis on vérifie la borne basse et le raccord. Les nouveaux états revérifient leur propre plancher.

Une condition nécessaire pour remplir un reste `S` avec des pas bornés par `L` et `U` à paramètres fixes est `ceil(S/U) ≤ floor(S/L)`. Les pas de même durée donnent une réalisation lorsque cette condition est satisfaite, sous réserve du ratio avec le pas précédent. Pour le reste de 4,152900686 s observé à 500 m, un pas dépasse le plafond 4 s et deux pas demandent au moins 4,407735164 s. À 125 m et plafond de 1 s, le reste avant la commande retardée est de 1,10193379088858 s à 112 s. Deux planchers calculés avec la marge flottante donnent 1,10193379088863 s. Pour le front court, le dernier reste de 0,505766552 s se situe aussi entre un plafond de 0,3125 s et deux planchers de 0,550966895 s.

Un intervalle avec des bornes qui changent au prochain état, avec une autre méthode de reprise ou avec un nouvel échec de Newton peut demander une nouvelle découpe. Si la projection ne fournit aucune découpe régulière, le contrôleur conserve sa décision locale et ses vérifications sur les états effectivement résolus. Il peut toujours signaler un arrêt explicite si aucun nouveau pas ne convient.

## Vérification

La recette B14 conserve les configurations des contre-exemples et leurs préfixes initiaux. Deux tests unitaires vérifient la découpe anticipée de 8,152900686 s en trois pas admissibles, le maintien d'un découpage déjà possible et la preuve arithmétique d'un reste incompatible avec ses bornes. Les références C4 et C5 gardent leurs calendriers, leurs révisions de modèle et leurs tolérances.

À 500 m et plafond de 4 s, le calcul du train actif atteint 180 s. Le dernier segment commence à 171,722099314 s et tient en trois pas de 2,759300229 s. À 125 m et plafond de 1 s, le contrôleur découpe les 2,101933791 s restantes à 111 s en trois pas de 0,700644597 s, puis applique la commande à 113,101933791 s. Cette trajectoire atteint 180 s avec 28 kg/s effectivement observés après la manœuvre. Le crochet de franchissement conserve sa largeur de 0,550966895 s et son statut non résolu. La trajectoire à 62,5 m atteint à présent 180 s avec un crochet de 0,275483448 s. Les deux fronts acoustiques atteignent 6,25 s et gardent respectivement un et cinq pas d’Euler de reprise.

```sh
docker compose run --rm --no-deps -T back cargo test --locked --offline \
  -p gazflow-core --lib transient::step_control
docker compose run --rm --no-deps -T back cargo test --locked --offline \
  -p gazflow-core --test transient_station --test transient_mode_hysteresis \
  --test transient_controlled_devices --test transient_events --test transient_restart
```
