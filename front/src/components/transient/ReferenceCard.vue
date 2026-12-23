<template>
  <q-card flat bordered class="bg-dark text-grey-2">
    <q-card-section class="reference-heading">
      <div>
        <h2 class="text-subtitle1 q-my-none">Référence retenue</h2>
        <div v-if="reference.day" class="text-body2">
          {{ reference.day.campaign }} · {{ reference.day.label }}
          <span v-if="reference.day.candidate"> · Réglage {{ reference.day.candidate }}</span>
        </div>
        <div class="text-caption text-grey-4">{{ reference.run.networkId || 'Réseau archivé' }} · {{ reference.run.runId }}</div>
      </div>
      <div class="row q-gutter-xs">
        <q-btn v-if="reference.draft" outline color="cyan-3" icon="content_copy" label="Dupliquer la journée" no-caps
          :disable="busy" @click="emit('duplicate')" />
        <q-btn flat icon="close" label="Retirer la référence" no-caps :disable="busy" @click="emit('remove')" />
      </div>
    </q-card-section>
    <q-card-section v-if="reference.draft" class="q-pt-none">
      <div class="text-body2">Configuration du formulaire</div>
      <ul v-if="differences.length" class="q-my-none q-pl-lg text-caption text-grey-4">
        <li v-for="(difference, index) in differences" :key="index">{{ difference }}</li>
      </ul>
      <div v-else class="text-caption text-grey-4">Entrées identiques à la référence.</div>
    </q-card-section>
    <q-card-section v-else class="q-pt-none text-caption text-grey-4">
      Les entrées de cette référence archivée ne sont pas disponibles dans le formulaire.
    </q-card-section>
  </q-card>
</template>

<script setup lang="ts">
import type { TransientReference } from 'src/utils/transientReference';

defineProps<{ reference: TransientReference; differences: string[]; busy: boolean }>();
const emit = defineEmits<{ duplicate: []; remove: [] }>();
</script>

<style scoped>
.reference-heading { display: flex; justify-content: space-between; align-items: flex-start; flex-wrap: wrap; gap: .75rem; overflow-wrap: anywhere; }
</style>
