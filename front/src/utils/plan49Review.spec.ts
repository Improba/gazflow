import { describe, expect, it } from 'vitest';
import { parsePlan49Review, readPlan49Review } from './plan49Review';

const sample = () => ({
  schema_version: 'gazflow-plan49-review/v1', status: 'checked', scope: 'gazlib40_r11_service_massique',
  network_sha256: '21bbca5c4da58dc920ce2e00a051ce7deef2d1fd1bafa348f884652a6674ad66',
  b14_sha256: 'f15912a3e934b39454fb33df8ed84be3dd886866efdc91c87a4572e4c20ca512',
  nomination_sha256: 'e21134e1bc9481d17f58a1af1b0b4a4f2551ffba0d6297411f5e6ac6a0bee56c',
  initial_sha256: '0'.repeat(64), journals_sha256: { inputs: '1'.repeat(64), first: '2'.repeat(64), second: '3'.repeat(64) },
  calendar: { zone: 'Europe/Paris', local_cutoff: '06:00', start_utc: '2025-10-25T04:00:00Z',
    j1_utc: '2025-10-26T05:00:00Z', end_utc: '2025-10-27T05:00:00Z', hours: [25, 24], decision_s: 90000, duration_s: 176400 },
  prefix: { prefix: '4'.repeat(64), end_s: 90000, steps: 300 },
  command: { station: 'compressorStation_4', configuration: 'config_1', machine: 'compressor_4',
    rpm: { A: [7000, 7000], B: [7000, 6500] }, ramp_end_s: 93600 },
  service: { clients: 29, client_hours: 1421, client_instants: 17052, requested_kg: 1000, max_mass_error_kg: 1e-8, max_flow_error_kg_s: 0 },
  opening_kg: 100, stock_delta_kg: 5,
  runs: { A: { accepted_steps: 588, final_kg: 101, boundary_kg: 1, residual_kg: 0,
    trace_sha256: '5'.repeat(64), schedule_sha256: 'a'.repeat(64), fuel_kg: [11, 13, 12] },
  B: { accepted_steps: 588, final_kg: 106, boundary_kg: 6, residual_kg: 0,
    trace_sha256: '6'.repeat(64), schedule_sha256: 'b'.repeat(64), fuel_kg: [10, 12, 11] } },
  cost: { status: 'unavailable', purchase_eur_per_kg: null as number | null, amount_eur: null as number | null,
    reason: 'price_and_supply_provenance_unavailable_at_pressure_anchor' },
});

const read = (value: unknown) => parsePlan49Review(JSON.stringify(value));

describe('lecture du rapport du 40 sur 49 h', () => {
  it('conserve les contrôles du service, les stocks signés et le changement d’heure', () => {
    const report = read(sample());
    expect(report.calendar).toMatchObject({ zone: 'Europe/Paris', cut: 90000, duration: 176400 });
    expect(report.stockDelta).toBe(5);
    expect(report.service).toMatchObject({ clients: 29, clientHours: 1421, clientInstants: 17052 });
    expect(report.b.trapezoid).toBe(11);
    const reverse = sample();
    reverse.runs.A.final_kg = 108;
    reverse.runs.A.boundary_kg = 8;
    reverse.stock_delta_kg = -2;
    expect(read(reverse).stockDelta).toBe(-2);
  });

  it('refuse la journée civile mal datée, la coupure déplacée et un préfixe incomplet', () => {
    const value = sample();
    value.calendar.j1_utc = '2025-10-26T04:00:00Z';
    expect(() => read(value)).toThrow('changement d’heure');
    const cut = sample();
    cut.calendar.decision_s = 86400;
    expect(() => read(cut)).toThrow('coupure');
    const prefix = sample();
    prefix.prefix.steps--;
    expect(() => read(prefix)).toThrow('Préfixe incomplet');
  });

  it('refuse la couverture incomplète et un écart de service excessif', () => {
    const value = sample();
    value.service.client_instants--;
    expect(() => read(value)).toThrow('Couverture');
    const errors = sample();
    errors.service.max_mass_error_kg = 1.1e-6;
    expect(() => read(errors)).toThrow('écarts du service');
  });

  it('refuse une différence de stock fabriquée et une fermeture incohérente du bilan', () => {
    const delta = sample();
    delta.stock_delta_kg++;
    expect(() => read(delta)).toThrow('différence de stock');
    const balance = sample();
    balance.runs.B.boundary_kg = -1;
    expect(() => read(balance)).toThrow('bilan massique');
  });

  it('refuse un montant inventé et un résultat sans provenance', () => {
    const cost = sample();
    cost.cost.amount_eur = 0;
    expect(() => read(cost)).toThrow('Déclaration de coût');
    const { initial_sha256: omitted, ...withoutOrigin } = sample();
    expect(omitted).toHaveLength(64);
    expect(() => read(withoutOrigin)).toThrow('incomplet');
  });

  it('lie le résultat aux octets reçus et refuse un rapport modifié même sans changement des valeurs', async () => {
    const raw = JSON.stringify(sample());
    const seal = new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(raw)));
    const sha256 = Array.from(seal, byte => byte.toString(16).padStart(2, '0')).join('');
    await expect(readPlan49Review(new Blob([raw]), sha256)).resolves.toMatchObject({ stockDelta: 5 });
    await expect(readPlan49Review(new Blob([raw + '\n']), sha256)).rejects.toThrow('diffère de l’empreinte');
  });
});
