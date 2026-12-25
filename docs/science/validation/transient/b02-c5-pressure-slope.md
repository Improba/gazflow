# B02 · Ruptures de pente du régulateur C5

Le cas C5 adaptatif à 500 m atteint 14 400 s avec les deux bascules, les valeurs C2 et quatre rejets. Trois sont des détections de changement de mode. Le quatrième est un dépassement de l'estimation au début de la rampe descendante à 7 200 s. Le pas imposé de 60 s garde quatre rejets et aucune réduction. À 250 m, le cas adaptatif compte cinq rejets avec le stockage par défaut des conduites, la [relaxation thermique](../../model/02-pipe.md#stockage-à-relaxation-thermique) depuis le 25 décembre 2026 (trois en stockage isotherme, valeur publiée auparavant).

```sh
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core \
  --test transient_mode_hysteresis -- --nocapture

docker compose run --rm --no-deps back cargo test --locked -p gazflow-core \
  --test transient_mode_hysteresis c5_measures_the_trajectory -- --ignored --nocapture
```

La deuxième commande compare la trajectoire à 500 m aux calculs imposés à 125 m / 1 s et à 62,5 m / 0,5 s sur la fenêtre 3 600 à 3 630 s. Les calculs utilisent des pas supérieurs au plancher de Courant de leur maillage.

Le modèle utilise une conduite horizontale de 10 km, un diamètre de 0,5 m, un gaz parfait avec `χ = RT = 150 000 m²/s²` et un coefficient de Darcy de 0,02. Le régulateur porte les consignes 50 kg/s et 45 bar absolus. La pression aval imposée monte de 40 à 43 bar entre 0 et 3 600 s, reste constante jusqu'à 7 200 s, revient à 40 bar à 10 800 s puis reste constante jusqu'à 14 400 s. Les instants de rupture appartiennent déjà au calendrier du calcul. [Définition et critères C5](../../model/10-organes-pilotes.md#c5-transitoire--aller-et-retour-sans-oscillation-acceptation-commune-de-létape)

À la fin des deux paliers, les références sont déterminées par `p_b² − p_c² = K q²`, avec `K = χ λ L/(D A²)`. Pour `p_c = 4 300 000 Pa`, la consigne de pression donne `p_b = 4 500 000 Pa` et `q = 33,628740252 kg/s`. Pour `p_c = 4 000 000 Pa`, la consigne de débit donne `q = 50 kg/s` et `p_b = 4 459 902,852 Pa`. Les tolérances du test sont `10⁻⁴` en relatif sur le débit et 50 Pa sur la pression. Les bascules doivent être exactement deux et se produire dans les rampes correspondantes. Ces références décrivent les équilibres attendus. La trajectoire au voisinage des ruptures reste une sortie du solveur.

## Reprise estimée

Le calendrier fournit les pentes droite et gauche de la pression imposée. Le contrôleur réduit le pas avant le nœud en gardant de la place pour les derniers pas. Au nœud, Euler implicite vise son propre minimum admissible, 0,645497870 s dans C5. Le pas effectivement essayé respecte aussi la borne du rapport avec le pas précédent. Hors récupération, TR-BDF2 conserve son estimateur et ses planchers habituels.

Pour une maille, soit `y = (ρ̄, q̄)` le couple des moyennes des deux ports. Les équations discrètes donnent `f₀ = ẏ(t₀)` au début du pas. Le défaut d'Euler mesuré par rapport à la quadrature trapézoïdale est `d = (y₁ − y₀ − h f₀)/2`. Cela suit de `y₁ − y₀ = h f₁` pour Euler, donc `d = h(f₁ − f₀)/2`. L'assemblage projette ce défaut dans les lignes à inertie et de continuité avec leurs échelles physiques. Les lignes algébriques ont un second membre nul, y compris l'équation de quantité de mouvement d'une maille quasi stationnaire.

La résolution linéaire utilise la tangente implicite exacte au point final, avec l'ensemble actif de Newton. Cette tangente applique le filtre de la forme `(I − h J₁)⁻¹` dans les variables différentielles. Elle demande une factorisation supplémentaire sur chaque pas de reprise estimé. Cette factorisation entre dans le compteur de l'état accepté. Le compteur d'étages et celui des rejets couvrent les essais refusés, dont le nombre de factorisations n'est pas publié. La correction est reprojetée en masses volumiques par la dérivée de l'EOS, et en débits moyens de maille. Les planchers absolus et la tolérance relative proviennent des contrôles de l'étude. Un défaut normalisé supérieur à un compte comme rejet. La reprise conserve l'état Euler et son bilan de masse lorsqu'elle passe le contrôle. Le principe du filtrage de raideur est celui étudié par Hosea et Shampine pour leur estimateur TR-BDF2. Ici, le défaut et la tangente sont ceux d'Euler implicite. [Hosea et Shampine, 1996, §3](https://doi.org/10.1016/0168-9274(95)00115-8)

À 3 600 s, dans le relevé de défaut au plancher d'Euler, la plus grande contribution du débit passe de 1,8354 brute à 0,8271 filtrée. Le prototype de filtrage de l'embarqué TR-BDF2 reste supérieur à un au plancher de son pas unique (2,203867582 s), de 3,4440 brut à 1,6184 filtré. L'embarqué TR-BDF2 est donc conservé tel quel hors des courtes reprises.

Les écarts ci-dessous comparent les pressions aux points communs, les moyennes des débits aux mêmes extrémités de maille et le stock total. Les séries imposées sont interpolées linéairement dans le temps aux instants acceptés du calcul à 500 m. Valeurs avec le stockage par défaut (relaxation thermique), recalculées le 25 décembre 2026 ; entre parenthèses, celles publiées auparavant en stockage isotherme.

| Comparaison | Premier pas après 3 600 s, Pa / kg/s / kg | Maximum sur 3 600 à 3 630 s, Pa / kg/s / kg |
|---|---:|---:|
| Adaptatif 500 m et imposé 125 m / 1 s | 4,49 / 0,00080 / 0,0073 (2,57 / 0,00066 / 0,0114) | 30,41 / 0,01016 / 0,1978 (34,40 / 0,01385 / 0,2433) |
| Adaptatif 500 m et imposé 62,5 m / 0,5 s | 1,92 / 0,00043 / 0,0114 (1,15 / 0,00048 / 0,0149) | 30,09 / 0,00967 / 0,1992 (34,94 / 0,01326 / 0,2436) |
| Imposés 125 m / 1 s et 62,5 m / 0,5 s | 5,17 / 0,00197 / 0,00024 (5,48 / 0,00195 / 0,00022) | 8,12 / 0,00317 / 0,00065 (8,25 / 0,00383 / 0,00092) |

Le relevé de défaut au plancher d'Euler ci-dessus, les variantes et le balayage de maillage qui suivent ont été obtenus en stockage isotherme avec le contrôleur de leur époque et n'ont pas été recalculés.

Le premier pas effectivement retenu après 3 600 s dure 0,676485551 s, compte tenu du rapport au dernier pas avant le nœud. Le premier écart de débit à la référence fine reste sous l'échelle locale d'environ 0,0034 kg/s. L'écart maximal sur la fenêtre dépasse cette échelle. La fenêtre mesure à la fois l'accumulation dans le temps et la sensibilité au maillage. Les deux références utilisent le schéma boîte de GazFlow et éprouvent le raffinement du calcul, avec une indépendance limitée au régime de pas et au maillage.

## Plancher et pistes antérieures sur le contrôleur d'origine

Avec `Λ = √χ = 387,298335 m/s`, le plancher d'un étage implicite à 500 m vaut `Δx/(2Λ) = 0,645497224 s`. Pour TR-BDF2 avec doublement du pas, chaque demi-pas a deux étages implicites de fraction `d = (2 − √2)/2`. Le plancher du pas entier vaut donc `2 × 0,645497224/d = 4,407730756 s` avant la marge numérique. La valeur de 4,407735164 s observée dans la reproduction inclut la marge du contrôleur et celle de l'arithmétique flottante. Le temps de traversée acoustique de la conduite vaut 25,82 s. Le plancher et le temps de relaxation n'ont pas la même signification. [Analyse du schéma boîte et du CFL inverse](https://doi.org/10.1017/S0956792522000079) · [Contrôle du pas dans GazFlow](../../model/07-numerics.md#calendrier-et-contrôle-du-pas)

Dans le dernier essai refusé à 3 600 s, la plus grande contribution vient du débit moyen de la 19e maille sur 20, à 750 m de l'extrémité aval. Le pas entier donne 33,407971771 kg/s et les deux demi-pas 33,418866680 kg/s. Pour une différence de 0,010894909 kg/s, la normalisation actuelle donne 1,086377 après division par `2² − 1`. Le maximum de la composante de densité ne vaut que 0,015937. L'écart dominant porte donc sur la quantité de mouvement de la conduite, près de la pression dont la pente change.

Les variantes ont été testées dans une copie, en conservant le profil, le maillage de 500 m et les seuils du test. Le premier pas de reprise vise le plancher propre à la méthode. Les essais qui utilisent un estimateur conservent les tolérances du modèle. La variante Euler sans estimation étudie l'amortissement, avec la même reprise que celle utilisée pour les sauts déclarés.

| Variante | Observation sur C5 |
|---|---|
| TR-BDF2 doublé, dernier pas raccourci avant le nœud | Le dernier pas dure 11,697609 s et atteint exactement 3 600 s. Le pas suivant reste refusé au plancher, avec une erreur de 1,086379. |
| Euler implicite doublé à partir du nœud | À 3 600 s, erreur 1,083888 au plancher du pas doublé de 1,290995740 s. |
| TR-BDF2 embarqué brut avec le dérivé du dernier étage conservé | À 3 600 s, erreur 3,443988 au plancher du pas unique de 2,203867582 s. Le filtrage de raideur de Hosea et Shampine n'est pas appliqué. |
| Euler implicite, défaut brut de quadrature trapézoïdale | À 3 600 s, erreur 1,835410 à 0,645497870 s. Le défaut est `(h/2)[f(t+h,y_h) − f(t,y_0)]`, évalué sur les composantes différentielles et normalisé comme dans le doublement de pas. |
| Un pas d'Euler de reprise à chaque rupture de pente, sans contrôle local sur ce pas | L'horizon, les valeurs C2 et les deux bascules sont retrouvés. Treize rejets sont comptés, dont onze pour erreur locale après le premier changement de mode. |

L'estimation embarquée brute peut amplifier des composantes raides. Ces essais n'établissent aucune borne d'erreur pour un estimateur filtré. Le cas C2 vérifie les valeurs après relaxation. Un essai de reprise filtrée devrait aussi contrôler la dynamique locale sur une référence indépendante ou résolue en espace et en temps. [Hosea et Shampine, 1996, analyse de l’estimateur TR-BDF2](https://doi.org/10.1016/0168-9274(95)00115-8)

## Sensibilité au maillage

Balayage avec le contrôleur d'origine et le même profil. La longueur indiquée est le maximum demandé au mailleur. Pour chaque horizon atteint, les vérifications C2 et les deux bascules ont été exécutées. Le budget adaptatif de quatre rejets reste un critère du témoin original à 500 m.

| Maille maximale demandée | Mode de calcul | Pas acceptés | Rejets ou motif d'arrêt |
|---:|---|---:|---|
| 500 m | Adaptatif TR-BDF2 | Partiel | Erreur 1,086377 à 3 600 s, plancher 4,407735164 s |
| 475 m | Adaptatif TR-BDF2 | Partiel | Erreur 1,004353 à 3 600 s, plancher 4,007031967 s |
| 450 m | Adaptatif TR-BDF2 | 96 | 56 |
| 425 m | Adaptatif TR-BDF2 | 94 | 56 |
| 400 m | Adaptatif TR-BDF2 | 92 | 55 |
| 375 m | Adaptatif TR-BDF2 | 89 | 51 |
| 350 m | Adaptatif TR-BDF2 | 86 | 45 |
| 300 m | Adaptatif TR-BDF2 | 86 | 47 |
| 250 m | Adaptatif TR-BDF2 | 89 | 53 |
| 500 m | Pas imposé de 60 s | 249 | 4, aucune réduction de pas |

Sur les mailles testées de 450 à 250 m, un pas peut respecter simultanément la limite d'erreur et le plancher. Le nombre de rejets reste entre 45 et 56. Le pas imposé satisfait son propre témoin dans les tolérances documentées. Le mode à pas imposé ne calcule pas d'estimation locale.

Les rejets qui suivent un changement de régime et le refus au nœud de pente sont deux observations distinctes. Les résultats de ce banc construit qualifient les équilibres de la fiche C5 et la détection des bascules aux conditions testées. Les marges de régulation et la trajectoire de pression transitoire demandent encore une référence indépendante.
