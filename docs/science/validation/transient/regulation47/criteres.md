# R05, service pendant les seize secondes du repli

Protocole du 22 décembre 2026 fixé avant le calcul. Les [résultats du
banc](../regulation42/README.md) et le [premier contact](../regulation46/README.md)
sont connus. Les deux maintiens restent refusés.

Appliquer exactement les paramètres A puis B du [banc](../regulation42/criteres.md)
avec repli à l'heure prescrite et hystérésis lue en continu. Propager les
deux invariants avec le terme de Darcy signé et le retour aux deux bords.
Encadrer les trois ordres par leurs seuils, y compris les passages entre
nœuds. Vérifier la cohérence de la course, les bornes des deux ports et
des stocks de cuve, ainsi que le régime critique sur les seize secondes.
Le retour depuis la vanne doit pouvoir affecter la cuve sur cet horizon.

* Employer deux grilles de 20 et 40 subdivisions par seconde de coordonnée
  caractéristique. Exiger un recouvrement des encadrements des ordres et
  du stock final. Viser sur la grille fine au plus 50 ms de largeur sur
  la deuxième ouverture et 0,10 kg sur le stock final. En cas d'échec
  documenter le résultat, sans ajustement distinct entre A et B.
* Ne conclure à la livraison que si tous les contrôles physiques sont
  satisfaits en continu. Contrôler le signe du débit de raccordement
  et la première influence possible de la deuxième ouverture.
* Confronter les trois ordres de la grille Euler 256 et des caractéristiques
  à 2 048 cellules, puis les stocks finaux Euler des trois grilles, aux
  résultats continus. Inclure les arrondis publiés et conserver les cas
  indécidables. Vérifier la restriction au premier ordre de la campagne 46.
* Vérifier séparément le calcul signé, le cas sans frottement avec
  réflexion et le rejet de trajectoires ou d'ordres incompatibles.
  L'essai ne qualifie aucun retard réel ni le service après 16 s.
