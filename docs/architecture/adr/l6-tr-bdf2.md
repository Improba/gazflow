# L6. Intégrateur TR-BDF2

## Choix

L'intégrateur du second ordre emploie TR-BDF2 avec `γ = 2 − √2`. Le premier étage place la règle trapézoïdale à `t + γ Δt`. Le second applique BDF2 aux dates `t`, `t + γ Δt` et `t + Δt`. Pour cette valeur de `γ`, la méthode est L-stable, le dernier étage fournit l'état accepté et les deux étages partagent le coefficient implicite `γ Δt/2`. Les lois algébriques des organes et les conditions aux limites sont imposées à la date de chaque étage. [Hosea et Shampine, §2 à 3](https://pages.mtu.edu/~struther/Courses/OLD/Other/LessOld/5628_11/TRBDF2_Hosea_AppNumMath_20_pp21-37_1996.pdf#page=4)

Dans l'équation de quantité de mouvement ajustée, la partie spatiale de l'état précédent est convertie en taux de variation du débit avant la combinaison trapézoïdale. Le coefficient de mise à l'échelle en Pa² dépend des pressions de la maille. Les différences temporelles utilisent les historiques physiques mémorisés à chaque port.

## Identité de masse

Pour le débit massique net `F` entrant dans le stock, y compris le prélèvement du combustible sur le réseau, les deux étages vérifient

```text
Mγ − M0 = (γ Δt/2) (F0 + Fγ)
M1 − a Mγ − b M0 = (γ Δt/2) F1
a = 1/[γ (2 − γ)]
b = 1 − a
M1 − M0 = Δt [ (F0 + Fγ)/(2 (2 − γ)) + (γ/2) F1 ]
```

Le rapport utilise cette identité pour TR-BDF2 et celle d'Euler implicite pour Euler. Les états acceptés mémorisent la masse de frontière cumulée et le défaut cumulé. La sentinelle de rampe vérifie le défaut absolu et les flux de port au dernier étage. L'onde stationnaire manufacturée exerce l'ordre temporel de la résolution complète sur le même maillage. [Essais du bilan](../../../back/crates/gazflow-core/tests/transient_network.rs) · [Essais acoustiques](../../../back/crates/gazflow-core/tests/transient_acoustics.rs)
