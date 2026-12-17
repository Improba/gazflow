import type {
  CapacityResponse,
  ContingencyResponse,
  NovaResponse,
  SteadyResponse,
} from 'src/services/apiV2';

type Verdict = NovaResponse['outcome']['verdict'];
type Outage = ContingencyResponse['cases'][number]['outage'];
type Line = { label: string; value: string; detail?: string };
type Summary = { title: string; lines: Line[]; limit?: string };

const equipment: Record<Outage['kind'], string> = {
  pipe: 'Conduite',
  valve: 'Vanne',
  regulator: 'Régulateur',
  station: 'Station',
  machine: 'Machine',
  entry: 'Entrée',
};

const hydraulicLimits: Record<Exclude<SteadyResponse['status'], 'converged'>, string> = {
  not_converged: 'Calcul hydraulique non convergé.',
  ill_posed: 'Calcul hydraulique mal posé.',
};

const pct = new Intl.NumberFormat('fr-FR', { style: 'percent', maximumSignificantDigits: 8 });

function object(value: unknown): Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value)
    ? value as Record<string, unknown>
    : {};
}

function field(value: unknown): string | undefined {
  return typeof value === 'string' && value.trim().length ? value : undefined;
}

function verdict(value: unknown): Verdict | undefined {
  const result = object(value);
  switch (result.verdict) {
    case 'feasible':
      return field(result.replay_run_id) ? 'feasible' : undefined;
    case 'infeasible':
      return (result.proof_kind === 'mass_balance' || result.proof_kind === 'disconnected_exit')
        && field(result.reason) ? 'infeasible' : undefined;
    case 'not_found':
      return 'not_found';
  }
}

function verdictLabel(label: string, value: unknown): Line {
  const result = object(value);
  switch (verdict(result)) {
    case 'feasible':
      return {
        label,
        value: 'Point vérifié par rejeu',
        ...(Array.isArray(result.out_of_service) && result.out_of_service.length
          ? { detail: 'Le rejeu comporte des zones hors service.' }
          : {}),
      };
    case 'infeasible':
      return {
        label,
        value: 'Infaisabilité établie dans ce scénario',
        detail: result.proof_kind === 'mass_balance'
          ? 'Bilan de masse incompatible.'
          : 'Sortie déconnectée.',
      };
    case 'not_found':
      return { label, value: 'Recherche sans point vérifié', detail: 'Faisabilité indéterminée.' };
    default:
      return { label, value: 'Verdict indisponible' };
  }
}

function fraction(value: unknown): value is NonNullable<CapacityResponse['verified_fraction']> {
  return typeof value === 'number' && Number.isFinite(value) && value >= 0;
}

function capacity(report: Record<string, unknown>): Summary {
  const exit = field(report.exit_id);
  const title = exit ? `Capacité de la sortie ${exit}` : 'Capacité de soutirage';
  const trials = (Array.isArray(report.trials) ? report.trials : []).map(object);
  const verified = report.verified_fraction;
  const lower = fraction(verified)
    && trials.some(trial => trial.fraction === verified && verdict(trial.outcome) === 'feasible')
    ? verified : undefined;
  const rejected = trials
    .filter(trial => verdict(trial.outcome) === 'infeasible')
    .map(trial => trial.fraction)
    .filter(fraction);
  const upper = rejected.length ? Math.min(...rejected) : undefined;
  const unresolved = trials.filter(trial => verdict(trial.outcome) === 'not_found').length;
  const lines = [{
    label: 'Part du soutirage nominal vérifiée',
    value: lower !== undefined ? pct.format(lower) : 'Aucune fraction vérifiée dans ce rapport',
  }];
  if (upper !== undefined) {
    lines.push({ label: 'Plus petit essai prouvé infaisable', value: pct.format(upper) });
  }
  if (unresolved) {
    lines.push({ label: 'Essais à la faisabilité indéterminée', value: String(unresolved) });
  }
  return {
    title,
    lines,
    limit: lower !== undefined && upper !== undefined && lower > upper
      ? 'Les essais montrent une faisabilité non monotone. Aucun encadrement du maximum.'
      : 'Résultats limités aux soutirages testés dans ce scénario.',
  };
}

function outageLabel(value: unknown): string {
  const outage = object(value);
  const id = field(outage.id);
  const kind = field(outage.kind);
  if (!id || !kind || !Object.hasOwn(equipment, kind)) return 'Indisponibilité non identifiée';
  const station = kind === 'machine' ? field(outage.station_id) : undefined;
  return `${equipment[kind as Outage['kind']]} ${station ? `${station} / ` : ''}${id}`;
}

function contingency(report: Record<string, unknown>): Summary {
  const fixed = report.mode === 'fixed_controls';
  const adjustable = report.mode === 'adjustable_controls';
  const title = fixed ? 'Commandes maintenues'
    : adjustable ? 'Commandes réajustables' : 'Indisponibilités N-1';
  if ((!fixed && !adjustable) || !Array.isArray(report.cases) || !report.cases.length) {
    return { title, lines: [{ label: 'Cas d’indisponibilité', value: 'Résultats indisponibles' }] };
  }
  const lines = report.cases.map(item => {
    const subcase = object(item);
    const line = verdictLabel(
      outageLabel(subcase.outage),
      fixed ? subcase.contract_check : subcase.adjustable_result,
    );
    const steady = object(subcase.fixed_result).status;
    const hydraulic = fixed && (steady === 'not_converged' || steady === 'ill_posed')
      ? hydraulicLimits[steady] : undefined;
    const islands = Array.isArray(subcase.islands) && subcase.islands.length > 1
      ? `${subcase.islands.length} zones déconnectées entre elles.`
      : undefined;
    const detail = [line.detail, hydraulic, islands].filter(Boolean).join(' ');
    return { ...line, detail };
  });
  return { title, lines, limit: 'Résultats valables pour les indisponibilités et les hypothèses étudiées.' };
}

export function outcomeLabel(kind: string, value: unknown): Summary | undefined {
  const report = object(value);
  switch (kind) {
    case 'comparison':
      return {
        title: 'Comparaison des nominations',
        lines: [
          verdictLabel('Première nomination', object(report.first).outcome),
          verdictLabel('Seconde nomination', object(report.second).outcome),
        ],
        limit: 'Résultats valables pour les nominations et les hypothèses étudiées.',
      };
    case 'capacity':
      return capacity(report);
    case 'contingency':
      return contingency(report);
  }
}
