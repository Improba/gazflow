# Sources et données d’essai

## Air pulsé dans un tube lisse

L. Plotnikov et L. Osipov, *Applied Sciences* 14(17), 7758 (2024). Air
à 22 ± 1 °C et 98,0 ± 0,2 kPa, tube rond de 30 mm de diamètre intérieur
et 1 m de longueur, paroi intérieure lisse. Un volet rotatif pulse le débit.
Figure 4, aucun turbulateur, fréquence de 10,6 Hz et vitesse moyenne
annoncée de 24,8 m/s. La section 2 distingue les fils de mesure. Le fil de
vitesse est placé près de l’axe, le fil associé au coefficient local est
posé sur un substrat affleurant à la surface intérieure. La chaîne de
mesure présente une réponse de 3 à 6 ms. Les incertitudes relatives annoncées
sont 5,3 % pour la vitesse locale et 10,9 % pour le coefficient local. La
publication est en accès ouvert sous CC BY 4.0 et renvoie à ses figures pour
les données. [Article, DOI 10.3390/app14177758](https://doi.org/10.3390/app14177758) · [PDF consulté](https://pdfs.semanticscholar.org/50a8/e96425acf991d5923cda28c3cea983f23e23.pdf)

Les CSV contiennent les coordonnées de lecture, dont l’origine est le pixel
supérieur gauche de l’image JPEG extraite. Pour vérifier visuellement le
relevé, utiliser le PDF consulté et Poppler `pdfimages` dans un répertoire
de travail. Le CSV de la figure 4 retient les centres de traits, près de
chaque repère espacé de 5 ms de 10 à 290 ms, avec un déplacement horizontal
maximal de 2,5 ms pour lire les zones opaques du tireté. La vitesse est lue
sur la même colonne. La figure 10 retient seulement les centres des symboles
des trois séries (7 chacun). Aucun ajustement n’est effectué sur les
traits de tendance. Aucun fichier source n’est modifié ou republié ici.

```sh
pdfimages -f 6 -l 6 -j plotnikov.pdf figure4
pdfimages -f 9 -l 9 -j plotnikov.pdf figure10
sha256sum plotnikov.pdf figure4-000.jpg figure10-000.jpg
```

| Fichier | SHA-256 |
|---|---|
| PDF | `79ee0685a86ae0a8e326afe28feb77b39ca4f1f07772198494b8ca2230486cf8` |
| JPEG figure 4 | `698873f2ddb5d12f1f218c834a7c07156f20fb8efed4b26fe9e7ffb055a9652c` |
| JPEG figure 10 | `81b1714e14b2ccab9ba0b4e4f42720acf02f165294b6d11e86d623964f3b0152` |

## Détente d’azote, essai 11

S. T. Munkejord et al., *Energy* 211, 118560 (2020). La section 2.2 et le
tableau 2 identifient les sondes d’azote. La feuille `Overview` et le
dessin du classeur précisent que les capteurs de gaz s’avancent de 9 mm
dans un diamètre intérieur de 40,8 mm. La feuille `Specifications`,
lignes 19 à 51, identifie les sondes de paroi en colonne G. Leur
profondeur radiale et leur réponse n’y sont pas documentées. Le classeur
individuel de l’essai 11, sous CC BY 4.0, est vérifié suivant l’audit
GazFlow. [Article des expérimentateurs](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf) · [Classeur et licence](https://zenodo.org/records/3928227) · [Audit du classeur](../../azote/README.md)

## Autres détentes examinées

- Les essais 3, 4, 6 et 8 du même dépôt SINTEF changent de phase. Même
  l’essai 3, initialement gazeux, atteint un état où apparaissent des
  gouttelettes. La partie gazeuse initiale est utile à une étude de
  célérité et ne fournit pas une seconde trajectoire thermique intégrale
  pour le banc monophasique actuel. [Munkejord et al., §4.2 et §5](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=16)
- L’essai I1 de Haque et Richardson publie la pression, la température du
  gaz et celle de la paroi interne. L’azote se détend depuis une cuve
  verticale et la convection naturelle produit une stratification. La
  loi R21 en vitesse débitante axiale ne suffit pas à définir cet
  écoulement. [Richardson et al., figures 2 à 4](https://www.icheme.org/media/25273/major-hazards-onshore-and-offshore-icheme-symposium-series-130-1992-16-richardson.pdf)
- Les essais de décompression de la thèse Collard rendent lisibles des
  historiques de température de paroi pour les essais 3 et 4 de National
  Grid. Ils portent sur du CO₂ dense qui change de phase. Les essais
  initialement gazeux 1 et 2 y sont comparés sur la vitesse de propagation
  en fonction de la pression. [Collard, chapitre 5](https://discovery.ucl.ac.uk/id/eprint/1471446/2/Alex%20Collard%20PhD%20Thesis%202015-08-03_FINAL_CORRECTED.pdf#page=109)
