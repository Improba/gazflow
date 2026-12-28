# D03-26, reader rounding check

The initial reader interrupted the check with code 2 at field `scale_mwh` of series `distribution-idf`, scenario `main`, on 3 May 2026 at 16 h UTC, corresponding to 18 h in Paris. This is a control error. A possible statistical rejection carries code 1 and assumes a complete verification.

## Diagnosis of the first divergence

By re-reading only the points and targets already received from this series in the recorded forecasts, we recover these three quartiles. The local diagnosis uses the forecast entries written by the calculation. It is used to isolate the divergent operation. Independent re-reading of all hours starts from the source files.

| Window | Number of residuals | Third quartile in MWh |
| --- | ---: | ---: |
| 60 days | 1 416 | 986.8073502500001 |
| 7 days | 167 | 1 558.357636 |
| Local block from 18 h to midnight | 354 | 867.6823692500011 |

For the binary values of these three quartiles, the exact combination at weights 1/4, 1/2, 1/4 yields fraction `10931795384424685 / 8796093022208`. It falls exactly midway between two adjacent floating-point numbers.

| Operation | Value in MWh | Hexadecimal representation |
| --- | ---: | --- |
| Two successive additions performed by the initial reader, followed by division by 4 | 1 242.8012478750004 | `0x1.36b347a52ac77p+10` |
| The exact fraction converted once to floating-point | 1 242.8012478750002 | `0x1.36b347a52ac76p+10` |
| Sealed file, weighted sum of Python 3.12.3 and independent sum by `math.fsum` | 1 242.8012478750002 | `0x1.36b347a52ac76p+10` |

Rounding to the nearest value prefers the even digit in case of equality. The intermediate addition by the reader has shifted the final rounding by one unit in the last digit. Multiplication by 2 and division by 4 are exact at this scale. The [reader correction](arrondi26.patch) adds the three terms by `math.fsum` before division. The model, windows, weights, thresholds, comparisons, and recorded results remain unchanged. Each hourly numerical field is compared identically. No new tolerance is introduced.

## Separate re-reading

Keep the initial reader sealed and the first failure. The correction was prepared after opening the results. It applies exclusively to an external copy outside the freeze. The [synthetic test](../../../scripts/forecast-d03/arrondi/test_arrondi26.py) reconstructs 72 weighted quartiles based on rational calculations over twelve simulated days. The initial reader fails at 10 January 2025 to 19 h UTC in the synthetic case. The corrected reader verifies these 72 hours and rejects a single floating-point value shifted either up or down.

From the root of the frozen directory, define `HIST`, `NEW` and `PROOF` as in the [initial protocol](protocole26.en.md). Provide in `AJOUT` the absolute path of the copy containing this supplement. The directory `PROOF` already contains the predictions, scores, and the initial manifest. Use Python 3.12.3 as in the first reading.

```bash
set -eu
D=docs/testing/forecast-d03
S=scripts/forecast-d03
echo "a24585c6f7cf7ea84be9824cc67ca9e8bda72418bd45118b5602ca6caf8ed6cb  $D/freeze26.sha256" | sha256sum -c
sha256sum -c "$D/freeze26.sha256"
copie=$(mktemp -d)
patch --batch -o "$copie/audit26_arrondi.py" "$S/audit26.py" < "$AJOUT/$D/arrondi26.patch"
echo "b217341600afa4aa51324fb5ba58a62b408a3aa1cc0e33061f18eed21e49e04e  $copie/audit26_arrondi.py" | sha256sum -c
export PYTHONPATH="$copie:$PWD/$S"
python3 -B -m unittest discover -s "$AJOUT/$S/arrondi" -p test_arrondi26.py
code=0
python3 -B "$copie/audit26_arrondi.py" "$HIST" "$NEW" "$PROOF/new26.sha256" "$PROOF/run" > "$copie/rapport26-arrondi.md" || code=$?
echo "$code" > "$copie/statut"
echo "$copie"
test "$code" = 0 || test "$code" = 1
test -s "$copie/rapport26-arrondi.md"
```

Local rounding control is insufficient to validate the 72,960 forecasts. Only a complete re-reading allows interpreting the statistical verdict. Keep its code, the report, the fingerprints of both readers, and those of the files read, along with evidence from the first attempt.
