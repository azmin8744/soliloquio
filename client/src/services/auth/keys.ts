export const authKeys = {
  all: ["auth"] as const,
  user: () => [...authKeys.all, "user"] as const,
  apiKeys: (siteId: string) => [...authKeys.all, "apiKeys", siteId] as const,
};
