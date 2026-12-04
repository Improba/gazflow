//! GasLib turbo characteristics and signed margins on the machine envelope.

use serde::Serialize;
use thiserror::Error;

use crate::network::{Compressor, CompressorKind, CompressorMeasurement};
use crate::real::Real;

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TurboLimit {
    #[error("minimum speed")]
    MinimumSpeed,
    #[error("maximum speed")]
    MaximumSpeed,
    #[error("surge")]
    Surge,
    #[error("choke")]
    Choke,
}

#[derive(Clone, Copy, Debug, Error, PartialEq)]
pub enum TurboError {
    #[error("invalid turbo data or state: {0}")]
    Invalid(&'static str),
    #[error("missing turbo data: {0}")]
    Missing(&'static str),
    #[error("speed is outside the sampled {0} line")]
    SampledBoundaryDomain(TurboLimit),
    #[error("outside the turbo envelope: {0}")]
    OutsideEnvelope(TurboLimit),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TurboMarginUnit {
    JoulesPerKilogram,
    CubicMetersPerSecond,
}

/// The value is positive on the admissible side of the declared boundary.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct TurboBoundaryMargin<R> {
    pub value: R,
    pub unit: TurboMarginUnit,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct TurboMargins<R> {
    pub minimum_speed_per_s: R,
    pub maximum_speed_per_s: R,
    pub surge: TurboBoundaryMargin<R>,
    pub choke: TurboBoundaryMargin<R>,
}

impl<R: Real> TurboMargins<R> {
    /// Returns the first violated constraint in speed, surge, choke order.
    pub fn violated_limit(&self) -> Option<TurboLimit> {
        [
            (self.minimum_speed_per_s, TurboLimit::MinimumSpeed),
            (self.maximum_speed_per_s, TurboLimit::MaximumSpeed),
            (self.surge.value, TurboLimit::Surge),
            (self.choke.value, TurboLimit::Choke),
        ]
        .into_iter()
        .find_map(|(margin, limit)| (margin.value() < 0.0).then_some(limit))
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct TurboPoint<R> {
    pub head_j_kg: R,
    pub efficiency: R,
    pub margins: TurboMargins<R>,
}

impl<R: Real> TurboPoint<R> {
    /// Requires a point that can be used to calculate power and discharge temperature.
    pub fn require_in_envelope(&self) -> Result<(), TurboError> {
        if let Some(limit) = self.margins.violated_limit() {
            return Err(TurboError::OutsideEnvelope(limit));
        }
        let efficiency = self.efficiency.value();
        let head = self.head_j_kg.value();
        if !(head.is_finite() && head >= 0.0 && efficiency > 0.0 && efficiency <= 1.0) {
            return Err(TurboError::Invalid("chart head or adiabatic efficiency"));
        }
        Ok(())
    }
}

/// A prepared GasLib turbo chart. Evaluation does not search for a rotation speed.
#[derive(Debug)]
pub struct TurboMap {
    speed_per_s: [f64; 2],
    head: [f64; 9],
    efficiency: [f64; 9],
    surge: Boundary,
    choke: Boundary,
}

impl TurboMap {
    pub fn new(compressor: &Compressor) -> Result<Self, TurboError> {
        let CompressorKind::Turbo {
            head_coefficients,
            efficiency_coefficients,
            surge_coefficients,
            choke_coefficients,
            choke_efficiency,
            characteristic,
            surge_line,
        } = &compressor.machine
        else {
            return Err(TurboError::Invalid("compressor kind"));
        };
        let [Some(lo), Some(hi)] = [
            compressor.speed_bounds_per_s.min,
            compressor.speed_bounds_per_s.max,
        ] else {
            return Err(TurboError::Missing("speed bounds"));
        };
        if !lo.is_finite() || !hi.is_finite() || lo <= 0.0 || hi < lo {
            return Err(TurboError::Invalid("speed bounds"));
        }
        let head =
            checked_coefficients(head_coefficients.as_deref().copied(), "head coefficients")?;
        let efficiency = checked_coefficients(
            efficiency_coefficients.as_deref().copied(),
            "efficiency coefficients",
        )?;
        let surge = if let Some(coefficients) = surge_coefficients {
            Boundary::Head(checked_coefficients(
                Some(*coefficients),
                "surge coefficients",
            )?)
        } else {
            Boundary::sampled(surge_line.iter().copied(), "surge measurements")?
        };
        let choke = if let Some(coefficients) = choke_coefficients {
            Boundary::Head(checked_coefficients(
                Some(*coefficients),
                "choke coefficients",
            )?)
        } else {
            let efficiency = choke_efficiency.ok_or(TurboError::Missing("choke line"))?;
            if !efficiency.is_finite() || efficiency <= 0.0 || efficiency > 1.0 {
                return Err(TurboError::Invalid("choke efficiency"));
            }
            Boundary::sampled(
                characteristic
                    .iter()
                    .copied()
                    .filter(|point| point.efficiency == Some(efficiency)),
                "choke efficiency isoline measurements",
            )?
        };
        Ok(Self {
            speed_per_s: [lo, hi],
            head,
            efficiency,
            surge,
            choke,
        })
    }

    /// The machine equation H_chart(Q₁,n) − H_required = 0, in J/kg.
    /// The rotation rate is an input unknown in revolutions per second.
    pub fn head_residual<R: Real>(
        &self,
        inlet_flow_m3_s: R,
        speed_per_s: R,
        required_head_j_kg: R,
    ) -> Result<R, TurboError> {
        check_chart_coordinates(inlet_flow_m3_s, speed_per_s)?;
        let head = self.head(inlet_flow_m3_s, speed_per_s);
        let residual = head - required_head_j_kg;
        if !residual.value().is_finite() {
            return Err(TurboError::Invalid("head residual"));
        }
        Ok(residual)
    }

    /// Evaluates the chart at suction volume flow and rotation rate. The signed
    /// margins can report trial points outside the operating envelope.
    pub fn evaluate<R: Real>(
        &self,
        inlet_flow_m3_s: R,
        speed_per_s: R,
    ) -> Result<TurboPoint<R>, TurboError> {
        check_chart_coordinates(inlet_flow_m3_s, speed_per_s)?;
        let head_j_kg = self.head(inlet_flow_m3_s, speed_per_s);
        let efficiency = biquadratic(&self.efficiency, inlet_flow_m3_s, speed_per_s);
        let [lo, hi] = self.speed_per_s.map(R::from_f64);
        let margins = TurboMargins {
            minimum_speed_per_s: speed_per_s - lo,
            maximum_speed_per_s: hi - speed_per_s,
            surge: self
                .surge
                .margin(TurboLimit::Surge, inlet_flow_m3_s, speed_per_s, head_j_kg)?,
            choke: self
                .choke
                .margin(TurboLimit::Choke, inlet_flow_m3_s, speed_per_s, head_j_kg)?,
        };
        if ![
            head_j_kg,
            efficiency,
            margins.surge.value,
            margins.choke.value,
        ]
        .into_iter()
        .all(|value| value.value().is_finite())
        {
            return Err(TurboError::Invalid("evaluated chart values"));
        }
        Ok(TurboPoint {
            head_j_kg,
            efficiency,
            margins,
        })
    }

    fn head<R: Real>(&self, flow: R, speed: R) -> R {
        R::from_f64(1000.0) * biquadratic(&self.head, flow, speed)
    }
}

fn check_chart_coordinates<R: Real>(flow: R, speed: R) -> Result<(), TurboError> {
    if [flow, speed]
        .iter()
        .all(|v| v.value().is_finite() && v.value() >= 0.0)
    {
        Ok(())
    } else {
        Err(TurboError::Invalid("suction volume flow or rotation rate"))
    }
}

fn checked_coefficients<const N: usize>(
    coefficients: Option<[f64; N]>,
    field: &'static str,
) -> Result<[f64; N], TurboError> {
    let coefficients = coefficients.ok_or(TurboError::Missing(field))?;
    if coefficients.iter().copied().all(f64::is_finite) {
        Ok(coefficients)
    } else {
        Err(TurboError::Invalid(field))
    }
}

#[derive(Debug)]
enum Boundary {
    Head([f64; 3]),
    SampledFlow(Vec<[f64; 2]>),
}

impl Boundary {
    fn sampled(
        points: impl Iterator<Item = CompressorMeasurement>,
        field: &'static str,
    ) -> Result<Self, TurboError> {
        let mut points: Vec<_> = points
            .map(|point| [point.speed_per_s, point.inlet_flow_m3_s])
            .collect();
        if points.is_empty() {
            return Err(TurboError::Missing(field));
        }
        if points
            .iter()
            .any(|[n, q]| !n.is_finite() || *n <= 0.0 || !q.is_finite() || *q < 0.0)
        {
            return Err(TurboError::Invalid(field));
        }
        points.sort_by(|a, b| a[0].total_cmp(&b[0]));
        if points.windows(2).any(|p| p[0][0] == p[1][0]) {
            return Err(TurboError::Invalid(field));
        }
        Ok(Self::SampledFlow(points))
    }

    fn margin<R: Real>(
        &self,
        limit: TurboLimit,
        flow: R,
        speed: R,
        head: R,
    ) -> Result<TurboBoundaryMargin<R>, TurboError> {
        let (value, unit) = match self {
            Self::Head(coefficients) => (
                R::from_f64(1000.0) * quadratic(coefficients.map(R::from_f64), flow) - head,
                TurboMarginUnit::JoulesPerKilogram,
            ),
            Self::SampledFlow(points) => (
                flow - interpolated_flow(points, speed, limit)?,
                TurboMarginUnit::CubicMetersPerSecond,
            ),
        };
        let value = if limit == TurboLimit::Surge {
            value
        } else {
            -value
        };
        Ok(TurboBoundaryMargin { value, unit })
    }
}

fn interpolated_flow<R: Real>(
    points: &[[f64; 2]],
    speed: R,
    limit: TurboLimit,
) -> Result<R, TurboError> {
    let n = speed.value();
    let last = points.len() - 1;
    if n < points[0][0] || n > points[last][0] {
        return Err(TurboError::SampledBoundaryDomain(limit));
    }
    if last == 0 {
        return Ok(R::from_f64(points[0][1]));
    }
    let right = points.partition_point(|point| point[0] < n).max(1);
    let [[n1, q1], [n2, q2]] = [points[right - 1], points[right]];
    Ok(R::from_f64(q1) + (speed - R::from_f64(n1)) * R::from_f64((q2 - q1) / (n2 - n1)))
}

/// GasLib stores a00,a01,a02,a10,...,a22 in the (Q,n) polynomial basis.
fn biquadratic<R: Real>(coefficients: &[f64; 9], flow: R, speed: R) -> R {
    let n_rpm = R::from_f64(60.0) * speed;
    let [a, b, c, d, e, f, g, h, i] = coefficients.map(R::from_f64);
    quadratic(
        [
            quadratic([a, b, c], n_rpm),
            quadratic([d, e, f], n_rpm),
            quadratic([g, h, i], n_rpm),
        ],
        flow,
    )
}

fn quadratic<R: Real>([a, b, c]: [R; 3], x: R) -> R {
    (c * x + b) * x + a
}
