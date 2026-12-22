# Décharge de cuve avec échange thermique fini

Protocole exploratoire fixé avant exécution de la nouvelle série CLI. Les
relevés et les résultats des deux limites thermiques sont déjà connus.
Les scénarios et les métriques ci-dessous sont fixés avant de voir la
nouvelle courbe. Aucun paramètre ni décalage d'horloge ne sera ajusté.

## Données

Reprendre les 48 symboles hors origine de chaque panneau de la figure 4
de J. C. Dutton et R. E. Coverdill, *International Journal of Engineering
Education*, 13(2), 123–134, 1997. Les pressions sont des lectures
graphiques. Les auteurs indiquent ±0,15 pour le temps réduit et ±0,0075
pour la pression réduite à 95 %. [Article, figure 4 p. 129](https://www.ijee.ie/articles/Vol13-2/ijee924.pdf#page=7) · [Relevés du dépôt](../points.json) · [Protocole de lecture](../protocole.md)

| Cas | Volume (m³) | Tuyère | Diamètre du col (mm) | pᵦ/p₀ |
|---|---:|---|---:|---:|
| Rapide | 0,00492 | QN1.4 | 6,36 | 0,085 |
| Lent | 0,0291 | QN1.1 | 1,63 | 0,093 |

Reprendre la section géométrique du col dès l'origine et l'air parfait
avec γ = 1,4, R = 287,053 J/(kg·K), T₀ = 298,15 K et p₀ = 1 MPa.
T₀ et p₀ sont les normalisations conventionnelles du cas antérieur.
L'article précise que l'air revient à la température ambiante après
pressurisation et avant ouverture. Ses thermocouples servent surtout
à relever la température de départ et renseignent qualitativement
sur l'évolution thermique. La comparaison porte sur P = p/p₀ en
fonction de τ = t/t꜀, où t꜀ = V/(A√(γ R T₀)).
[Article, dispositif et tableau 1, p. 126–127](https://www.ijee.ie/articles/Vol13-2/ijee924.pdf#page=5) · [Comparaison des deux limites](../comparaison.json)

## Hypothèses d'échange

La troisième série garde le gaz parfaitement mélangé et une paroi
uniforme maintenue à T₀. Pour un débit massique sortant q ≥ 0, elle
résout dm/dt = −q et d(m cᵥ T)/dt = −q cₚ T + UA(T₀ − T).
UA est constant pour chaque trajectoire. Les témoins adiabatique et
isotherme gardent la même loi de tuyère. [Modèle de cuve](../../../../../model/blowdown-e06.md)

Le dispositif publié donne les volumes et diamètres des cols. Il ne
donne pas de UA ni de mesure quantitative du transfert. Poser
Aₛ = (36πV²)^(1/3), aire d'une sphère de même volume, comme échelle
géométrique pour chaque cuve. Cette aire sert uniquement à convertir
un coefficient de transfert illustratif en W/K. La figure du dispositif
représente une cuve cylindrique aux extrémités arrondies. Employer la
même hypothèse d'échange surfacique pour les deux cuves. Retenir
h = 1, 10 et 100 W/(m²·K), soit UA = h Aₛ pour chaque volume.
Ces trois ordres de grandeur définissent le balayage et ne bornent pas
la conductance physique. L'aire réelle, la convection interne et son
évolution, ainsi que l'inertie thermique de la paroi restent inconnues.
[Article, figure 2](https://www.ijee.ie/articles/Vol13-2/ijee924.pdf#page=4) · [Discussion de la figure 4](https://www.ijee.ie/articles/Vol13-2/ijee924.pdf#page=7)

Rapporter aussi Λ = UA t꜀/(m₀ cᵥ), rapport entre le temps de décharge
de référence et le temps thermique initial m₀ cᵥ/UA, avec
m₀ = p₀V/(RT₀) et cᵥ = R/(γ−1). Le coefficient h identique donne
des Λ différents du fait du volume et de la section de col.
La comparaison illustre l'effet combiné de ces échelles sous les
hypothèses choisies. Garder les trois scénarios et les deux témoins,
y compris en cas de dégradation de l'accord. Les observations
disponibles ne suffisent pas à identifier une conductance ou à
qualifier le modèle de paroi.

| h (W/(m²·K)) | UA rapide (W/K) | Λ rapide | UA lent (W/K) | Λ lent |
|---:|---:|---:|---:|---:|
| 1 | 0,1399 | 0,00152 | 0,4575 | 0,0755 |
| 10 | 1,3989 | 0,0152 | 4,5752 | 0,755 |
| 100 | 13,9892 | 0,152 | 45,7523 | 7,55 |

Ces conversions donnent t꜀ ≈ 0,4474 s et 40,2870 s, respectivement.
La conductance du scénario est constante, tandis que la capacité
thermique du gaz m cᵥ décroît avec la masse.

## Rejeu et lecture

1. Appeler `gazflow-back vessel -` avec une cible de 0,15 p₀ et une
   durée de 6 t꜀. Rejouer chaque cas sans conductance, puis avec chacune
   des trois valeurs. Vérifier les 121 dates, le bilan de masse à partir
   de pV = mRT, les bornes de pression et de température, le débit positif
   ou nul, la décroissance de la pression et les cumuls de masse sortie
   et de chaleur. La série à échange fini doit laisser `equalization_s`
   à `null`. Vérifier que les deux témoins sont identiques avec ou sans
   la troisième série.
2. Interpoler linéairement P aux centres des symboles. Rapporter biais
   signé (calcul moins lecture), moyenne et maximum des écarts absolus.
   Refaire la lecture sur une grille issue d'une durée de 5,25 t꜀.
   Rapporter la variation maximale de P entre les deux grilles aux
   centres et aux bords des rectangles. À trois centres par panneau
   (premier, 25e et dernier), confronter les deux interpolations au
   dernier point d'un appel dont la durée égale exactement la date
   visée. Le contrôle reflète à la fois l'interpolation et la dépendance
   éventuelle de l'intégration au découpage en sorties.
3. Compter les intersections avec les rectangles publiés puis les
   rectangles élargis à ±0,162 pour τ et ±0,0115 pour P, comme dans
   la campagne initiale. À chaque bord temporel, la monotonie encadre
   P par les deux sorties voisines. Si cet encadrement chevauche la
   limite du rectangle, relire la pression par un appel dont la durée
   égale celle du bord. Borner le bord gauche à zéro. Le comptage
   est descriptif, avec des observations et des incertitudes corrélées.
4. Comparer les pressions interpolées des deux témoins aux pressions
   archivées à 10⁻³ près en P. Exiger les mêmes nombres de rectangles
   rencontrés. Ces contrôles numériques ne constituent pas des seuils
   de qualification expérimentale.

Depuis la racine du dépôt, après compilation du binaire backend dans
le volume partagé par Compose.

```sh
D=docs/science/validation/transient/e06/cuve/echange53
docker compose run --rm --no-deps -T back \
  python3 -B "/app/$D/verifier.py" target/debug/gazflow-back > /tmp/gazflow-cuve-echange53.json
```

Pas de réglage par comparaison des passages soniques ou des cibles.
Les émissions, les ruptures et la dynamique des conduites restent
hors de ce cas de cuve.
