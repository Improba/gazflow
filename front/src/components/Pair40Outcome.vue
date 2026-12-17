<template>
  <div class="q-mt-sm">
    <p class="text-caption text-grey-4 q-my-none">
      Synthèse déclarative du banc simulé. Le lecteur indépendant contrôle les journaux.
      Le circuit d’approbation porte sur les études du serveur.
    </p>
    <p class="q-my-sm text-weight-medium">
      {{ report.preferred ? `Préférence déclarée pour la conduite ${report.preferred}`
        : report.status === 'classement ouvert' ? 'Classement ouvert' : 'Preuve inexploitable' }}
    </p>
    <p v-if="report.reason" class="q-mt-none text-amber-3">{{ report.reason }}</p>

    <template v-if="report.measures">
      <dl class="indicators">
        <div>
          <dt>Demande nominale de référence</dt>
          <dd>{{ kilograms(report.measures.demand) }}</dd>
        </div>
        <div>
          <dt>Stock initial commun</dt>
          <dd>{{ kilograms(report.measures.opening) }}</dd>
        </div>
      </dl>
      <dl class="indicators">
        <div v-for="run in runs" :key="run">
          <dt>Conduite {{ run }}</dt>
          <dd>Combustible estimé · {{ range(report.measures.fuel[run]) }}</dd>
          <dd>Stock final · {{ kilograms(report.measures.stocks[run]) }}</dd>
        </div>
      </dl>
      <dl class="indicators">
        <div v-for="item in checks" :key="item.label">
          <dt>{{ item.label }}</dt>
          <dd>{{ integer.format(item.check.checked) }} sur {{ integer.format(item.check.clients * item.check.samples) }}</dd>
          <dd v-if="item.check.maxima">
            Écart maximal entre A et B · {{ item.check.maxima[2] === 0 ? '0' : small.format(item.check.maxima[2]) }} {{ item.unit }}
          </dd>
          <dd v-if="item.check.issue" class="text-amber-3">{{ item.check.issue }}</dd>
        </div>
      </dl>
      <p class="text-caption text-grey-4 q-mb-sm">
        Plages issues des trois intégrations du combustible sur ce banc. Valeurs arrondies à l’affichage.
      </p>
    </template>

    <details v-if="report.source">
      <summary>Provenance déclarée</summary>
      <p class="q-my-xs">Deux passages annoncés concordants.</p>
      <dl class="digests">
        <dt>Consignes nominales · SHA-256</dt><dd><code>{{ report.source.nominal }}</code></dd>
        <dt>Premier journal · SHA-256</dt><dd><code>{{ report.source.first }}</code></dd>
        <dt>Second journal · SHA-256</dt><dd><code>{{ report.source.second }}</code></dd>
      </dl>
    </details>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import type { Pair40Review } from 'src/utils/pair40Review';

const props = defineProps<{ report: Pair40Review }>();
const runs = ['A', 'B'] as const;
const integer = new Intl.NumberFormat('fr-FR', { maximumFractionDigits: 0 });
const quantity = new Intl.NumberFormat('fr-FR', { maximumFractionDigits: 3 });
const small = new Intl.NumberFormat('fr-FR', { notation: 'scientific', maximumSignificantDigits: 4 });
const checks = computed(() => {
  const data = props.report.measures;
  return data ? [
    { label: 'Masses horaires comparées', check: data.mass, unit: 'kg' },
    { label: 'Débits de fin de pas comparés', check: data.flow, unit: 'kg/s' },
  ] : [];
});

function kilograms(value: number | null): string {
  return value === null ? 'indisponible' : `${quantity.format(value)} kg`;
}

function range(values: readonly number[] | null): string {
  return values === null ? 'indisponible'
    : `${quantity.format(Math.min(...values))} à ${quantity.format(Math.max(...values))} kg`;
}
</script>

<style scoped>
.indicators {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 15rem), 1fr));
  gap: .5rem 1rem;
  margin: .75rem 0;
  overflow-wrap: anywhere;
}

dt { font-weight: 600; }
dd { margin: 0; }
.digests { overflow-wrap: anywhere; }
.digests dd + dt { margin-top: .5rem; }
</style>
