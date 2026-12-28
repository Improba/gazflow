# Pipe steady-state mutation test

On December 4, 2026, cargo-mutants 25.3.1 modified one operator in `PipeCell::residual`. The twelve tests of binary `elements_l4` pass on the original source. Of 35 mutations, 32 compile and all are detected by the tests. Three replace division by remainder, an operation absent from scalar trait `Real`. The mutation test verifies sensitivity to the alterations listed below.

The CI job uses an isolated checkout, Rust 1.88, and the same mutation selection. It archives the detailed report produced by cargo-mutants. [Pipe Law](../../model/02-pipe.md) · [Mutation Program](https://github.com/sourcefrog/cargo-mutants/releases/tag/v25.3.1)

| Mutation | Result |
|---|---|
| `174:24: replace / with * in PipeCell::residual` | Detected |
| `175:84: replace / with * in PipeCell::residual` | Detected |
| `175:57: replace * with + in PipeCell::residual` | Detected |
| `175:57: replace * with / in PipeCell::residual` | Detected |
| `175:33: replace * with + in PipeCell::residual` | Detected |
| `175:33: replace * with / in PipeCell::residual` | Detected |
| `176:59: replace * with + in PipeCell::residual` | Detected |
| `176:59: replace * with / in PipeCell::residual` | Detected |
| `180:13: replace / with * in PipeCell::residual` | Detected |
| `179:51: replace * with + in PipeCell::residual` | Detected |
| `179:51: replace * with / in PipeCell::residual` | Detected |
| `179:47: replace * with + in PipeCell::residual` | Detected |
| `179:47: replace * with / in PipeCell::residual` | Detected |
| `179:28: replace * with + in PipeCell::residual` | Detected |
| `179:28: replace * with / in PipeCell::residual` | Detected |
| `180:43: replace * with + in PipeCell::residual` | Detected |
| `180:43: replace * with / in PipeCell::residual` | Detected |
| `180:51: replace * with + in PipeCell::residual` | Detected |
| `180:51: replace * with / in PipeCell::residual` | Detected |
| `182:86: replace - with + in PipeCell::residual` | Detected |
| `182:86: replace - with / in PipeCell::residual` | Detected |
| `182:58: replace - with + in PipeCell::residual` | Detected |
| `182:58: replace - with / in PipeCell::residual` | Detected |
| `182:40: replace * with + in PipeCell::residual` | Detected |
| `182:40: replace * with / in PipeCell::residual` | Detected |
| `182:32: replace - with + in PipeCell::residual` | Detected |
| `182:32: replace - with / in PipeCell::residual` | Detected |
| `182:50: replace + with - in PipeCell::residual` | Detected |
| `182:50: replace + with * in PipeCell::residual` | Detected |
| `182:71: replace * with + in PipeCell::residual` | Detected |
| `182:71: replace * with / in PipeCell::residual` | Detected |
| `183:12: delete ! in PipeCell::residual` | Detected |
| `174:24: replace / with % in PipeCell::residual` | Does not compile |
| `175:84: replace / with % in PipeCell::residual` | Does not compile |
| `180:13: replace / with % in PipeCell::residual` | Does not compile |
