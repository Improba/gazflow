<template>
  <q-layout view="lHh Lpr lFf" class="gf-layout">
    <a class="skip-main" href="#study-content">Aller à l’étude</a>
    <q-header v-if="compact" class="gf-mobile-head">
      <q-toolbar>
        <q-btn flat round dense icon="menu" aria-label="Ouvrir la navigation" :aria-expanded="drawer" @click="drawer = true" />
        <router-link :to="{ name: 'dashboard' }" class="brand">GazFlow</router-link>
        <q-space />
        <q-btn flat round dense icon="folder_open" aria-label="Ouvrir les archives" :to="{ name: 'exports' }" />
      </q-toolbar>
    </q-header>
    <q-drawer v-model="drawer" show-if-above :width="260" :breakpoint="999" class="gf-sidebar">
      <div v-if="drawer || !compact" class="navigation">
        <div class="brand-row">
          <router-link :to="{ name: 'dashboard' }" class="brand" aria-label="GazFlow, accueil">
            <svg width="32" height="32" viewBox="0 0 32 32" fill="none" aria-hidden="true">
              <path d="M25 8A12 12 0 1 0 27.1 20H15" stroke="#61ddcb" stroke-width="4" stroke-linecap="round"/>
              <path d="M10 13h8l6-6h5" stroke="#8ebcff" stroke-width="3" stroke-linejoin="round" stroke-linecap="round"/>
              <circle cx="10" cy="13" r="3" fill="#8ebcff"/>
            </svg>GazFlow
          </router-link>
          <q-btn v-if="compact" flat round dense icon="close" aria-label="Fermer la navigation" @click="drawer = false" />
        </div>
        <nav aria-label="Navigation principale">
          <section v-for="group in groups" :key="group.title" :aria-label="group.title">
            <h2>{{ group.title }}</h2>
            <router-link v-for="item in group.items" :key="item.name"
              class="nav-link" :class="{ current: current === item.name }"
              :aria-current="current === item.name ? 'page' : undefined"
              :to="current === item.name ? $route.fullPath : { name: item.name }"
              @click="closeOnMobile">
              <q-icon :name="item.icon" aria-hidden="true" size="19px" />{{ item.label }}
            </router-link>
          </section>
        </nav>
        <div class="account">
          <div v-if="workNetwork" class="selection">
            <span>Réseau de travail</span>
            <strong :title="workNetwork">{{ workNetwork }}</strong>
          </div>
          <div v-if="identity?.protected" class="role">
            <span class="ellipsis">{{ identity.actor }}<br><small>{{ roles[identity.role] }}</small></span>
            <q-btn flat round dense icon="logout" aria-label="Se déconnecter" @click="signOut">
              <q-tooltip>Se déconnecter de GazFlow</q-tooltip>
            </q-btn>
          </div>
        </div>
      </div>
    </q-drawer>
    <q-page-container id="study-content" tabindex="-1">
      <router-view :key="$route.name === 'dashboard' ? $route.fullPath : $route.path" />
    </q-page-container>
  </q-layout>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useQuasar } from 'quasar';
import { useRoute } from 'vue-router';
import { provideStudyNetwork } from 'src/composables/studyNetwork';
import { identity, roles, signOut } from 'src/services/access';
import { isDesktop } from 'src/services/desktop';

const groups = [
  { title: 'Faisabilité', items: [
    { name: 'dashboard', icon: 'fact_check', label: 'Étude de réseau' },
    { name: 'comparison', icon: 'compare_arrows', label: 'Comparer les nominations' },
    { name: 'capacity', icon: 'speed', label: 'Capacité par sortie' },
    { name: 'contingency', icon: 'alt_route', label: 'Indisponibilités N-1' },
  ] },
  { title: 'Planification', items: [
    { name: 'transient', icon: 'timeline', label: 'Étude transitoire' },
    { name: 'transport-plan', icon: 'date_range', label: 'Plan de transport J/J+1' },
    { name: 'batch', icon: 'dynamic_feed', label: 'Calculs par lot' },
  ] },
  { title: 'Réseau', items: [
    { name: 'map', icon: 'map', label: 'Carte et révisions' },
    { name: 'import', icon: 'upload_file', label: 'Importer un réseau' },
    { name: 'calibration', icon: 'tune', label: 'Calibrer le modèle' },
  ] },
  { title: 'Dossiers', items: [
    { name: 'exports', icon: 'folder_open', label: 'Archives d’étude' },
    ...(isDesktop ? [{ name: 'settings', icon: 'settings', label: 'Réglages' }] : []),
  ] },
];
const route = useRoute();
const workNetwork = provideStudyNetwork();
const current = computed(() => route.name === 'workspace' ? 'map' : route.name);
const quasar = useQuasar();
const compact = computed(() => quasar.screen.width < 1000);
const drawer = ref(!compact.value);
function closeOnMobile() {
  if (compact.value) drawer.value = false;
}
watch(current, name => {
  const item = groups.map(group => group.items.find(entry => entry.name === name)).find(Boolean);
  document.title = item ? item.label + ' · GazFlow' : 'GazFlow';
}, { immediate: true });
</script>

<style scoped>
.skip-main { position: fixed; top: -8rem; left: 1rem; z-index: 4000; padding: 1rem; background: #102330; color: white; }
.skip-main:focus { top: .5rem; }
.navigation { display: flex; flex-direction: column; min-height: 100%; padding: 0 14px; background: #0c1621; border-right: 1px solid #253649; }
.brand-row, .role { display: flex; align-items: center; justify-content: space-between; }
.brand-row { padding: 25px 10px 8px; }
.brand { display: inline-flex; gap: 10px; align-items: center; font-size: 23px; letter-spacing: -.7px; color: #f3f8ff; font-weight: 700; text-decoration: none; }
nav { flex: 1; padding-bottom: 20px; }
nav h2 { font-size: 11px; font-weight: 600; text-transform: uppercase; letter-spacing: 1.4px; line-height: 16px; color: #8dabc0; margin: 24px 12px 7px; }
.nav-link { display: flex; gap: 10px; font-size: 13.5px; font-weight: 500; align-items: center; padding: 10px; min-height: 42px; border-radius: 7px; margin-bottom: 2px; text-decoration: none; color: #c3d4e4; }
.nav-link .q-icon { color: #8faec4; }
.nav-link:hover { background: #192938; color: white; }
.nav-link.current { color: #7ae9d5; background: #103735; }
.nav-link.current .q-icon { color: inherit; }
.account:not(:empty) { border-top: 1px solid #273646; padding: 16px 10px 21px; }
.role { gap: .5rem; }
.role small, .selection span { color: #9fb3c6; font-size: 12px; }
.selection strong { display: block; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; font-weight: 500; }
.selection + .role { margin-top: 16px; }
.gf-mobile-head { background: #0c1621; border-bottom: 1px solid #273646; }
.gf-mobile-head .brand { margin-left: .75rem; font-size: 19px; }
/* Quasar updates its inline desktop offsets after the viewport change. */
@media (max-width: 999px) {
  #study-content { padding-left: 0 !important; }
  .gf-mobile-head { left: 0 !important; }
}
@media (max-height: 825px) {
  .brand-row { padding-top: 16px; }
  nav h2 { margin-top: 14px; }
  .nav-link { min-height: 37px; padding-block: 8px; }
}
</style>
