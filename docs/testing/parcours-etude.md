# Workflow traversal on a network.

The [startup](../quickstart.md) indicates the operations expected for each question. This acceptance test verifies the transitions between screens and the result reading. It neither validates the physical fidelity of the model nor its operational use.

## Local benchmark

Use a disposable local instance with a new database, the compiled server with IPOPT, the GasLib-11 and GasLib-40 networks, and installed nominations. Keep the API and application from the same origin with a local proxy. Install Chromium in the Playwright acceptance environment. Do not use an operational database.

```bash
GAZFLOW_FRONT_URL=http://127.0.0.1:9000 node scripts/test-parcours-browser.cjs
```

The script accepts the Playwright module path in `PLAYWRIGHT_MODULE` and an optional directory for capture files in `GAZFLOW_UX_CAPTURES`. Network files remain outside the repository.

1. Load the daily nomination in G20, verify the sent demand, and check the presence of the replay and margin at outputs. Moving to the peak must indicate that the displayed result refers to the previous demand.
2. Filter the archives and then open this same execution. Select **Simulate a Day** under the verdict and verify that the transient study opens on GasLib-11. The calculation link takes precedence over the working network. A missing network link must explain the issue and block submission.
3. Validate the guided input of the capacity. A negative entry must prevent submission and export. A demand configuration at 110% and 60 bar absolute must maintain a factor of 1.1 and a pressure of 6,000,000 Pa.
4. Select the 40 from the unavailability list. Retrieve its identifier in the transient, the plan, and the welcome screen. The parameters of the first calculation remain distinct to that specific run.
5. Check the keyboard menu and content width on windows of 390, 1 280, and 1 440 pixels. Upon transitioning from 1 280 to 390 pixels, the content must immediately utilize the full width, including during menu collapse. Then check the closed menu, its keyboard opening, and access to the folder from the header.

Complete with [rejection after re-opening an archive](../science/validation/transient/e06/README.md), acceptance tests for [reading and validation](access-and-restore-d06.md), [plan comparison](transport-plan-c10.md), and [replay on an estimated state](transport-plan-d08.md). A usability review requires a person to locate their colleague's calculation, identify the limiting output, and note the displayed time on the map without reading the JSON report. Record what they are able to do independently and the ambiguities encountered.
