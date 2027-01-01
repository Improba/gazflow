import { invoke } from '@tauri-apps/api/core';

/** True in the installed application, whose window exposes the Tauri bridge. */
export const isDesktop = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

/** Where a saved revision or study lives, in the words of each version. */
export const savedPlace = isDesktop ? 'sur ce poste' : 'sur ce serveur';

export interface DesktopSettings {
  /** Processors visible to the application. */
  available: number;
  /** Upper bound on computation threads, also used in automatic mode. */
  default_threads: number;
  /** Effective manual limit after clamping, or null in automatic mode. */
  max_threads: number | null;
  data_dir: string;
  version: string;
}

export const desktop = {
  settings: () => invoke<DesktopSettings>('desktop_settings'),
  /** Restarts the engine, then reloads the window. */
  setMaxThreads: (maximum: number | null) => invoke<void>('set_max_threads', { maximum }),
  openDataDir: () => invoke<void>('open_data_dir'),
  openLicenses: () => invoke<void>('open_licenses'),
  /** Resolves to false when the user closes the dialog. */
  async saveFile(blob: Blob, filename: string): Promise<boolean> {
    const bytes = new Uint8Array(await blob.arrayBuffer());
    return invoke<boolean>('save_file', bytes, { headers: { 'x-file-name': encodeURIComponent(filename) } });
  },
};
