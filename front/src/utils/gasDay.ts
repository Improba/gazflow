/** Civil boundary of a gas day and the offsets used to disambiguate its ends. */
export type GasDay = {
  date: string;
  cutoff: string;
  zone: string;
  startOffset?: string;
  endOffset?: string;
};
export type TimelineTime = number | { local: string; offset?: string };
type LocalInstant = { seconds: number; offset: string };
const secondsPerDay = 86_400;
const formatters = new Map<string, Intl.DateTimeFormat>();

function formatter(zone: string) {
  let format = formatters.get(zone);
  if (!format) {
    // Intl also accepts numeric offset identifiers; the form requires a named zone.
    if (!/^[A-Za-z][A-Za-z0-9_+-]*(\/[A-Za-z0-9_+-]+)*$/.test(zone)) {
      throw new Error('Choisir un nom de fuseau IANA.');
    }
    try {
      format = new Intl.DateTimeFormat('sv-SE', {
        timeZone: zone, calendar: 'iso8601', numberingSystem: 'latn', hourCycle: 'h23',
        year: 'numeric', month: '2-digit', day: '2-digit',
        hour: '2-digit', minute: '2-digit', second: '2-digit',
      });
    } catch {
      throw new Error(`Fuseau horaire inconnu : ${zone}.`);
    }
    formatters.set(zone, format);
  }
  return format;
}

function wallSeconds(local: string): number {
  const match = /^(\d{4}-\d{2}-\d{2})T(\d{2}:\d{2})(?::(\d{2}))?$/.exec(local);
  if (!match) throw new Error('Renseigner une date et une heure locales valides.');
  const canon = `${match[1]}T${match[2]}:${match[3] ?? '00'}`;
  const value = new Date(`${canon}Z`);
  if (!Number.isFinite(value.getTime()) || value.toISOString().slice(0, 19) !== canon) {
    throw new Error(`Date ou heure locale invalide : ${local}.`);
  }
  return value.getTime() / 1000;
}

function wallAt(format: Intl.DateTimeFormat, seconds: number): number {
  const parts = Object.fromEntries(format.formatToParts(seconds * 1000).map(part => [part.type, part.value]));
  return wallSeconds(`${parts.year.padStart(4, '0')}-${parts.month}-${parts.day}T${parts.hour}:${parts.minute}:${parts.second}`);
}

function offsetLabel(offset: number): string {
  const absolute = Math.abs(offset);
  const hh = String(Math.floor(absolute / 3600)).padStart(2, '0');
  const mm = String(Math.floor(absolute / 60) % 60).padStart(2, '0');
  const ss = absolute % 60;
  return `${offset < 0 ? '-' : '+'}${hh}:${mm}${ss ? `:${String(ss).padStart(2, '0')}` : ''}`;
}

/** Recover each actual offset on both sides of the civil time and check it by round trip. */
export function localCandidates(local: string, zone: string): LocalInstant[] {
  const localSecond = wallSeconds(local);
  const format = formatter(zone);
  const offsets = new Set<number>();
  // Named-zone offset regimes on each side of a transition persist much longer
  // than the sampling interval. A three-day window includes UTC dates on both sides.
  for (let h = -36; h <= 36; h += 3) {
    const utc = localSecond + h * 3600;
    offsets.add(wallAt(format, utc) - utc);
  }
  return [...offsets]
    .map(offset => ({ seconds: localSecond - offset, offset: offsetLabel(offset) }))
    .filter(candidate => wallAt(format, candidate.seconds) === localSecond)
    .sort((a, b) => a.seconds - b.seconds);
}

function resolveCivil(local: string, zone: string, offset?: string): LocalInstant {
  const choices = localCandidates(local, zone);
  if (!choices.length) throw new Error(`L’heure locale ${local} est absente dans ${zone}.`);
  if (choices.length > 1 && !offset) {
    throw new Error(`L’heure locale ${local} est répétée dans ${zone}. Choisir son décalage UTC.`);
  }
  const instant = offset ? choices.find(choice => choice.offset === offset) : choices[0];
  if (!instant) throw new Error(`Le décalage UTC ${offset} est incompatible avec ${local} dans ${zone}.`);
  return instant;
}

export function gasDayBounds(day: GasDay): { start: string; end: string } {
  const start = `${day.date}T${day.cutoff}`;
  const endDate = new Date((wallSeconds(start) + secondsPerDay) * 1000).toISOString().slice(0, 10);
  return { start, end: `${endDate}T${day.cutoff}` };
}

export function gasDayPeriod(day: GasDay) {
  const bounds = gasDayBounds(day);
  const start = resolveCivil(bounds.start, day.zone, day.startOffset);
  const end = resolveCivil(bounds.end, day.zone, day.endOffset);
  const duration = end.seconds - start.seconds;
  if (duration <= 0) throw new Error('La fin physique de la journée doit suivre son début.');
  return {
    duration, startSeconds: start.seconds,
    origin: {
      start_utc: new Date(start.seconds * 1000).toISOString().replace('.000Z', 'Z'),
      source: `Journée gazière déclarée le ${day.date} à ${day.cutoff} dans ${day.zone} (UTC${start.offset}).`,
    },
  };
}

export function physicalTime(time: TimelineTime, duration: number, day?: GasDay): number {
  let value: number;
  if (typeof time === 'number') value = time;
  else {
    if (!day) throw new Error('Définir une journée gazière pour saisir un instant civil.');
    value = resolveCivil(time.local, day.zone, time.offset).seconds - gasDayPeriod(day).startSeconds;
  }
  if (!Number.isFinite(value) || value < 0 || value > duration) {
    throw new Error('L’instant doit appartenir à la durée physique de la journée.');
  }
  return value;
}
