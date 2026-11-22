import { Webhook, WebhookDelivery } from "../../domains/webhooks.ts";
import { UUID } from "../../domains/common.ts";

interface Message {
  message: string;
}

export type WebhookMutationResult =
  | ({ __typename: "Webhook" } & Webhook)
  | { __typename: "WebhookWithSecret"; webhook: Webhook; secret: string }
  | { __typename: "DeletedWebhook"; id: UUID }
  | ({ __typename: "WebhookDelivery" } & WebhookDelivery)
  | ({
      __typename:
        "ValidationErrorType" | "AuthError" | "NotFoundError" | "DbError";
    } & Message);

export interface UpdateWebhookInput {
  id: UUID;
  url?: string;
  enabled?: boolean;
  headers?: { name: string; value: string }[];
}
