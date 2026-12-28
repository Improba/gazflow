# Acceptance test B09 for transient chronology

On the **Transient Study** page, select a network and a node with imposed pressure. The option **Date of Gas Day** requires the date, local start time, and IANA time zone. The end is defined by the same local time the next day. When a time is repeated, select its UTC offset. A missing time must be corrected. The form transmits the physical duration and the elapsed seconds.

The **Maneuver Chronology Editor** allows programming the opening or closing of a component, a regulation setpoint, or an effective Cv value according to the structure. A conditional trigger monitors an absolute node pressure or a signed mass flow rate at the inlet of a structure. It has a crossing sense, a temporal tolerance, and, if needed, a rearm and an action delay. Station stop and diversion commands are available for conditional triggers. To isolate a pipe while preserving its linepack, use a separate component.

Profiles accept linear steps or ramps on absolute pressure or signed mass flow rate. The first point fixes the initial value. The prescribed mass is the integral of the profile over physical time, in kg. Injection recipes define molar fractions and remain active until the next recipe on the same source. Without an advanced model, they select the GERG-2008 quality with a methane reference composition and combustion and metering base data at 15 °C.

## Archived origin

`calendar_origin` transmits the declared origin UTC and source. The server records them under `start_utc` and `source` in the folder `gazflow-study/v1` and returns them in the resulting JSON when the call provides them. They remain outside the normalized request and the computational fingerprint. During a ZIP replay, the resulting JSON reuses the scenario origin, including the one automatically set at publication.

## Configure the model without JSON

In **Advanced Options → Physical and numerical parameters**, select **Pure methane (G20)**, **Ideal gas**, and **Nikuradse** for the academic benchmark on a 1,600 m pipe. Enter 320 K, a specific heat capacity cp of 1,750 J/(kg·K), and a specific gas constant R of 500 J/(kg·K). Choose **TR-BDF2** and **Fixed step size**. For the first level of the benchmark, enter 64 cells or a maximum length of 25 m, then a minimum step size of 0.0625 s and a maximum step size of 0.125 s. The next two refinements follow the pairs 128 cells and 0.0625 s, then 256 cells and 0.03125 s. Set the minimum step size to half of the maximum for each case. The maximum step ratio in this benchmark is 2.

**Apply parameters** updates the JSON used in the calculation while preserving other options. **Cancel pending settings** restores the currently active values. When the length field is empty, the mesh selection is left to the solver. The number of cells appears on a mesh for a single pipe. For a specialized composition or an already registered gas recipe, the JSON remains accessible. Available results and the calculation stamp allow verification of the actually used values.

Launch `node scripts/test-study-parameters-browser.cjs` on a disposable installation to control the application, cancellation, rejection of an inconsistent step, and reception of values by the solver. Use `GAZFLOW_STUDY_PARAMS_TOKEN` in protected mode with either Editor or Administrator role. Form merging and validation tests are launched with `npm test -- src/utils/transientStudyParameters.spec.ts` within the front-end container.

## Verification

Start a front-end and an API v2 recipe with a disposable database, then use the command below.

```bash
GAZFLOW_FRONT_URL=http://127.0.0.1:9000 \
  GAZFLOW_API_URL=http://127.0.0.1:3001/api/v2 \
  PLAYWRIGHT_MODULE=/chemin/vers/playwright \
  node scripts/test-b09-browser.cjs
```

The synthetic reference case includes an inlet pipe and a short isolated storage branch connected in parallel via a valve. A constant withdrawal rate of 5 kg/s prescribes 414,000 kg during the 23-hour day and 450,000 kg during the 25-hour day. The test verifies the missing time in spring, the two occurrences of 02:30 in autumn, the duration, and the transmitted commands. The upstream pressure drops from 50 to 49 bar absolute within 400 s. A crossing of 49.5 bar absolute is expected at 200 s, followed by closure after a declared delay of 50 s. This reference case checks the interface and scenario transmission. The independent numerical check of unresolved time steps is addressed in B04.
