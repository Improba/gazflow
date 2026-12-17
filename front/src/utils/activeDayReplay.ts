import type { NetworkDocument, StudyMatchReport, StudyMatchRequest, TransientRequest } from '../services/apiV2';
import { activeDayDraft, dayLabels, type ActiveDayBundle, type ActiveDayDraft, type DayVariant } from './activeDay';

type ActiveDay = NonNullable<ActiveDayDraft['activeDay']>;
type PortableRequest = StudyMatchRequest['candidates'][number];
type Candidate = { day: ActiveDay; request: PortableRequest };

export function replayCandidates(data: ActiveDayBundle, document: NetworkDocument): Candidate[] {
  if (!data.fileDigest || !/^[a-f0-9]{64}$/.test(data.fileDigest)) {
    throw new Error('Vérifier l’empreinte du fichier de journées avant de rechercher la variante.');
  }
  if (!data.studies.some(study => study.network_sha256 === document.network_sha256
      && study.size === document.network.nodes.length)) {
    throw new Error('La révision archivée ne correspond à aucune journée de ce fichier.');
  }
  return (Object.keys(dayLabels) as DayVariant[]).map(variant => {
    const { activeDay: day } = activeDayDraft(data, document, variant);
    const request: PortableRequest & { network_id?: string; calendar_origin?: TransientRequest['calendar_origin'] } = {
      ...day.request,
    };
    delete request.network_id;
    delete request.calendar_origin;
    return { day, request };
  });
}

export function uniqueReplayDay(candidates: Candidate[], report: StudyMatchReport, revision: string): ActiveDay {
  if (!report || report.network_sha256 !== revision) throw new Error('La révision vérifiée diffère de celle du rejeu.');
  const { matches } = report;
  if (!Array.isArray(matches) || new Set(matches).size !== matches.length
      || matches.some(i => !Number.isInteger(i) || i < 0 || !candidates[i] || candidates[i].day.hash !== revision)) {
    throw new Error('La réponse de comparaison est incohérente.');
  }
  if (!matches.length) throw new Error('Aucune variante ne correspond aux entrées du dossier.');
  if (matches.length > 1) throw new Error('Identification ambiguë. Plusieurs variantes ont ces entrées.');
  return candidates[matches[0]].day;
}
