//! Independent admissibility and equation checks for the passive GasLib-4197 timing fixture.

use std::{collections::BTreeMap, f64::consts::PI, fs, path::Path};

use gazflow_core::{
    gas::{
        composition::{Component, Composition},
        eos::{Eos, Gerg2008},
        table::GasTable,
        transport::ViscosityModel,
    },
    network::{Bounds, Element, Network, NodeKind, Resistance, SimulationConditions},
    result::Fingerprint,
    steady::SteadyResult,
    units::{MassFlow, Pressure, Temperature},
};
use gazflow_io::{v2::gaslib, workspace};
use serde::Deserialize;

const NODAL_MASS_TOL_KG_S: f64 = 2e-8;
const PRESSURE_TOL_PA: f64 = 0.1;
const MIN_LOSS_TRANSFER_KG_S: f64 = 0.1;

#[derive(Deserialize)]
struct Fixture {
    source_sha256: BTreeMap<String, Fingerprint>,
    conditions: SimulationConditions,
    fixed_loss_directions: BTreeMap<String, i8>,
    connected_components: usize,
}

pub struct Case {
    pub network: Network,
    pub conditions: SimulationConditions,
    cut_ports: BTreeMap<String, (f64, f64)>,
    fixed_loss_directions: BTreeMap<String, i8>,
}

#[derive(Default, Debug)]
pub struct Verification {
    pub minimum_pressure_bar: f64,
    pub maximum_pressure_bar: f64,
    pub maximum_balance_error_kg_s: f64,
    pub maximum_link_error_pa: f64,
    pub total_injection_kg_s: f64,
    pub nonzero_injections: usize,
}

impl Case {
    pub fn load(data: &Path) -> Self {
        let path = workspace::docs_dir()
            .join("science/validation/benchmarks/gaslib4197-passive/conditions.json");
        let fixture: Fixture = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        for (file, expected) in &fixture.source_sha256 {
            let actual = Fingerprint::from_bytes(&fs::read(data.join(file)).unwrap());
            assert_eq!(&actual, expected, "fixture requires the pinned {file}");
        }
        let source = gaslib::load_network(
            &data.join("GasLib-4197.net"),
            Some(&data.join("GasLib-4197.cs")),
        )
        .unwrap();
        let composition = Composition::pure(Component::Methane);
        let normal_density = Gerg2008
            .evaluate(
                Pressure::from_pascals(101_325.).unwrap(),
                Temperature::from_kelvin(273.15).unwrap(),
                &composition,
            )
            .unwrap()
            .values
            .density_kg_m3;
        let mut network = source
            .to_mass_flow_network(&gaslib::FlowDensities {
                common_kg_m3: Some(normal_density),
                by_id_kg_m3: source
                    .network
                    .gas_sources
                    .keys()
                    .map(|name| (name.clone(), normal_density))
                    .collect(),
            })
            .unwrap();
        let closed = &fixture.conditions.closed_elements;
        assert_eq!(network.nodes.len(), 4197);
        assert_eq!(closed.len(), 152);
        let mut cut_ports = BTreeMap::<String, (f64, f64)>::new();
        network.elements.retain(|element| match element {
            Element::Pipe { .. }
            | Element::ShortPipe { .. }
            | Element::Valve { .. }
            | Element::Resistor { .. } => true,
            Element::CompressorStation { link, .. } | Element::Regulator { link, .. } => {
                let lo = link.mass_flow_bounds_kg_s.min.unwrap().kg_per_second();
                let hi = link.mass_flow_bounds_kg_s.max.unwrap().kg_per_second();
                let from = cut_ports.entry(link.from.clone()).or_default();
                from.0 -= hi;
                from.1 -= lo;
                let to = cut_ports.entry(link.to.clone()).or_default();
                to.0 += lo;
                to.1 += hi;
                false
            }
            _ => panic!("unexpected GasLib-4197 element {}", element.link().id),
        });
        assert_eq!(network.elements.len(), 4334);
        assert_eq!(cut_ports.len(), 258);
        let mut neighbors = BTreeMap::<_, Vec<_>>::from_iter(
            network.nodes.iter().map(|n| (n.id.as_str(), Vec::new())),
        );
        for element in &network.elements {
            let link = element.link();
            if closed.contains(&link.id) {
                assert!(
                    matches!(element, Element::Valve { .. }),
                    "closed non-valve {}",
                    link.id
                );
            } else {
                neighbors
                    .get_mut(link.from.as_str())
                    .unwrap()
                    .push(link.to.as_str());
                neighbors
                    .get_mut(link.to.as_str())
                    .unwrap()
                    .push(link.from.as_str());
            }
        }
        let anchor = &fixture.conditions.pressure_pa_abs;
        let mut components = 0;
        while let Some((&root, _)) = neighbors.first_key_value() {
            let mut queue = vec![root];
            let mut anchors = 0;
            while let Some(node) = queue.pop() {
                if let Some(adjacency) = neighbors.remove(node) {
                    anchors += usize::from(anchor.contains_key(node));
                    queue.extend(adjacency);
                }
            }
            assert_eq!(
                anchors, 1,
                "component of {root} requires exactly one reference pressure"
            );
            components += 1;
        }
        assert_eq!(components, fixture.connected_components);
        assert_eq!(anchor.len(), components);
        let fixed: Vec<_> = network
            .elements
            .iter()
            .filter_map(|edge| {
                matches!(
                    edge,
                    Element::Resistor {
                        resistance: Resistance::FixedLoss { .. },
                        ..
                    }
                )
                .then_some(edge.link().id.as_str())
            })
            .collect();
        assert_eq!(fixed.len(), 6);
        assert!(
            fixed
                .iter()
                .all(|id| matches!(fixture.fixed_loss_directions.get(*id), Some(-1 | 1)))
        );
        Self {
            network,
            conditions: fixture.conditions,
            cut_ports,
            fixed_loss_directions: fixture.fixed_loss_directions,
        }
    }

    pub fn verify(
        &self,
        conditions: &SimulationConditions,
        output: &SteadyResult,
        composition: &Composition,
        temperature: Temperature,
        table: Option<&GasTable>,
    ) -> Verification {
        let gas_density = |p: f64| {
            let pressure = Pressure::from_pascals(p).unwrap();
            if let Some(table) = table {
                table
                    .evaluate(pressure, temperature, &[1.0])
                    .unwrap()
                    .values
                    .density_kg_m3
            } else {
                Gerg2008
                    .evaluate(pressure, temperature, composition)
                    .unwrap()
                    .values
                    .density_kg_m3
            }
        };
        let viscosity = ViscosityModel::from_composition(composition);
        let mut report = Verification {
            minimum_pressure_bar: f64::INFINITY,
            ..Default::default()
        };
        let nodes: BTreeMap<_, _> = self
            .network
            .nodes
            .iter()
            .map(|node| (node.id.as_str(), node))
            .collect();
        let mut injections: BTreeMap<_, f64> = nodes.keys().map(|&name| (name, 0.)).collect();
        for element in &self.network.elements {
            let link = element.link();
            let id = &link.id;
            let q = output.mass_flow_kg_s[id];
            let p1 = output.pressure_pa_abs[&link.from];
            let p2 = output.pressure_pa_abs[&link.to];
            let drop = p1 - p2;
            check_flow_bounds(id, q, link.mass_flow_bounds_kg_s);
            *injections.get_mut(link.from.as_str()).unwrap() += q;
            *injections.get_mut(link.to.as_str()).unwrap() -= q;
            let error_pa = match element {
                Element::Pipe {
                    length_m,
                    diameter_m,
                    roughness_m,
                    pressure_max_pa_abs,
                    ..
                } => {
                    let len = length_m.metres();
                    let d = diameter_m.metres();
                    let k = roughness_m.metres();
                    if let Some(maximum) = pressure_max_pa_abs {
                        assert!(
                            p1.max(p2) <= maximum.pascals() + PRESSURE_TOL_PA,
                            "pipe pressure bound: {id}"
                        );
                    }
                    let mean = (2. / 3.) * (p1 + p2 - p1 * p2 / (p1 + p2));
                    let rho = gas_density(mean);
                    let mu = viscosity.evaluate(temperature, rho, composition).unwrap();
                    let chi = mean / rho;
                    let elevation =
                        nodes[link.to.as_str()].elevation_m - nodes[link.from.as_str()].elevation_m;
                    let s = 2. * 9.80665 * elevation / chi;
                    let area = PI * d * d / 4.;
                    let effective = if s == 0. { len } else { len * s.exp_m1() / s };
                    let dissipation =
                        chi * effective / (d * area * area) * friction_weight(q, d, k, mu) * q;
                    ((p1 - p2) * (p1 + p2) - p2 * p2 * s.exp_m1() - dissipation) / (p1 + p2)
                }
                Element::ShortPipe { .. } => drop,
                Element::Valve {
                    max_differential_pa,
                    ..
                } => {
                    if conditions.closed_elements.contains(id) {
                        assert_eq!(q, 0., "closed valve {id} has flow");
                        assert!(
                            max_differential_pa
                                .is_none_or(|limit| drop.abs() <= limit + PRESSURE_TOL_PA),
                            "closed-valve differential exceeded at {id}"
                        );
                        0.
                    } else {
                        drop
                    }
                }
                Element::Resistor {
                    resistance: Resistance::FixedLoss { pressure_loss_pa },
                    ..
                } => {
                    let direction = f64::from(self.fixed_loss_directions[id]);
                    assert!(
                        direction * q >= MIN_LOSS_TRANSFER_KG_S,
                        "fixed loss {id} has inadequate signed flow: {q}"
                    );
                    drop - direction * pressure_loss_pa
                }
                Element::Resistor {
                    resistance: Resistance::Drag { zeta, diameter_m },
                    ..
                } => {
                    let area = PI * diameter_m.metres().powi(2) / 4.;
                    let upstream_density = gas_density(if q < 0. { p2 } else { p1 });
                    drop - zeta * q * q.abs() / (2. * upstream_density * area * area)
                }
                _ => unreachable!("only passive elements were retained"),
            };
            assert!(
                error_pa.abs() <= PRESSURE_TOL_PA,
                "constitutive law at {id}: {error_pa} Pa"
            );
            report.maximum_link_error_pa = report.maximum_link_error_pa.max(error_pa.abs());
        }
        for (name, node) in nodes {
            let p = output.pressure_pa_abs[name];
            let injection = injections[name];
            let bounds = node.pressure_bounds_pa_abs;
            assert!(
                p.is_finite()
                    && p > 0.
                    && bounds
                        .min
                        .is_none_or(|lo| p >= lo.pascals() - PRESSURE_TOL_PA)
                    && bounds
                        .max
                        .is_none_or(|hi| p <= hi.pascals() + PRESSURE_TOL_PA),
                "published node pressure bound at {name}: {p} Pa"
            );
            report.minimum_pressure_bar = report.minimum_pressure_bar.min(p / 1e5);
            report.maximum_pressure_bar = report.maximum_pressure_bar.max(p / 1e5);
            check_flow_bounds(name, injection, node.mass_flow_bounds_kg_s);
            if let Some(anchor) = conditions.pressure_pa_abs.get(name) {
                assert!(
                    (p - anchor.pascals()).abs() <= PRESSURE_TOL_PA,
                    "imposed pressure at {name}"
                );
                assert!(
                    node.kind != NodeKind::Interior || self.cut_ports.contains_key(name),
                    "undeclared pressure port {name}"
                );
            } else {
                let expected = conditions
                    .mass_injection_kg_s
                    .get(name)
                    .map_or(0., |value| value.kg_per_second());
                let discrepancy = (injection - expected).abs();
                assert!(
                    discrepancy <= NODAL_MASS_TOL_KG_S,
                    "nodal balance at {name}: {injection} != {expected} kg/s"
                );
                report.maximum_balance_error_kg_s =
                    report.maximum_balance_error_kg_s.max(discrepancy);
            }
            assert!(
                (output.net_injection_kg_s[name] - injection).abs() <= NODAL_MASS_TOL_KG_S,
                "reported mass balance at {name}"
            );
            match node.kind {
                NodeKind::Entry => assert!(
                    injection >= -NODAL_MASS_TOL_KG_S,
                    "entry {name} has withdrawal"
                ),
                NodeKind::Exit => assert!(
                    injection <= NODAL_MASS_TOL_KG_S,
                    "exit {name} has injection"
                ),
                NodeKind::Interior => {
                    let (lo, hi) = self.cut_ports.get(name).copied().unwrap_or_default();
                    assert!(
                        lo - NODAL_MASS_TOL_KG_S <= injection
                            && injection <= hi + NODAL_MASS_TOL_KG_S,
                        "invalid cut-port or interior balance at {name}: {injection} kg/s"
                    );
                }
            }
            if injection.abs() > NODAL_MASS_TOL_KG_S {
                report.nonzero_injections += 1;
            }
            report.total_injection_kg_s += injection.max(0.);
        }
        assert!(
            report.total_injection_kg_s > 1.,
            "bench fixture must transfer gas between actual boundaries"
        );
        report
    }
}

fn check_flow_bounds(name: &str, value: f64, bounds: Bounds<MassFlow>) {
    assert!(
        value.is_finite()
            && bounds
                .min
                .is_none_or(|lo| value >= lo.kg_per_second() - NODAL_MASS_TOL_KG_S)
            && bounds
                .max
                .is_none_or(|hi| value <= hi.kg_per_second() + NODAL_MASS_TOL_KG_S),
        "published flow bound at {name}: {value} kg/s"
    );
}

// Independently solve the Colebrook equation by bisection on 1/sqrt(lambda).
fn friction_weight(q: f64, diameter: f64, roughness: f64, viscosity: f64) -> f64 {
    let laminar = 16. * PI * diameter * viscosity;
    let re = 4. * q.abs() / (PI * diameter * viscosity);
    if re <= 2000. {
        return laminar;
    }
    let (mut lower, mut upper) = (0., 64.);
    for _ in 0..55 {
        let inverse = (lower + upper) / 2.;
        if inverse + 2. * (roughness / (3.7 * diameter) + 2.51 * inverse / re).log10() < 0. {
            lower = inverse;
        } else {
            upper = inverse;
        }
    }
    let turbulent = q.abs() / ((upper + lower) / 2.).powi(2);
    let t = ((re - 2000.) / 2000.).min(1.);
    let blend = t.powi(3) * (10. - 15. * t + 6. * t * t);
    laminar + blend * (turbulent - laminar)
}
