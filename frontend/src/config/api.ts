/**
 * Single source of truth for the backend origin used by the Vue SPA.
 *
 * VITE_API_URL is a build-time value:
 * - leave it empty for same-origin Laravel hosting and for the local Vite proxy;
 * - set it only for an approved split-origin or Tauri backend origin.
 *
 * It is a public URL, never a secret. Gmail, AI and database credentials stay
 * backend-only.
 */
export const API_ROOT = (import.meta.env.VITE_API_URL as string | undefined) ?? '';

export const API_V1_ROOT = `${API_ROOT}/api/v1`;
