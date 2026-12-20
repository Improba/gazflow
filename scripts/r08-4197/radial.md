# R08 · Douze secteurs terminaux régulés simultanément

**G est une hypothèse de calcul stationnaire.** La nomination publique `hot_2476` fixe les débits. Aucun des douze régulateurs retenus ne comporte de consigne locale publiée dans le XML. Les pressions proposées ci-dessous dérivent des bornes du réseau, sans ajustement après mesure. Le [témoin A/B](README.md) fournit le même gaz global, la même nomination, les mêmes pertes et la même référence à `source_11`. Les autres commandes restent celles de B.

## Règle de sélection avant le calcul

Le [lecteur](radial.py) enlève tour à tour chacun des 103 régulateurs sans dérivation interne. Il garde toutes les autres liaisons, même à débit nul. Sur 78 départs, un autre chemin subsiste entre les brides. Parmi les 25 restants, quatre avals contiennent une source, quatre autres comprennent un appareil ou une liaison autre qu’une conduite, deux comportent une boucle et trois ne livrent aucun soutirage net positif dans un arbre sans injection.

Les douze secteurs restants sont disjoints, brides amont comprises. Ils couvrent 111 nœuds aval et 99 conduites. Les 36 sorties totalisent 11 518,677 m³ normaux/h, dont six sorties à débit nul. Le départ 28 alimente directement sa sortie. L’absence de conduite aval est admise. Les huit zones potentiellement flottantes du contrôle A/B restent vérifiées séparément.

Pour chaque arbre, la borne basse est le maximum des minima nodaux aval. La borne haute est le minimum des plafonds des nœuds aval, des conduites et de la bride aval du régulateur. Le milieu maximise la plus petite marge dans l’hypothèse simplifiée d’une pression uniforme. Il s’agit de la consigne à la bride. Le calcul complet doit encore vérifier les pressions réellement obtenues dans chaque maille. Les limites de la bride amont et le différentiel interne sont contrôlés d’abord avec l’amont mesuré en B puis avec les valeurs calculées en G.

| Départ | Sorties | Intervalle commun (Pa abs) | Consigne (Pa abs) | Dépassements en B, nœuds et conduites |
| --- | ---: | ---: | ---: | ---: |
| 17 | 1 | 451 325 à 501 325 | 476 325 | 1 |
| 27 | 2 | 901 325 à 1 601 325 | 1 251 325 | 2 |
| 28 | 1 | 301 325 à 2 101 325 | 1 201 325 | 1 |
| 47 | 3 | 105 325 à 301 325 | 203 325 | 5 |
| 62 | 1 | 201 325 à 351 325 | 276 325 | 3 |
| 64 | 1 | 701 325 à 901 325 | 801 325 | 3 |
| 67 | 11 | 501 325 à 801 325 | 651 325 | 42 |
| 82 | 7 | 1 201 325 à 1 601 325 | 1 401 325 | 9 |
| 113 | 4 | 501 325 à 1 101 325 | 801 325 | 13 |
| 115 | 3 | 301 325 à 481 325 | 391 325 | 6 |
| 116 | 1 | 131 325 à 152 325 | 141 825 | 0 |
| 120 | 1 | 201 325 à 401 325 | 301 325 | 5 |

La règle retrouve les réglages de B, E62 et [F120](scaled.md). Elle change la manière de définir les essais 28 et 64, précédemment écartés. Au 28, le plafond de la bride est plus bas que celui de `sink_178`. Le milieu du seul intervalle de la sortie aurait dépassé la limite technique. Au 64, le même calcul aurait placé la commande exactement au plafond de l’appareil.

Le [test Rust](../../back/crates/gazflow-io/tests/r08_4197_radial.rs) garde le 116 en service à 141 825 Pa. Pour les onze autres départs, l’amorce conserve les rapports de pression de B en replaçant la bride à la consigne, comme pour F120. Le banc parcourt les conduites dans les deux sens et ajuste 107 pressions nodales et cinq intérieures. Tous les débits initiaux restent ceux de B. Le lecteur reconstruit ces valeurs par les coupures XML et vérifie le SHA-256 de l’amorce complète, `504198496c543462b6ff43216c417bc655272f5a11460c7ea28534ff48a22492`.

## Critères et limites

- Exiger les bilans et la livraison de l’intégralité de la nomination selon les [critères A/B](README.md#critères-fixés-avant-essai). Contrôler indépendamment chaque sortie des douze secteurs à 10⁻¹² relatif en volume normal. Une nomination nulle doit rester nulle.
- Vérifier le sens et le débit massique de chaque conduite par sommation des soutirages au-delà de sa coupe. Le chemin unique prend en compte les branches mortes et les débits négatifs selon le sens XML. L’écart admis est celui de la continuité du banc. Pour les limites en volume normal, contrôler la somme nominale signée et le débit observé converti à chaque masse volumique normale des sorties à débit positif du même secteur.
- Exiger douze régulateurs actifs en débit direct, à 1 Pa près des consignes de bride. La détente interne doit être positive. Conserver les deux pertes de 50 000 Pa du 115, de 100 000 Pa du 116 et de 75 000 Pa des dix autres appareils. Aucune tolérance sur les limites techniques, les pressions nodales ou les plafonds de conduite, points intérieurs compris.
- Corriger **les 28 nœuds et les 62 conduites** hors limites en B dans ces secteurs. Vérifier leurs identifiants et refuser tout nouveau dépassement de pression ailleurs. Le maintien de l’ensemble des références flottantes de B est impératif. Le contrôle réexamine les huit zones, en particulier les coupures 83 et 81 de l’îlot `innode_3139`.
- Conserver les refus des essais [C, D](restart.md), [E17 et E120](isolated.md). E17 avait rétabli `sink_616` sans nouveau dépassement mais avait amené la marge de fermeture du 83 à zéro, supprimant une référence flottante. Une amélioration sur les autres secteurs ne compense pas cet écart s’il réapparaît en G. Le lecteur publie aussi les marges et débits de chaque arbre lorsque la résolution converge.

Un succès concerne uniquement cet état stationnaire, ces douze secteurs et ces critères. Il ne valide ni le reste des appareils, ni les pressions encore hors limites, ni une journée de livraison. Un échec du solveur ne suffit pas pour conclure à l’impossibilité de la nomination.

## Reproduction

Utiliser le corpus externe `DAT`, le journal A/B `AB`, les dossiers de mesure historiques `C`, `D`, `E`, `F` contenant les journaux et statuts originaux, et un dossier neuf `OUT` hors dépôt. La trace d’E est relue depuis l’archive. La résolution G utilise le noyau sans la sonde de diagnostic.

```sh
a=scripts/r08-4197
python3 -B "$a/test_radial.py" "$DAT" "$AB" "$C" "$D" "$E" "$F"
python3 -B "$a/radial.py" "$DAT" "$AB" "$C" "$D" "$E" "$F" > "$OUT/preflight.json"
rc=0
docker compose run --rm --no-deps -T -v "$AB:/evidence/r08.log:ro" back \
  cargo test --locked --release -p gazflow-io --test r08_4197_radial g_radial_sectors \
  -- --ignored --exact --nocapture > "$OUT/g.log" 2>&1 || rc=$?
printf '%s\n' "$rc" > "$OUT/g.status"
python3 -B "$a/radial.py" "$DAT" "$AB" "$C" "$D" "$E" "$F" "$OUT" > "$OUT/radial.json"
```

Sans dossier de G, seul le précontrôle est effectué. Avec G, le code 0 exige `radial_effect=true`, le code 2 signale un refus ou un critère non satisfait et le code 1 une preuve invalide. Les sources et l’attribution de GasLib figurent dans la [fiche A/B](README.md).

## Mesure G du 18 décembre 2026

**Les douze secteurs satisfont simultanément le critère local.** Le lecteur figé avant la mesure renvoie `radial_effect=true`. La comparaison avec B retrouve exactement les 28 nœuds et 62 conduites attendus, sans autre disparition ni apparition de dépassement. Les 36 sorties totalisent 11 518,677 m³ normaux/h livrés. Les six nominations nulles restent nulles.

| Mesure stationnaire | B | G |
| --- | ---: | ---: |
| Nœuds hors limites | 697 | 669 |
| Conduites hors limites | 2 029 | 1 967 |
| Références flottantes | 7 | 7 |
| Pression de sink_178 (Pa abs) | 9 567 895,78 | 1 201 325,00 |
| Marge aval du régulateur 28 (Pa) | −7 466 570,78 | +900 000,00 |

Les douze régulateurs sont actifs en sens direct. Seuls les onze régulateurs ajoutés changent de mode. L’écart maximal à la consigne est inférieur à 10⁻⁹ Pa dans les valeurs enregistrées. Les sorties `sink_349`, `sink_926` et `sink_970` atteignent respectivement 276 212,21, 141 841,05 et 300 337,38 Pa absolus. La marge nodale minimale du périmètre vaut 10 483,95 Pa sur `sink_926`. Le 28 délivre 855,740463203 m³ normaux/h à `sink_178`. Sa détente interne atteint 8 366 570,78 Pa et les deux pertes de 75 000 Pa sont conservées.

Le 17 ramène `sink_616` à 476 290,86 Pa absolus. Les régulateurs 83 et 81 restent fermés à débit nul avec des marges de fermeture de 14 177,17 et 130 671,02 Pa. La référence de `innode_3139` reste à 9 631 099,84 Pa. Les sept identifiants et valeurs des références flottantes coïncident avec B. E17 reste refusé dans son propre essai, où la marge du 83 avait atteint zéro. La différence de parcours et les commandes simultanées ne permettent pas d’attribuer le maintien de cette référence à un réglage particulier.

Après 26 itérations de qualité, le défaut nodal maximal vaut 5,56 × 10⁻¹³ kg/s pour 4,155 × 10⁻¹⁰ kg/s admis. Le défaut maximal entre un débit de conduite ou de régulateur et la somme signée des soutirages des douze secteurs vaut 4,55 × 10⁻¹⁵ kg/s. Sur le réseau complet, l’écart maximal à la nomination est de 4,16 × 10⁻¹² kg/s.

**Le réseau reste hors limites.** Le plus grand dépassement nodal atteint 8,938 MPa sur `sink_461`, celui des conduites 3,104 MPa sur `pipe_3227`. Les douze arbres n’épuisent ni les secteurs maillés ni ceux qui incluent d’autres appareils ou injections. L’étude reste stationnaire et les commandes demeurent des hypothèses.

- Journal G de SHA-256 `fba547a10c9aaf6aaeb2dc453c5398e7b1fabff60c744b48f3513efcb92e3c7b`.
- Commandes G de SHA-256 `d1533a520681eaf3dbd145e8fa710af1799d5f105a52ff8b11d4356d0272a81e`.
- Lecteur `radial.py` de SHA-256 `49eab4d7ef54efb598f66fdcc4ff175463741fce9ba767b2b1784407ab3bf584`.

Le [rejeu des secteurs bouclés et des huit zones suivantes](sectors.md)
reprend le journal G sans modifier les douze commandes initiales.
