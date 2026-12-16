//! Shared nomination input, preparation and optional NoVa search.
use crate::{Result, SteadyOutcome, StudyError};
use gazflow_core::{
    network::{Bounds, Network, NodeKind, SimulationConditions},
    nova::{
        capacity::{SearchFailure, Verdict},
        enumerate::Alternative,
        verify::{self, FuelAllowance, NominatedBoundary, Nomination, Tolerance},
    },
    result::ModelStamp,
    steady::{self, SteadyConfig, WarmStart},
    units::{MassFlow, Pressure, Temperature},
};
use gazflow_io::v2::gaslib::{self, FlowDensities, ReadOptions};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub mod ranked;
mod search;
pub use search::{NovaEngine, PreparedSearch};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NominationInput {
    verification_pressure_node: Option<String>,
    verification_initial_pressure_pa_abs: Option<Pressure>,
    verification_fixed_pressure_pa_abs: Option<Pressure>,
    outlet_flow_multiplier: Option<f64>,
    boundaries: Option<BTreeMap<String, BoundaryInput>>,
    nomination_id: Option<String>,
    gaslib_scn: Option<ScnInput>,
    #[serde(default)]
    controls: SimulationConditions,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScnInput {
    xml: String,
    atmosphere_pa_abs: Pressure,
    #[serde(default)]
    flow_densities: FlowDensities,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BoundaryInput {
    mass_injection_kg_s: Option<MassFlow>,
    min_mass_injection_kg_s: Option<MassFlow>,
    max_mass_injection_kg_s: Option<MassFlow>,
    pressure_min_pa_abs: Option<Pressure>,
    pressure_max_pa_abs: Option<Pressure>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SearchInput {
    seed: u64,
    max_starts: u32,
    max_configurations: usize,
    pub mass_tolerance_kg_s: f64,
    #[serde(default)]
    pub fuel: FuelAllowance,
    #[serde(default)]
    pub alternatives: BTreeMap<String, Vec<Alternative>>,
    table_pressure_pa_abs: Option<[Pressure; 2]>,
    table_temperature_k: Option<[Temperature; 2]>,
}

pub struct NominatedStudy {
    pub network: Network,
    pub nomination: Nomination,
    pub initial: SimulationConditions,
    pub reference_pressure: PressureReference,
    pub outlet_flow_multiplier: f64,
    pub controls_source: &'static str,
}

#[derive(Serialize)]
pub struct PressureReference {
    node_id: String,
    initial_pressure_pa_abs: Pressure,
    fixed_pressure_pa_abs: Option<Pressure>,
    source: &'static str,
}

impl NominationInput {
    /// Prepare a nomination from the API data shape and an optional catalogue resolver.
    /// A caller with explicit boundaries or inline SCN can pass an unused resolver.
    pub fn prepare<E: From<StudyError>>(
        self,
        network: &Network,
        network_id: &str,
        resolve: impl FnOnce(&str) -> std::result::Result<(gaslib::Nomination, FlowDensities), E>,
    ) -> std::result::Result<NominatedStudy, E> {
        let demo_profile = network_id == "GasLib-11"
            && matches!(
                self.nomination_id.as_deref(),
                Some("GasLib_11_scenario" | "nomination_jour" | "nomination_pointe")
            );
        let (anchor, pressure, source) = match (
            self.verification_pressure_node,
            self.verification_initial_pressure_pa_abs,
        ) {
            (Some(anchor), Some(pressure)) => (anchor, pressure, "request"),
            (None, None) if demo_profile => (
                "entry01".to_owned(),
                Pressure::from_pascals(6_000_000.0).expect("positive demo pressure"),
                "gaslib11_nomination_profile",
            ),
            _ => {
                return Err(StudyError::input(
                    "nomination.verification_initial_pressure_pa_abs",
                    "indiquer le nœud et la pression absolue initiale de recherche",
                )
                .into());
            }
        };
        let multiplier = self.outlet_flow_multiplier.unwrap_or(1.0);
        if !multiplier.is_finite() || multiplier < 0.0 {
            return Err(StudyError::input(
                "nomination.outlet_flow_multiplier",
                "le coefficient de soutirage doit être fini et positif ou nul",
            )
            .into());
        }
        if !self.controls.pressure_pa_abs.is_empty() {
            return Err(StudyError::input(
                "nomination.controls.pressure_pa_abs",
                "indiquer la pression initiale avec verification_initial_pressure_pa_abs et les bornes contractuelles dans la nomination",
            ).into());
        }
        let (network, mut nomination) = match (self.boundaries, self.nomination_id, self.gaslib_scn)
        {
            (Some(inputs), None, None) => {
                let boundaries = inputs
                    .into_iter()
                    .map(|(id, input)| input.resolve(&id).map(|bound| (id, bound)))
                    .collect::<Result<_>>()?;
                let nomination = Nomination {
                    anchor_id: anchor.clone(),
                    boundaries,
                };
                (network.clone(), nomination)
            }
            (None, Some(id), None) => {
                let (nomination, densities) = resolve(&id)?;
                nomination
                    .to_nova_study(network, &densities, &anchor)
                    .map_err(StudyError::from)?
            }
            (None, None, Some(scn)) => {
                let nomination = gaslib::parse_nomination_with_options(
                    &scn.xml,
                    ReadOptions {
                        gauge_atmosphere: scn.atmosphere_pa_abs,
                    },
                )
                .map_err(StudyError::from)?;
                nomination
                    .to_nova_study(network, &scn.flow_densities, &anchor)
                    .map_err(StudyError::from)?
            }
            _ => {
                return Err(StudyError::input(
                    "nomination",
                    "fournir boundaries, nomination_id ou gaslib_scn",
                )
                .into());
            }
        };
        if !nomination.boundaries.contains_key(&anchor) {
            return Err(StudyError::input(
                "nomination.verification_pressure_node",
                "le nœud de référence doit être nominé",
            )
            .with_object(anchor)
            .into());
        }
        let node_kind: BTreeMap<_, _> = network
            .nodes
            .iter()
            .map(|node| (&node.id, node.kind))
            .collect();
        for (id, boundary) in &mut nomination.boundaries {
            match node_kind.get(id) {
                Some(NodeKind::Entry) => {}
                Some(NodeKind::Exit) => {
                    let scaled = |value: MassFlow| -> Result<MassFlow> {
                        let value = value.kg_per_second();
                        MassFlow::from_kg_per_second(if value < 0.0 {
                            value * multiplier
                        } else {
                            value
                        })
                        .map_err(|error| {
                            StudyError::input(
                                "nomination.outlet_flow_multiplier",
                                error.to_string(),
                            )
                            .with_object(id.clone())
                        })
                    };
                    let bounds = &mut boundary.injection_kg_s;
                    bounds.min = bounds.min.map(scaled).transpose()?;
                    bounds.max = bounds.max.map(scaled).transpose()?;
                }
                _ => {
                    return Err(StudyError::input(
                        "nomination.boundaries",
                        "le nœud est absent ou intérieur",
                    )
                    .with_object(id.clone())
                    .into());
                }
            }
        }
        if let Some(fixed) = self.verification_fixed_pressure_pa_abs {
            let bounds = &mut nomination
                .boundaries
                .get_mut(&anchor)
                .expect("nominated anchor")
                .pressure_pa_abs;
            if bounds.min.is_some_and(|min| fixed < min)
                || bounds.max.is_some_and(|max| fixed > max)
            {
                return Err(StudyError::input(
                    "nomination.verification_fixed_pressure_pa_abs",
                    "pression prescrite hors des bornes de la nomination",
                )
                .with_object(anchor)
                .into());
            }
            *bounds = Bounds {
                min: Some(fixed),
                max: Some(fixed),
            };
        }
        let mut initial = self.controls;
        let controls_source = if demo_profile && initial.stations.is_empty() {
            #[derive(Deserialize)]
            struct Profile {
                conditions: SimulationConditions,
            }
            const PROFILE: &str =
                include_str!("../../../../docs/science/validation/stations/gaslib11-service.json");
            let profile: Profile = serde_json::from_str(PROFILE).map_err(StudyError::internal)?;
            initial.stations = profile.conditions.stations;
            "gaslib11_service_profile"
        } else {
            "request"
        };
        for (id, boundary) in &nomination.boundaries {
            if *id != anchor
                && let (Some(min), Some(max)) =
                    (boundary.injection_kg_s.min, boundary.injection_kg_s.max)
                && min == max
            {
                initial.mass_injection_kg_s.entry(id.clone()).or_insert(min);
            }
        }
        initial.pressure_pa_abs.insert(anchor.clone(), pressure);
        Ok(NominatedStudy {
            network,
            nomination,
            initial,
            outlet_flow_multiplier: multiplier,
            controls_source,
            reference_pressure: PressureReference {
                node_id: anchor,
                initial_pressure_pa_abs: pressure,
                fixed_pressure_pa_abs: self.verification_fixed_pressure_pa_abs,
                source,
            },
        })
    }
}

impl BoundaryInput {
    fn resolve(self, id: &str) -> Result<NominatedBoundary> {
        let injection_kg_s = match (
            self.mass_injection_kg_s,
            self.min_mass_injection_kg_s,
            self.max_mass_injection_kg_s,
        ) {
            (Some(flow), None, None) => Bounds {
                min: Some(flow),
                max: Some(flow),
            },
            (None, min, max) if min.is_some() || max.is_some() => {
                if min
                    .zip(max)
                    .is_some_and(|(lo, hi)| lo.kg_per_second() > hi.kg_per_second())
                {
                    return Err(StudyError::input(
                        "nomination.boundaries",
                        "borne de débit minimale supérieure à la borne maximale",
                    )
                    .with_object(id.to_owned()));
                }
                Bounds { min, max }
            }
            _ => {
                return Err(StudyError::input(
                    "nomination.boundaries",
                    "indiquer un débit fixe signé ou un intervalle de débit signé",
                )
                .with_object(id.to_owned()));
            }
        };
        let pressure_pa_abs = Bounds {
            min: self.pressure_min_pa_abs,
            max: self.pressure_max_pa_abs,
        };
        if pressure_pa_abs
            .min
            .zip(pressure_pa_abs.max)
            .is_some_and(|(lo, hi)| lo > hi)
        {
            return Err(StudyError::input(
                "nomination.boundaries",
                "borne de pression minimale supérieure à la borne maximale",
            )
            .with_object(id.to_owned()));
        }
        Ok(NominatedBoundary {
            injection_kg_s,
            pressure_pa_abs,
        })
    }
}

/// Solve under fixed commands, then verify the delivered boundary values and equipment limits.
/// Both the hydraulic result and the nomination verdict remain available to the caller.
pub fn verify_fixed(
    network: &Network,
    nomination: &Nomination,
    controls: &SimulationConditions,
    hydraulic: &SteadyConfig<'_>,
    stamp: ModelStamp,
    tolerance: Tolerance,
) -> (SteadyOutcome, Verdict) {
    let result = steady::solve(network, controls, hydraulic, None, stamp.clone());
    let verdict = match &result {
        Ok(solution) => match verify::verify(
            network,
            nomination,
            controls,
            &WarmStart::from(solution.values()),
            hydraulic,
            stamp,
            tolerance,
        ) {
            Ok(point) => Verdict::Feasible(Box::new(point)),
            Err(reject) => Verdict::NotFound(Box::new(SearchFailure::from_replay(reject))),
        },
        Err(error) => Verdict::NotFound(Box::new(SearchFailure::from_replay(
            verify::Reject::Simulation(Box::new(error.clone())),
        ))),
    };
    (result, verdict)
}
