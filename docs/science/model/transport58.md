# Fixed flow mixtures and composition fronts

At each hydraulic phase, flow rates at both ends of the pipes are fixed. A pipe delivers the composition of the visible parcel at its outlet. A component without storage connects the two nodes instantaneously. The [flow plan](../../../back/crates/gazflow-core/src/quality/transport/plan.rs) distinguishes these two dependencies.

## Equations and calculation order

For a species, $b_i$ denotes the molar flow rate delivered to node $i$ by pipes and injections in mol/s, $Q_i$ the total mass flow rate received in kg/s, and $q_{ji}$ the flow received from $j$ after any possible withdrawals. At an inlet-fed node, the concentration $c_i$ in mol/kg is verified

$$ c_i = b_i / Q_i + \sum_j (q_{ji}/Q_i)c_j . $$

The [direct calculation](../../../back/crates/gazflow-core/src/quality/transport/forward.rs) orders the nodes of the organ graph without upstream storage, then downstream. Pipes may form loops. A loop of organs without storage requires [matrix resolution](../../../back/crates/gazflow-core/src/quality/mixing.rs). This remains active even in the presence of thermal effects, delivery audits, subnormal source flows, or fewer than two distinct injection receipts. This condition preserves the exact treatment of a homogeneous network. A node without identifiable origin retains its initial receipt within the solver's hydraulic tolerance.

With a single supply, received fractions are preserved. At junctions, the calculation converts concentrations into molar fractions, then verifies molar flows based on actually transported fractions. The relative tolerance per component remains at 10⁻¹⁰ with the floor for subnormal numbers. The addition order may differ from the sparse factorization, particularly after a bifurcation.

An outlet may change after removal of an entire parcel or fusion into the sole remaining parcel. The [column](../../../back/crates/gazflow-core/src/quality/batches.rs) signals these cases, including if a drainage is followed by a filling. The calculation then reevaluates the nodes fed by the outlets of this pipe and their downstream organs without storage. No stored value survives within the fixed flow interval. The inventory, boundary exchanges, and hydraulic defect checks remain computed.

## Isothermal fusion with parcel reduction

For two mass amounts $m_a$ and $m_b$ with molar masses $M_a$ and $M_b$, the molar fraction of the second input is $w_b=m_b M_a/(m_a M_b+m_b M_a)$. The [fusion](../../../back/crates/gazflow-core/src/quality/batches.rs) uses masses normalized to their sum. It directly computes the weight of the smallest molar amount and interpolates from the largest. Thus, identical fractions retain their values and a small input remains representable when the weight of the largest rounds to one. Class and protected threshold checks also apply after fusion. No new fusion tolerance is introduced.

## Controls

The [transport tests](../../../back/crates/gazflow-core/tests/transient_transport.rs) cover a front traversing an inverted pipe and two parallel branches, exchanges of two pseudo-components with different molecular masses, a recirculation with fuel, and bilateral drainages. The front passes 4 kg at 2 kg/s, then the instantaneous flow rates of 0.5 and 1.5 kg/s merge. Over five seconds, the outlet delivers 6 kg of hydrogen and 9 kg of methane. The two injections swap at the next phase. These predefined solutions control transport at the given flow rates. The [network campaign](../validation/transient/c05/convergence58/README.md) involves coupled calculations.
