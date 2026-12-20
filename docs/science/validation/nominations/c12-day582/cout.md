# Valorisation exploratoire des deux journées C12

Le [lecteur](audit_cost.py) relit les journaux du maintien et de la
redistribution après acceptation par [l’audit hydraulique](audit_day.py).
Il vérifie les empreintes des journaux et de leurs pas, le protocole, le
départ commun et la référence de maintien inscrite dans le second audit.
La comparaison exige 288 pas de 300 s, le bilan de masse et la même
livraison journalière pour chaque client. Une journée hydraulique refusée
interdit le calcul économique.

Le lecteur multiplie chaque débit et chaque puissance de fin de pas par
300 s, suivant la quadrature Euler implicite du protocole. Il obtient la
masse de combustible prélevée à la station 5, l’énergie mécanique à
l’arbre et l’énergie d’entrée de l’entraînement sur base PCI. Il contrôle
que l’écart entre les débits aux ports de la station retrouve le
combustible. La puissance électrique est nulle sur ce témoin.

Le [rapport de calcul](cost.json) conserve les deux bilans et leurs écarts.

<!-- chiffres:energie582 -->
| Mesure sur 24 h | Maintien | Redistribution |
|---|---:|---:|
| Livraison (kg) | 32 953 709,328 | 32 953 709,328 |
| Combustible (kg) | 36 173,081 | 36 173,081 |
| Énergie à l’arbre (MWh) | 131,558 | 131,558 |
| Énergie d’entrée sur PCI (MWh) | 490,889 | 490,889 |
<!-- fin:energie582 -->

Le profil de soutirage change pendant douze heures et le débit à
`source_28` diffère de 0,249 kg/s au plus aux instants observés.
L’écart de puissance à l’arbre y reste au plus de 4,93 × 10⁻⁵ W.
Les quantités de compression sont identiques à la précision affichée.
Les écarts journaliers bruts sont d’environ 5,1 × 10⁻⁷ kg pour le
combustible et −7,2 × 10⁻¹¹ MWh pour l’énergie mécanique. Le classement
économique et l’incertitude en exploitation restent indéterminés.

À prix fictif et constant de 0,50 €/kg pour toutes les injections, la
dépense d’achat est la masse entrée multipliée par ce prix. Le
combustible est déjà inclus dans les achats. Sa part, d’environ
18 086,54 € sur chaque journée, peut être lue séparément. Le scénario
fixe les frais d’exploitation à 0 €. L’énergie mécanique décrit le
travail fourni à l’arbre par l’entraînement au gaz.

La redistribution abaisse les achats simulés d’environ 1,52 × 10⁻⁵ kg
et termine avec environ 1,57 × 10⁻⁵ kg de stock en moins. La baisse
apparente de dépense d’achat vaut environ 7,6 × 10⁻⁶ €. Pour un
rapprochement à stock constant, le compte retranche de la dépense la
variation du stock, valorisée au même prix fictif. L’écart net est alors
de +2,5 × 10⁻⁷ €. Ce calcul compare deux rejeux sur état fourni, avec
le même réglage de compression.

## Relecture

```sh
lot=docs/science/validation/nominations/c12-day582
evidence=/chemin/vers/les/journaux
python3 -B -m unittest discover -s "$lot" -p test_cost.py
python3 -B "$lot/audit_cost.py" --gas-eur-kg 0.50 \
  "$evidence/hold.jsonl" "$evidence/hold.audit.json" \
  "$evidence/redistribute.jsonl" "$evidence/redistribute.audit.json"
```

Le prix est requis et peut être nul. Le lecteur refuse un prix négatif
ou non fini. Les écarts du rapport suivent le signe redistribution
moins maintien. La variation de stock est positive lorsque le stock
augmente. Le champ `gas_net_of_stock_eur` porte la dépense diminuée de
la valeur de cette variation. La part `fuel_part_eur` est comprise dans
ce compte. La précision de 0,001 kg et 0,001 MWh sert à l’affichage.
Les seuils de recette restent ceux du protocole.
