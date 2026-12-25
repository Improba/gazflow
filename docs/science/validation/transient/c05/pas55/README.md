# GasLib-4197, contrôler les limites avec des pas plus courts

**Les deux journées de [isolement55](../isolement55/README.md) ne dépassent
aucune limite avec des pas deux et quatre fois plus courts. La convergence en
temps n'est pas établie : l'écart entre grilles diminue pour la nomination
1590 et augmente pour la 2476.**

Ces journées étaient contrôlées aux fins de pas, espacées de 300 s au plus.
Le [critère](critere.txt), écrit avant les calculs, les rejoue à 150 et 75 s
avec les mêmes départs, commandes et bornes.

| Nomination | Pas maximal | Pas | Pressions ou débits hors limites | Variation de stock | Durée |
|---|---:|---:|---:|---:|---:|
| 1590 | 300 s | 320 | 0 | 0,00 kg | 273 s |
| 1590 | 150 s | 604 | 0 | −19,99 kg | 405 s |
| 1590 | 75 s | 1 182 | 0 | −26,86 kg | 570 s |
| 2476 | 300 s | 317 | 0 | 0,00 kg | 279 s |
| 2476 | 150 s | 619 | 0 | +1,54 kg | 434 s |
| 2476 | 75 s | 1 202 | 0 | +1,20 kg | 605 s |

Quatre nœuds restent exactement à leur pression maximale sur toutes les
grilles. Ailleurs, la plus petite marge de pression vaut 10 484 Pa.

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

## L'écart entre grilles

Plus grand écart de pression aux 24 heures rondes, sur tous les nœuds :

| Nomination | Entre 300 et 150 s | Entre 150 et 75 s | Critère de baisse |
|---|---:|---:|---|
| 1590 | 210 Pa | 135 Pa | passe |
| 2476 | 102 Pa | 149 Pa | **échoue** |

Ces écarts sont environ cinquante fois plus petits que la marge de 10 484 Pa.
Ils ne suivent pas pour autant une décroissance régulière. L'étude
[composition56](../composition56/README.md) en donne deux causes : un retard
d'un pas sur la composition du gaz, et des tronçons isolés qui gardent la
pression de l'instant de fermeture.

Le stock final se déplace de 27 kg au plus sur 33 400 tonnes. La dernière
consigne avait été ajustée à 300 s et n'a pas été corrigée ici. Le critère
de 1 kg de la journée d'origine dépend donc du pas de calcul. Au-dessous de
300 s, la durée dépasse aussi cinq minutes, avec six calculs simultanés.

## Un premier refus dû au plafond de parcelles

Avec le plafond d'origine de 256 parcelles de gaz par conduite, les quatre
journées fines s'arrêtent, vers 20 h à 150 s et avant 4 h à 75 s. Aucune
limite n'est dépassée avant l'arrêt. Des pas plus courts créent plus de
parcelles et le solveur refuse de fusionner des gaz trop différents.

La seconde série porte le plafond à 1 024 sur les trois grilles, sans changer
la règle de fusion. À 300 s, ses pas sont identiques à ceux du plafond de 256.
La mémoire passe de 356 à 384 Mio environ entre la grille la plus large et la
plus fine. Un utilisateur qui réduit son pas doit donc relever ce plafond.

À 300 s, le moteur modifié par le [report du défaut de masse](../../../planning/report55/README.md)
redonne exactement les pas d'isolement55. Ce report n'est pas actif ici,
puisque la composition du gaz est suivie.

## Reproduire

Dans une copie jetable, appliquer [pas.patch](pas.patch) à l'exemple
`echelle40` et le compiler. Reprendre ensuite les entrées préparées pour
[isolement55](../isolement55/README.md#reproduire).

```sh
d=/app/docs/science/validation/transient/c05
export PARCELLES=1024
mkdir -p /out/pas
for n in 1590 2476; do for h in 300 150 75; do
  PAS_MAX=$h "$b" --nomination "nomination_hot_$n.scn" "/out/isole/i$n.json" "/out/isole/i$n-seed.json" "/out/pas/j$n-$h.json" - jour-strict "$d/isolement55/${n}act.json"
done; done
python3 -B "$d/pas55/controler.py" /out/isole /out/pas /out/isole
```

Le contrôle rend le code 1, à cause du critère qui échoue. Les
[résultats](resultats.json) réunissent les deux séries.

## Limites

- Un pas plus court réduit l'intervalle non observé. Il ne prouve pas
  l'absence de dépassement à tout instant.
- Le maillage en espace reste celui de l'étude d'origine.
- La demande est synthétique et aucune mesure ni sortie SIMONE ne sert de
  comparaison.
