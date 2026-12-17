//! Optional, bounded checks of homogeneous fluid properties (E03).
//! This service only evaluates the three tested GERG-2008 observables.
//! It cannot establish phase equilibrium or qualify a network or a machine.
use gazflow_core::{
    gas::{
        composition::{Component, Composition},
        eos::{Eos, EosError, Gerg2008},
    },
    units::{Pressure, Temperature},
};
use serde::Serialize;

/// Direct evaluation in SI mass units, retaining the state and the fluid identity.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Properties {
    pub fluid: Component,
    pub pressure_pa_abs: Pressure,
    pub temperature_k: Temperature,
    pub density_kg_m3: f64,
    pub cp_j_kg_k: f64,
    pub speed_of_sound_m_s: f64,
}

/// Rejections precede any EOS call except for an explicit failure of the EOS itself.
#[derive(Debug, thiserror::Error)]
pub enum Refusal {
    #[error("composition non couverte, hydrogène normal pur ou CO₂ pur requis")]
    Composition,
    #[error("{fluid:?} à {t} K et {p} Pa absolus, voisinage critique exclu")]
    NearCritical { fluid: Component, t: f64, p: f64 },
    #[error("{fluid:?} à {t} K et {p} Pa absolus, changement de phase non exclu")]
    PhaseRisk { fluid: Component, t: f64, p: f64 },
    #[error(
        "{fluid:?} à {t} K et {p} Pa absolus hors domaine E03 [{min_t}, {max_t}] K × [100000, {max_p}] Pa absolus"
    )]
    OutsideRange {
        fluid: Component,
        t: f64,
        p: f64,
        min_t: f64,
        max_t: f64,
        max_p: f64,
    },
    #[error("échec de GERG-2008 dans le domaine E03 : {0}")]
    Equation(#[from] EosError),
}

/// Evaluate only pure normal H₂ or pure CO₂ in the E03 test envelopes.
/// Exact composition equality prevents a trace constituent from silently disappearing.
/// No forced phase, table continuation or fallback to an ideal gas is available.
pub fn evaluate(
    composition: &Composition,
    pressure_pa_abs: Pressure,
    temperature_k: Temperature,
) -> Result<Properties, Refusal> {
    let t = temperature_k.kelvin();
    let p = pressure_pa_abs.pascals();
    // Rounded critical coordinates from the Leachman and Span-Wagner references.
    // These conservative exclusions do not predict a phase boundary.
    let (fluid, tc, pc, min_t, max_t, max_p) =
        if *composition == Composition::pure(Component::Hydrogen) {
            (Component::Hydrogen, 33.145, 1.2964e6, 250., 400., 21e6)
        } else if *composition == Composition::pure(Component::CarbonDioxide) {
            (
                Component::CarbonDioxide,
                304.1282,
                7.3773e6,
                260.,
                350.,
                1.1e6,
            )
        } else {
            return Err(Refusal::Composition);
        };
    if (t - tc).abs() <= 0.05 * tc && (p - pc).abs() <= 0.1 * pc {
        return Err(Refusal::NearCritical { fluid, t, p });
    }
    // CO₂: guard the solid region, then use lower bounds on the saturation
    // pressure at the triple point and 260 K. Reject ambiguity without a flash.
    let risk = if fluid == Component::CarbonDioxide {
        t < 216.6 || (t < 260. && p >= 500000.) || (t <= tc && p >= 2.4e6)
    } else {
        t <= tc
    };
    if risk {
        return Err(Refusal::PhaseRisk { fluid, t, p });
    }
    if !(min_t..=max_t).contains(&t) || !(100000.0..=max_p).contains(&p) {
        return Err(Refusal::OutsideRange {
            fluid,
            t,
            p,
            min_t,
            max_t,
            max_p,
        });
    }
    let v = Gerg2008
        .evaluate(pressure_pa_abs, temperature_k, composition)?
        .values;
    Ok(Properties {
        fluid,
        pressure_pa_abs,
        temperature_k,
        density_kg_m3: v.density_kg_m3,
        cp_j_kg_k: v.cp_j_kg_k,
        speed_of_sound_m_s: v.speed_of_sound_m_s,
    })
}
