// ODRÉ, profil des centrales du 14 mars 2025, Licence Ouverte 2.0.
// Producteur cité dans docs/testing/corpus/synthetic/odre/manifest.json.
// Reprise des facteurs publiés dans docs/testing/corpus/synthetic/odre/profils.csv.
export const odreNetworkHash = 'ad7ffbbf4642d7cb1a57a41a7e076323b99abca934cef047791082d368f8ff33';

export const centralRampFactors = [
  0.675762861172864, 0.3406772372355073, 0.008800381085863989, 0.01201891177350697,
  0.0076543266148698785, 0.001974731716484383, 1.7773277440962514, 1.8166739953210802,
  1.7927960687509312, 1.8338120151280712, 1.7189340541886056, 1.2661938674510196,
  1.1517092768041814, 1.016244347817033, 0.7798854559151545, 0.7414932953107982,
  0.7175402842100409, 1.096796638753169, 1.421858415357241, 1.4606410179468072,
  1.4525740749379017, 1.1949362292414896, 0.9279142542115562, 0.7857805149595743,
] as const;

export const odreModel = {
  model_options: { eos: 'ideal_gas', friction: 'nikuradse', convective_term: false },
  solver_options: { integrator: 'implicit_euler', step_control: { adaptive: false, max_seconds: 60 } },
  closure: {
    temperature_k: 288.15,
    mole_fractions: { CH4: 1 },
    max_cell_length_m: 1000,
    eos: { model: 'ideal_gas', cp_j_kg_k: 2200, specific_gas_constant_j_kg_k: 518 },
  },
} as const;
