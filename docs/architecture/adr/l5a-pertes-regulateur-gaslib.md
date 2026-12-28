# L5a. Fixed losses in GasLib regulators

The `pressureLossIn` and `pressureLossOut` fields represent losses at the terminals of an active regulator. Figure 13 also shows flow bounds and a representation based on diameter and drag coefficient, without tying fixed losses to a nominal flow rate. Bypass and closure remain separate commands. [Schmidt et al., §2.2.1, Figure 13 and following paragraph](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=11)

Since work package A1, import has preserved the fixed-loss law for in-service regulators. The engine initially used the same signed regularization as for a fixed-loss resistor. Since work package 1B of the SIMONE parity plan (December 2026), the fixed loss of an in-service regulator has been constant on the positive-flow branch. The nonreturn law makes the sign unnecessary, and complementarity closes the regulator when the available differential falls below the total loss. No physical reference flow is required. [Element reference](../../science/model/03-elements.md#regulator-in-service)

A study can select the L5a quadratic law by declaring a point `(ṁ_ref > 0, Δp_ref ≥ 0)`. The engine then computes `K = Δp_ref / ṁ_ref²` in Pa/(kg/s)² and `Δp_ouvert(ṁ) = K·max(ṁ,0)²`. The point retains the reference flow value and source. If the two terminals have distinct references, the engine computes each coefficient at its own point and adds the coefficients.

A reference can come from a measurement point or a declared benchmark. If the source provides a normal volumetric flow rate, document its volume basis and normal density before conversion to kg/s. `flowMax`, a nominated flow and the current Newton iterate's flow may serve as references only if the source explicitly links the loss to that flow.
