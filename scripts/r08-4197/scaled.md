# R08 · Trois départs isolés et une reprise locale d’E120

**E62 seule satisfait les critères de l’[essai isolé](isolated.md).** E17 corrige la sortie visée, mais modifie l’ensemble des références flottantes. E120 reproduit le refus observé en C et D. Aucune faisabilité globale n’est établie.

Ces mesures stationnaires sur `hot_2476` conservent la commande de B au départ 116. Le journal des trois cas a pour SHA-256 `2a7c53c716bb3015c4c62f73cb1404fe2dbde633ce160ca9a4a22beb8a2dbd44`. Toutes les pressions sont absolues.

| Observation | E17 | E62 | E120 |
| --- | ---: | ---: | ---: |
| Consigne de bride (Pa) | 476 325 | 276 325 | 301 325 |
| Pression de la sortie (Pa) | 476 290,86 | 276 212,21 | indisponible |
| Marge de la sortie (Pa) | +24 965,86 | +74 887,21 | indisponible |
| Service de la sortie (m³ normaux/h) | 102,929104267 | 102,847313281 | indisponible |
| Nœuds hors limites | 696 | 696 | indisponible |
| Conduites hors limites | 2 029 | 2 027 | indisponible |
| Références flottantes | 6 | 7 | indisponible |

## E17 et E62, deux branches proches par leur géométrie

Les deux sorties sont un mètre plus bas que la bride aval. Deux conduites de diamètre 150 mm couvrent 1,661 km jusqu’à `sink_616` pour E17, et 1,766 km jusqu’à `sink_349` pour E62. Le flux dans `pipe_656` est opposé au sens XML. La pression de la sortie s’écarte de celle de la bride de −34,14 Pa et −112,79 Pa respectivement. Les quatre conduites ont la même rugosité de 0,1 mm. Les pressions de service et les débits diffèrent.

Les deux états respectent le service et les bilans. Le plus grand défaut nodal reste inférieur à 5,59 × 10⁻¹³ kg/s pour un seuil de 4,155 × 10⁻¹⁰ kg/s. Aucun nouveau dépassement de pression n’apparaît par rapport à B. E62 corrige `sink_349`, `pipe_1268` et `pipe_1269`, dont les conduites sont plafonnées à 70 bar. Seul le régulateur 62 change de mode. E17 corrige `sink_616`. Ses conduites étaient déjà sous leur plafond de 200 bar.

Le refus d’E17 tient à l’îlot situé entre les régulateurs 83 et 81. La conduite `pipe_2099` relie `innode_3141` à 112 m d’altitude et `innode_3139` à 147 m sur 2,859 km. Les deux débits de frontière et le débit intérieur sont nuls dans les trois états B, E17 et E62. Les marges de fermeture sont calculées par différence aval moins amont augmentée des deux pertes, soit 150 000 Pa ajoutés.

| État | Marge du 83 entrant (Pa) | Marge du 81 sortant (Pa) | Référence flottante sur innode_3139 |
| --- | ---: | ---: | --- |
| B | 14 177,17 | 130 671,02 | oui |
| E17 | 0,00 | 144 794,84 | non |
| E62 | 144 115,03 | 1 222,53 | oui |

En E17, la pression amont du 83 reste à 9 799 021,47 Pa et l’aval atteint 9 649 021,47 Pa. Le débit est nul et la marge exactement nulle dans les valeurs enregistrées. La projection conserve alors le lien de pression. Le mode passe de `automatic_closed` à `closing_boundary.wide_open`. La pression de `innode_3139` passe de 9 631 099,84 à 9 616 976,02 Pa. Le retrait de cette référence est cohérent avec la loi du régulateur, mais exclut le succès au critère préétabli. Il ne démontre aucun transfert de masse supplémentaire.

## E120, le lien de pression au 28 reste coupé

Les trois amorces à froid sont identiques au départ 28. Les brides valent chacune 10 101 325 Pa. Le débit de 0,197591990 kg/s équilibre le soutirage résolu à cet instant de la première itération de qualité. L’argument de projection vaut −0,0128481. La dérivée du minimum ne relie pas les pressions. Ce constat initial est donc également présent dans les deux cas qui convergent.

| Relevé du départ 28 | Itération Newton | Pression amont (Pa) | Pression aval (Pa) | Lien de pression |
| --- | ---: | ---: | ---: | --- |
| Première étape d’E17 | 41 | 9 718 444,95 | 9 568 444,95 | oui |
| Première étape d’E62 | 45 | 9 718 444,95 | 9 568 444,95 | oui |
| Première étape d’E120 | 3 | 10 100 551,29 | 10 096 343,34 | non |
| Échec final d’E120 | 51 | 10 100 551,29 | 10 096 343,34 | non |

E17 et E62 rétablissent la différence de 150 000 Pa. Après convergence de la qualité, `sink_178` reçoit 855,740463203 m³ normaux/h dans les deux cas. Ses dépassements et ceux de la bride aval restent ceux de [B](restart.md).

E120 stagne après trois itérations. La continuation en pseudo-temps échoue ensuite sur une limite d’itérations. Les deux observations du 28 montrent le même débit positif, un défaut local de continuité nul et un écart de 145 792,05 Pa à la loi ouverte. L’argument de projection reste négatif à −0,0124316. Le diagnostic d’isolement de `sink_178` concerne la dérivée de cette loi sur l’itéré refusé. Il ne mesure pas un débit interrompu.

Le plus grand résidu normalisé vaut 0,341894 sur `controlValve_108[1]`, avec un déséquilibre massique relatif de 8,326 × 10⁻¹³. Cette autre équation est éloignée du départ commandé. Un parcours en largeur du graphe XML non orienté, toutes liaisons incluses, compte au minimum 53 liaisons de la bride amont du 120 à celle du 108 et 73 jusqu’à celle du 28. Le 108 est fermé à débit nul en B, E17 et E62. La trace d’E120 ne donne pas ses pressions. Ni le plus grand résidu ni le premier îlot signalé n’identifie à lui seul la cause première du blocage.

## F120, modifier uniquement l’amorce hydraulique

Le [test](../../back/crates/gazflow-io/tests/r08_4197_scaled.rs) reprend le départ 116 de B et le 120 d’E120, avec la même empreinte de commandes `12cddb95b6814396903261bda9df38e15d9cc9d4bc626cc6ff28099fbedd12f7`. Il propose au solveur les valeurs hydrauliques de B avec cinq pressions initiales ajustées. Aucune modification du réglage, du modèle, des données, des débits de départ, des limites ou des tolérances.

Le 120 alimente seul un arbre de quatre conduites de 2,450 km au total. Chacune a une seule cellule. En B la bride aval vaut 9 430 073,68 Pa, soit environ 31 fois la consigne. Changer uniquement la pression de cette bride créerait un saut artificiel de plus de 9 MPa à la première conduite. On conserve les rapports de pression de B sur ce seul arbre et place l’amorce de bride à la consigne. Pour chaque pression aval, le calcul est `301325 × (p_B / p_B[innode_3211])`.

| Nœud | Altitude (m) | Pression proposée au solveur (Pa) |
| --- | ---: | ---: |
| innode_3211 | 85 | 301 325,00 |
| innode_3030 | 83 | 301 381,93 |
| innode_3032 | 83 | 301 381,73 |
| innode_3031 | 96 | 301 011,62 |
| sink_970 | 96 | 301 011,42 |

Cette approximation conserve le signe des petites variations de B le long du relief. Elle ne modélise pas les pertes à basse pression. La solution doit satisfaire à nouveau les équations complètes, y compris les débits signés et le mélange. Le [lecteur](scaled.py) reconstitue indépendamment les 4 197 pressions, 4 466 débits et 755 pressions intérieures de l’amorce. Il compare le SHA-256 des nombres binaires sur 64 bits en petit-boutiste dans cet ordre, par clé lexicographique puis ordre des cellules. La valeur attendue est `a20a944695f87050317d23a9fde8101300c34346d2f8feff9be2b0a22560f36a`.

Le critère reste celui d’E120. Un succès indiquerait que ces commandes permettent une solution numérique par ce parcours. L’apport des données de B et celui de l’ajustement des cinq pressions resteraient confondus. Newton peut aussi revenir à une amorce froide. Un refus ne prouverait pas une impossibilité physique. L’essai se termine après une seule tentative F120.

## Reproduction

Utiliser le corpus externe `DAT`, les mêmes témoins `AB`, `C`, `D` et le dossier `E` du journal instrumenté. Conserver les sorties dans un dossier neuf `OUT` hors dépôt. Monter le journal A/B au même chemin que pour D.

```sh
a=scripts/r08-4197
python3 -B "$a/test_scaled.py" "$DAT" "$AB" "$C" "$D" "$E"
rc=0
docker compose run --rm --no-deps -T -v "$AB:/evidence/r08.log:ro" back \
  cargo test --locked --release -p gazflow-io --test r08_4197_scaled f120_local_guess \
  -- --ignored --exact --nocapture > "$OUT/f.log" 2>&1 || rc=$?
printf '%s\n' "$rc" > "$OUT/f.status"
python3 -B "$a/scaled.py" "$DAT" "$AB" "$C" "$D" "$E" "$OUT" > "$OUT/scaled.json"
```

Sans `OUT`, le lecteur vérifie l’historique et reconstruit l’amorce. Avec `OUT`, le code 0 exige `scaled_effect=true`, le code 2 signale un refus ou un effet non établi et le code 1 une preuve invalide. Les observations et les verdicts historiques restent inchangés. Sources et attribution dans la [fiche A/B](README.md).

## Mesure de F120 et limite de l’effet local

Le [lecteur](scaled.py) confirme `scaled_effect=true` sur le journal de SHA-256 `d4a1bbbcbf1d43b0b022854a83f9de14ee03bf5b7f4de36c98bdc7cb3bdcaf5f`. L’amorce reçue a l’empreinte prévue. La commande d’E120 est inchangée et le refus à froid reste archivé. Le résultat établit l’existence d’une solution numérique sur ce parcours. L’essai ne sépare pas les effets des valeurs de B et de leur adaptation locale.

Après 26 itérations de qualité, la bride du 120 atteint 301 325 Pa absolus et `sink_970` atteint 300 337,38 Pa absolus, avec une marge de 99 012,38 Pa. Le débit livré est 296,470226985 m³ normaux/h. Le plus grand défaut de bilan nodal vaut 5,56 × 10⁻¹³ kg/s pour 4,155 × 10⁻¹⁰ kg/s admis. La référence à `source_11` et les sept références flottantes sont conservées. Seul le 120 change de mode par rapport à B. La sortie et les quatre conduites du départ 120 rentrent dans leurs limites, sans apparition d’un autre dépassement.

Il reste **696 nœuds et 2 025 conduites hors limites**. Le 28 délivre toujours 855,740463203 m³ normaux/h avec un aval à 9 567 895,78 Pa absolus. La bride et `sink_178` dépassent encore leurs plafonds respectifs de 7 466 570,78 et 4 866 570,78 Pa. Le [témoin G](radial.md) traite simultanément les secteurs terminaux en arbre et vérifie aussi le 28.
