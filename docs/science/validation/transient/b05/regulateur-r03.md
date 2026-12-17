# R03, passage du débit à la pression puis retour

## Question

Le [régulateur C5](../b02-c5-pressure-slope.md) éprouve les régimes sur
deux rampes de 3 600 s. Le [cas d’isolement](../isolation-r03.md) date
la fermeture commandée d’une vanne. Ici, aucune commande ne change.
La pression calculée en aval immédiat du régulateur détermine laquelle
de ses deux contraintes est active. Une solution par caractéristiques
donne les deux instants de bascule et quatre grandeurs physiques.

## Référence avant exécution

La [conduite B05](README.md) est horizontale, de longueur L = 1 600 m
et de diamètre 0,8 m. Sa section vaut S = 0,16π m². Gaz parfait
isotherme à 320 K, R = 500 J/(kg K), c = 400 m/s, sans convection
ni frottement. L’axe va du régulateur vers la sortie. L’amont du
régulateur reste à 6 MPa absolus. La consigne de pression aval
P vaut 4,5 MPa absolus et le plafond Q vaut 50 kg/s.

Poser T = L/c = 4 s, Z = c/S, H = 1 000 Pa, a = 85/64 s et
h(t) = H sin²(πt/T). La sortie de la conduite reste à p₀ = P − h(a).
À l’instant initial, q(x) = Q et p(x) = p₀ + H sin²(πx/L). Cet état
est fourni, hors équilibre. Les deux extrémités du profil satisfont
les conditions aux limites dès le départ.

Dans le modèle acoustique, p ± Z(q − Q) se conservent le long des
caractéristiques de vitesse ±c. Jusqu’à 3 s, chaque extrémité reçoit
exclusivement des valeurs du profil initial. À l’entrée, la valeur
incidente p − Z(q − Q) est p₀ + h(t). Le plafond Q impose q = Q tant
que cette pression reste sous P. La pression P devient ensuite active.
À la sortie, p + Z(q − Q) vaut aussi p₀ + h(t), par symétrie du profil.
Avec b = T − a et δ = h(a), on obtient

* p entrée = min(P, p₀ + h(t)).
* q entrée = Q − max(h(t) − δ, 0) / Z.
* q sortie = Q + h(t) / Z.
* M(t) = S L (p₀ + H/2) / c² − [F(t) + F(u) − F(a) − δ(u − a)] / Z,
  avec u = min(b, max(a,t)) et F(t) = H[t/2 − T sin(2πt/T)/(4π)].

Cette dernière identité intègre le débit net de la conduite. Les deux
franchissements exacts sont **1,328125 s** et **2,671875 s**. La mesure
numérique est l’intervalle entre deux états acceptés successifs, sans
interpolation entre modes. L’incertitude de localisation est la largeur
de cet intervalle. Il ne s’agit pas d’un intervalle de confiance.

| Cellules | Pas en s | Passage en pression, s | Retour au débit, s |
|---:|---:|---:|---:|
| 64 | 0,125 | [1,25, 1,375] | [2,625, 2,75] |
| 128 | 0,125 | [1,25, 1,375] | [2,625, 2,75] |
| 128 | 0,0625 | [1,3125, 1,375] | [2,625, 2,6875] |
| 256 | 0,0625 | [1,3125, 1,375] | [2,625, 2,6875] |
| 256 | 0,03125 | [1,3125, 1,34375] | [2,65625, 2,6875] |

Les lignes consécutives ne changent qu’un paramètre à la fois. La
diagonale 1, 3, 5 reprend les trois grilles B05. Au total, 240 pas
TR-BDF2 directs au moyen de `TransientStepper`, sans faire intervenir
le contrôleur de reprise. Ce témoin ne mesure ni les rejets du
contrôleur C5 ni les marges d’une station industrielle.

## Décision

Exiger sur les cinq grilles les deux changements attendus, dans l’ordre
et dans les intervalles ci-dessus. Chaque changement de mode observé doit
coïncider avec le signal de changement du moteur, y compris si un étage
intermédiaire a changé de régime. Refuser toute équation inattendue.
Sur tous les états, reprendre le plafond ponctuel B05 de 1,25 % des
échelles H, H/Z pour les deux débits, et SLH/c² pour le stock. Sur les
six instants communs espacés de 0,5 s, le maximum d’erreur de chaque
grandeur doit être au plus 0,6 fois le précédent à chaque raffinement
diagonal. Le critère de phase sur une période libre reste propre à B05.
Exiger simultanément les limites de masse de 10⁻⁸ kg et 10⁻¹² du
stock par pas, puis de 10⁻⁷ kg et 10⁻¹¹ du stock au cumul final.
Le lecteur exige aussi la somme signée cohérente à chaque pas.

## Exécution

Le [test Rust](../../../../../back/crates/gazflow-core/tests/transient_r03_regulator.rs)
est ignoré par défaut. Le [lecteur](regulator_switch.py) est obligatoire
pour statuer. Depuis `/app/back` dans le conteneur borné, sur une
destination neuve montée en écriture dans `/evidence`, exécuter

```sh
set -eu
D=/app/docs/science/validation/transient/b05
python3 -B -m unittest discover -s "$D" -p test_regulator_switch.py -v
cargo test --locked --release -p gazflow-core --test transient_r03_regulator \
  acoustic_regulator_traces -- --ignored --exact --test-threads=1 --nocapture \
  > /evidence/regulator.log 2>&1
python3 -B "$D/regulator_switch.py" /evidence/regulator.log > /evidence/regulator.json
```

Le succès des tests synthétiques du lecteur est distinct du résultat de
cette commande. Les cinq séries et l’empreinte du journal doivent être
conservées. Une erreur de couverture, de décision, de trajectoire ou
de bilan interdit de conclure à une bascule vérifiée.

## Résultats sur le banc de décembre 2026

Le lecteur retrouve les deux bascules sur les cinq combinaisons de
pas et de mailles. Les intervalles communs vont de 1,3125 à 1,34375 s
et de 2,65625 à 2,6875 s. Chacun a une largeur de 31,25 ms et contient
son instant analytique, respectivement 1,328125 et 2,671875 s. Ce sont
des bornes de localisation. Le test ne mesure pas un retard de réponse
d’actionneur. Le journal de cette exécution porte l’empreinte SHA-256
`e30540714baba6ff8b4e0c43c45f9e651eb1617571a75059c73bb1c0d06f30f2`.
