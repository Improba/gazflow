# Ondes décalées et réfléchies en conduite isolée

**Résultat négatif sur la grille grossière.** Le rapport d'erreur entre 32 et 64 mailles dépasse la limite prédéfinie pour la pression et le débit dans la série A sans frottement. Les erreurs diminuent, mais trop lentement pour satisfaire le [protocole](protocole.md). La conservation de la masse ne suffit donc pas à garantir la précision du front.

Ce prototype Python autonome teste un transport par caractéristiques en volumes finis. L'expérience est distincte de R03. Elle impose la fermeture, poursuit le calcul jusqu'à 16 s et utilise une autre intégration que la boîte TR-BDF2 avec reprises Euler. Elle ne modifie aucun critère de GazFlow.

## Reproduction

Depuis ce dossier, Python 3.10 ou plus récent, bibliothèque standard uniquement.

```sh
python3 -B -m unittest -v test_experiment
python3 -B experiment.py
```

Les six tests unitaires doivent réussir. La seconde commande imprime le rapport JSON complet, puis renvoie **1** en présence d'un échec expérimental, **0** si tous les critères sont satisfaits. Le [rapport archivé](mesures.json) comporte deux échecs et correspond au code **1**. Le calcul vérifie l'empreinte du protocole avant de démarrer. Les valeurs à l'arrondi près dépendent de la bibliothèque mathématique.

## Calcul et vérification

[transport.py](transport.py) stocke les moyennes des invariants R, L = p − p₀ ± cq/A. Pour chaque famille, la pente minmod prend le plus petit module des différences voisines de même signe, zéro sinon et aux extrémités. À chaque face, on intègre la reconstruction affine depuis le pied de la caractéristique sur la distance cΔt. Une paroi réfléchit l'onde incidente à l'identique. À pression imposée on intègre R = 2(p_source − p₀) − L en tenant compte de la date de passage. Aucune traversée complète de conduite par pas n'est admise.

La différence entre les deux intégrales en unités de maille, multipliée par AΔx/(2c²), donne une masse orientée, commune aux cellules voisines. Le stock est recalculé par sommation des pressions moyennes. Les débits instantanés et les pressions aux ports sont des traces interpolées distinctes des flux intégrés. Le frottement encadre le transport par deux demi-étapes locales à pression constante. Le débit décroît exponentiellement au taux prédit à mi-étape. La loi de Darcy raccorde la branche laminaire à Nikuradse par un polynôme quintique entre Reynolds 2 000 et 4 000, avec viscosité de Lee, Gonzalez et Eakin pour le méthane.

[experiment.py](experiment.py) construit séparément la référence sans frottement. Au repos avant l'instant zéro, la première émission U(t) vaut deux fois l'écart de pression amont jusqu'à la fermeture f. Elle vaut ensuite zéro jusqu'à 8 s, car le premier retour n'a pas encore eu lieu. Les deux parois fermées réfléchissent alors sans changement de signe, donc U se répète avec une période de 8 s. Pour ξ = x/c en secondes,

    R(x,t) = U(t − ξ)
    L(x,t) = U(t − 8 + ξ)
    p − p₀ = (R + L)/2
    q = A(R − L)/(2c)

L'intégrale exacte de la rampe et du plateau donne les moyennes de chaque cellule, même à cheval sur le saut. Le test vérifie l'invariance de cette projection après regroupement de deux cellules et sa concordance avec la masse isolée. Avec frottement, seule la décroissance turbulente spatialement uniforme est confrontée à une solution analytique. Le problème complet avec frottement est comparé à la grille double, ce qui ne détecterait pas un biais commun.

## Résultats

Chaque valeur est la plus grande erreur spatiale moyenne aux trois observations de 8, 12 et 16 s. Les séries sans frottement utilisent la solution analytique. Avec frottement, chaque colonne compare la grille indiquée à la grille double. La grille de 256 mailles est la dernière disponible.

| Série | Champ | 32 | 64 | 128 | 256 |
| --- | --- | ---: | ---: | ---: | ---: |
| A sans frottement | p (Pa) | 21,031 | 16,036 | 9,729 | 5,622 |
| A sans frottement | q (kg/s) | 0,02803 | 0,02040 | 0,01210 | 0,00701 |
| B sans frottement | p (Pa) | 25,887 | 16,082 | 9,689 | 5,603 |
| B sans frottement | q (kg/s) | 0,03455 | 0,02045 | 0,01207 | 0,00699 |
| A avec frottement | p (Pa) | 10,501 | 6,531 | 4,186 | n.d. |
| A avec frottement | q (kg/s) | 0,01376 | 0,00845 | 0,00515 | n.d. |
| B avec frottement | p (Pa) | 10,624 | 6,606 | 4,166 | n.d. |
| B avec frottement | q (kg/s) | 0,01420 | 0,00851 | 0,00513 | n.d. |

* Les rapports refusés valent 0,76250 et 0,72784 contre 1/√2 ≈ 0,70711. Le plus grand rapport restant vaut 0,64089. Le passage de A à B modifie surtout l'erreur de la grille de 32 mailles. Ce résultat expose une sensibilité au décalage sur la première paire de grilles et ne détermine pas l'ordre asymptotique.
* À 256 mailles, le pas atteint exactement le saut à 10,6953125 s pour A et 10,7421875 s pour B. Le maximum ponctuel d'erreur aval après 8 s atteint alors 500 Pa pour chaque décalage, soit la moitié du saut. La convention de trace gauche rend cette valeur particulièrement sensible à l'échantillonnage. Ce maximum descriptif est distinct de la moyenne spatiale utilisée pour le verdict.
* Les seize trajectoires respectent tous les contrôles de conservation. Défauts relatifs maximaux de 1,18 × 10⁻¹⁹ par cellule, 2,42 × 10⁻¹⁶ par pas global et 1,64 × 10⁻¹⁶ au cumul signé final. Débits de paroi et dérive du stock après fermeture sont nuls à la précision calculée. Le dépassement maximal des bornes des invariants sans frottement est de 2,28 × 10⁻¹³ Pa.
* La source turbulente isolée conserve le signe, dissipe et maintient la pression. Pour les deux orientations, son erreur absolue passe de 1,07 × 10⁻⁹ à 1,67 × 10⁻¹¹ kg/s entre 16 et 128 étapes.

Ces essais ne portent ni sur la convection, ni sur des jonctions couplées, une équation d'état réelle, la turbulence mesurée ou une chaîne de décision automatisée. Ils ne justifient pas un remplacement de l'intégrateur du moteur.

Le [suivi du front de fermeture](suivi/README.md) reprend les mêmes
critères. Les résultats du premier essai ci-dessus sont conservés.
