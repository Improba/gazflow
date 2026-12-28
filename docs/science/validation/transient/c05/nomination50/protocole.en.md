> English translation. [Original evidence file](protocole.md) preserved verbatim.

# Transfer hot_2476 settings without modifying them

Compare all hot nominations in the archive to hot_2476 on normal flow rates at all inputs and outputs. Sort the distinct reference vectors by increasing sum of absolute differences, then by name. Keep the extreme and median ranks of this list. The [selection](selection.json) precedes pressure calculations.

Preserve the initial guess from the [reference case](../echelle40/README.md), temperatures, station, regulator, and valve settings, imposed pressures including source 11, and the 39 limit modifications. Source 11 provides balance even if another source injects more. Examine its deviation from the requested flow. Distinguish a mathematical solution from an acceptable scenario. Verify pressures, flow limits, and service at each outlet at the start. Only an acceptable solution authorizes continuation of a receivable study.

For an acceptable start, test the unchanged control of [control42](../pilotage42/README.md). The evaluation reuses previous thresholds for pressure, coverage, and final balance at 10⁻⁷ kg. Track the final inventory variation separately. Examine all end-of-step conditions. An initial overshoot is sufficient to exclude the day prior to integration. A potential replay of the diagnosis after a rejection does not lift this exclusion. Also preserve the separate verdicts on limits and published decisions.
