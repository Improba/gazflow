# Yamal D02, six séries intérieures masquées

**Verdict négatif.** Les trois pressions passent les critères pour les deux
méthodes. Les trois débits dépassent le plafond d’erreur de 0,5 kg/s.
Le maximum atteint 3,33 kg/s pendant la descente du soutirage. Les douze
erreurs moyennes sont inférieures à celles du maintien. Aucun résultat
n’autorise une conclusion sur l’exploitation de Yamal, les campagnes
H₂-SimNet ou l’incertitude de capteurs réels.

Les [60 instantanés](../../transient/yamal/README.md) proviennent du
[cas public GasTranSim.jl](https://github.com/kaarthiksundar/GasTranSim.jl/tree/3b638762e4b43992e4df5ce744aaa87f14221080/examples/output/solution).
C’est une simulation de 24 h sur conduite idéale de 122 km. Ce jeu public
a aussi été étudié pour une comparaison de solveurs. Le présent banc
Python ne modifie aucun calcul du moteur. Il étudie l’inversion d’un
modèle réduit, sans nouvelle calibration. Les seuils de pression, de
débit et de couverture viennent de [D02 dynamique](../d02-dynamic/README.md).

## Séparation des données

Le [protocole](protocol.json), l’[inversion](estimate.py) et
l’[évaluateur](audit.py) ont été [figés](frozen.sha256) avant notation.
L’évaluateur vérifie les 66 empreintes et émet uniquement sept canaux. Le
temps de la ligne i vaut (i + 1) × 1 440 s, réception immédiate. La
pression est absolue en Pa et le débit signé de 1 vers 2 en kg/s. Les
indices de section j donnent la distance j × 122/121 km depuis l’entrée.

| Rôle | Pressions | Débits |
|---|---|---|
| Mesurés | 0, 40, 81, 121 | 0, 81, 121 |
| Cachés aux 60 dates | 20, 60, 101 | 20, 60, 101 |

Les observations reçoivent un bruit uniforme centré reproductible
d’écart type 250 Pa ou 0,12 kg/s. L’évaluateur ajoute 75 kPa à la pression
40 aux indices 29 à 43 inclus. Toutes les pressions manquent aux indices
24 et 25, tous les débits à 49. Le programme des frontières, l’état
initial complet, le calendrier des défauts et les cibles restent hors
du flux d’entrée de l’estimateur, y compris à l’indice 0. Un test remplace
chaque cible à toutes les dates et vérifie l’identité des entrées.

L’estimateur traite une ligne à la fois, sans accès algorithmique aux
lectures suivantes. Le premier passage a séparé les processus par fichiers
et flux standard sur le même hôte. Les empreintes permettent de détecter
des modifications entre les phases si elles sont conservées séparément.
Elles ne démontrent ni isolement de sécurité ni secret du corpus public.

## Inversion physique

Avec x dans [0,1], section A, célérité isotherme au carré c² = RT et
K = λ c² L / (D A²), les cinq inconnues sont la pression amont divisée
par 10 000 Pa et les quatre coefficients positifs b du débit. La base B
est celle de Bernstein de degré 3. La continuité associe à ce débit
une variation temporelle de pression quadratique dans l’espace.

    q(x) = B(x) b
    ∂p/∂t = −c² ∂q/∂x / (A L)
    p(x)² = p(0)² − K ∫₀ˣ q(u)² du

Le gaz et la conduite suivent les [paramètres du témoin](../../transient/yamal/protocole.md).
La troisième équation néglige l’inertie et la convection. On intègre
exactement le polynôme de degré six par quadrature de Gauss à quatre
points, à l’arrondi près. Le débit positif exclut l’inversion de sens.
Trois débitmètres seuls ne déterminent pas quatre coefficients. Les
pressions contribuent à identifier la forme du débit via la perte de
charge. Les valeurs cachées sont les sorties du modèle ajusté.

* **Instantané.** Moindres carrés pondérés par Gauss-Newton. Les échelles
  effectives de 2 kPa et 0,2 kg/s laissent une marge de modélisation.
  Retirer tour à tour une pression et normaliser son innovation par
  l’écart type combiné de la prédiction et de la mesure. Écarter au plus
  une pression, celle de plus grand score absolu si celui-ci dépasse 8.
  Refaire l’ajustement sur les lectures retenues.
* **Fenêtre.** Sur deux dates consécutives uniquement, réestimer les
  deux jeux d’inconnues avec les mêmes lectures filtrées et trois bilans
  souples de masse. Sur chaque tiers, calculer la pression moyenne par
  Simpson. À sa variation entre les dates, ajouter c² Δt / (A L/3) fois
  le débit net sortant moyen par trapèzes temporels. Le résidu visé
  est nul, avec une échelle de 30 kPa pour l’erreur de discrétisation.
  Seul l’état courant est publié. Sans date précédente complète,
  revenir à l’instantané si la date courante est complète.
* **Observabilité.** Les quatre pressions seules n’identifient pas les
  cinq inconnues. Sans pression, l’ancrage absolu est libre et la
  matrice des débits a au plus le rang trois. L’instantané refuse ces
  deux cas. Avec trois débits frais et une date précédente complète,
  la fenêtre peut ajouter les trois bilans. Elle exige au moins une
  date complète et refuse par prudence la perte de tous les débitmètres
  courants, même si une dynamique plus contraignante pouvait apporter
  des informations. Le rang local est contrôlé à chaque inversion par
  pivot partiel, seuil de 10⁻¹² fois le plus grand coefficient absolu
  des équations normales. Une singularité imprévue arrête le calcul.
  Ceci ne démontre ni unicité globale ni observabilité du champ continu.
* **Incertitude.** Propager l’inverse des équations normales par le
  gradient de chaque sortie. Ajouter en variance un plancher d’écart
  type de 2 500 Pa ou 0,75 kg/s, puis multiplier l’écart type total par
  1,96. Les intervalles nominaux supposent des résidus indépendants et
  négligent l’effet de sélection du capteur écarté. Chaque estimation
  porte la mention `uncertain`. Le bruit, les poids et les planchers
  sont des hypothèses de banc, sans étalonnage statistique.

## Résultats

Le [rapport complet](verdict.json) contient le biais moyen, l’erreur
quadratique moyenne sous racine, le quantile 95 %, les erreurs maximales
et les périodes avec et sans biais. La MAE compare les 56 dates communes
au maintien de la dernière estimation instantanée disponible strictement
avant la date courante. Maximum, couverture et demi-largeur moyenne
portent sur toutes les estimations publiées, 57 pour l’instantané, 58 pour
la fenêtre. Les colonnes doubles se lisent instantané puis fenêtre.

| Cible | MAE maintien | MAE | Maximum absolu | Couverture | Demi-largeur |
|---|---:|---:|---:|---:|---:|
| p20 (Pa) | 10 112 | 218 / 216 | 820 / 816 | 100 / 100 % | 5 751 / 6 395 |
| p60 (Pa) | 33 701 | 243 / 241 | 1 611 / 1 555 | 100 / 100 % | 5 460 / 5 949 |
| p101 (Pa) | 65 174 | 266 / 266 | 2 408 / 2 330 | 100 / 100 % | 5 581 / 6 211 |
| q20 (kg/s) | 7,037 | 0,194 / 0,193 | 1,316 / 1,316 | 100 / 100 % | 2,011 / 2,185 |
| q60 (kg/s) | 7,143 | 0,204 / 0,203 | 1,987 / 1,977 | 98,25 / 98,28 % | 1,696 / 1,799 |
| q101 (kg/s) | 7,029 | 0,277 / 0,276 | 3,335 / 3,330 | 96,49 / 96,55 % | 1,596 / 1,642 |

Les intervalles larges expliquent en partie la bonne couverture. Aux
indices 37 et 38, les bilans espacés de 24 min et la perte de charge
sans inertie ne suffisent pas à respecter le plafond de débit. La période
biaisée recouvre la rampe descendante. L’écart entre périodes n’isole
donc pas l’effet causal du biais. La pression 40 est détectée aux quinze
dates attendues, sans autre alarme. Le score absolu maximal hors biais
est 1,05, contre un minimum de 31,36 sur la pression fautive.

L’instantané refuse 24, 25 et 49. La fenêtre récupère 24 avec une ancre
vieille de 1 440 s, puis refuse 25 et 49. À 24, la demi-largeur atteint
43,4 kPa sur p20 et 12,37 kg/s sur q20. Cette incertitude mérite d’être
signalée même si la valeur centrale est proche de la référence.

## Reproduction du verdict protégé

Depuis la racine, préparer les [originaux vérifiés](../../transient/yamal/README.md)
dans un répertoire externe et utiliser Python 3.12. Remplacer les chemins
d’exemple par des chemins absolus, dans un répertoire de résultats neuf.

```sh
D=docs/science/validation/series/yamal-d02
F=/results/yamal-d02
O=/results/original
mkdir "$F"
python3 -B -m unittest discover -s "$D" -v
python3 -B "$D/audit.py" prepare "$F" --original "$O"
time python3 -B -I "$D/estimate.py" < "$F/observations.jsonl" > "$F/predictions.jsonl"
python3 -B "$D/audit.py" commit "$F"
```

Conserver le scellement affiché avant notation. Le premier calcul a pris
0,389 s pour les 60 dates, démarrage Python 3.12.3 et écritures inclus,
sur Linux x86-64. Durée indicative d’un passage.

```sh
SEAL=9763fa9ccd3b24307853d25e8d949393982da247c622b8e28015c11def942129
python3 -B "$D/audit.py" score "$F" --original "$O" --seal "$SEAL" > "$F/verdict.json"
```

Le code de sortie 1 accompagné du verdict est attendu pour ce résultat
négatif. Une erreur de lecture ou de scellement ne produit aucun verdict.
L’empreinte SHA-256 du rapport du premier passage est
`9f0915e202165e729cfe1b74812f37da2e3680161bf14ab2fadab4148676ef0e`.

Le [contre-essai conditionné](conditional.md) est une expérience
exploratoire séparée, avec état initial complet et programme connu.
La [comparaison des corrections](comparison.md) en détaille les entrées
et la reproduction.

## Après ouverture des cibles

La [reconstruction par propagation](propagation.md) estime l’histoire
récente du soutirage avec les seuls capteurs autorisés. Elle ramène
l’écart maximal à 0,277 kg/s sur cette trajectoire déjà étudiée. La
couverture est de 100 % avec des intervalles larges. Conserver le verdict
initial et distinguer l’exploration de l’évaluation indépendante.

Sur une [nouvelle trajectoire](holdout.md), le maintien du débit
pendant une coupure laisse une erreur maximale de 15,93 kg/s. Le rapport
distingue le premier refus, le rejeu de développement après correction par
les pressions et le test sur une seconde charge réservée.
