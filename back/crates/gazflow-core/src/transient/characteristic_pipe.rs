//! Experimental characteristic finite volumes for one horizontal ideal-gas pipe.
//! No network coupling, event detection, convection or TR-BDF2 time stepping.

use crate::{
    elements::{
        friction::{PipeFriction, darcy_mass_weight},
        pipe::cross_section,
    },
    gas::{
        composition::{Component, Composition},
        transport::ViscosityModel,
    },
    options::FrictionLaw,
    units::Temperature,
};

/// Uniform pipe initially at rest. The downstream end is always sealed.
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PipeConfig {
    pub length_m: f64,
    pub diameter_m: f64,
    pub roughness_m: f64,
    pub p0_pa: f64,
    pub temperature_k: f64,
    pub specific_gas_constant_j_kg_k: f64,
    /// Piecewise linear upstream absolute pressure, [time in s, pressure in Pa].
    pub source_pa: Vec<[f64; 2]>,
}

/// End traces and independently integrated face transfers, positive downstream.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Step {
    /// Time in seconds.
    pub t: f64,
    /// Absolute pressure at the upstream end.
    pub inlet_pa: f64,
    /// Absolute pressure at the downstream wall.
    pub outlet_pa: f64,
    /// Instantaneous upstream mass flow in kg/s.
    pub flow: f64,
    /// Total inventory in kg.
    pub mass: f64,
    pub inlet_kg: f64,
    /// Inventory change minus net inflow.
    pub defect_kg: f64,
    /// Largest absolute cell imbalance.
    pub local_defect_kg: f64,
    pub outlet_kg: f64,
}

// Each cell holds the mean relative invariants p' + Z q and p' - Z q.
type Cell = [f64; 2];

/// Experimental isolated pipe with a single, irreversible upstream closure.
pub struct Pipe {
    config: PipeConfig,
    cells: Vec<Cell>,
    friction: bool,
    temperature: Temperature,
    dx: f64,
    c2: f64,
    area: f64,
    z: f64,
    kg_pa: f64,
    t: f64,
    // Closure location on the unfolded route [0, 2 N), in cell widths.
    front: Option<f64>,
}

fn positive(v: f64) -> bool {
    v.is_finite() && v > 0.0
}

impl Pipe {
    /// Prepare a uniform mesh (1 to 262144 cells) and validate the entire schedule.
    pub fn new(config: PipeConfig, cells: usize, friction: bool) -> Result<Self, String> {
        if !(1..=262_144).contains(&cells) {
            return Err("invalid characteristic pipe mesh size".into());
        }
        let temperature =
            Temperature::from_kelvin(config.temperature_k).map_err(|e| e.to_string())?;
        let d = config.diameter_m;
        if ![
            d,
            config.length_m,
            config.roughness_m,
            config.p0_pa,
            config.specific_gas_constant_j_kg_k,
        ]
        .into_iter()
        .all(positive)
            || config.roughness_m >= d
            || !positive(config.roughness_m / d)
        {
            return Err("invalid characteristic pipe geometry or gas parameters".into());
        }
        let source = &config.source_pa;
        if source.len() < 2
            || source[0] != [0.0, config.p0_pa]
            || source.windows(2).any(|w| {
                let [t, p] = w[1];
                !t.is_finite() || t <= w[0][0] || !positive(p)
            })
        {
            return Err(
                "expected increasing source times starting at [0, p0] and positive pressures"
                    .into(),
            );
        }

        let dx = config.length_m / cells as f64;
        let area = cross_section(d);
        let c2 = config.temperature_k * config.specific_gas_constant_j_kg_k;
        let z = c2.sqrt() / area;
        let kg_pa = dx * area / c2;
        if ![
            dx,
            area,
            c2,
            z,
            kg_pa,
            config.p0_pa / c2,
            kg_pa * (cells as f64 * config.p0_pa),
        ]
        .into_iter()
        .all(positive)
        {
            return Err("unrepresentable pipe scales or initial inventory".into());
        }
        let pipe = Self {
            config,
            cells: vec![[0.0; 2]; cells],
            friction,
            temperature,
            dx,
            c2,
            area,
            z,
            kg_pa,
            t: 0.0,
            front: None,
        };
        if friction {
            pipe.viscosity(pipe.config.p0_pa / c2)?;
        }
        Ok(pipe)
    }

    /// Return cell averages [pressure relative to p0 in Pa, signed flow in kg/s].
    pub fn fields(&self) -> Vec<[f64; 2]> {
        self.cells.iter().map(|&cell| self.field(cell)).collect()
    }

    fn field(&self, [r, l]: Cell) -> [f64; 2] {
        [0.5 * (r + l), 0.5 * (r - l) / self.z]
    }

    /// Current gas inventory in kg.
    pub fn stock(&self) -> f64 {
        self.inventory(&self.cells)
    }

    fn inventory(&self, cells: &[Cell]) -> f64 {
        let mut sum = Sum::default();
        for &[r, l] in cells {
            sum.add(0.5 * (r + l));
        }
        self.kg_pa * (cells.len() as f64 * self.config.p0_pa + sum.value())
    }

    fn viscosity(&self, rho: f64) -> Result<f64, String> {
        ViscosityModel::LeeGonzalezEakin
            .evaluate(
                self.temperature,
                rho,
                &Composition::pure(Component::Methane),
            )
            .map_err(|e| e.to_string())
    }

    fn relax(&self, cell: &mut Cell, h: f64) -> Result<(), String> {
        let [p, q] = self.field(*cell);
        let rho = (self.config.p0_pa + p) / self.c2;
        if !positive(rho) || !q.is_finite() || !cell.iter().all(|v| positive(self.config.p0_pa + v))
        {
            return Err("nonphysical or non-subsonic characteristic cell".into());
        }
        if !self.friction || q == 0.0 {
            return Ok(());
        }
        let mu = self.viscosity(rho)?;
        let d = self.config.diameter_m;
        let damping = |flow| -> Result<f64, String> {
            let g = darcy_mass_weight(
                flow,
                d,
                self.config.roughness_m,
                mu,
                PipeFriction::Dynamic(FrictionLaw::Nikuradse),
            )
            .map_err(|e| e.to_string())?;
            let exponent = h * (g / (2.0 * d * self.area * rho));
            if !exponent.is_finite() || exponent < 0.0 {
                return Err("invalid dissipation exponent".into());
            }
            Ok(exponent)
        };
        let mid = q * (-0.5 * damping(q)?).exp();
        let shift = 0.5 * (cell[0] - cell[1]) * (-damping(mid)?).exp_m1();
        cell[0] += shift;
        cell[1] -= shift;
        Ok(())
    }

    fn command(&self, end: f64) -> Result<[f64; 2], String> {
        let source = &self.config.source_pa;
        let i = source.partition_point(|&[t, _]| t <= self.t);
        if i >= source.len() || end > source[i][0] {
            return Err("step crosses a source knot or exceeds source coverage".into());
        }
        let [a, p] = source[i - 1];
        let [b, q] = source[i];
        let pressure = |t| (p - self.config.p0_pa) + (q - p) * ((t - a) / (b - a));
        Ok([pressure(self.t), pressure(end)])
    }

    /// Advance exactly one step shorter than the end-to-end acoustic travel time.
    /// Split at each source knot while open. Closure takes effect at step start.
    /// A rejected step leaves the entire state unchanged.
    pub fn advance(&mut self, end_s: f64, closed: bool) -> Result<Step, String> {
        let h = end_s - self.t;
        let u = h * self.c2.sqrt() / self.dx;
        let n = self.cells.len() as f64;
        if !positive(u) || u >= n || n - u == n {
            return Err("expected a resolvable positive step shorter than one crossing".into());
        }
        if self.front.is_some() && !closed {
            return Err("reopening is outside the isolated pipe model".into());
        }
        let command = if closed {
            None
        } else {
            Some(self.command(end_s)?)
        };
        let mut next = self.cells.clone();
        for cell in &mut next {
            self.relax(cell, 0.5 * h)?;
        }
        let mut right = Profile::new(&next, 0);
        let mut left = Profile::new(&next, 1);
        let front = closed.then(|| {
            let x = self.front.unwrap_or(0.0);
            if x < n {
                right.reconstruct(x, &left);
            } else {
                left.reconstruct(2.0 * n - x, &right);
            }
            (x + u) % (2.0 * n)
        });

        // Incident values are time-left traces of the first relaxed state.
        let incoming = left.trace(u, true);
        let outlet = right.trace(n - u, false);
        let pin = command.map_or(incoming, |[_, p]| p);
        let p0 = self.config.p0_pa;
        let flow = (pin - incoming) / self.z;
        if ![
            p0 + incoming,
            p0 + pin,
            p0 + (2.0 * pin - incoming),
            p0 + outlet,
        ]
        .into_iter()
        .all(positive)
            || !flow.is_finite()
        {
            return Err("invalid characteristic boundary trace".into());
        }

        // Reuse each face integral on both adjacent cells, including at Courant > 1.
        let face = |j: f64| {
            let a = j - u;
            let b = j + u;
            let mut plus = right.integral(a.max(0.0), j);
            let mut minus = left.integral(j, b.min(n));
            if a < 0.0 {
                let outgoing = left.integral(0.0, -a);
                plus += match command {
                    Some([p, q]) => {
                        let at_foot = p + (q - p) * (-a / u);
                        -a * (p + at_foot) - outgoing
                    }
                    None => outgoing,
                };
            }
            if j == n {
                minus = plus;
            } else if b > n {
                minus += right.integral(2.0 * n - b, n);
            }
            [plus, minus, 0.5 * self.kg_pa * (plus - minus)]
        };
        let mut prev = face(0.0);
        let inlet_kg = prev[2];
        let mut local_defect_kg = 0.0_f64;
        for (i, cell) in next.iter_mut().enumerate() {
            let current = face((i + 1) as f64);
            cell[0] += prev[0] - current[0];
            cell[1] += current[1] - prev[1];
            self.relax(cell, 0.5 * h)?;
            let [r, l] = self.cells[i];
            let change = 0.5 * self.kg_pa * (cell[0] + cell[1] - (r + l));
            let defect = change - prev[2] + current[2];
            if !defect.is_finite() {
                return Err("nonfinite cell balance".into());
            }
            local_defect_kg = local_defect_kg.max(defect.abs());
            prev = current;
        }
        let outlet_kg = prev[2];
        let mass = self.inventory(&next);
        let defect_kg = mass - self.stock() - inlet_kg + outlet_kg;
        if !positive(mass) || !defect_kg.is_finite() {
            return Err("invalid inventory or balance".into());
        }
        self.cells = next;
        self.t = end_s;
        self.front = front;
        Ok(Step {
            t: end_s,
            inlet_pa: p0 + pin,
            outlet_pa: p0 + outlet,
            flow,
            mass,
            inlet_kg,
            defect_kg,
            local_defect_kg,
            outlet_kg,
        })
    }
}

// Neumaier summation. Keep the low parts separate when subtracting two prefixes.
#[derive(Clone, Copy, Default)]
struct Sum {
    main: f64,
    correction: f64,
}

impl Sum {
    fn add(&mut self, value: f64) {
        let next = self.main + value;
        self.correction += if self.main.abs() >= value.abs() {
            (self.main - next) + value
        } else {
            (value - next) + self.main
        };
        self.main = next;
    }

    fn value(self) -> f64 {
        self.main + self.correction
    }
}

enum Shape {
    Linear { mean: f64, slope: f64 },
    Jump { cut: f64, left: f64, right: f64 },
}

struct Profile {
    shapes: Vec<Shape>,
    prefix: Vec<Sum>,
}

fn same_sign(a: f64, b: f64) -> bool {
    (a > 0.0 && b > 0.0) || (a < 0.0 && b < 0.0)
}

impl Profile {
    fn new(cells: &[Cell], family: usize) -> Self {
        let n = cells.len();
        let mut shapes = Vec::with_capacity(n);
        let mut prefix = Vec::with_capacity(n + 1);
        let mut sum = Sum::default();
        prefix.push(sum);
        for (i, cell) in cells.iter().enumerate() {
            let mean = cell[family];
            let mut slope = 0.0;
            if i > 0 && i + 1 < n {
                let a = mean - cells[i - 1][family];
                let b = cells[i + 1][family] - mean;
                if same_sign(a, b) {
                    slope = a.abs().min(b.abs()).copysign(a);
                }
            }
            shapes.push(Shape::Linear { mean, slope });
            sum.add(mean);
            prefix.push(sum);
        }
        Self { shapes, prefix }
    }

    fn whole(&self, lo: usize, hi: usize) -> f64 {
        let a = self.prefix[lo];
        let b = self.prefix[hi];
        (b.main - a.main) + (b.correction - a.correction)
    }

    // Replace at most one linear cell by two constant states with the same mean.
    // The opposite characteristic supplies each wall's ghost value.
    fn reconstruct(&mut self, x: f64, opposite: &Self) {
        let w = x.fract();
        if w == 0.0 {
            return;
        }
        let i = x as usize;
        let n = self.shapes.len();
        let mean = self.whole(i, i + 1);
        let lo = if i == 0 {
            opposite.whole(0, 1)
        } else {
            self.whole(i - 1, i)
        };
        let hi = if i + 1 == n {
            opposite.whole(n - 1, n)
        } else {
            self.whole(i + 1, i + 2)
        };
        let a = mean - lo;
        let b = hi - mean;
        if same_sign(a, b) {
            let jump = (a.abs() / (1.0 - w)).min(b.abs() / w).copysign(a);
            self.shapes[i] = Shape::Jump {
                cut: w,
                left: mean - (1.0 - w) * jump,
                right: mean + w * jump,
            };
        }
    }

    fn trace(&self, x: f64, from_left: bool) -> f64 {
        let i = if from_left {
            x.ceil() as usize - 1
        } else {
            x as usize
        };
        let t = x - i as f64;
        match self.shapes[i] {
            Shape::Linear { mean, slope } => mean + (t - 0.5) * slope,
            Shape::Jump { cut, left, right } => {
                if t < cut || (from_left && t == cut) {
                    left
                } else {
                    right
                }
            }
        }
    }

    fn partial(&self, i: usize, a: f64, b: f64) -> f64 {
        match self.shapes[i] {
            Shape::Linear { mean, slope } => (b - a) * (mean + 0.5 * (a + b - 1.0) * slope),
            Shape::Jump { cut, left, right } => {
                let x = cut.clamp(a, b);
                (x - a) * left + (b - x) * right
            }
        }
    }

    // Integral in cell widths. At most two partial cells, regardless of Courant.
    fn integral(&self, a: f64, b: f64) -> f64 {
        if a >= b {
            return 0.0;
        }
        let lo = a.ceil() as usize;
        let hi = b as usize;
        if lo > hi {
            return self.partial(hi, a.fract(), b.fract());
        }
        let mut value = self.whole(lo, hi);
        if a.fract() > 0.0 {
            value += self.partial(lo - 1, a.fract(), 1.0);
        }
        if b.fract() > 0.0 {
            value += self.partial(hi, 0.0, b.fract());
        }
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: f64 = 3_000_000.0;

    fn config() -> PipeConfig {
        PipeConfig {
            length_m: 1600.0,
            diameter_m: 0.8,
            roughness_m: 1e-5,
            p0_pa: P,
            temperature_k: 320.0,
            specific_gas_constant_j_kg_k: 500.0,
            source_pa: vec![[0.0, P], [2.0, P - 500.0], [8.0, P - 500.0]],
        }
    }

    #[test]
    fn rejects_incomparable_inputs() {
        for source_pa in [
            vec![],
            vec![[0.0, P]],
            vec![[0.0, P + 1.0], [1.0, P]],
            vec![[0.0, P], [0.0, P]],
            vec![[0.0, P], [2.0, P], [1.0, P]],
            vec![[0.0, P], [f64::INFINITY, P]],
            vec![[0.0, P], [1.0, f64::NAN]],
            vec![[0.0, P], [1.0, 0.0]],
        ] {
            assert!(
                Pipe::new(
                    PipeConfig {
                        source_pa,
                        ..config()
                    },
                    64,
                    true
                )
                .is_err()
            );
        }
        for n in [0, usize::MAX] {
            assert!(Pipe::new(config(), n, true).is_err());
        }
        for roughness_m in [0.0, 0.8, f64::NAN] {
            assert!(
                Pipe::new(
                    PipeConfig {
                        roughness_m,
                        ..config()
                    },
                    64,
                    true
                )
                .is_err()
            );
        }
        let extra = r#"{"length_m":1600,"diameter_m":0.8,"roughness_m":0.00001,
          "p0_pa":3000000,"temperature_k":320,"specific_gas_constant_j_kg_k":500,
          "source_pa":[[0,3000000],[1,3000000]],"slope":1}"#;
        assert!(serde_json::from_str::<PipeConfig>(extra).is_err());
    }

    #[test]
    fn failed_steps_are_atomic_and_closure_is_irreversible() {
        let mut pipe = Pipe::new(config(), 64, true).unwrap();
        pipe.advance(1.0, false).unwrap();
        let before = pipe.fields();
        for end in [0.0, 1.0, 2.25, f64::NAN, f64::INFINITY] {
            assert!(pipe.advance(end, false).is_err());
        }
        assert!(pipe.advance(5.0, true).is_err());
        assert_eq!(pipe.fields(), before);
        assert_eq!((pipe.t, pipe.front), (1.0, None));
        pipe.advance(2.0, false).unwrap();
        let stock = pipe.stock();
        let s = pipe.advance(2.125, true).unwrap();
        assert_eq!((s.flow, s.inlet_kg, s.outlet_kg), (0.0, 0.0, 0.0));
        let before = pipe.fields();
        assert!(pipe.advance(2.25, false).is_err());
        assert_eq!((pipe.t, pipe.front), (2.125, Some(2.0)));
        assert_eq!(pipe.fields(), before);
        for end in [5.0, 8.0, 10.0] {
            let step = pipe.advance(end, true).unwrap();
            assert!((step.mass - stock).abs() <= 1e-7);
            assert!(step.local_defect_kg <= 1e-12 * stock / 64.0);
            assert_eq!((step.flow, step.inlet_kg, step.outlet_kg), (0.0, 0.0, 0.0));
        }
    }

    #[test]
    fn rejected_boundary_and_interior_states_do_not_commit() {
        let mut c = config();
        c.source_pa[1][1] = P / 4.0;
        let mut pipe = Pipe::new(c, 64, true).unwrap();
        pipe.advance(0.125, false).unwrap();
        let before = pipe.fields();
        assert!(pipe.advance(2.0, false).is_err());
        assert_eq!(pipe.fields(), before);
        assert_eq!(pipe.t, 0.125);
        pipe.cells[40] = [-P, -P];
        assert!(pipe.advance(0.25, true).is_err());
        assert_eq!((pipe.t, pipe.front), (0.125, None));
    }

    #[test]
    fn ramp_projects_to_cell_averages_and_integrated_inflow() {
        let mut pipe = Pipe::new(config(), 64, false).unwrap();
        let z = 400.0 / (std::f64::consts::PI * 0.16);
        let s = pipe.advance(2.0, false).unwrap();
        assert_eq!((s.inlet_pa, s.outlet_pa), (P - 500.0, P));
        assert!((s.flow + 500.0 / z).abs() < 1e-14);
        assert!((s.inlet_kg + 500.0 / z).abs() < 1e-14);
        assert!(s.defect_kg.abs() <= 1e-12 * s.mass);
        assert!(s.local_defect_kg <= 1e-12 * s.mass / 64.0);
        for (i, [p, q]) in pipe.fields().into_iter().enumerate() {
            let expected = -500.0 * (1.0 - (i as f64 + 0.5) / 32.0).max(0.0);
            assert!((p - expected).abs() < 1e-10);
            assert!((z * q - expected).abs() < 1e-10);
        }
    }

    #[test]
    fn exact_round_trip_at_large_integer_courant() {
        let mut pipe = Pipe::new(config(), 1024, false).unwrap();
        for cell in &mut pipe.cells[3..12] {
            cell[0] = 400.0;
        }
        let before = pipe.fields();
        let stock = pipe.stock();
        for width in [767.0, 514.0, 767.0] {
            let s = pipe.advance(pipe.t + width / 256.0, true).unwrap();
            assert_eq!(s.mass, stock);
            assert!(s.local_defect_kg <= 1e-12 * stock / 1024.0);
        }
        assert_eq!(pipe.fields(), before);
    }

    #[test]
    fn fractional_integral_and_one_sided_traces() {
        let cells: Vec<_> = (0..10).map(|i| [4.0 + 2.0 * i as f64, 0.0]).collect();
        let mut wave = Profile::new(&cells, 0);
        assert_eq!(
            wave.integral(1.25, 4.75),
            3.0 * 3.5 + 4.75_f64.powi(2) - 1.25_f64.powi(2)
        );
        wave.reconstruct(2.5, &Profile::new(&cells, 1));
        assert_eq!(wave.trace(2.5, true), 6.0);
        assert_eq!(wave.trace(2.5, false), 10.0);
        assert_eq!(wave.integral(2.25, 2.75), 4.0);
        assert_eq!(wave.trace(3.0, true), 10.0);
        assert_eq!(wave.trace(3.0, false), 9.0);
    }

    #[test]
    fn isolated_turbulent_drag_decays_in_both_directions() {
        let pipe = Pipe::new(config(), 1, true).unwrap();
        // Analytic magnitude at 20 s, computed independently for |q0| = 1:
        // 1 / (1 + 20 / ((2 log10(3.7 D / k))² 2 D A rho)), rho = 18.75.
        const EXACT: f64 = 0.989_044_929_568_357_7;
        for q0 in [-1.0, 1.0] {
            let mut previous = f64::INFINITY;
            for count in [16, 32, 64, 128] {
                let mut cell = [pipe.z * q0, -pipe.z * q0];
                let mut flow = q0;
                for _ in 0..count {
                    pipe.relax(&mut cell, 20.0 / count as f64).unwrap();
                    let [p, q] = pipe.field(cell);
                    assert_eq!(p, 0.0);
                    assert!(q / flow > 0.0 && q / flow < 1.0);
                    flow = q;
                }
                let error = (flow - q0 * EXACT).abs();
                assert!(error <= 0.5 * previous);
                previous = error;
            }
        }
    }
}
