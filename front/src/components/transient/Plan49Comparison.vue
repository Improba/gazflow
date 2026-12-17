<template>
  <q-card flat bordered class="bg-dark text-grey-2">
    <q-expansion-item dark icon="compare_arrows" label="Comparer deux plans sur 49 h" caption="Rapport de reprise GasLib-40">
      <q-card-section class="q-gutter-sm">
        <p class="text-caption text-grey-4 q-my-none">Joindre le rapport et saisir son empreinte SHA-256 reçue séparément. Le rapport reste dans cet onglet et ne modifie pas le plan ouvert.</p>
        <div class="row q-col-gutter-sm">
          <q-file :model-value="file" dark dense outlined clearable accept=".json,application/json"
            class="col-12 col-sm-6" label="Rapport de comparaison 49 h" @update:model-value="value => file = value as File | null" />
          <q-input :model-value="sha256" dark dense outlined spellcheck="false" autocomplete="off"
            class="col-12 col-sm-6" label="Empreinte SHA-256 transmise" @update:model-value="value => sha256 = String(value ?? '')" />
        </div>
        <q-btn flat no-caps color="cyan-3" label="Lire le rapport 49 h" :disable="!file || !sha256.trim() || reading"
          :loading="reading" @click="load" />
        <q-banner v-if="error" dense class="bg-red-10 text-red-1" role="alert">{{ error }}</q-banner>
        <section v-if="report" class="q-gutter-sm" aria-label="Comparaison du transport sur 49 h">
          <h3 class="text-subtitle1 text-weight-medium q-my-none">Deux plans pour une même demande</h3>
          <p class="text-caption q-my-none">
            Début de J <time :datetime="report.calendar.start">{{ dateLabel(report.calendar.start) }}</time>
            · Coupure et début de J+1 <time :datetime="report.calendar.j1">{{ dateLabel(report.calendar.j1) }}</time>
            · Fin <time :datetime="report.calendar.end">{{ dateLabel(report.calendar.end) }}</time>.
            J dure 25 h et J+1 dure 24 h. Le 26 octobre, 2 h survient deux fois, en UTC+2 puis en UTC+1.
          </p>
          <p class="q-my-none">Les deux plans partent d’un stock de {{ number(report.opening) }} kg et restent identiques pendant les 25 premières heures.</p>
          <q-markup-table dark flat bordered dense>
            <thead><tr><th scope="col">Résultat</th><th scope="col">A · Référence</th><th scope="col">B · Ralentissement</th></tr></thead>
            <tbody>
              <tr><th scope="row">Station 4 après la coupure</th><td>7 000 tr/min</td><td>7 000 à 6 500 tr/min en 1 h</td></tr>
              <tr><th scope="row">Stock final (kg)</th><td>{{ number(report.a.closing) }}</td><td>{{ number(report.b.closing) }}</td></tr>
              <tr><th scope="row">Combustible, rectangles de gauche (kg)</th><td>{{ number(report.a.left) }}</td><td>{{ number(report.b.left) }}</td></tr>
              <tr><th scope="row">Combustible, rectangles de droite (kg)</th><td>{{ number(report.a.right) }}</td><td>{{ number(report.b.right) }}</td></tr>
              <tr><th scope="row">Combustible, trapèzes (kg)</th><td>{{ number(report.a.trapezoid) }}</td><td>{{ number(report.b.trapezoid) }}</td></tr>
            </tbody>
          </q-markup-table>
          <p class="q-my-none">Écart de combustible estimé par trapèzes (B moins A) de {{ number(report.b.trapezoid - report.a.trapezoid) }} kg.</p>
          <p class="q-my-none">Différence de stock final (B moins A) de {{ signedStock }} kg.</p>
          <p class="q-my-none">
            {{ number(report.service.requested) }} kg demandés par les {{ report.service.clients }} clients sur l’horizon.
            Service vérifié sur {{ number(report.service.clientHours) }} masses horaires et {{ number(report.service.clientInstants) }} débits en fin de pas par plan.
            Écarts maximaux de {{ report.service.massError.toExponential(3) }} kg et {{ report.service.flowError.toExponential(3) }} kg/s.
          </p>
          <p class="q-my-none">Coût indisponible. Le prix d’achat et la provenance du gaz fourni par l’entrée à pression imposée manquent.</p>
          <details class="text-caption text-grey-4">
            <summary>Provenance du rapport</summary>
            <dl class="plan49-source">
              <template v-for="[label, digest] in sourceRows" :key="label">
                <dt>{{ label }}</dt>
                <dd><code>{{ digest }}</code></dd>
              </template>
            </dl>
          </details>
          <p class="text-caption text-grey-4 q-my-none">Ces valeurs décrivent deux calculs sur le banc isotherme GasLib-40. L’empreinte compare le fichier reçu à celui transmis. La décision et la validation relèvent de l’ingénieur.</p>
        </section>
      </q-card-section>
    </q-expansion-item>
  </q-card>
</template>

<script setup lang="ts">
import { computed, onUnmounted, ref, shallowRef, watch } from 'vue';
import { readPlan49Review, type Plan49Review } from 'src/utils/plan49Review';
import { number } from 'src/utils/transientComparison';

const file = shallowRef<File | null>(null);
const sha256 = ref('');
const report = shallowRef<Plan49Review>();
const error = ref('');
const reading = ref(false);
let selection = 0;

function clearResult() {
  selection++;
  report.value = undefined;
  error.value = '';
  reading.value = false;
}
watch([file, sha256], clearResult, { flush: 'sync' });
onUnmounted(clearResult);

async function load() {
  const current = file.value;
  if (!current) return;
  clearResult();
  const attempt = selection;
  reading.value = true;
  try {
    const data = await readPlan49Review(current, sha256.value);
    if (attempt === selection) report.value = data;
  } catch (failure) {
    if (attempt === selection) error.value = failure instanceof Error ? failure.message : 'Lecture du rapport impossible.';
  } finally {
    if (attempt === selection) reading.value = false;
  }
}

const date = new Intl.DateTimeFormat('fr-FR', { timeZone: 'Europe/Paris', dateStyle: 'medium', timeStyle: 'short' });
function dateLabel(iso: string) { return date.format(new Date(iso)); }
const signedStock = computed(() => {
  const delta = report.value?.stockDelta ?? 0;
  return (delta > 0 ? '+' : '') + number(delta);
});
const sourceRows = computed<Array<[string, string]>>(() => {
  const result = report.value;
  if (!result) return [];
  const p = result.provenance;
  return [
    ['Rapport reçu', sha256.value.trim().toLowerCase()], ['Révision GasLib-40', p.network],
    ['Consignes B14 v1', p.b14], ['Nomination GasLib-40.scn', p.nomination],
    ['État initial', p.initial], ['Passé commun', p.prefix], ['Journal des entrées', p.inputs],
    ['Premier calcul', p.first], ['Second calcul', p.second],
    ['Commande A', result.a.schedule], ['Commande B', result.b.schedule],
  ];
});
</script>

<style scoped>
.plan49-source {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  gap: 0.125rem 0.75rem;
}
.plan49-source dd { margin: 0; overflow-wrap: anywhere; }
@media (max-width: 550px) {
  .plan49-source { grid-template-columns: minmax(0, 1fr); }
  .plan49-source dd { margin-bottom: 0.5rem; }
}
</style>
