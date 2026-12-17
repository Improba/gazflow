import { inject, onBeforeUnmount, provide, shallowRef, type InjectionKey, type ShallowRef } from 'vue';
import { useRoute } from 'vue-router';
import type { NetworkCatalog } from 'src/services/apiV2';

type Catalog = NetworkCatalog['networks'];
const selection: InjectionKey<ShallowRef<string | undefined>> = Symbol('study-network');

// Scoped to the authenticated layout. No storage, archived data or credentials.
export function provideStudyNetwork() {
  const network = shallowRef<string>();
  provide(selection, network);
  return network;
}

export function initialNetwork(networks: Catalog, requested: unknown, remembered?: string) {
  const id = requested === undefined ? remembered : requested;
  if (id === undefined) return networks.find(item => item.recommended_demo)?.id ?? networks[0]?.id;
  if (typeof id !== 'string' || !id || !networks.some(item => item.id === id)) {
    throw new Error('Réseau indisponible dans le catalogue. Sélectionnez un autre réseau ou vérifiez le lien.');
  }
  return id;
}

export function useStudyNetwork() {
  const network = inject(selection, undefined);
  const route = useRoute();
  let active = true;
  onBeforeUnmount(() => { active = false; });
  return {
    choose(catalog: Catalog) {
      // A run identifies an archived revision. Never infer it from the form selection.
      return initialNetwork(catalog, route.query.run ? undefined : route.query.network,
        route.query.run ? undefined : network?.value);
    },
    remember(id?: string) {
      if (network && id && active) network.value = id;
    },
  };
}
