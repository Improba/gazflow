# B03 · Reprise après une bascule de station C4

Le cas C4 utilise la station à piston électrique de la [fiche des organes pilotés](../../model/10-organes-pilotes.md#c4-station--consigne-de-débit-puis-refoulement-maximal-existant-en-stationnaire-à-prouver). Le maillage de 250 m, la rampe de pression aval de 40 à 43,5 bar et les consignes restent ceux du test initial. L'erreur normalisée garde son seuil de un.

Le traitement des ruptures de pente de B02 ramène le nombre de rejets de 50 à 18. Deux signalent le changement de mode, seize viennent du retour au régime adaptatif après les bascules aux environs de 2 305 et 8 646 s. Le pas TR-BDF2 immédiatement après le changement partait avec une durée de 150 s et des erreurs normalisées de 6,56 et 2,46 suivant la bascule.

Le premier essai après la bascule garde la règle de rapport des pas. En cas de rejet pour erreur, il est compté et le contrôleur utilise le droit déjà prévu de descendre jusqu'au plancher physique. Il poursuit alors avec la [reprise Euler à défaut filtré](b02-c5-pressure-slope.md#reprise-estimée). En stockage isotherme, les deux bascules et les deux premiers essais refusés donnent quatre rejets. Avec le stockage par défaut des conduites, la [relaxation thermique](../../model/02-pipe.md#stockage-à-relaxation-thermique) depuis le 25 décembre 2026, le calcul adaptatif compte huit rejets pour les mêmes paliers ; le budget de quatre rejets reste vérifié en stockage isotherme (`c4_keeps_the_b03_budget_of_four_rejections_with_the_isothermal_storage`). Les tentatives qui suivent restent soumises au seuil local. Le témoin à pas imposé de 60 s compte toujours quatre rejets et aucune réduction.

Les paliers vérifient la pression, le débit, l'équation active, la puissance d'arbre et la puissance électrique de la fiche. Le sens de circulation reste positif pendant l'aller et le retour. Le combustible est nul pour cette station électrique. Le contrôle C9 vérifie séparément le prélèvement à l'aspiration et le bilan de masse d'une station à moteur à gaz.

```sh
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core \
  --test transient_station -- --nocapture

docker compose run --rm --no-deps back cargo test --locked -p gazflow-core \
  --test transient_station c4_measures_the_trajectory -- --ignored --nocapture
```

La commande de diagnostic compare les instants de bascule et les trajectoires sur deux raffinements, à 125 m / 1 s et 62,5 m / 0,5 s, en pas imposé. La pression de refoulement, le débit d'aspiration et le stock total sont comparés aux instants du calcul le moins fin, avec interpolation temporelle linéaire du plus fin.

Valeurs avec le stockage par défaut (relaxation thermique), recalculées le 25 décembre 2026 ; entre parenthèses, les valeurs publiées auparavant en stockage isotherme.

| Calcul | Bascule aller (s) | Bascule retour (s) |
|---|---:|---:|
| Adaptatif 250 m | 2 297,417 (2 305,004) | 8 638,682 (8 646,280) |
| Imposé 125 m / 1 s | 2 295,500 (2 295,500) | 8 631,500 (8 631,000) |
| Imposé 62,5 m / 0,5 s | 2 295,375 (2 295,388) | 8 631,250 (8 631,000) |

Les retards du constat de bascule sont de 2,04 et 7,43 s sur le calcul adaptatif par rapport au calcul le plus fin (9,62 et 15,28 s en isotherme). Sur les fenêtres 2 180 à 2 350 s et 8 500 à 8 790 s, les maxima d'écart sont de 43,20 Pa, 0,05061 kg/s et 0,9393 kg (665,33 Pa, 0,18921 kg/s et 5,4303 kg en isotherme). Entre les deux calculs imposés, les maxima sont de 0,1557 Pa, 0,000244 kg/s et 0,00413 kg (0,1270 Pa, 0,000283 kg/s et 0,00396 kg). Le rapprochement des deux calculs imposés indique que les différences mesurées autour des bascules subsistent au double raffinement. La comparaison mélange le changement de maillage et le changement de pas. Le témoin C4 qualifie les équilibres et l'ordre des régimes. Les écarts près des bascules restent trop élevés pour qualifier les instants de manœuvre ou les marges instantanées.
