# Détente isenthalpique du méthane et de l’hydrogène

Le régulateur adiabatique reçoit un gaz pur à 300 K et 6 MPa absolus. La pression aval prescrite vaut 3 MPa. CoolProp HEOS 7.1.0 calcule l’enthalpie massique à l’entrée, puis détermine la température aval par flash à pression et enthalpie imposées. Les enthalpies des deux fluides gardent leur propre référence pendant chaque détente.

| Gaz | Pression aval (MPa abs) | Température aval (K) | Variation (K) |
|---|---:|---:|---:|
| Méthane | 3 | 287,477024 | −12,522976 |
| Hydrogène | 3 | 300,977813 | +0,977813 |
| Méthane, pression constante | 6 | 300,000000 | 0,000000 |

Le seuil de recoupement entre fermetures est fixé avant la comparaison à 0,1 K sur la variation de température, soit environ un dixième du plus petit effet non nul de cet essai. À pressions égales, l’identité a un seuil propre de 10⁻⁸ K. La fermeture du bilan dans la résolution HEOS est meilleure que 5 × 10⁻¹⁰ J/kg dans les trois cas. Les champs du fichier de sortie séparent température aval, variation et résidu énergétique.

Depuis la racine du dépôt, ces commandes reproduisent le calcul avec les dépendances épinglées.

```bash
docker build -t gazflow-lv-coolprop:7.1.0 -f back/oracles/coolprop/Dockerfile back/oracles
back/oracles/run.sh coolprop v2_isenthalpic_throttle --generated-on 2026-12-04
```

[API de calcul de l’état CoolProp](https://coolprop.org/coolprop/LowLevelAPI.html)
