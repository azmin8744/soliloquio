import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { createSite, getSite, getSites, updateSite } from "./api.ts";
import { siteKeys } from "./keys.ts";
import { SiteInput, UpdateSiteInput } from "./types.ts";
import { UUID } from "../../domains/common.ts";

export function useSites(enabled = true) {
  return useQuery({ queryKey: siteKeys.list(), queryFn: getSites, enabled });
}

export function useSite(id: UUID) {
  return useQuery({
    queryKey: siteKeys.detail(id),
    queryFn: () => getSite(id),
    enabled: !!id,
  });
}

export function useCreateSite() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: SiteInput) => createSite(input),
    onSuccess: (data) => {
      if (data.__typename === "Site") {
        queryClient.invalidateQueries({ queryKey: siteKeys.all });
      }
    },
  });
}

export function useUpdateSite() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: UpdateSiteInput) => updateSite(input),
    onSuccess: (data) => {
      if (data.__typename === "Site") {
        queryClient.invalidateQueries({ queryKey: siteKeys.all });
      }
    },
  });
}
