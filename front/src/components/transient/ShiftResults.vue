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
        {{ report.pending }} message(s) en attente d’acquittement.
      </div>
      <div class="stats">
        <div><strong>{{ report.rows.length }} / {{ report.cycles }}</strong>Messages reçus</div>
        <div><strong>{{ report.alerts }}</strong>Minutes en alerte</div>
        <div><strong>{{ report.ambiguous }}</strong>Dont zone incertaine</div>
        <div><strong>{{ report.abstentions }}</strong>Minutes indéterminées</div>
      </div>
      <details :open="hasRegisterChecks" class="q-mt-md text-body2">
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
        <span class="text-caption text-grey-4">{{ rows.length }} ligne(s)</span>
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
                <div v-for="note in r.other" :key="note" class="text-caption text-amber-3">{{ note }}</div>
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
              <td :title="utc(r.received)">{{ r.delay.toLocaleString('fr-FR') }} s</td>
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
function utc(ms: number) {
  return new Date(ms).toISOString().replace('T', ' ').replace(/(\.000)?Z$/, '');
}
</script>
<style scoped>
.shift { min-width: 0; }
.stats { display: grid; grid-template-columns: repeat(auto-fit, minmax(136px, 1fr)); gap: .75rem; }
.stats > div { background: #193444; padding: 10px 12px; border-radius: 6px; font-size: .85rem; }
.stats strong { display: block; font-size: 1.4rem; font-variant-numeric: tabular-nums; }
.scroller { overflow: auto; max-height: 28rem; }
table { border-collapse: collapse; width: 100%; text-align: left; font-variant-numeric: tabular-nums; }
th, td { padding: .6rem .8rem; border-bottom: 1px solid #40505b; white-space: nowrap; }
th { position: sticky; top: 0; background: #183240; }
.register-cell { white-space: normal; min-width: 16rem; }
.register-checks { list-style: none; }
.register-checks li + li { margin-top: .35rem; }
code { overflow-wrap: anywhere; }
summary { cursor: pointer; }
</style>
