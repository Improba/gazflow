<template>
  <q-page padding class="gf-page">
    <div class="gf-heading">
      <div>
        <h1>Réglages de l’application</h1>
        <p>Les réseaux, les études et les calculs restent sur ce poste.</p>
      </div>
    </div>
    <q-banner v-if="error" class="bg-red-10 text-red-1 q-mb-md" role="alert">{{ error }}</q-banner>
    <div v-if="settings" class="settings">
      <q-card dark flat bordered>
        <q-form @submit="apply">
          <q-card-section>
            <h2 class="text-h6 q-my-none">Puissance de calcul</h2>
            <q-toggle v-model="automatic" dark color="primary" class="q-mt-sm"
              :label="`Automatique, ${threads(settings.default_threads)} sur ${settings.available}`" />
            <q-input v-if="!automatic" v-model.number="chosen" type="number" dark outlined dense class="q-mt-sm"
              label="Nombre maximal de threads" :min="1" :max="settings.default_threads" step="1"
              :rules="[valid]" :hint="`De 1 à ${settings.default_threads}`" />
            <p class="text-caption text-grey-4 q-mt-md q-mb-none">
              GazFlow utilise au maximum la moitié des threads disponibles, avec un minimum de 1 et
              un plafond de 4. Vous pouvez réduire ce nombre. Les études simultanées se le partagent.
            </p>
          </q-card-section>
          <q-card-actions align="right">
            <q-btn type="submit" color="primary" no-caps label="Appliquer et redémarrer le moteur"
              :loading="busy" :disable="!changed || (!automatic && valid(chosen) !== true)" />
          </q-card-actions>
        </q-form>
      </q-card>
      <q-card dark flat bordered>
        <q-card-section>
          <h2 class="text-h6 q-my-none">Données</h2>
          <p class="path q-mt-sm">{{ settings.data_dir }}</p>
          <q-btn outline no-caps icon="folder_open" label="Ouvrir le dossier" @click="attempt(desktop.openDataDir)" />
          <p class="text-caption text-grey-4 q-mt-md q-mb-none">
            Fermez GazFlow avant de copier ce dossier pour le sauvegarder.
          </p>
        </q-card-section>
      </q-card>
      <q-card dark flat bordered>
        <q-card-section>
          <h2 class="text-h6 q-my-none">À propos</h2>
          <p class="q-mt-sm">GazFlow {{ settings.version }}</p>
          <q-btn outline no-caps icon="gavel" label="Licences des composants" @click="attempt(desktop.openLicenses)" />
        </q-card-section>
      </q-card>
    </div>
  </q-page>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { useQuasar } from 'quasar';
import { desktop, type DesktopSettings } from 'src/services/desktop';

const quasar = useQuasar();
const settings = ref<DesktopSettings>();
const automatic = ref(true);
const chosen = ref<number | string>(1);
const busy = ref(false);
const error = ref('');

const requested = computed(() => automatic.value ? null : Number(chosen.value));
const changed = computed(() => settings.value !== undefined && requested.value !== settings.value.max_threads);
const threads = (count: number) => count > 1 ? `${count} threads` : '1 thread';

function valid(value: number | string): true | string {
  const count = Number(value);
  return Number.isInteger(count) && count >= 1 && count <= (settings.value?.default_threads ?? 1)
    || `Entrez un nombre entier de 1 à ${settings.value?.default_threads ?? 1}.`;
}

async function attempt(action: () => Promise<void>) {
  error.value = '';
  try {
    await action();
  } catch (failure) {
    error.value = String(failure);
  }
}

function apply() {
  quasar.dialog({
    title: 'Redémarrer le moteur ?',
    message: 'Une étude ouverte en cours de calcul sera interrompue. Les calculs de la file reprendront après le redémarrage.',
    dark: true,
    cancel: { label: 'Annuler', flat: true, noCaps: true },
    ok: { label: 'Redémarrer', color: 'primary', noCaps: true },
  }).onOk(async () => {
    busy.value = true;
    await attempt(() => desktop.setMaxThreads(requested.value));
    busy.value = false;
  });
}

onMounted(() => attempt(async () => {
  const current = await desktop.settings();
  settings.value = current;
  automatic.value = current.max_threads === null;
  chosen.value = current.max_threads ?? current.default_threads;
}));
</script>

<style scoped>
.settings { display: grid; gap: 1rem; max-width: 44rem; margin-top: 1rem; }
.path { overflow-wrap: anywhere; font-family: monospace; }
</style>
