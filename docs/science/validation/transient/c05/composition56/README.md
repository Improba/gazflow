# GasLib-4197, retirer le retard de composition du gaz

**L'écart entre grilles, qui ne baissait pas régulièrement dans
[pas55](../pas55/README.md), vient surtout d'un retard d'un pas sur la
composition du gaz.** En la prédisant, l'écart quadratique moyen baisse à
chaque raffinement sur les deux journées. Il reste une exception : les
tronçons isolés par la fermeture d'un régulateur.

## Deux causes

**La composition en retard.** L'hydraulique d'un pas lisait la composition du
pas précédent. Quand le moteur raccourcit un pas pour tomber sur une heure
ronde, ce retard change et les pressions bougent de quelques dizaines de
pascals, puis reviennent. L'option [`composition_coupling = "predicted"`](../../../../model/06a-transient-quality-coupling.md#prédire-la-composition)
prédit la composition à chaque étage. Le réglage par défaut ne change pas.

**Les tronçons isolés.** Quand `controlValve_78` se ferme, la pression en amont
reste celle de l'instant de fermeture, connu à un pas près. Cet écart ne
s'efface plus ensuite. Il atteint 204 Pa sur 54,7 bar.

## Résultat

Écart quadratique moyen de pression aux 24 heures rondes, sans les nœuds
figés, soit environ 3 % des valeurs :

| Nomination | Couplage | 300 et 150 s | 150 et 75 s | 75 et 37,5 s |
|---|---|---:|---:|---:|
| 1590 | par défaut | 3,47 Pa | 2,95 Pa | refus |
| 1590 | prédit | 1,65 Pa | 0,40 Pa | 0,13 Pa |
| 2476 | par défaut | 5,60 Pa | 4,85 Pa | refus |
| 2476 | prédit | 1,06 Pa | 0,45 Pa | 0,13 Pa |

Plus grand écart, avec la prédiction :

| Nomination | Nœuds | 300 et 150 s | 150 et 75 s | 75 et 37,5 s |
|---|---|---:|---:|---:|
| 1590 | sans les nœuds figés | 32 Pa | 11 Pa | 4 Pa |
| 1590 | tous | 197 Pa | 204 Pa | 6 Pa |
| 2476 | sans les nœuds figés | 18 Pa | 12 Pa | 8 Pa |
| 2476 | tous | 62 Pa | 25 Pa | 28 Pa |

## Ce que donne le critère

Le [critère](critere.txt) a été écrit avant les calculs avec prédiction.

| Condition | Résultat |
|---|---|
| Aucune limite dépassée sur les quatre grilles, bilans tenus | passe |
| Écart quadratique plus petit que par défaut, pour chaque paire de grilles | **non évaluable** sur la paire 75 et 37,5 s |
| Cet écart diminue à chaque raffinement | passe |
| Critère de pas55 : le plus grand écart sur tous les nœuds diminue | **échoue** sur les deux journées |

À 37,5 s, le couplage par défaut refuse les deux journées. La 1590 s'arrête à
22 h 12, au plafond de 1 024 parcelles dans une conduite. La 2476 s'arrête à
18 h 59 min 43 s, faute de pas admissible avant 19 h. Sur les heures communes
avant ces refus, un complément défini après coup, la prédiction donne un écart
plus petit pour chaque paire.

**La convergence en temps n'est donc pas déclarée sur tout le réseau.** Elle est
observée hors des tronçons isolés. Dans ces tronçons, l'incertitude liée au
pas reste d'environ 200 Pa, cinquante fois moins que la plus petite marge non
nulle de 10 484 Pa relevée dans pas55.

## Ce que cela coûte

Sur la journée 2476 à 300 s, un seul calcul à la fois et trois cœurs, la durée
passe de 163 s (moyenne de deux passages) à 268 s (un passage), soit
**64 % de plus**. La mémoire passe de 356 à 363 Mio.
En échange, à 300 s, la prédiction est déjà plus proche de ses grilles fines que
le couplage par défaut ne l'est des siennes.

## Reproduire

Appliquer à l'exemple `echelle40` d'une copie jetable
[pas.patch](../pas55/pas.patch), puis [composition.patch](composition.patch).
Les entrées sont celles de [pas55](../pas55/README.md#reproduire).

```sh
d=/app/docs/science/validation/transient/c05
export PARCELLES=1024
for n in 1590 2476; do for h in 300 150 75 37.5; do
  PAS_MAX=$h "$b" --nomination "nomination_hot_$n.scn" "/out/isole/i$n.json" "/out/isole/i$n-seed.json" "/out/defaut/j$n-$h.json" - jour-strict "$d/isolement55/${n}act.json"
  PREDIRE=1 PAS_MAX=$h "$b" --nomination "nomination_hot_$n.scn" "/out/isole/i$n.json" "/out/isole/i$n-seed.json" "/out/predit/j$n-$h.json" - jour-strict "$d/isolement55/${n}act.json"
done; done
python3 -B "$d/composition56/controler.py" /out/isole /out/defaut /out/predit
```

Le contrôle rend le code 1, à cause de la condition non évaluable. Les
[résultats](resultats.json) contiennent les seize calculs, y compris les refus.

## Limites

- Comparer des grilles entre elles mesure l'erreur due au pas de temps. Les
  erreurs du maillage, du modèle et des données n'y figurent pas.
- La prédiction suppose que les débits varient peu pendant un pas. Elle est
  isotherme et n'a été essayée que sur ces journées et une conduite.
- La demande est synthétique. Aucune comparaison à SIMONE ou à des mesures.
