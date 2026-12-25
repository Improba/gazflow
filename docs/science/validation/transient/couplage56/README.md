# Composition et débits résolus ensemble, contrôle par des solutions exactes

**Sur une conduite, le couplage par défaut retrouve trois solutions
mathématiques exactes.** L'ancien couplage, en retard d'un pas, y converge
aussi, mais à l'ordre un et avec des erreurs plus grandes dans les deux
remplissages.

Ces références sont calculées à la main. Aucune ne vient de GazFlow.

## Résultat

Erreur selon la durée du pas, avec TR-BDF2. Depuis le 25 décembre 2026, les
deux cas thermiques suivent le stockage par défaut des conduites, la
[relaxation thermique](../../../model/02-pipe.md#thermique-couplée) avec
l'échange du modèle thermique de l'étude. Le remplissage isotherme, sans
thermique, garde le stockage isotherme (`pipe_storage: isothermal`), que sa
solution exacte suppose.

| Cas et valeur exacte | Couplage | 120 s | 60 s | 30 s | 15 s | Ordre |
|---|---|---:|---:|---:|---:|---:|
| Remplissage isotherme, 42,88 bar | en retard | 55 865 Pa | 29 313 Pa | 15 090 Pa | 7 473 Pa | 1 |
| | par défaut | 3 Pa | 3 Pa | 2 Pa | 1 Pa | sans objet |
| Remplissage adiabatique, 43,45 bar | en retard | 7 997 Pa | 3 073 Pa | 1 461 Pa | 700 Pa | 1 |
| | par défaut | 1 721 Pa | 445 Pa | 110 Pa | 25 Pa | 2 |
| Refroidissement d'une conduite fermée, 283,045 K | en retard | 0,0057 K | 0,0015 K | 0,00037 K | 0,000093 K | 2 |
| | par défaut | 0,0057 K | 0,0015 K | 0,00037 K | 0,000093 K | 2 |

Dans le remplissage isotherme, le transport des lots est exact à tout pas. Il
ne reste que l'arrêt de la boucle de correction, réglé à 10⁻⁵ sur les densités.

Dans la conduite fermée, sans débit, les deux couplages coïncident : l'étage
hydraulique porte lui-même l'échange du pas, et le retard d'un pas ne porte
plus que sur la composition, constante ici.

Pour mémoire, valeurs publiées avant le 25 décembre 2026, en stockage
isotherme décalé d'un pas : remplissage adiabatique 84 167, 42 018, 21 065 et
10 546 Pa en retard, 7 899, 1 976, 496 et 125 Pa par défaut ; refroidissement
0,640, 0,287, 0,138 et 0,068 K en retard, 0,051, 0,012, 0,003 et 0,001 K par
défaut. Ces valeurs restent celles de `pipe_storage: isothermal`.

## Les trois cas

- **Remplissage isotherme.** Une conduite de 1 km pleine de méthane à 30 bar,
  fermée à un bout, reçoit un mélange à 30 % d'hydrogène. Le débit croît de 0
  à 8 kg/s en 20 minutes. La pression finale vient du nombre de moles :
  `p = p₀ + R T m / (M V)`.
- **Remplissage adiabatique.** Même conduite, avec un gaz à 340 K dans un gaz à
  300 K. Le premier principe donne `p = p₀ + cp r / (cp − r) · T_entrée m / V`.
- **Refroidissement à volume constant.** Une conduite fermée perd sa chaleur
  dans le sol. La température décroît comme une exponentielle, avec la
  capacité thermique à volume constant `cp − r`.

Le gaz est parfait et le frottement négligeable, sinon la solution n'est
plus exacte.

## Changement brusque de recette

Une conduite à pression d'entrée et débit de sortie imposés reçoit d'un coup
30 % puis 100 % d'hydrogène. Le débit massique d'entrée doit suivre aussitôt la
densité du nouveau gaz, soit 1,475 et 0,251 kg/s au lieu de 2 kg/s. Le couplage
par défaut y arrive dès le premier pas, à moins de 2 %, sans osciller.

L'ancien couplage se stabilisait à une valeur fausse avec TR-BDF2, ou oscillait.
Une prédiction sans correction oscillait elle aussi, et refusait des pas à
100 % d'hydrogène. C'est la raison de la boucle de correction.

## Reproduire

```sh
cargo test -p gazflow-core --test transient_filling_exact -- --nocapture
cargo test -p gazflow-core --test transient_thermal_coupling closed_pipe -- --nocapture
cargo test -p gazflow-core --test transient_quality_coupling a_sudden_hydrogen
```

[Méthode](../../../model/06a-transient-quality-coupling.md#prédire-la-composition) ·
[Remplissages](../../../../../back/crates/gazflow-core/tests/transient_filling_exact.rs) ·
[Refroidissement](../../../../../back/crates/gazflow-core/tests/transient_thermal_coupling.rs) ·
[Changement de recette](../../../../../back/crates/gazflow-core/tests/transient_quality_coupling.rs)

## Limites

- Ces cas vérifient que les équations sont bien résolues. Ils ne disent pas si
  le modèle décrit un vrai réseau : aucune mesure ni sortie SIMONE n'intervient.
- Une seule conduite, un gaz parfait, pas de frottement notable.
- L'ordre deux demande une solution régulière. Un front net ou un saut de débit
  à l'instant initial le réduit.
