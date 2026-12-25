# GasLib-582, revoir le programme à 6 h après un report de demande

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

**À 6 h, un client reporte sa pointe à 9 h. Le programme choisi à ce moment
reste le meilleur des trois une fois la demande réalisée, aux trois tarifs.**
Garder le programme de la veille aurait coûté 18,97 € de plus. Les prix et
la demande sont fictifs.

## La situation

Le programme de la veille maintient 48,25 bar au régulateur 21. Le client
`sink_122` annonce à 6 h un surplus de 5,25 kg/s à 9 h. Le passé est figé et
trois suites sont comparées jusqu'à minuit. Elles livrent les mêmes débits
aux 129 sorties et finissent avec le même stock.

| Suite | Pression au régulateur 21 |
|---|---|
| Garder | 48,25 bar jusqu'à 9 h, retour à 48 bar à midi |
| Retour | Descente immédiate, 48 bar dès 9 h |
| Décaler | 48,25 bar jusqu'à midi, retour à 48 bar à 15 h |

Le choix ne lit que les prévisions, faites avec la demande annoncée au pas
de 100 s. Son empreinte a été relevée avant de lancer les réalisations, qui
utilisent un pas de 90 s et une pointe de 5,50 kg/s, inconnue du choix.
Le [critère](critere.txt) a été écrit avant tout calcul.

## Résultat

Surcoût de chaque suite par rapport à la meilleure, en euros :

| Majoration de 3 à 9 h | Garder | Retour | Décaler | Choix à 6 h |
|---|---:|---:|---:|---|
| 0 €/kg, prévu | 18,96 | 37,76 | 0 | Décaler |
| 0 €/kg, réalisé | 18,97 | 37,77 | 0 | confirmé |
| 0,02 €/kg, prévu | 18,96 | 2,54 | 0 | Décaler |
| 0,02 €/kg, réalisé | 18,97 | 2,67 | 0 | confirmé |
| 0,018616 €/kg, prévu | 18,96 | 4,97 | 0 | Décaler |
| 0,018616 €/kg, réalisé | 18,97 | 5,10 | 0 | confirmé |

L'écart vient du combustible de la station. Une pression plus haute pendant
la pointe en économise 38 kg face à « garder ». Avec la majoration, « retour »
achète moins avant 9 h et se rapproche. À 0,02 €/kg, « décaler » n'est pas
garanti dans toute la bande de ±0,002 €/kg : son pire regret prévu est de 0,99 €.

| Contrôle | Résultat |
|---|---|
| Reprise de la suite d'origine depuis 6 h | 437 pas identiques à l'octet près |
| Bornes, commandes et service à chaque pas | conformes, six calculs |
| Bilan de masse de 6 h à minuit | 2,34 µg au plus, seuil de 100 µg |
| Stock final | égal au stock nominal, six calculs |
| Dates des trois suites | identiques sur chaque grille |

La reprise exacte couvre aussi le [défaut de masse reporté](../report55/README.md),
qui fait partie de l'état enregistré. Dans chaque calcul, `controlValve_6`
s'ouvre puis reprend sa consigne. Ces bascules changent d'instant selon
la suite et la demande. Les [résultats](resultats.json) donnent les dates.

## Reproduire

Partir du banc `replan54` de [regimes54](../regimes54/README.md#reproduire),
dans la même copie jetable, sur la version du noyau qui contient ce dossier.

```sh
src=back/crates/gazflow-io/examples
patch --batch --fuzz=0 -s -o - "$src/replan54.rs" < docs/science/validation/planning/matin55/replan55.patch > "$src/replan55.rs"
```

Dans le conteneur, `/minuit.json` est `truth/actual.json` de l'archive de
replan50 et `/m` un dossier neuf avec les sous-dossiers `prev` et `real`.

```sh
b=target/release/examples/replan55; d=/app/docs/science/validation/planning/matin55
export GRID=100 DEMANDE=annoncee
$b /steady actual_quarter /minuit.json /m/h30.json > /m/continu.jsonl
$b /steady original /m/h30.json > /m/original.jsonl
for n in garder retour decaler; do $b /steady $n /m/h30.json > /m/prev/$n.jsonl; done
python3 -B $d/controler.py choisir /m /archive/day1/day1.jsonl /steady dat > /m/choix.json
export GRID=90 DEMANDE=realisee
for n in garder retour decaler; do $b /steady $n /m/h30.json > /m/real/$n.jsonl; done
python3 -B $d/controler.py realiser /m /archive/day1/day1.jsonl /steady dat
```

## Limites

- Trois suites sont comparées. Rien ne prouve qu'une quatrième ne ferait pas mieux.
- L'état de 6 h est supposé connu exactement. Le choix est repris depuis un [état estimé](../estime56/README.md).
- Prévision et réalisation partagent le même modèle physique. La demande
  réalisée ne s'écarte de l'annonce que de 0,25 kg/s à la pointe.
- Une nomination, une station active. Aucune comparaison à SIMONE ou à des
  données d'exploitation.
