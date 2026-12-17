<template>
  <q-layout view="hHh lpR fFf">
    <q-header bordered class="bg-dark">
      <q-toolbar>
        <q-toolbar-title shrink class="text-weight-bold">
          <router-link :to="{ name: 'dashboard' }" class="text-white gazflow-brand">
            <q-icon name="gas_meter" class="q-mr-xs" />GazFlow
          </router-link>
        </q-toolbar-title>
        <q-tabs class="q-ml-md" active-color="blue-3" align="left" inline-label>
          <q-route-tab :to="{ name: 'dashboard' }" exact no-caps label="Études" />
          <q-route-tab :to="{ name: 'map' }" no-caps label="Carte" />
          <q-route-tab :to="{ name: 'transient' }" no-caps label="Transitoire" />
          <q-route-tab :to="{ name: 'transport-plan' }" no-caps label="Plan J/J+1" />
        </q-tabs>
        <q-space />
        <q-btn v-if="identity?.protected" flat no-caps icon="logout" aria-label="Se déconnecter" @click="signOut">
          <span class="gt-sm q-ml-xs">{{ identity.actor }} · {{ roles[identity.role] }}</span>
          <q-tooltip>Se déconnecter de GazFlow</q-tooltip>
        </q-btn>
        <q-btn-dropdown flat no-caps icon="handyman" label="Outils">
          <q-list dark class="bg-dark text-grey-2">
            <q-item v-for="tool in tools" :key="tool.name" :to="{ name: tool.name }" clickable v-close-popup>
              <q-item-section avatar><q-icon :name="tool.icon" /></q-item-section>
              <q-item-section>{{ tool.label }}</q-item-section>
            </q-item>
          </q-list>
        </q-btn-dropdown>
      </q-toolbar>
    </q-header>
    <q-page-container><router-view :key="$route.path" /></q-page-container>
  </q-layout>
</template>

<script setup lang="ts">
import { identity, roles, signOut } from 'src/services/access';

const tools = [
  { name: 'import', icon: 'upload_file', label: 'Importer un réseau' },
  { name: 'contingency', icon: 'shield', label: 'Analyser N-1' },
  { name: 'comparison', icon: 'compare_arrows', label: 'Comparer des nominations' },
  { name: 'capacity', icon: 'speed', label: 'Estimer la capacité' },
  { name: 'calibration', icon: 'tune', label: 'Calibrer' },
  { name: 'workspace', icon: 'analytics', label: "Espace d’étude" },
  { name: 'exports', icon: 'folder_open', label: 'Archives' },
  { name: 'batch', icon: 'dynamic_feed', label: 'Calculs par lot' },
] as const;
</script>

<style scoped>
.gazflow-brand { text-decoration: none; }
</style>
