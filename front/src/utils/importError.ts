import axios, { type AxiosError } from 'axios';

/** Corps d'erreur structuré renvoyé par l'API (`Problem` v2 : `field`, `reason`, `object`). */
interface ApiErrorBody {
  error?: string;
  field?: string;
  reason?: string;
  object?: string;
}

/** Longueur maximale d'un corps texte brut repris tel quel dans le message. */
const MAX_PLAIN_DETAIL = 300;

/**
 * Libellé français d'une réponse HTTP sans corps structuré (413 du proxy ou d'Axum,
 * 502 d'une passerelle, etc.), au lieu de « Request failed with status code … ».
 */
export function httpStatusMessage(status: number): string {
  switch (status) {
    case 400:
      return 'Requête refusée par le serveur (400) : données invalides.';
    case 401:
      return 'Session expirée ou accès non authentifié (401) : reconnectez-vous.';
    case 403:
      return 'Votre rôle ne permet pas cette opération.';
    case 404:
      return 'Ressource introuvable sur le serveur (404).';
    case 408:
      return 'Le serveur a mis trop de temps à recevoir la requête (408). Réessayez.';
    case 409:
      return 'Conflit avec l’état du serveur (409) : rechargez puis réessayez.';
    case 413:
      return 'Requête trop volumineuse pour le serveur (413) : réduisez la taille du réseau ou du fichier envoyé.';
    case 415:
      return 'Format de requête non accepté par le serveur (415).';
    case 422:
      return 'Données refusées par le serveur (422).';
    case 429:
      return 'Trop de requêtes en cours (429) : patientez quelques instants puis réessayez.';
    case 500:
      return 'Erreur interne du serveur (500).';
    case 502:
      return 'Le serveur GazFlow ne répond pas derrière la passerelle (502) : il est peut-être arrêté ou en redémarrage.';
    case 503:
      return 'Service momentanément indisponible (503) : serveur occupé ou en maintenance, réessayez plus tard.';
    case 504:
      return 'Délai dépassé côté passerelle (504) : le calcul ou le serveur a mis trop de temps à répondre.';
    default:
      if (status >= 500) return `Erreur du serveur (${status}).`;
      return `Requête refusée par le serveur (${status}).`;
  }
}

/** Message français pour une requête restée sans réponse (coupure réseau, délai, annulation). */
function noResponseMessage(err: AxiosError): string {
  switch (err.code) {
    case 'ECONNABORTED':
    case 'ETIMEDOUT':
      return 'Délai dépassé : le serveur n’a pas répondu à temps.';
    case 'ERR_CANCELED':
      return 'Requête annulée.';
    default:
      return 'Serveur injoignable : vérifiez la connexion réseau ou que le service GazFlow est démarré.';
  }
}

/** Corps texte brut court et lisible (par exemple un rejet JSON d'Axum), sinon `null`. */
function plainDetail(data: unknown): string | null {
  if (typeof data !== 'string') return null;
  const text = data.trim();
  if (!text || text.length > MAX_PLAIN_DETAIL || text.startsWith('<')) return null;
  return text;
}

/**
 * Transforme une erreur d'appel à l'API en message français affichable.
 *
 * Ordre : 403 (rôle) ; corps structuré (`error`, ou `field · object · reason`) ;
 * statut HTTP sans corps structuré (libellé français, suivi du texte brut court du
 * serveur s'il y en a un) ; absence de réponse (coupure, délai) ; message de l'erreur.
 */
export function formatImportError(err: unknown): string {
  if (axios.isAxiosError(err)) {
    const response = err.response;
    if (response?.status === 403) return httpStatusMessage(403);
    const data = response?.data as ApiErrorBody | undefined;
    if (data && typeof data === 'object') {
      if (data.error) return data.error;
      if (data.reason) {
        return [data.field, data.object, data.reason].filter(Boolean).join(' · ');
      }
    }
    if (response) {
      const label = httpStatusMessage(response.status);
      const detail = plainDetail(response.data);
      return detail ? `${label} Détail : ${detail}` : label;
    }
    return noResponseMessage(err);
  }
  if (err instanceof Error) return err.message;
  return String(err);
}

/** Alias sémantique pour les erreurs REST/WebSocket (formatage des erreurs de l’API). */
export const formatApiError = formatImportError;
