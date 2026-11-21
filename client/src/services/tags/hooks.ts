import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { deleteTag, getTags, renameTag } from "./api.ts";
import { tagKeys } from "./keys.ts";
import { postKeys } from "../posts/keys.ts";
import { UUID } from "../../domains/common.ts";

export function useTags(siteId: UUID) {
  return useQuery({
    queryKey: tagKeys.list(siteId),
    queryFn: () => getTags(siteId),
    enabled: !!siteId,
  });
}

/** Tag edits change post.tags too. */
function useInvalidateTagged() {
  const queryClient = useQueryClient();
  return () => {
    queryClient.invalidateQueries({ queryKey: tagKeys.all });
    queryClient.invalidateQueries({ queryKey: postKeys.all });
  };
}

export function useRenameTag() {
  const invalidate = useInvalidateTagged();
  return useMutation({
    mutationFn: ({ id, name }: { id: UUID; name: string }) =>
      renameTag(id, name),
    onSuccess: (data) => {
      if (data.__typename === "Tag") invalidate();
    },
  });
}

export function useDeleteTag() {
  const invalidate = useInvalidateTagged();
  return useMutation({
    mutationFn: (id: UUID) => deleteTag(id),
    onSuccess: (data) => {
      if (data.__typename === "DeletedTag") invalidate();
    },
  });
}
