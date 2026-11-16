import type { PostSortParams } from "./types.ts";

export const postKeys = {
  all: ["posts"] as const,
  lists: (siteId?: string, sort?: PostSortParams, search?: string) =>
    siteId !== undefined
      ? ([
          ...postKeys.all,
          "list",
          siteId,
          sort ?? null,
          search ?? null,
        ] as const)
      : ([...postKeys.all, "list"] as const),
  details: () => [...postKeys.all, "detail"] as const,
  detail: (id: string) => [...postKeys.details(), id] as const,
};
