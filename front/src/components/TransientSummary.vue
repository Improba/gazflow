<template>
  <section class="summary-panel">
    <div class="summary-heading">
      <div>
        <h3 class="text-subtitle1 q-my-none">{{ title }}</h3>
        <div class="text-caption text-grey-4">{{ run.networkId || 'Réseau archivé' }} · {{ run.runId }}</div>
      </div>
      <q-badge outline :color="run.status === 'converged' ? 'teal-3' : 'amber-3'" :label="runStatus(run.status)" />
    </div>

    <q-expansion-item dense label="Provenance du calcul" icon="fingerprint">
      <dl class="provenance q-my-sm">
        <dt>Révision réseau</dt><dd><code>{{ run.networkHash }}</code></dd>
        <template v-if="run.modelStamp">
          <dt>Modèle</dt><dd>{{ run.modelStamp.version }} · {{ run.modelStamp.eos_evaluation === 'pressure_table' ? 'Table de pression' : run.modelStamp.eos_evaluation }}</dd>
          <dt>Empreinte des frontières</dt><dd><code>{{ run.modelStamp.boundaries_sha256 }}</code></dd>
        </template>
        <template v-if="run.calendarOrigin">
          <dt>Origine UTC enregistrée</dt><dd>{{ run.calendarOrigin.start_utc }}</dd>
          <dt>Source de l’origine</dt><dd>{{ run.calendarOrigin.source }}</dd>
        </template>
        <template v-else>
          <dt>Calendrier affiché</dt><dd>Temps écoulé depuis le début de l’étude.</dd>
        </template>
      </dl>
    </q-expansion-item>

    <div v-if="run.modelStamp?.eos_evaluation === 'pressure_table'" class="summary-note q-mt-sm">
      Table GERG isotherme · interpolation de 1 à 250 bar abs.
      <strong v-if="outsideTable" class="text-amber-3">Pression observée hors de la grille.
        L’extrapolation peut modifier les résultats. Refaire le calcul en mode direct.</strong>
      <span v-else>Pour une marge sensible, comparer avec le calcul direct.</span>
    </div>

    <p class="text-body2 q-mt-sm q-mb-xs">
      {{ run.steps.length }} sorties publiées<span v-if="acceptedCount != null"> · {{ acceptedCount }} pas acceptés</span>.
      <template v-if="lastAccepted != null">
        Dernier pas accepté à {{ elapsed(lastAccepted) }}<template v-if="requestedEnd != null">
          sur {{ elapsed(requestedEnd) }} demandées</template>.
      </template>
      <template v-else-if="acceptedCount === 0"> Aucun pas accepté.</template>
    </p>
    <p v-if="run.reason" class="text-amber-3 q-mb-sm">{{ run.reason }}</p>

    <section class="summary-note q-mt-sm" aria-label="Résolution du calcul" data-testid="transient-resolution">
      <h4 class="text-subtitle2 q-ma-none">Résolution du calcul</h4>
      <div v-if="control || run.mesh" class="text-grey-4">
        <template v-if="control">{{ control.adaptive ? 'Pas adaptatif' : 'Pas imposé' }} · plafond global {{ resolutionValue(control.max_seconds) }} s</template>
        <template v-if="run.mesh">{{ control ? ' · ' : '' }}Maille maximale {{ resolutionValue(run.mesh.max_cell_length_m) }} m
          ({{ run.mesh.source === 'default' ? 'automatique' : 'déclarée' }})</template>
      </div>
      <div v-if="resolution.sample?.omitted">
        {{ resolution.sample.omitted }} {{ resolution.sample.omitted === 1 ? 'fin de pas absente' : 'fins de pas absentes' }} des courbes.
        L’espacement des sorties ne donne pas le pas du calcul.
      </div>
      <div v-else-if="resolution.sample?.longest">
        Plus long pas accepté · {{ resolutionValue(resolution.sample.longest.seconds) }} s à partir de {{ resolutionValue(resolution.sample.longest.from) }} s.
      </div>
      <div v-else-if="acceptedCount !== 0">Durée des pas acceptés indisponible.</div>
      <div v-if="!resolution.gaps" class="text-amber-3">Données insuffisantes pour comparer les extrema nodaux aux courbes.</div>
      <div v-for="gap in resolution.gaps" :key="gap.kind" class="text-amber-3">
        Nœud <strong>{{ gap.node }}</strong> à {{ resolutionValue(gap.time) }} s ·
        pression <strong>{{ resolutionValue(gap.gap) }} Pa</strong>
        {{ gap.kind === 'max' ? 'au-dessus du maximum' : 'sous le minimum' }} publié à ce nœud.
      </div>
      <div v-if="resolution.first" class="text-amber-3">
        Premier intervalle non résolu · {{ resolution.first.event_id }},
        de {{ resolutionValue(resolution.first.start_time_s) }} à {{ resolutionValue(resolution.first.end_time_s) }} s.
      </div>
      <div v-if="resolution.sample" class="text-grey-4">Un pic entre deux fins de pas reste possible.</div>
      <div class="q-mt-xs"><strong>Conseil</strong> · {{ resolution.advice }}</div>
    </section>

    <details v-if="run.equilibrium" class="q-mt-sm" data-testid="initial-equilibrium">
      <summary class="cursor-pointer" :class="run.equilibrium.is_equilibrium ? 'text-teal-3' : 'text-amber-3'">
        {{ run.equilibrium.is_equilibrium ? 'Équilibre initial vérifié' : 'Départ hors équilibre' }}
      </summary>
      <dl class="q-ml-md text-caption">
        <dt>Résidu normalisé</dt><dd>{{ run.equilibrium.scaled_residual.toExponential(3) }}</dd>
        <dt>Déséquilibre relatif de masse</dt><dd>{{ run.equilibrium.relative_mass_imbalance.toExponential(3) }}</dd>
        <dt>Écart relatif maximal de pression</dt><dd>{{ run.equilibrium.max_relative_pressure_mismatch.toExponential(3) }}</dd>
        <dt>Écart relatif maximal de masse volumique</dt><dd>{{ run.equilibrium.max_relative_density_mismatch.toExponential(3) }}</dd>
      </dl>
      <p class="text-caption">Contrôle du moteur au départ. Les marges et le bilan de la journée sont à examiner séparément.</p>
    </details>
    <p v-else-if="run.status !== 'running'" class="text-caption text-grey-4">Équilibre initial indisponible.</p>

    <template v-if="run.summary">
      <section class="summary-note q-mt-md" :class="{ 'limit-alert': limits?.violated_steps }"
        aria-label="Pression et stock en fin de pas" data-testid="accepted-limits">
        <h4 class="text-subtitle2 q-ma-none">Pression et stock en fin de pas</h4>
        <template v-if="limits">
          <div v-if="limits.minimum">
            Marge minimale
            <strong :class="{ 'text-amber-3': limits.violated_steps }">{{ bar(limits.minimum.margin_pa) }} bar</strong>
            au nœud <strong>{{ limits.minimum.node }}</strong> à {{ elapsed(limits.minimum.time_s) }}
            <span v-if="!run.steps.some(step => step.time_s === limits?.minimum?.time_s)">(instant non publié)</span>.
            Pression {{ bar(limits.minimum.pressure_pa_abs) }} bar abs,
            borne {{ limits.minimum.bound === 'min' ? 'basse' : 'haute' }} de {{ bar(limits.minimum.boundary_pa_abs) }} bar abs.
          </div>
          <div v-if="limits.first_violation" class="text-amber-3">
            Premier dépassement observé à {{ elapsed(limits.first_violation.time_s) }} au nœud {{ limits.first_violation.node }}.
            Fins de pas avec dépassement observé · {{ limits.violated_steps }} sur {{ run.summary.accepted_steps }}.
          </div>
          <div v-else-if="!limits.minimum">Aucune marge de pression disponible.</div>
          <div>Nœuds avec borne · {{ limits.bounded_nodes }} sur {{ limits.node_count }}.
            Couverture des fins de pas sur ces nœuds · {{ coverageLabel(limits.coverage) }}.</div>
        </template>
        <div v-else>Bilan des bornes de pression absent ou incohérent.</div>
        <div v-if="stockGap" class="q-mt-xs">À {{ elapsed(stockGap.time) }}, le stock est inférieur de
          <strong>{{ number(stockGap.gap) }} kg</strong> au minimum des sorties publiées.</div>
        <div class="text-grey-4">État initial exclu. Entre deux fins de pas, un dépassement peut passer inaperçu.</div>
      </section>
      <section v-if="inventory" class="summary-note q-mt-sm" data-testid="daily-inventory">
        <h4 class="text-subtitle2 q-ma-none">Quel stock reste-t-il le lendemain ?</h4>
        <div>Tranches de 24 h écoulées depuis {{ elapsed(inventory.origin) }}, jusqu’à {{ elapsed(inventory.end) }}.
        </div>
        <div class="row items-center q-col-gutter-sm q-mt-xs">
          <div class="col-12 col-sm-auto">
            <q-input v-model="toleranceText" dense outlined dark inputmode="decimal" label="Tolérance de stock (± kg)"
              placeholder="Facultatif" hide-bottom-space :error="!!toleranceText.trim() && tolerance == null"
              error-message="Saisir une masse positive ou nulle." />
          </div>
          <div class="col-12 col-sm" aria-live="polite">
            <template v-if="review">
              <strong :class="{ 'text-amber-3': review.outside || review.missing }">
                {{ review.outside }} hors bande sur {{ review.observed }} clôtures vérifiables.
              </strong>
              <span v-if="review.firstOutside"> Premier écart observé à J{{ review.firstOutside }}.</span>
              <span v-if="review.firstBack"> De nouveau dans la bande à J{{ review.firstBack }}.</span>
              <span v-if="review.missing"> {{ review.missing }} clôtures non vérifiables.</span>
            </template>
            <template v-else>Pour vérifier toutes les clôtures disponibles, saisir la tolérance autour du stock initial.</template>
          </div>
        </div>
        <div v-if="inventory.count > 7" class="row items-center justify-between q-mt-sm">
          <q-btn dense flat no-caps color="cyan-3" icon="chevron_left" label="Jours précédents"
            :disable="inventory.first === 1" @click="pagesBack++" />
          <span>J{{ inventory.first }} à J{{ inventory.last }} sur {{ inventory.count }} jours</span>
          <q-btn dense flat no-caps color="cyan-3" icon-right="chevron_right" label="Jours suivants"
            :disable="!pagesBack" @click="pagesBack--" />
        </div>
        <q-markup-table flat bordered dense dark class="summary-table q-my-xs">
          <thead><tr><th>Fin</th><th>Stock (kg)</th><th>Variation sur 24 h (kg)</th>
            <th v-if="review">Écart au stock initial (kg)</th><th>Plus grand écart de pression (Pa)</th></tr></thead>
          <tbody>
            <tr v-for="row in inventory.rows" :key="row.index">
              <th scope="row">{{ row.index * 24 }} h</th>
              <td>{{ row.stock != null ? number(row.stock) : 'Non publié' }}</td>
              <td>{{ row.change != null ? number(row.change) : 'Indisponible' }}</td>
              <td v-if="review">
                <template v-if="inventory.deviations.has(row.index)">
                  {{ number(inventory.deviations.get(row.index)!) }}
                  <strong v-if="Math.abs(inventory.deviations.get(row.index)!) > tolerance!" class="text-amber-3"> Hors bande</strong>
                </template>
                <template v-else>Indisponible</template>
              </td>
              <td>{{ row.pressure ? number(row.pressure.difference) + ' · ' + row.pressure.node : 'Indisponible' }}</td>
            </tr>
          </tbody>
        </q-markup-table>
        <div>Fin moins début de chaque tranche. La pression compare les mêmes nœuds à deux dates publiées.
          Un stock identique peut masquer une répartition différente. Vérifier les pressions et les débits avant de reconduire les consignes.</div>
      </section>
      <h4 class="text-subtitle2 q-mb-xs q-mt-md">Extrema avant réduction</h4>
      <q-markup-table flat bordered dense dark class="summary-table">
        <thead><tr><th>Sur les pas acceptés</th><th>Minimum</th><th>Maximum</th></tr></thead>
        <tbody>
          <tr v-for="row in extremaRows(run.summary.accepted)" :key="row.label">
            <th scope="row">
              {{ row.label }}
              <small>{{ coverageLabel(row.data.coverage) }}</small>
            </th>
            <td v-for="(extreme, index) in [row.data.min, row.data.max]" :key="index">
              <template v-if="extreme">
                <strong>{{ number(extreme.value) }} {{ row.unit }}</strong>
                <small>{{ locationLabel(extreme.location) }}</small>
                <small :title="`t = ${number(extreme.time_s)} s`">{{ elapsed(extreme.time_s) }}<template v-if="!publishedTimes.has(extreme.time_s)">
                  · hors sorties publiées</template></small>
              </template>
              <span v-else>Indisponible</span>
            </td>
          </tr>
        </tbody>
      </q-markup-table>
      <p class="text-caption text-grey-4 q-mt-sm q-mb-none">
        Défaut de bilan massique cumulé :
        {{ mass(run.summary.residual.signed_kg) }} signé · {{ mass(run.summary.residual.absolute_kg) }} absolu
        · {{ coverageLabel(run.summary.residual.coverage) }}.
      </p>
      <q-expansion-item dense label="État initial, hors pas acceptés" :caption="elapsed(run.summary.initial_time_s)">
        <q-markup-table flat bordered dense dark class="summary-table q-mt-xs">
          <thead><tr><th>Grandeur</th><th>Minimum initial</th><th>Maximum initial</th></tr></thead>
          <tbody>
            <tr v-for="row in extremaRows(run.summary.initial)" :key="row.label">
              <th scope="row">{{ row.label }}<small>{{ coverageLabel(row.data.coverage) }}</small></th>
              <td v-for="(extreme, index) in [row.data.min, row.data.max]" :key="index">
                <template v-if="extreme">
                  {{ number(extreme.value) }} {{ row.unit }}
                  <small>{{ locationLabel(extreme.location) }}</small>
                </template>
                <span v-else>Indisponible</span>
              </td>
            </tr>
          </tbody>
        </q-markup-table>
      </q-expansion-item>
    </template>
    <p v-else class="summary-note q-mt-md">Bilan avant réduction indisponible pour cette exécution.</p>

    <div class="summary-note q-mt-md">
      <div v-if="margin">
        Marge minimale aux bornes de pression du réseau sur les sorties publiées :
        <strong :class="margin.value < 0 ? 'text-amber-3' : ''">{{ number(margin.value) }} Pa</strong>.
        Nœud {{ margin.node }} à {{ elapsed(margin.time) }},
        borne {{ margin.kind === 'min' ? 'basse' : 'haute' }} de {{ number(margin.boundary) }} Pa abs.
      </div>
      <div v-else>Marge sur les bornes nodales indisponible pour les sorties publiées.</div>
      <div class="q-mt-xs">Marge propre à la nomination indisponible dans cette vue.</div>
      <template v-if="run.summary?.stations">
        <h4 class="text-subtitle2 q-mb-xs q-mt-md">Stations sur les pas acceptés</h4>
        <div>{{ coverageLabel(run.summary.station_margin.coverage) }} pour les marges.</div>
        <q-expansion-item v-for="(record, id) in run.summary.stations" :key="id" dense
          :label="String(id)" :caption="modeCounts(record.modes)">
          <q-markup-table flat bordered dense dark class="summary-table q-mt-xs">
            <thead><tr><th>Débit</th><th>Minimum</th><th>Maximum</th></tr></thead>
            <tbody>
              <tr v-for="(flow, label) in { Sortie: record.outlet_kg_s, Combustible: record.fuel_kg_s }" :key="label">
                <th scope="row">{{ label }}<small>{{ coverageLabel(flow.coverage) }}</small></th>
                <td v-for="(point, index) in [flow.min, flow.max]" :key="index">
                  <template v-if="point">
                    {{ number(point.value) }} kg/s
                    <small>{{ elapsed(point.time_s) }}<template v-if="!publishedTimes.has(point.time_s)"> · hors sorties publiées</template></small>
                  </template>
                  <span v-else>Indisponible</span>
                </td>
              </tr>
            </tbody>
          </q-markup-table>
          <q-markup-table v-if="record.margins.length" flat bordered dense dark class="summary-table q-mt-xs">
            <thead><tr><th>Contrainte</th><th>Marge minimale</th><th>Pas concernés</th></tr></thead>
            <tbody>
              <tr v-for="(limit, index) in record.margins" :key="index">
                <th scope="row">{{ limit.equation }}
                  <small>{{ [limit.configuration_id, limit.subject].filter(Boolean).join(' · ') }}</small>
                </th>
                <td>{{ number(limit.min_si) }} {{ units[limit.unit] }}
                  <small>{{ elapsed(limit.time_s) }}<template v-if="!publishedTimes.has(limit.time_s)"> · hors sorties publiées</template></small>
                </td>
                <td :class="{ 'text-amber-3': limit.violated_steps > 0 }">
                  {{ limit.active_steps }} en butée · {{ limit.violated_steps }} en dépassement
                  <small>Sur {{ limit.observed_steps }} pas observés</small>
                  <small v-if="limit.first_violation_s != null">Premier dépassement à {{ elapsed(limit.first_violation_s) }}</small>
                </td>
              </tr>
            </tbody>
          </q-markup-table>
          <p v-else>Aucune contrainte de station évaluée.</p>
        </q-expansion-item>
      </template>
      <div v-else class="q-mt-xs">Marge de station avant réduction indisponible.</div>
      <q-expansion-item v-if="stationMargins.length" dense label="Marges de station aux sorties publiées">
        <q-markup-table flat bordered dense dark class="summary-table q-mt-xs">
          <thead><tr><th>Contrainte</th><th>Marge minimale publiée</th></tr></thead>
          <tbody>
            <tr v-for="item in stationMargins" :key="item.key">
              <th scope="row">
                {{ item.station }} · {{ item.equation }}
                <small v-if="item.subject">{{ item.subject }}</small>
              </th>
              <td>{{ number(item.value_si) }} {{ units[item.unit] }}<small>{{ elapsed(item.time) }}</small></td>
            </tr>
          </tbody>
        </q-markup-table>
      </q-expansion-item>
    </div>
  </section>
</template>

<script setup lang="ts">
import { bar } from '../utils/nominationReview';
import { resolutionValue, transientResolution } from '../utils/transientResolution';
import { dailyInventory, inventoryReview, inventoryTolerance } from '../utils/dailyInventory';
import { computed, ref, watch } from 'vue';
import type { TransientStep } from '../services/apiV2';
import {
  checkedPressureLimits, missedStockMinimum, coverageLabel, elapsed, locationLabel, number, publishedPressureMargin, publishedStationMargins, runStatus,
  type ComparisonRun, type HydraulicExtrema, type PublishedStationMargin,
} from '../utils/transientComparison';

const props = defineProps<{ title: string; run: ComparisonRun }>();

const control = computed(() => props.run.modelStamp?.solver_options?.step_control);
const resolution = computed(() => transientResolution(props.run));
const publishedTimes = computed(() => new Set(props.run.steps.map((step: TransientStep) => step.time_s)));
const acceptedCount = computed(() => props.run.summary?.accepted_steps ?? props.run.acceptedCount);
const lastAccepted = computed(() => props.run.summary ? props.run.summary.last_accepted_time_s : props.run.lastAcceptedTime);
const requestedEnd = computed(() => props.run.summary?.requested_end_s ?? props.run.requestedEnd);
const outsideTable = computed(() => {
  const summary = props.run.summary;
  return summary && [summary.initial, summary.accepted].some(state =>
    [state.node_pressure_pa_abs, state.pipe_pressure_pa_abs].some(pressures =>
      (pressures?.min && pressures.min.value < 1e5) || (pressures?.max && pressures.max.value > 25e6)));
});
const limits = computed(() => checkedPressureLimits(props.run.summary));
const pagesBack = ref(0);
const toleranceText = ref('');
watch(() => [props.run.runId, props.run.summary], () => {
  pagesBack.value = 0;
  toleranceText.value = '';
});
const inventory = computed(() => dailyInventory(props.run, pagesBack.value));
const tolerance = computed(() => inventoryTolerance(toleranceText.value));
const review = computed(() => inventory.value && tolerance.value != null
  ? inventoryReview(inventory.value, tolerance.value) : undefined);
const stockGap = computed(() => missedStockMinimum(props.run));
const margin = computed(() => publishedPressureMargin(props.run));
const stationMargins = computed(() => publishedStationMargins(props.run));
const units: Record<PublishedStationMargin['unit'], string> = {
  pascal: 'Pa', kilogram_per_second: 'kg/s', revolution_per_second: 'tr/s', joule_per_kilogram: 'J/kg',
  cubic_meter_per_second: 'm³/s', watt: 'W', newton_meter: 'N·m', ratio: '',
};

function extremaRows(extrema: HydraulicExtrema) {
  return [
    { label: 'Pression nodale', unit: 'Pa abs', data: extrema.node_pressure_pa_abs },
    { label: 'Pression en conduite', unit: 'Pa abs', data: extrema.pipe_pressure_pa_abs },
    { label: 'Débit à l’entrée des éléments', unit: 'kg/s', data: extrema.element_inlet_flow_kg_s },
    { label: 'Débit en conduite', unit: 'kg/s', data: extrema.pipe_flow_kg_s },
    { label: 'Débit à la sortie des conduites', unit: 'kg/s', data: extrema.pipe_outlet_flow_kg_s },
    { label: 'Stock de gaz', unit: 'kg', data: extrema.linepack_kg },
  ];
}

function modeCounts(modes: Record<string, number>): string {
  return Object.entries(modes).map(([mode, count]) => `${mode} (${count} pas)`).join(' · ');
}

function mass(value: number | null | undefined): string {
  return value == null ? 'indisponible' : `${number(value)} kg`;
}
</script>

<style scoped>
.summary-panel { min-width: 0; }
.summary-heading { display: flex; flex-wrap: wrap; gap: .5rem; justify-content: space-between; align-items: flex-start; }
.summary-heading > div { overflow-wrap: anywhere; }
.provenance { display: grid; grid-template-columns: max-content minmax(0, 1fr); column-gap: .65rem; font-size: .82rem; }
.provenance dd { margin: 0; overflow-wrap: anywhere; }
.summary-table th, .summary-table td { text-align: left; vertical-align: top; white-space: normal; }
.summary-table small { display: block; color: #b0bec5; margin-top: .12rem; }
.summary-note.limit-alert { border-color: #ffca28; }
.summary-note { overflow-wrap: anywhere; font-size: .82rem; padding: .65rem .8rem; border-inline-start: 2px solid #546e7a; background: #243137; }
</style>
