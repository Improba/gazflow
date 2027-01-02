# Pressure loss in the Princeton Superpipe

**Changing the friction formula leaves most of the pressure discrepancy
unexplained.** At all 26 operating points the difference between smooth
Colebrook-White and Hofer is smaller than the absolute discrepancy between
Colebrook-White and the laboratory gradient. This meets the
[predeclared expectation](protocol.md) in both Reynolds number groups.
It gives no reason to switch formulas for accuracy on this bench.

## Laboratory comparison

[Princeton's original profiles](https://swh.princeton.edu/~gasdyn/#superpipe_data)
cover steady air flow in a 129.36 mm pipe. We use each published mean speed,
density and viscosity to predict pressure loss per metre. The
[GazFlow core test](../../../../back/crates/gazflow-core/tests/field112.rs)
evaluates both friction laws with zero roughness. The signed error is
predicted minus measured **positive loss**. Each profile carries equal
weight within its group. The two percentage columns use the local
measured loss as denominator.

| Published Re | Profiles | Law | Bias (Pa/m) | Largest error by magnitude (Pa/m) | Mean absolute (%) | Peak absolute (%) |
|---|---:|---|---:|---:|---:|---:|
| ≤ 3 million | 16 | Colebrook-White | −0.960 | −5.866 | 0.977 | 2.423 |
| ≤ 3 million | 16 | Hofer | −0.948 | −5.869 | 0.973 | 2.417 |
| > 3 million | 10 | Colebrook-White | −72.596 | −282.390 | 3.984 | 5.456 |
| > 3 million | 10 | Hofer | −73.552 | −286.081 | 4.028 | 5.527 |

Below the split, both laws have their largest absolute error in Pa/m at
Re = 2,345,000 and their largest relative error at Re = 1,787,500. The
largest difference between laws is 0.037 Pa/m. Above the split, all peaks
occur at Re = 35,259,000. The measured loss there is 5,175.8 Pa/m.
Colebrook-White predicts 4,893.4 Pa/m and Hofer 4,889.7 Pa/m. The spread
of 3.69 Pa/m would be small compared with the missing loss if sizing a
pressure margin at that operating point. No operating limit is reported.

Varying speed by ±1% brackets the observed loss for 12 of 16 profiles
in the lower group. For both laws, the remaining four and all ten in
the higher group still predict too little loss at both perturbed speeds.
None remain above. This sensitivity range is illustrative. The
[reanalysis of the experiment](https://authors.library.caltech.edu/records/yn6nj-pkr96)
describes corrections to the velocity measurements. The original profiles
and these corrected results are different reductions. The present
comparison cannot separate residual surface roughness, input bias and
friction model error or establish coverage against measurement uncertainty.

This is laboratory evidence for a **local steady pressure gradient** at
supplied gas properties. The observations were kept out of the computational
inputs, though the same experiment supplies both. No network or transient
was run. The [search for synchronized network measurements](../data106/README.md)
remains open. Two additional leads illustrate the gap. The
[Yang leak bench](https://doi.org/10.21227/t7te-q548)
has [catalogue information](https://www.selectdataset.com/dataset/8a4fa0511a2011ad3852daa87cf27cb1/%E5%A4%A9%E7%84%B6%E6%B0%94%E7%AE%A1%E9%81%93%E6%B3%84%E6%BC%8F%E6%95%B0%E6%8D%AE)
on pipe dimensions and acquisition rate. We could not verify synchronized
boundary and response channels. The [ENDGAME record](https://zenodo.org/records/13373559)
describes a pressure sensor at the vent and high-speed imaging without
a verified pair of internal pressure and flow histories.

## Reproduce

No redistribution licence was identified for the Princeton profiles.
Keep the original files and extracts outside the repository. From its root
use Python 3.10+ and a prepared backend image with the
[CPU budget launcher](../../../testing/cpu-budget.md). Only the download
step requires network access. The 26 files total 121,108 bytes.

```bash
set -eu
d=docs/science/validation/field112
work=$(mktemp -d)
mkdir "$work/profiles"
while read -r digest file; do
  curl -fsSL --max-filesize 30000 "https://swh.princeton.edu/~gasdyn/Superpipe_data/$file" \
    -o "$work/profiles/$file"
done < "$d/files.sha256"
python3 -B "$d/prepare.py" "$work/profiles" "$work"
python3 -B scripts/cpu/budget.py --threads 1 -- sh -ec '
  export GAZFLOW_FIELD112_DIR=$(mktemp -d)
  printf "%s\n" "$1" > "$GAZFLOW_FIELD112_DIR/inputs.txt"
  cargo test --locked -p gazflow-core --test field112 -- --ignored >&2
  cat "$GAZFLOW_FIELD112_DIR/predictions.txt"
' sh "$(cat "$work/inputs.txt")" > "$work/predictions.txt"
python3 -B "$d/check.py" "$work" --details
python3 -B "$d/verify_replay.py" "$work" -v
```

The [scorer](check.py) verifies both extracted files against the frozen
fingerprints and independently recalculates all 156 predictions. All
met the relative numerical tolerance of 10⁻¹¹. This agreement checks the
implementation only. The [negative tests](verify_replay.py) reject a
corrupted source, modified inputs or observations, an incorrect speed
index, missing predictions, a nonfinite value and a wrong loss. The
original replay produced SHA-256
`494291531c6e20dbb93d1555aa752aa363d8f9730ce8ad350f361303d64dc8dc`
for `predictions.txt`. Rounding may differ across platforms.
