# R23, pourquoi deux intervalles restent indéterminés

Les mesures locales suffisent pour établir **deux inversions de l’ordre
pression-température** entre les séries 446 et 569. Elles ne permettent
pas d’attribuer l’écart à un appareil, à une convention de pression, à la
composition réelle d’un échantillon ou à la méthode expérimentale. Le
diagnostic E08, ses seuils, ses deux bandes d’exclusion et ses données
restent inchangés.

## Vérification des observations

Le contrôle relit uniquement les deux fichiers archivés de la base NIST
SRD 156. Les empreintes SHA-256 du [résultat](diagnostic.json) coïncident
avec celles du rapport E08. Les identifiants de série, les notices, les
auteurs, les longueurs et les phases sont contrôlés à la lecture. Les
points de référence appartiennent à Nixdorf et Oellrich (569, notice 167).
Les témoins sont Yang et al. (446, notice 145) et Deaton et Frost (1006,
notice 279). Les lignes de chaque jeu sont numérotées à partir de 1.

Les métadonnées des jeux retenus indiquent les trois phases A, G et GH,
les seuls composants eau et méthane, aucune autre propriété ni composition
variable dans les lignes. Cette description est cohérente avec l’hypothèse
méthane seul sur base sèche et eau pure. Elle ne fournit ni analyse de
pureté ni point de rosée avant refroidissement. D’autres notices locales
mentionnent des sels, des inhibiteurs, des mélanges, des études de
cinétique ou d’autres gaz. Une concordance des seules étiquettes de phases
ne justifierait pas de les ajouter.

E08 lit les températures en K, les pressions et leurs incertitudes en
kPa, puis multiplie ces deux dernières par 1 000 pour travailler en Pa
absolus. Le contrôle indépendant garde les kPa jusqu’à l’émission des
bandes. La série 569 atteint 24 959 kPa, soit 24,959 MPa, cohérente avec le
plafond de 25 MPa du résumé de la notice 167. Les quatre séries archivées
ne précisent pas dans chaque ligne la référence manométrique ni le niveau
de confiance des incertitudes. La convention absolue est celle du modèle.
Aucune correction atmosphérique ou de température n’est appliquée.
Les incertitudes archivées sont lues comme demi-largeurs, sans
interprétation probabiliste.

## Contradictions indépendantes du choix de l’interpolation

Supposons que la température d’équilibre croisse avec la pression.
Si la pression maximale d’un point A est inférieure à la pression
minimale d’un point B, alors une température minimale de A supérieure à
la température maximale de B suffit pour constater une contradiction.
Le calcul emploie les nombres décimaux du JSON. Les pressions des deux
points doivent être strictement séparées, de même que les températures.
Le tableau donne les écarts **après** prise en compte des incertitudes.

| Ordre forcé par la pression | P maximale de A / minimale de B (kPa) | Écart (kPa) | T minimale de A / maximale de B (K) | Inversion (K) |
|---|---:|---:|---:|---:|
| 446 ligne 2 avant 569 ligne 7 | 4 250 / 4 342 | 92 | 278,495 / 278,270 | 0,225 |
| 569 ligne 11 avant 446 ligne 4 | 6 006 / 6 010 | 4 | 281,360 / 281,305 | 0,055 |

Aucune courbe monotone ne peut donc traverser tous les intervalles des
mesures. Changer la forme de l’interpolation ne peut donc
pas résoudre ces deux désaccords. L’interpolation linéaire de référence
moins la température nominale observée donne respectivement −0,618537 K
et +0,192850 K. Ces résidus diffèrent des écarts minimaux du tableau.

La série 477 (notice 152, même premier auteur) répète les dix mêmes
couples pression-température et les mêmes incertitudes de pression.
Sa demi-largeur de température vaut 0,05 K contre 0,005 K pour 446.
Même avec cette autre transcription, les inversions restent de 0,18 K
et 0,01 K. Le deuxième cas est donc plus proche du contact entre
intervalles. La série 477 ne compte pas comme un nouveau témoin.

À température inchangée, un décalage uniforme des seules pressions de
Yang devrait atteindre au moins +92 kPa pour supprimer la première
séparation et au plus −4 kPa pour la seconde. À pression inchangée, un
décalage uniforme de ses températures devrait être au plus −0,225 K et
au moins +0,055 K. Dans chaque cas, les deux conditions sont
incompatibles. Ce constat ne permet ni d’isoler une cause ni de corriger
les mesures.

## Ce que couvre le diagnostic

* La branche 569 s’arrête à la ligne 15, avant la paire 16 et 17 dont les
  incertitudes se recouvrent. Les intervalles de pression admissibles
  doivent rester entre 2,722 et 7,919 MPa. Parmi les 23 témoins, 18 sont
  encadrés et 16 sont compatibles avec les températures de la branche.
* Les deux bandes de 3,992 à 4,354 MPa et de 5,994 à 6,434 MPa découlent des
  lignes 5 et 7, puis 11 et 12 de la référence. Elles sont plus larges
  que les seuls intervalles de Yang. La ligne 10 de 1006 est compatible
  avec l’encadrement et touche la deuxième bande. Il reste 15 points
  de comparaison en pression hors des deux bandes. Les exclusions
  proviennent de ces mêmes mesures, ce décompte ne vaut pas validation
  indépendante du domaine restant.
* Si la borne haute de pression dépasse 7,424 MPa dans la plage couverte,
  la ligne 15 devient la borne supérieure de température et donne
  284,03 K après incertitude. Tout intervalle admissible de rosée reste
  au plus à 284,01 K. La séparation stricte exigée par E08 devient
  impossible. La ligne 7 de Yang relève de ce cas.
* Si la borne basse de pression est inférieure à 2,967 MPa dans la plage
  couverte, la ligne 1 fournit 273,47 K comme température basse.
  L’état local doit rester au-dessus de 273,49 K ou à cette valeur.
  La qualification du côté froid de la frontière devient impossible.
  Une réponse sur la condensation peut rester disponible avec un point
  de rosée fourni et séparé.

Les deux désaccords portent sur la frontière triphasée. La condensation
n’a pas fait l’objet d’une mesure dans ces séries. Le refus commun des deux sorties dans les zones
exclues tient à la règle E08 qui exige de démontrer que la rosée sur eau
liquide précède l’entrée dans le domaine des hydrates au refroidissement.
Aucun des témoins ne valide une prévision de l’humidité, une quantité
d’eau libre ou la présence d’un dépôt dans une conduite.

## Reproduction locale

Depuis la racine du dépôt, après récupération des [archives NIST](../README.md), utiliser Python 3.10 ou plus récent et sa bibliothèque standard.

```sh
export E08_SOURCE="$PWD"
export E08_CACHE="$PWD/scripts/hydrates-e08/.cache"
P=docs/science/validation/hydrates-e08/inversions
python3 -B "$P/diagnostic.py" "$E08_CACHE" | cmp "$P/diagnostic.json" -
python3 -B "$P/test_diagnostic.py" -v
```

Le premier programme calcule les inversions indépendamment du code E08.
Les six tests contrôlent ensuite les décomptes publiés, le contact des
intervalles, les quatre bords d’exclusion, les deux limites de décision,
les unités, la composition et la pression de rosée. Les six ont réussi
sur les deux archives scellées et la fonction de décision inchangée.

Les [trois essais de Qureshi et al.](qureshi.md) confirment la première inversion avec une autre série de mesures.
