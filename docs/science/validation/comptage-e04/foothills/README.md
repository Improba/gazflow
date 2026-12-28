# R19 · Volume, calorific power, and energy over sixteen gas days

**A better cumulative sum may hide a date error.** Over the sixteen days of the Foothills report, the reconstruction [E04](../../../../testing/comptage-e04.md) exceeds the published total of 120.47 GJ. After circularly shifting the higher calorific powers (PCS), this discrepancy drops to 54.32 GJ. The daily check then detects fifteen inconsistencies. Both cumulative sums remain compatible with assumed rounding.

## Comparison

The [calculation report](comparaison.json) retains the four scenarios. The published volume of 65,404,200 m³ and the published energy of 2,571,867 GJ correspond to the sum of the sixteen lines. The [reader](foothills.py) sends only the volumes and PCS to E04. It reserves the displayed energy for comparison, without deriving the PCS from it.

| Scenario | Energy coverage days | Energy E04 (GJ) | Absolute daily mean deviation (GJ) | Days incompatible with rounding |
|---|---:|---:|---:|---:|
| Same date | 16 | 2 571 987.47 | 9.404 | 0 out of 16 |
| PCS shifted by one day, the 16th PCS assigned to the 1st | 16 | 2 571 921.32 | 435.493 | 15 out of 16 |
| PCS from the 15th removed | 15 | Total unavailable | 8.548 | 0 out of 15 |
| PCS from the 14th carried forward to the 15th | 16 | 2 574 851.66 | 188.416 | 0 out of 15 and one day without bound |

The absolute maximum deviation reaches 22.25 GJ at the published dates, then 2,912.944 GJ after shifting. On day 11, the successive PCS values are identical to the displayed precision. The three disturbances are artificial. They do not describe any error observed by the operator.

Without the PCS from day 15, the sixteen volumes remain available, the subtotal amounts to 2,411,136.22 GJ, and the average PCS only considers the fifteen paired volumes. Carrying forward the previous day increases energy by 2,864.19 GJ compared to the published dates. The substitution has its source and its rationale. Due to an indefensible bound on PCS variation, the bounds of the total become unknown. The rounding of day 14 does not bound the representativeness deficiency of day 15.

## Data and assumptions

* [TC Energy, operator presentation TC eConnects, pages 30 and 31](https://www.tccustomerexpress.com/docs/ab_nominations/TC%20eConnects%20Operator%20Presentation.pdf#page=30). Page 31 presents an example of a daily report for a point in the zone 9 of Foothills in Saskatchewan, from April 1 to April 16, 2024. Page 30 specifies the unit of calorific power for common days. A line represents one gas day. Volumes in thousands of m³ are assumed already referenced. The PCS in MJ/m³ is divided by 3.6 to obtain kWh/m³. One kWh equals 0.0036 GJ.
* The [Foothills conventions, §1.12, 1.19, 1.21 and 1.43](https://www.tccustomerexpress.com/docs/fh_regulatory_tariff/General-Terms-and-Conditions-Effective-January-1-2015.pdf#page=5) justify the assumptions of dry gas, PCS, volume at 15 °C and 101 325 Pa absolute, combustion at standard temperature interpreted as 15 °C. The day starts at 09 h Central Time, interpreted with `America/Chicago`, thus 14 h UTC within this window. These assumptions are not all explicitly stated in the capture. A common offset among the three columns would remain invisible.
* It is assumed that each display is rounded to the nearest value. The half-widths amount to 50 m³, 0.005 MJ/m³, and 0.5 GJ. A day is inconsistent if the bounds of the [volume × PCS product](../../../model/comptage-energie-e04.md) and those of the published energy do not overlap. Tests recalculate the product directly in thousands of m³ and MJ/m³, thus in GJ, to an accuracy of 0.00001 GJ. These ranges represent the display resolution. They do not estimate any instrumental uncertainty.

The public report is external to the GazFlow calculation. Energy may originate from the same devices or from the same upstream calculation as volume and PCS. The presentation neither certifies the field origin of the figures nor the method of daily aggregation. Inputs adopt the `measured` category from the report with the cautious flag `suspect`. This verification focuses on the consistency of the published count. Pressure, temperature, and compressibility corrections, quality transport to the delivery point, and billing remain unverified.

## Reproduction

Starting from the root, with Python 3.10 or later, the timezone base and `pdfimages` from Poppler. The PDF remains outside the repository. The reader verifies its fingerprint and then reads the figures on page 31 by exactly comparing pixels to the ten digits present in the dates. It compares the result to the fingerprint of an independent visual transcription, one line per day in format `JJ,PCS,volume,énergie`, with decimal points respectively two, one, and zero decimals, without header, line ending LF. Any change to the PDF or deviation in transcription interrupts the replay. Without `E04_PDF`, the three autonomous checks remain executable.

```sh
set -eu
D=docs/science/validation/comptage-e04/foothills
W=$(mktemp -d)
export E04_PDF="$W/tc.pdf"
curl -fsSL 'https://www.tccustomerexpress.com/docs/ab_nominations/TC%20eConnects%20Operator%20Presentation.pdf' -o "$E04_PDF"
nice -n 18 python3 -B "$D/foothills.py" "$E04_PDF" > "$W/rejeu.json"
cmp "$D/comparaison.json" "$W/rejeu.json"
nice -n 18 python3 -B -m unittest discover -s "$D" -v
```
