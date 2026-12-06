# Diagnostic des pertes fixes dans GasLib-4197

Depuis le lot A1, les pertes `pressureLossIn` et `pressureLossOut` des régulateurs
GasLib sont assemblables en service sans débit de référence physique. Elles suivent
la même régularisation au voisinage du débit nul que les résistances fixes étudiées
ici. Le diagnostic ci-dessous porte sur la réduction passive du scénario initial.
Les nominations publiées des sorties continuent d'exiger une masse volumique normale
pour convertir leurs débits en kg/s. [Fiche des éléments](../../../model/03-elements.md#régulateur-en-service)

## Contradiction de borne du scénario initial

La réduction de performance retire les organes actifs et fixe une pression de 60 bar absolus
par composante. Le retrait de `controlValve_28`, seul lien de `sink_178`, isole ce nœud. La
préparation fixe alors `p(sink_178) = 6 000 000 Pa` et le réseau importé porte la borne
`p(sink_178) ≤ 4 701 325 Pa`. La contradiction tient sur un seul nœud, indépendamment de
l'EOS, de la tolérance de Newton et de la conversion des débits. Le mode `certificate`
vérifie ces trois faits sur le chemin d'import et la réduction d'origine.
[Fichiers GasLib](https://gaslib.zib.de/testData.html)

La simulation stationnaire évalue les équations avec des commandes imposées. Le plan §4.8
vérifie les bornes sur le résultat de simulation pour le verdict de faisabilité. La sentinelle
du certificat contrôle donc la préparation du scénario borné. Les équations et le verdict
de convergence du solveur stationnaire restent inchangés.

La [sentinelle autonome](../../../../../back/crates/gazflow-io/tests/steady_bench_conditions.rs)
reproduit la préparation initiale avec le véritable corpus et vérifie le rejet avant
chronométrage, sans appliquer le patch d'énumération.

```sh
cargo test --locked --offline -p gazflow-io --test steady_bench_conditions
```

## Cycle analytique

Deux nœuds A et B sont reliés par deux résistances de 0,5 bar, orientées A → B et B → A.
Une pression de 60 bar absolus est imposée en A et aucun débit n'est prescrit en B. Le
bilan impose le même débit de circulation dans les deux orientations.

- Avec des signes égaux, la somme des deux chutes sur le cycle vaut ±1 bar. Les contraintes
  de pression sont contradictoires.
- Avec des signes opposés, la somme est nulle. Selon la branche, B vaut 59,5 ou 60,5 bar
  absolus. La circulation reste libre dans les seules égalités, ce qui explique le rang
  déficient détecté sur les quatre formulations orientées. Sur chacune des branches
  compatibles, les deux inégalités originales imposent à la circulation d'être à la fois
  positive ou nulle et négative ou nulle. Le débit est exactement nul et les deux états de
  pression sont admissibles.

## Énumération sur la composante de 776 nœuds

La composante de `resistor_20` garde ses 826 liens, son ancre `source_1` et ses 205
prélèvements du scénario initial. Le diagnostic garde GERG direct, le budget de
80 itérations et tous les paramètres initiaux. Pour la résolution auxiliaire, chacune
des six pertes fixes est écrite `Δp = s ξ`, avec `s ∈ {−1, +1}`. Les résistances
sont ordonnées comme dans le fichier, `resistor_1`, `resistor_2`, `resistor_13`,
`resistor_16`, `resistor_19`, `resistor_20`. Un bit à 1 désigne le signe positif.

Les 64 systèmes orientés convergent en six itérations. Sur l'ensemble des branches,
le maximum des résidus hydrauliques normalisés est de `8,14e-16` et le plus grand
déséquilibre massique absolu est de `2,63e-15 kg/s`. Le contrôle final reconstruit les résidus de conduite
et de résistance d'origine, tous les bilans, les pressions imposées et les bornes. Pour
chaque perte fixe, il contrôle séparément `|Δp| = ξ` et `q Δp ≥ 0`, avec le débit et la
chute signés dans l'orientation stockée. Les soutirages sont des injections négatives.
Les bornes de débit volumique sont converties par l'importeur en kg/s avec les densités
locales déclarées et la densité normale GERG du méthane en repli à 101 325 Pa et 273,15 K.
[Loi des résistances à perte fixe, équations 10a et 10b](https://www.osti.gov/servlets/purl/1896440#page=8)
[Unités et schéma GasLib](https://gaslib.zib.de/download/schemaDocumentation.pdf#page=150)

Aucune branche calculée ne satisfait le sens du débit sur toutes les pertes fixes.
Chacune dépasse aussi les 11 mêmes plafonds de pression. Par exemple, `sink_7` se
situe entre 59,16373 et 60,15873 bar absolus pour une limite de 36,31325 bar absolus.
L'énumération donne un point par branche et ne certifie pas l'unicité de ces points.
Elle ne constitue donc pas une preuve d'infaisabilité hydraulique de la composante.
Le certificat singleton démontre l'incompatibilité du scénario complet avec les
bornes publiées.

Pour poursuivre sur le scénario complet, il faut une pression d'ancrage admissible ou
une topologie de réduction approvisionnant explicitement `sink_178`. Pour poursuivre sur
la composante isolée, il faut une commande des organes et une nomination cohérentes avec
les zones de pression, ou un témoin indépendant qui satisfasse les équations et les bornes
de cette composante.

## Reproduction en copie de travail

Appliquer [diagnostic.patch](diagnostic.patch) à une copie du commit `6a7853b`
avec `git apply --unidiff-zero /chemin/vers/diagnostic.patch`. Il s'agit d'un instrument de diagnostic, à garder hors du noyau publié. Les fichiers
GasLib restent externes.

| Fichier | SHA-256 |
|---|---|
| `GasLib-4197.net` | `fc7b6837dd0ea2189df97f1c6b580299811ebae5f46f529a578ae016b6c694b1` |
| `GasLib-4197.cs` | `f52af22b29a790480f7ca8e291dd5de7f0f4bbed0094cf6e2e2c88d2b43ca338` |

Dans Docker Rust 1.88, avec le corpus monté en lecture seule sous `back/dat`, exécuter
depuis le workspace Cargo, dans cet ordre.

```sh
GAZFLOW_SIGN_DIAGNOSTIC=small RAYON_NUM_THREADS=4 cargo bench --locked --offline -p gazflow-io --bench steady_gaslib -- --noplot
GAZFLOW_SIGN_DIAGNOSTIC=certificate RAYON_NUM_THREADS=4 cargo bench --locked --offline -p gazflow-io --bench steady_gaslib -- --noplot
GAZFLOW_SIGN_DIAGNOSTIC=component RAYON_NUM_THREADS=4 cargo bench --locked --offline -p gazflow-io --bench steady_gaslib -- --noplot
```

[Résultats des 64 branches](branches.json)
