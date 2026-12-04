//! Shared uniform partition of a pipe, with two distinct terminal points.

use crate::elements::pipe::ElementError;

/// A uniform pipe partition along the declared orientation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PipeMesh {
    length_m: f64,
    elevation_change_m: f64,
    cells: usize,
}

impl PipeMesh {
    /// Creates one or more cells with at most the requested length if a limit is supplied.
    pub fn new(
        length_m: f64,
        elevation_change_m: f64,
        max_cell_length_m: Option<f64>,
    ) -> Result<Self, ElementError> {
        if !length_m.is_finite() || length_m <= 0.0 {
            return Err(ElementError::InvalidParameter("pipe length"));
        }
        if !elevation_change_m.is_finite() || elevation_change_m.abs() > length_m {
            return Err(ElementError::InvalidParameter("pipe elevation change"));
        }
        let count = if let Some(maximum) = max_cell_length_m {
            if !maximum.is_finite() || maximum <= 0.0 {
                return Err(ElementError::InvalidParameter("maximum cell length"));
            }
            (length_m / maximum).ceil().max(1.0)
        } else {
            1.0
        };
        if count >= usize::MAX as f64 {
            return Err(ElementError::InvalidParameter("pipe mesh cell count"));
        }
        Ok(Self {
            length_m,
            elevation_change_m,
            cells: count as usize,
        })
    }

    pub fn cell_count(self) -> usize {
        self.cells
    }

    pub fn point_count(self) -> usize {
        self.cells + 1
    }

    pub fn cell_length_m(self) -> f64 {
        self.length_m / self.cells as f64
    }

    pub fn cell_elevation_change_m(self) -> f64 {
        self.elevation_change_m / self.cells as f64
    }
}
