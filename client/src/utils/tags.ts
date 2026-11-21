/** Appends `raw` unless blank or already present (case-insensitive). */
export function addTag(value: string[], raw: string): string[] {
  const name = raw.trim();
  if (!name) return value;
  const lower = name.toLowerCase();
  if (value.some((v) => v.toLowerCase() === lower)) return value;
  return [...value, name];
}

/** 1-based page slice; page clamped to 1..totalPages (e.g. after deletes). */
export function paginate<T>(
  items: T[],
  page: number,
  size: number,
): { items: T[]; page: number; totalPages: number } {
  const totalPages = Math.max(1, Math.ceil(items.length / size));
  const p = Math.min(Math.max(1, page), totalPages);
  return { items: items.slice((p - 1) * size, p * size), page: p, totalPages };
}

/** Case-insensitive substring match on name or slug; blank query = all. */
export function filterTags<T extends { name: string; slug: string }>(
  tags: T[],
  query: string,
): T[] {
  const q = query.trim().toLowerCase();
  if (!q) return tags;
  return tags.filter(
    (t) => t.name.toLowerCase().includes(q) || t.slug.includes(q),
  );
}

/**
 * Tag names to keep after save. Server canonicalizes (e.g. "rust" -> existing
 * "Rust", dedupes by slug); adopt its names unless the user edited tags
 * while the save was in flight.
 */
export function reconcileTags(
  current: string[],
  sent: string[],
  saved: string[],
): string[] {
  return current === sent ? saved : current;
}
