//! Compact tensor contractions for spline values and their gradient and Hessian.
//!
//! Pressure coefficients are consecutive. The other axes are contracted first so a
//! pressure vector stays lane-wise until the final dot products.

pub type AxisWeights = [[f64; 3]; 4];
pub type Jet = [f64; 15];

pub struct Stencil<'a, const Y: usize> {
    pub coefficients: &'a [f64],
    pub row: [usize; Y],
    pub x_stride: usize,
    pub t_stride: usize,
    pub p: AxisWeights,
    pub t: AxisWeights,
    pub x: AxisWeights,
    pub y: [[f64; 3]; Y],
}

#[inline]
pub fn cubic(u: f64, continuation: f64) -> AxisWeights {
    let v = 1.0 - u;
    let [u2, v2] = [u * u, v * v];
    let mut weights = [
        [v2 * v / 6.0, -0.5 * v2, v],
        [
            (4.0 - 6.0 * u2 + 3.0 * u2 * u) / 6.0,
            1.5 * u2 - 2.0 * u,
            3.0 * u - 2.0,
        ],
        [
            (1.0 + 3.0 * u + 3.0 * u2 - 3.0 * u2 * u) / 6.0,
            -1.5 * u2 + u + 0.5,
            1.0 - 3.0 * u,
        ],
        [u2 * u / 6.0, 0.5 * u2, u],
    ];
    if continuation != 0.0 {
        for w in &mut weights {
            w[0] += continuation * w[1];
            w[2] = 0.0;
        }
    }
    weights
}

trait Lane: Copy {
    fn zero() -> Self;
    fn repeat(value: f64) -> Self;
    fn read(value: &[f64; 4]) -> Self;
    fn madd(self, weight: Self, result: Self) -> Self;
    fn dot(self, weights: Self) -> f64;
}

impl Lane for [f64; 4] {
    #[inline]
    fn zero() -> Self {
        [0.0; 4]
    }
    #[inline]
    fn repeat(value: f64) -> Self {
        [value; 4]
    }
    #[inline]
    fn read(value: &[f64; 4]) -> Self {
        *value
    }
    #[inline]
    fn madd(self, weight: Self, result: Self) -> Self {
        std::array::from_fn(|i| self[i] * weight[i] + result[i])
    }
    #[inline]
    fn dot(self, weights: Self) -> f64 {
        let v = self.madd(weights, Self::zero());
        (v[0] + v[2]) + (v[1] + v[3])
    }
}

#[inline(always)]
fn contract<L: Lane, const Y: usize>(s: &Stencil<'_, Y>) -> Jet {
    let tw = s.t.map(|v| v.map(L::repeat));
    let xw = s.x.map(|v| v.map(L::repeat));
    let yw = s.y.map(|v| v.map(L::repeat));
    let mut out = [L::zero(); 10];
    for (iy, wy) in yw.into_iter().enumerate() {
        let mut plane = [L::zero(); 6];
        for (ix, wx) in xw.into_iter().enumerate() {
            let mut line = [L::zero(); 3];
            let line_start = s.row[iy] + ix * s.x_stride;
            for (it, wt) in tw.into_iter().enumerate() {
                let base = line_start + it * s.t_stride;
                let row = L::read(s.coefficients[base..base + 4].try_into().unwrap());
                line[0] = row.madd(wt[0], line[0]);
                line[1] = row.madd(wt[1], line[1]);
                line[2] = row.madd(wt[2], line[2]);
            }
            plane[0] = line[0].madd(wx[0], plane[0]);
            plane[1] = line[1].madd(wx[0], plane[1]);
            plane[2] = line[0].madd(wx[1], plane[2]);
            plane[3] = line[2].madd(wx[0], plane[3]);
            plane[4] = line[1].madd(wx[1], plane[4]);
            plane[5] = line[0].madd(wx[2], plane[5]);
        }
        out[0] = plane[0].madd(wy[0], out[0]);
        out[1] = plane[1].madd(wy[0], out[1]);
        out[2] = plane[2].madd(wy[0], out[2]);
        out[3] = plane[0].madd(wy[1], out[3]);
        out[4] = plane[3].madd(wy[0], out[4]);
        out[5] = plane[4].madd(wy[0], out[5]);
        out[6] = plane[1].madd(wy[1], out[6]);
        out[7] = plane[5].madd(wy[0], out[7]);
        out[8] = plane[2].madd(wy[1], out[8]);
        out[9] = plane[0].madd(wy[2], out[9]);
    }
    let [p, p1, p2] = std::array::from_fn(|i| L::read(&s.p.map(|w| w[i])));
    [
        out[0].dot(p),
        out[0].dot(p1),
        out[1].dot(p),
        out[2].dot(p),
        out[3].dot(p),
        out[0].dot(p2),
        out[1].dot(p1),
        out[2].dot(p1),
        out[3].dot(p1),
        out[4].dot(p),
        out[5].dot(p),
        out[6].dot(p),
        out[7].dot(p),
        out[8].dot(p),
        out[9].dot(p),
    ]
}

#[inline]
pub fn scalar<const Y: usize>(s: &Stencil<'_, Y>) -> Jet {
    contract::<[f64; 4], Y>(s)
}

#[cfg(target_arch = "x86_64")]
mod avx {
    use super::{Jet, Lane, Stencil, contract, contract_value};
    use std::arch::x86_64::*;

    // The only construction is in the feature-gated kernel below. All memory loads
    // use references to exactly four f64s, and an unaligned load is intentional.
    #[derive(Clone, Copy)]
    struct Avx(__m256d);

    impl Lane for Avx {
        #[inline(always)]
        fn zero() -> Self {
            unsafe { Self(_mm256_setzero_pd()) }
        }
        #[inline(always)]
        fn repeat(value: f64) -> Self {
            unsafe { Self(_mm256_set1_pd(value)) }
        }
        #[inline(always)]
        fn read(value: &[f64; 4]) -> Self {
            unsafe { Self(_mm256_loadu_pd(value.as_ptr())) }
        }
        #[inline(always)]
        fn madd(self, weight: Self, result: Self) -> Self {
            unsafe { Self(_mm256_fmadd_pd(self.0, weight.0, result.0)) }
        }
        #[inline(always)]
        fn dot(self, weights: Self) -> f64 {
            unsafe {
                let v = _mm256_mul_pd(self.0, weights.0);
                let pairs = _mm_add_pd(_mm256_castpd256_pd128(v), _mm256_extractf128_pd(v, 1));
                _mm_cvtsd_f64(_mm_add_sd(pairs, _mm_unpackhi_pd(pairs, pairs)))
            }
        }
    }

    /// # Safety
    /// The caller must verify AVX2 and FMA on this processor.
    #[target_feature(enable = "avx2,fma")]
    pub(super) unsafe fn evaluate<const Y: usize>(s: &Stencil<'_, Y>) -> Jet {
        contract::<Avx, Y>(s)
    }

    /// # Safety
    /// The caller must verify AVX2 and FMA on this processor.
    #[target_feature(enable = "avx2,fma")]
    pub(super) unsafe fn value<const Y: usize>(s: &Stencil<'_, Y>) -> f64 {
        contract_value::<Avx, Y>(s)
    }
}

#[inline]
pub fn evaluate<const Y: usize>(s: &Stencil<'_, Y>) -> Jet {
    #[cfg(target_arch = "x86_64")]
    if std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma") {
        // Both required features have just been verified on this processor.
        return unsafe { avx::evaluate(s) };
    }
    scalar(s)
}

#[inline(always)]
fn contract_value<L: Lane, const Y: usize>(s: &Stencil<'_, Y>) -> f64 {
    let tw = s.t.map(|v| L::repeat(v[0]));
    let xw = s.x.map(|v| L::repeat(v[0]));
    let mut result = L::zero();
    for (iy, wy) in s.y.iter().enumerate() {
        let mut plane = L::zero();
        for (ix, wx) in xw.into_iter().enumerate() {
            let start = s.row[iy] + ix * s.x_stride;
            let mut line = L::zero();
            for (it, wt) in tw.into_iter().enumerate() {
                let base = start + it * s.t_stride;
                let row = L::read(s.coefficients[base..base + 4].try_into().unwrap());
                line = row.madd(wt, line);
            }
            plane = line.madd(wx, plane);
        }
        result = plane.madd(L::repeat(wy[0]), result);
    }
    result.dot(L::read(&s.p.map(|w| w[0])))
}

pub fn value<const Y: usize>(s: &Stencil<'_, Y>) -> f64 {
    #[cfg(target_arch = "x86_64")]
    if std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma") {
        // Both required features have just been verified on this processor.
        return unsafe { avx::value(s) };
    }
    contract_value::<[f64; 4], Y>(s)
}
