<template>
  <q-page padding class="q-gutter-md">
    <h1 class="text-h5 q-mb-none">Transitoire v2</h1>
    <q-banner v-if="error" class="bg-red-10 text-red-1" role="alert">{{ error }}</q-banner>
    <q-card flat bordered class="bg-dark text-grey-2">
      <q-form @submit="run">
        <q-card-section class="row q-col-gutter-md">
          <q-select v-model="networkId" :options="networkIds" label="Réseau" dark outlined
            class="col-12 col-sm-6" :disable="busy" @update:model-value="chooseNetwork" />
          <q-select v-model="pressureNode" :options="nodeIds" label="Nœud à pression imposée" dark outlined
            class="col-12 col-sm-6" :disable="busy || !nodeIds.length" />
          <q-input v-model.number="pressureBar" type="number" step="any" min="0" label="Pression initiale"
            suffix="bar abs" dark outlined class="col-12 col-sm-4" :disable="busy" />
          <q-input v-model.number="duration" type="number" step="any" min="0" label="Durée"
            suffix="s" dark outlined class="col-12 col-sm-4" :disable="busy" />
          <q-input v-model.number="outputCount" type="number" step="1" min="1" :max="maxOutputCount"
            label="Résultats à conserver" placeholder="Tous les pas" stack-label clearable
            :hint="outputHint" dark outlined class="col-12 col-sm-4" :disable="busy" />
        </q-card-section>
        <q-card-section>
          <q-expansion-item label="Conditions initiales et profils" icon="tune">
            <q-input v-model="initialJson" type="textarea" label="Autres conditions initiales (JSON)" dark outlined
              :disable="busy" hint="Par exemple mass_injection_kg_s et stations. Les soutirages sont négatifs." />
            <q-input v-model="profilesJson" type="textarea" label="Profils aux frontières (JSON)" dark outlined
              :disable="busy" hint="Indiquer pressure_pa_abs ou mass_injection_kg_s, avec des instants en secondes." />
            <q-input v-model="modelJson" type="textarea" label="Modèle et recettes d’injection (JSON)"
              dark outlined :disable="busy" hint="Avec la thermique ou la qualité, fournir model_options, solver_options et closure." />
          </q-expansion-item>
        </q-card-section>
        <q-card-actions>
          <q-btn type="submit" icon="play_arrow" color="primary" label="Lancer le transitoire"
            :disable="!canRun || busy" :loading="busy" />
        </q-card-actions>
      </q-form>
    </q-card>

    <q-card v-if="ticket" flat bordered class="bg-dark text-grey-2">
      <q-card-section aria-live="polite">
        <div class="text-h6">{{ statusLabel }}</div>
        <div class="text-caption">
          Calcul {{ ticket.run_id }} · {{ steps.length }} {{ steps.length === 1 ? 'résultat' : 'résultats' }}
          <span v-if="terminal?.accepted_step_count != null">
            sur {{ terminal.accepted_step_count }} {{ terminal.accepted_step_count === 1 ? 'pas accepté' : 'pas acceptés' }}
          </span>
        </div>
        <div v-if="terminal?.last_accepted_time_s != null && terminal.status !== 'converged'">
          Dernier pas accepté à {{ format(terminal.last_accepted_time_s) }} s.
        </div>
        <div v-if="terminal?.reason" class="text-body2">{{ terminal.reason }}</div>
      </q-card-section>
      <q-card-section v-if="step">
        <q-slider v-if="steps.length > 1" v-model="stepIndex" :min="0" :max="steps.length - 1"
          :step="1" dark label :label-value="`${step.time_s} s`" aria-label="Pas transitoire accepté" />
        <p>Temps {{ format(step.time_s) }} s · Stock {{ format(step.linepack_kg) }} kg</p>
        <HydraulicResultsV2 :pressure="step.pressure_pa_abs" :temperature="step.temperature_k"
          :mass-flow="step.outlet_mass_flow_kg_s" :normal-flow="step.outlet_normal_flow_m3_s" outlet
          :reference="ticket.model_stamp.model_options.reference_conditions"
          :energy="step.outlet_energy_flow_w" :quality="step.quality?.node_properties" :modes="step.element_modes" :stations="step.compressor_stations" />
      </q-card-section>
      <q-card-actions v-if="terminal">
        <q-btn flat icon="download" label="Résultat JSON" @click="download(ticket.run_id)" />
      </q-card-actions>
    </q-card>
  </q-page>
</template>

<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue';
import HydraulicResultsV2 from 'src/components/HydraulicResultsV2.vue';
import {
  apiV2, connectTransient, type NetworkCatalog, type StreamTerminal, type StreamTicket,
  type TransientRequest, type TransientStep,
} from 'src/services/apiV2';
import { formatApiError } from 'src/utils/importError';
import { maxOutputCount, transientOutputs } from 'src/utils/transientOutputs';

type InitialConditions = Extract<TransientRequest['initial'], { method: 'steady' }>['conditions'];

const catalog = ref<NetworkCatalog>();
const networkId = ref<string>();
const nodeIds = ref<string[]>([]);
const pressureNode = ref<string>();
const pressureBar = ref(60);
const duration = ref(600);
const outputCount = ref<number | '' | null>(null);
const initialJson = ref('{}');
const profilesJson = ref('{}');
const modelJson = ref('');
const steps = ref<TransientStep[]>([]);
const stepIndex = ref(0);
const error = ref('');
const busy = ref(false);
const ticket = ref<StreamTicket>();
const terminal = ref<StreamTerminal>();
let socket: WebSocket | undefined;
let selection = 0;
const lifetime = new AbortController();

const networkIds = computed(() => catalog.value?.networks.map(item => item.id) ?? []);
const step = computed(() => steps.value[stepIndex.value]);
const outputHint = computed(() => {
  const count = outputCount.value;
  if (!count) return 'Laisser vide pour tous les pas ou saisir 1 pour l’état final.';
  if (count === 1) return 'État final uniquement.';
  if (!Number.isInteger(count) || count < 1 || count > maxOutputCount) return 'Entier de 1 à 10 000.';
  return duration.value > 0
    ? `Un résultat toutes les ${format(duration.value / count)} s, état final inclus.`
    : 'Résultats à intervalles réguliers, état final inclus.';
});
const canRun = computed(() => !!networkId.value && !!pressureNode.value && Number.isFinite(pressureBar.value) &&
  pressureBar.value > 0 && Number.isFinite(duration.value) && duration.value > 0);
const statusLabel = computed(() => {
  switch (terminal.value?.status) {
    case 'converged': return 'Intégration terminée';
    case 'not_converged': return 'Intégration non convergée';
    case 'ill_posed': return 'Problème mal posé';
    default: return busy.value ? 'Intégration en cours' : 'Flux interrompu';
  }
});
const numberFormat = new Intl.NumberFormat('fr-FR', { maximumFractionDigits: 3 });

function format(value: number): string {
  return numberFormat.format(value);
}

function parseObject<T extends object>(text: string, label: string): T {
  try {
    const value = JSON.parse(text);
    if (!value || Array.isArray(value) || typeof value !== 'object') throw new Error();
    return value as T;
  } catch {
    throw new Error(`${label} doit contenir un objet JSON.`);
  }
}

async function chooseNetwork(id: string) {
  const request = ++selection;
  pressureNode.value = undefined;
  nodeIds.value = [];
  try {
    const { network } = await apiV2.readNetwork(id, lifetime.signal);
    if (request === selection) nodeIds.value = network.nodes.map(node => node.id);
  } catch (failure) {
    if (request === selection && !lifetime.signal.aborted) error.value = formatApiError(failure);
  }
}

async function run() {
  if (!canRun.value || !networkId.value || !pressureNode.value || busy.value) return;
  busy.value = true;
  error.value = '';
  steps.value = [];
  stepIndex.value = 0;
  terminal.value = undefined;
  ticket.value = undefined;
  try {
    const conditions = parseObject<Partial<InitialConditions>>(initialJson.value, 'Les conditions initiales');
    const boundary_profiles = parseObject<TransientRequest['boundary_profiles']>(profilesJson.value, 'Le profil');
    const model = modelJson.value.trim()
      ? parseObject<Pick<TransientRequest, 'model_options' | 'solver_options' | 'closure' | 'injection_composition_knots' | 'injection_temperature_knots'>>(modelJson.value, 'Les options')
      : { preset: 'gaz_h' };
    const started = await apiV2.startTransient({
      ...model,
      ...transientOutputs(duration.value, outputCount.value),
      network_id: networkId.value,
      duration_s: duration.value,
      initial: {
        method: 'steady',
        conditions: {
          ...conditions,
          pressure_pa_abs: { ...conditions.pressure_pa_abs, [pressureNode.value]: pressureBar.value * 1e5 },
        },
      },
      boundary_profiles,
    }, lifetime.signal);
    if (lifetime.signal.aborted) return;
    ticket.value = started;
    socket = connectTransient(started, message => {
      if ('step' in message) {
        const following = stepIndex.value >= steps.value.length - 1;
        steps.value.push(message.step);
        if (following) stepIndex.value = steps.value.length - 1;
      } else {
        terminal.value = message;
        busy.value = false;
      }
    }, () => {
      if (lifetime.signal.aborted) return;
      error.value = 'Flux transitoire interrompu avant le message final.';
      busy.value = false;
    });
  } catch (failure) {
    if (!lifetime.signal.aborted) error.value = formatApiError(failure);
    busy.value = false;
  }
}

async function download(id: string) {
  try {
    const url = URL.createObjectURL(await apiV2.downloadRun(id, 'json'));
    const link = document.createElement('a');
    link.href = url;
    link.download = `${id}.json`;
    link.click();
    URL.revokeObjectURL(url);
  } catch (failure) {
    error.value = formatApiError(failure);
  }
}

onMounted(async () => {
  try {
    catalog.value = await apiV2.listNetworks(lifetime.signal);
    networkId.value = catalog.value.networks.find(item => item.recommended_demo)?.id ?? networkIds.value[0];
    if (networkId.value) await chooseNetwork(networkId.value);
  } catch (failure) {
    if (!lifetime.signal.aborted) error.value = formatApiError(failure);
  }
});

onUnmounted(() => {
  lifetime.abort();
  socket?.close();
});
</script>
