# R21 · Délai de décharge aux fonds des branches

Protocole du 22 décembre 2026 fixé après lecture des figures et avant
lancement du calcul. Les résultats publiés sont connus. On ne réajuste
aucun paramètre sur ces résultats.

## Mesures et hypothèses

- [Hasegawa, Kawaguchi et Tanaka (1988), § 2 et § 3.3, fig. 1, 7 et 8](https://www.jstage.jst.go.jp/article/kikaib1979/54/503/54_503_1602/_pdf/-char/en).
  Air comprimé isolé à 591 kPa, décharge à l’atmosphère. On retient la
  ligne de 443,2 m dont le plan donne les positions. Diamètre de 27,6 mm,
  20 branches fermées de même diamètre supposé. Les cotes cumulées du
  dessin donnent 11,2, 99,8, 210,6, 321,3 et 432,1 m pour les prises
  2 à 6. Interpoler les positions des tés intermédiaires à pas uniforme
  entre ces cotes (4, 5, 5 et 5 intervalles). L’entraxe nominal de 22 m
  dans le texte ne suffit pas pour retrouver toutes les cotes.
- Les diamètres mesurés sur le tableau 1, 7,4, 13,5, 17,4 et 27,6 mm,
  déterminent le rapport de sections effectif avant contraction. Les
  légendes emploient 0,07, 0,24, 0,40 et 1. Le témoin sans branche,
  les bras de 1,5 m et ceux de 5,5 m donnent douze configurations.
- [Calcul publié en 1993, p. 597](https://www.jstage.jst.go.jp/article/isfp1989/1993/2/1993_2_595/_pdf#page=3).
  Reprendre 288 K, 101 kPa ambiants, pression initiale interprétée en
  absolu, facteur de Darcy 0,03 et contraction 0,8. Cette publication
  compare déjà ses calculs aux expériences de 1988, avec d’autres cotes.
  Ses paramètres constituent des hypothèses empruntées, sans garantie
  d’indépendance vis-à-vis des mesures. Air parfait, γ = 1,4, R = 287 J/(kg K).
  Parois adiabatiques, ouverture instantanée, aucun volume ajouté au té.

## Décisions avant calcul

1. Cible principale, les 12 dates au point 6 lues sur la figure 8. Cible
   spatiale, 12 dates supplémentaires aux prises 3 à 5 sur la figure 7
   pour les deux ouvertures 0,07 et 0,40 et les deux longueurs extrêmes.
   Les symboles superposés près de la sortie et les triangles de la figure
   7 ne servent pas à cette lecture. Ne pas recompter la prise 6.
   Les [coordonnées](lectures.csv) retiennent le centre estimé de chaque
   marque. Sensibilité de lecture ±0,20 s, environ 16 pixels pour un
   symbole de rayon 12 à 14 pixels. Cette plage ne renseigne ni
   l’incertitude instrumentale ni la répétabilité de l’essai.
2. Premier passage sous 0,83 fois la pression initiale depuis l’ouverture,
   par interpolation linéaire en temps, jusqu’à 12 s maximum. Compter
   toute absence séparément et la traiter comme un échec. Confronter
   chaque délai fin au centre et à sa plage. Vérifier si **toutes**
   les dates d’une série sont dans les plages. Examiner aussi si le
   surcroît de délai au point 6 entre 5,5 m et le témoin est résolu et
   reproduit pour chaque ouverture (différence des plages, soit ±0,40 s).
   Conserver chaque désaccord, y compris si une moyenne semble bonne.
3. Trois grilles de 220, 440 et 880 cellules du tronc, bras et pas de temps
   raffinés conjointement. Relever les deux écarts de délai, sans
   extrapolation. Repère pour interpréter le dernier écart, au plus
   0,05 s, un quart de la marge graphique. Vérifier qu’un verdict de
   lecture demeure identique sur les deux grilles fines.
4. Contrôler à la fin de chaque calcul le stock augmenté du rejet,
   en masse et en énergie totale, à 10⁻⁹ près relativement au stock initial.
   Même contrôle par branche avec le flux au té, pour éviter les
   compensations. Refuser les états non finis, pression ou masse volumique
   non positive, les vitesses intérieures soniques ou supersoniques, les
   rentrées d’air extérieur et un CFL supérieur à 0,5.

Un franchissement à −17 % ne contrôle ni la forme des premiers échos
ni les effets thermiques tardifs. Aucun verdict ne peut étendre le
domaine du moteur ni qualifier la rupture en réseau.
