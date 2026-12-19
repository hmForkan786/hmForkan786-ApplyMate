/**
 * Return the URL only when it is an absolute http(s) address.
 *
 * Server-provided links (job apply URLs, discovery evidence) must never be
 * bound to an anchor as javascript:/data: URLs, which would execute in the
 * application's origin when clicked.
 */
export function safeExternalUrl(value: string | null | undefined): string | null {
  if (!value) return null;
  try {
    const url = new URL(value);
    return url.protocol === 'http:' || url.protocol === 'https:' ? url.href : null;
  } catch {
    return null;
  }
}
