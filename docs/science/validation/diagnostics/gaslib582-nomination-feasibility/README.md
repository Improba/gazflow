# Faisabilité des nominations publiées de GasLib-582 (`mild_618`) et GasLib-135

Étude du 6 décembre 2026, faite sur la base `e54e9dc`. Le constat de départ figure dans le [plan des lots](../../../../plans/plan-noyau-v2-lots.md) et dans le [README des nominations](../../nominations/README.md) : statut `not_found`, avec une somme de violations normalisées de 2,41 sur 582 et de 0,103 sur 135.

## Verdict

Avec les décisions discrètes que fixe notre étude, `mild_618` n'est pas faisable dans notre modèle. Ce verdict ne vaut pas pour le problème que traite GasLib. La cause établie se trouve dans les décisions discrètes : notre étude fige des décisions que la référence laisse libres. Cela vaut pour l'état des vannes, le mode des 21 régulateurs à by-pass interne, la configuration des stations, et une configuration est même hors de l'ensemble admissible publié. Une seconde cause est structurelle : le gaz combustible est prélevé sur des nominations publiées équilibrées sans lui. La lecture des données est correcte. L'optimiseur local n'est en cause qu'au second ordre, parce qu'il ne choisit pas les décisions discrètes. Nous ne savons pas si `mild_618` est faisable : aucune source publique ne donne de statut pour cette nomination.

## Ce que dit la littérature

- Les nominations ne sont pas garanties faisables. Les 4227 nominations de 582 sont le jeu SN4 de Pfetsch et al., tiré sur des distributions historiques puis complété par équilibrage. Sur le réseau OGE d'origine, 694 sont prouvées infaisables par MILP, 3510 sont faisables et 23 restent indécises. GasLib dit seulement que la faisabilité des instances déformées est « comparable » à celle de l'original. Le jeu à 95 % existe parce que ces nominations sont difficiles à résoudre ([GasLib, Data 2017, §2.1.6](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf) ; [Pfetsch et al., ZR-12-41](https://opus4.kobv.de/opus4-zib/files/1653/ZR-12-41_revised.pdf)).
- La méthode de référence a deux étages. Un premier étage (MILP, MINLP, RedNLP ou MPEC) choisit toutes les décisions discrètes : vannes, mode actif/by-pass/fermé des régulateurs, configurations de stations. Un NLP détaillé les fixe ensuite et minimise des écarts pondérés. Ce NLP utilise des cartes biquadratiques avec entraînements, une approximation lisse de Prandtl-Colebrook et la compressibilité AGA à température constante. Un écart non nul « ne fournit aucune information décisive » ([Pfetsch et al.](https://opus4.kobv.de/opus4-zib/files/1653/ZR-12-41_revised.pdf)).
- Le gaz combustible est négligé dans les bilans du NLP de référence. Les débits des `.scn` sont fixés pour équilibrer exactement entrées et sorties. Le `.net` porte des bornes de débit de nœud « très larges ». Les bornes de pression du `.scn` se coupent avec celles du `.net` ([GasLib §2.2](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf)).
- Le fichier `.cdf` de 582 restreint les combinaisons admissibles de décisions à 2 groupes. Le groupe de la station 4 compte 4 décisions et le complexe des stations 1 à 3 en compte 19.
- Schmidt, Steinbach et Willert ont tiré 500 nominations de 582. Leur premier étage n'en résout que 394, et le NLP direct produit de « faux infaisables » ([OO 4602](https://optimization-online.org/wp-content/uploads/2014/10/4602.pdf)). L'identifiant 618 n'apparaît pas parmi les 394 (lecture d'un tableau mal extrait, non confirmée).
- 135 est un réseau « fait main » sans prétention de réalisme, avec une seule nomination et aucune affirmation de faisabilité. Les études de type GasModels résolvent un écoulement optimal à injections libres : elles ne valident pas les nominations ([arXiv 2308.13009](https://arxiv.org/pdf/2308.13009)).

## Confrontation

| Point | Modèle de référence (ZIB/FAU) | GazFlow (étude publiée) | Écart | Effet mesuré |
|---|---|---|---|---|
| Vannes | libres, choisies dans le `.cdf` | 5 vannes fermées à la main (`valve_1, 9, 10, 20, 25`), les autres ouvertes | combinaison hors `.cdf`. Avec `valve_9` et `valve_10` fermées, la station 4 n'a plus d'amont (`innode_63` ne touche que `sink_21`, nominé à 0), alors qu'elle seule peut porter `sink_122` à 74 bar | `sink_21` injecte 3 kg/s et `sink_122` reste à 45 bar. Avec `.cdf` d4 + d2_2_1, la somme passe de 2,41 à 1,84 et `sink_122` à 70,5 bar |
| Régulateurs | actif, by-pass ou fermé, choisis | 21 des 23 imposés en by-pass, parce que `internalBypassRequired=1` vaut by-pass forcé par défaut dans l'exemple | le drapeau signifie « by-pass à représenter » ([03-elements](../../../model/03-elements.md)), pas « by-pass imposé ». L'actif est inassemblable : une perte fixe `pressureLoss*` exige un débit de référence | avec une référence d'essai de 100 kg/s, la somme passe à 0,50. `sink_122` (76,3 bar), `innode_3` et l'étouffement de la station 5 sont levés |
| Configuration du complexe 1-3 | une des 19 décisions | `CV1` fermé, `valve_19` ouverte, `valve_7` ouverte | hors `.cdf`. Parmi les décisions admissibles, d2_2_1 laisse la zone de `innode_3` en impasse (`valve_19` fermée, `CV2` aval seul), alors que la zone injecte 8,4 kg/s | avec d2_5a_1_2, la somme passe à 0,36 |
| Stations | marche, arrêt ou configuration, choisis | toutes en service, configuration fixe, débit ≥ 0 | la station 5 en `config_3` (parallèle) n'est pas assemblable (« undetermined load sharing ») | la station 5 étouffe à 152 kg/s en `config_2` (E2) |
| Gaz combustible | négligé dans les bilans | prélevé au `fuelGasVertex` alors que toutes les frontières, ancre comprise, sont nominées | les nominations sont équilibrées à 2·10⁻¹³ près, et le combustible vaut de 0,5 à 1,5 kg/s pour une tolérance de 10⁻⁶ kg/s | aucune nomination GasLib où une station à gaz porte du débit n'est certifiable, quelles que soient les autres décisions |
| Lecture des données | unités 1000 m³/h normaux, ρ₀ par source, bornes intersectées | ρ₀ = 0,82 sur les 31 sources (valeur du `.net`), intersection `.scn`/`contractPressure*`/`.net` | aucun | les bornes nominées et du `.net` sont lues correctement. Les violations de débit ne viennent ni d'une conversion ni d'une borne de nœud |
| Gaz et frottement | AGA, approximation lisse de Prandtl-Colebrook, T constante | 582 : GERG, Colebrook-White, 288,15 K. 135 : gaz parfait et Nikuradse (convention GasModels) | second ordre sur 582. Sur 135, le gaz parfait est pessimiste (Z = 1) | 135 toutes stations en by-pass : la somme passe de 0,103 à 0,047 en GERG/Colebrook-White |
| Verdict | un écart local non nul n'est pas décisif | `not_found`, sans prétention d'infaisabilité | aucun | cohérent |

Le résumé « plus grandes violations » trompe : le point de phase 1 s'écarte de la nomination partout. Dans E1, des dizaines de sorties nominées à 0 soutirent jusqu'à 11 kg/s et `source_26` injecte 128 kg/s pour 65,5 nominés. La norme L1 étale l'infaisabilité structurelle, si bien que les libellés dominants ne désignent pas la cause.

## Expériences (release, 2 000 itérations, 1 départ)

Les modifications étaient temporaires : recettes et commandes hors dépôt, et deux interrupteurs dans l'exemple pour libérer le débit de l'ancre et donner une référence de perte aux régulateurs. Toutes ont été retirées. Cinq lancements ont échoué dès l'assemblage, en moins d'une seconde : `config_3` de la station 5, deux décisions du complexe et les régulateurs actifs sans référence.

| Essai | Décisions | Somme | Remarque |
|---|---|---:|---|
| E1 | recette publiée (reconfigurée) | 2,41 | reproduit le constat en 24 s |
| E2 | `.cdf` dG_1=d4, dG_2=d2_2_1 | 1,84 | `source_13` (nominée à 0) injecte 100 kg/s |
| E4 | E2 + ancre libre | 1,35 | l'ancre prend le rôle de `source_13`. C'est une relaxation, pas un test du combustible seul |
| E9 | E2 + ancre libre + 21 régulateurs actifs | 0,50 | une impasse demeure autour de `innode_3` |
| E10 | d4 + d2_5a_1_2 + ancre libre + régulateurs actifs | 0,36 | `valve_9` dépasse sa borne de débit. La station 2 porte 225 kg/s |
| 135 | by-pass, gaz parfait / GERG | 0,103 / 0,047 | il ne reste qu'un déficit de 3,4 kg/s entre `source_3` et `sink_95` |
| 135 | les 29 stations en service | 24,6 (statut -1) | pompage généralisé : « tout en service » est aussi mauvais que « tout en by-pass » |

Chaque décision rendue à sa liberté de référence fait baisser la somme. Aucun essai n'atteint la faisabilité. L'espace restant compte 76 combinaisons `.cdf`, 3²¹ états de régulateurs et les configurations de stations : c'est le problème mixte du premier étage de la référence.

## SIMONE

Documenté : SIMONE simule en stationnaire et en dynamique avec des commandes données. Le module d'optimisation stationnaire calcule, « pour des exigences de transport et une manœuvre de réseau données », les consignes des stations et des régulateurs et la configuration interne des machines. L'objectif est l'énergie ou son coût ([optimisation](https://simone.eu/simone-simonesoftware-optimisation.asp), [simulation](https://simone.eu/simone-simonesoftware-simulation.asp)). Le module NSM construit des scénarios à partir des nominations ([NSM](https://simone.eu/simone-simonesoftware-nsm.asp)). La recherche (Pfetsch et al., Schmidt et al.) s'est servie de SIMONE comme référence de modèles de composants et comme outil de contrôle a posteriori des solutions.

Non documenté publiquement : le choix automatique de l'état des vannes et un verdict formel de faisabilité de nomination. Nous supposons que la manœuvre du réseau reste une donnée de l'utilisateur.

Faire aussi bien que SIMONE sur ce cas suppose donc de simuler, et d'optimiser les consignes continues, avec une manœuvre fournie qui tient la nomination. Décider seul de la faisabilité, choix des décisions discrètes compris, relève du problème mixte que ZIB et FAU traitent avec MILP/MINLP. Cela dépasse ce que SIMONE documente.

## Recommandations

1. Lire le `.cdf` dans l'étude NoVa (le lecteur `gaslib::decisions` existe) et en faire des groupes d'alternatives. Étendue : petite, de l'ordre d'une journée.
2. Donner une sémantique explicite au gaz combustible face à une nomination GasLib, soit négligé comme la référence, soit couvert par l'ancre. Sans cela, aucune nomination GasLib avec une station à gaz active n'est certifiable. C'est un choix de modèle à trancher, de l'ordre de la demi-journée.
3. Ne plus imposer le by-pass aux régulateurs à `internalBypassRequired=1`. Il faut pour cela représenter la perte fixe GasLib (Δp constant en mode actif) sans débit de référence arbitraire. C'est une modification de loi avec test et fiche, de quelques jours.
4. Ajouter un premier étage discret, par exemple une relaxation MILP du bilan et des p² sur les décisions `.cdf` et les modes des régulateurs, avant le NLP. L'impasse de d2_2_1 se détecte par le seul bilan. Étendue : plusieurs semaines.
5. Pour 135, chercher une configuration mixte de stations par un premier étage, et cesser de présenter le résultat « tout en by-pass » comme le statut de la nomination.

## Suite du 6 décembre 2026 : décisions `.cdf` et combustible branchés

Les recommandations 1 et 2 sont faites (commits « Brancher les décisions du .cdf GasLib… » et « Borner l'écart de l'ancre… »). L'exemple `nominated_study` lit le `.cdf` (`gaslib::decisions::decision_alternatives`) : chaque groupe devient un groupe d'alternatives, une alternative par décision, et le journal `attempts` porte `choices` (groupe vers décision). L'option `anchor_covers_fuel` borne le débit de l'ancre par `nomination ≤ débit ≤ nomination + combustible`, dans le NLP comme dans le rejeu, et le rapport publie l'écart (`fuel`). La recette « reconfigurée » est supprimée. Le défaut du cœur reste `fixed`.

| Essai (release, 2 000 itérations, un départ) | Somme | Remarque |
|---|---:|---|
| avant : recette reconfigurée, ancre fixée | 2,41 | E1 |
| `d4`/`d2_2_1`, ancre fixée | 1,843 | retrouve E2 |
| `d4`/`d2_2_1`, ancre couvrant le combustible | 1,348 | retrouve E4 (1,35) ; meilleur point des 76 combinaisons |
| `d2`/`d2_2_1`, ancre couvrant le combustible | 1,681 | |
| 135, by-pass, ancre couvrant le combustible | 0,0794 | contre 0,1034 ; combustible nul, un autre point stationnaire |

Sur les 76 combinaisons, 4 s'assemblent dans le NLP. Les 72 autres échouent à l'assemblage : 60 isolent une composante nominée sans référence de pression (station fermée ou vannes qui coupent le réseau), 12 laissent un régulateur ouvert sans by-pass déclaré (`controlValve_1`), donc actif à perte fixe, ce que la loi ne sait pas assembler. Violations restantes du meilleur point : pression minimale nominée de `sink_109` (0,187), étouffement de la station 5 (0,149), débit maximal de `controlValve_9` (0,127), pression minimale de `innode_3` (0,071), débits minimaux nominés de plusieurs puits (0,053 chacun). Le verdict reste `not_found` : l'essai E10 (0,36) repose sur des régulateurs actifs, hors de portée tant que la recommandation 3 n'est pas faite.

Une contrainte couplée `débit − Σ combustible ≤ max` ajoutée à l'ancre sans précaution a fait passer la somme de 1,35 à 127 : quand toutes les autres frontières sont fixées, les bilans l'impliquent déjà et IPOPT perd sa qualification de contraintes. Elle est omise dans ce cas (voir [08-nova](../../../model/08-nova.md)). Restent ouverts : les recommandations 3 (perte fixe GasLib en mode actif), 4 (premier étage discret) et 5 (135).

## Banc du lot A1 avec les régulateurs actifs

Avec la recette versionnée en release, à deux départs et 160 itérations, 16 des 76 combinaisons de `mild_618` s'assemblent contre 4 dans le diagnostic précédent. Les 12 refus liés à l'absence de débit de référence disparaissent. Les 60 autres refus concernent les composantes isolées sans référence de pression. La meilleure somme normalisée vaut 0,362997 pour `d2` et `d2_4a_4g`. Le verdict reste `not_found`. Sur GasLib-135, l'unique configuration s'assemble et la somme reste à 0,079374 avec le même verdict.

## Banc des lots A1 et A2 avec des zones isolées

Sur les mêmes 76 combinaisons et avec les mêmes budgets, 52 atteignent la phase 1, soit 36 de plus qu'après A1 seul. Le journal signale un îlot hors service dans 60 choix. Le bilan élimine 12 configurations avant IPOPT. Dans 12 autres, les deux ports de `compressorStation_1` appartiennent à la même zone après contraction des liaisons sans perte, ce qui empêche son assemblage en compression.

La meilleure somme vaut 0,230036 pour `d3` et `d1_4`. Les deux violations principales portent sur les pressions maximales nominées de `source_27` (0,042053) et de `source_26` (0,041769). Le banc a pris 18 min 40 s et le verdict reste `not_found`. GasLib-135 garde sa somme de 0,079374 et son verdict.
