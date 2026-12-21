# R21 · Complément après examen du cas sans frottement

La convergence entre grilles ne quantifie pas le biais après réflexion.
Pour le côté G, à τ = 2,5, comparer le profil numérique à une solution
par hodographe sur 1/4 ≤ x ≤ 1, hors du domaine potentiellement perturbé
par la lèvre. Le premier calcul exploratoire au fond indique 0,77485 MPa.

Ajouter sur les mêmes grilles ramifiées une variante à facteur de Darcy
0,010 constant, valeur antérieure du [banc de paroi](../detente/paroi/README.md).
Diamètres hydrauliques D sur la conduite et D/√2 sur chacune des branches
circulaires de section moitié, sans perte singulière au séparateur idéalisé.
Conserver l'énergie et prendre en compte l'impulsion exacte de la source
à chaque demi-pas, sur chaque tronçon. Garder les contrôles de bilan,
les quatre grilles, le même horizon et les mêmes refus. En cas de refus,
ne pas prolonger par une loi de décharge improvisée. Comparer les
écarts entre grilles et l'effet sur les pressions et masses perdues.
Aucun ajustement aux délais N₂. Ce calcul de sensibilité n'inclut ni
gaz réel ni convection.
