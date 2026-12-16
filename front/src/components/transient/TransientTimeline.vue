<template>
  <q-expansion-item label="Chronologie des manœuvres" icon="schedule" dark default-opened>
    <q-card-section class="q-gutter-md">
      <q-banner v-if="!network" dense class="bg-blue-grey-10 text-grey-3">Choisir un réseau pour préparer les manœuvres.</q-banner>
      <template v-else>
        <q-markup-table v-if="chronology.length" flat bordered dense dark aria-label="Ordre des entrées programmées">
          <thead><tr><th>Temps physique</th><th>Entrée programmée</th></tr></thead>
          <tbody><tr v-for="row in chronology" :key="row.key"><td>{{ elapsed(row.time) }}</td><td>{{ row.label }}</td></tr></tbody>
        </q-markup-table>
        <section>
          <div class="section-heading">
            <h3 class="text-subtitle1 q-my-none">Manœuvres programmées</h3>
            <q-btn flat no-caps dense color="cyan-3" icon="add" label="Ajouter une manœuvre"
              :disable="disabled || !hasActuator" @click="addScheduled" />
          </div>
          <p v-if="!hasActuator" class="text-caption text-grey-4 q-mb-none">Ajouter un organe manœuvrable au réseau pour commander un ouvrage.</p>
          <article v-for="(row, index) in schedule.scheduled" :key="row.key" class="timeline-row">
            <header><span>Manœuvre {{ index + 1 }}</span>
              <q-btn flat round dense icon="delete_outline" :aria-label="`Retirer la manœuvre ${index + 1}`"
                :disable="disabled" @click="schedule.scheduled.splice(index, 1)" />
            </header>
            <div class="timeline-fields">
              <TimelineInstant v-model="row.time" :day="day" :duration="duration" :label="`Instant de la manœuvre ${index + 1}`" :disabled="disabled" />
              <TimelineCommand v-model="row.command" :network="network" :label="`manœuvre ${index + 1}`" :disabled="disabled" />
            </div>
          </article>
        </section>

        <section>
          <div class="section-heading">
            <h3 class="text-subtitle1 q-my-none">Déclenchements conditionnels</h3>
            <q-btn flat no-caps dense color="cyan-3" icon="add" label="Ajouter un déclenchement"
              :disable="disabled || !hasActuator" @click="addConditional" />
          </div>
          <article v-for="(row, index) in schedule.conditional" :key="row.key" class="timeline-row">
            <header><span>Déclenchement {{ index + 1 }}</span>
              <q-btn flat round dense icon="delete_outline" :aria-label="`Retirer le déclenchement ${index + 1}`"
                :disable="disabled" @click="schedule.conditional.splice(index, 1)" />
            </header>
            <div class="timeline-fields">
              <q-input v-model="row.id" :label="`Nom du déclenchement ${index + 1}`" dense dark outlined :disable="disabled" />
              <q-select :model-value="row.measure" :options="measures" emit-value map-options label="Grandeur surveillée"
                dense dark outlined :disable="disabled" @update:model-value="measure => { row.measure = measure; row.sensor = ''; row.threshold = undefined; row.rearm = undefined; }" />
              <q-select v-model="row.sensor" :options="row.measure === 'node_pressure' ? nodeIds : edgeIds" label="Objet surveillé"
                dense dark outlined :disable="disabled" />
              <q-select v-model="row.direction" :options="directions" emit-value map-options label="Franchissement"
                dense dark outlined :disable="disabled" />
              <q-input :model-value="row.threshold" type="number" step="any" :label="`Seuil ${index + 1}`"
                :suffix="row.measure === 'node_pressure' ? 'bar abs' : 'kg/s'" dense dark outlined :disable="disabled"
                @update:model-value="input => row.threshold = numeric(input)" />
              <q-input :model-value="row.rearm" type="number" step="any" :label="`Réarmement ${index + 1}`"
                :suffix="row.measure === 'node_pressure' ? 'bar abs' : 'kg/s'" dense dark outlined :disable="disabled"
                @update:model-value="input => row.rearm = numeric(input)" />
              <q-input v-model.number="row.tolerance" type="number" step="any" label="Tolérance de localisation"
                suffix="s" dense dark outlined :disable="disabled" />
              <q-input v-model.number="row.delay" type="number" step="any" label="Délai avant action"
                suffix="s" dense dark outlined :disable="disabled" />
            </div>
            <TimelineCommand v-model="row.command" :network="network" :label="`déclenchement ${index + 1}`"
              conditional :disabled="disabled" />
          </article>
        </section>

        <section>
          <div class="section-heading">
            <h3 class="text-subtitle1 q-my-none">Profils aux frontières et rampes</h3>
            <q-btn flat no-caps dense color="cyan-3" icon="add" label="Ajouter un profil" :disable="disabled" @click="addProfile" />
          </div>
          <article v-for="(row, index) in schedule.profiles" :key="row.key" class="timeline-row">
            <header><span>Profil {{ index + 1 }}</span>
              <q-btn flat round dense icon="delete_outline" :aria-label="`Retirer le profil ${index + 1}`"
                :disable="disabled" @click="schedule.profiles.splice(index, 1)" />
            </header>
            <div class="timeline-fields">
              <q-select v-model="row.node" :options="nodeIds" label="Nœud de frontière" dense dark outlined :disable="disabled" />
              <q-select :model-value="row.quantity" :options="profileQuantities" emit-value map-options label="Grandeur imposée"
                dense dark outlined :disable="disabled" @update:model-value="quantity => { row.quantity = quantity; row.points.forEach(point => point.value = undefined); }" />
              <q-select v-model="row.interpolation" :options="interpolations" emit-value map-options label="Interpolation du profil"
                dense dark outlined :disable="disabled" />
            </div>
            <div v-for="(point, position) in row.points" :key="point.key" class="timeline-fields timeline-point">
              <TimelineInstant v-model="point.time" :day="day" :duration="duration"
                :label="`Instant du point ${position + 1}`" :fixed="position === 0" :disabled="disabled" />
              <q-input :model-value="point.value" :label="`Valeur du point ${position + 1}`" type="number" step="any"
                :suffix="row.quantity === 'pressure_pa_abs' ? 'bar abs' : 'kg/s'" dense outlined dark :disable="disabled"
                @update:model-value="input => point.value = numeric(input)" />
              <q-btn v-if="position > 0" flat round dense icon="remove_circle_outline" :aria-label="`Retirer le point ${position + 1}`"
                :disable="disabled" @click="row.points.splice(position, 1)" />
            </div>
            <div class="section-heading">
              <q-btn flat no-caps dense color="cyan-3" icon="add" label="Ajouter un point" :disable="disabled"
                @click="row.points.push({ key: key(), time: NaN })" />
              <span v-if="integral(row) != null" class="text-caption text-grey-4">
                Masse nette prescrite {{ number(integral(row)!) }} kg
              </span>
            </div>
          </article>
        </section>

        <section>
          <div class="section-heading">
            <h3 class="text-subtitle1 q-my-none">Recettes d’injection</h3>
            <q-btn flat no-caps dense color="cyan-3" icon="add" label="Ajouter une composition"
              :disable="disabled || !sourceIds.length" @click="addComposition" />
          </div>
          <p v-if="schedule.compositions.length" class="text-caption text-grey-4 q-mb-none">
            Chaque recette est maintenue jusqu’au prochain changement sur sa source. Sans modèle avancé, le suivi
            utilise GERG-2008, du méthane comme composition de référence et les bases de combustion et de comptage à 15 °C.
          </p>
          <article v-for="(row, index) in schedule.compositions" :key="row.key" class="timeline-row">
            <header><span>Composition {{ index + 1 }}</span>
              <q-btn flat round dense icon="delete_outline" :aria-label="`Retirer la composition ${index + 1}`"
                :disable="disabled" @click="schedule.compositions.splice(index, 1)" />
            </header>
            <div class="timeline-fields">
              <TimelineInstant v-model="row.time" :day="day" :duration="duration" :label="`Instant de la composition ${index + 1}`" :disabled="disabled" />
              <q-select v-model="row.node" :options="sourceIds" label="Source d’injection" dense dark outlined :disable="disabled" />
            </div>
            <div v-for="(fraction, position) in row.fractions" :key="fraction.key" class="timeline-fields timeline-point">
              <q-select v-model="fraction.component" :options="[...constituents]" :label="`Constituant ${position + 1}`"
                dense dark outlined :disable="disabled" />
              <q-input :model-value="fraction.percent" :label="`Fraction du constituant ${position + 1}`" type="number"
                suffix="% molaire" step="any" dense dark outlined :disable="disabled"
                @update:model-value="input => fraction.percent = numeric(input)" />
              <q-btn flat round dense icon="remove_circle_outline" :aria-label="`Retirer le constituant ${position + 1}`"
                :disable="disabled" @click="row.fractions.splice(position, 1)" />
            </div>
            <q-btn flat no-caps dense color="cyan-3" icon="add" label="Ajouter un constituant" :disable="disabled"
              @click="row.fractions.push({ key: key(), component: 'H2' })" />
          </article>
        </section>
      </template>
    </q-card-section>
  </q-expansion-item>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import type { NetworkDocument } from 'src/services/apiV2';
import { physicalTime, type GasDay } from 'src/utils/gasDay';
import { elapsed, number } from 'src/utils/transientComparison';
import { boundarySeries, constituents, emptySchedule, profileIntegral, type ProfileDraft, type ScheduleDraft } from 'src/utils/transientSchedule';
import TimelineInstant from './TimelineInstant.vue';
import TimelineCommand from './TimelineCommand.vue';
const props = defineProps<{ network?: NetworkDocument['network']; day?: GasDay; duration: number; disabled?: boolean }>();
const schedule = defineModel<ScheduleDraft>({ default: emptySchedule });
const nodeIds = computed(() => props.network?.nodes.map(item => item.id) ?? []);
const edgeIds = computed(() => props.network?.edges.map(item => item.id) ?? []);
const sourceIds = computed(() => props.network?.nodes.filter(item => item.kind === 'entry').map(item => item.id) ?? []);
const hasActuator = computed(() => props.network?.edges.some(item => item.kind !== 'pipe') ?? false);
const measures = [{ label: 'Pression nodale absolue', value: 'node_pressure' }, { label: 'Débit massique à l’entrée d’un ouvrage', value: 'element_flow' }];
const directions = [{ label: 'Au-dessus du seuil', value: 'above' }, { label: 'Au-dessous du seuil', value: 'below' }];
const profileQuantities = [{ label: 'Pression absolue', value: 'pressure_pa_abs' }, { label: 'Débit massique signé (+ injection)', value: 'mass_injection_kg_s' }];
const interpolations = [{ label: 'Paliers', value: 'step' }, { label: 'Rampes linéaires', value: 'linear' }];
let sequence = Date.now();
const key = () => ++sequence;
const numeric = (input: string | number | null) => input === '' || input == null ? undefined : Number(input);
function addScheduled() {
  schedule.value.scheduled.push({ key: key(), time: NaN, command: { element: '', kind: 'close' } });
}
function addConditional() {
  schedule.value.conditional.push({
    key: key(), id: `seuil-${sequence}`, measure: 'node_pressure', sensor: '', direction: 'below',
    tolerance: 1, delay: 0, command: { element: '', kind: 'close' },
  });
}
function addProfile() {
  schedule.value.profiles.push({
    key: key(), node: '', quantity: 'mass_injection_kg_s', interpolation: 'step', points: [{ key: key(), time: 0 }],
  });
}
function addComposition() {
  schedule.value.compositions.push({
    key: key(), node: '', time: 0, fractions: [{ key: key(), component: 'CH4', percent: 100 }],
  });
}
function integral(profile: ProfileDraft) {
  if (profile.quantity !== 'mass_injection_kg_s') return undefined;
  try { return profileIntegral(boundarySeries(profile, props.duration, props.day), props.duration); } catch { return undefined; }
}
const chronology = computed(() => {
  const { scheduled, profiles, compositions } = schedule.value;
  const rows = [
    ...scheduled.map((row, index) => ({ ...row, label: `Manœuvre ${index + 1} · ${row.command.element || 'ouvrage à choisir'}` })),
    ...profiles.flatMap(row => row.points.map(point => ({ ...point, label: `Profil · ${row.node || 'nœud à choisir'}` }))),
    ...compositions.map(row => ({ ...row, label: `Composition · ${row.node || 'source à choisir'}` })),
  ];
  return rows.flatMap(row => {
    try { return [{ ...row, time: physicalTime(row.time, props.duration, props.day) }]; } catch { return []; }
  }).sort((a, b) => a.time - b.time);
});
</script>

<style scoped>
.section-heading, .timeline-row header { display: flex; align-items: center; justify-content: space-between; gap: .5rem; flex-wrap: wrap; }
.timeline-row { background: #19242d; border: 1px solid #334752; border-radius: .45rem; display: grid; gap: .55rem; padding: .65rem; margin-block: .45rem; }
.timeline-fields { display: grid; grid-template-columns: repeat(auto-fit, minmax(12rem, 1fr)); gap: .5rem; }
.timeline-point { align-items: start; border-left: 2px solid #45626f; padding-left: .5rem; }
</style>
