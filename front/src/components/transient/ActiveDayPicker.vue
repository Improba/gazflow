<template>
  <div v-if="supported" class="col-12">
    <q-expansion-item v-model="expanded" dark class="day-panel" icon="model_training"
      label="Journées avec compression"
      :caption="applied ? 'B14 · ' + applied.label : 'B14 · nominal, pointe et indisponibilité sur 24 h'">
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
        <div v-if="problem" role="alert" class="text-amber-3 q-mt-sm">{{ problem }}</div>
        <div v-else-if="bundle" class="text-grey-4 text-caption q-mt-sm">
          Révision vérifiée. Le choix d’une variante remplace les réglages du formulaire.
        </div>
        <section v-if="applied" class="day-details q-mt-md" aria-live="polite">
          <div>
            <h3 class="text-subtitle1 q-my-none">Journée chargée · {{ applied.label }}</h3>
            <div class="text-body2">{{ applied.description }}</div>
            <p class="text-caption text-grey-4 q-mb-xs q-mt-xs">
              Pression de {{ number(applied.bar) }} bar abs à {{ applied.anchor }}.
              Compression commandée sur {{ applied.stations.join(', ') }}.
            </p>
            <p class="text-caption text-grey-4 q-mb-none">
              Gaz idéal à 288,15 K · TR-BDF2 · pas maximal de 300 s · mailles de 2 km au plus.
              Tous les pas acceptés sont publiés pour examiner les stations.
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
  dayLabels, activeDayDraft, readActiveDays, type ActiveDayBundle, type ActiveDayDraft,
  type DayVariant,
} from '../../utils/activeDay';

const props = defineProps<{
  network?: NetworkDocument;
  applied?: ActiveDayDraft['activeDay'];
  busy: boolean;
}>();
const emit = defineEmits<{ apply: [draft: ActiveDayDraft]; reset: [] }>();
const expanded = ref(false);
const file = shallowRef<File | null>(null);
const bundle = shallowRef<ActiveDayBundle>();
const error = ref('');
const reading = ref(false);
const supported = computed(() => !!props.applied || [11, 40, 135].includes(props.network?.network.nodes.length ?? 0));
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

async function open(next: File | null) {
  file.value = next;
  bundle.value = undefined;
  error.value = '';
  reading.value = !!next;
  if (!next) return;
  try {
    const data = await readActiveDays(next);
    if (file.value === next) bundle.value = data;
  } catch (failure) {
    if (file.value === next) error.value = failure instanceof Error ? failure.message : 'Lecture impossible.';
  } finally {
    if (file.value === next) reading.value = false;
  }
}

function load(variant: DayVariant) {
  if (!props.network || !bundle.value || props.busy) return;
  try {
    emit('apply', activeDayDraft(bundle.value, props.network, variant));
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
</style>
