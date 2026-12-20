# R08 · Transit 110/100 et secteurs interdépendants

Le [lecteur](transit.py) repart de la dernière étape vérifiée de
[K](chain.md), secteur 2368. Il contrôle l’empreinte des commandes et celle
des champs hydrauliques de K. Les variantes M repartent toutes de L. Aucun
état écarté ne sert de point de départ.

## Ce que publie GasLib

La [documentation GasLib](https://gaslib.zib.de/documentation.html) demande
exactement une décision par groupe. Une décision unique fixe donc la
commande. Selon [Schmidt et al., Data 2017, § 2.2.3](https://mdpi-res.com/data/data-02-00040/article_deploy/data-02-00040-v2.pdf#page=15),
la valeur 0 ferme et la valeur 1 ouvre. Le mode peut préciser le régime.
La [description des régulateurs au § 2.2.1](https://mdpi-res.com/data/data-02-00040/article_deploy/data-02-00040-v2.pdf#page=10)
réserve les pertes d’entrée et de sortie à la marche active. Le mode
`bypass` conserve la pression. Le drapeau `internalBypassRequired`
indique si la dérivation doit être modélisée dans l’appareil.

Dans les [fichiers GasLib-4197 v1](https://gaslib.zib.de/data.html),
`dG_43` impose au régulateur 110 la valeur 1 en mode `bypass`. Son
`.net` indique `internalBypassRequired="0"`. La décision unique de
`dG_389` ferme la vanne 413. Sans cette liaison et sans les régulateurs
110 et 100, il ne reste que deux nœuds reliés par `shortPipe_317` entre
les deux appareils. Aucune autre liaison ne rejoint ce tronçon.
Le banc vérifie que GazFlow rejette la commande `ForcedBypass` sur le 110
avec le champ `forced_bypass`. Aucune décision ne porte sur le 100.

**Le réglage actif du 110 essayé ci-dessous contredit donc la commande de
`dG_43`.** Il s’agit d’une hypothèse hydraulique partielle. Le refus de
l’API établit une limite de représentation dans ce modèle. Il ne prouve
aucune impossibilité physique du réseau. Les sources et l’attribution de
GasLib figurent dans la [fiche A/B](README.md).

## L, transit séparé de l’arbre sans soutirage

L’essai 2716 écarté dans K le reste. L ferme les vannes 421 et 422
(`dG_395` et `dG_396`) et ajoute la fermeture de 413. Sur les neuf nœuds
de l’ancien îlot 2274, sept forment désormais un arbre de six conduites,
sans source ni soutirage. La pression de référence de `innode_2274` est
fixée explicitement au milieu de l’intervalle commun de 101 325 à
7 000 000 Pa, soit 3 550 662,5 Pa absolus. Cette convention est arbitraire.
Aucun inventaire initial du gaz n’en découle.

Le régulateur 100 vise 1 156 325 Pa. Ses pertes fixes de 75 000 Pa par
bride portent le minimum intermédiaire à 1 306 325 Pa. Le plafond de
8 000 325 Pa donne une consigne médiane de 4 653 325 Pa au 110. Les
deux appareils régulent. Le débit mesuré est de 0,233187 kg/s sur le
110, le raccord 317 et le 100. Les six conduites isolées et la vanne
413 ont un débit nul. Les sept injections sont nulles.

Le témoin historique `effect` reste faux pour L car la liste des références
flottantes change. Le contrôle distinct `verified` exige la partition
exacte des neuf nœuds, les six autres références flottantes de K et la
référence désormais imposée à 2274 à 1 Pa près. Le débit traversant doit
être strictement positif au-delà du seuil de bilan et identique sur les
trois éléments à ce seuil près. La même tolérance borne les injections
et débits de l’arbre. Les contrôles hydrauliques de K restent appliqués
aux anciens et nouveaux secteurs. Toute nouvelle pression hors limites,
pression inférieure au minimum, entrée d’appareil hors limites techniques
ou infraction significative de débit en dehors des 1, 3, 8 et 12 écarte
l’essai. Les écarts de signe au voisinage du débit nul restent publiés.

Le nombre de dépassements passe de 400 à **396 nœuds**, de 1 201 à
**1 179 conduites**. Les mêmes 18 appareils restent hors limites.
La marge de `sink_924` s’aggrave de 1 827,29 Pa et atteint
−8 689 414,45 Pa. La pression nodale maximale reste à 10 104 223,93 Pa.

## M, régulation de plusieurs secteurs à la fois

Le découpage retire les régulateurs sans dérivation interne, les stations
et les vannes à fermeture imposée dans un groupe à décision unique.
Chaque secteur est désigné par un nœud membre. Les sorties vers un autre
secteur sont admises. Pour les cinq premiers secteurs, les nouvelles entrées sont des
régulateurs sans décision CDF, avec deux pertes fixes de 75 000 Pa. Les cibles sont
obtenues par le même changement d’échelle que dans K, puis les marges
d’entrée sont contrôlées simultanément. Il faut au moins un appareil en
régulation active par secteur et des pressions amont admissibles.

Pour construire l’amorce, les débits des vannes à fermer sont transférés
sur des chemins de longueur minimale. On répartit le transfert si une
réduction du débit d’un régulateur atteint zéro. Sur la vanne 420, le
premier chemin réduit le 99 de 3,146108 kg/s et le suivant réduit le 54
de 1,245529 kg/s. Chaque détour conserve les bilans de masse. Les pressions
et débits effectifs sont recalculés par le solveur. Pour les nominations
inversées, notamment `sink_291` et `sink_559`, l’écart absolu est comparé à
10⁻¹² fois la **valeur absolue** de la nomination. Le contrôle précédent
produisait un seuil négatif dans ce cas. Le signe du débit reste vérifié.

| Secteur | Régulateurs amont | Milieu de plage en Pa |
|---|---|---:|
| 1063 | 104, 106, 108, 118 | 711 325 |
| 1067 | 7, 94 | 1 591 325 |
| 1068 | 75, 105 | 1 101 325 |
| 146 | 102 | 2 401 325 |
| 1077 | 101, 111, 112 | 751 325 |

M traite 1063 seul. Il ramène `sink_924` à 691 640,25 Pa dans la plage
de 301 325 à 821 325 Pa. Il reste 358 nœuds et 946 conduites hors pression.
L’amont du 118, `sink_1009` dans le secteur 1067, reste à 9 597 842 Pa
pour un plafond de 1 801 325 Pa. **M est écarté** malgré la convergence.
La surpression de `sink_997` augmente de 99 719,76 Pa.

M4 associe les quatre premiers secteurs. M5 ajoute le cinquième. M5b
reporte les fermetures 379, 408 et 417 qui isoleraient chacune une
composante sans nomination et sans consigne. Les sept nœuds concernés
restent rattachés au secteur de 1077. L’hypothèse M5b déroge donc
également à ces trois fermetures publiées.

## Choix de l’amorce et portée des refus

M4 et M5b satisfont les contrôles hydrauliques locaux. Ils ramènent la
pression de `sink_1009` à 1 568 805,04 Pa. Une nouvelle référence flottante
apparaît toutefois à `innode_3133`. Les débits des 40 et 78 restent nuls.
La pression aval du 78 est supérieure de 423,41 Pa à la pression amont
diminuée des pertes. Les deux états sont écartés. M5 est explicitement
refusé par le solveur car il manque une pression à `innode_1072`.

M5r reprend directement L avec les **mêmes commandes que M5b**. Seules les
pressions initiales de `innode_3133` et de `innode_4` changent. Le lecteur
vérifie l’absence de nomination et de débit dans ce groupe de deux nœuds
reliés par `resistor_27`. Il prend leur plafond commun de 10 101 325 Pa
comme valeur initiale, sans imposer de pression supplémentaire. Le solveur
ramène le 78 sur la frontière de fermeture à pleine ouverture. La pression
calculée de 3133 devient 10 043 830,70 Pa et l’écart de fermeture est nul.
Les six références flottantes de L sont conservées. Les calculs M5b et M5r
illustrent la sensibilité à l’amorce. Ces états ne démontrent aucune unicité.

M6r ajoute le secteur 1137 via les 54 et 99. La pression de `sink_315`
passe à 754 248,89 Pa. La marge de `sink_303` perd 24 560,45 Pa par rapport
à L. M7r ajoute le secteur 1138 via les 32 et 98. M8r ajoute également
1812 via les 80 et 86. Tous deux sont refusés à `innode_53`. Afin de
rattacher cet arbre de trois nœuds sans nomination, M7t et M8t ne ferment
que la seconde des deux vannes 328 et 329. Le secteur de 1812 exige la
régulation active du 86, conformément à la décision unique de `dG_4`.
Une entrée en attente sur ce régulateur écarte l’essai même si le 80
régule.

## Fermetures simultanées et dérivations internes

Les variantes en `c` et N répartissent ensemble les effets des fermetures
sur les nœuds. Pour chaque vanne fermée, on reporte son ancien débit sur
les deux extrémités, avec des signes opposés. Les excédents sont transférés
vers les déficits par chemins résiduels. Cela évite d’imposer un détour
individuel à une vanne dont les deux extrémités ne sont plus reliées par
un chemin admissible, comme la 251. Le calcul de l’amorce peut modifier
le débit direct des stations 11 et 12, sans changer leur commande.
La recherche ignore les restes inférieurs ou égaux à 10⁻¹² kg/s. Le bilan
complet est vérifié indépendamment à la tolérance d’origine après transfert.

M8c associe 1255 à M7t. M10c y ajoute 190 et 689. M11c traite en plus
1812. Les entrées de 1255 sont les 29, 33 et 34. Celles de 190 sont
les 30, 35 et 57. Le 31 dessert 689. Les régulateurs 31 et 35 ont des
coefficients de traînée strictement nuls sur les deux brides et aucun terme
de perte fixe. Le banc Rust et le lecteur XML contrôlent ces valeurs.
La chute interne se calcule alors directement entre les deux pressions.

Dans les variantes en `t`, en `c` et N, un arbre de conduites sans
nomination reste relié par la première vanne de l’ordre lexicographique
qui le relie directement à une composante desservie. Pour M10c et M11c,
le lecteur identifie les fermetures reportées à l’intérieur des secteurs
sous `deferred_internal_closures`. Elles concernent les vannes 123, 144,
145, 166, 247, 250, 294, 328, 379, 408 et 417. L’hypothèse partielle
s’écarte du CDF sur ces appareils.

N9, N10, N12 et N13 reprennent les secteurs respectifs de M7t, M8c, M10c
et M11c. Ils ajoutent 1062 et 1185. Dans L, les dérivations internes des
régulateurs 3 et 11 étaient imposées ouvertes. Les deux appareils sont
sans décision CDF propre. Leurs commandes de régulation remplacent les
dérivations. Le banc reconstitue les deux commandes antérieures avant de
comparer l’empreinte de L. Les consignes aval sont 751 325 et 816 325 Pa.
Le lecteur exige deux régulations actives, les limites de pression, les
débits directs, les bilans et la conservation des mêmes références.
Le graphe passif ne contracte plus les deux appareils en service. Le
lecteur contrôle que la coupure ne crée aucun autre îlot sans nomination
et que l’échelle de débit des contrôles reste identique.

## Résultats des reprises depuis L

Les colonnes comptent les dépassements de pression et les régulateurs
classés hors limites techniques. Tous les essais repartent du même L.
Le code 2 conserve un refus même en présence d’une amélioration numérique.

| Variante | Nœuds | Conduites | Régulateurs | Pire sortie | Décision |
|---|---:|---:|---:|---|---|
| L | 396 | 1 179 | 18 | 924 | Retenu pour la suite |
| M | 358 | 946 | 17 | 315 | Amont du 118 hors pression |
| M4 | 287 | 758 | 15 | 315 | Référence ajoutée à 3133 |
| M5 | | | | | Refus à 1072 |
| M5b | 264 | 648 | 14 | 315 | Référence ajoutée à 3133 |
| M5r | 264 | 648 | 14 | 315 | Retenu |
| M6r | 260 | 626 | 13 | 892 | Retenu |
| M7r, M8r | | | | | Refus à 53 |
| M7t | 236 | 615 | 13 | 892 | Retenu |
| M8t | | | | | Refus au 28 |
| M8c | 213 | 615 | 13 | 892 | Retenu |
| M10c | 182 | 614 | 13 | 892 | Référence perdue à 978 |
| M11c | | | | | Refus au 31 |
| N9 | 227 | 565 | 12 | 670 | Retenu |
| N10 | 204 | 565 | 12 | 670 | Retenu |
| **N12** | **173** | **564** | **12** | **670** | **Retenu** |
| N13 | | | | | Refus au 31 |

M8t perd la référence de pression de la sortie 178 au point de calcul
en échec, derrière le 28. Dans M10c, le 36 atteint la frontière de
fermeture à pleine ouverture, à débit nul. La référence flottante de 978
disparaît. M11c et N13 sont refusés au 31 pour la zone de quatre nœuds
de 689. Ces refus concernent les points de calcul essayés.

**N12** enlève 223 dépassements nodaux et 615 dépassements de conduite
par rapport à L, sans nouvelle violation de pression. Le 3 passe du débit
inverse à 0,118317 kg/s dans le sens direct. Le 11 débite 0,093134 kg/s.
La pression de `sink_892` revient à 748 903,71 Pa pour un plafond de
951 325 Pa. Les deux régulateurs 31 et 35 sont en régulation. La marge de
chute interne du 31 reste étroite à 42 884,74 Pa au-dessus du minimum.

Le pire dépassement demeure de 8 382 824,12 Pa sur `sink_670`. La pression
maximale reste de 10 104 223,93 Pa. La marge de `sink_303` perd encore
24 560,45 Pa relativement à L. Les 1, 8 et 12 présentent toujours des
débits inverses hors limites, distincts des débits de stations proches de
zéro. Le plus grand résidu nodal est de 5,28 × 10⁻¹³ kg/s. Le service des
sorties est conservé. N12 reste un résultat hydraulique partiel, soumis
notamment aux écarts de commande CDF déjà signalés.

## Reproduction

Reprendre `DAT`, `ROOT` et `a` de la [reproduction K](chain.md) après
contrôle de toute la chaîne. Les dossiers de travail sont distincts.
Le banc Rust désigne toutes les variantes groupées par `M`. Le lecteur
compare chaque entrée octet par octet et contrôle son empreinte dans le
journal. Un retour 0 du test Rust peut inclure un refus explicite du
solveur. Le lecteur rend 0 pour un contrôle local positif, 2 sur refus
ou contrôle négatif, 1 pour une preuve incohérente. Conserver les journaux
de tous les essais. Aucun verdict de faisabilité globale ou de tenue de
la journée C05 ne découle de ces reprises stationnaires.

```sh
OUT=$(mktemp -d)
run_r08_transit() {
  dir="$OUT/$1"
  python3 -B "$a/transit.py" "$DAT" "$ROOT" "$OUT" "$1" prepare > /dev/null || return 1
  status=0
  docker compose run --rm --no-deps -T -v "$dir/sector.json:/evidence/sector.json:ro" back \
    cargo test --locked --release -p gazflow-io --test r08_4197_transit transit_restart \
    -- --ignored --exact --nocapture > "$dir/sector.log" 2>&1 || status=$?
  printf '%s\n' "$status" > "$dir/status" || return 1
  test "$status" = 0 || return 1
  python3 -B "$a/transit.py" "$DAT" "$ROOT" "$OUT" "$1" > "$dir/report.json"
}

run_r08_transit L
for variant in M M4 M5 M5b M5r M6r M7r M8r M7t M8t M8c M10c M11c N9 N10 N12 N13
do
  rc=0
  run_r08_transit "$variant" || rc=$?
  test "$rc" = 0 || test "$rc" = 2 || exit 1
done
python3 -B "$a/test_transit.py" "$DAT" "$ROOT" "$OUT"
```

## Pourquoi arrêter la recherche de combinaisons strictes

Le [contrôle structurel](structural.md) relève des contradictions locales
sur le 28 et le 110, indépendamment de N12. Il établit aussi une condition
nécessaire sur la vanne 375. Ne pas accepter les solutions intermédiaires
comme commandes conformes. Une autre convention de dérivation doit être
documentée avec son propre scénario.
