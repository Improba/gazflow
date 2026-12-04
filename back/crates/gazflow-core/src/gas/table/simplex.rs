//! Tensor-product evaluation of the Bernstein mixture and the spatial splines.

use super::{Fields, GridAxis, MAX_DEGREE, MAX_SOURCES, TableDerivatives, simplex_indices};

const MAX_TERMS: usize = (MAX_DEGREE as usize + 1) * (MAX_DEGREE as usize + 2) / 2;
const FACTORIALS: [f64; MAX_DEGREE as usize + 1] = {
    let mut result = [1.0; MAX_DEGREE as usize + 1];
    let mut i = 1;
    while i < result.len() {
        result[i] = result[i - 1] * i as f64;
        i += 1;
    }
    result
};
const RECIPROCALS: [f64; MAX_DEGREE as usize + 1] = {
    let mut result = [0.0; MAX_DEGREE as usize + 1];
    let mut i = 1;
    while i < result.len() {
        result[i] = 1.0 / i as f64;
        i += 1;
    }
    result
};
const HYDRAULIC_FIELDS: usize = 2;
// Each tile shares adjacent spline controls among four pressure cells.
const CELLS_PER_TILE: usize = 4;
const TILE_WIDTH: usize = CELLS_PER_TILE + 3;
type Tile = [f64; TILE_WIDTH];

#[derive(Debug)]
pub(super) struct SimplexKernel {
    tile_count: usize,
    tiles_per_row: usize,
    counts: [usize; 3],
    sources: usize,
    degree: usize,
    coefficients: Vec<Tile>,
}

impl SimplexKernel {
    pub(super) fn new(sources: usize, degree: u8, row_width: usize, grids: &[Vec<Fields>]) -> Self {
        let terms: [_; 3] = std::array::from_fn(|order| {
            let Some(degree) = degree.checked_sub(order as u8) else {
                return Vec::new();
            };
            simplex_indices(sources, degree)
        });
        let rows = grids[0].len() / row_width;
        let tiles_per_row = (row_width - 3).div_ceil(CELLS_PER_TILE);
        let tile_count = rows * tiles_per_row;
        let n = terms[0].len();
        let n1 = terms[1].len();
        let n2 = terms[2].len();
        let mut coefficients =
            Vec::with_capacity(tile_count * (8 * n + HYDRAULIC_FIELDS * (2 * n1 + 3 * n2)));
        let first = f64::from(degree);
        let second = first * (first - 1.0);
        for field in 0..8 {
            for tile in 0..tile_count {
                let t_row = tile / tiles_per_row;
                let p0 = tile % tiles_per_row * CELLS_PER_TILE;
                let value = |term: usize, p: usize| {
                    let p = p0 + p;
                    if p < row_width {
                        grids[term][t_row * row_width + p][field]
                    } else {
                        0.0
                    }
                };
                coefficients.extend((0..n).map(|term| std::array::from_fn(|p| value(term, p))));
                if field >= HYDRAULIC_FIELDS {
                    continue;
                }
                // Differentiation along xi−x0 yields finite coefficient differences
                // of successively lower Bernstein degrees, without division by xi.
                for direction in 1..=2 {
                    coefficients.extend(terms[1].iter().map(|term| {
                        if direction >= sources {
                            return [0.0; TILE_WIDTH];
                        }
                        let balance = shifted_index(sources, degree, *term, &[0]);
                        let positive = shifted_index(sources, degree, *term, &[direction]);
                        std::array::from_fn(|p| first * (value(positive, p) - value(balance, p)))
                    }));
                }
                for (i, j) in [(1, 1), (1, 2), (2, 2)] {
                    coefficients.extend(terms[2].iter().map(|term| {
                        if j >= sources {
                            return [0.0; TILE_WIDTH];
                        }
                        let balance = shifted_index(sources, degree, *term, &[0, 0]);
                        let a = shifted_index(sources, degree, *term, &[i, 0]);
                        let b = shifted_index(sources, degree, *term, &[j, 0]);
                        let both = shifted_index(sources, degree, *term, &[i, j]);
                        std::array::from_fn(|p| {
                            second
                                * ((value(both, p) - value(a, p))
                                    - (value(b, p) - value(balance, p)))
                        })
                    }));
                }
            }
        }
        Self {
            tile_count,
            tiles_per_row,
            counts: [n, n1, n2],
            sources,
            degree: usize::from(degree),
            coefficients,
        }
    }

    fn tile(&self, field: usize, p: usize, t: usize) -> &[Tile] {
        let [n, n1, n2] = self.counts;
        let hydraulic_width = n + 2 * n1 + 3 * n2;
        let tile = t * self.tiles_per_row + p / CELLS_PER_TILE;
        let (start, width) = if field < HYDRAULIC_FIELDS {
            (
                (field * self.tile_count + tile) * hydraulic_width,
                hydraulic_width,
            )
        } else {
            (
                HYDRAULIC_FIELDS * self.tile_count * hydraulic_width
                    + ((field - HYDRAULIC_FIELDS) * self.tile_count + tile) * n,
                n,
            )
        };
        &self.coefficients[start..start + width]
    }

    pub(super) fn values<const N: usize>(
        &self,
        p_axis: GridAxis,
        thermal: Option<GridAxis>,
        pressure: f64,
        temperature: f64,
        fractions: [f64; MAX_SOURCES],
        fields: [usize; N],
    ) -> [f64; N] {
        let basis = self.bases::<1>(fractions);
        let n = self.counts[0];
        let (p0, bp) = p_axis.differentiated_stencil(pressure);
        let (t0, bt, rows) = thermal.map_or((0, [[1.0, 0.0, 0.0]; 4], 1), |axis| {
            let (start, weights) = axis.differentiated_stencil(temperature);
            (start, weights, 4)
        });
        let offset = p0 % CELLS_PER_TILE;
        let p = bp.map(|weights| weights[0]);
        fields.map(|field| {
            let mut value = 0.0;
            for (ti, t) in bt[..rows].iter().enumerate() {
                let controls =
                    weighted_controls(&self.tile(field, p0, t0 + ti)[..n], &basis[0][..n], offset);
                value += t[0] * contract(controls, p);
            }
            value
        })
    }

    pub(super) fn hydraulics<const N: usize>(
        &self,
        p_axis: GridAxis,
        thermal: Option<GridAxis>,
        pressure: f64,
        temperature: f64,
        fractions: [f64; MAX_SOURCES],
        fields: [usize; N],
    ) -> [(f64, TableDerivatives); N] {
        let basis = self.bases::<3>(fractions);
        let weights = std::array::from_fn(|i| &basis[i][..self.counts[i]]);
        let (p0, bp) = p_axis.differentiated_stencil(pressure);
        if let Some(axis) = thermal {
            let (t0, bt) = axis.differentiated_stencil(temperature);
            fields.map(|field| {
                let mut total = [0.0; 15];
                for (ti, t) in bt.iter().enumerate() {
                    let row = self.pressure_moments(field, p0, t0 + ti, &bp, weights);
                    for i in 0..10 {
                        total[i] += t[0] * row[i];
                    }
                    total[10] += t[1] * row[0];
                    total[11] += t[1] * row[1];
                    total[12] += t[2] * row[0];
                    total[13] += t[1] * row[3];
                    total[14] += t[1] * row[4];
                }
                result(total, true)
            })
        } else {
            fields.map(|field| {
                let row = self.pressure_moments(field, p0, 0, &bp, weights);
                let mut total = [0.0; 15];
                total[..10].copy_from_slice(&row);
                result(total, false)
            })
        }
    }

    fn pressure_moments(
        &self,
        field: usize,
        p0: usize,
        t: usize,
        pressure: &[[f64; 3]; 4],
        weights: [&[f64]; 3],
    ) -> [f64; 10] {
        let [b, d1, d2] = weights;
        let tile = self.tile(field, p0, t);
        let offset = p0 % CELLS_PER_TILE;
        let [p, dp, dpp] = std::array::from_fn(|i| pressure.map(|basis| basis[i]));
        let value = weighted_controls(&tile[..b.len()], b, offset);
        let dx = weighted_controls(&tile[b.len()..][..d1.len()], d1, offset);
        let dy = weighted_controls(&tile[b.len() + d1.len()..][..d1.len()], d1, offset);
        let second = b.len() + 2 * d1.len();
        [
            contract(value, p),
            contract(value, dp),
            contract(value, dpp),
            contract(dx, p),
            contract(dy, p),
            contract(dx, dp),
            contract(dy, dp),
            contract(
                weighted_controls(&tile[second..][..d2.len()], d2, offset),
                p,
            ),
            contract(
                weighted_controls(&tile[second + d2.len()..][..d2.len()], d2, offset),
                p,
            ),
            contract(
                weighted_controls(&tile[second + 2 * d2.len()..][..d2.len()], d2, offset),
                p,
            ),
        ]
    }

    fn bases<const N: usize>(&self, fractions: [f64; MAX_SOURCES]) -> [[f64; MAX_TERMS]; N] {
        // Form x^k/k! and multiply each row by d!, avoiding a multinomial
        // coefficient load for every term. This also works when a fraction is zero.
        let [a, b, c] = fractions.map(|x| {
            let mut scaled = [1.0; MAX_DEGREE as usize + 1];
            for i in 1..=self.degree {
                scaled[i] = scaled[i - 1] * (x * RECIPROCALS[i]);
            }
            scaled
        });
        let mut bases = [[0.0; MAX_TERMS]; N];
        for (order, basis) in bases.iter_mut().enumerate() {
            let Some(degree) = self.degree.checked_sub(order) else {
                break;
            };
            let factorial = FACTORIALS[degree];
            if self.sources == 2 {
                for (value, (&a, &b)) in basis
                    .iter_mut()
                    .zip(a[..=degree].iter().rev().zip(&b[..=degree]))
                {
                    *value = factorial * a * b;
                }
            } else {
                let mut start = 0;
                for (i, &weight) in b[..=degree].iter().enumerate() {
                    let count = degree + 1 - i;
                    let end = start + count;
                    let scale = factorial * weight;
                    for (value, (&a, &c)) in basis[start..end]
                        .iter_mut()
                        .zip(a[..count].iter().rev().zip(&c[..count]))
                    {
                        *value = scale * a * c;
                    }
                    start = end;
                }
            }
        }
        bases
    }
}

fn shifted_index(
    sources: usize,
    degree: u8,
    mut index: [u8; MAX_SOURCES],
    shifts: &[usize],
) -> usize {
    for &direction in shifts {
        index[direction] += 1;
    }
    let b = usize::from(index[1]);
    let c = usize::from(index[2]);
    if sources == 2 {
        b
    } else {
        b * (2 * usize::from(degree) + 3 - b) / 2 + c
    }
}

#[inline(always)]
fn accumulate(controls: &mut [f64; 4], coefficients: &Tile, offset: usize, weight: f64) {
    let c = &coefficients[offset..][..4];
    controls[0] += c[0] * weight;
    controls[1] += c[1] * weight;
    controls[2] += c[2] * weight;
    controls[3] += c[3] * weight;
}

fn weighted_controls(coefficients: &[Tile], weights: &[f64], offset: usize) -> [f64; 4] {
    let (blocks, tail) = coefficients.as_chunks::<4>();
    let (weights, tail_weights) = weights.as_chunks::<4>();
    let (mut a, mut b, mut c, mut d) = ([0.0; 4], [0.0; 4], [0.0; 4], [0.0; 4]);
    for (coefficient, w) in blocks.iter().zip(weights) {
        accumulate(&mut a, &coefficient[0], offset, w[0]);
        accumulate(&mut b, &coefficient[1], offset, w[1]);
        accumulate(&mut c, &coefficient[2], offset, w[2]);
        accumulate(&mut d, &coefficient[3], offset, w[3]);
    }
    for (coefficient, &w) in tail.iter().zip(tail_weights) {
        accumulate(&mut a, coefficient, offset, w);
    }
    std::array::from_fn(|i| (a[i] + b[i]) + (c[i] + d[i]))
}

fn contract(controls: [f64; 4], spline: [f64; 4]) -> f64 {
    controls[0] * spline[0]
        + controls[1] * spline[1]
        + controls[2] * spline[2]
        + controls[3] * spline[3]
}

fn result(total: [f64; 15], thermal: bool) -> (f64, TableDerivatives) {
    let [value, p, pp, x, y, px, py, xx, xy, yy, t, pt, tt, tx, ty] = total;
    (
        value,
        TableDerivatives {
            pressure: p,
            temperature: thermal.then_some(t),
            mixture: [x, y],
            pressure_pressure: pp,
            pressure_temperature: thermal.then_some(pt),
            temperature_temperature: thermal.then_some(tt),
            pressure_mixture: [px, py],
            temperature_mixture: thermal.then_some([tx, ty]),
            mixture_mixture: [[xx, xy], [xy, yy]],
        },
    )
}
