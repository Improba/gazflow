import { computed, ref, shallowRef, watch, type Ref } from 'vue';
import { canEditStudies } from 'src/services/access';
import { apiV2, type NetworkDocument, type StudyMatchReport, type TransientResponse } from 'src/services/apiV2';
import { readActiveDays, type ActiveDay, type ActiveDayBundle } from 'src/utils/activeDay';
import { replayCandidates, uniqueReplayDay } from 'src/utils/activeDayReplay';
import { formatApiError } from 'src/utils/importError';
import type { ComparisonRun } from 'src/utils/transientComparison';

export interface OpenedRun {
  response: TransientResponse; run: ComparisonRun; server: boolean; archived?: boolean; document?: NetworkDocument;
}

/** Finds which B14 variant produced an archived server run, from the instruction file supplied by the user. */
export function useReplayDay(
  opened: Ref<OpenedRun | undefined>, pickerBundle: Ref<ActiveDayBundle | undefined>, busy: Ref<boolean>, lifetime: AbortSignal,
) {
  const archiveProfileFile = shallowRef<File | null>(null);
  const archiveBundle = shallowRef<ActiveDayBundle>();
  const recovered = shallowRef<{ runId: string; day: ActiveDay }>();
  const profileReading = ref(false);
  const profileError = ref('');
  const matchingDay = ref(false);
  const matchError = ref('');
  const matchAttempt = ref(0);
  const profileBundle = computed(() => archiveProfileFile.value ? archiveBundle.value : pickerBundle.value);
  const recoveredDay = computed(() => recovered.value?.runId === opened.value?.run.runId ? recovered.value?.day : undefined);

  watch([opened, profileBundle, canEditStudies, busy, matchAttempt], async ([run, bundle, canEdit, running], _, onCleanup) => {
    recovered.value = undefined;
    matchingDay.value = false;
    matchError.value = '';
    if (!run?.archived || !run.server || !bundle || !canEdit || running || lifetime.aborted) return;
    if (!run.document || run.document.network_sha256 !== run.run.networkHash) {
      matchError.value = 'La révision archivée est indisponible pour vérifier la variante.';
      return;
    }
    const check = new AbortController();
    onCleanup(() => check.abort());
    matchingDay.value = true;
    try {
      const batches = replayCandidates(bundle, run.document);
      const reports: StudyMatchReport[] = [];
      for (const candidates of batches) {
        reports.push(await apiV2.matchStudy(run.run.runId, {
          expected_network_sha256: run.run.networkHash, candidates: candidates.map(candidate => candidate.request),
        }, check.signal));
        if (check.signal.aborted) return;
      }
      recovered.value = { runId: run.run.runId, day: uniqueReplayDay(batches, reports, run.run.networkHash) };
    } catch (failure) {
      if (!check.signal.aborted) matchError.value = formatApiError(failure);
    } finally {
      if (!check.signal.aborted) matchingDay.value = false;
    }
  });

  async function readArchiveProfile(file: File | null) {
    archiveProfileFile.value = file;
    archiveBundle.value = undefined;
    profileError.value = '';
    profileReading.value = !!file;
    if (!file) return;
    try {
      const bundle = await readActiveDays(file);
      if (archiveProfileFile.value === file && !lifetime.aborted) archiveBundle.value = bundle;
    } catch (failure) {
      if (archiveProfileFile.value === file && !lifetime.aborted) profileError.value = formatApiError(failure);
    } finally {
      if (archiveProfileFile.value === file) profileReading.value = false;
    }
  }

  function forgetReplay() {
    recovered.value = undefined;
  }

  return {
    archiveProfileFile, profileReading, profileError, matchingDay, matchError, matchAttempt, recoveredDay,
    readArchiveProfile, forgetReplay,
  };
}
