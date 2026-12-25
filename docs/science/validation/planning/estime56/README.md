# GasLib-582, choisir à 6 h depuis un état estimé

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

**Le choix de [matin55](../matin55/README.md) ne change pas quand l'état de
6 h est estimé au lieu d'être connu.** « Décaler » reste choisi aux trois
tarifs, avec un regret nul dans les réalisations. Ici, le relevé du client
rend l'état bien plus juste, mais ne change pas la décision.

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

| | État exact | Avec relevé | Sans relevé |
|---|---:|---:|---:|
| Erreur de stock à 6 h | 0 | +122 kg | −4 465 kg |
| Plus grand écart de pression à 6 h | 0 | 317 Pa | 9 052 Pa |
| Surcoût prévu de « garder », sans majoration | 18,96 € | 18,96 € | 18,96 € |
| Surcoût prévu de « retour », à 0,02 €/kg | 2,54 € | 2,54 € | 2,54 € |
| Choix aux trois tarifs | Décaler | Décaler | Décaler |
| Regret réalisé | 0 | 0 | 0 |

Les six prévisions respectent les bornes, le service et les bilans. Les trois
suites partent du même état. Une erreur sur cet état touche donc les trois
coûts presque également et s'annule dans leur comparaison. Elle compterait
davantage près d'une limite de pression ou entre deux suites de coûts voisins.
Ici, la plus petite marge de pression vaut 31 325 Pa.

Le [critère](critere.txt) a été écrit avant les calculs. Les réalisations de
matin55 étaient en revanche déjà connues. Le choix est calculé
automatiquement et aucun réglage n'a été ajusté.

## Reproduire

Appliquer [replan56.patch](replan56.patch) au banc `replan55` de
[matin55](../matin55/README.md#reproduire), puis compiler. `/minuit.json` est
`estimate/h24.json` de la campagne E de replan50. `/m` contient les dossiers
`compte` et `aveugle`, avec chacun un sous-dossier `prev` et un fichier
`releves.json` : `[0.2, 0.2, -3.9]` et `[0, 0, 0]`.

```sh
export GRID=100 DEMANDE=annoncee
for k in compte aveugle; do
  $b /steady suivi /minuit.json /m/$k/releves.json /m/$k/h30.json > /m/$k/suivi.jsonl
  for n in garder retour decaler; do $b /steady $n /m/$k/h30.json > /m/$k/prev/$n.jsonl; done
done
python3 -B controler.py /m /matin55/continu.jsonl /minuit.json /archive/day1/day1.jsonl /steady dat
```

`/matin55` est le dossier de calcul de matin55, avec son état exact de 6 h.
Les [résultats](resultats.json) contiennent les six prévisions.

## Limites

- L'état vrai et l'état estimé viennent du même modèle physique. Une erreur de
  rugosité, de température ou de composition n'est pas représentée.
- Les erreurs de relevé sont deux cas choisis à la main, sans loi statistique.
- La demande annoncée pour la suite est la même pour les deux estimations.
- Une nomination, une station active, trois suites. Aucune mesure réelle.
