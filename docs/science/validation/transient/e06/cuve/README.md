# Cuves d’air, que change le temps de décharge ?

[Échange thermique fini](echange53/README.md) · Trois scénarios de paroi comparés aux deux limites ci-dessous, sur les mêmes 96 observations.

[Étude dans GazFlow](etude/README.md) · Comparer le premier passage d’une pression en mode graphique ou depuis la CLI, puis le vérifier par quadrature indépendante.

[Modèle physique](../../../../model/blowdown-e06.md) · [Domaine des accidents](../README.md) · [Protocole](protocole.md) · [Résultats](comparaison.json)

**Une décharge rapide laisse peu de temps à la chaleur pour entrer dans
la cuve.** Le gaz se refroidit et sa pression baisse plus vite que si
la température restait constante. Lors d’une décharge lente, les
échanges avec la paroi deviennent importants.

![Pressions sur petite et grande cuves. Les mesures rapides sont proches du calcul adiabatique et les lentes se rapprochent du calcul isotherme.](../../../../../assets/decharge-cuves.svg)

## Comparaison à deux expériences

Les symboles proviennent de [Dutton et Coverdill, figure 4](https://www.ijee.ie/articles/Vol13-2/ijee924.pdf#page=7).
Chaque panneau utilise son temps caractéristique V/(A a₀). La pression
et ses erreurs sont divisées par la pression initiale. Un écart de 0,01
vaut donc 1 % de cette pression, quel que soit l’instant.

<!-- chiffres:cuves -->
| Décharge | Hypothèse | Biais | Erreur absolue moyenne | Maximum absolu | Intersections | Avec marge de lecture |
|---|---|---:|---:|---:|---:|---:|
| Rapide | Adiabatique | −0,01248 | 0,01300 | 0,02272 | 46/48 | 48/48 |
| Rapide | Isotherme | +0,04107 | 0,04107 | 0,08000 | 18/48 | 22/48 |
| Lente | Adiabatique | −0,05548 | 0,05548 | 0,09311 | 13/48 | 14/48 |
| Lente | Isotherme | −0,00349 | 0,01666 | 0,03469 | 34/48 | 45/48 |
<!-- fin:cuves -->

Le biais est signé du calcul vers la mesure, soit calcul moins mesure.
Une intersection signifie que la courbe calculée rencontre le rectangle
d’incertitude publié pour le symbole. La colonne élargie ajoute la marge
de lecture indiquée au [protocole](protocole.md). L’instant initial
imposé est exclu. Les incertitudes peuvent être corrélées entre points.

La courbe adiabatique passe sous les 48 observations centrales de
la décharge lente. L’erreur maximale vaut 9,31 % de la pression initiale.
Même le modèle isotherme manque trois rectangles élargis. Aucune
hypothèse ne décrit tout le domaine. Les deux expériences changent
à la fois le volume et le diamètre du col. Elles ne permettent pas
d’attribuer tous les écarts aux échanges de chaleur. La loi réelle
d’ouverture, les pertes et les valeurs brutes ne sont pas identifiées
par ces lectures. Ces deux cas ne qualifient ni conduite rompue, ni choc,
ni changement de phase. Le refus du réseau reste en vigueur.

## Contrôle de la transition sonique et de l’équilibre

Le [cas de calcul d’Atkinson Science, §6](https://atkinsonscience.co.uk/PDFs/WebApps/Discharge%20of%20a%20Pressure%20Vessel%20Theory%20Guide.pdf#page=21)
utilise une cuve de 50 L à 10 bar absolus, une sortie de 5 mm et une
contre-pression de 1,01325 bar. Le gaz est de l’air, avec γ = 7/5.
L’exemple fixe la température initiale à 298,15 K. Le module retrouve
la transition sonique à 16,91025 s. Sur les dix premières pressions
après l’origine, l’écart aux tables arrondies est inférieur à 9,48 Pa.

Le dernier point mérite une vérification séparée. Le guide [extrapole
la fin de décharge](https://atkinsonscience.co.uk/PDFs/WebApps/Discharge%20of%20a%20Pressure%20Vessel%20Theory%20Guide.pdf#page=25)
et donne 27,593 s. GazFlow obtient **28,16321 s**, soit 0,570 s de plus.
À 27,593 s, la pression calculée dépasse de 226,57 Pa le dernier chiffre
tabulé et de 221,57 Pa la contre-pression. Près de l’égalité, le débit
tend vers zéro. Prolonger la tangente peut avancer l’instant de contact.

Pour contrôler l’intégration sans utiliser cette extrapolation, le
[lecteur Python](compare.py) emploie la primitive de la loi adiabatique,
indépendamment du pas numérique du [code Rust](../../../../../../back/crates/gazflow-core/src/blowdown.rs).
On note b le rapport de contre-pression, τ le temps réduit et P la
pression réduite. La première branche donne P = (1 + k τ)⁻⁷ avec
k = (5/6)³/5. Dans la seconde branche, poser z = √((P/b)²⁄⁷ − 1).
La conservation de l’énergie et la loi de tuyère donnent

```text
dτ/dz = −√5 b^(−1/7) (1 + z²)^(3/2)
F(z)  = [z √(1+z²) (2z²+5) + 3 asinh(z)] / 8
τ(z)  = τ_sonique + √5 b^(−1/7) [F(√0,2) − F(z)]
```

L’égalisation correspond à z = 0. La dichotomie inverse la même relation
pour toute date intermédiaire. Sur les onze dates, le plus grand écart à
cette solution est inférieur à 10⁻⁸ Pa, et les deux instants diffèrent
de moins de 10⁻¹¹ s. Cet accord porte sur les mêmes hypothèses physiques.

## Reproduire les calculs

Depuis le conteneur backend, dans `/app/back`, lancer

```sh
cargo test --locked -p gazflow-core --test blowdown
cargo build --locked -p gazflow-core --example vessel_discharge
D=/app/docs/science/validation/transient/e06/cuve
python3 -B "$D/compare.py" target/debug/examples/vessel_discharge
```

Le [programme](../../../../../../back/crates/gazflow-core/examples/vessel_discharge.rs)
lit une étude JSON sur son entrée standard. Les temps de fin croissent
depuis zéro. Chaque ligne de sortie du tableau `states` fournit les
inventaires à la fin de l’intervalle, les masses et énergies sorties et
la chaleur reçue **sur cet intervalle**. Les événements sont en secondes
depuis le début de l’étude. Le pas maximal concerne la phase subsonique
adiabatique. Le modèle isotherme impose la température et calcule la
chaleur nécessaire. Il ne prédit pas le transfert thermique de la paroi.

```json
{
  "thermal": "adiabatic", "volume_m3": 0.05, "gas_constant_j_kg_k": 287.053,
  "gamma": 1.4, "pressure_pa_abs": 1000000, "temperature_k": 298.15,
  "max_step_s": 0.01,
  "segments": [
    {"until_s": 30, "area_start_m2": 0.000019634954084936207,
     "area_end_m2": 0.000019634954084936207, "back_pressure_pa_abs": 101325}
  ]
}
```

Pour la seconde hypothèse, remplacer `adiabatic` par `isothermal`.
Une contre-pression supérieure à la pression de la cuve sur une sortie
ouverte produit un refus. Le calcul ne traite pas de remplissage.
