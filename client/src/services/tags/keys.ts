export const tagKeys = {
  all: ["tags"] as const,
  list: (siteId: string) => [...tagKeys.all, "list", siteId] as const,
};
