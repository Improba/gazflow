<template>
  <q-card flat bordered class="bg-dark text-grey-2 shift" data-testid="shift-review">
    <q-card-section>
      <div class="row items-center justify-between q-gutter-xs">
        <h2 class="text-h6 q-ma-none">Surveillance de deux tronçons</h2>
        <span class="text-caption text-cyan-3">Rejeu synthétique · lecture locale</span>
      </div>
      <p class="text-grey-4 text-body2 q-mt-sm">
        Un écart de bilan peut aussi provenir des instruments. Aucune commande n’est envoyée.
      </p>
      <div v-if="!report.complete || report.pending" role="status" class="text-amber-3 q-mb-md">
        {{ report.complete ? 'Fin du scénario.' : 'Rejeu partiel.' }}
        {{ report.pending }} {{ report.pending > 1 ? 'messages' : 'message' }} en attente d’acquittement.
      </div>
      <div class="stats">
        <div><strong>{{ report.rows.length }} / {{ report.cycles }}</strong>Messages reçus</div>
        <div><strong>{{ report.alerts }}</strong>Minutes en alerte</div>
        <div><strong>{{ report.ambiguous }}</strong>Dont zone incertaine</div>
        <div><strong>{{ report.abstentions }}</strong>Minutes indéterminées</div>
      </div>
      <section class="coverage q-mt-md text-body2" data-testid="shift-coverage" aria-label="Disponibilité des bilans">
        <h3 class="text-subtitle2 q-ma-none">Disponibilité des bilans de masse</h3>
        <template v-if="report.coverage?.total">
          <p class="q-mb-sm" :class="report.coverage.minutes ? 'text-amber-3' : 'text-grey-3'">
            {{ report.coverage.minutes }} min sur {{ report.coverage.total }} sans bilan sur au moins un tronçon.
          </p>
          <div class="stats">
            <div v-for="gap in report.coverage.gaps" :key="gap.label">
              <b>{{ gap.label }} · {{ gap.minutes }} min sans bilan</b>
              <div v-if="gap.minutes" class="text-caption">Plus longue interruption · {{ gap.longest }} min</div>
            </div>
          </div>
          <details v-if="report.coverage.minutes" class="q-mt-sm">
            <summary>Voir les interruptions par tronçon</summary>
            <p class="text-caption q-mb-xs">Première et dernière clôtures UTC incluses.</p>
            <template v-for="gap in report.coverage.gaps" :key="gap.label">
              <div v-for="window in gap.windows" :key="window.start" class="window">
                {{ gap.label }} · {{ utc(window.start) }}<span v-if="window.end !== window.start"> à {{ utc(window.end) }}</span>
                · {{ window.minutes }} min
              </div>
            </template>
          </details>
        </template>
        <p v-else class="q-mb-xs">Durée sans bilan inconnue pour ce relevé.</p>
        <p class="text-caption q-ma-none q-mt-xs text-grey-4">
          Première clôture exclue pour amorçage. Un bilan manquant peut masquer une perte.
          {{ report.unseen }} {{ report.unseen > 1 ? 'cycles' : 'cycle' }} sans reçu ·
          {{ report.late }} {{ report.late > 1 ? 'réceptions' : 'réception' }} après 60 s.
        </p>
        <p v-if="hasMeterDiscrepancies" class="text-caption q-ma-none q-mt-xs text-grey-4">
          L’écart affiché tient compte de la variation de stock. Vérifier les mesures de débit,
          les stocks et les index sur la minute signalée et la précédente.
        </p>
      </section>
      <details data-testid="shift-registers" :open="hasRegisterChecks" class="q-mt-md text-body2">
        <summary>
          Contrôle des index de compteur
          <span v-if="hasRegisterChecks" class="text-cyan-3">
            · {{ indexIssues }} min à examiner sur {{ report.rows.length }}
          </span>
        </summary>
        <p v-if="hasRegisterChecks" class="text-grey-4 q-mt-xs q-mb-none">
          La variation d’index en kg est comparée à la masse déduite du débit moyen sur la même minute.
          En cas d’accord entre les deux mesures, une perte physique reste possible.
        </p>
        <p v-else class="text-grey-4 q-mt-xs q-mb-none">
          Ce résultat ne fournit aucun contrôle d’index. La cohérence des index reste inconnue.
        </p>
      </details>
      <div class="row items-center justify-between q-mt-md">
        <q-checkbox v-model="review" label="Points à examiner uniquement" dark dense color="cyan-7" />
        <span class="text-caption text-grey-4">{{ rows.length }} {{ rows.length > 1 ? 'lignes' : 'ligne' }}</span>
      </div>
      <p class="text-caption text-grey-4 q-mt-sm">Délai entre la clôture de la minute et la première réception.
        Chaque ligne correspond à une minute, plusieurs alertes peuvent concerner le même événement.</p>
      <div v-if="rows.length" class="scroller" tabindex="0" role="region" aria-label="Messages de surveillance">
        <table>
          <thead>
            <tr>
              <th>Clôture UTC</th><th>Bilan</th><th>Tronçon à vérifier</th>
              <th v-if="hasRegisterChecks">Contrôle des index</th>
              <th>Délai</th><th>Plan à réception</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="r in rows" :key="r.issued">
              <td>{{ utc(r.issued) }}</td>
              <td :class="r.alert ? 'text-amber-3' : ''">{{ r.label }}
                <div v-if="r.unavailable?.length" class="text-caption text-amber-3">
                  {{ r.issued === report.rows[0].issued ? 'Amorçage' : 'Bilan indisponible · ' + unavailableLabel(r.unavailable) }}
                </div>
                <div v-for="note in r.other" :key="note" class="text-caption text-amber-3">{{ note }}</div>
                <div v-if="r.meterDiscrepancies" class="text-caption q-mt-xs" data-testid="shift-meter-discrepancies">
                  <span class="text-cyan-3 text-weight-medium">Écart persistant des débits, à vérifier</span>
                  <div v-for="entry in r.meterDiscrepancies" :key="entry.label" class="text-grey-4">
                    {{ entry.label }} · {{ signedFlow.format(entry.residual) }} ± {{ flow.format(entry.halfWidth) }} kg/s
                  </div>
                </div>
              </td>
              <td>{{ r.section ?? 'Non désigné' }}</td>
              <td v-if="hasRegisterChecks" class="register-cell">
                <ul class="register-checks q-ma-none q-pa-none">
                  <li v-for="check in groupChecks(r.registerChecks)" :key="check.status">
                    <span :class="registerTone[check.status]">
                      {{ registerCheckLabels[check.status] }} · {{ check.points }}
                    </span>
                    <div v-if="check.status !== 'consistent'" class="text-caption text-grey-4">
                      {{ registerExplanations[check.status] }}
                    </div>
                  </li>
                </ul>
              </td>
              <td :title="utc(r.received)" :class="r.delay > 60 ? 'text-amber-3' : ''">{{ r.delay.toLocaleString('fr-FR') }} s</td>
              <td>{{ r.plan }}</td>
            </tr>
          </tbody>
        </table>
      </div>
      <p v-else class="q-mt-sm">Aucun message à afficher.</p>
      <details class="q-mt-md text-caption text-grey-4">
        <summary>Journal et provenance</summary>
        <p>{{ report.restored }} actions relues sur {{ report.committed }} enregistrées.
          Les empreintes sont celles déclarées par le moteur. Cette vue ne vérifie pas le journal SQLite.</p>
        <div>Étude <code>{{ report.input }}</code></div>
        <div>Dernière action <code>{{ report.head }}</code></div>
      </details>
    </q-card-section>
  </q-card>
</template>
<script setup lang="ts">
import { computed, ref } from 'vue';
import { registerCheckLabels, registerPointLabels, type ShiftResult } from 'src/utils/shiftResults';
const props = defineProps<{ report: ShiftResult }>();
const review = ref(false);
const rows = computed(() => props.report.rows.filter(row => !review.value || row.review));
const hasRegisterChecks = computed(() => props.report.checkedPoints.length > 0);
const hasMeterDiscrepancies = computed(() => props.report.rows.some(row => row.meterDiscrepancies));
const flow = new Intl.NumberFormat('fr-FR', { maximumSignificantDigits: 5 });
const signedFlow = new Intl.NumberFormat('fr-FR', { maximumSignificantDigits: 5, signDisplay: 'exceptZero' });
type CheckList = ShiftResult['rows'][number]['registerChecks'];
const indexIssues = computed(() => props.report.rows.filter(row =>
  row.registerChecks?.some(check => check.status !== 'consistent')).length);

function groupChecks(checks: CheckList) {
  const order = ['conflict', 'unavailable', 'missing_meter', 'consistent'] as const;
  return order.flatMap(status => {
    const points = checks?.filter(check => check.status === status)
      .map(check => registerPointLabels[check.point]);
    return points?.length ? [{ status, points: points.join(', ') }] : [];
  });
}
const registerTone = {
  consistent: 'text-grey-4',
  unavailable: 'text-amber-3 text-weight-medium',
  conflict: 'text-red-3 text-weight-medium',
  missing_meter: 'text-amber-3 text-weight-medium',
};
const registerExplanations = {
  unavailable: 'Variation non calculable, par exemple si un relevé est absent, tardif ou réinitialisé.',
  conflict: 'La masse déduite de l’index contredit au moins une mesure disponible.',
  missing_meter: 'La comparaison nécessite une mesure de débit au même point.',
};
function unavailableLabel(ids: ('up' | 'down')[]) {
  return ids.map(id => id === 'up' ? 'amont' : 'aval').join(' et ');
}
function utc(ms: number) {
  return new Date(ms).toISOString().replace('T', ' ').replace(/(\.000)?Z$/, '');
}
</script>
<style scoped>
.shift { min-width: 0; }
.stats { display: grid; grid-template-columns: repeat(auto-fit, minmax(136px, 1fr)); gap: .75rem; }
.stats > div { background: #193444; padding: 10px 12px; border-radius: 6px; font-size: .85rem; }
.stats strong { display: block; font-size: 1.4rem; font-variant-numeric: tabular-nums; }
.coverage { border-left: 3px solid #53cdc2; padding-left: .85rem; }
.window { font-variant-numeric: tabular-nums; margin-top: .25rem; }
.scroller { overflow: auto; max-height: 28rem; }
table { border-collapse: collapse; width: 100%; text-align: left; font-variant-numeric: tabular-nums; }
th, td { padding: .6rem .8rem; border-bottom: 1px solid #40505b; white-space: nowrap; }
th { position: sticky; top: 0; background: #183240; }
th:last-child { white-space: normal; min-width: 6rem; }
td:nth-child(2) { white-space: normal; min-width: 10rem; }
.register-cell { white-space: normal; min-width: 14rem; }
.register-checks { list-style: none; }
.register-checks li + li { margin-top: .35rem; }
code { overflow-wrap: anywhere; }
summary { cursor: pointer; }
</style>
