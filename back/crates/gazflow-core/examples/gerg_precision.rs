//! Paired GERG density observations on a fixed grid, for check_inversion.py.
use aga8::{composition::Composition, gerg2008::Gerg2008 as AgaGerg};
use gazflow_core::{
    gas::{
        composition::Preset,
        eos::{Eos, Gerg2008},
    },
    units::{Pressure, Temperature},
};
use serde_json::json;

fn main() {
    for preset in [Preset::MethanePur, Preset::GazH] {
        let gas = preset.composition();
        let f = gas.fractions();
        assert!(f[10..].iter().all(|&x| x == 0.0));
        let mixture = Composition {
            methane: f[0],
            nitrogen: f[1],
            carbon_dioxide: f[2],
            ethane: f[3],
            propane: f[4],
            isobutane: f[5],
            n_butane: f[6],
            isopentane: f[7],
            n_pentane: f[8],
            hexane: f[9],
            ..Default::default()
        };
        for t in [265.0, 280.15, 305.15, 325.0, 345.15] {
            for kpa in [
                125, 1250, 2500, 3750, 6250, 7500, 8750, 12500, 17500, 22500,
            ] {
                let center = f64::from(kpa) * 1000.0;
                for p in [center.next_down(), center, center.next_up()] {
                    // Previous adapter: aga8, flag 0, direct conversion D * M.
                    let mut raw = AgaGerg::new();
                    raw.set_composition(&mixture).unwrap();
                    raw.t = t;
                    raw.p = p / 1000.0;
                    raw.density(0).unwrap();
                    let forward = raw.properties();
                    let current = Gerg2008
                        .evaluate(
                            Pressure::from_pascals(p).unwrap(),
                            Temperature::from_kelvin(t).unwrap(),
                            &gas,
                        )
                        .unwrap();
                    let pair = json!({
                        "preset": preset, "temperature_k": t, "pressure_pa": p,
                        "d_mol_l": raw.d, "m_g_mol": raw.mm, "forward_kpa": forward,
                        "raw_kg_m3": raw.d * raw.mm, "current_kg_m3": current.values.density_kg_m3,
                        "slope": current.density_gradient.pressure,
                    });
                    println!("{pair}");
                }
            }
        }
    }
}
