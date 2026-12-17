import axios from 'axios';

export function formatImportError(err: unknown): string {
  if (axios.isAxiosError(err)) {
    if (err.response?.status === 403) return 'Votre rôle ne permet pas cette opération.';
    const data = err.response?.data as { error?: string; field?: string; reason?: string; object?: string } | undefined;
    if (data?.error) return data.error;
    if (data?.reason) {
      return [data.field, data.object, data.reason].filter(Boolean).join(' · ');
    }
  }
  if (err instanceof Error) return err.message;
  return String(err);
}

/** Alias sémantique pour les erreurs REST/WebSocket (formatage des erreurs de l’API). */
export const formatApiError = formatImportError;
