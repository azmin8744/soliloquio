import { WebhookHeader } from "../domains/webhooks.ts";

export const MAX_WEBHOOK_HEADERS = 5;

/** Drops fully blank rows, trims names. */
export function cleanHeaderRows(rows: WebhookHeader[]): WebhookHeader[] {
  return rows
    .map((r) => ({ name: r.name.trim(), value: r.value }))
    .filter((r) => r.name !== "" || r.value !== "");
}

/** Client-side pre-check; server validates fully. `null` = ok. */
export function headerRowsError(rows: WebhookHeader[]): string | null {
  if (rows.length > MAX_WEBHOOK_HEADERS)
    return `At most ${MAX_WEBHOOK_HEADERS} headers`;
  const seen = new Set<string>();
  for (const r of rows) {
    if (!r.name) return "Header name is required";
    if (!r.value) return `Value for ${r.name} is required`;
    const k = r.name.toLowerCase();
    if (seen.has(k)) return `Duplicate header: ${r.name}`;
    seen.add(k);
  }
  return null;
}
