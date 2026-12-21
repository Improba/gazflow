# R21 · Protocole numérique fixé avant le premier calcul

Le domaine de recherche se limite au gaz parfait du [tube E06](../detente/paroi/README.md)
sans frottement, sans échange de chaleur et initialement au repos. On ouvre
instantanément deux sections entières à t = 0. Une section fait face à un
tube de longueur L. L'autre donne sur un tronc de longueur L/2 se divisant
en deux demi-sections parallèles, de longueurs L/4 et 3L/4. Les trois fonds
sont fermés. Chaque côté contient initialement le même stock.
On pose τ = t c₀/L. Horizon τ = 2,5. Si une lèvre sort du régime
sonique compatible, arrêter et consigner ce résultat.

1. Repartir des états uniformes à τ = 0. Garder les défauts de démarrage,
   notamment le minimum de pression à la lèvre avant réflexion.
2. Prendre N = 64, 128, 256, 512 cellules par L, Δτ = 0,2/N.
   Vérifier la positivité, le CFL ≤ 0,45 et les bilans de masse,
   impulsion et énergie par tronçon et par côté. Seuil sur chaque
   résidu absolu, 10⁻⁹ de la grandeur de référence sur L et pleine
   section, avec p₀/c₀² pour la densité et c₀ pour les vitesses.
3. À τ = 5/8 la détente a traversé la bifurcation, sans atteindre aucun
   fond dans la solution exacte. Comparer les profils de pression aux
   moyennes conservatives analytiques, la masse perdue à l'intégrale du
   débit sonique et relever les ordres observés. Exiger une décroissance
   stricte des erreurs L¹ de pression et de masse perdue par côté.
4. Remplacer les deux longueurs de branche par L/2 chacune à N = 128.
   Vérifier que les pressions de chacune des deux voies retrouvent le
   tube droit à 10⁻¹⁰ p₀ près, y compris après réflexion.
5. Sur le cas dissymétrique, comparer à τ = 2,5 les pressions par
   restriction conservative deux à deux entre grilles successives.
   Exiger une diminution stricte des écarts L¹ sur chaque côté.
   Comparer aussi les masses perdues, les pressions des deux lèvres,
   des fonds et du tronc au fil du temps. Aucune référence exacte
   de profil après réflexion n'est présumée.
6. Sur le tube droit seul, reprendre à 5,13 MPa les délais d'azote de
   [l'essai 11](../detente/trajet/README.md), 11 voies, 5 seuils,
   même recalage par PT201 et même censure. Les échecs antérieurs
   sont connus. Examiner les deux grilles N = 1 024 et 2 048 pour
   que PT201 soit entre centres. Conserver les échecs sans ajustement.

Il s'agit de contrôles internes à cette étude. Aucune observation ne couvre
la bifurcation, le rejet bilatéral ou les retours d'onde simulés ici.
Ni ces seuils ni une convergence numérique ne qualifient le produit.
