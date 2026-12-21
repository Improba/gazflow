# Protocole moteur avant calcul

La lecture des [deux oscillogrammes](../methode.md) est connue. Comparer
les deux configurations avec GazFlow sans modifier le modèle à la lumière
des écarts. Aucun seuil d’acceptation physique.

- Tronc et bras 3 de longueur L = 0,15 m. Bras 2 de longueur mL pour
  m = 1 et 2. Diamètre 0,005 m. Débits nuls aux fonds, jonction intérieure
  sans perte. Équilibre à 101 325 + 980,665 Pa absolus puis pression
  imposée de 101 325 Pa dès le premier étage. L’échelon de −100 mmCE
  est conditionnel et sa durée réelle inconnue.
- Même gaz parfait isotherme de substitution sur les deux réseaux.
  T = 293,15 K et R = 343²/T pour imposer c_T = 343 m/s, indépendamment
  de la masse molaire. Inertie, sans terme convectif, sans frottement ni
  thermique. Aucune correction de paroi. TR-BDF2, N = 8, 16, 32 cellules
  par L et Δt = 2L/(343 N), horizon 56L/343. En cas d’arrêt, conserver
  le diagnostic et ne pas compléter les signaux.
- Contrôler le maximum de |u|/343 aux points acceptés et l’écart de masse
  cumulé rapporté au stock initial. Comparer chaque fond à la grille
  suivante aux instants communs par moyenne des écarts absolus de pression.
- Repérer les extrema des pressions brutes aux deux fonds, sur trois cycles
  autour des crêtes nT et des creux (n+½)T, dans une fenêtre de ±T/4.
  T est la [période fondamentale sans pertes](../fonds.py). Pour retrouver
  les trois derniers creux lisibles de la figure 9, supposer n = 2, 3, 4
  sur I et n = 1, 2, 3 sur II, d’après le nombre d’oscillations visibles.
  L’origine temporelle n’est pas donnée. Vérifier la sensibilité en avançant
  la sélection d’un cycle. Signaler les extrema de bord. Aucun recalage
  sur les pressions calculées.
- Reprendre la même période moyenne, les trois excursions crête-creux
  et le rapport de la troisième à la première que pour les lectures.
  Garder les échecs de convergence ou les désaccords, y compris si un
  maillage grossier mime mieux la décroissance mesurée.

## Complément exploratoire avec frottement

Après examen des six calculs sans pertes, rejouer les mêmes cas en
rétablissant le frottement de Darcy par défaut et en prescrivant
μ = 15 × 10⁻⁶ × 101325 / 343² Pa·s. Cette viscosité dynamique assure
une viscosité cinématique de référence identique à celle du
[témoin acoustique](../methode.md) à la pression ambiante supposée.
Conserver les mêmes fenêtres, bilans et comparaisons entre grilles.
La température reste imposée et la loi de Darcy est quasi stationnaire.
Aucun réglage sur les oscillogrammes.
