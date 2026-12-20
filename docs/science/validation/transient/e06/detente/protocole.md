# Protocole exploratoire N₂ 11

Choix consignés avant extraction des premiers passages. La géométrie,
les métadonnées et les extrema de l’[audit](../azote/README.md) sont
déjà connus. Aucun critère d’acceptation physique. Aucun paramètre ajusté.

* Témoin théorique fixé à 5,13 MPa absolus, 283,15 K, γ = 1,4, R déduit
  de 28,0134 g/mol, 61,654 m et 40,8 mm. Contre-pression hypothétique de
  0,1 MPa absolu. Cas secondaire de sensibilité à une autre convention de
  pression initiale avec 5,23 MPa absolus. Ne pas choisir entre ces hypothèses
  selon la concordance.
* Seuls les cinq premiers capteurs de pression intérieurs PT201 à PT205
  sur l’axe tPT, positions du classeur à 10 °C. Ce choix suit la méthode
  de [Munkejord et al., §2.4.3](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=10)
  pour les fortes pressions. Vérifier la continuité de la cadence rapide
  de −45 à +20 ms, sans filtrage ajouté. Référence locale par voie égale
  à la médiane des valeurs de −45 à −5 ms. Rechercher ensuite les premières
  baisses de 2, 5, 10, 15 et 20 bar jusqu’à +20 ms. Garder les deux dates
  brutes encadrantes et interpoler linéairement entre elles. Signaler les
  retours au-dessus de chaque niveau. Une série sans premier passage unique
  au sens du premier intervalle descendant identifiable, ou des dates
  intercapteurs non strictement ordonnées, interdit l’estimation de vitesse.
* Comparer le délai PT205 moins PT201 et l’inverse de la pente du moindre
  carré ordinaire de t en fonction de x, avec constante libre, à la solution
  idéale. Les cinq dates doivent être conservées. Ni le zéro absolu de tPT
  ni une constante additive propre à chaque manomètre ne sont nécessaires.
* Perturber le seuil de ±1,2 bar, somme des deux amplitudes de 60 kPa
  indiquées pour une mesure par les auteurs. Pour chaque voie, élargir
  jusqu’aux échantillons encadrants. Propager les bornes par le signe des
  poids de régression. Ce scénario de sensibilité n’est pas un intervalle
  de confiance. Il ne couvre ni les incertitudes de position, ni les retards
  instrumentaux, ni les effets de filtrage. Ne reprendre aucune incertitude
  globale de vitesse d’un autre essai.
* Ne comparer ni température, ni débit, ni stock, ni vitesse matérielle du
  gaz, ni bilan énergétique aux mesures. Le domaine E06 demeure refusé.
