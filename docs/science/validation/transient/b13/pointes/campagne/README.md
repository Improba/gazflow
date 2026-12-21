# GasLib-135, doublement de pas à 1 800 s sur quatre pointes

Le doublement TR-BDF2 avec un plafond de 1 800 s et un minimum demandé de
15 s respecte les critères horaires B13 pour les pointes de 0,01 %, 1 %, 5 %
et 10 %. À 10 %, la simulation dure 8,243 s en médiane et l’écart maximal
de stock atteint 8,442 kg à midi, sur un seuil de 10 kg.

Sur la journée calme à 0,01 %, la configuration habituelle à 300 s avec
un minimum demandé de 60 s donne une médiane de 9,599 s. Deux des trois
mesures sont sous 10 s et la troisième atteint 10,065 s. À 1 800 s et 15 s,
la même journée passe à 1,665 s en médiane. L’écart maximal de stock face
à 75 s passe de 0,000201 à 0,009992 kg.

[Mesures, diagnostics et empreintes](mesures.json) · [Protocole avant lancement](plan.json) · [Reproduction](reproduction.md)

[Calcul local complet avec et sans table](cli.md) · [Minima de stock entre les heures](../minima.md)

## Contrôle numérique

Les soutirages de la nomination publiée suivent une rampe linéaire de
0 h à midi, puis redescendent à leur valeur initiale à minuit. Les
simulations conservent les 29 stations en dérivation forcée, les
141 conduites, les 3 533 mailles et le plafonnement des longueurs de
maille à 2 km. La fermeture utilise du méthane à 288,15 K et la table
GERG du banc D14, sur le moteur `13c2553` recompilé avec Rust 1.88.0.

Les maxima comparent les 135 pressions nodales absolues, les 170 débits
signés et le stock total aux 24 heures rondes, de 1 h à 24 h, sans
interpolation. Les huit simulations à pas fixes atteignent 24 h avec
576 pas à 150 s et 1 152 pas à 75 s, sans rejet. Le seuil de bilan à 24 h
est de 1 g en valeur absolue. La paire 150/75 s doit en outre rester
dans le quart des seuils de trajectoire, soit 25 Pa, 0,0025 kg/s et
2,5 kg. [Critères B13](../../README.md)

| Pointe | Pression (Pa) | Débit (kg/s) | Stock (kg) | Plus grand bilan absolu (g) |
|---:|---:|---:|---:|---:|
| 0,01 % | 0,000289 | 0,000000070 | 0,000201 | 0,02230 |
| 1 % | 0,029123 | 0,000006833 | 0,020883 | 0,01201 |
| 5 % | 0,150012 | 0,000031796 | 0,102485 | 0,00746 |
| 10 % | 0,310030 | 0,000058645 | 0,200605 | 0,00039 |

L’adaptatif est comparé au pas fixe de 75 s avec les seuils de 100 Pa,
0,01 kg/s et 10 kg. Le bilan signé à 24 h mesure le défaut de conservation
de chaque trajectoire. Les 20 passages adaptatifs, chauffes comprises,
satisfont les critères.

| Pointe | Plafond / minimum demandé (s) | Pas acceptés / rejetés | Pression (Pa) | Débit (kg/s) | Stock (kg) | Bilan signé (g) |
|---:|---:|---:|---:|---:|---:|---:|
| 0,01 % | 1 800 / 15 | 48 / 0 | 0,014345 | 0,000000518 | 0,009992 | +0,00397 |
| 1 % | 1 800 / 15 | 61 / 2 | 0,624061 | 0,000023138 | 0,819123 | +0,01774 |
| 5 % | 1 800 / 15 | 79 / 7 | 1,005661 | 0,000050864 | 2,564864 | +0,01609 |
| 10 % | 1 800 / 15 | 90 / 18 | 1,318770 | 0,000085844 | 8,441646 | +0,01270 |
| 0,01 % | 300 / 60 | 288 / 0 | 0,000289 | 0,000000070 | 0,000201 | +0,01142 |

À 5 %, le plus grand pas accepté vaut 1 642,671 s. À 10 %, les pas
s’étendent de 38,747 à 1 800 s. L’écart de stock à midi est à 1,558 kg
du seuil pour la pointe de 10 %. Les deux références établissent leur
accord sur cette grille et à ce maillage. Une mesure d’ordre temporel
requiert plusieurs raffinements successifs. Le [contrôle de raffinement](../raffinement.md)
montre l’effet de lectures plus rapprochées et de changements de maillage.

## Durées après chauffe

Un passage de chauffe et trois passages chronométrés par configuration
adaptative, en série sur poste partagé, avec un quota Docker de deux CPU
sans affinité et deux fils Rayon. Le temps de simulation porte sur
`simulate`. Le processus inclut l’initialisation, l’export et le calcul
des empreintes. Les trajectoires, l’état final et les compteurs concordent
entre passages d’une même configuration.

| Pointe | Plafond / minimum demandé (s) | Simulation médiane (s) | Étendue de simulation (s) | Sous 2 s | Processus médian (s) |
|---:|---:|---:|---:|---:|---:|
| 0,01 % | 1 800 / 15 | 1,665 | 1,627 à 1,665 | 3/3 | 1,987 |
| 1 % | 1 800 / 15 | 4,076 | 4,023 à 5,402 | 0/3 | 4,519 |
| 5 % | 1 800 / 15 | 4,715 | 4,679 à 4,739 | 0/3 | 5,167 |
| 10 % | 1 800 / 15 | 8,243 | 7,376 à 8,759 | 0/3 | 8,877 |
| 0,01 % | 300 / 60 | 9,599 | 9,593 à 10,065 | 0/3 | 12,013 |

La cible historique de 2 s reste un repère de chronométrage. Les 12
passages mesurés à 1 800 s tiennent 10 s sur ce poste. Les durées
décrivent ce banc et cette charge. Le banc relève le bilan de masse
cumulé dans l’état du solveur. La synthèse des limites nodales
`node_pressure_limits` appartient au parcours d’étude et son coût
relève d’une mesure CLI ou API.

Le relevé conserve les deux valeurs et l’heure de chaque maximum, les
défauts de bilan, toutes les tentatives et leurs empreintes. Le contrôle
relit les exports à chaque pas accepté, dont l’arborescence figure dans
le guide. [Relevé complet](mesures.json) · [Contrôle B13](controle.py)
