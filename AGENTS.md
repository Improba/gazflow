# GazFlow contribution rules

## Workflow

- All project documentation must be written and maintained in English. Preserve code, identifiers, data, executable examples and sealed historical sources.
- Before editing, read the affected files and the relevant [implementation plan](docs/plans/plan-noyau-v2.md). Keep [work package status](docs/plans/plan-noyau-v2-lots.md) current.
- Run Cargo, npm and npx only in Docker. See [development setup](docs/architecture/overview.md#development-workflow) and [Cursor Cloud](docs/architecture/overview.md#cursor-cloud).
- Run at least the [targeted checks](docs/testing/README.md) locally. Keep GitHub Actions to one core job capped at five minutes. Run full suites, benchmarks, desktop builds and extended validation locally. Respect the [CPU budget](docs/testing/cpu-budget.md).
- Never commit GasLib data in `back/dat/` or local drafts in `docs/temp/`.

## Scientific corrections and generality

Every correction discovered on one network must be stated as a general property and validated on other independent networks before it is considered established.

- Keep the triggering case as a regression. Before transfer tests, record assumptions, the predicted result or bound, independent cases and acceptance criteria.
- Cover the affected operating regimes. Renaming, reorienting or retuning one network alone cannot establish transfer.
- Preserve failures, unavailable comparisons and frozen criteria. Label unverified corrections experimental. Follow the [validation protocol](docs/science/validation/README.md#generalizing-a-correction).

## Engineering relevance of scientific work

At planning, after major results and before adoption, ask which engineering decision could change.

- Report errors in physical units against actual excursions, duration, operating margins and available uncertainty. State what is unknown and justify thresholds.
- Separate regression checks from operating limits. Investigate accumulation, switching, conservation and stability before dismissing small errors.
- Weigh benefit against runtime, complexity and robustness. Avoid special cases or extra precision solely to pass a diagnostic. See the [worked review](docs/science/validation/impact98.md).

## Documentation

- Keep the [public README](README.md) focused on the product, installation and first study. Link to the [guides](docs/README.md), [performance](docs/performance.md) and [comparison](docs/comparison.md) for details.
- For physical changes, update the [model](docs/science/README.md) and tests, plus the [validation matrix](docs/science/validation/README.md) for threshold changes and [limitations](docs/science/limitations.md) for scope changes.
- For changed defaults, also check the README, [features](docs/fonctionnalites.md) and [API](docs/architecture/api-v2.md).
- For study UI or demo changes, update the [first study](README.md#first-study), [quickstart](docs/quickstart.md), [engineer workflow](docs/personas/ingenieur-reseau.md#8-study-workflow-in-v2) and [result limitations](docs/science/limitations.md#computation-data-and-results).
- Run `python3 -B scripts/check_science.py` after documentation changes.

## Code conventions

- Rust uses `anyhow` for application errors and `thiserror` for library errors. Document public APIs, use module tests where appropriate and move CPU work off Tokio with `spawn_blocking`.
- Use strict TypeScript, Vue Composition API and Vitest. Keep Tauri outside `back/` and access it only through [the desktop service](front/src/services/desktop.ts).
