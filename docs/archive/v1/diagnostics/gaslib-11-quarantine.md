# Quarantaine : `test_gaslib_11_vs_reference_solution`

> Archive du noyau 0.2.x. Les comportements et résultats décrits correspondent à cette version.

**Statut** : test ignoré (`#[ignore]`) depuis juillet 2026. À ne pas réactiver sans résoudre les causes ci-dessous.

## Symptôme

`test_gaslib_11_vs_reference_solution` échoue à ~8 % d'erreur relative de pression (`worst_node=exit02`) contre la référence `docs/testing/references/GasLib-11.reference.internal.csv`.

## Diagnostic (vérifié, pas hypothèse)

L'échec **n'est pas un bug du modèle**. Quatre causes convergentes, toutes confirmées par expérimentation :

### 0. Pas de fichier `.sol` dans le ZIP ZIB

L'archive officielle GasLib-11 (`GasLib-11-v1-20211130.zip`) ne contient **aucun** fichier `.sol` (solution de référence Pfetsch et al.). Le script `fetch_gaslib.sh` crée un alias `GasLib-11.sol` uniquement si un `.sol` versionné est présent après extraction. Validation pro = formule analytique P² + invariants internes (bilan masse PDE, linepack↔capacitance) ; pas d'oracle externe pour GasLib-11.

### 1. Problème sous-déterminé

`dat/GasLib-11.scn` ne fixe **aucune pression d'entry** (uniquement des débits). Sans pression imposée, le niveau de pression du réseau est indéterminé : il existe une famille de solutions valides paramétrée par le nœud « slack » qu'on ancre. Le solveur ancre un nœud au débit max à 70 bar (`back/crates/gazflow-legacy/src/solver/newton.rs`, picker d'ancrage introduit en `93fd558`).

- ancien picker : ancre `exit01` → la référence flotte (`entry01/03 = 64,81 bar`, `entry02 = 70 bar`).
- picker actuel : ancre `entry01` (amont du compresseur CS01) → pousse `N01/N03` à 75,6 bar → force `entry02` à 75,6 bar.

**Les deux sont des solutions valides** d'un problème sous-déterminé. Ni l'une ni l'autre n'est « la » réponse.

### 2. Référence auto-générée invalide

`GasLib-11.reference.internal.csv` est produite par `back/crates/gazflow-legacy/src/bin/generate_gaslib11_reference.rs` (le solveur lui-même), **pas** par un oracle externe. Elle **viole les `pressureMax` natifs du `.net`** :

| Nœud | pression résolue (référence) | `pressureMax` `.net` |
|------|---|---|
| `N05` (sortie compresseur CS02) | 75,59 | **70** |
| `exit02` | 75,59 | **60** |
| `exit03` | 75,59 | **60** |
| `entry02` (sortie solveur actuel) | 75,6 | **70** |

Elle a été générée par un solveur qui **n'appliquait pas les `pressureMax` natifs**. Ce n'est donc pas un oracle de validation crédible.

### 3. Le compresseur fonctionne

Le ratio compresseur 1,08 est bien appliqué : `N05 = N04 × 1,08` (81,64 bar en sortie du solveur actuel, 75,59 dans la référence). Le modèle compresseur MVP n'est **pas** en cause.

## Tentative de fix physique (prototypée, non conservée)

Imposer les `pressureMax` natifs `.net` + plafonner le ratio compresseur par le `pressureMax` aval (modèle « validation of nominations » : ratio = variable de décision bornée). Résultat :

- 582 nominal : **inchangé** (2,045227 m³/s). Neutre.
- 582 entry-anchor : **inchangé** (23,4957 m³/s). Neutre.
- GasLib-11 : le solveur ne converge plus avec les bornes imposées par le prototype.

Le fichier de référence donne environ 75,6 bar à `exit02` et `exit03` pour une borne maximale de 60 bar. Cet écart invalide la référence pour ce test. La non-convergence du prototype laisse la faisabilité sous bornes strictes indéterminée.

Conclusion : imposer les bornes natives par défaut casserait les baselines sans apport (la référence est invalide de toute façon). Le machinery a été reverté.

## Conditions de réactivation

Ne réactiver ce test qu'après l'une de ces deux voies :

1. **Oracle officiel ZIB** : récupérer le vrai fichier `.sol` GasLib-11 (Pfetsch et al., ZIB-Report 12-41) — la solution reconnue — et valider contre lui, avec un ancrage physique des entries (pressions fixées au régime transport).
2. **Ancrage physique et réseau faisable**. Fixer la convention d'ancrage aux entrées (`GAZFLOW_ENTRY_TRANSPORT_ANCHOR`) et retenir un cas dont la faisabilité sous bornes strictes a été établie indépendamment.

## Lancer le test malgré la quarantaine

```bash
docker compose run --rm back cargo test -p gazflow-legacy --lib test_gaslib_11_vs_reference_solution -- --ignored
```

## Mise à jour novembre 2026 (GazFlow 0.2.0)

- La loi de perte de charge était sous-estimée d'un facteur 2 000 à 4 000 (débit normal combiné à la densité en ligne, voir `docs/science/equations.md` §1.2b). Les pressions de la référence interne et des diagnostics ci-dessus (75,6 bar, « compresseur qui porte tout ») venaient de ce défaut autant que du problème sous-déterminé ; elles ne sont plus représentatives.
- Le problème reste sous-déterminé sans pression imposée. `POST /api/nova/validate` accepte désormais `pressure_reference` (une entrée tenue à une pression déclarée, débit calculé). Avec `entry02` à 60 bar et l'alimentation qui suit la demande, GasLib-11 nominal est faisable sous bornes strictes (sorties 49,8 / 52,8 / 54,4 bar) ; à demande ×1,5 les trois sorties passent sous 40 bar (test `gaslib11_pressure_reference_balances_and_moves_pressures`).
- Le test de référence reste en quarantaine : la référence CSV doit être régénérée avec une condition de pression déclarée avant toute réactivation.

## Contexte projet

La faisabilité de `nomination_mild_618` sur GasLib-582 reste indéterminée avec la loi de conduite corrigée. Le point obtenu avec Pyomo utilisait une loi antérieure. Le lot L9 prévoit de réévaluer cette nomination. Voir [l'audit, constat A-C9](../../../science/audit-2026-12.md) et [l'historique du diagnostic](gaslib-582-compressor-diagnosis.md).
