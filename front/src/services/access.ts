import { computed, readonly, shallowRef } from 'vue';

export const roles = {
  reader: 'Lecture', editor: 'Édition', validator: 'Validation', admin: 'Administration',
} as const;

type Identity =
  | { protected: false; actor: null; role: null }
  | { protected: true; actor: string; role: keyof typeof roles };

const session = shallowRef<Identity>();
export const identity = readonly(session);
export const canEditStudies = computed(() => session.value?.protected === false
  || session.value?.role === 'editor' || session.value?.role === 'admin');
export const canValidateNominations = computed(() => session.value?.protected === false
  || session.value?.role === 'validator' || session.value?.role === 'admin');
export const canApproveRuns = computed(() => session.value?.protected === true && canValidateNominations.value);
// Never put the secret in a URL, a store, an archive or browser storage.
let credential: string | undefined;
let sessionGeneration = 0;

// Shared browser profiles must not retain an authenticated user's study data.
let volatile = new Map<string, string>();
type LocalData = Pick<Storage, 'getItem' | 'setItem' | 'removeItem'>;

export function studyStorage(): LocalData {
  if (session.value?.protected === false) return window.localStorage;
  const memory = volatile;
  return {
    getItem: key => memory.get(key) ?? null,
    setItem: (key, value) => { if (memory === volatile) memory.set(key, value); },
    removeItem: key => { memory.delete(key); },
  };
}

export function resetIdentity() {
  volatile.clear();
  volatile = new Map();
  sessionGeneration++;
  credential = undefined;
  session.value = undefined;
}

export function safeOrigin(origin: Pick<Location, 'protocol' | 'hostname'>): boolean {
  return origin.protocol === 'https:' ||
    (origin.protocol === 'http:' && ['localhost', '127.0.0.1', '[::1]'].includes(origin.hostname));
}

export function authorize(path: string) {
  if (!credential) return undefined;
  if (!path.startsWith('/') || path.startsWith('//') || path.includes('\\')) {
    throw new Error('Adresse de service invalide.');
  }
  return 'Bearer ' + credential;
}

/** The desktop window is recognized by its own same-origin cookie. The web service sets none.
 * A 401 requests login. All other unexpected responses keep the workspace closed. */
export async function identify(token?: string): Promise<boolean> {
  resetIdentity();
  const attempt = sessionGeneration;
  if (token !== undefined) {
    if (!safeOrigin(location)) throw new Error('Une connexion HTTPS est nécessaire.');
    if (!/^[a-zA-Z0-9_-]{43,128}$/.test(token)) throw new Error('Format du jeton invalide.');
  }
  const response = await fetch('/api/v2/identity', {
    headers: token ? { Authorization: 'Bearer ' + token } : {},
    redirect: 'error', cache: 'no-store', credentials: 'same-origin', signal: AbortSignal.timeout(15000),
  });
  if (attempt !== sessionGeneration) return false;
  if (response.status === 401) return false;
  if (!response.ok) throw new Error('Vérification des droits indisponible.');
  const result = await response.json();
  if (attempt !== sessionGeneration) return false;
  if (!token && result?.protected === false && result.actor === null && result.role === null) {
    session.value = { protected: false, actor: null, role: null };
  } else if (token && result?.protected === true && typeof result.actor === 'string' &&
    result.actor && typeof result.role === 'string' && Object.hasOwn(roles, result.role)) {
    credential = token;
    session.value = { protected: true, actor: result.actor, role: result.role };
  } else {
    throw new Error('Réponse d’identité invalide.');
  }
  return true;
}

export function signOut() {
  resetIdentity();
  // Clear all study state before another user can open the same tab.
  window.location.reload();
}
