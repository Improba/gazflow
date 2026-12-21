//! E06 research experiment only. Two sonic outlets, one longitudinal splitter.
//! Nondimensional conventions and post-processing in
//! docs/science/validation/transient/e06/rupture40. No production solver path.

use std::array::from_fn;

const GAMMA: f64 = 1.4;
const GM: f64 = GAMMA - 1.;
const BACK: f64 = 1e5 / 5.13e6;
const L: f64 = 61.654;
const PROBES: [f64; 12] = [
    0.08, 1.599, 3.198, 4.796, 6.395, 7.994, 9.593, 19.985, 29.979, 39.975, 49.97, 61.465,
];
const DT_DX: f64 = 0.2;
type Triple = [f64; 3];
type Check<T> = Result<T, &'static str>;

fn add(a: Triple, b: Triple, weight: f64) -> Triple {
    from_fn(|k| a[k] + weight * b[k])
}

fn mean(a: Triple, b: Triple) -> Triple {
    from_fn(|k| 0.5 * (a[k] + b[k]))
}

fn conservative([rho, v, p]: Triple) -> Triple {
    [rho, rho * v, p / GM + 0.5 * rho * v * v]
}

fn pressure([rho, m, e]: Triple) -> f64 {
    GM * (e - 0.5 * m * m / rho)
}

fn primitive(u: Triple) -> Triple {
    [u[0], u[1] / u[0], pressure(u)]
}

fn flux([rho, v, p]: Triple) -> Triple {
    let [m, e] = [rho * v, p / GM + 0.5 * rho * v * v];
    [m, m * v + p, (e + p) * v]
}

fn sound([rho, v, p]: Triple) -> Check<f64> {
    if ![rho, v, p].iter().all(|z| z.is_finite()) || rho <= 0. || p <= 0. {
        return Err("invalid density, velocity or pressure");
    }
    let c = (GAMMA * p / rho).sqrt();
    if !c.is_finite() || v.abs() >= c {
        return Err("non-subsonic interior state");
    }
    Ok(c)
}

fn outlet(w: Triple, back: f64) -> Check<Triple> {
    let c = sound(w)?;
    let cs = (5. * c - w[1]) / 6.;
    let ps = w[2] * (cs / c).powi(7);
    if !back.is_finite() || back <= 0. || !ps.is_finite() || ps <= back {
        return Err("incompatible sonic outlet");
    }
    Ok([GAMMA * ps / cs.powi(2), -cs, ps])
}

fn speed(w: Triple) -> Check<f64> {
    Ok(w[1].abs() + sound(w)?)
}

fn rusanov(left: Triple, right: Triple, fastest: &mut f64) -> Check<Triple> {
    let wave = speed(left)?.max(speed(right)?);
    *fastest = fastest.max(wave);
    let jump = add(conservative(right), conservative(left), -1.);
    Ok(add(mean(flux(left), flux(right)), jump, -0.5 * wave))
}

fn minmod(a: Triple, b: Triple, c: Triple) -> Triple {
    from_fn(|k| {
        let l = b[k] - a[k];
        let r = c[k] - b[k];
        if l * r > 0. {
            l.signum() * l.abs().min(r.abs())
        } else {
            0.
        }
    })
}

// Cell coordinates and fluxes positive from the cut towards the sealed ends.
struct Pipe {
    u: Vec<Triple>,
    w: Vec<Triple>,
    slope: Vec<Triple>,
    f: Vec<Triple>,
    integrated: [Triple; 2],
    wall_impulse: f64,
}

impl Pipe {
    fn new(n: usize) -> Self {
        Self {
            u: vec![conservative([GAMMA, 0., 1.]); n],
            w: vec![[0.; 3]; n],
            slope: vec![[0.; 3]; n],
            f: vec![[0.; 3]; n + 1],
            integrated: [[0.; 3]; 2],
            wall_impulse: 0.,
        }
    }

    fn prepare(&mut self, fastest: &mut f64) -> Check<()> {
        for (w, &u) in self.w.iter_mut().zip(&self.u) {
            *w = primitive(u);
            *fastest = fastest.max(speed(*w)?);
        }
        for (i, abc) in self.w.windows(3).enumerate() {
            self.slope[i + 1] = minmod(abc[0], abc[1], abc[2]);
        }
        Ok(())
    }

    fn trace(&self, i: usize, side: f64) -> Triple {
        add(self.w[i], self.slope[i], 0.5 * side)
    }

    fn interior(&mut self, fastest: &mut f64) -> Check<()> {
        for i in 1..self.u.len() {
            self.f[i] = rusanov(self.trace(i - 1, 1.), self.trace(i, -1.), fastest)?;
        }
        Ok(())
    }

    fn cut(&mut self, fastest: &mut f64) -> Check<f64> {
        let star = outlet(self.w[0], BACK)?;
        *fastest = fastest.max(-2. * star[1]);
        self.f[0] = flux(star);
        Ok(star[2])
    }

    fn wall(&mut self, fastest: &mut f64) -> Check<()> {
        let w = *self.w.last().unwrap();
        *self.f.last_mut().unwrap() = rusanov(w, [w[0], -w[1], w[2]], fastest)?;
        Ok(())
    }

    fn advance(&mut self, base: Option<&Self>, n: usize) {
        for (i, (u, f)) in self.u.iter_mut().zip(self.f.windows(2)).enumerate() {
            let next = add(*u, add(f[0], f[1], -1.), DT_DX);
            *u = match base {
                Some(initial) => mean(initial.u[i], next),
                None => next,
            };
        }
        for (acc, face) in self
            .integrated
            .iter_mut()
            .zip([self.f[0], *self.f.last().unwrap()])
        {
            *acc = add(*acc, face, 0.5 * DT_DX / n as f64);
        }
    }

    // Exact adiabatic friction substep. Keep total energy and density fixed.
    fn brake(&mut self, n: usize, diameter: f64) {
        let factor = 0.5 * (DT_DX / n as f64) * 0.010 * L / (2. * diameter);
        let mut delta = 0.;
        for u in &mut self.u {
            let ratio = factor * (u[1] / u[0]).abs();
            u[1] /= 1. + ratio;
            delta -= ratio * u[1];
        }
        self.wall_impulse += delta / n as f64;
    }

    fn probe(&self, fraction: f64) -> Check<f64> {
        let i = self.u.len() as f64 * fraction - 0.5;
        if !(0. ..(self.u.len() - 1) as f64).contains(&i) {
            return Err("probe outside cell centres");
        }
        let j = i as usize;
        let p = pressure(self.u[j]);
        Ok(p + i.fract() * (pressure(self.u[j + 1]) - p))
    }
}

struct Experiment {
    pipes: Vec<Pipe>,
    n: usize,
    fastest: f64,
    min_star: [f64; 2],
}

impl Experiment {
    fn half_drag(&mut self) {
        for (i, pipe) in self.pipes.iter_mut().enumerate() {
            let section = if i < 2 { 1_f64 } else { 0.5 };
            pipe.brake(self.n, 0.0408 * section.sqrt());
        }
    }

    fn stage(&mut self, base: Option<&[Pipe]>) -> Check<()> {
        for pipe in &mut self.pipes {
            pipe.prepare(&mut self.fastest)?;
        }
        let minima = &mut self.min_star;
        for (i, pipe) in self.pipes.iter_mut().take(2).enumerate() {
            let ps = pipe.cut(&mut self.fastest)?;
            minima[i] = minima[i].min(ps);
        }
        self.pipes[0].wall(&mut self.fastest)?;
        if let [_, stem, a, b] = &mut self.pipes[..] {
            // The common cell sees one neighbour averaged over the two subfaces.
            // Each daughter sees the common cell. No averaged flux is fed back
            // to a daughter: each gets its own, shared with the stem.
            let i = stem.u.len() - 1;
            stem.slope[i] = minmod(stem.w[i - 1], stem.w[i], mean(a.w[0], b.w[0]));
            for child in [&mut *a, &mut *b] {
                child.slope[0] = minmod(stem.w[i], child.w[0], child.w[1]);
                child.f[0] = rusanov(stem.trace(i, 1.), child.trace(0, -1.), &mut self.fastest)?;
                child.wall(&mut self.fastest)?;
            }
            stem.f[i + 1] = mean(a.f[0], b.f[0]);
        }
        for (i, pipe) in self.pipes.iter_mut().enumerate() {
            pipe.interior(&mut self.fastest)?;
            if self.fastest * DT_DX > 0.45 {
                return Err("CFL exceeded");
            }
            pipe.advance(base.map(|s| &s[i]), self.n);
        }
        Ok(())
    }
}

fn run(n: usize, mode: &str) -> Check<()> {
    let sizes = match mode {
        "split" | "darcy" => vec![n, n / 2, n / 4, 3 * n / 4],
        "mirror" => vec![n, n / 2, n / 2, n / 2],
        "tube" => vec![n],
        _ => return Err("unsupported geometry"),
    };
    let mut model = Experiment {
        pipes: sizes.iter().copied().map(Pipe::new).collect(),
        n,
        fastest: 0.,
        min_star: [f64::INFINITY; 2],
    };
    let mut base: Vec<_> = sizes.iter().copied().map(Pipe::new).collect();
    let last = if mode == "tube" { 5 * n } else { 25 * n / 2 };
    for step in 1..=last {
        if mode == "darcy" {
            model.half_drag();
        }
        for (start, pipe) in base.iter_mut().zip(&model.pipes) {
            start.u.copy_from_slice(&pipe.u);
        }
        model.stage(None)?;
        model.stage(Some(&base))?;
        if mode == "darcy" {
            model.half_drag();
        }
        let pipes = &model.pipes;
        if mode == "mirror" {
            for branch in &pipes[2..] {
                for (u, v) in pipes[0].u.iter().zip(pipes[1].u.iter().chain(&branch.u)) {
                    if (pressure(*u) - pressure(*v)).abs() > 1e-10 {
                        return Err("symmetric splitter differs from straight pipe");
                    }
                }
            }
        }
        if mode == "tube" {
            print!("probe {n} {step}");
            for x in PROBES {
                print!(" {}", pipes[0].probe(x / L)?);
            }
            println!();
        }
        if step == 25 * n / 8
            || step == last
            || (matches!(mode, "split" | "darcy") && step.is_multiple_of(5 * n / 16))
        {
            for (i, pipe) in pipes.iter().enumerate() {
                let mut total = [0.; 3];
                for &u in &pipe.u {
                    sound(primitive(u))?;
                    total = add(total, u, 1. / n as f64);
                    if matches!(mode, "split" | "darcy") && (step == 25 * n / 8 || step == last) {
                        println!("cell {mode} {n} {step} {i} {} {} {}", u[0], u[1], u[2]);
                    }
                }
                let mut trace = [
                    pipe.probe(0.5)?,
                    pressure(*pipe.u.last().unwrap()),
                    pressure(pipe.u[0]),
                ];
                if i < 2 {
                    trace[2] = outlet(primitive(pipe.u[0]), BACK)?[2];
                }
                print!("state {mode} {n} {step} {i} {}", model.fastest * DT_DX);
                for x in total
                    .iter()
                    .chain(pipe.integrated.iter().flatten())
                    .chain(&trace)
                {
                    print!(" {x}");
                }
                print!(" {}", pipe.wall_impulse);
                if i < 2 {
                    print!(" {}", model.min_star[i]);
                }
                println!();
            }
        }
    }
    Ok(())
}

fn main() -> Check<()> {
    run(128, "mirror")?;
    for n in [64, 128, 256, 512] {
        run(n, "split")?;
        run(n, "darcy")?;
    }
    for n in [1024, 2048] {
        run(n, "tube")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_invalid_thermodynamics_and_incompatible_discharge() {
        let rest = [GAMMA, 0., 1.];
        assert!((outlet(rest, BACK).unwrap()[2] - (5_f64 / 6.).powi(7)).abs() < 1e-14);
        for back in [-1., 0., 0.3, f64::NAN] {
            assert!(outlet(rest, back).is_err());
        }
        for state in [
            [1., 0., 0.],
            [-1., 0., 1.],
            [1., f64::NAN, 1.],
            [GAMMA, -1., 1.],
            [GAMMA, 1., 1.],
        ] {
            assert!(outlet(state, BACK).is_err());
        }
        assert!(Pipe::new(64).probe(PROBES[0] / L).is_err());
    }

    #[test]
    fn drag_preserves_total_energy_and_accounts_for_impulse() {
        let mut pipe = Pipe::new(1);
        let start = conservative([1., -0.5, 1.]);
        pipe.u[0] = start;
        pipe.brake(1, 0.0408);
        let end = pipe.u[0];
        assert_eq!([start[0], start[2]], [end[0], end[2]]);
        assert!(end[1] > start[1] && end[1] < 0.);
        assert!(pressure(end) > pressure(start));
        assert!((end[1] - start[1] - pipe.wall_impulse).abs() < 1e-14);
    }

    #[test]
    fn symmetric_splitter_with_reflection() {
        run(128, "mirror").unwrap();
    }
}
