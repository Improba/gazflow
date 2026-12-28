# R12 · Origin from two perturbed scenarios `down`

**The two cases remain excluded from the independent qualification of R12.** Retain `constant_segment/leakG3` on hold for a transfer test if the actually executed control action is documented. For `constant_segment/startdelayC1`, the submitted model shows no C1 delay. A specific model or launch log is required to re-examine this case. [Starting point R12](../README.md) · [Scenario scope `down`](../../../h2-simnet/README.md)

## Traceable elements

| Case | General description in the ReadME | Command embedded in the perturbed model `down` | Link between command and data member |
| --- | --- | --- | --- |
| `constant_segment/leakG3` | Strong leak G3, indication `4000s`, steady state operation | Constraint 213 changed from fixed to variable, driven by block 541. This block increases from 10⁻¹⁰ to 0.001 m² at **1 s**. The final area matches the nominal fixed area. | The mechanism is identifiable in the generic schema. The timestamp and actual values applied to the case remain to be established. |
| `constant_segment/startdelayC1` | Delay in startup C1, indication `1000s`, startup phase | Ramp 241 continues to control source 239, with a start at **10 s** and identical parameters in both models. Ramp downstream 439 of subsystem 12 is also unchanged. | The ReadME describes a family of tests. The command corresponding to member `constant_segment` remains to be established. |

The [certificate](provenance.json) preserves the fingerprints of models `down` and of scripts loaded. The connections of PS2 and PS7 on either side of source 239 and those of MFS4 to the inlet of P6 lead to the same simulated variables in both models. The provided MATLAB exporter links these variables to the nominal CSV. The inventory contains seven scripts `.m` or `.asv`, with a launcher for nominal variants. The two target names are absent from these scripts, and no structured execution manifest per case has been identified. The solver parameters recorded in the SLX differ. The nominal launcher imposes `ode14x` and a step size of 0.9 s during execution, consistent with those recorded in the perturbed SLX. The actual configuration used for both members remains unknown.

The central catalog confirms for each case the noisy and clean versions in CSV and Parquet formats. It also contains another `leakG3` under `start_transient`. Both formats and both noise levels are variants to be grouped together. The identity of preparation or execution remains a hypothesis until a documented simulation identifier links them. The CRCs reported are those from the catalog, without payload verification. The archive size is verified and the global fingerprint declared by D01 is cited. The reader opens only the ReadME, authorized scripts, required models, and XML files. [H₂-SimNet repository, Senese et al., CC BY 4.0](https://doi.org/10.5281/zenodo.17871393)

## Reservation conditions

A manifest providing authors must link the exact path and fingerprint of the member to a reproducible execution. It must identify the model and solver versions, initial conditions, the actual commands applied with their temporal origin, as well as export, resampling, and noise addition. The actually perturbed period must be defined by these commands. New facts would allow reserving a transfer test on the same simulated bench, with targets locked prior to development, counting by realization, and distinct results on common and perturbed segments.

## Local replay

The reader uses Python 3.10+ and its standard library. From this directory, define `SIMNET_ZIP` with the path to the published archive.

```sh
nice -n 18 python3 -B audit.py "$SIMNET_ZIP" > provenance-rejouee.json
cmp provenance.json provenance-rejouee.json
nice -n 18 python3 -B -m unittest discover -s . -p 'test_audit.py'
```
