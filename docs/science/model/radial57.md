# Conduction cylindrique dans la paroi, le revêtement et le sol

Le module Rust [`thermal::multilayer`](../../../back/crates/gazflow-core/src/thermal/multilayer.rs)
calcule les échanges autour d'un mètre de conduite. Il sert à étudier
une coupe radiale isolée. L'appel explicite à ce module ne change aucun
réglage, résultat sérialisé ou point de reprise de la
[thermique du réseau](05b-transient-thermal-coupling.md).
Le réseau conserve son coefficient global ou, sur option, ses
[deux capacités par maille](../validation/transient/c03/README.md).

L'[essai de référence](../validation/transient/radial57/README.md)
mesure les erreurs d'espace et de temps après une marche imposée au gaz.
Il ne qualifie ni la conduction du sol sur site, ni l'assemblage de cette
nouvelle discrétisation avec les parcelles, l'hydraulique et les stations.

## Paramètres et domaine

`Input::build` reçoit le rayon interne, le film gaz $h$ en W/(m² K),
puis trois couronnes successives, paroi, revêtement et sol. Chaque
`Annulus` fixe le rayon externe en m, la conductivité $k$ en W/(m K),
la capacité volumique $c$ en J/(m³ K) et le nombre de cellules.
Les rayons sont positifs et strictement croissants. Les propriétés
sont finies, strictement positives et constantes dans chaque matériau.
Les résistances de contact par unité de surface $R''$ aux interfaces
paroi/revêtement et revêtement/sol sont finies et positives ou nulles
en m² K/W. Le nombre de cellules est au moins un par matériau et au
plus 512 au total. Le refus intervient avant la construction du maillage.

On impose la température du champ lointain $T_f$ sur le cylindre
externe du sol à chaque pas. Son rayon est un paramètre du modèle
et ne représente pas directement la profondeur d'enfouissement.
Le sol est homogène, isotrope et sans stratification. Pas de transfert
d'humidité, de nappe, de gel, de surface libre, de conduction axiale
ni d'interaction entre conduites. Le film est constant, sans loi de
dépendance au débit.

## Discrétisation et signes

Dans chaque matériau, la conduction radiale sans source vérifie

$$
c \partial_t T = \frac{1}{r}\partial_r (r k \partial_r T),
\qquad q = -2 \pi r k \partial_r T.
$$

Le débit de chaleur $q$ en W/m est positif du gaz vers le sol.
Les faces sont équidistantes en logarithme du rayon à l'intérieur de
chaque matériau. Entre les faces $a$ et $b$, la température représentative
est placée à $\sqrt{ab}$. La capacité en J/(m K) et la résistance de
chaque demi-cellule en m K/W sont

$$
C = \pi (b^2-a^2)c,
\qquad R_{1/2}=\frac{\ln(b/a)}{4\pi k}.
$$

Entre deux centres, on additionne les deux demi-résistances et, si la
face de rayon $r$ sépare deux matériaux, $R''/(2\pi r)$. Au rayon interne
$r_i$ le film ajoute $1/(2\pi r_i h)$ à la première demi-résistance.
Le bord externe traverse seulement la dernière demi-cellule.
La somme $R$ de ces résistances de face est la résistance cylindrique
stationnaire exacte, indépendante du découpage à l'arrondi près.
`Model::steady` initialise les centres au prorata de la résistance
cumulée entre le gaz et le point considéré. Des températures égales aux
deux bords donnent un état de repos uniforme.

## Pas de temps et reprise

`Model::step` applique Euler implicite sur une durée positive $\Delta t$
en secondes. Pour la cellule $i$, avec $R_i$ du côté interne,

$$
q_i = (T_{i-1}^{n+1}-T_i^{n+1})/R_i,
\qquad C_i (T_i^{n+1}-T_i^n) = \Delta t (q_i-q_{i+1}).
$$

Le premier bord utilise soit `Gas::Prescribed` pour une température
maintenue, soit `Gas::Finite` pour une charge homogène de capacité
constante $C_g$ en J/(m K). Dans ce second cas,
$C_g(T_g^{n+1}-T_g^n)=-\Delta t q_0$ ajoute une résistance
$\Delta t/C_g$ en série dans le calcul de $q_0$. Il s'agit d'un échange
purement sensible sans advection, variation de composition, travail de
pression ni inversion d'enthalpie.

Le système tridiagonal se réduit du champ lointain vers le gaz.
Chaque cellule associe la conductance $C_i/\Delta t$ vers son ancienne
température à la conductance de l'extérieur déjà réduit. On remonte
ensuite du gaz au champ lointain pour calculer les flux et les nouvelles
températures. Le coût et la mémoire sont linéaires en nombre de cellules.
Les conductances positives donnent des moyennes pondérées et préservent
les bornes thermiques en arithmétique exacte. Le pas reste déterminant
pour la précision, en particulier après une rupture de consigne.

`Step` restitue l'état des solides, la température finale du gaz et les
quatre transferts signés en J/m. Les variations de stock des trois
matériaux utilisent les incréments avant arrondi à la température absolue.
La somme des trois variations vaut le transfert gaz vers paroi moins le
transfert sol vers champ lointain. Pour une longueur homogène $L$ en m,
multiplier les énergies par $L$ et débiter le gaz une seule fois.
Les capacités et les températures des centres sont accessibles pour
contrôler indépendamment les stocks.

Le pas laisse son origine intacte. L'appelant garde le nouvel état
uniquement si le pas est accepté. La reprise sérialise les températures
des centres par rayon croissant et une empreinte SHA-256 de la version
du modèle et de l'entrée complète, maillage compris. Le lecteur limite la
taille du profil. Le calcul refuse une empreinte ou une taille
incompatible. L'appelant doit aussi conserver la date, l'état du gaz,
la chronologie des frontières et l'identité de la coupe. L'empreinte
locale ne couvre pas ces informations.
