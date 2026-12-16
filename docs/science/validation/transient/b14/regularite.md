# C1 adaptatif et lissage des conduites courtes

La règle d'acceptation et la reprise numérique sont conservées. Le refus d'un pas adaptatif indique désormais le schéma effectivement essayé, la reprise filtrée le cas échéant, le minimum demandé, la prochaine coupure du calendrier et la cellule qui détermine le plancher inverse de Courant de l'étage. Cette information accompagne le dernier état accepté.

## Domaine observé du cas C1

Le [témoin C1](manoeuvres.md) conserve son calendrier, la tolérance relative `10⁻⁴`, les planchers absolus du solveur, le minimum d'étude de 0,1 s, le plafond de 60 s et le rapport de pas de 2. Le régulateur maintient en régime haut la limite de débit de 50 kg/s et en régime bas la pression amont minimale de 5 MPa absolus. La référence des paliers utilise `p_amont² − p_aval² = K q²` dans la conduite. Les critères historiques sont 1 Pa sur la pression, `10⁻⁸` en relatif sur le débit limité en pression et `10⁻⁹ kg/s` sur le débit plafonné.

| Maille (m) | Temps couvert (s) | Pas acceptés | Minimum admissible au refus (s) | Erreur normalisée au refus |
| ---: | ---: | ---: | ---: | ---: |
| 500 | 0 | 0 | 0,645497870 | 1,455231 |
| 400 | 0 | 0 | 0,516398296 | 1,213192 |
| 250 | 3 600 | 114 | 0,322748935 | 1,165565 |
| 200 | 14 400 | 401 | | |
| 125 | 14 400 | 392 | | |

À 200 et 125 m, la pression des paliers calculés diffère de la référence de moins de 0,000017 Pa et leur débit de moins de `3,5 × 10⁻¹⁰ kg/s`. Ce domaine couvre deux maillages vérifiés pour ce profil. Les refus décrivent le contrôleur et les bornes testés.

Pour examiner le premier refus à 500 m, un Euler imposé exécute seulement le premier intervalle de 0,645498 s. Deux calculs à 62,5 et 31,25 m, en TR-BDF2 avec deux et quatre pas, couvrent le même intervalle au-dessus de leurs planchers. À 500 m, le premier état Euler diffère du plus fin de 0,002495 kg/s sur la moyenne des débits aux deux faces de la première maille. Les références raffinées diffèrent de 0,0000028 kg/s sur cette observable. À 500 m de l'entrée, l'écart de pression du premier Euler est de 5,414 Pa. Le débit d'entrée varie de −0,06988 kg/s sur la grille fine. L'impédance de l'onde linéarisée sans frottement donne −0,07272 kg/s à cet instant et fournit l'échelle de la sollicitation. La comparaison locale utilise une référence mixte espace-temps. Elle montre ici une marge sur une observable, tandis que le contrôle adaptatif normalise le maximum sur l'ensemble des variables différentielles. Elle ne justifie ni de remplacer l'estimateur par cette mesure ni d'étendre le domaine validé à tout l'horizon sur la maille grossière.

## Ondes de référence de 19 à 25 cellules

Le banc conserve une maille de 62,5 m, un échelon de pression de 10 kPa à 1,25 s et une sonde à 500 m. Il compare le préfixe jusqu'à 5,5 s, avant la première réflexion de la conduite la plus courte. Le modèle caractéristique utilise `w± = p′ ± √χ q′/A`, avec deux directions de propagation. L'oracle résout dans le sens de chaque caractéristique la récurrence scalaire de la boîte. Deux équations déterminent les caractéristiques entrantes en imposant la pression à gauche et le débit nul à droite. L'oracle connaît uniquement les temps de sortie et les intégrateurs effectivement pris par GazFlow, puis recalcule les champs. Le contrôle porte sur les pressions et débits de la sonde, avec des critères de 0,01 Pa et `10⁻⁵ kg/s`.

Le délai est l'écart entre le passage interpolé à mi-hauteur et l'arrivée d'une caractéristique à 500 m. La largeur est la durée interpolée entre 10 et 90 %. Le précurseur est le maximum aux instants observés avant cette arrivée, rapporté à l'échelon. Ces mesures renseignent séparément le dépassement, l'étalement et la phase.

| Cellules | Pas Euler de reprise | Dépassement | Retard (s) | Largeur (s) | Précurseur |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 19 | 1 | 10,26 % | 0,048 | 0,502 | 8,55 % |
| 20 | 1 | 10,26 % | 0,048 | 0,502 | 8,55 % |
| 21 | 4 | 2,63 % | 0,090 | 1,255 | 30,59 % |
| 22 | 4 | 1,18 % | 0,090 | 1,255 | 30,59 % |
| 23 | 5 | 0,85 % | 0,094 | 1,336 | 30,59 % |
| 24 | 5 | 0,40 % | 0,094 | 1,336 | 30,59 % |
| 25 | 5 | 0,40 % | 0,094 | 1,336 | 30,59 % |

L'oracle compare aussi un à six intervalles de récupération, le premier toujours en Euler. Dans les intervalles suivants, trois choix sont examinés, un Euler complet, une paire de demi-pas Euler admissibles, et un pas décentré θ. Pour la boîte scalaire à Courant `C`, la positivité des coefficients requiert `θC ≥ 1/2` et `(1−θ)C ≤ 1/2`. Le pas θ prend la plus petite valeur compatible avec ces deux contraintes. Au plancher d'Euler `C ≈ 1/2`, elles imposent `θ ≈ 1`. Cette propriété du problème scalaire gelé n'établit pas à elle seule une garantie pour un réseau actif.

Sur 20 cellules, une paire de demi-pas Euler au deuxième intervalle réduit le dépassement à 3,91 % et le retard à 0,040 s, avec une largeur portée à 0,702 s. Un pas θ au deuxième intervalle donne un dépassement de 4,32 %, un retard de 0,062 s et une largeur de 0,668 s. Avec 24 cellules, quatre paires après le premier Euler donnent un dépassement de 0,21 %, un retard de 0,040 s et une largeur de 1,069 s. Cette dernière amélioration concerne un horaire et une équation linéaire figés. Les variantes essayées pour 20 cellules ne suppriment pas le compromis entre dépassement et étalement. La règle actuelle de lissage est conservée. L'oracle chiffre son domaine et fournit une référence pour une future méthode sans transférer cette qualification au système non linéaire.

## Reproduction

```sh
out="$(mktemp -d)"
for case in c1-local c1-domain front-domain; do
  docker compose run --rm --no-deps -T back cargo run --locked --offline \
    -p gazflow-core --no-default-features --example b14_active_maneuvers -- "$case" \
    > "$out/$case.jsonl"
done
PYTHONDONTWRITEBYTECODE=1 python3 docs/science/validation/transient/b14/check_regularity.py \
  "$out/front-domain.jsonl" "$out/c1-local.jsonl" "$out/c1-domain.jsonl" > "$out/regularite.json"
```
