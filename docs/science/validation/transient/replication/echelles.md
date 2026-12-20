# Hypothèse de normalisation

Le calcul direct de la somme des injections et variations cellulaires
avec `math.fsum` sur les sorties à 5 × 10⁻¹⁶ laisse subsister un écart de
3,21 × 10⁻⁸ kg à 16 h. Tester une normalisation par des puissances de deux
pour rendre les allers-retours entre débits et pressions SI et inconnues
adimensionnées exacts pour les nombres normaux du banc. Prendre la plus
petite puissance de deux supérieure ou égale à chaque échelle. Reprendre
sans autre changement les trois niveaux de précision et les seize points.
Les seuils sur les grandeurs physiques restent identiques. Une réussite ne
généralise pas ce résultat aux réseaux réels ni aux autres lois de gaz.

## Diagnostic sur les sommes

Sur la variante horaire stricte à 2 112 conduites, le pire pas survient
à 16 h. Pour reproduire le diagnostic, relever pour chaque état observé
les 4 224 termes de variation et les 4 224 injections nodales avant
sommation. Les termes sont issus de [la variation de stock](../../../../../back/crates/gazflow-core/src/assembly/system/transient.rs)
et de [la masse aux limites](../../../../../back/crates/gazflow-core/src/transient/study.rs).
Il n’y a aucun combustible. Conserver les signes et l’ordre de parcours.

```text
dᵢ = (0,5 A) Δx [(ρ₀ − ρ₀ ancien) + (ρ₁ − ρ₁ ancien)]
e = somme(dᵢ) − 3 600 somme(qⱼ)
```

La réduction de gauche à droite en binaire64 retrouve exactement les
deux totaux du moteur aux 24 dates. En remplaçant les deux sommes par
`math.fsum` sur les mêmes termes, le défaut maximal passe de
1,345 × 10⁻⁸ à 3,210 × 10⁻⁸ kg. La somme signée des défauts passe de
6,618 × 10⁻⁸ à 1,206 × 10⁻⁷ kg. L’écart maximal de masse aux limites
par rapport à la rampe analytique vaut alors 2,701 × 10⁻⁸ kg.
L’erreur sur les termes eux-mêmes subsiste. Dans ce cas précis,
l’arrondi de la somme ordinaire la compense en partie.

## Expérience de changement d’échelle

Sur une copie du moteur, dans `System::prepare_reusing_layout` du
[module d’assemblage](../../../../../back/crates/gazflow-core/src/assembly/system.rs),
intercaler le bloc suivant après le calcul de `flow_ref` et avant les
contrôles des deux échelles. Reprendre les trois [commandes de la recette](README.md).
La transformation ci-dessous est limitée aux nombres positifs normaux.

```rust
let up = |x: f64| if transient_setup.is_some() && x.is_normal() && x.is_sign_positive() {
    let b = x.to_bits();
    f64::from_bits(((b - 1) | ((1_u64 << 52) - 1)) + 1)
} else { x };
let (pressure_ref, flow_ref) = (up(pressure_ref), up(flow_ref));
```

| Tolérance | Cas acceptés avant | Avec puissances de deux | Pire pas à 4 224 nœuds sur 24 h après modification (kg) |
|---|---:|---:|---:|
| 10⁻¹⁴ | 14/16 | 8/16 | 2,783 × 10⁻⁷ |
| 10⁻¹⁵ | 14/16 | 14/16 | 1,301 × 10⁻⁸ |
| 5 × 10⁻¹⁶ | 14/16 | 14/16 | 1,301 × 10⁻⁸ |

Modifier les échelles change aussi les résidus normalisés qui gouvernent
l’arrêt de Newton. Les résultats se dégradent au premier réglage et le
bilan par pas reste au-dessus de 10⁻⁸ kg aux deux autres. Cette variante
est donc écartée. La prochaine comparaison doit distinguer l’erreur
sur chaque débit de bord et celle du résidu de continuité local avant
d’envisager une nouvelle méthode de correction.
