# GasLib-4197, retirer le retard de composition du gaz

**L'écart entre grilles, qui ne baissait pas régulièrement dans
[pas55](../pas55/README.md), venait surtout d'un retard d'un pas sur la
composition du gaz.** Les débits et la composition sont maintenant résolus
ensemble, et c'est le réglage par défaut. L'écart quadratique moyen baisse à
chaque raffinement sur les deux journées. La convergence n'est pas encore
déclarée sur tout le réseau : il reste les tronçons isolés par une vanne.

## Deux causes

**La composition en retard.** L'hydraulique d'un pas lisait la composition du
pas précédent. Quand le moteur raccourcit un pas pour tomber sur une heure
ronde, ce retard change et les pressions bougent de quelques dizaines de
pascals, puis reviennent. Le [couplage par défaut](../../../../model/06a-transient-quality-coupling.md#prédire-la-composition)
prédit la composition à chaque étage, puis la corrige avec les débits résolus.

**Les tronçons isolés.** Quand `controlValve_78` se ferme, la pression en amont
reste celle de l'instant de fermeture, connu à un pas près. Cet écart ne
s'efface plus ensuite. Il atteint 69 Pa sur 55 bar.

## Résultat

Écart quadratique moyen de pression aux 24 heures rondes, sans les nœuds
figés, soit environ 3 % des valeurs :

| Nomination | Couplage | 300 et 150 s | 150 et 75 s | 75 et 37,5 s |
|---|---|---:|---:|---:|
| 1590 | ancien | 3,47 Pa | 2,95 Pa | refus |
| 1590 | par défaut | 1,64 Pa | 0,40 Pa | 0,13 Pa |
| 2476 | ancien | 5,60 Pa | 4,85 Pa | refus |
| 2476 | par défaut | 0,90 Pa | 0,45 Pa | 0,13 Pa |

Plus grand écart, avec le couplage par défaut :

| Nomination | Nœuds | 300 et 150 s | 150 et 75 s | 75 et 37,5 s |
|---|---|---:|---:|---:|
| 1590 | sans les nœuds figés | 31 Pa | 11 Pa | 4 Pa |
| 1590 | tous | 69 Pa | 11 Pa | 4 Pa |
| 2476 | sans les nœuds figés | 16 Pa | 12 Pa | 8 Pa |
| 2476 | tous | 16 Pa | 25 Pa | 8 Pa |

## Ce que donne le critère

Le [critère](critere.txt) a été écrit avant les premiers calculs avec
prédiction. Une première version, sans boucle de correction, a été publiée le
22 décembre comme option. Les calculs ci-dessus sont ceux de la version finale
du 23 décembre, jugée avec le même critère.

| Condition | Résultat |
|---|---|
| Aucune limite dépassée sur les quatre grilles, bilans tenus | passe |
| Écart quadratique plus petit qu'avec l'ancien couplage, pour chaque paire de grilles | **non évaluable** sur la paire 75 et 37,5 s |
| Cet écart diminue à chaque raffinement | passe |
| Critère de pas55 : le plus grand écart sur tous les nœuds diminue | passe pour 1590, **échoue** pour 2476 |

À 37,5 s, l'ancien couplage refuse les deux journées. La 1590 s'arrête à
22 h 12, au plafond de 1 024 parcelles dans une conduite. La 2476 s'arrête à
18 h 59 min 43 s, faute de pas admissible avant 19 h. Sur les heures communes
avant ces refus, un complément défini après coup, le couplage par défaut donne
un écart plus petit pour chaque paire.

Dans les tronçons isolés, l'incertitude liée au pas reste de quelques dizaines
de pascals. La plus petite marge non nulle relevée dans pas55 est de 10 484 Pa.

Les commandes de ces journées ont été réglées avec l'ancien couplage. Le stock
final s'écarte donc de 5,3 kg (1590) et 2,5 kg (2476) du départ à 300 s, au
lieu de moins de 1 kg, sur 33 millions de kg.

**Note du 25 décembre 2026.** Ces journées ont été calculées en stockage
isotherme des conduites, avant que la
[relaxation thermique](../../../../model/02-pipe.md#stockage-à-relaxation-thermique)
devienne la loi par défaut, et n'ont pas été recalculées. Une mesure isolée,
sur la nomination 2476 à 300 s avec le couplage par défaut de
[composition56](../composition56/README.md),
donne en relaxation un creux de stock de −163 620 kg au lieu de
−164 439 kg en isotherme, un stock final à −1 161 kg du départ au lieu de
−2,5 kg, 316 pas au lieu de 324, et aucun dépassement de limite. Les
commandes de cette journée avaient été réglées en stockage isotherme.

## Ce que cela coûte

Sur la journée 2476 à 300 s, un seul calcul à la fois et trois cœurs, la durée
passe de 188 s à 483 s, soit **2,6 fois plus**, avec un passage par couplage. La
mémoire passe de 360 à 366 Mio. En échange, à 300 s, le couplage par défaut est
déjà plus proche de ses grilles fines que l'ancien ne l'est des siennes.

## Reproduire

Appliquer à l'exemple `echelle40` d'une copie jetable
[pas.patch](../pas55/pas.patch), puis [composition.patch](composition.patch).
Les entrées sont celles de [pas55](../pas55/README.md#reproduire).

```sh
d=/app/docs/science/validation/transient/c05
export PARCELLES=1024
for n in 1590 2476; do for h in 300 150 75 37.5; do
  PAS_MAX=$h "$b" --nomination "nomination_hot_$n.scn" "/out/isole/i$n.json" "/out/isole/i$n-seed.json" "/out/ancien/j$n-$h.json" - jour-strict "$d/isolement55/${n}act.json"
  PREDIRE=1 PAS_MAX=$h "$b" --nomination "nomination_hot_$n.scn" "/out/isole/i$n.json" "/out/isole/i$n-seed.json" "/out/predit/j$n-$h.json" - jour-strict "$d/isolement55/${n}act.json"
done; done
python3 -B "$d/composition56/controler.py" /out/isole /out/ancien /out/predit
```

Le contrôle rend le code 1, à cause de la condition non évaluable. Les
[résultats](resultats.json) contiennent les seize calculs, y compris les refus.
Leurs durées ont été relevées avec plusieurs calculs en parallèle.

## Limites

- Comparer des grilles entre elles mesure l'erreur due au pas de temps. Les
  erreurs du maillage, du modèle et des données n'y figurent pas. Le couplage
  lui-même est contrôlé par des [solutions exactes](../../couplage56/README.md).
- Ces journées sont isothermes.
- La demande est synthétique. Aucune comparaison à SIMONE ou à des mesures.
