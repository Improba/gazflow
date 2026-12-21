# E06 · Pertes visqueuses et thermiques sur deux réseaux d’air

**Après deux périodes, les oscillations conservent 49 à 58 % de leur
amplitude dans le calcul et 51 à 56 % à la lecture des oscillogrammes.**
Le calcul tient compte de la diffusion radiale de quantité de mouvement
et de chaleur, des réflexions successives et de la superposition des
modes. Les quatre rapports entrent dans les plages de lecture. En retirant
la diffusion thermique, un seul y reste, avec deux extrema en bord de fenêtre.

Sur le réseau II, choisir le cycle précédent au fond long suffit à sortir
de la plage de lecture. La période calculée à ce même fond est un peu courte.
Ces résultats étayent une explication physique de l’amortissement pour
des oscillations faibles. **Le [refus de rupture R21](../README.md) reste
en vigueur.** Ce calcul autonome ne modifie aucune loi du moteur.

![Rapports des excursions mesurées et calculées sur les deux réseaux](amortissement.svg)

[Protocole avant calcul](protocole.md) · [Données calculées](resultats.json) · [Lecture et contrôle du document original](../ondes45/methode.md)

## Quatre voies sur deux montages

[Yoshioka et Morikawa, 1976, p. 219, figures 8 et 9](https://www.jstage.jst.go.jp/article/sicetr1965/12/2/12_2_215/_pdf#page=5)
montrent une détente d’air par rupture d’une membrane, avec pression
mesurée aux deux fonds fermés P2 et P3. Trois conduites de diamètre
intérieur 5 mm se rejoignent. Le tronc et le bras 3 mesurent 15 cm.
Le bras 2 passe de 15 cm (I) à 30 cm (II). On reprend les
[coordonnées des extrema](../ondes45/fonds.py) et les
[fenêtres du moteur](../ondes45/moteur/protocole.md). Le choix des cycles
vient du nombre d’oscillations visibles. Il manque une origine temporelle
sûre et une mesure synchronisée de l’ouverture. Les relevés et les écarts
précédents étaient connus avant le contre-calcul.

| Voie | Période lue en ms et plage | Période calculée en ms | Excursions lues en mmCE | Excursions calculées en mmCE |
| --- | ---: | ---: | ---: | ---: |
| I P2 | 4,77 [4,44 à 5,10] | 4,85 | 114, 88, 63 | 131, 101, 76 |
| I P3 | 4,77 [4,44 à 5,10] | 4,85 | 118, 87, 66 | 131, 101, 76 |
| II P2 | 6,13 [5,80 à 6,48] | 5,78 | 175, 131, 91 | 192, 161, 94 |
| II P3 | 5,88 [5,54 à 6,22] | 5,97 | 115, 95, 59 | 137, 89, 70 |

La période est la moyenne des deux intervalles entre creux. À II P2,
les intervalles calculés valent 6,16 puis 5,40 ms. La moyenne de
5,783 ms manque de 0,013 ms la borne basse non arrondie de 5,797 ms.
À II P3, la deuxième crête et le dernier creux tombent sur les bornes des
fenêtres. La période et le rapport qui en résultent sont donc fragiles.
Les plages décrivent une sensibilité aux pixels, sans portée statistique.

Pour l’échelon nominal de −100 mm de colonne d’eau, les quatre premières
excursions retenues dépassent les lectures centrales de 13,8 à 21,5 mmCE.
La valeur effective de l’échelon n’est pas donnée pour chaque trace.
Le rapport dernière/première excursion élimine ce facteur dans le modèle
linéaire. Il peut changer par superposition des ondes, même à énergie
constante dans un modèle sans pertes.

## Sensibilité de l’amortissement

Chaque nombre ci-dessous est un pourcentage. Les [deux calculs du
moteur](../ondes45/moteur/README.md) utilisent 32 mailles par 15 cm.
La colonne « visqueux » conserve la diffusion visqueuse instationnaire
seule. Les trois dernières incluent les deux diffusions.

| Voie | Lecture et plage | Moteur sans frottement | Moteur Darcy | Visqueux | Échelon | Rampe | Échelon, cycle avancé |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| I P2 | 55,0 [44,0 à 67,8] | 102,9 | 94,6 | 69,8 | 57,6 | 57,3 | 58,3 |
| I P3 | 56,0 [45,1 à 68,5] | 102,9 | 94,6 | 69,8 | 57,6 | 57,3 | 58,3 |
| II P2 | 51,7 [44,7 à 59,4] | 113,3 | 101,3 | 63,2 | 48,7 | 48,9 | 64,3 |
| II P3 | 51,0 [41,3 à 62,2] | 77,0 | 69,1 | 61,7 | 51,1 | 49,9 | 51,2 |

La rampe de durée L/c = 0,437 ms représente un temps de trajet sur le
tronc. Ce choix physique sert à tester le contenu en hautes fréquences,
sans estimer le mouvement de la membrane. Les rapports changent de moins
de 1,2 point. Les périodes passent à 4,76 ms sur I, 5,88 et 5,95 ms sur
II. Sur I, les deux derniers creux touchent alors les bornes. À II P3,
les deux extrema en bord le restent aussi pour la rampe et la viscosité seule.

Avancer les trois fenêtres d’un cycle modifie surtout le rapport de II P2
(+15,6 points). La première fenêtre de crête sur II contient le repos.
À II P3, le premier creux et la troisième crête de cette sélection sont
aux bornes. Les résultats détaillés conservent chaque signalement.

Le [mode unique avec couches limites minces](../ondes45/methode.md)
donnait 58 % sur I et 54 % sur II. L’écart entre les deux fonds de II
apparaît quand on calcule les extrema du signal composé. Les lois du
moteur, la discrétisation et le gaz de substitution diffèrent aussi de
ce calcul. On ne peut isoler la contribution thermique qu’en comparant
les deux variantes du même modèle de lignes.

## Calcul des retours

Les [équations 1 à 4 de Bilbao et Harrison, JASA 140, 2016, p. 729](https://www.pure.ed.ac.uk/ws/files/28265223/passive_domain_bilbao.pdf#page=3)
décrivent les lignes circulaires de Zwikker et Kosten. On en reprend les
coefficients avec des frontières propres au montage. Paroi rigide
isotherme, vitesse nulle à la paroi, air initialement au repos.
Les hypothèses restent c = 343 m/s, γ = 1,4, ν = 15 mm²/s, Pr = 0,71.
Avec s de Laplace, rayon a, pression perturbée p et vitesse moyenne
réduite U = ρ c u, les deux variables s’expriment en Pa. Les coefficients
Z et Y réduits s’expriment en m⁻¹.

```text
q = s a²/ν                    F(q) = 2 I₁(√q) / [√q I₀(√q)]
Z = (s/c) / [1 − F(q)]        Y = (s/c) [1 + (γ − 1) F(Pr q)]
dp/dx = −Z U                  dU/dx = −Y p
g = √(ZY)                     Re(g) ≥ 0
```

La [fraction continue NIST DLMF 10.33.1](https://dlmf.nist.gov/10.33.E1)
donne F = 2 / (2 + q / (4 + q / (6 + …))). On tronque après
20 + ⌈9 √√|q|⌉ niveaux. Les tests doublent la profondeur sur un
échantillon et comparent à la série entière à petit argument. Pour
s → 0, F = 1 − q/8 + O(q²). On retrouve Z → 8ν/(a²c) pour Poiseuille
et Y/s → γ/c pour la compression isotherme. Supprimer le seul terme
en F(Pr q) dans Y isole la contribution thermique à célérité fixée.

Quand |q| ≤ 1, la soustraction 1 − F perd des chiffres près de zéro.
À s = 10⁻¹⁴ s⁻¹, la formule directe surestimait Z de 17,3 % en double
précision. À 10⁻¹⁶ s⁻¹, son dénominateur s’annulait. Avec
D = 4 + q / (6 + …), le code simplifie q avant le calcul et utilise
Z = ν (2D + q)/(a²c), y compris à s = 0. Le développement commence
par 2D + q = 8 + 4q/3 + O(q²). Les tests vérifient cette limite sur
les axes réel et imaginaire et l’accord des deux formes au raccord.
Les contours employés pour les oscillogrammes restent dans |q| > 1.

Soit L = 15 cm, m = 1 ou 2, h = gL. Un fond rigide impose U = 0.
En remontant le long du bras de longueur dL, la pression au nœud vaut
celle du fond multipliée par cosh(dh). La vitesse réduite sortante vaut
(g/Z) tanh(dh) fois la pression du nœud. Comme les sections sont égales,
la continuité du débit donne, avec B = tanh(mh) + tanh(h),

```text
p_nœud / p_entrée = 1 / [cosh(h) + B sinh(h)]
p₂ = p_nœud / cosh(mh)          p₃ = p_nœud / cosh(h)
```

Le gain statique vaut 1 aux deux fonds. Sans pertes, la première marche
au fond vaut 4/3 de l’échelon, produit de la transmission de 2/3 au nœud
et du doublement au fond rigide. Le test vérifie ce niveau entre
l’arrivée directe et le premier retour suivant.

### Puissance et convergence

Sous excitation sinusoïdale, la dérivée de Re(p U*) est
−Re(Z)|U|² − Re(Y)|p|². Les puissances s’annulent aux fonds et se
compensent au nœud. On intègre séparément les deux pertes par Simpson
sur 512 intervalles par tube puis on compare leur somme à la puissance
d’entrée. Les nombres archivés en Pa² se multiplient par S/(2ρc) pour
obtenir des watts, avec S la section et une amplitude crête de 1 Pa
à l’entrée. Aux fréquences fondamentales sans pertes (224 et 174 Hz),
puis à 1 et 5 kHz, les douze bilans donnent une puissance absorbée
positive et un défaut relatif inférieur à 2,4 × 10⁻⁹. La part thermique
vaut 28 à 32 % dans les six bilans où elle est active. Ces proportions
concernent les régimes harmoniques et ne mesurent pas la chaleur
échangée pendant l’essai.

Pour l’échelon, p_entrée = −980,665/s. Pour la rampe, on multiplie par
(1 − exp(−sL/c))/(sL/c). L’inversion échantillonne s = σ + 2πik/D
avec D = 128 ms et σ = 128 s⁻¹. La synthèse de Fourier de signe positif
est multipliée par exp(σt)/D. On exclut Nyquist et on amortit la
troncature par exp(−20 (2k/N)⁴) comme prévu au protocole. La bande
numérique augmente avec N. Ce procédé peut laisser une faible oscillation
avant un front. Il ne sert pas à dater la première arrivée.

Les grilles de 8 192, 16 384 et 32 768 points donnent des pas de
15,625, 7,8125 et 3,90625 µs. Sur toutes les voies et variantes,
les écarts moyens absolus aux temps communs jusqu’à 56 L/c restent
sous 0,96 puis 0,33 Pa. Entre les deux grilles fines, la période change
d’au plus 0,004 ms et le rapport de moins de 0,12 point. Sur grille
fine à σ = 160 s⁻¹, les écarts moyens au contour initial restent sous
0,00011 Pa. Les critères numériques sont satisfaits, y compris pour
les extrema en bord dont le choix reste incertain.

## Portée

Les tubes rigides, les ondes planes et les propriétés constantes
décrivent de faibles perturbations. L’échelon idéal contient aussi des
fréquences pour lesquelles la longueur d’onde n’est plus grande devant
le diamètre. Le nœud sans volume ignore la géométrie locale. La montée
réelle, la réponse des capteurs et la température de paroi restent
inconnues. L’accord sur les rapports ne valide ni le front ni les
amplitudes absolues. Une forte détente avec convection, étranglement,
deux lèvres ouvertes ou changement de phase exigerait un modèle et une
expérience indépendants avec pressions, températures et ouverture
synchronisées sur les branches.

## Exporter les séries de pression

Depuis ce dossier, avec Python 3.10 ou plus récent et sa bibliothèque
standard, indiquer un nouveau répertoire de sortie. Le
[programme](exporter.py) refuse un chemin existant.

```sh
python3 -B exporter.py series
```

`series/ondes46-I.csv` et `series/ondes46-II.csv` donnent chacun les
deux fonds du montage indiqué. Pour un tableur, importer en UTF-8 avec
séparateur virgule et point décimal (langue des nombres anglais US).
En Python, utiliser `csv.DictReader` avec `encoding="utf-8"` et
`newline=""` à l’ouverture du fichier.

| Colonnes | Grandeur |
| --- | --- |
| `montage`, `temps_s` | Réseau I ou II et temps écoulé depuis le début de la commande en secondes |
| `dp2_visqueux_pa`, `dp3_visqueux_pa` | Variation de pression aux fonds 2 et 3 en Pa, échelon et diffusion visqueuse seule |
| `dp2_complet_pa`, `dp3_complet_pa` | Même échelon avec les deux diffusions |
| `dp2_rampe_pa`, `dp3_rampe_pa` | Rampe de durée L/c avec les deux diffusions |

Les pressions sont les écarts signés à l’équilibre initial. Une baisse
donne une valeur négative. Les 6 270 instants de 0 à 0,02448828125 s
par pas de 0,00000390625 s correspondent aux échantillons de la grille
principale (N = 32 768, σ = 128 s⁻¹) jusqu’à 56 L/c. Les valeurs sont
exportées sans recaler le premier point ni supprimer les petites
oscillations numériques avant le front. Les CSV contiennent uniquement
des calculs du banc, sans mesure brute ni trajectoire du moteur.
Le [test de relecture](test_exporter.py) retrouve les creux, périodes,
excursions, rapports et bords archivés pour les deux choix de cycles.

## Rejouer

Depuis ce dossier, Python 3.10 ou plus récent, bibliothèque standard.
Le [test](test_lignes.py) refait le calcul et compare l’archive à six
chiffres significatifs avec tolérance d’arrondi. Le graphique lit aussi
[l’archive Darcy](../ondes45/moteur/visqueux.json).

```sh
set -eu
d=$(mktemp -d)
python3 -B -m unittest -v test_lignes.py test_exporter.py
python3 -B etude46.py > "$d/resultats.json"
python3 -B graphique.py > "$d/amortissement.svg"
cmp amortissement.svg "$d/amortissement.svg"
```

[Modèle et inversion](lignes.py) · [Dépouillement](etude46.py) · [Figure](graphique.py)

Dans l’archive, les quatre grilles de chaque voie suivent l’ordre du
protocole, le troisième calcul est le principal. Les écarts comparent
les calculs consécutifs. Les triplets de lecture sont les bornes basse
et haute entourant la valeur centrale pour la période et le rapport.
Le champ `bords` indique les phases en unités de période sans pertes.
