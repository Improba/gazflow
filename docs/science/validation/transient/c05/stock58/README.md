# GasLib-4197, restituer le stock à 24 h par la pression de la source 11

Ce banc de pilotage numérique cherche une consigne pour chaque paire de nomination et de loi de stockage, au pas maximal de 300 s. Les commandes de débit et les soutirages restent identiques. La seule modification porte sur la pression de la source 11 à 24 h. Le [pilote du banc](../../../../../../back/crates/gazflow-io/examples/echelle40/pilotage42.rs) l'interpole linéairement depuis la valeur à 23 h.

## Témoins à commandes fixes

La contre-épreuve historique utilise les [16 journées de relaxation57](../relaxation57/corrige.json). Les écarts de stock à 300 s sont de −2,29 et −1 161,29 kg sur 2476, de −4,76 et −1 322,31 kg sur 1590, en isotherme puis en relaxation. Les quatre bilans de matière sont conformes. Les quatre restitutions échouent. Entre 300 et 37,5 s, le stock final de la 1590 isotherme varie de plus de 23 kg à consignes fixes. Une consigne réglée à 300 s doit donc être requalifiée si le pas change.

Le [contrôle hors ligne](verifier.py) vérifie les empreintes des 16 traces historiques et réexamine les quatre journées à 300 s. Chaque campagne de recalage requiert ses **propres témoins à commandes fixes**, exécutés avec le même binaire, les mêmes fils et les mêmes [entrées de référence](../relaxation57/entrees.json). Les scripts contrôlent aussi l'identité de l'état initial, densités comprises. Les observations jusqu'à 23 h incluse doivent toutes coïncider avec celles du témoin de la paire, y compris les champs supplémentaires éventuels de l'instrumentation.

## Essais à 300 s

Le [premier essai](reglage.py) estime le gain en kg/Pa à partir des écarts arrondis de +6 931 et +5 245 kg publiés par [isolement55](../isolement55/README.md) et de la différence de pression finale des programmes avant et après correction. Cette estimation donne uniquement le premier déplacement de pression, égal à l'opposé du défaut de stock du nouveau témoin divisé par le gain. Si le résultat reste hors cible, le [pilote](piloter.py) recalcule la pente sur les deux dernières journées par la méthode de la sécante. Il refuse une pente nulle ou négative et conserve une rampe montante entre la consigne de 23 h et la pression de départ. Le calcul s'arrête après quatre propositions au plus, au premier refus ou dépassement des bornes, ou dès que la cible est atteinte.

Chaque proposition est écrite avant simulation et rejouée sur 86 400 s depuis l'amorce contrôlée. Aucune reprise à 23 h ni modification de commande au cours du calcul. Les résultats servent au réglage, sans constituer une validation indépendante de la commande sur une autre grille ou une autre journée.

Les contrôles [de relaxation57](../relaxation57/README.md) conservent 23 284 bornes au départ, 100 728 pressions horaires, cinq débitmètres à chaque pas et les signalements du moteur sur les autres limites en fin de pas. La pression de la source 11 doit aussi reproduire les 24 consignes. Le défaut cumulé recalculé doit rester au plus à 10⁻⁷ kg à chaque pas. La restitution exige un écart absolu strictement inférieur à 1 kg. La durée du rejeu doit être strictement inférieure à 300 s pour satisfaire l'ensemble des critères. Chaque durée exclut les essais précédents. Une excursion entre deux observations et la disponibilité réelle de la source restent ouvertes.

## Résultats du 27 décembre 2026

Les [quatre réglages](resultats.json) respectent les trois critères. Le
[binaire de la campagne](../convergence58/README.md) utilise le noyau
`5a9a71d8` et la compilation native sur Intel Core Ultra 7 155H. Le pas
maximal vaut 300 s. Les durées portent sur une journée complète chacune.
Les témoins ont tourné deux par deux. Les essais de réglage ont tourné un
par un avec la même part de deux CPU. Leur différence de durée ne mesure
donc pas l'effet de la consigne.

| Cas | Stock du témoin (kg) | Variation de consigne par rapport au témoin (Pa) | Essais | Stock final moins initial (kg) | Témoin (s) | Dernier essai (s) |
|---|---:|---:|---:|---:|---:|---:|
| 2476 isotherme | −2,283 | +1,764 | 1 | +0,015006 | 296,52 | 236,67 |
| 2476 relaxation | −1 161,293 | +910,476 | 2 | −0,016354 | 293,94 | 227,11 |
| 1590 isotherme | −4,757 | +3,614 | 1 | +0,024645 | 290,46 | 224,13 |
| 1590 relaxation | −1 322,312 | +1 020,687 | 2 | −0,022999 | 279,90 | 223,43 |

Le stock du témoin est également exprimé en variation depuis le départ.
Les premiers essais en relaxation ont laissé −16,495 et −20,771 kg.
Les six essais gardent l'empreinte du témoin jusqu'à 23 h incluse et
le défaut cumulé maximal recalculé reste inférieur à 1,07 × 10⁻⁸ kg.
Les six simulations de réglage représentent environ 23 minutes au total,
hors témoins et contrôles. La cible de 300 s porte sur le rejeu d'une
consigne établie. Le réglage est spécifique à chaque loi et à cette grille.
Une précision numérique au gramme sur quelque 33 millions de kg ne donne
pas la précision d'une mesure du stock en exploitation.

Pour obtenir les quatre programmes sans recalcul, exécuter
`python3 -B programmes.py /out/programmes` depuis ce dossier. Le
[générateur](programmes.py) vérifie que chaque fichier a exactement
l'empreinte utilisée par le moteur. Les valeurs arrondies du tableau ne
servent pas à reconstruire les programmes.

## Reproduire

Reprendre la [préparation de relaxation57](../relaxation57/README.md#reproduire-les-deux-campagnes) dans le conteneur backend, avec le même budget CPU. Le binaire instrumenté choisi pour la campagne est désigné par `$b`. Monter les 16 traces historiques du moteur corrigé sous `/historique`, les amorces sous `/out/isole` et le corpus sous `/archive` et `dat` en lecture seule. Utiliser une sortie neuve pour chaque binaire.

```bash
cd /app/back
d=/app/docs/science/validation/transient/c05
python3 -B "$d/stock58/test_stock.py"
mkdir -p /out/stock
python3 -B "$d/relaxation57/rejouer.py" "$b" /archive /out/isole /out/stock/temoins --grids 1
for n in 2476 1590
do
  for law in isothermal thermal_relaxation
  do
    python3 -B "$d/stock58/piloter.py" "$b" /archive /out/isole /out/stock --code "$n" --law "$law"
  done
done
python3 -B "$d/stock58/verifier.py" /archive /out/isole /historique /out/stock > /out/stock58.json
```

Le [préparateur facultatif](preparer.py) prend `/out/stock` après création des témoins et permet de consulter les quatre premières propositions. Le pilote accepte une relance avec les mêmes entrées et conserve les refus. Son code de sortie 0 indique une restitution dans les bornes avec bilan conforme, indépendamment de la durée. Le vérificateur hors ligne inclut la durée dans son verdict et imprime aussi le rapport en cas d'échec de ce critère. En omettant le dernier répertoire, il vérifie uniquement la contre-épreuve historique. Aucune donnée GasLib brute ne doit être versionnée.
