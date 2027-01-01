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
      <q-expansion-item dark dense icon="schedule" label="Raffinement local (facultatif)">
        <div class="q-pa-sm q-gutter-sm">
          <div class="text-caption text-grey-4">
            Laisser les champs vides pour conserver le pas global. Le plafond suivant un saut s’applique
            aussi au démarrage. Il ne crée pas d’arrêt à la fin de sa durée.
          </div>
          <div class="row q-col-gutter-sm">
            <q-input v-for="field in jumpFields" :key="field.key" class="col-12 col-sm-6"
              :model-value="shownNumber(field.key)" :label="field.label" type="number" step="any" suffix="s"
              dark outlined dense :disable="disabled" @update:model-value="value => editNumber(field.key, value)" />
          </div>
          <div class="text-caption text-grey-4">
            Les fenêtres imposent des arrêts à leurs deux extrémités, en secondes depuis le départ.
            Les ordonner sans chevauchement. Le plafond le plus bas s’applique.
          </div>
          <div v-for="(row, i) in fields.windows" :key="i" class="row q-col-gutter-xs">
            <q-input v-for="field in windowFields" :key="field.key" class="col-12 col-sm"
              :model-value="row[field.key]" :label="field.label" type="number" step="any" suffix="s"
              dark outlined dense :disable="disabled" @update:model-value="value => editWindow(i, field.key, value)" />
            <q-btn type="button" flat dense icon="delete" :aria-label="'Retirer la fenêtre ' + (i + 1)"
              :disable="disabled" @click="edit('windows', fields?.windows?.filter((_, j) => i !== j))" />
          </div>
          <q-btn type="button" flat dense no-caps icon="add" label="Ajouter une fenêtre"
            :disable="disabled || (fields.windows?.length ?? 0) >= 1024" @click="addWindow" />
          <div class="text-caption text-grey-4">
            La réduction des lots nécessite le suivi de matière ou d’enthalpie. Renseigner la capacité et la largeur
            de classe pour l’activer. Pour affiner la composition, remplir aussi les trois derniers champs.
            Les conduites sont choisies en régime stationnaire. Une inversion peut modifier leur pertinence.
          </div>
          <div class="row q-col-gutter-sm">
            <q-input v-for="field in parcelFields" :key="field.key" :class="field.size"
              :model-value="shownNumber(field.key)" :label="field.label" type="number" :step="field.step"
              dark outlined dense :disable="disabled" @update:model-value="value => editNumber(field.key, value)" />
          </div>
        </div>
      </q-expansion-item>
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
import type { RefinementFields, WindowDraft } from 'src/utils/transientRefinement';
import { applyStudyParameters, lengthForCellCount, readStudyParameters, type ParameterEdits } from 'src/utils/transientStudyParameters';

const props = defineProps<{
  modelValue: string;
  duration: number;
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

const jumpFields = [
  { key: 'jumpSpan', label: 'Durée après saut' }, { key: 'jumpStep', label: 'Pas maximal après saut' },
] as const;
const windowFields = [
  { key: 'start_s', label: 'Début' }, { key: 'end_s', label: 'Fin' }, { key: 'max_seconds', label: 'Pas maximal' },
] as const;
const parcelFields = [
  { key: 'maxParcels', label: 'Lots par conduite au maximum', size: 'col-12 col-sm-6', step: '1' },
  { key: 'binWidth', label: 'Largeur de classe (fraction molaire)', size: 'col-12 col-sm-6', step: 'any' },
  { key: 'outletCount', label: 'Sorties classées', size: 'col-12 col-sm-4', step: '1' },
  { key: 'horizon', label: 'Horizon amont (s)', size: 'col-12 col-sm-4', step: 'any' },
  { key: 'subdivisions', label: 'Subdivisions', size: 'col-12 col-sm-4', step: '1' },
] as const;
type Numeric = Exclude<keyof RefinementFields, 'windows'> | 'temperature' | 'cp' | 'gasConstant' | 'cellLength' | 'minStep' | 'maxStep' | 'stepRatio';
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

function addWindow() {
  const windows = fields.value?.windows ?? [];
  edit('windows', [...windows, { start_s: windows.at(-1)?.end_s ?? 0, end_s: null, max_seconds: null }]);
}

function editWindow(index: number, key: keyof WindowDraft, value: NumericInput) {
  edit('windows', fields.value?.windows?.map((row, i) => i === index ? { ...row, [key]: numeric(value) } : row));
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
    const model = applyStudyParameters(props.modelValue, edits, props.hasComposition, props.duration);
    emit('update:modelValue', model);
    discard();
  } catch (failure) {
    error.value = failure instanceof Error ? failure.message : 'Impossible d’appliquer les paramètres.';
  }
}
</script>
