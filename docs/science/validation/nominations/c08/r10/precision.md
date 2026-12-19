# R10 · Contre-épreuve numérique

Le premier calcul avec une convergence relative de 10⁻⁸ a livré les
douze témoins attendus. Douze pressions de rejet en N-1 s'écartent de
la référence de plus de 0,01 Pa, avec un maximum de 0,023543 Pa.

Le second essai `r10_precise` fixe la seule convergence relative de la
résolution à 10⁻¹¹ pour les douze cas. Il conserve le pas, les lois de
frottement, les contrôles de nomination, la continuité à 10⁻¹², la limite
de 80 itérations et tous les [critères initiaux](criteria.md). L'objectif
est de séparer un écart de résolution d'un écart persistant de modèle.
Il faut que chaque pression concorde à 0,01 Pa, y compris pour les refus.
Un échec de convergence invalide la contre-épreuve. Le premier verdict
est conservé indépendamment du résultat.
