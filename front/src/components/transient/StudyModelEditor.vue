<template>
  <q-expansion-item dark dense icon="tune" label="Paramètres physiques et numériques">
    <q-card-section v-if="fields" class="q-pa-sm q-gutter-sm">
      <div class="row q-col-gutter-sm">
        <q-select :model-value="fields.gas" :options="gases" emit-value map-options dark outlined dense
          class="col-12 col-sm-4" label="Gaz du modèle" :disable="disabled || fields.equation === 'custom'" @update:model-value="value => edit('gas', value)" />
        <q-select :model-value="fields.equation" :options="equations" emit-value map-options dark outlined dense
          class="col-12 col-sm-4" label="Équation d’état" :disable="disabled || fields.equation === 'custom'" @update:model-value="value => edit('equation', value)" />
        <q-input :model-value="shownNumber('temperature')" type="number" step="any" suffix="K" dark outlined dense
          class="col-12 col-sm-4" label="Température du gaz" :disable="disabled" @update:model-value="value => editNumber('temperature', value)" />
        <template v-if="fields.equation === 'ideal_gas'">
          <q-input :model-value="shownNumber('cp')" type="number" step="any" suffix="J/(kg·K)" dark outlined dense
            class="col-12 col-sm-6" label="Capacité thermique cp" :disable="disabled" @update:model-value="value => editNumber('cp', value)" />
          <q-input :model-value="shownNumber('gasConstant')" type="number" step="any" suffix="J/(kg·K)" dark outlined dense
            class="col-12 col-sm-6" label="Constante spécifique R" :disable="disabled" hint="Vide, elle provient de la composition."
            @update:model-value="value => editNumber('gasConstant', value)" />
        </template>
        <div v-if="fields.equation === 'gerg2008' || fields.pressureTable" class="col-12">
          <q-toggle dark dense label="Table GERG isotherme" :disable="disabled || (hasComposition && !fields.pressureTable)"
            :model-value="fields.pressureTable" @update:model-value="value => edit('pressureTable', value)" />
          <div class="text-caption text-grey-4">
            Composition et température fixes. La table interpole entre 1 et 250 bar abs et extrapole au-delà.
            Vérifier les marges sensibles par un calcul direct, option désactivée.
          </div>
        </div>
        <q-select :model-value="fields.friction" :options="frictions" emit-value map-options dark outlined dense
          class="col-12 col-sm-4" label="Frottement" :disable="disabled" @update:model-value="value => edit('friction', value)" />
        <q-input :model-value="count === undefined ? shownNumber('cellLength') : meshLength" type="number" step="any" suffix="m" placeholder="Automatique" stack-label dark outlined dense
          class="col-12 col-sm-4" label="Longueur maximale de maille" :disable="disabled" @update:model-value="editLength" />
        <q-input v-if="pipeLength" :model-value="shownCount" type="number" step="1" min="1" placeholder="Automatique" stack-label dark outlined dense
          class="col-12 col-sm-4" label="Nombre de mailles" :disable="disabled" @update:model-value="editCount" />
        <q-select :model-value="fields.integrator" :options="integrators" emit-value map-options dark outlined dense
          class="col-12 col-sm-6" label="Intégrateur" :disable="disabled" @update:model-value="value => edit('integrator', value)" />
        <q-select :model-value="fields.adaptive" :options="stepModes" emit-value map-options dark outlined dense
          class="col-12 col-sm-6" label="Régime du pas" :disable="disabled" @update:model-value="value => edit('adaptive', value)" />
        <q-input :model-value="shownNumber('minStep')" type="number" step="any" suffix="s" dark outlined dense
          class="col-12 col-sm-4" label="Pas minimal" :disable="disabled" @update:model-value="value => editNumber('minStep', value)" />
        <q-input :model-value="shownNumber('maxStep')" type="number" step="any" suffix="s" dark outlined dense
          class="col-12 col-sm-4" label="Pas maximal" :disable="disabled" @update:model-value="value => editNumber('maxStep', value)" />
        <q-input :model-value="shownNumber('stepRatio')" type="number" step="any" min="1" dark outlined dense
          class="col-12 col-sm-4" label="Rapport maximal des pas" :disable="disabled" @update:model-value="value => editNumber('stepRatio', value)" />
      </div>
      <div class="row q-gutter-sm">
        <q-btn type="button" flat no-caps color="cyan-3" label="Appliquer les paramètres" :disable="disabled || !pending" @click="apply" />
        <q-btn v-if="pending" type="button" flat no-caps label="Annuler les réglages en attente" :disable="disabled" @click="discard" />
      </div>
    </q-card-section>
    <p v-if="message" class="text-amber-3 q-pa-sm q-my-none" role="alert">{{ message }}</p>
  </q-expansion-item>
</template>

<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from 'vue';
import { applyStudyParameters, lengthForCellCount, readStudyParameters, type ParameterEdits } from 'src/utils/transientStudyParameters';

const props = defineProps<{
  modelValue: string;
  disabled: boolean;
  hasComposition: boolean;
  pipeLength?: number;
  networkSha?: string;
}>();
const emit = defineEmits<{ 'update:modelValue': [value: string]; pending: [pending: boolean] }>();

const gases = [
  { label: 'Gaz H', value: 'gaz_h' }, { label: 'Méthane pur (G20)', value: 'methane_pur' },
  { label: 'Composition personnalisée (JSON)', value: 'custom', disable: true },
];
const equations = [
  { label: 'GERG-2008', value: 'gerg2008' }, { label: 'Gaz parfait', value: 'ideal_gas' },
  { label: 'Équation spécialisée (JSON)', value: 'custom', disable: true },
];
const frictions = [
  { label: 'Colebrook-White', value: 'colebrook_white' }, { label: 'Hofer', value: 'hofer' },
  { label: 'Nikuradse', value: 'nikuradse' },
];
const integrators = [{ label: 'Euler implicite', value: 'implicit_euler' }, { label: 'TR-BDF2', value: 'tr_bdf2' }];
const stepModes = [{ label: 'Pas adaptatif', value: true }, { label: 'Pas imposé', value: false }];

type Numeric = 'temperature' | 'cp' | 'gasConstant' | 'cellLength' | 'minStep' | 'maxStep' | 'stepRatio';
type NumericInput = string | number | null;
const changes = ref<ParameterEdits>({});
const typed = ref<Partial<Record<Numeric, NumericInput>>>({});
const count = ref<NumericInput>();
const error = ref('');
const base = computed(() => {
  try { return { fields: readStudyParameters(props.modelValue, props.hasComposition), error: '' }; }
  catch (failure) { return { error: failure instanceof Error ? failure.message : 'Lecture des paramètres impossible.' }; }
});
const fields = computed(() => base.value.fields && { ...base.value.fields, ...changes.value });
const message = computed(() => error.value || base.value.error);
const pending = computed(() => count.value !== undefined || Object.keys(changes.value).length > 0);

function discard() {
  changes.value = {};
  typed.value = {};
  count.value = undefined;
  error.value = '';
}
watch([() => props.modelValue, () => props.pipeLength, () => props.networkSha, () => props.hasComposition], discard, { flush: 'sync' });
watch(pending, value => emit('pending', value), { flush: 'sync' });
onUnmounted(() => emit('pending', false));

function edit<K extends keyof ParameterEdits>(key: K, value: ParameterEdits[K]) {
  error.value = '';
  if (value === base.value.fields?.[key]) delete changes.value[key];
  else changes.value[key] = value;
}

const numeric = (value: NumericInput) => value === '' || value === null ? null : Number(value);
function shownNumber(key: Numeric) {
  return Object.hasOwn(typed.value, key) ? typed.value[key] : fields.value?.[key];
}
function editNumber(key: Numeric, value: NumericInput) {
  typed.value[key] = value;
  edit(key, numeric(value));
}

function editLength(value: NumericInput) {
  count.value = undefined;
  editNumber('cellLength', value);
}

function editCount(value: NumericInput) {
  count.value = value;
  delete changes.value.cellLength;
  delete typed.value.cellLength;
  error.value = '';
}

const meshLength = computed(() => {
  if (count.value === undefined) return fields.value?.cellLength;
  const cells = numeric(count.value);
  if (props.pipeLength === undefined || cells === null) return null;
  try { return lengthForCellCount(props.pipeLength, cells); } catch { return null; }
});
const shownCount = computed(() => {
  if (count.value !== undefined) return count.value;
  const length = meshLength.value;
  return length && length > 0 && props.pipeLength ? Math.ceil(props.pipeLength / length) : null;
});

function apply() {
  if (props.disabled || !pending.value) return;
  try {
    const edits = { ...changes.value };
    if (count.value !== undefined && props.pipeLength !== undefined) {
      const cells = numeric(count.value);
      edits.cellLength = cells === null ? null : lengthForCellCount(props.pipeLength, cells);
    }
    const model = applyStudyParameters(props.modelValue, edits, props.hasComposition);
    emit('update:modelValue', model);
    discard();
  } catch (failure) {
    error.value = failure instanceof Error ? failure.message : 'Impossible d’appliquer les paramètres.';
  }
}
</script>
