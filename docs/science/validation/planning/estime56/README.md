# GasLib-582, choisir à 6 h depuis un état estimé

**Le choix de [matin55](../matin55/README.md) ne change pas quand l'état de
6 h est estimé au lieu d'être connu.** Recalculé le 25 décembre 2026 avec
le stockage par défaut ([relaxation thermique](../../../model/02-pipe.md#stockage-à-relaxation-thermique)),
« décaler » reste choisi aux trois tarifs, avec un regret nul dans les
réalisations. Le relevé du client rend l'état bien plus juste, mais ne
change pas la décision.

Pour mémoire, le calcul publié le 23 décembre 2026 en stockage isotherme
donnait le même choix ; il passe toujours le nouveau contrôle.

## Ce que l'opérateur sait

L'estimation part de celle de minuit, tirée de [deux pressions
relevées](../replan49/README.md) à 22 h et 23 h. Le moteur suit ensuite les
commandes et la consommation de `sink_122` jusqu'à 6 h. La consigne du
régulateur 18 est supposée à 61 bar alors qu'elle descend de 61,02 à 61 bar
avant 3 h.

| Surplus de `sink_122` (kg/s) | 0 h | 3 h | 6 h |
|---|---:|---:|---:|
| Vrai | 0,25 | 0,25 | −3,75 |
| Relevé entaché d'erreur | 0,20 | 0,20 | −3,90 |
| Sans relevé, supposé nul | 0 | 0 | 0 |

## Résultat

Entre parenthèses, les valeurs isothermes publiées le 23 décembre 2026.

| | État exact | Avec relevé | Sans relevé |
|---|---:|---:|---:|
| Erreur de stock `S` à 6 h | 0 | +108,6 kg (+122 kg) | −4 320,7 kg (−4 465 kg) |
| Erreur de stock ramené à `T_réf`, `S0`, à 6 h | 0 | +116,8 kg | −4 471,5 kg |
| Plus grand écart de pression à 6 h | 0 | 312,5 Pa (317 Pa) | −9 058,2 Pa (−9 052 Pa) |
| Surcoût prévu de « garder », sans majoration | 18,96 € (18,96 €) | 18,96 € (18,96 €) | 18,96 € (18,96 €) |
| Surcoût prévu de « retour », à 0,02 €/kg | 3,86 € (2,54 €) | 3,86 € (2,54 €) | 3,86 € (2,54 €) |
| Enjeu de clôture E et marge M, au plus E/M | 0,40 € pour 3,86 €, 0,104 | 0,40 € pour 3,86 €, 0,104 | 0,40 € pour 3,86 €, 0,104 |
| Choix aux trois tarifs | Décaler | Décaler | Décaler |
| Regret réalisé | 0 | 0 | 0 |

Les six prévisions respectent les bornes, le service et les bilans
(1,4 µg au plus). Leur `S0` final est au plus à 0,057 kg sous le stock
nominal, dans la tolérance de 0,5226 kg. La
[clôture du stock](../matin55/README.md#clôture-du-stock), l'enjeu `E` et la
marge `M` sont ceux de matin55. Les trois suites partent du même état. Une
erreur sur cet état touche donc les trois coûts presque également et
s'annule dans leur comparaison. Elle compterait davantage près d'une limite
de pression ou entre deux suites de coûts voisins. Ici, la plus petite
marge de pression vaut 31 325 Pa. À 6 h, `S` et `S0` diffèrent par l'écart
de température du gaz, qui n'est pas le même dans l'état vrai et dans
l'état estimé ; l'erreur sur `S0` est celle des seules pressions.

Le [critère](critere.txt) a été écrit avant les calculs. Les réalisations de
matin55 étaient en revanche déjà connues, et la clôture du stock a été
amendée après un premier recalcul en relaxation. Le choix est calculé
automatiquement et aucun réglage n'a été ajusté.

## Reproduire

Appliquer [replan56.patch](replan56.patch) au banc `replan55` de
[matin55](../matin55/README.md#reproduire), puis compiler. `/w` est le
dossier de calcul de matin55 : `amont/estimate/h24.json` est l'état de
minuit estimé (empreinte `753c3e22…`, inscrite dans le contrôleur avec celle
de la campagne isotherme), `m` porte l'état exact de 6 h et les résultats
de matin55. `/w/e` contient les dossiers `compte` et `aveugle`, avec chacun
un sous-dossier `prev` et un fichier `releves.json` : `[0.2, 0.2, -3.9]` et
`[0, 0, 0]`.

```sh
b=target/release/examples/replan56
export GRID=100 DEMANDE=annoncee
for k in compte aveugle; do
  $b /steady suivi /w/amont/estimate/h24.json /w/e/$k/releves.json /w/e/$k/h30.json > /w/e/$k/suivi.jsonl
  for n in garder retour decaler; do $b /steady $n /w/e/$k/h30.json > /w/e/$k/prev/$n.jsonl; done
done
python3 -B controler.py /w/e /w/m/continu.jsonl /w/amont/estimate/h24.json /w/amont/day1/day1.jsonl /steady dat /w/m/realiser.json
```

Le dernier argument, facultatif, désigne les résultats de matin55 lus pour
le regret. Le contrôleur utilise par défaut ceux publiés dans le dépôt.
Pour une prévision isotherme, fournir les réalisations isothermes du même
banc. Le [contrôle de matin55](../matin55/README.md) refuse de mêler les
lois de stockage ou d’associer des tarifs différents. Les
[résultats](resultats.json) contiennent les six prévisions ; ceux du calcul
isotherme sont [conservés](resultats-isotherme-2026-12-23.json).

## Limites

- L'état vrai et l'état estimé viennent du même modèle physique. Une erreur de
  rugosité, de température ou de composition n'est pas représentée.
- Les erreurs de relevé sont deux cas choisis à la main, sans loi statistique.
- La demande annoncée pour la suite est la même pour les deux estimations.
- Une nomination, une station active, trois suites. Aucune mesure réelle.
- Les fiches de planification qui exigent encore des stocks de clôture
  égaux en stockage isotherme sont listées dans les
  [limites de matin55](../matin55/README.md#limites).
