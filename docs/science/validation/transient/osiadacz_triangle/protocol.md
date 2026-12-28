# Osiadacz triangle, exploratory graphical comparison

The stopping protocol was triggered before simulation on revision `c13a0a3`. The only input to the calculation is [reference-input.json](reference-input.json). See [the data sheet](README.md) and [Pambour et al., §4.1](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf#page=12). The program reads no graphical values and adjusts no parameters. The case retains its status as partial V4.

## Fixed choices

- Main case: Papay direct, Colebrook-White, efficiency 1, one cell per pipe and a time step of 180 s. The gas is homogeneous at 278 K with a constant viscosity of 10⁻⁵ Pa·s. The GazFlow equations preserve linepack storage, without local inertia or convection in the momentum equation.
- The composition, the pseudo-critical constants, and the standard density are not published in the case sheet. The relative density of 0.6 is interpreted as the ideal ratio of molar masses, with 28.96546 g/mol for air according to `gas/calorific.rs`. The EOS receives this molar mass and the test parameters of `gazflow-core/tests/gas_validation.rs`, namely 4.6 MPa, 190 K, and 2 200 J/(kg·K) for the ideal specific heat capacity. These constants are assumptions. The auxiliary composition of the API, pure methane, does not participate in Papay with fixed molar mass nor in the imposed viscosity. The EOS also calculates the density at 101 325 Pa and 273.15 K. The friction model and efficiency are not known for the reference simulation.
- Steady-state start for each grid, pressure of 50 bar absolute at time 1, positive withdrawals from the data sheet converted into negative mass injections. Linear interpolation between the five hourly points in the data sheet. Integration using TR-BDF2 with fixed time step, default tolerances from GazFlow.
- For each law, the couples (segments per pipe, time step in s) are fixed at (1, 180), (1, 90), (10, 180), (20, 180), and (20, 90). Second sensitivity law, Darcy constant of 0.012 assigned to Osiadacz. It does not constitute a SIMONE tuning parameter. Compare meshes with equal step size and equal mesh spacing. Preserve all results, including discrepancies. The uncertainty in flow rate readings of ±0.3 Sm³/s remains distinct from the solver convergence criteria.

## Output

Each segment is a pipe with one cell. Auxiliary nodes impose neither pressure nor flow rate. This preserves closure without inertia during mesh refinement. Signed flows follow the directions 1 to 3, 1 to 2, and 2 to 3. The spatial average of each pipe adds the half-sums of the flows at both ends of its segments of equal length and divides by the number of such segments. The inlet flow is the sum of the two upstream flows, controlled against injection at node 1. All volumes use the same standard volumetric density.

The program writes ten JSON lines, one per combination. The 49 observations in each line cover hours from 0 to 24 in half-hour intervals, including the initial state. `linepack_msm3` is the total inventory in millions of Sm³, `linepack_kg` is the mass, and `balance_kg` is the signed cumulative conservation deficit at the date. `max_balance_kg` covers all accepted steps. Pressures are absolute.

In the backend container, from the directory `back`, with the documentation folder mounted or an equivalent input path, use a thread.

```sh
export RAYON_NUM_THREADS=1 OMP_NUM_THREADS=1
cargo test --locked --release -p gazflow-core --example simone_triangle
cargo run --locked --release -p gazflow-core --example simone_triangle -- \
  ../docs/science/validation/transient/osiadacz_triangle/reference-input.json > triangle.jsonl
```
