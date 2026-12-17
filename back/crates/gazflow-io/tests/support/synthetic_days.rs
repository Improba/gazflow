//! Counterfactual drive_2 only. Never emit a public B14 or B14-BIS row.
use super::*;

const PUBLIC: &str = "8ad00a5844050f5a129b01439edeba835d613c2f136888bf4afab5a3fa87d4b5";
const DERIVED: &str = "d175a3627b57001d9939069f8e18b92194fbf4474a39fadf0d8b35b49e373353";

fn checked_copy(variant: &str) -> Result<(Network, SimulationConditions)> {
    let (public, base) = fixed(variant)?;
    let derived = synthetic(&public)?;
    ensure!(
        Fingerprint::from_bytes(&serde_json::to_vec(&public)?).as_str() == PUBLIC
            && Fingerprint::from_bytes(&serde_json::to_vec(&derived)?).as_str() == DERIVED,
        "public or derived network changed"
    );
    ensure!(
        SELECTED == 11 && PRESSURE_CASES[0] == (2, 50., 61.),
        "candidate changed"
    );
    let expected = StationSetpoint::OutletPressurePaAbs {
        value: Pressure::from_bar_abs(61.)?,
    };
    ensure!(
        base.stations.len() == 29
            && base.stations.iter().all(|(id, c)| {
                if id == CS {
                    matches!(c, StationControl::InService(s)
                if s.setpoint == expected
                    && s.fuel_lhv_j_kg == Some(50e6))
                } else {
                    matches!(c, StationControl::ForcedBypass)
                }
            }),
        "unexpected station controls"
    );
    derived.validate_simulation(&base)?;
    Ok((derived, base))
}

#[test]
fn separate_network_and_controls() -> Result<()> {
    for variant in VARIANTS {
        let (network, base) = checked_copy(variant)?;
        assert!(synthetic(&network).is_err());
        assert_eq!(base.pressure_pa_abs["source_4"].pascals(), 5e6);
        let supply = |id: &str| base.mass_injection_kg_s[id].kg_per_second();
        assert_eq!(
            supply("source_2"),
            if variant == "outage" { 0. } else { 0.4 * 124. }
        );
        assert!((supply("source_2") + supply("source_5") - 129.2).abs() < 1e-12);
    }
    Ok(())
}

fn record(t: f64, result: &SteadyResult, state: &TransientState, inventory: f64) -> Value {
    let station = &result.compressor_stations[CS];
    let injections = &result.net_injection_kg_s;
    let sources = [
        "source_1", "source_2", "source_3", "source_4", "source_5", "source_6",
    ]
    .map(|id| injections[id]);
    let withdrawals = injections
        .iter()
        .filter(|(id, _)| id.starts_with("sink_"))
        .map(|(_, q)| -*q);
    json!({
        "time_s":t, "stock_kg":inventory, "boundary_kg":state.cumulative_boundary_mass_kg,
        "residual_kg":state.cumulative_balance_error_kg, "sources_kg_s":sources,
        "source_4_pa":state.pressure_pa_abs["source_4"],
        "sink_count":withdrawals.clone().count(),
        "sink_range_kg_s":[withdrawals.clone().reduce(f64::min), withdrawals.reduce(f64::max)],
        "sink71_kg_s":-injections["sink_71"], "pipe125_in_kg_s":result.mass_flow_kg_s["pipe_125"],
        "mode":station.mode, "equation":station.active_equation, "fuel_node":station.fuel_node_id,
        "flow_kg_s":station.m_out_kg_s, "fuel_kg_s":station.fuel_kg_s,
        "machine":station.machines.first(), "drive":station.drives.first()
    })
}

fn days(variants: &[&str]) -> Result<()> {
    let mut refused = Vec::new();
    for &variant in variants {
        let (network, base) = checked_copy(variant)?;
        let plan = schedule(&base, variant)?;
        let digest = Fingerprint::from_bytes(&serde_json::to_vec(&plan)?);
        let mut ledger = Vec::new();
        let start = Instant::now();
        let mut row = run_schedule_observing(
            network,
            base,
            plan,
            day_solver(),
            |t, v, state, inventory| {
                ledger.push(record(t, v, state, inventory));
            },
        )
        .unwrap_or_else(|e| json!({"error":format!("{e:#}")}));
        row["campaign"] = json!("B14-DERIVED135");
        row["candidate_id"] = json!("synthetic-CS2-11");
        row["public_sha256"] = json!(PUBLIC);
        row["network_sha256"] = json!(DERIVED);
        row["drive_2_coefficients"] = json!([0., 3., 0.]);
        row["plan_sha256"] = json!(digest);
        row["variant"] = json!(variant);
        row["active"] = json!([CS]);
        row["size"] = json!(135);
        row["mesh_m"] = json!(MAX_CELL_M);
        row["elapsed_s"] = json!(start.elapsed().as_secs_f64());
        row["ledger"] = Value::Array(ledger);
        eprintln!("B14-DERIVED135 {row}");
        if !accepts_day(&row) {
            refused.push(variant);
        }
    }
    ensure!(refused.is_empty(), "derived studies refused: {refused:?}");
    Ok(())
}

#[test]
#[ignore = "B14-DERIVED135, run twice and audit before the other variants"]
fn nominal() -> Result<()> {
    days(&["nominal"])
}

#[test]
#[ignore = "B14-DERIVED135, only after the nominal replay"]
fn peak_outage() -> Result<()> {
    days(&["peak", "outage"])
}
