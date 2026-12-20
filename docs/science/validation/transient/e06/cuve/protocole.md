# Cuve isolée, protocole de confrontation

Protocole exploratoire du 20 décembre 2026 après lecture des figures et
avant exécution du module Rust sur celles-ci. La figure, les points et
les indications qualitatives des auteurs sont connus. Aucun coefficient
ne sera ajusté. Pas de revendication d’essai aveugle.

## Deux expériences en air

[Dutton et Coverdill, 1997, figure 4 p. 129](https://www.ijee.ie/articles/Vol13-2/ijee924.pdf#page=7)
comparent deux décharges. On conserve les deux, y compris le cas lent où
les échanges de chaleur avec la paroi devraient faire échouer le modèle
adiabatique. Les mesures sont des lectures de symboles, sans données brutes.
Le SHA-256 du PDF lu est
`96e62ecae009da853ed70e65db0994c4a9126344bafafe141a8dded11b150f29`.
Aucune image de l’article n’est redistribuée.

- La cuve de 4 920 cm³ utilise la tuyère convergente QN1.4 de 6,36 mm.
  La contre-pression divisée par la pression initiale vaut 0,085.
- La cuve de 29 100 cm³ utilise la QN1.1 de 1,63 mm. Le rapport vaut 0,093.
- On note τ = t A a₀ / V et P = p/p₀, avec A la section du col et
  a₀ la célérité initiale. En gaz parfait adiabatique à γ = 1,4, le
  modèle réduit ne dépend que de τ et de la contre-pression relative.
  Les valeurs de normalisation R = 287,053 J/(kg·K), T₀ = 298,15 K et
  p₀ = 1 MPa ne sont pas des mesures de départ. Le calcul restitue les
  coordonnées réduites sans reconstituer des secondes expérimentales.
  La section effective est égale à la section géométrique dès τ = 0.
- Extraire le premier masque avec `pdfimages -f 7 -l 7 ijee924.pdf raw`.
  La grille fait 3 021 × 4 591 pixels, origine en haut à gauche. Dans
  [les relevés](points.json), les deux vecteurs pointent du coin haut
  gauche vers le haut droit et le bas gauche. Inverser cette application
  affine pour tenir compte de la rotation. Les abscisses et ordonnées
  relatives s’étendent respectivement de 0 à 5 et de 1 à 0.
  Les centres des cercles sont repérés par contraste entre les rayons
  de 18, 25 et 32 pixels, puis vérifiés visuellement. Retirer la légende
  et le marqueur initial imposé, conserver les 48 autres par courbe.
- Rapporter biais signé (calcul moins lecture), moyenne et maximum des
  erreurs absolues, sans réajuster l’horloge. Les auteurs indiquent
  ±0,15 en τ et ±0,0075 en P à 95 %. Compter les rectangles rencontrés
  par la courbe monotone, puis élargir exploratoirement de ±0,012 en τ
  et ±0,004 en P pour la lecture graphique. Ces marges représentent
  environ six pixels et ne sont pas une estimation statistique.
  Le comptage ne constitue ni une probabilité ni un seuil de qualification.
- Intégrer à pas maximal 0,005 unité de temps réduit, puis 0,0025.
  Vérifier la stabilité des pressions réduites à 10⁻⁸ près et des
  instants réduits de transition et d’équilibrage à 10⁻⁷ près.

## Vérification mathématique

[Atkinson Science, exemple 6, tableaux 1 et 2](https://atkinsonscience.co.uk/PDFs/WebApps/Discharge%20of%20a%20Pressure%20Vessel%20Theory%20Guide.pdf#page=21)
fournit une comparaison de calculs, sans mesure. Reprendre le R de la
figure 5, 287,053 J/(kg·K), l’équation intermédiaire donne 287,055.
Conserver les dix pressions intermédiaires distinctes hors origine
et la dernière ligne extrapolée. Distinguer le passage sonique du temps
d’égalisation. Contrôler le module par une primitive analytique à γ = 1,4
aux onze dates. Seuils numériques internes de 0,01 Pa et de 10⁻⁶ s sur
les événements. Ne pas adopter l’extrapolation finale comme vérité exacte.

## Contre-essai isotherme

Après la première comparaison adiabatique, tester l’autre limite thermique
sur les mêmes points, à section inchangée et sans ajustement, en maintenant
le gaz à sa température initiale. Vérifier la première loi avec la chaleur
apportée au gaz. La date d’égalisation et la pression sont obtenues par
intégration de la loi de tuyère. Aucun pas de temps n’est imposé dans la
branche isotherme. Ce second essai reste exploratoire.
