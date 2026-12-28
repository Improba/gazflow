# Re-read an R23 hydrate profile

The [example profile](../science/validation/hydrates-e08/profil.json) covers the 20 km of the oriented pipe from `pipe` to 15 January 2026 at 12 h UTC. The local opening controls the report fields and ensures each pipe is covered by at most 1 000 cumulative segments. It restores the stated states and origins declared in the file. [Diagnostic assumptions](../science/model/hydrates-e08.md)

1. In **Folders → Study Archives**, attach `profil.json` to **Read a GazFlow JSON file**. The title **Free Water and Hydrates · R23** receives focus.
2. Identify a segment where hydrates are possible, four undetermined cases, and one above the threshold. At 4,000 m, condensation is possible and the hydrate verdict is undetermined. Between 17,000 and 20,000 m, both measurements are unavailable.
3. Select **Undetermined Hydrates** in **Hydrate Status**. Retrieve the four declared patterns. Open **Declared Origin**, then download the original file.
4. Repeat at 390 pixels wide and reach the keyboard filter. In a JSON copy, advance the second bound `from_m` by one meter. Open this copy and verify that the panel yields to an inconsistency message.

```bash
docker compose run --rm --no-deps front npm test -- src/utils/hydratesProfile.spec.ts
GAZFLOW_FRONT_URL=http://127.0.0.1:9000 node scripts/test-hydrates-e08-browser.cjs
```

Launch the scenario in the Playwright acceptance environment with Chromium and the already running application. `PLAYWRIGHT_MODULE` provides the Playwright module path. On a protected instance, supply the acceptance token via `GAZFLOW_HYDRATES_TOKEN`. If necessary, `GAZFLOW_HYDRATES_PROFILE` provides the path to the example file. The scenario also verifies pagination, pipe filtering, absence of report submission to the API, and the integrity of downloaded bytes.
