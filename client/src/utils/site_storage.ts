const LAST_SITE_KEY = "soliloquio_last_site";

/** Editor recovery key, namespaced per site. */
export function recoveryKey(siteId: string): string {
  return `soliloquio_editor_recovery_${siteId}`;
}

export function getLastSite(): string | null {
  try {
    return localStorage.getItem(LAST_SITE_KEY);
  } catch {
    return null;
  }
}

export function setLastSite(siteId: string): void {
  try {
    localStorage.setItem(LAST_SITE_KEY, siteId);
  } catch {
    /* noop */
  }
}

/** Last used site if still owned, else first. */
export function pickSite(
  siteIds: string[],
  last: string | null,
): string | null {
  if (last && siteIds.includes(last)) return last;
  return siteIds[0] ?? null;
}
