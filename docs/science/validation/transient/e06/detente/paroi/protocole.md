# R21 · Protocole de sensibilité au frottement

Choix fixés avant le premier calcul de ce banc. Les [résultats du même
essai](../trajet/README.md), y compris le désaccord à PT212, sont connus.
Aucun ajustement, aucune recherche de coefficient, aucun seuil de
qualification physique. On teste si un ordre de grandeur plausible du
frottement retarde les fortes baisses sans dégrader les autres passages.

* Reprendre les [délais archivés](../trajet/delais.json), l’azote parfait
  à γ = 1,4, le repos, les deux pressions absolues de 5,13 et 5,23 MPa
  et la géométrie à 10 °C du [témoin analytique](../README.md). Ouverture
  totale instantanée, sortie sonique vers 0,1 MPa, fond fermé, tube droit
  adiabatique à section constante. Aucune loi de gaz réel.
* Résoudre Euler 1D en volumes finis avec énergie totale, sans frottement
  puis avec facteur de Darcy constant 0,010 (Fanning 0,0025). Ordre de
  grandeur de Colebrook en tube lisse pour Re de quelques millions.
  Le terme source de quantité de mouvement est −f ρ v |v| / (2D).
  Garder l’énergie totale lors du freinage. Rejeter les états non physiques
  et la perte du régime de sortie prévu.
* Calculer jusqu’à 171 ms, avant L/c₀. Trois maillages de 512, 1 024 et
  2 048 cellules, faces x/L = s/4 + 3s²/4, s = i/N depuis la sortie.
  Flux intérieur de Rusanov, reconstruction limitée, deux étages explicites,
  CFL cible 0,45, demi-pas exacts de frottement de part et d’autre.
  Interpoler les pressions entre centres puis les premiers passages en temps.
* Reprendre les cinq baisses de 2, 5, 10, 15 et 20 bar, de PT201 à chacune
  des onze voies PT206 à PT216. Appliquer le [même plafonnement](../trajet/protocole.md)
  par baisse. Vérifier la couverture temporelle de chaque délai. Inclure
  les deux censures simples et la double, le nombre de passages communs,
  les écarts aux plages de sensibilité et les erreurs moyennes. Détailler
  les cinq niveaux, les quatre passages prédits mais absents dans l’étude
  initiale et la baisse maximale à PT212 sur la fenêtre du seuil de 20 bar.
* Publier les trois grilles, l’écart maximal et moyen entre délais plafonnés
  sur grilles successives, les changements de censure, les écarts au cas
  analytique sans frottement et les bilans de masse, quantité de mouvement
  et énergie avec contributions de frontière et de paroi. Rapporter
  les défauts de convergence. Le dernier maillage sert à la lecture
  des résultats, sans extrapolation. Conserver le refus E06.
