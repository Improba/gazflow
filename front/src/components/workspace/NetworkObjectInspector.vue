<template>
  <div v-if="adding || node || edge" class="object-inspector">
    <div class="row items-start justify-between q-gutter-y-xs q-mb-sm">
      <h3 class="text-subtitle1 q-my-none">
        {{ adding === 'node' ? 'Nouveau nœud' : adding === 'edge' ? 'Nouvel ouvrage' : node?.id ?? edge?.id }}
      </h3>
      <q-btn v-if="!adding && (node || edge)" flat dense icon="delete_outline"
        :label="node ? 'Retirer le nœud' : 'Débrancher l’ouvrage'" no-caps :disable="disabled"
        @click="emit('remove')" />
    </div>
    <q-banner v-if="error" dense class="bg-red-10 text-red-1 q-mb-sm" role="alert">{{ error }}</q-banner>
    <q-form v-if="adding === 'node' || node" @submit="applyNode">
      <div class="inspector-fields">
        <q-input v-model="nodeForm.id" label="Identifiant du nœud" outlined dense dark
          :readonly="!adding" :disable="disabled" />
        <q-select v-model="nodeForm.kind" :options="nodeKinds" label="Type de nœud" emit-value map-options
          outlined dense dark :disable="disabled" />
        <q-input v-model.number="nodeForm.elevation" type="number" step="any" label="Altitude" suffix="m"
          outlined dense dark :disable="disabled" />
        <q-input v-model.number="nodeForm.longitude" type="number" step="any" label="Longitude" suffix="°"
          outlined dense dark :disable="disabled" />
        <q-input v-model.number="nodeForm.latitude" type="number" step="any" label="Latitude" suffix="°"
          outlined dense dark :disable="disabled" />
        <q-input v-model.number="nodePressureMin" type="number" step="any" label="Pression nodale minimale"
          :suffix="pressureUnit" outlined dense dark :disable="disabled" />
        <q-input v-model.number="nodePressureMax" type="number" step="any" label="Pression nodale maximale"
          :suffix="pressureUnit" outlined dense dark :disable="disabled" />
        <q-input v-model.number="nodeForm.flowMin" type="number" step="any" label="Débit nodal minimal" suffix="kg/s"
          outlined dense dark :disable="disabled" />
        <q-input v-model.number="nodeForm.flowMax" type="number" step="any" label="Débit nodal maximal" suffix="kg/s"
          outlined dense dark :disable="disabled" />
      </div>
      <q-checkbox v-if="node" :model-value="isReference" dark dense class="q-mt-sm"
        label="Référence de pression pour le diagnostic du brouillon" :disable="disabled" @update:model-value="emit('toggleReference')" />
      <div class="row q-gutter-sm q-mt-sm">
        <q-btn v-if="node" outline color="cyan-3" icon="my_location" label="Placer sur la vue géographique"
          no-caps :disable="disabled" @click="emit('placeNode')" />
        <q-btn v-if="node" outline color="cyan-3" icon="add_link" label="Brancher un ouvrage"
          no-caps :disable="disabled" @click="emit('connectFrom', node.id)" />
        <q-btn type="submit" color="primary" icon="done" :label="adding ? 'Ajouter au brouillon' : 'Appliquer au brouillon'"
          no-caps :disable="disabled" />
      </div>
    </q-form>
    <q-form v-else @submit="applyEdge">
      <div class="inspector-fields">
        <q-input v-model="edgeForm.id" label="Identifiant de l’ouvrage" outlined dense dark
          :readonly="!adding" :disable="disabled" />
        <q-select v-model="edgeForm.kind" :options="edgeKinds" label="Bibliothèque d’ouvrages" emit-value map-options
          outlined dense dark :readonly="!adding" :disable="disabled" />
        <q-select v-model="edgeForm.from" :options="nodeIds" label="Nœud amont"
          outlined dense dark :disable="disabled" />
        <q-select v-model="edgeForm.to" :options="nodeIds" label="Nœud aval"
          outlined dense dark :disable="disabled" />
        <q-input v-if="edgeForm.kind === 'pipe'" v-model.number="edgeForm.length" type="number" step="any"
          label="Longueur" suffix="m" outlined dense dark :disable="disabled" />
        <q-input v-if="edgeForm.kind === 'pipe' || edgeForm.kind === 'resistor' && edgeForm.resistanceModel === 'drag'"
          v-model.number="edgeForm.diameter" type="number" step="any" label="Diamètre intérieur" suffix="mm"
          outlined dense dark :disable="disabled" />
        <q-input v-if="edgeForm.kind === 'pipe'" v-model.number="edgeForm.roughness" type="number" step="any"
          label="Rugosité" suffix="mm" outlined dense dark :disable="disabled" />
        <q-input v-if="edgeForm.kind === 'pipe'" v-model.number="edgePressureMax" type="number" step="any"
          label="Pression maximale de la conduite" :suffix="pressureUnit" outlined dense dark :disable="disabled" />
        <q-input v-if="edgeForm.kind === 'regulator'" v-model.number="edgeSetPressure" type="number" step="any"
          label="Consigne de pression" :suffix="pressureUnit" outlined dense dark :disable="disabled" />
        <q-input v-if="edgeForm.kind === 'compressor_station' || edgeForm.kind === 'regulator'"
          v-model.number="edgeInletPressureMin" type="number" step="any" label="Pression minimale d’entrée"
          :suffix="pressureUnit" outlined dense dark :disable="disabled" />
        <q-input v-if="edgeForm.kind === 'compressor_station' || edgeForm.kind === 'regulator'"
          v-model.number="edgeOutletPressureMax" type="number" step="any" label="Pression maximale de sortie"
          :suffix="pressureUnit" outlined dense dark :disable="disabled" />
        <q-input v-if="edgeForm.kind === 'valve'" v-model.number="edgeForm.differentialMax" type="number" step="any"
          label="Différence maximale de pression" suffix="Pa" outlined dense dark :disable="disabled" />
        <q-input v-if="edgeForm.kind === 'cv_valve'" v-model.number="edgeForm.cv" type="number" step="any"
          label="Coefficient Cv" outlined dense dark :disable="disabled" />
        <q-select v-if="edgeForm.kind === 'resistor'" v-model="edgeForm.resistanceModel" emit-value map-options
          :options="resistanceModels" label="Loi de résistance" outlined dense dark :disable="disabled" />
        <q-input v-if="edgeForm.kind === 'resistor' && edgeForm.resistanceModel === 'fixed_loss'"
          v-model.number="edgeForm.pressureLoss" type="number" step="any" label="Perte de pression" suffix="Pa"
          outlined dense dark :disable="disabled" />
        <q-input v-if="edgeForm.kind === 'resistor' && edgeForm.resistanceModel === 'drag'"
          v-model.number="edgeForm.drag" type="number" step="any" label="Coefficient de traînée"
          outlined dense dark :disable="disabled" />
        <q-select v-if="edgeForm.kind === 'compressor_station'" v-model="edgeForm.fuelNode" :options="nodeIds"
          label="Nœud de gaz combustible" clearable outlined dense dark :disable="disabled" />
        <q-input v-model.number="edgeForm.flowMin" type="number" step="any" label="Débit minimal" suffix="kg/s"
          outlined dense dark :disable="disabled" />
        <q-input v-model.number="edgeForm.flowMax" type="number" step="any" label="Débit maximal" suffix="kg/s"
          outlined dense dark :disable="disabled" />
      </div>
      <p v-if="adding && edgeForm.kind === 'compressor_station'" class="text-caption text-grey-4 q-mt-sm q-mb-none">
        Station générique. Les cartes machines détaillées sont disponibles par l’import Tables ou les attributs avancés.
      </p>
      <div class="row q-gutter-sm q-mt-sm">
        <q-btn v-if="edge?.kind === 'pipe'" outline color="cyan-3" icon="call_split"
          label="Séparer la conduite" no-caps :disable="disabled" @click="emit('split', edge.id)" />
        <q-btn type="submit" color="primary" icon="done" :label="adding ? 'Ajouter au brouillon' : 'Appliquer au brouillon'"
          no-caps :disable="disabled" />
      </div>
    </q-form>
  </div>
  <p v-else class="q-mb-none text-grey-4">Sélectionner un nœud ou un ouvrage pour modifier ses propriétés.</p>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import {
  checkNewId, edgeKinds, newEdge, nextId, nodeKinds,
  type Coordinates, type EdgeKind, type Network, type NetworkEdge, type NetworkNode, type Target,
} from 'src/utils/networkRevision';

type NumberInput = number | string | null;
type PressureUnit = 'Pa abs' | 'bar abs';
type Limits = { min?: number; max?: number };

const props = defineProps<{
  network: Network;
  target?: Target;
  adding?: 'node' | 'edge';
  pressureUnit: PressureUnit;
  referenceNodes: string[];
  suggestedFrom?: string;
  suggestedTo?: string;
  placed?: Coordinates;
  disabled?: boolean;
}>();
const emit = defineEmits<{
  node: [node: NetworkNode];
  edge: [edge: NetworkEdge];
  remove: [];
  placeNode: [];
  toggleReference: [];
  connectFrom: [id: string];
  split: [id: string];
}>();

const nodeIds = computed(() => props.network.nodes.map(item => item.id));
const node = computed(() => props.target?.type === 'node'
  ? props.network.nodes.find(item => item.id === props.target?.id) : undefined);
const edge = computed(() => props.target?.type === 'edge'
  ? props.network.edges.find(item => item.id === props.target?.id) : undefined);
const isReference = computed(() => !!node.value && props.referenceNodes.includes(node.value.id));
const error = ref('');
const resistanceModels = [
  { value: 'fixed_loss', label: 'Perte fixe' }, { value: 'drag', label: 'Traînée' },
] as const;

const nodeForm = ref({
  id: '', kind: 'interior' as NetworkNode['kind'],
  elevation: 0 as NumberInput, longitude: null as NumberInput, latitude: null as NumberInput,
  pressureMin: null as NumberInput, pressureMax: null as NumberInput,
  flowMin: null as NumberInput, flowMax: null as NumberInput,
});

const edgeForm = ref({
  id: '', kind: 'pipe' as EdgeKind, from: '', to: '',
  length: null as NumberInput, diameter: null as NumberInput, roughness: null as NumberInput,
  pressureMax: null as NumberInput, setPressure: null as NumberInput,
  inletPressureMin: null as NumberInput, outletPressureMax: null as NumberInput,
  differentialMax: null as NumberInput, cv: null as NumberInput, fuelNode: null as string | null,
  flowMin: null as NumberInput, flowMax: null as NumberInput,
  resistanceModel: 'fixed_loss' as 'fixed_loss' | 'drag',
  pressureLoss: null as NumberInput, drag: null as NumberInput,
});

watch([node, edge, () => props.adding, () => props.network], ([n, e]) => {
  error.value = '';
  nodeForm.value = {
    id: n?.id ?? nextId(props.network, 'N'),
    kind: n?.kind ?? 'interior',
    elevation: n?.elevation_m ?? 0,
    longitude: n?.coordinates?.longitude_deg ?? null, latitude: n?.coordinates?.latitude_deg ?? null,
    pressureMin: n?.pressure_bounds_pa_abs?.min ?? null, pressureMax: n?.pressure_bounds_pa_abs?.max ?? null,
    flowMin: n?.mass_flow_bounds_kg_s?.min ?? null, flowMax: n?.mass_flow_bounds_kg_s?.max ?? null,
  };
  const drag = e?.kind === 'resistor' && e.resistance.model === 'drag' ? e.resistance : undefined;
  const limits = e?.kind === 'regulator' || e?.kind === 'compressor_station' ? e.limits : undefined;
  edgeForm.value = {
    id: e?.id ?? nextId(props.network, 'O'),
    kind: e?.kind ?? 'pipe',
    from: e?.from ?? props.suggestedFrom ?? '', to: e?.to ?? props.suggestedTo ?? '',
    length: e?.kind === 'pipe' ? e.length_m : null,
    diameter: e?.kind === 'pipe' ? e.diameter_m * 1e3 : drag ? drag.diameter_m * 1e3 : null,
    roughness: e?.kind === 'pipe' ? e.roughness_m * 1e3 : null,
    pressureMax: e?.kind === 'pipe' ? e.pressure_max_pa_abs ?? null : null,
    setPressure: e?.kind === 'regulator' ? e.pressure_set_pa_abs ?? null : null,
    inletPressureMin: limits?.inlet_min_pressure_pa_abs ?? null, outletPressureMax: limits?.outlet_max_pressure_pa_abs ?? null,
    differentialMax: e?.kind === 'valve' ? e.max_differential_pa ?? null : null,
    cv: e?.kind === 'cv_valve' ? e.cv : null,
    fuelNode: e?.kind === 'compressor_station' ? e.fuel_gas_node ?? null : null,
    flowMin: e?.mass_flow_bounds_kg_s?.min ?? null, flowMax: e?.mass_flow_bounds_kg_s?.max ?? null,
    resistanceModel: drag ? 'drag' : 'fixed_loss',
    drag: drag?.zeta ?? null,
    pressureLoss: e?.kind === 'resistor' && e.resistance.model === 'fixed_loss' ? e.resistance.pressure_loss_pa : null,
  };
}, { immediate: true });

watch([() => props.suggestedFrom, () => props.suggestedTo], ([from, to]) => {
  if (props.adding !== 'edge') return;
  edgeForm.value.from = from ?? '';
  edgeForm.value.to = to ?? '';
});

watch(() => props.placed, value => {
  if (!value) return;
  nodeForm.value.longitude = Math.round(value.longitude_deg * 1e7) / 1e7;
  nodeForm.value.latitude = Math.round(value.latitude_deg * 1e7) / 1e7;
});

const factor = computed(() => props.pressureUnit === 'bar abs' ? 100_000 : 1);
function pressureField(get: () => NumberInput, set: (value: NumberInput) => void) {
  return computed({
    get: () => {
      const value = get();
      return typeof value === 'number' ? value / factor.value : value;
    },
    set: (value: NumberInput) => set(typeof value === 'number' ? value * factor.value : value),
  });
}
const nodePressureMin = pressureField(() => nodeForm.value.pressureMin, value => { nodeForm.value.pressureMin = value; });
const nodePressureMax = pressureField(() => nodeForm.value.pressureMax, value => { nodeForm.value.pressureMax = value; });
const edgePressureMax = pressureField(() => edgeForm.value.pressureMax, value => { edgeForm.value.pressureMax = value; });
const edgeSetPressure = pressureField(() => edgeForm.value.setPressure, value => { edgeForm.value.setPressure = value; });
const edgeInletPressureMin = pressureField(() => edgeForm.value.inletPressureMin, value => { edgeForm.value.inletPressureMin = value; });
const edgeOutletPressureMax = pressureField(() => edgeForm.value.outletPressureMax, value => { edgeForm.value.outletPressureMax = value; });

function amount(value: NumberInput, name: string, min = -Infinity, strictly = false): number {
  if (typeof value !== 'number' || !Number.isFinite(value) || value < min || (strictly && value === min)) {
    throw new Error(`${name} : saisir une valeur numérique admissible.`);
  }
  return value;
}
function optional(value: NumberInput, name: string, min = -Infinity, strictly = false): number | undefined {
  return value == null || value === '' ? undefined : amount(value, name, min, strictly);
}
function range(low: NumberInput, high: NumberInput, name: string, pressure = false): Limits | undefined {
  const minimum = pressure ? 0 : -Infinity;
  const min = optional(low, `${name} minimale`, minimum, pressure);
  const max = optional(high, `${name} maximale`, minimum, pressure);
  if (min !== undefined && max !== undefined && min > max) throw new Error(`${name} : la borne basse dépasse la borne haute.`);
  return min === undefined && max === undefined ? undefined : { min, max };
}

function applyNode() {
  error.value = '';
  try {
    const form = nodeForm.value;
    if (!node.value) checkNewId(props.network, form.id);
    const lon = optional(form.longitude, 'Longitude', -180);
    const lat = optional(form.latitude, 'Latitude', -90);
    if ((lon == null) !== (lat == null) || (lon != null && lon > 180) || (lat != null && lat > 90)) {
      throw new Error('Saisir une longitude entre −180° et 180° et une latitude entre −90° et 90°, ensemble.');
    }
    emit('node', {
      ...node.value, id: form.id, kind: form.kind, elevation_m: amount(form.elevation, 'Altitude'),
      coordinates: lon == null || lat == null ? undefined : { longitude_deg: lon, latitude_deg: lat },
      pressure_bounds_pa_abs: range(form.pressureMin, form.pressureMax, 'Pression nodale', true),
      mass_flow_bounds_kg_s: range(form.flowMin, form.flowMax, 'Débit nodal'),
    });
  } catch (failure) {
    error.value = failure instanceof Error ? failure.message : String(failure);
  }
}

// Keep the original SI value if the inspector's millimetre field was unchanged.
function metres(value: NumberInput, previous: number | undefined, name: string, strictly: boolean) {
  const mm = amount(value, name, 0, strictly);
  return previous !== undefined && previous * 1e3 === mm ? previous : mm / 1e3;
}

function applyEdge() {
  error.value = '';
  try {
    const form = edgeForm.value;
    if (!edge.value) checkNewId(props.network, form.id);
    const result = {
      ...(edge.value ?? newEdge(form.kind, form.id, form.from, form.to)),
      from: form.from, to: form.to,
      mass_flow_bounds_kg_s: range(form.flowMin, form.flowMax, 'Débit de l’ouvrage'),
    };
    if (result.kind === 'pipe') {
      result.length_m = amount(form.length, 'Longueur', 0, true);
      result.diameter_m = metres(form.diameter, result.diameter_m, 'Diamètre intérieur', true);
      result.roughness_m = metres(form.roughness, result.roughness_m, 'Rugosité', false);
      result.pressure_max_pa_abs = optional(form.pressureMax, 'Pression maximale de la conduite', 0, true);
    }
    if (result.kind === 'regulator') {
      result.pressure_set_pa_abs = optional(form.setPressure, 'Consigne de pression', 0, true);
    }
    if (result.kind === 'regulator' || result.kind === 'compressor_station') {
      const inlet = optional(form.inletPressureMin, 'Pression minimale d’entrée', 0, true);
      const outlet = optional(form.outletPressureMax, 'Pression maximale de sortie', 0, true);
      if (result.limits || inlet !== undefined || outlet !== undefined) {
        result.limits = { ...result.limits, inlet_min_pressure_pa_abs: inlet, outlet_max_pressure_pa_abs: outlet };
      }
    }
    if (result.kind === 'compressor_station') result.fuel_gas_node = form.fuelNode ?? undefined;
    if (result.kind === 'valve') result.max_differential_pa = optional(form.differentialMax, 'Différence maximale de pression', 0);
    if (result.kind === 'cv_valve') result.cv = amount(form.cv, 'Coefficient Cv', 0, true);
    if (result.kind === 'resistor') {
      result.resistance = form.resistanceModel === 'drag'
        ? {
          model: 'drag', zeta: amount(form.drag, 'Coefficient de traînée', 0),
          diameter_m: metres(form.diameter, result.resistance.model === 'drag' ? result.resistance.diameter_m : undefined,
            'Diamètre intérieur', true),
        }
        : { model: 'fixed_loss', pressure_loss_pa: amount(form.pressureLoss, 'Perte de pression', 0) };
    }
    emit('edge', result);
  } catch (failure) {
    error.value = failure instanceof Error ? failure.message : String(failure);
  }
}
</script>

<style scoped>
.object-inspector { padding: .9rem; border: 1px solid #3c5161; border-radius: .6rem; }
.inspector-fields { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(12rem, 100%), 1fr)); gap: .75rem; }
</style>
