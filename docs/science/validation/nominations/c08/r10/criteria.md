# R10 · Protocole complémentaire avant mesure

La [géométrie initiale](../cas-r10.json) reste inchangée. Une expérience
distincte demande 8 kg/s sans réserve, avec du méthane parfait à 288,15 K,
une entrée à 5 MPa absolus, une limite supérieure de 5,5 MPa absolus par
conduite et des plafonds symétriques de 3 et 5 kg/s. Aucun renforcement.
La référence est le [calcul indépendant](reference.py).

Chaque combinaison des deux lois de frottement et des deux minima de
livraison reprend le nominal, puis le retrait de a et celui de b, depuis
la même géométrie. Conserver les coupes, les refus et les témoins.
Une coupe doit énumérer exactement les conduites restantes dans le sens
direct. Vérifier 8, 5 et 3 kg/s respectivement. Pour une coupe U, la grille
descend de U à U/40 par pas de U/40 et s'arrête au premier point vérifié.

| Loi | Minimum absolu (Pa) | Nominal | Sans a | Sans b |
| --- | ---: | ---: | ---: | ---: |
| Colebrook-White | 4 800 000 | 7,8 | 5 | 3 |
| Nikuradse | 4 800 000 | 8 | 5 | 3 |
| Colebrook-White | 4 999 000 | 0,8 | 0,5 | 0,3 |
| Nikuradse | 4 999 000 | 0,8 | 0,5 | 0,3 |

Ces valeurs attendues en kg/s sont des livraisons sur grille. La loi
par défaut de Colebrook-White doit refuser le nominal à 8 kg/s par
dépassement du débit de b d'environ 0,001174414 kg/s. En régime rugueux
de Nikuradse, les deux pertes à 3 et 5 sont identiques et la livraison
de 8 doit passer à 4 800 000 Pa. Au minimum haut, les deux lois doivent
refuser 36 points par cas pour pression, dont le premier nominal sous
Colebrook-White pour débit également. Exiger les deux motifs dans ce cas.

Contrôler chaque tentative par inversion de pression, avec les tolérances
C08 de 0,01 Pa et 10⁻⁸ kg/s. Le seuil relatif du rejeu reste 10⁻⁶.
Un défaut de convergence, une tentative manquante ou une violation différente
invalide la preuve. Pour les témoins vérifier aussi la conservation, les
débits de chaque ouvrage restant, les marges et la disparition de l'ouvrage
retiré. Comparer les déficits publiés à [8 − U, 8 − livraison] et prendre
les maxima de chaque borne pour le pire cas. Aucun refus ne réduit U.
