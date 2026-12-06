//! Gas quality, constituent transport, local properties and energy delivery.

pub mod batches;
mod global;
mod mixing;
pub(crate) mod table_basis;
pub mod transport;

pub use global::{GlobalGas, GlobalGasSet, GlobalMixture};

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize, de::value::StrDeserializer};

use crate::{
    gas::{
        calorific::{self, CombustionTemperature, MeteringTemperature},
        composition::{COMPONENT_COUNT, Component, Composition},
        table::GasTable,
    },
    network::{Network, NodeKind, SimulationConditions},
    result::{ModelStamp, Solution, SolveError},
    steady::{SteadyConfig, SteadyResult, WarmStart},
    units::{MassFlow, ReferenceConditions, Temperature},
};

/// Measurements and references declared for a gas-quality simulation.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QualityInput {
    /// Explicit source recipes override complete compositions imported with the network.
    #[serde(default)]
    pub injection_composition: BTreeMap<String, Composition>,
    /// Study assumption, never published data: a node that injects without being a source takes
    /// the gas of the declared source (node id to source id). Required for every such node.
    #[serde(default)]
    pub injection_gas: BTreeMap<String, String>,
    /// Positive energy requested at each delivery point in watts of gross calorific value.
    #[serde(default)]
    pub energy_withdrawal_w: BTreeMap<String, f64>,
    pub combustion_temperature: CombustionTemperature,
    pub metering_temperature: MeteringTemperature,
    pub max_iterations: u32,
    pub damping: f64,
    pub mole_fraction_tolerance: f64,
}

impl QualityInput {
    /// Creates a request with explicit ISO 6976 combustion and metering references.
    pub fn new(
        combustion_temperature: CombustionTemperature,
        metering_temperature: MeteringTemperature,
    ) -> Self {
        Self {
            injection_composition: BTreeMap::new(),
            injection_gas: BTreeMap::new(),
            energy_withdrawal_w: BTreeMap::new(),
            combustion_temperature,
            metering_temperature,
            max_iterations: 80,
            damping: 0.85,
            mole_fraction_tolerance: 1e-10,
        }
    }

    pub(crate) fn sources(
        &self,
        network: &Network,
        conditions: &SimulationConditions,
    ) -> Result<BTreeMap<String, Composition>, String> {
        if self.max_iterations == 0
            || !(0.0 < self.damping && self.damping <= 1.0)
            || !(0.0 < self.mole_fraction_tolerance && self.mole_fraction_tolerance <= 1.0)
        {
            return Err("invalid gas-quality iteration budget, damping or tolerance".into());
        }
        let mut sources = self.injection_composition.clone();
        let indices: BTreeMap<_, _> = network
            .nodes
            .iter()
            .map(|n| (n.id.as_str(), n.kind))
            .collect();
        for id in sources.keys() {
            if !indices.contains_key(id.as_str()) {
                return Err(format!("{id}: unknown gas injection node"));
            }
        }
        for (id, properties) in &network.gas_sources {
            if sources.contains_key(id) || properties.mole_fractions.is_empty() {
                continue;
            }
            let components = properties
                .mole_fractions
                .iter()
                .map(|(name, &fraction)| {
                    let key = StrDeserializer::<serde::de::value::Error>::new(name);
                    Component::deserialize(key)
                        .map(|component| (component, fraction))
                        .map_err(|why| format!("{id}: {why}"))
                })
                .collect::<Result<Vec<_>, _>>()?;
            let composition =
                Composition::from_components(components).map_err(|why| format!("{id}: {why}"))?;
            sources.insert(id.clone(), composition);
        }
        for (node, source) in &self.injection_gas {
            if !indices.contains_key(node.as_str()) {
                return Err(format!("{node}: unknown gas injection node"));
            }
            if sources.contains_key(node) || network.gas_sources.contains_key(node) {
                return Err(format!(
                    "{node}: a source keeps its own gas and cannot borrow the gas of {source}"
                ));
            }
            if !(self.injection_composition.contains_key(source)
                || network.gas_sources.contains_key(source))
            {
                return Err(format!("{node}: {source} is not a declared gas source"));
            }
            if let Some(recipe) = sources.get(source).copied() {
                sources.insert(node.clone(), recipe);
            }
            // A source described by global properties is resolved once its slot is known.
        }
        for (id, &power) in &self.energy_withdrawal_w {
            if indices.get(id.as_str()) != Some(&NodeKind::Exit)
                || !power.is_finite()
                || power < 0.0
            {
                return Err(format!(
                    "{id}: energy withdrawal requires an exit and finite nonnegative watts"
                ));
            }
            if conditions.mass_injection_kg_s.contains_key(id)
                || conditions.pressure_pa_abs.contains_key(id)
                || conditions.normal_volume_flow.contains_key(id)
            {
                return Err(format!(
                    "{id}: energy withdrawal cannot share a mass, volume or pressure boundary"
                ));
            }
        }
        Ok(sources)
    }

    fn calorific(&self, composition: &Composition) -> calorific::CalorificValues {
        calorific::calculate(
            composition,
            self.combustion_temperature,
            self.metering_temperature,
        )
    }
}

/// Heating values of a local gas, from ISO 6976 or from declared global properties.
struct Heating {
    gross_j_mol: f64,
    gross_j_kg: f64,
    gross_j_m3: Option<f64>,
    gross_wobbe_j_m3: Option<f64>,
    relative_density: Option<f64>,
    metering_density_kg_m3: Option<f64>,
}

/// How a composition vector is read: GERG constituents, or one pseudo-constituent per
/// source described by global properties.
#[derive(Clone, Copy)]
struct Basis<'a> {
    input: &'a QualityInput,
    global: Option<&'a GlobalGasSet>,
}

impl Basis<'_> {
    fn concentrations(&self, composition: &Composition) -> [f64; COMPONENT_COUNT] {
        self.global.map_or_else(
            || composition.molar_concentrations_mol_kg(),
            |set| set.concentrations_mol_kg(composition),
        )
    }

    fn heating(&self, composition: &Composition) -> Heating {
        if let Some(set) = self.global {
            let mix = set.mixture(composition);
            return Heating {
                gross_j_mol: mix.gross_j_mol,
                gross_j_kg: mix.gross_j_kg,
                gross_j_m3: Some(mix.gross_j_m3),
                gross_wobbe_j_m3: None,
                relative_density: None,
                metering_density_kg_m3: Some(mix.normal_density_kg_m3),
            };
        }
        let values = self.input.calorific(composition);
        Heating {
            gross_j_mol: values.gross_j_mol,
            gross_j_kg: values.gross_j_kg,
            gross_j_m3: values.volume.map(|v| v.gross_j_m3),
            gross_wobbe_j_m3: values.volume.map(|v| v.gross_wobbe_j_m3),
            relative_density: values.volume.map(|v| v.relative_density),
            metering_density_kg_m3: values.volume.map(|v| v.density_kg_m3),
        }
    }

    fn hydrogen_fraction(&self, composition: &Composition) -> f64 {
        if self.global.is_some() {
            0.0
        } else {
            composition.fraction(Component::Hydrogen)
        }
    }
}

impl QualityInput {
    /// Sources described only by global properties. They apply when no source carries a
    /// molar composition, so that composition-based studies are unchanged.
    pub(crate) fn global_sources(
        &self,
        network: &Network,
        sources: &BTreeMap<String, Composition>,
    ) -> Result<Option<GlobalGasSet>, String> {
        if !sources.is_empty() {
            return Ok(None);
        }
        let declared: Vec<_> = network
            .gas_sources
            .iter()
            .filter(|(_, properties)| properties.mole_fractions.is_empty())
            .filter_map(|(id, properties)| Some((id.clone(), GlobalGas::from_source(properties)?)))
            .collect();
        if declared.is_empty() {
            return Ok(None);
        }
        GlobalGasSet::new(declared).map(Some)
    }
}

/// Properties at a network node, with the ISO volume reference carried by the request.
#[derive(Clone, Debug, Serialize)]
pub struct NodeQuality {
    pub composition: Composition,
    pub temperature_k: Temperature,
    pub hydrogen_mole_fraction: f64,
    pub pcs_j_mol: f64,
    pub pcs_j_kg: f64,
    pub pcs_j_m3: Option<f64>,
    pub gross_wobbe_j_m3: Option<f64>,
    pub relative_density: Option<f64>,
}

/// Coupled quality result at the actual hydraulic state.
#[derive(Clone, Debug, Serialize)]
pub struct QualityResult {
    pub input: QualityInput,
    pub iterations: u32,
    pub max_mole_fraction_update: f64,
    pub max_relative_component_imbalance: f64,
    pub node_properties: BTreeMap<String, NodeQuality>,
    /// Composition assigned to each element in its effective flow direction.
    pub element_composition: BTreeMap<String, Composition>,
    pub unconstrained_nodes: Vec<String>,
    /// Present when the gas is described by global properties: the compositions above are then
    /// molar fractions of the sources, in the order of `source_ids`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub global_gas: Option<GlobalGasResult>,
    pub delivered_energy_w: BTreeMap<String, f64>,
    /// Metered using the declared ISO 6976 reference, when that volume is defined.
    pub delivery_volume_m3_s: BTreeMap<String, Option<f64>>,
}

/// Mixture properties at each node when the gas is described by global properties.
#[derive(Clone, Debug, Serialize)]
pub struct GlobalGasResult {
    /// Source that each composition slot stands for.
    pub source_ids: Vec<String>,
    pub node_mixtures: BTreeMap<String, GlobalMixture>,
}

pub(crate) struct LocalComposition {
    pub mixture: Composition,
    pub table_fractions: Option<Vec<f64>>,
}

pub(crate) struct QualityField<'a> {
    pub nodes: &'a BTreeMap<String, Composition>,
    pub injections: &'a BTreeMap<String, Composition>,
    pub elements: BTreeMap<String, LocalComposition>,
}

fn element_mixture(
    network: &Network,
    nodes: &BTreeMap<String, Composition>,
    flow_state: Option<&SteadyResult>,
) -> BTreeMap<String, Composition> {
    network
        .elements
        .iter()
        .map(|element| {
            let link = element.link();
            let reverse = flow_state.is_some_and(|s| s.mass_flow_kg_s[&link.id] < 0.0);
            let upstream = if reverse { &link.to } else { &link.from };
            (link.id.clone(), nodes[upstream])
        })
        .collect()
}

fn materialize_elements(
    mixtures: &BTreeMap<String, Composition>,
    table: Option<&GasTable>,
) -> Result<BTreeMap<String, LocalComposition>, String> {
    mixtures
        .iter()
        .map(|(id, &mixture)| {
            let table_fractions = table
                .map(|table| table_basis::fractions(&table.specification().sources, &mixture))
                .transpose()
                .map_err(|why| format!("{id}: {why}"))?;
            Ok((
                id.clone(),
                LocalComposition {
                    mixture,
                    table_fractions,
                },
            ))
        })
        .collect()
}

fn energy_conditions(
    original: &SimulationConditions,
    input: &QualityInput,
    basis: Basis<'_>,
    nodes: &BTreeMap<String, Composition>,
) -> Result<SimulationConditions, String> {
    let mut resolved = original.clone();
    for (id, &power) in &input.energy_withdrawal_w {
        let pcs = basis.heating(&nodes[id]).gross_j_kg;
        if power > 0.0 && !(pcs.is_finite() && pcs > 0.0) {
            return Err(format!(
                "{id}: positive energy withdrawal requires positive local PCS"
            ));
        }
        let q = if power == 0.0 { 0.0 } else { -power / pcs };
        resolved.mass_injection_kg_s.insert(
            id.clone(),
            MassFlow::from_kg_per_second(q).map_err(|why| format!("{id}: {why}"))?,
        );
    }
    Ok(resolved)
}

fn volume_density(
    id: &str,
    config: &SteadyConfig<'_>,
    basis: Basis<'_>,
    reference: ReferenceConditions,
    composition: &Composition,
) -> Result<f64, String> {
    // Declared global properties give the normal density of the local mixture directly.
    if let Some(set) = basis.global {
        return Ok(set.mixture(composition).normal_density_kg_m3);
    }
    let rho = config
        .eos
        .evaluate(reference.pressure_pa, reference.temperature_k, composition)
        .map_err(|why| format!("{id}: normal density: {why}"))?
        .values
        .density_kg_m3;
    if !(rho.is_finite() && rho > 0.0) {
        return Err(format!("{id}: normal density must be finite and positive"));
    }
    Ok(rho)
}

fn volume_densities(
    conditions: &SimulationConditions,
    config: &SteadyConfig<'_>,
    basis: Basis<'_>,
    nodes: &BTreeMap<String, Composition>,
    sources: &BTreeMap<String, Composition>,
) -> Result<BTreeMap<String, f64>, String> {
    conditions
        .normal_volume_flow
        .iter()
        .map(|(id, flow)| {
            let composition = if flow.cubic_metres_per_second() > 0.0 {
                sources.get(id).ok_or_else(|| {
                    format!("{id}: positive normal-volume injection requires a composition")
                })?
            } else {
                &nodes[id]
            };
            volume_density(id, config, basis, flow.reference(), composition)
                .map(|rho| (id.clone(), rho))
        })
        .collect()
}

fn volume_initial_mixture(
    sources: &BTreeMap<String, Composition>,
    conditions: &SimulationConditions,
    config: &SteadyConfig<'_>,
    basis: Basis<'_>,
) -> Result<Option<Composition>, String> {
    let mut molar_rates = [0.0; COMPONENT_COUNT];
    let mut has_rate = false;
    let mut add = |recipe: &Composition, kg_s| {
        for (rate, concentration) in molar_rates.iter_mut().zip(basis.concentrations(recipe))
        {
            *rate += kg_s * concentration;
        }
        has_rate = true;
    };
    for (id, flow) in &conditions.mass_injection_kg_s {
        let kg_s = flow.kg_per_second();
        if kg_s <= 0.0 {
            continue;
        }
        let recipe = sources
            .get(id)
            .ok_or_else(|| format!("{id}: positive gas injection requires a composition"))?;
        add(recipe, kg_s);
    }
    for (id, flow) in &conditions.normal_volume_flow {
        let m3_s = flow.cubic_metres_per_second();
        if m3_s <= 0.0 {
            continue;
        }
        let recipe = sources.get(id).ok_or_else(|| {
            format!("{id}: positive normal-volume injection requires a composition")
        })?;
        add(
            recipe,
            m3_s * volume_density(id, config, basis, flow.reference(), recipe)?,
        );
    }
    has_rate
        .then(|| Composition::from_molar_concentrations(molar_rates).map_err(|why| why.to_string()))
        .transpose()
}

fn delta(a: &Composition, b: &Composition) -> f64 {
    a.fractions()
        .iter()
        .zip(b.fractions())
        .map(|(&x, &y)| (x - y).abs())
        .fold(0.0, f64::max)
}

fn relaxed(a: &Composition, b: &Composition, damping: f64) -> Result<Composition, String> {
    let new =
        std::array::from_fn(|i| (1.0 - damping) * a.fractions()[i] + damping * b.fractions()[i]);
    Composition::new(new).map_err(|why| why.to_string())
}

pub(crate) fn couple(
    network: &Network,
    conditions: &SimulationConditions,
    input: &QualityInput,
    config: &SteadyConfig<'_>,
    warm: Option<&WarmStart>,
    stamp: &ModelStamp,
    hydraulic: impl Fn(
        &SimulationConditions,
        &SteadyConfig<'_>,
        Option<&WarmStart>,
    ) -> Result<Solution<SteadyResult>, SolveError>,
) -> Result<Solution<SteadyResult>, SolveError> {
    let ill_posed = |reason| SolveError::IllPosed {
        reason,
        objects: vec![],
        model_stamp: Box::new(stamp.clone()),
    };
    network
        .validate_normal_volume_flows(conditions)
        .map_err(|why| ill_posed(why.to_string()))?;
    let mut sources = input.sources(network, conditions).map_err(ill_posed)?;
    let global = input.global_sources(network, &sources).map_err(ill_posed)?;
    let global_eos = global
        .as_ref()
        .map(|set| -> Result<_, SolveError> {
            if config.table.is_some() || config.thermal.is_some() {
                return Err(ill_posed(
                    "gas described by global properties excludes EOS tables and thermal coupling"
                        .into(),
                ));
            }
            if config.constant_viscosity_pa_s.is_none() {
                // The viscosity correlation reads GERG constituents, not source slots.
                return Err(ill_posed(
                    "gas described by global properties requires a declared constant viscosity"
                        .into(),
                ));
            }
            let Some(specification) = config.eos.specification() else {
                return Err(ill_posed("gas described by global properties requires an EOS specification".into()));
            };
            let crate::gas::eos::EosSpecification::PseudoCritical { form, .. } = specification
            else {
                return Err(ill_posed(
                    "gas described by global properties requires a pseudo-critical EOS".into(),
                ));
            };
            for (slot, id) in set.source_ids().iter().enumerate() {
                sources.insert(id.clone(), set.pure_composition(slot));
            }
            Ok(global::PseudoCriticalMixture {
                set: set.clone(),
                form,
                specification,
            })
        })
        .transpose()?;
    for (node, source) in &input.injection_gas {
        if sources.contains_key(node) {
            continue;
        }
        let recipe = sources.get(source).copied().ok_or_else(|| {
            ill_posed(format!("{node}: gas source {source} carries no usable gas"))
        })?;
        sources.insert(node.clone(), recipe);
    }
    let basis = Basis {
        input,
        global: global.as_ref(),
    };
    let reference_composition = global
        .as_ref()
        .map_or(*config.composition, GlobalGasSet::uniform_composition);
    let candidate = sources.values().next().unwrap_or(&reference_composition);
    let uniform = sources
        .values()
        .all(|recipe| recipe == candidate)
        .then_some(*candidate);
    let mut base: SteadyConfig<'_> = config.clone();
    if let Some(eos) = &global_eos {
        base.eos = eos;
        base.composition = &reference_composition;
    }
    let uniform_fractions = match (uniform.as_ref(), config.table) {
        (Some(mix), Some((table, _))) if *mix != reference_composition => Some(
            table_basis::fractions(&table.specification().sources, mix)
                .map_err(|why| ill_posed(why.into()))?,
        ),
        _ => None,
    };
    if let Some(mix) = uniform.as_ref() {
        base.composition = mix;
        if let Some((table, fractions)) = config.table {
            base.table = Some((table, uniform_fractions.as_deref().unwrap_or(fractions)));
        }
    }
    let initial_quality = if conditions.normal_volume_flow.is_empty() {
        *base.composition
    } else {
        volume_initial_mixture(&sources, conditions, config, basis)
            .map_err(ill_posed)?
            .unwrap_or(*base.composition)
    };
    let initial_quality = if input.energy_withdrawal_w.values().any(|&power| power > 0.0)
        && basis.heating(&initial_quality).gross_j_kg <= 0.0
    {
        sources
            .values()
            .copied()
            .find(|mix| basis.heating(mix).gross_j_kg > 0.0)
            .unwrap_or(initial_quality)
    } else {
        initial_quality
    };
    let mut nodes: BTreeMap<_, _> = network
        .nodes
        .iter()
        .map(|node| {
            (
                node.id.clone(),
                sources.get(&node.id).copied().unwrap_or(initial_quality),
            )
        })
        .collect();
    let mut previous = None::<Solution<SteadyResult>>;
    let mut guess = warm.cloned();
    // In addition to reaching the requested mixture tolerance, independently
    // verify the physical constituent balances at the exact published state.
    let conservation_tolerance = input.mole_fraction_tolerance.min(1e-10);
    for iterations in 1..=input.max_iterations {
        let elements = element_mixture(network, &nodes, previous.as_ref().map(Solution::values));
        let field = if uniform.is_some() {
            None
        } else {
            Some(QualityField {
                nodes: &nodes,
                injections: &sources,
                elements: materialize_elements(&elements, config.table.map(|(table, _)| table))
                    .map_err(ill_posed)?,
            })
        };
        let mut local = base.clone();
        local.quality_field = field.as_ref();
        let mut resolved = energy_conditions(conditions, input, basis, &nodes).map_err(ill_posed)?;
        let normal_densities =
            volume_densities(conditions, &local, basis, &nodes, &sources).map_err(ill_posed)?;
        for (id, flow) in std::mem::take(&mut resolved.normal_volume_flow) {
            let kg_s = flow.cubic_metres_per_second() * normal_densities[&id];
            let mass =
                MassFlow::from_kg_per_second(kg_s).map_err(|why| ill_posed(format!("{id}: {why}")))?;
            resolved.mass_injection_kg_s.insert(id, mass);
        }
        let next = hydraulic(&resolved, &local, guess.as_ref())?;
        let state = next.values();
        let transport = mixing::solve(
            network,
            state,
            &sources,
            &nodes,
            &|composition| basis.concentrations(composition),
        ).map_err(ill_posed)?;
        let updated_densities = volume_densities(conditions, &local, basis, &transport.nodes, &sources)
            .map_err(ill_posed)?;
        // Scale of the problem: the largest injection of the study, in kg/s. The update of a
        // normal-volume flow is relative to its own magnitude or to this scale, so a small
        // flow in a large network is not judged on a vanishing denominator.
        let flow_scale = resolved
            .mass_injection_kg_s
            .values()
            .map(|flow| flow.kg_per_second().abs())
            .fold(0.0, f64::max);
        let mut volume_mass_update: f64 = 0.0;
        for (id, flow) in &conditions.normal_volume_flow {
            let old = resolved.mass_injection_kg_s[id].kg_per_second();
            let updated = flow.cubic_metres_per_second() * updated_densities[id];
            if !updated.is_finite() {
                return Err(ill_posed(format!("{id}: nonfinite normal-volume mass flow")));
            }
            let scale = updated.abs().max(old.abs()).max(flow_scale);
            if scale > 0.0 {
                volume_mass_update = volume_mass_update.max((updated - old).abs() / scale);
            }
        }
        let orientation_check = element_mixture(network, &nodes, Some(state));
        let update = nodes
            .iter()
            .map(|(id, old)| delta(old, &transport.nodes[id]))
            .chain(
                elements
                    .iter()
                    .map(|(id, a)| delta(a, &orientation_check[id])),
            )
            .fold(0.0, f64::max);
        if update <= conservation_tolerance
            && transport.max_relative_component_imbalance <= conservation_tolerance
            && volume_mass_update <= stamp.solver_options().continuity_tolerance
        {
            let node_properties = nodes
                .iter()
                .map(|(id, &composition)| {
                    let calorific = basis.heating(&composition);
                    let temperature_k = state
                        .thermal
                        .as_ref()
                        .map_or(config.temperature, |r| r.node_temperature_k[id]);
                    (
                        id.clone(),
                        NodeQuality {
                            composition,
                            temperature_k,
                            hydrogen_mole_fraction: basis.hydrogen_fraction(&composition),
                            pcs_j_mol: calorific.gross_j_mol,
                            pcs_j_kg: calorific.gross_j_kg,
                            pcs_j_m3: calorific.gross_j_m3,
                            gross_wobbe_j_m3: calorific.gross_wobbe_j_m3,
                            relative_density: calorific.relative_density,
                        },
                    )
                })
                .collect::<BTreeMap<_, _>>();
            let mut delivered_energy_w = BTreeMap::new();
            let mut delivery_volume_m3_s = BTreeMap::new();
            for node in network.nodes.iter().filter(|n| n.kind == NodeKind::Exit) {
                let id = &node.id;
                let rate = (-state.net_injection_kg_s[id]).max(0.0);
                let properties = &node_properties[id];
                delivered_energy_w.insert(id.clone(), rate * properties.pcs_j_kg);
                let value = basis
                    .heating(&properties.composition)
                    .metering_density_kg_m3
                    .map(|density| rate / density);
                delivery_volume_m3_s.insert(id.clone(), value);
            }
            let report = next.report().clone();
            let mut values = next.into_values();
            values.normal_density_kg_m3 = normal_densities;
            values.energy_flow_w = Some(
                elements.iter().map(|(id, composition)| {
                    (id.clone(), values.mass_flow_kg_s[id] * basis.heating(composition).gross_j_kg)
                }).collect()
            );
            let global_gas = global.as_ref().map(|set| GlobalGasResult {
                source_ids: set.source_ids().to_vec(),
                node_mixtures: node_properties
                    .iter()
                    .map(|(id, p)| (id.clone(), set.mixture(&p.composition)))
                    .collect(),
            });
            values.quality = Some(QualityResult {
                input: input.clone(),
                global_gas,
                iterations,
                max_mole_fraction_update: update,
                max_relative_component_imbalance: transport.max_relative_component_imbalance,
                node_properties,
                element_composition: elements,
                unconstrained_nodes: transport.undetermined,
                delivered_energy_w,
                delivery_volume_m3_s,
            });
            return Solution::checked(values, stamp.clone(), report);
        }
        if iterations == input.max_iterations {
            return Err(SolveError::NotConverged {
                reason: format!(
                    "quality fixed point after {iterations} iterations: mole-fraction update {update}, component imbalance {}{}",
                    transport.max_relative_component_imbalance,
                    if conditions.normal_volume_flow.is_empty() {
                        String::new()
                    } else {
                        format!(", normal-volume relative mass update {volume_mass_update}")
                    }
                ),
                report: next.report().clone(),
                model_stamp: Box::new(stamp.clone()),
            });
        }
        for (id, composition) in &mut nodes {
            *composition =
                relaxed(composition, &transport.nodes[id], input.damping).map_err(ill_posed)?;
        }
        guess = Some(WarmStart::from(state));
        previous = Some(next);
    }
    unreachable!("positive iteration count validated")
}
