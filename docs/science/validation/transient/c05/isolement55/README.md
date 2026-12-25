# Journées de GasLib-4197 sans débit inverse

Dans le [réglage par secteurs](../secteurs54/README.md), les régulateurs 2
et 13 et la station 8 ne transportent aucun gaz au départ. Ils restent
pourtant ouverts. Pendant la journée, les échanges de stock de part et
d’autre les traversent parfois à contresens.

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

On ferme ces deux régulateurs et on arrête cette station. Le régulateur 2
isole alors une poche de cinq nœuds sans client ni source. Sa pression de
départ est conservée au nœud innode_1, qui n’injecte aucun gaz. La
[préparation](isoler.py) refuse cette fermeture si l’un des trois ouvrages
transporte du gaz. **Aucune borne ni aucun critère ne change.**

## Résultats aux fins de pas

L’état initial reste le même à 58 Pa près, sans dépassement sur les
23 284 bornes contrôlées. Le [contrôle](controler.py) relit ensuite
chaque fin de pas des journées continues de 24 h.

| Nomination | Pas | Pressions hors limites | Débits hors limites | Variation de stock | Bilan maximal | Durée |
|---|---:|---:|---:|---:|---:|---:|
| 1590 | 320 | 0 | 0 | −6,0 mg | 6,4 µg | 226 s |
| 2476 | 317 | 0 | 0 | −5,1 mg | 9,9 µg | 233 s |

Les deux journées satisfont les critères du banc : bornes publiées,
stock restitué à moins de 1 kg et durée inférieure à cinq minutes.
Les [résultats](resultats.json) donnent aussi le relevé heure par heure.

Le stock est restitué par la dernière consigne de pression des programmes
[1590](1590act.json) et [2476](2476act.json). Un premier calcul de la
journée laissait +5 245 kg et +6 931 kg. La consigne a été corrigée, puis
la journée entière rejouée. Les durées portent sur ce seul rejeu, avec
quatre processeurs et quatre threads sur une machine partagée. Elles
excluent la recherche de consigne et ne se comparent pas directement
aux durées sur deux cœurs du dossier précédent.

## Ce que ces journées ne prouvent pas

- Les bornes sont contrôlées aux fins de pas, pas entre deux pas. Elles
  tiennent aussi avec des [pas de 150 et 75 s](../pas55/README.md), sans
  que la convergence en temps soit établie.
- La demande est synthétique. Aucune mesure de terrain et aucun calcul
  SIMONE ne servent de comparaison.
- La disponibilité de la source 11, qui restitue le stock, n’est pas établie.
- Les commandes diffèrent encore du premier choix CDF dans 79 groupes sur
  413, contre 81 avant fermeture. La conformité intégrale reste ouverte.
- Deux nominations chaudes ne représentent pas tout le corpus. La
  fermeture n’est valable que si ces ouvrages sont inutiles à la journée.

## Reproduire

Suivre d’abord la préparation de [secteurs54](../secteurs54/README.md),
qui écrit ses états dans /out/cas. Dans le même conteneur :

```sh
d=/app/docs/science/validation/transient/c05/isolement55
b="$PWD/target/release/examples/echelle40"
mkdir -p /out/isole
python3 -B "$d/isoler.py" /out/cas /out/isole
for n in 1590 2476; do
  s="nomination_hot_$n.scn"; i="/out/isole/i$n"
  "$b" --nomination "$s" "$i.json" "$i-seed.json" "$i-res.json"
  "$b" --nomination "$s" "$i.json" "$i-seed.json" "/out/isole/jour$n.json" - jour-strict "$d/${n}act.json"
done
python3 -B "$d/controler.py" /archive /out/cas /out/isole /out/isole
```
