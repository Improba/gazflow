<template>
  <router-view v-if="identity" />
  <main v-else class="access-page">
    <q-card flat bordered dark class="bg-dark q-pa-lg access-panel">
      <h1 class="text-h5 q-mt-none">GazFlow</h1>
      <p v-if="pending" role="status">Vérification de l’accès…</p>
      <q-banner v-if="error" class="bg-red-10 text-red-1 q-mb-md" role="alert">{{ error }}</q-banner>
      <template v-if="!pending">
        <q-form v-if="locked && secure" @submit="check(true)">
          <p>Identifiez-vous pour accéder aux études de ce serveur.</p>
          <q-input v-model="token" autofocus outlined dark type="password" label="Jeton personnel"
            autocomplete="off" spellcheck="false" :maxlength="128" />
          <p class="text-caption text-grey-4 q-mt-sm">Le jeton reste en mémoire jusqu’au rechargement de cet onglet.</p>
          <q-btn type="submit" color="primary" no-caps label="Ouvrir les études" :disable="!token" />
        </q-form>
        <p v-else-if="locked">Ouvrez cette application en HTTPS avant de saisir votre jeton.</p>
        <q-btn v-else outline no-caps label="Réessayer" @click="check(false)" />
      </template>
    </q-card>
  </main>
</template>

<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue';
import { identify, identity, resetIdentity, safeOrigin } from './services/access';

const pending = ref(true);
const error = ref('');
const locked = ref(false);
const token = ref('');
const secure = safeOrigin(window.location);
let checkGeneration = 0;

async function check(submit: boolean) {
  const attempt = ++checkGeneration;
  pending.value = true;
  error.value = '';
  try {
    const confirmed = await identify(submit ? token.value : undefined);
    if (attempt !== checkGeneration) return;
    locked.value = !confirmed;
    if (locked.value && submit) error.value = 'Accès refusé. Vérifiez votre jeton.';
  } catch {
    if (attempt === checkGeneration) {
      error.value = submit ? 'Vérifiez le jeton et la disponibilité du service.' : 'Impossible de vérifier les droits sur ce serveur.';
    }
  } finally {
    if (attempt === checkGeneration) {
      token.value = '';
      pending.value = false;
    }
  }
}

function leaveDocument() {
  if (identity.value?.protected === false) return;
  checkGeneration++;
  token.value = '';
  resetIdentity();
}

function restoreDocument(event: PageTransitionEvent) {
  if (event.persisted && !identity.value) window.location.reload();
}

onMounted(() => {
  window.addEventListener('pagehide', leaveDocument);
  window.addEventListener('pageshow', restoreDocument);
  void check(false);
});
onUnmounted(() => {
  window.removeEventListener('pagehide', leaveDocument);
  window.removeEventListener('pageshow', restoreDocument);
});
</script>

<style scoped>
.access-page { min-height: 100dvh; display: grid; place-items: center; padding: 1rem; }
.access-panel { width: min(26rem, 100%); border: 1px solid #2b3f53; border-radius: 12px; }
.access-panel.bg-dark { background: #142333 !important; color: #edf4fa; }
.access-panel h1 { font-weight: 600; letter-spacing: -.5px; }
.access-panel .bg-primary { background: #4cd4be !important; color: #0a2427 !important; border-radius: 7px; }
</style>
