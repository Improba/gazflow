# R21 · Le coefficient de contraction explique-t-il l’avance ?

Protocole du 22 décembre 2026 rédigé avant le calcul des délais à 0,62.
Les lectures de 1988, les résultats à 0,80 et les essais thermiques
sont connus. Le contrôle du front est exploratoire, son ordre de
grandeur ayant déjà été estimé à partir de la loi de sortie.

## Une seule modification physique

Remplacer la contraction constante de 0,80 par 0,62 pour toutes les
ouvertures. [Tanaka et al., 1986, p. 3183, § 2.4](https://www.jstage.jst.go.jp/article/kikaib1979/52/481/52_481_3181/_pdf/-char/en#page=3)
emploient cette valeur théorique dans leur calcul de conduite droite.
Leur frottement dépend du nombre de Reynolds. Garder ici celui du
[banc adiabatique](../branches50/methode.md) pour isoler l’effet de
la contraction. Conserver notamment les diamètres du tableau 1 de 1988,
la paroi adiabatique et l’ouverture instantanée. Aucun ajustement.

## Décisions sur les délais

1. Reprendre le [protocole initial](../branches50/protocole.md), ses
   36 calculs, ses contrôles de domaine et de bilan et ses 24 lectures.
   Premier franchissement à 83 % de la pression initiale avant ou à
   12 s. Marge graphique de 0,20 s sur les dates et de 0,40 s sur
   les écarts entre bras longs et témoin à la prise 6. Compter à part
   tout passage absent, qui constitue un échec.
2. Pour expliquer l’avance à N = 0,07, les quatre délais du témoin
   puis les cinq délais avec branches doivent tous rentrer dans les
   plages sur la grille fine. Vérifier séparément le transfert aux
   quinze autres dates et les quatre écarts à la prise 6. Rapporter
   aussi les changements d’erreur absolue par rapport à 0,80.
3. Vérifier les décisions sur 440 et 880 mailles et les deux écarts
   successifs depuis 220 mailles, avec le même repère de 0,05 s pour
   le second écart. Aucune extrapolation.

## Contrôle distinct sur le front incident

Pour N = 0,07 et 0,40, confronter la chute initiale relative prédite
à la frontière aux marques de la prise 1 sur la
[figure 5 de Hasegawa et al., 1988, p. 1604](https://www.jstage.jst.go.jp/article/kikaib1979/54/503/54_503_1602/_pdf/-char/en#page=3).
L’axe vertical est logarithmique. Retenir l’enveloppe des centres
estimés pour Y = 0 et 5,5 m, élargie de 12 pixels de chaque côté
(environ un rayon de symbole, cadrage à 4500 pixels de hauteur).
Ce repère de lecture ne couvre ni l’écart de position, ni l’ouverture
réelle, ni la réponse des capteurs. Ne pas l’ajouter aux 24 dates et
ne pas en déduire un débit mesuré ou une qualification de R21.
