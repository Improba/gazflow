<template>
  <div v-if="supported" class="col-12">
    <q-expansion-item v-model="expanded" dark class="day-panel" icon="model_training"
      label="Journées avec compression"
      :caption="applied ? applied.campaign + ' · ' + applied.label : 'Nominal, pointe et indisponibilité sur 24 h'">
      <div class="q-pa-md q-pt-sm">
        <p class="text-body2 q-mb-sm">
          Charger le fichier local du banc pour préparer les trois variantes du réseau sélectionné.
          Les scénarios sont synthétiques. Le calcul démarre uniquement sur demande.
        </p>
        <div class="row q-col-gutter-sm items-center">
          <q-file :model-value="file" accept=".b14" class="col-12 col-md" outlined dark dense clearable
            label="Fichier des journées (.b14)" :disable="busy" @update:model-value="open" />
          <div class="col-12 col-md-auto row q-gutter-xs">
            <q-btn v-for="(label, variant) in dayLabels" :key="variant" :label="label" no-caps
              type="button" :outline="applied?.variant !== variant" color="cyan-3"
              :text-color="applied?.variant === variant ? 'dark' : undefined"
              :disable="busy || reading || !bundle || !!problem" @click="load(variant)" />
          </div>
        </div>
        <div v-if="reading" class="text-caption q-mt-sm" role="status">Vérification des journées…</div>
        <div v-if="problem" role="alert" class="text-amber-3 q-mt-sm">
          {{ problem }}
          <div v-if="applied">La journée précédemment chargée reste affichée sous « Journée chargée ».</div>
        </div>
        <div v-else-if="bundle" class="text-grey-4 text-caption q-mt-sm">
          Révision vérifiée · {{ activeDayCampaign(bundle) }}.
          Le choix d’une variante remplace les réglages du formulaire.
        </div>
        <q-toggle v-if="applied && precisionAvailable" :model-value="applied.refinedSolver === true"
          label="Précision renforcée (tolérance relative 1e-10)" color="cyan-3" :disable="busy || reading"
          @update:model-value="changePrecision" />
        <section v-if="applied" class="day-details q-mt-md" aria-live="polite">
          <div>
            <h3 class="text-subtitle1 q-my-none">Journée chargée · {{ applied.label }}</h3>
            <div class="text-body2">{{ applied.description }}</div>
            <p v-if="applied.candidate" class="text-caption text-grey-4 q-my-xs">{{ applied.campaign }} · Réglage {{ applied.candidate }}</p>
            <p class="text-caption text-grey-4 q-mb-xs q-mt-xs">
              <span v-for="pressure in applied.pressures" :key="pressure.id" class="block">
                {{ pressure.id }} · Pression imposée {{ pressureLabel(pressure.hourlyPa) }}
              </span>
              <span v-for="station in stationCommands" :key="station.id" class="block" data-testid="b14-station-command">
                {{ station.id }} · {{ station.configuration }} · {{ station.setpoint }}
                <small v-if="station.fixed" class="block">Vitesses imposées par machine · {{ station.fixed }}</small>
              </span>
            </p>
            <p class="text-caption text-grey-4 q-mb-none">
              {{ modelDetails }}. Tous les pas acceptés sont demandés pour examiner les stations.
            </p>
          </div>
          <div class="curve">
            <div class="text-caption">Soutirage total demandé (kg/s)</div>
            <svg viewBox="0 0 300 82" role="img" aria-label="Profil de demande horaire, interpolé linéairement">
              <path d="M8 8 H292 M8 54 H292" stroke="#607d8b" stroke-dasharray="3 4" />
              <polyline :points="line" stroke="#80deea" fill="none" stroke-width="2.5" stroke-linejoin="round" />
              <text v-for="(hour, i) of [0, 6, 12, 18, 24]" :key="hour" :x="10 + 70 * i" y="75"
                text-anchor="middle" fill="#cfd8dc" font-size="11">{{ hour }} h</text>
            </svg>
            <div class="text-caption">De {{ number(min) }} à {{ number(max) }} kg/s</div>
          </div>
        </section>
        <q-expansion-item v-if="applied" dense dark class="q-mt-sm" label="Consignes horaires et provenance" icon="schedule">
          <div class="text-caption text-grey-4 q-mb-xs">
            Temps écoulé depuis le début de l’étude. Les consignes horaires sont interpolées linéairement.
            La pression imposée au réseau est une entrée de l’étude.
          </div>
          <div v-if="applied.fileDigest" class="text-caption q-mb-xs text-break">
            Fichier SHA-256 <code>{{ applied.fileDigest }}</code>
          </div>
          <q-markup-table flat bordered dense dark class="hourly-table">
            <caption class="table-caption">Consignes horaires B14</caption>
            <thead>
              <tr>
                <th scope="col">Heure</th><th scope="col">Soutirage demandé (kg/s)</th>
                <th v-for="pressure in applied.pressures" :key="pressure.id" scope="col">{{ pressure.id }} (bar abs)</th>
                <th v-for="speed in applied.stationSpeeds" :key="speed.id" scope="col">
                  {{ speed.id }} · {{ speed.machine }} (tr/min)
                </th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="(value, hour) in applied.withdrawal" :key="hour">
                <th scope="row">{{ hour }} h</th><td>{{ number(value) }}</td>
                <td v-for="pressure in applied.pressures" :key="pressure.id">{{ number(pressure.hourlyPa[hour] / 1e5) }}</td>
                <td v-for="speed in applied.stationSpeeds" :key="speed.id">{{ daySpeedRpm(speed.hourlyPerS[hour]) }}</td>
              </tr>
            </tbody>
          </q-markup-table>
        </q-expansion-item>
      </div>
    </q-expansion-item>
    <q-btn v-if="applied" flat no-caps type="button" :disable="busy" class="q-mt-xs" color="cyan-3"
      icon="edit" label="Quitter B14 et réinitialiser le formulaire" @click="emit('reset')" />
  </div>
</template>

<script lang="ts" setup>
import { computed, ref, shallowRef } from 'vue';
import type { NetworkDocument } from '../../services/apiV2';
import { number } from '../../utils/transientComparison';
import {
  activeDayCampaign, activeDayDraft, dayLabels, daySpeedRpm, readActiveDays, supportsActiveDayPrecision, type ActiveDayBundle, type ActiveDayDraft,
  type DayVariant,
} from '../../utils/activeDay';

const props = defineProps<{
  network?: NetworkDocument;
  applied?: ActiveDayDraft['activeDay'];
  busy: boolean;
}>();
const emit = defineEmits<{ apply: [draft: ActiveDayDraft]; reset: []; verified: [data: ActiveDayBundle | undefined] }>();
const expanded = ref(false);
const file = shallowRef<File | null>(null);
const bundle = shallowRef<ActiveDayBundle>();
const error = ref('');
const reading = ref(false);
const supported = computed(() => !!props.applied || [11, 40, 135].includes(props.network?.network.nodes.length ?? 0));
const precisionAvailable = computed(() => {
  const { network, applied } = props;
  const data = bundle.value;
  return !!(network && data && applied?.campaign === 'B14' && applied.hash === network.network_sha256
    && applied.fileDigest === data.fileDigest && supportsActiveDayPrecision(data, network));
});
const problem = computed(() => {
  if (error.value) return error.value;
  if (!props.network || !bundle.value) return '';
  return bundle.value.studies.some(s => s.network_sha256 === props.network?.network_sha256)
    ? '' : 'La révision du réseau sélectionné ne correspond à aucune des journées du fichier.';
});
const rates = computed(() => props.applied?.withdrawal ?? []);
const min = computed(() => Math.min(...rates.value));
const max = computed(() => Math.max(...rates.value));
const line = computed(() => rates.value.map((q, i) =>
  `${8 + i * 284 / 24},${54 - (q - min.value) * 46 / (max.value - min.value || 1)}`,
).join(' '));
const stationCommands = computed(() => {
  const day = props.applied;
  return Object.entries(day?.request.initial.conditions.stations ?? {}).flatMap(([id, control]) => {
    if (control.command !== 'in_service') return [];
    const planned = day?.stationSpeeds.find(speed => speed.id === id);
    return [{
      id, configuration: control.configuration_id,
      setpoint: planned
        ? `Vitesse programmée de ${planned.machine} · ${daySpeedRpm(planned.hourlyPerS[0])} tr/min au départ`
        : stationSetpoint(control.setpoint),
      fixed: Object.entries(control.fixed_machine_speed_per_s ?? {}).map(([machine, speed]) =>
        `${machine} ${number(speed * 60)} tr/min`).join(' · '),
    }];
  });
});
const modelDetails = computed(() => {
  const request = props.applied?.request;
  const solver = request?.solver_options;
  const step = solver?.step_control;
  const closure = request?.closure;
  const eos = closure?.eos.model === 'ideal_gas' ? 'Gaz idéal' : closure?.eos.model;
  return [
    eos && closure ? `${eos} à ${number(closure.temperature_k)} K` : undefined,
    solver?.integrator === 'tr_bdf2' ? 'TR-BDF2' : solver?.integrator,
    step?.max_seconds == null ? undefined : `pas maximal ${number(step.max_seconds)} s`,
    closure?.max_cell_length_m == null ? undefined : `mailles de ${number(closure.max_cell_length_m / 1000)} km au plus`,
    solver?.relative_tolerance == null ? undefined : `tolérance relative ${solver.relative_tolerance}`,
    solver?.continuity_tolerance == null ? undefined : `tolérance de continuité ${solver.continuity_tolerance}`,
  ].filter(Boolean).join(' · ');
});

function pressureLabel(values: number[]) {
  const minPa = Math.min(...values);
  const maxPa = Math.max(...values);
  return minPa === maxPa ? `de ${number(minPa / 1e5)} bar abs`
    : `de ${number(minPa / 1e5)} à ${number(maxPa / 1e5)} bar abs · ${number(values[0] / 1e5)} au départ`;
}

function stationSetpoint(point: { quantity: string; value: number; machine_id?: string }) {
  switch (point.quantity) {
    case 'speed_per_s': return `Vitesse de ${point.machine_id} à ${number(point.value * 60)} tr/min`;
    case 'inlet_pressure_pa_abs': return `Pression d’aspiration à ${number(point.value / 1e5)} bar abs`;
    case 'outlet_pressure_pa_abs': return `Pression de refoulement à ${number(point.value / 1e5)} bar abs`;
    case 'inlet_mass_flow_kg_s': return `Débit massique à l’entrée de ${number(point.value)} kg/s`;
    case 'pressure_ratio': return `Rapport de compression ${number(point.value)}`;
    default: return `${point.quantity} · ${number(point.value)}`;
  }
}

async function open(next: File | null) {
  if (props.applied?.refinedSolver) emit('reset');
  file.value = next;
  bundle.value = undefined;
  error.value = '';
  reading.value = !!next;
  emit('verified', undefined);
  if (!next) return;
  try {
    const data = await readActiveDays(next);
    if (file.value === next) {
      bundle.value = data;
      emit('verified', data);
    }
  } catch (failure) {
    if (file.value === next) error.value = failure instanceof Error ? failure.message : 'Lecture impossible.';
  } finally {
    if (file.value === next) reading.value = false;
  }
}

function changePrecision(refinedSolver: boolean) {
  if (props.applied && precisionAvailable.value) load(props.applied.variant, refinedSolver);
}

function load(variant: DayVariant, refinedSolver = props.applied?.refinedSolver === true) {
  if (!props.network || !bundle.value || props.busy) return;
  try {
    emit('apply', activeDayDraft(bundle.value, props.network, variant, refinedSolver));
  } catch (failure) {
    error.value = failure instanceof Error ? failure.message : 'Journée non disponible.';
  }
}
</script>

<style scoped>
.day-panel { border: 1px solid #455a64; background: #1d2b31; border-radius: 6px; }
.day-details { display: flex; flex-wrap: wrap; align-items: center; gap: 1rem; }
.day-details > :first-child { flex: 2 1 24rem; }
.curve { flex: 1 1 15rem; text-align: center; }
.curve svg { display: block; width: 100%; max-width: 24rem; margin-inline: auto; overflow: visible; }
.hourly-table :is(th, td) { text-align: left; }
.table-caption { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
.text-break { overflow-wrap: anywhere; }
</style>
