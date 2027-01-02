# AGENTS.md - GazFlow

This file defines contribution rules for agents/assistants only. Detailed execution procedures (setup, scripts, tests) are in the READMEs.

## Sources of truth

- Public introduction and first study: `README.md`
- Documentation index: `docs/README.md`
- Setup, current UI and day/peak demo: `docs/quickstart.md`
- Worked examples: `docs/examples/`
- Benchmark history and comparison coverage: `docs/performance.md` and `docs/comparison.md`
- Web deployment, desktop application, thread limit: `deployment/README.md`
- Test execution: `docs/testing/README.md`
- Operational test corpus (P6–P13): `docs/testing/corpus/README.md`
- Science index: `docs/science/README.md`
- Scientific validation protocol and thresholds: `docs/science/validation/README.md`
- Validation profiles: `scripts/validation.sh`
- Engine implementation and acceptance gates: `docs/plans/plan-noyau-v2.md` and `docs/plans/plan-noyau-v2-lots.md`
- Core units, options and provenance: `docs/science/model/00-conventions.md`
- Validation matrix: `docs/science/validation/README.md`
- Local unversioned plans/drafts: `docs/temp/` (ignored by git, never commit its content)
- Physical model / equations: `docs/science/README.md` and `docs/science/model/`

## Contribution rules

**Documentation language**. All project documentation must be written and maintained in English. This includes the public README, guides, architecture notes, scientific documentation, validation reports, plans, generated documentation and API descriptions. Preserve executable examples, machine-readable data, identifiers and sealed historical source artifacts in their original form.

1. **Docker required**: do not run `cargo`/`npm`/`npx` on the host.
2. **Before modifying**: read the affected files and the corresponding phase of the plan.
3. **After modifying**: run at least the targeted tests for the modified scope.
4. **If physical logic is modified**: update the scientific documentation (`docs/science/model/`, `docs/science/validation/README.md` if thresholds change, `docs/science/limitations.md` if scope or limits change) and related tests. If a default changes (for example `model_options.pipe_storage`, `thermal_relaxation` by default), also check `README.md`, `docs/fonctionnalites.md` and `docs/architecture/api-v2.md`.
5. **If plan tasks are impacted**: update the status in `docs/plans/plan-noyau-v2-lots.md`.
6. **Never version GasLib data** in `back/dat/`.
7. **Temporary plan files**: use `docs/temp/` (ignored by git; create it if absent).
8. **If the study UI or demo path changes**: update `README.md` (First study), `docs/quickstart.md`, `docs/personas/ingenieur-reseau.md` §8, and `docs/science/limitations.md` §2.2.

### Scientific corrections and generality

Every correction discovered on a particular network must be formulated
as a general property and validated on other independent networks before
it can be considered established. Keep the triggering case as a regression.
State the physical assumptions, the expected invariant, prediction or
error bound, the independent cases and the acceptance criteria before
running the transfer tests. Renaming, reorienting or retuning the original
case alone does not count as independent validation. Record failures and
unavailable comparisons. If transfer is unverified, label the correction
experimental or limited to its demonstrated scope. Follow the
[validation protocol](docs/science/validation/README.md#generalizing-a-correction).

### Engineering relevance of scientific work

Before a solver campaign, at each major result and before promoting a
change, step back and identify the physical quantity and the decision
that could change. Report discrepancies in engineering units against the
operating scale, the actual excursion, duration or accumulated transfer,
and available measurement and input uncertainties. Explain where each
limit comes from. Distinguish mathematical invariants and regression
sentinels from operational acceptance criteria. If no operating margin
or uncertainty is known, say so explicitly.

Do not optimize the last digits or add special cases solely to make
a diagnostic pass. Check whether a small defect can accumulate, change
a switch, compromise conservation or indicate instability. If no
material effect is demonstrated, retain useful diagnostics, document
the scope and prioritize larger sources of error. Weigh accuracy against
runtime, complexity and robustness. Do not silently relax frozen criteria.
See the [review example](docs/science/validation/impact98.md).

### Automated checks

Keep GitHub Actions to one core job with a five-minute maximum. Run full tests,
benchmarks, desktop builds and extended validation locally. See
`docs/testing/README.md` for the local commands.

### Docker checks for the Cargo workspace

From the repository root, `docker compose run --rm --no-deps back cargo test --workspace` and `docker compose run --rm --no-deps back cargo clippy --workspace -- -D warnings` check the four crates (`gazflow-core`, `gazflow-io`, `gazflow-study`, `gazflow-server`). Repeat tests with `--features nlp-ipopt` for the optional native solver. Use `scripts/validation.sh` for the validation cases and `scripts/bench-ci.sh bench-results` for Criterion. Use `scripts/fetch-import-corpus.sh` to fetch and verify the six GasLib import fixtures before the workspace tests. Use `scripts/fetch_test_corpus.sh` for the external scientific corpus.

## Minimal technical conventions

### Backend Rust

- `anyhow` for application errors; `thiserror` for library errors.
- Doc-comments for public modules/functions.
- Unit tests in modules (`#[cfg(test)]`) when applicable.
- Do not block Tokio for CPU-bound work (use `spawn_blocking`).

### Frontend Vue/TypeScript

- Strict TypeScript.
- Composition API only.
- Unit tests via `vitest`.

## Anti-redundancy principle

Keep the public README focused on the product, installation and the first study. Put detailed walkthroughs in the guides, benchmark history in the performance report and use case counts in the comparison. Link to the authoritative evidence and run `python3 -B scripts/check_science.py` after documentation changes. Keep this file limited to contribution instructions.

## Cursor Cloud specific instructions

### Docker-in-Docker

The Cloud Agent VM does not ship Docker pre-installed. The VM snapshot installs Docker CE, `fuse-overlayfs`, and configures `iptables-legacy` for DinD compatibility. After the snapshot boots, the Docker daemon must be started before any `docker compose` command:

```bash
sudo dockerd &>/tmp/dockerd.log &
sleep 3
```

### Starting development services

See [Installation and verification](README.md#installation-and-verification) and `docs/quickstart.md`. Summary:

1. **GasLib data** (one-time): `./scripts/fetch_gaslib.sh GasLib-11` — downloads XML topology into `back/dat/`.
2. **Services**: `sudo docker compose up -d --build` (backend on `:3001`, frontend on `:9000`).
3. First start compiles Rust deps (~60-90s); subsequent starts use cached volumes (`back-target`, `cargo-registry`).

Use `sudo` for all `docker` / `docker compose` commands (the `ubuntu` user is in the `docker` group but the shell session may not reflect it without re-login).

### Running tests

- Backend: `sudo docker compose exec back cargo test`
- Frontend: `sudo docker compose exec front npm test`
- Run `./scripts/ci.sh` for the backend and frontend CI checks, including both IPOPT configurations and the generated API types.
- See `docs/testing/README.md` for targeted tests and validation packs.

### Key gotchas

- The frontend container runs `npm install` on startup (CMD in Dockerfile). If `node_modules` volume is stale after dependency changes, remove it: `sudo docker volume rm workspace_front-node-modules` then restart.
- `cargo watch` hot-reloads the backend on file changes; no manual restart needed.
- The `back/dat/` directory is `.gitignored` — always re-run `fetch_gaslib.sh` on a fresh clone.
- After changing `docker/Dockerfile.back` (Ipopt, CMD features), rebuild the image: `docker compose build back`. Volume mounts do not pick up apt packages.
- Compose sets `OMP_NUM_THREADS=1` on `back` (IPOPT reproducibility). Keep it for `cargo test --features nlp-ipopt`.
- The desktop shell (`desktop/`) has its own Cargo workspace and toolchain. Build it with `deployment/desktop/build-linux.sh`. Tauri code must not enter `back/`, whose `Cargo.lock` identifies the solver in archives.
- `front/src/services/desktop.ts` is the only access to Tauri. Shared pages branch on `isDesktop`.
- `./docs` is mounted at `/app/docs` for the Cargo workspace and `/docs` for the frontend (`include_str` / `npm run generate:api-v2`, which reads `docs/contracts/openapi-v2.yaml`). Do not drop that volume.
