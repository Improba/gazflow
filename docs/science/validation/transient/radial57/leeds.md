# Leeds · Température de sortie d'un tube de cuivre entouré de sable sec

[Protocole avant comparaison](protocole-leeds.md) ·
[Sources, capteurs et limites](../mesures57/README.md) ·
[Conduction cylindrique](../../../model/radial57.md)

Il s'agit d'une confrontation exploratoire aux mesures de laboratoire,
distincte de la [vérification numérique](README.md). L'eau circule dans
15,5 m de tube, en trois passages. On utilise uniquement l'essai de
réchauffement par l'eau. L'essai de retrait de l'isolant en surface
reste disponible pour une autre confrontation. Aucun coefficient
n'est ajusté aux températures de sortie.

## Mesures et traitement

Données de Saleh Meibodi et Simon Rees (2023),
[*Pipeline Dynamic Thermal Response Experimental Data*](https://doi.org/10.5518/1439),
© University of Leeds, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
Les [conditions du banc](https://eprints.whiterose.ac.uk/id/eprint/184944/)
viennent des tableaux 1 et 2 et de la figure 4. L'extracteur
[`leeds.py`](leeds.py) vérifie l'empreinte du classeur, puis prend les
colonnes A à C, lignes 4 à 760 de `PipelineStepChange`. Il convertit les
heures en secondes sur la grille nominale de 200 s après contrôle de
l'arrondi à 0,019 s près. Il écarte les prédictions des auteurs.
Seule la température d'entrée force le calcul. La sortie ne sert qu'à
la comparaison.

Le [test Rust](../../../../../back/crates/gazflow-core/tests/radial_leeds.rs)
ajoute au module de conduction un transport 1D d'eau à vitesse $u$
constante, par volumes finis amont et Euler implicite. Dans chaque
section de longueur $\Delta x$, la capacité de l'eau par mètre est
$C_w=\rho c_p\pi r_i^2$. En posant $a=u\Delta t/\Delta x$, le bilan
de l'eau s'écrit

$$
C_w(1+a)\left(T_j^{n+1}
  -\frac{T_j^n+aT_{j-1}^{n+1}}{1+a}\right)=-q_j\Delta t.
$$

On résout cette équation avec les solides par un appel à `Gas::Finite`
par section, de l'amont vers l'aval. Le nom de ce bord dans l'API
vient de l'application au gaz. Seule sa capacité sensible intervient
ici, évaluée pour l'eau. Ce banc n'appelle aucun solveur hydraulique
du réseau. À chaque section et à chaque pas, il contrôle les bilans de
l'eau, puis de l'eau et des solides ensemble, à 10⁻⁶ J/m près.

## Résultats du 26 décembre 2026

Sur les 756 dates strictement positives, le calcul principal donne
un écart absolu moyen de **0,05763 K**. Le maximum atteint **1,06858 K**
dès le premier relevé à 200 s. En divisant le pas par deux, il descend
à 0,62056 K. Le pas influe donc fortement sur la réponse initiale
même lorsque l'écart moyen évolue peu.

Le calcul principal utilise 16 mailles axiales, 32 cellules de sable,
un pas de 25 s et une entrée interpolée linéairement. Le biais et les
écarts signés sont calculés dans le sens calcul moins mesure. Aucun
signal n'a été décalé dans le temps.

| Date | Sortie mesurée en °C | Sortie calculée en °C | Écart en K |
| --- | ---: | ---: | ---: |
| Départ, hors moyenne | 16,35428 | 16,00000 | −0,35428 |
| 1 h | 36,75799 | 36,87771 | +0,11972 |
| 24 h | 37,17370 | 37,08476 | −0,08894 |
| 42 h | 37,21161 | 37,11909 | −0,09252 |

Chaque variante change une seule hypothèse du calcul principal.
La dernière colonne donne la plus grande différence absolue entre
les deux calculs aux mêmes instants après le départ.

| Variante | Biais en K | Écart absolu moyen en K | Maximum absolu en K | Instant du maximum | Écart au principal en K |
| --- | ---: | ---: | ---: | ---: | ---: |
| Principal | −0,036385 | 0,057629 | 1,068575 | 200 s | 0,000000 |
| 32 mailles axiales | −0,036831 | 0,057788 | 0,984027 | 200 s | 0,084548 |
| Pas de 12,5 s | −0,035667 | 0,057051 | 0,620555 | 200 s | 0,448020 |
| 64 cellules de sable | −0,036347 | 0,057633 | 1,066167 | 200 s | 0,002408 |
| Rayon externe de 4,5 cm | −0,445759 | 0,447459 | 1,066751 | 200 s | 0,434622 |
| Départ à 21,8 °C | −0,009724 | 0,074665 | 1,049763 | 400 s | 1,031475 |
| Entrée maintenue à gauche | −0,036264 | 0,058322 | 1,105750 | 200 s | 0,154989 |

Les contrôles d'énergie passent sur les sept calculs. Le test ne
fixe aucun seuil de conformité aux mesures. À 1 h, 24 h et 42 h,
les écarts absolus de température du calcul principal excèdent chacun
les 0,062 K annoncés pour une sonde. L'écart moyen sur l'ensemble
du signal ne suffit donc pas à valider ces trois points.

Choisir 21,8 °C pour l'état initial réduit le biais mais augmente
l'écart absolu moyen et crée dès le départ un écart de +5,44572 K.
L'[ambiguïté des publications](../mesures57/README.md) reste visible.
Le choix de 16,0 °C fixé avant calcul est conservé. La réduction du
rayon du domaine change la température calculée jusqu'à 0,435 K,
contre 0,0024 K pour le doublement du nombre de cellules de sable.
La géométrie des échanges reste donc une limite importante de ce
témoin, même sur un maillage radial raffiné.

## Portée de la comparaison

L'axe du tube est à 4,5 cm du bord libre. Le fond et les cloisons
latérales sont isolés. Le modèle remplace ce domaine par un cercle
de rayon 11,28 cm de même aire, maintenu à 16,2 °C sur tout le
périmètre. Ce choix affecte les pertes de chaleur et la durée de
diffusion. Il faudrait résoudre la conduction dans la section réelle
avec un échange en surface pour confronter la puissance mesurée
au-dessus du sable. Le flux traversant le cuivre inclut la chaleur
accumulée dans le sable. Le flux cylindrique extérieur ne reproduit
pas les conditions imposées à la surface du bac.

La vitesse et la température ambiante ne sont connues qu'en moyenne.
Les capteurs de température ont une incertitude publiée de 0,062 K.
Cette valeur ne suffit pas à construire une incertitude combinée sur
le calcul. La série échantillonnée toutes les 200 s ne résout pas
l'ouverture ni le temps de transit de 63 s. Le calcul ne confirme
aucune précision sur le front. Le banc ne mesure ni les interactions
avec le gaz, ni les contacts d'un revêtement, ni les comportements du
sol sur 7 ou 30 jours.

## Reproduire

Depuis la racine, avec Python 3.10 ou plus récent et le conteneur du
projet. L'extrait intermédiaire reste hors versionnement. Le test
exige son empreinte et ne s'exécute que sur demande explicite.

```sh
d=docs/science/validation/transient
bash "$d/mesures57/fetch-leeds.sh" /tmp/gazflow-mesures57-leeds
mkdir -p docs/temp
python3 "$d/radial57/leeds.py" /tmp/gazflow-mesures57-leeds > docs/temp/leeds57.json
docker compose run --rm --no-deps -T back cargo test --locked --profile validation -p gazflow-core \
  --test radial_leeds -- --ignored --nocapture --test-threads=1
```
