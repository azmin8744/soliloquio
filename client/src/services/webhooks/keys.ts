export const webhookKeys = {
  all: ["webhooks"] as const,
  list: (siteId: string) => [...webhookKeys.all, "list", siteId] as const,
  deliveries: (webhookId: string) =>
    [...webhookKeys.all, "deliveries", webhookId] as const,
};
