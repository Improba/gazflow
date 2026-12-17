# C05S · Mesures du 17 décembre 2026 sur GasLib-4197

**C05S réussit son contrôle numérique. Le scénario tout ouvert échoue au contrôle des pressions.** Les deux sorties supplémentaires du [protocole C05S](split.md) permettent de retrouver les 324 observations du témoin à 256 puis de terminer la journée avec une réserve partagée. Le refus du témoin à 256 et celui de la première réserve C05R sont maintenus.

## Quatre journaux, trois journées complètes

Les quatre essais utilisent le même corpus GasLib-4197, la nomination `hot_2476`, le profil de soutirage C05 et 4 292 cellules. Les pics sont observés sur les états acceptés, jusqu’au dernier pas de chaque ligne.

| Essai | Dernier instant (s) | Pas acceptés | Sorties horaires | Pic de parcelles | Pic par conduite | Défaut hydraulique cumulé (kg) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Brut | 86 400 | 808 | 24 | 806 433 | 13 511 | +3,646 × 10⁻⁸ |
| Plafond 256 | 81 225 | 324 | 22 | 8 635 | 256 | +8,408 × 10⁻⁹ |
| C05R | 86 400 | 350 | 24 | 8 867 | 273 | +9,014 × 10⁻⁹ |
| C05S | 86 400 | 344 | 24 | 8 836 | 277 | +1,057 × 10⁻⁸ |

Au plafond de 256, la tentative suivante échoue dans `pipe_1213` faute de fusion admissible à l’entrée. La [première réserve](README.md) rejoint directement 81 300 s au pas 323. Ses 322 premières observations coïncident, puis les instants diffèrent. C05S atteint exactement 81 150 et 81 225 s aux pas 323 et 324. Tous les champs communs des 324 enregistrements à 256 sont identiques, hors durée et mémoire. Les états sont calculés sans interpolation. Sur 344 pas observés, le banc conserve 26 sorties détaillées, dont les 24 sorties horaires. Il compte 39 tentatives rejetées, une réduction de pas et 728 résolutions d’étage.

Le premier dépassement de 256 dans un état accepté survient à 81 375 s dans `pipe_1213` avec 258 parcelles. Seule `pipe_2247` utilise aussi la réserve, à partir de 85 800 s. Le pic partagé à 86 400 s vaut 24 places sur 128, soit 18 et 6 au-delà de 256. Les histogrammes couvrent à chaque pas les 3 537 conduites non vides et respectent les plafonds de 384 par conduite et 10 611 au total. Ces bornes concernent les états acceptés.

## Bilans et écarts observés

Le plus grand défaut hydraulique absolu d’un pas C05S vaut 1,859 × 10⁻⁹ kg. Le cumul final satisfait le seuil absolu de 10⁻⁷ kg. Le registre de transport a son propre [critère relatif de 10⁻¹⁰](protocol.json). Pour la masse et chaque constituant, le défaut vaut le stock final moins le stock initial et les injections, plus les soutirages et le combustible. L’échelle est le maximum des deux stocks et de la somme des trois flux intégrés.

| Bilan de transport C05S | Maximum absolu sur un pas | Cumul de journée |
| --- | ---: | ---: |
| Masse (kg) | 6,600 × 10⁻⁷ | −1,043 × 10⁻⁷ |
| Maximum absolu par constituant (mol) | 9,713 × 10⁻⁶ | 1,335 × 10⁻⁵ |

Les stocks s’enchaînent exactement dans le journal. Sept des 21 emplacements molaires ont une quantité non nulle au cours de l’essai. Sur les pas et la journée, les défauts relatifs maximaux à échelle non nulle valent 7,43 × 10⁻¹⁵ en masse et 8,25 × 10⁻¹⁵ en quantité de matière. L’écart maximal entre le stock de transport et le stock hydraulique atteint 3,874 × 10⁻⁷ kg. Les journaux du brut et du plafond à 256 ne contiennent pas ces registres détaillés.

Aux 24 heures communes avec le brut, les écarts absolus maximaux atteignent 74,064 kg sur le stock et 10,316 Pa sur la pression minimale à 20 h, 5,469 Pa sur la pire marge à 17 h et zéro sur la pression maximale. Entre C05R et C05S, le stock diffère jusqu’à 13,897 kg à 23 h. Les empreintes des couples nœud et sens de dépassement coïncident aux heures communes entre C05S et chaque témoin. Ces comparaisons ne démontrent ni l’égalité des champs ni celle des compositions ou des trajectoires entre deux sorties.

Les pressions nodales de C05S vont de 9,112888 à 10,104224 MPa absolus. Entre 698 et 702 nœuds sont hors limites par pas accepté, dont 701 au dernier pas. La pire marge vaut −9,254691 MPa. Les 241 130 dépassements additionnés sur les pas ne mesurent ni une durée ni un nombre de nœuds distincts. Ces observations suffisent à écarter ce réglage tout ouvert. La faisabilité sous d’autres commandes reste ouverte.

## Conditions et traçabilité

| Essai | Temps au dernier relevé (s) | Pic de VmHWM relevé (Kio) | Pic du groupe (octets) |
| --- | ---: | ---: | ---: |
| Brut | 34 664,00 | 2 400 044 | 2 980 433 920 |
| Plafond 256 | 177,94 | 342 056 | 388 620 288 |
| C05R | 306,79 | 354 348 | 403 443 712 |
| C05S | 296,43 | 378 180 | 418 750 464 |

Un seul passage par essai, en mode optimisé et sous une limite de 12 Gio, sans événement OOM. Le temps va du début de l’initialisation au dernier relevé, hors compilation et import. Les [deux témoins C05](../README.md) ont démarré avec quatre CPU autorisés et quatre fils Rayon. Le brut inclut une suspension de 423,66 s après le pas 668 à 79 200 s et des périodes de partage CPU à partir du relevé 786 à 85 183,49 s. La valeur publiée inclut la suspension entière. Les deux réserves ont utilisé un quota de deux CPU sans affinité réservée et deux fils Rayon sur poste partagé. L’isolement prévu pour une comparaison de performance n’est donc pas assuré. Les exécutables diffèrent aussi entre campagnes. Ces délais ne permettent pas de chiffrer un gain de vitesse.

Pour [rejouer le contrôle](split.md#verdict-et-rejeu), conserver hors dépôt les journaux originaux et leurs statuts pour `raw`, `reduced` et `reserve`. Les protocoles [C05R](protocol.json) et [C05S](split_protocol.json) fixent leurs empreintes respectives. Un nouveau passage de ces témoins produit d’autres journaux, notamment à cause du chronométrage. Pour une nouvelle mesure de C05S, créer un dossier `split` neuf à côté des trois témoins. Le lecteur vérifie les résultats sans exiger l’empreinte de cette quatrième exécution.

| Élément C05S | SHA-256 du passage mesuré |
| --- | --- |
| `transient_day_4197_reserve.rs` | `017ea18436b250a375e378725311f41b500567d6aaa5004c2485174ca4449da1` |
| `support/day_profile.rs` | `d62c0454bbec46ca0db51d4c3b28819dc7f0b7c517676864822d44e9c848dd28` |
| Exécutable désigné par la ligne `Running` | `4efa4e51d8c8d8b2f519ea2a8c9edec3e495064b098f80fe033b0532f226c63b` |
| `split/proof.log` | `65c05824302c72197ac3d81b73501a9d22e6e92e9bd787fc32aac00da9172b3b` |
