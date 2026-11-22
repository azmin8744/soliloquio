import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  createWebhook,
  deleteWebhook,
  getWebhookDeliveries,
  getWebhooks,
  rotateWebhookSecret,
  sendTestWebhook,
  updateWebhook,
} from "./api.ts";
import { webhookKeys } from "./keys.ts";
import { UUID } from "../../domains/common.ts";
import { WebhookHeader } from "../../domains/webhooks.ts";
import { UpdateWebhookInput, WebhookMutationResult } from "./types.ts";

const ERRORS = ["ValidationErrorType", "AuthError", "NotFoundError", "DbError"];

/** Error message of a union result, if any. */
export function resultError(r: WebhookMutationResult): string | null {
  return ERRORS.includes(r.__typename) && "message" in r ? r.message : null;
}

export function useWebhooks(siteId: UUID) {
  return useQuery({
    queryKey: webhookKeys.list(siteId),
    queryFn: () => getWebhooks(siteId),
    enabled: !!siteId,
  });
}

export function useWebhookDeliveries(webhookId: UUID, enabled: boolean) {
  return useQuery({
    queryKey: webhookKeys.deliveries(webhookId),
    queryFn: () => getWebhookDeliveries(webhookId),
    enabled,
    // pending rows change in the background
    refetchInterval: enabled ? 5000 : false,
  });
}

function useWebhookMutation<T>(fn: (v: T) => Promise<WebhookMutationResult>) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: fn,
    onSuccess: (data) => {
      if (!resultError(data))
        queryClient.invalidateQueries({ queryKey: webhookKeys.all });
    },
  });
}

export const useCreateWebhook = (siteId: UUID) =>
  useWebhookMutation(
    ({ url, headers }: { url: string; headers: WebhookHeader[] }) =>
      createWebhook(siteId, url, headers),
  );

export const useUpdateWebhook = () =>
  useWebhookMutation((input: UpdateWebhookInput) => updateWebhook(input));

export const useDeleteWebhook = () =>
  useWebhookMutation((id: UUID) => deleteWebhook(id));

export const useRotateWebhookSecret = () =>
  useWebhookMutation((id: UUID) => rotateWebhookSecret(id));

export const useSendTestWebhook = () =>
  useWebhookMutation((id: UUID) => sendTestWebhook(id));
