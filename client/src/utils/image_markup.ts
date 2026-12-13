// display size; null = unset (plain Markdown)
export type DisplaySize = "s" | "m" | "l";

const escapeAttr = (s: string) =>
  s
    .replaceAll("&", "&amp;")
    .replaceAll('"', "&quot;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;");

/** insert text: no size -> `![alt](url)`, size -> `<img class="size-*">` */
export function imageMarkup(
  url: string,
  alt: string,
  size: DisplaySize | null,
): string {
  if (!size) return `![${alt}](${url})`;
  return `<img src="${escapeAttr(url)}" alt="${escapeAttr(alt)}" class="size-${size}">`;
}
