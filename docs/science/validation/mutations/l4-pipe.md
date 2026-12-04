# Test de mutation de la conduite stationnaire

Le 4 décembre 2026, cargo-mutants 25.3.1 a modifié un opérateur à la fois dans `PipeCell::residual`. Les douze tests du binaire `elements_l4` passent sur la source originale. Sur 35 mutations, 32 compilent et les tests les détectent toutes. Trois remplacent la division par le reste, une opération absente du trait scalaire `Real`. Le test de mutation vérifie la sensibilité aux altérations énumérées ci-dessous.

Le job CI utilise un checkout isolé, Rust 1.88 et la même sélection de mutations. Il archive le rapport détaillé produit par cargo-mutants. [Loi de conduite](../../model/02-pipe.md) · [Programme de mutation](https://github.com/sourcefrog/cargo-mutants/releases/tag/v25.3.1)

| Mutation | Résultat |
|---|---|
| `174:24: replace / with * in PipeCell::residual` | Détectée |
| `175:84: replace / with * in PipeCell::residual` | Détectée |
| `175:57: replace * with + in PipeCell::residual` | Détectée |
| `175:57: replace * with / in PipeCell::residual` | Détectée |
| `175:33: replace * with + in PipeCell::residual` | Détectée |
| `175:33: replace * with / in PipeCell::residual` | Détectée |
| `176:59: replace * with + in PipeCell::residual` | Détectée |
| `176:59: replace * with / in PipeCell::residual` | Détectée |
| `180:13: replace / with * in PipeCell::residual` | Détectée |
| `179:51: replace * with + in PipeCell::residual` | Détectée |
| `179:51: replace * with / in PipeCell::residual` | Détectée |
| `179:47: replace * with + in PipeCell::residual` | Détectée |
| `179:47: replace * with / in PipeCell::residual` | Détectée |
| `179:28: replace * with + in PipeCell::residual` | Détectée |
| `179:28: replace * with / in PipeCell::residual` | Détectée |
| `180:43: replace * with + in PipeCell::residual` | Détectée |
| `180:43: replace * with / in PipeCell::residual` | Détectée |
| `180:51: replace * with + in PipeCell::residual` | Détectée |
| `180:51: replace * with / in PipeCell::residual` | Détectée |
| `182:86: replace - with + in PipeCell::residual` | Détectée |
| `182:86: replace - with / in PipeCell::residual` | Détectée |
| `182:58: replace - with + in PipeCell::residual` | Détectée |
| `182:58: replace - with / in PipeCell::residual` | Détectée |
| `182:40: replace * with + in PipeCell::residual` | Détectée |
| `182:40: replace * with / in PipeCell::residual` | Détectée |
| `182:32: replace - with + in PipeCell::residual` | Détectée |
| `182:32: replace - with / in PipeCell::residual` | Détectée |
| `182:50: replace + with - in PipeCell::residual` | Détectée |
| `182:50: replace + with * in PipeCell::residual` | Détectée |
| `182:71: replace * with + in PipeCell::residual` | Détectée |
| `182:71: replace * with / in PipeCell::residual` | Détectée |
| `183:12: delete ! in PipeCell::residual` | Détectée |
| `174:24: replace / with % in PipeCell::residual` | Ne compile pas |
| `175:84: replace / with % in PipeCell::residual` | Ne compile pas |
| `180:13: replace / with % in PipeCell::residual` | Ne compile pas |
