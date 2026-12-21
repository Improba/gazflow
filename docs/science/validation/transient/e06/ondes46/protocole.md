# Protocole avant inversion · E06, réseau d’air

Les [lectures](../ondes45/methode.md), le calcul du mode fondamental
et le [résultat du moteur](../ondes45/moteur/README.md) sont connus.
Ce contre-calcul exploratoire teste si les pertes réparties permettent
de retrouver l’amortissement **avec les autres modes et les retours des
fonds**. Les deux réseaux I et II de [Yoshioka et Morikawa, fig. 8 et 9,
p. 219](https://www.jstage.jst.go.jp/article/sicetr1965/12/2/12_2_215/_pdf#page=5)
restent dans l’analyse quels que soient les écarts. Aucun ajustement
ni seuil d’acceptation physique. La rupture de conduite reste hors domaine.

## Entrées et comparaison

- Lignes de [Bilbao et Harrison, équations 1 à 4](https://www.pure.ed.ac.uk/ws/files/28265223/passive_domain_bilbao.pdf#page=3)
  avec paroi rigide isotherme, puis retrait de la diffusion thermique
  seule. Air au repos, c = 343 m/s, γ = 1,4, ν = 15 mm²/s et Pr = 0,71
  comme dans le témoin du premier mode. Aucune propriété déduite des mesures.
- Diamètre 5 mm. Tronc et bras 3 de longueur L = 15 cm, bras 2 de L ou
  2L. Nœud ponctuel conservatif, sorties fermées. Pression d’entrée
  variant de −980,665 Pa en échelon à t = 0. En sensibilité seulement,
  rampe linéaire de durée L/c pour les deux diffusions actives. Elle teste
  la dépendance au contenu haute fréquence sur un temps de trajet connu.
- Appliquer le [dépouillement du moteur](../ondes45/moteur/protocole.md)
  sans décaler les signaux. Garder les trois couples crête-creux,
  les bords, le rapport dernière/première excursion et la période moyenne
  entre creux. Publier aussi la sélection avancée d’un cycle. Signaler
  les extrema de bord, en particulier si la première fenêtre contient le
  repos. Comparer les périodes et rapports aux plages de lecture des
  quatre voies, sans les confondre avec des intervalles de confiance.
  Indiquer les excursions absolues sous réserve de l’échelon effectif.
  Comparer au moteur à 32 mailles par L, sans frottement et avec Darcy.

## Vérifications numériques

- Limites de Poiseuille et de compression isotherme à basse fréquence.
  Sans pertes, vérifier la première marche de pression de 4/3 de
  l’échelon aux deux fonds avant le retour suivant, à 0,1 % près.
  Vérifier la symétrie du réseau I et le gain statique unitaire.
- Pour chaque réseau et chaque loi avec pertes, imposer une pression
  harmonique unitaire à sa fréquence fondamentale sans pertes, puis
  à 1 et 5 kHz. Vérifier la positivité de la puissance absorbée et
  l’accord de la puissance d’entrée avec la somme des dissipations
  visqueuses et thermiques intégrées, défaut relatif inférieur à 10⁻⁶.
- Inverser les réponses de Laplace sur 128 ms avec abscisse 128 s⁻¹,
  sur 8 192, 16 384 et 32 768 points. Facteur numérique exp(−20 x⁴)
  avec x = fréquence / fréquence de Nyquist de chaque grille pour
  atténuer les oscillations de troncature. Pas de filtrage ultérieur.
  Contrôle de contour à 160 s⁻¹ sur grille fine.
- Comparer les pressions aux instants communs jusqu’à 56 L/c par
  moyenne des écarts absolus. Pour déclarer stables les métriques
  principales d’une voie, demander entre les deux grilles fines **et**
  entre les deux contours moins de 1 Pa en moyenne, 0,01 sur le rapport
  et 0,05 ms sur la période. Afficher aussi les échecs. Ces bornes
  numériques restent petites devant les dispersions de lecture.
  Aucune conclusion sur la résolution physique du front lui-même.
