# GasLib-582, revoir le programme à 6 h après un report de demande

**À 6 h, un client reporte sa pointe à 9 h. Recalculé le 25 décembre 2026
avec le stockage par défaut ([relaxation thermique](../../../model/02-pipe.md#stockage-à-relaxation-thermique)),
le programme choisi, « décaler », reste le meilleur des trois une fois la
demande réalisée, aux trois tarifs.** Garder le programme de la veille
aurait coûté 18,96 € de plus. L'écart de stock entre suites à minuit pèse
au plus 0,39 €, moins de 10,4 % de la plus petite marge de décision. Les
prix et la demande sont fictifs.

Pour mémoire, le calcul publié le 23 décembre 2026 en stockage isotherme
faisait le même choix ; il passe toujours le nouveau contrôle, avec les
mêmes montants ([plus bas](#pour-mémoire-le-calcul-isotherme)).

## La situation

Le programme de la veille maintient 48,25 bar au régulateur 21. Le client
`sink_122` annonce à 6 h un surplus de 5,25 kg/s à 9 h. Le passé est figé et
trois suites sont comparées jusqu'à minuit. Elles livrent les mêmes débits
aux 129 sorties.

| Suite | Pression au régulateur 21 |
|---|---|
| Garder | 48,25 bar jusqu'à 9 h, retour à 48 bar à midi |
| Retour | Descente immédiate, 48 bar dès 9 h |
| Décaler | 48,25 bar jusqu'à midi, retour à 48 bar à 15 h |

Le choix ne lit que les prévisions, faites avec la demande annoncée au pas
de 100 s. Son empreinte a été relevée avant de lancer les réalisations, qui
utilisent un pas de 90 s et une pointe de 5,50 kg/s, inconnue du choix.
Le [critère](critere.txt) a été écrit avant tout calcul. Son point 5, la
clôture du stock, a été amendé le 25 décembre 2026 : un premier recalcul en
relaxation le faisait échouer aux trois programmes. Le choix a alors été
recalculé sur les mêmes journaux, réalisations déjà connues ; ce résultat
n'est donc pas une prévision à l'aveugle.

## Résultat

Surcoût de chaque suite par rapport à la meilleure, en euros, et garde de
clôture (E, M, définis plus bas) :

| Majoration de 3 à 9 h | Garder | Retour | Décaler | E | M | E/M | Choix à 6 h |
|---|---:|---:|---:|---:|---:|---:|---|
| 0 €/kg, prévu | 18,96 | 37,77 | 0 | 0,40 | 18,81 | 0,021 | Décaler |
| 0 €/kg, réalisé | 18,96 | 37,77 | 0 | 0,39 | 18,81 | 0,021 | confirmé |
| 0,02 €/kg, prévu | 18,96 | 3,86 | 0 | 0,40 | 3,86 | 0,104 | Décaler |
| 0,02 €/kg, réalisé | 18,96 | 3,99 | 0 | 0,39 | 3,99 | 0,099 | confirmé |
| 0,018616 €/kg, prévu | 18,96 | 6,21 | 0 | 0,40 | 6,21 | 0,065 | Décaler |
| 0,018616 €/kg, réalisé | 18,96 | 6,33 | 0 | 0,39 | 6,33 | 0,062 | confirmé |

L'écart vient du combustible de la station. Une pression plus haute pendant
la pointe en économise 37,93 kg face à « garder » (38 kg en isotherme). Avec
la majoration, « retour » achète moins avant 9 h et se rapproche ; en
relaxation, il se rapproche moins qu'en isotherme (3,99 € au lieu de 2,67 €
à 0,02 €/kg) : il achète 1 689 kg de moins que « décaler » pendant la
majoration, au lieu de 1 755 kg. À 0,02 €/kg, « décaler » n'est pas garanti dans toute la bande
de ±0,002 €/kg, mais il reste le choix minimax.

## Clôture du stock

**Face au stock nominal.** En relaxation, le gaz garde à minuit un écart de
température `θ` de l'ordre de 10⁻⁴ K. Sur 34 407 707 kg, il suffit à placer
le stock `S` de 2,0 à 2,9 kg sous le stock nominal du stationnaire. Le
critère porte donc sur `S0`, le stock que le réseau contient aux pressions
finales une fois le gaz revenu à la température de la paroi : même somme
par maille que `S`, avec la masse volumique isotherme `ρ(p, T_réf)` que
l'exemple écrit à chaque point de conduite, par la même équation d'état et
le même gaz que le calcul. En stockage isotherme, `S0 = S` ; le contrôleur
le vérifie au bit près.

La tolérance vient de la résolution en pression. Newton s'arrête quand la
correction de chaque pression, rapportée à la plus grande pression imposée
`p_ref = 83,9 bar`, est sous `relative_tolerance`
([`converged`, `step_norm`](../../../../../back/crates/gazflow-core/src/steady/newton.rs),
[`pressure_ref`](../../../../../back/crates/gazflow-core/src/assembly/system/prepare.rs)) :
`|δp| ≤ relative_tolerance × p_ref`, soit 1,68·10⁻⁶ Pa pour le transitoire
(2·10⁻¹³) et 0,0839 Pa pour le stationnaire archivé (10⁻⁸). Le calcul écrit
aussi `(∂ρ/∂p)_T` à chaque point, d'où `dS0/dp = Σ V (ρ′_a + ρ′_b)/2`
= 6,229 kg/Pa et une tolérance de 6,229 × (0,0839 + 1,68·10⁻⁶) = 0,5226 kg.
Le terme du stationnaire domine : c'est une borne lâche, puisqu'en
isotherme les pressions finales retrouvent celles du stationnaire à
4·10⁻⁹ Pa près. Le reliquat mesuré, de −0,03 à −0,06 kg, vient des
pressions finales : `Σ V ρ′ (p − p_nominal)/2` le redonne à 6·10⁻⁹ kg près
dans les six calculs. Pour « garder », l'écart moyen pondéré vaut
−0,0085 Pa, le plus grand −0,050 Pa. Ces pressions sont encore en
relaxation : à minuit, `S` varie de +1,4·10⁻⁴ kg/s et `S0` de
+3,7·10⁻⁶ kg/s.

**Entre programmes.** Deux suites de commande n'aboutissent pas au même
état à minuit. Leur écart de stock est une grandeur physique et
économique, pas une identité numérique. Pour chaque tarif, l'enjeu de
clôture `E` est le plus grand écart de `S` entre deux programmes admis,
valorisé au prix de référence du gaz, 0,50 €/kg : le plus élevé des prix de
valorisation du [barème de decision38](../decision38/hypothese.json) (achat et
stock terminal), celui du coût de cette fiche. La marge `M` est le plus
petit écart de coût entre deux programmes consécutifs du classement. Le
classement n'est déclaré que si `E < M` ; sinon le tarif est « indécidable
à la clôture près ». Le coût, `0,5 €/kg × (achats − variation de stock)`,
valorise déjà `S` : `E` ne sert que de garde, et aucun coût n'est corrigé.
Aucun programme ne sert de référence.

Le contrôle compare les mêmes tarifs et la même loi de stockage en prévision
et en réalisation. Si un programme choisi est écarté à la réalisation, son
regret est indisponible (`null`) et le choix reste non confirmé. Si la
clôture empêche de départager les programmes admis, leur écart de coût reste
visible. Même un écart nul ne confirme alors aucun choix.

Réalisations au pas de 90 s, écarts au stock nominal de 34 407 707,096 kg :

| | Garder | Retour | Décaler |
|---|---:|---:|---:|
| `S` − nominal | −2,761 kg | −2,879 kg | −2,089 kg |
| `S0` − nominal (tolérance 0,5226 kg) | −0,0532 kg | −0,0580 kg | −0,0298 kg |
| Écart thermique `S − S0` | −2,708 kg | −2,821 kg | −2,059 kg |
| Combustible de la station | 27 070,35 kg | 27 107,97 kg | 27 032,43 kg |

Le plus grand écart de `S` sépare « décaler » de « retour » : 0,790 kg en
réalisation (0,805 kg prévus), soit `E` = 0,39 € (0,40 €). L'écart de `S0`
entre programmes, publié pour information, atteint 28 g.

| Contrôle | Résultat |
|---|---|
| Reprise de la suite d'origine depuis 6 h | 437 pas identiques à l'octet près |
| Bornes, commandes et service à chaque pas | conformes, six calculs |
| Bilan de masse de 6 h à minuit | 1,07 µg au plus, seuil de 100 µg |
| `S0` final face au stock nominal | conforme, six calculs |
| Enjeu de clôture sous la marge | trois tarifs, prévision et réalisation |
| Loi de stockage | relaxation thermique, vérifiée sur le jour 1, l'état de 6 h et les six calculs |

Dans chaque calcul, `controlValve_6` s'ouvre puis reprend sa consigne. En
réalisation, la reprise a lieu à 40 590 s pour « garder » (40 680 s en
isotherme) et à 40 950 s pour les deux autres. Les [résultats](resultats.json)
donnent toutes les dates et les grandeurs par programme.

## Pour mémoire, le calcul isotherme

Publié le 23 décembre 2026 ([résultats](resultats-isotherme-2026-12-23.json)) :
« décaler » choisi aux trois tarifs et confirmé, stock final égal au nominal
au bit près. Surcoûts réalisés de « garder » 18,97 € ; de « retour »
37,77 €, 2,67 € et 5,10 € pour une majoration de 0, 0,02 et 0,018616 €/kg
entre 3 h et 9 h ; 38 kg de combustible économisés. Rejoué le 25 décembre
2026 par le nouveau contrôleur sur des journaux isothermes qui redonnent ces
chiffres à 1,6·10⁻⁷ près, il est accepté sans changement : `S0 = S`,
`E = 0`, mêmes montants. Ces journaux ne portent pas `dS0/dp` : l'égalité exacte est alors
exigée, et obtenue. Le même banc avec `PIPE_STORAGE=isothermal` écrit
`ρ(p, T_réf)` égale à la masse volumique stockée au bit près, et redonne le
même choix.

Depuis le 26 décembre, le contrôle de reprise reconstruit le calendrier du
[programme d’origine](../regimes54/README.md) et vérifie les deux journaux
jusqu’à leur fin déclarée. Il compare ligne par ligne les 437 pas attendus
après 6 h. Un extrait qui ne contiendrait que le dernier pas pouvait
auparavant passer la comparaison. Les [tests du contrôleur](test_matin.py)
couvrent ce cas sur journaux construits. Les chiffres ci-dessus restent ceux
des campagnes du 23 et du 25 décembre.

## Reproduire

Partir des exemples `replan49e` et `replan54`, générés selon les procédures
de [replan50](../replan50/reproduction.md) et de
[regimes54](../regimes54/README.md#reproduire), dans la même copie jetable,
sur la version du noyau qui contient ce dossier. [`amont55.patch`](amont55.patch)
refait le jour 1, l'état vrai et l'estimation de minuit avec la loi par
défaut ; [`replan55.patch`](replan55.patch) écrit `ρ(p, T_réf)` et `(∂ρ/∂p)_T`
à chaque point de conduite. Les deux comparent l'estampille du stationnaire
archivé sans les clés `pipe_storage` et `composition_coupling`, qu'il ne
porte pas ; le contrôleur vérifie la loi de stockage sur chaque journal.

```sh
src=back/crates/gazflow-io/examples; d=docs/science/validation/planning/matin55
patch --batch --fuzz=0 -s -o - "$src/replan49e.rs" < "$d/amont55.patch" > "$src/amont55.rs"
patch --batch --fuzz=0 -s -o - "$src/replan54.rs" < "$d/replan55.patch" > "$src/replan55.rs"
```

Dans le conteneur, depuis `back/`, avec deux fils Rayon, `/steady` le
stationnaire C12 et `/w` un dossier neuf avec `amont/day1`, `amont/truth`,
`amont/estimate`, `m/prev` et `m/real`.

```sh
a=target/release/examples/amont55; b=target/release/examples/replan55
d=/app/docs/science/validation/planning
$a /steady day1 /w/amont/day1/h18.json > /w/amont/day1/day1.jsonl
$a /steady truth /w/amont/day1/h18.json /w/amont/truth/actual.json > /w/amont/truth/truth.jsonl
python3 -B $d/replan49/mesures.py /w/amont/truth/truth.jsonl > /w/amont/estimate/mesures.json
$a /steady estimate /w/amont/day1/h18.json /w/amont/estimate/mesures.json /w/amont/estimate/h24.json > /w/amont/estimate/estimate.jsonl
export GRID=100 DEMANDE=annoncee
$b /steady actual_quarter /w/amont/truth/actual.json /w/m/h30.json > /w/m/continu.jsonl
$b /steady original /w/m/h30.json > /w/m/original.jsonl
for n in garder retour decaler; do $b /steady $n /w/m/h30.json > /w/m/prev/$n.jsonl; done
python3 -B $d/matin55/controler.py choisir /w/m /w/amont/day1/day1.jsonl /steady dat > /w/m/choix.json
sha256sum /w/m/choix.json
export GRID=90 DEMANDE=realisee
for n in garder retour decaler; do $b /steady $n /w/m/h30.json > /w/m/real/$n.jsonl; done
python3 -B $d/matin55/controler.py realiser /w/m /w/amont/day1/day1.jsonl /steady dat
```

Empreintes du calcul publié : stationnaire `832c7887…`, `day1.jsonl`
`e4a35093…`, état vrai de minuit `actual.json` `c8cb168b…`, état de 6 h
`h30.json` `22fa70a8…`, choix `8ddc629b…`. Avec `PIPE_STORAGE=isothermal`,
les deux exemples rejouent le témoin isotherme.

## Limites

- Trois suites sont comparées. Rien ne prouve qu'une quatrième ne ferait pas mieux.
- À minuit, la relaxation n'est pas terminée. L'enjeu de clôture
  valorise l'écart de stock au prix du gaz ; une comparaison plus longue n'a
  pas été essayée.
- Les fiches de planification [decision38](../decision38/README.md),
  [actif40](../actif40/README.md), [replan42](../replan42/README.md),
  [replan49](../replan49/README.md), [replan50](../replan50/README.md),
  [regimes54](../regimes54/README.md), [report55](../report55/README.md) et
  [c12-day582](../../nominations/c12-day582/README.md) exigent encore des
  stocks de clôture égaux (`check_stock` à 10⁻⁸ en relatif, ou écart
  terminal de 1 kg), calculés en stockage isotherme. Recalculées en
  relaxation, elles devront passer au même critère.
- L'état de 6 h est supposé connu exactement. Le choix est repris depuis un [état estimé](../estime56/README.md).
- Prévision et réalisation partagent le même modèle physique. La demande
  réalisée ne s'écarte de l'annonce que de 0,25 kg/s à la pointe.
- Une nomination, une station active. Aucune comparaison à SIMONE ou à des
  données d'exploitation.
