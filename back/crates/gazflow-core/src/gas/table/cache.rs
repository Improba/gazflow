//! Tables already built for an equation of state, shared between studies.

use super::*;

/// On-demand cache of immutable tables for a single EOS instance.
pub struct GasTableCache<E> {
    eos: E,
    tables: Vec<Arc<GasTable>>,
}

impl<E: Eos> GasTableCache<E> {
    /// Constructs an empty cache. Every distinct specification is built at most once while cached.
    pub fn new(eos: E) -> Self {
        Self {
            eos,
            tables: Vec::new(),
        }
    }

    /// Looks up a table or captures a newly sampled immutable table.
    pub fn get_or_build(&mut self, spec: &TableSpec) -> Result<Arc<GasTable>, TableError> {
        if let Some(table) = self.tables.iter().find(|table| {
            table.local.is_none() && table.local_thermal.is_none() && table.spec == *spec
        }) {
            return Ok(Arc::clone(table));
        }
        let table = Arc::new(GasTable::build(&self.eos, spec)?);
        self.tables.push(Arc::clone(&table));
        Ok(table)
    }

    /// Selects direct evaluation before the study if more than three sources are active.
    /// A returned table stays fixed for the duration of a solve.
    pub fn for_study(&mut self, spec: &TableSpec) -> Result<Option<Arc<GasTable>>, TableError> {
        if spec.sources.len() > MAX_SOURCES {
            return Ok(None);
        }
        self.get_or_build(spec).map(Some)
    }

    /// Number of successfully constructed entries.
    pub fn len(&self) -> usize {
        self.tables.len()
    }

    /// Whether this cache contains any entries.
    pub fn is_empty(&self) -> bool {
        self.tables.is_empty()
    }
}

impl GasTableCache<Gerg2008> {
    /// Gets or builds the explicitly selected CH₄/H₂/N₂ table at this exact temperature.
    pub fn get_or_build_local_ternary_isothermal(
        &mut self,
        temperature: Temperature,
    ) -> Result<Arc<GasTable>, TableError> {
        self.get_or_build_local_isothermal(temperature, &LocalSimplex::reference_sources())
    }

    /// Gets or builds a calibrated local table by ordered source recipes and exact temperature.
    pub fn get_or_build_local_isothermal(
        &mut self,
        temperature: Temperature,
        sources: &[Composition],
    ) -> Result<Arc<GasTable>, TableError> {
        if let Some(table) = self.tables.iter().find(|table| {
            table.local.is_some()
                && table.spec.temperature == TemperatureGrid::Isothermal(temperature)
                && table.spec.sources == sources
        }) {
            return Ok(Arc::clone(table));
        }
        let table = Arc::new(GasTable::build_local_isothermal(temperature, sources)?);
        self.tables.push(Arc::clone(&table));
        Ok(table)
    }

    /// Gets or builds a calibrated local thermal table by ordered sources and temperature axis.
    pub fn get_or_build_local_thermal(
        &mut self,
        temperature: GridAxis,
        sources: &[Composition],
    ) -> Result<Arc<GasTable>, TableError> {
        if let Some(table) = self.tables.iter().find(|table| {
            table.local_thermal.is_some()
                && table.spec.temperature == TemperatureGrid::Thermal(temperature)
                && table.spec.sources == sources
        }) {
            return Ok(Arc::clone(table));
        }
        let table = Arc::new(GasTable::build_local_thermal(temperature, sources)?);
        self.tables.push(Arc::clone(&table));
        Ok(table)
    }

    /// Selects and builds the GERG regime before a study starts, on the 1–250 bar axis.
    ///
    /// The default follows source count and temperature mode. Local calibration errors
    /// propagate to the caller, which can explicitly select another regime before solving.
    /// `None` on success denotes direct GERG evaluation.
    pub fn for_gerg_study(
        &mut self,
        sources: &[Composition],
        temperature: TemperatureGrid,
        requested: Option<EosEvaluation>,
    ) -> Result<Option<Arc<GasTable>>, TableError> {
        use EosEvaluation::*;
        let default = match (sources.len(), temperature) {
            (1, TemperatureGrid::Isothermal(_)) => PressureTable,
            (1, TemperatureGrid::Thermal(_)) => PressureTemperatureTable,
            (2, TemperatureGrid::Isothermal(_)) => LocalBinaryIsothermalTable,
            (3, TemperatureGrid::Isothermal(_)) => LocalTernaryIsothermalTable,
            (2..=3, TemperatureGrid::Thermal(_)) => CompositionTable,
            (4.., _) => Direct,
            _ => return Err(TableError::InvalidSimplex),
        };
        match (requested.unwrap_or(default), sources.len(), temperature) {
            (Direct, _, _) => Ok(None),
            (LocalBinaryIsothermalTable, 2, TemperatureGrid::Isothermal(t))
            | (LocalTernaryIsothermalTable, 3, TemperatureGrid::Isothermal(t)) => {
                self.get_or_build_local_isothermal(t, sources).map(Some)
            }
            (LocalBinaryThermalTable, 2, TemperatureGrid::Thermal(axis))
            | (LocalTernaryThermalTable, 3, TemperatureGrid::Thermal(axis)) => {
                self.get_or_build_local_thermal(axis, sources).map(Some)
            }
            (PressureTable, 1, TemperatureGrid::Isothermal(_))
            | (PressureTemperatureTable, 1, TemperatureGrid::Thermal(_))
            | (CompositionTable, 2..=3, _) => self
                .get_or_build(&TableSpec {
                    pressure: LocalSimplex::pressure_axis(),
                    temperature,
                    sources: sources.to_vec(),
                    simplex_degree: if sources.len() == 1 { 0 } else { 14 },
                })
                .map(Some),
            _ => Err(TableError::IncompatibleEvaluationRegime),
        }
    }
}
