# B02 · Ruptures de pente du régulateur C5

L'essai de référence à 500 m s'arrête à 3 600 s. Son estimation locale normalisée vaut 1,086377 au plus petit pas TR-BDF2 admissible, 4,407735164 s. Les reprises essayées ne satisfont pas simultanément l'erreur locale, les valeurs C2, les deux bascules et le budget de quatre rejets. Le test adaptatif C5 reste ignoré. Le témoin à pas imposé est exécuté normalement.

## Reproduction

Depuis la racine du dépôt, sur la révision `df9a21e05785cf980260085ae9d1e758ff24d282` ou avec le même noyau. Les essais ci-dessous utilisent le jeu construit dans `transient_mode_hysteresis` et fonctionnent sans corpus externe.

```sh
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core \
  --test transient_mode_hysteresis -- --ignored --nocapture

docker compose run --rm --no-deps back cargo test --locked -p gazflow-core \
  --test transient_mode_hysteresis --test transient_controlled_devices \
  --test transient_station --test transient_reference \
  --test transient_estimator --test transient_network
```

La première commande exécute un test et renvoie le code 101 avec `IllPosed`. La seconde passe 30 tests avec deux cas adaptatifs ignorés, le régulateur C5 à 500 m et la station C4 au budget de quatre rejets. Les références gelées et leur reproduction parallèle au bit près passent.

Le modèle utilise une conduite horizontale de 10 km, un diamètre de 0,5 m, un gaz parfait avec `χ = RT = 150 000 m²/s²` et un coefficient de Darcy de 0,02. Le régulateur porte les consignes 50 kg/s et 45 bar absolus. La pression aval imposée monte de 40 à 43 bar entre 0 et 3 600 s, reste constante jusqu'à 7 200 s, revient à 40 bar à 10 800 s puis reste constante jusqu'à 14 400 s. Les instants de rupture appartiennent déjà au calendrier du calcul. [Définition et critères C5](../../model/10-organes-pilotes.md#c5-transitoire--aller-et-retour-sans-oscillation-acceptation-commune-de-létape)

À la fin des deux paliers, les références sont déterminées par `p_b² − p_c² = K q²`, avec `K = χ λ L/(D A²)`. Pour `p_c = 4 300 000 Pa`, la consigne de pression donne `p_b = 4 500 000 Pa` et `q = 33,628740252 kg/s`. Pour `p_c = 4 000 000 Pa`, la consigne de débit donne `q = 50 kg/s` et `p_b = 4 459 902,852 Pa`. Les tolérances du test sont `10⁻⁴` en relatif sur le débit et 50 Pa sur la pression. Les bascules doivent être exactement deux et se produire dans les rampes correspondantes. Ces références décrivent les équilibres attendus. La trajectoire au voisinage des ruptures reste une sortie du solveur.

## Plancher et reprises examinés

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
