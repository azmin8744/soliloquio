import { NaiveDateTime, UUID } from "./common.ts";

export interface Webhook {
  id: UUID;
  siteId: UUID;
  url: string;
  enabled: boolean;
  /** Values are secret; never returned. */
  headerNames: string[];
  createdAt: NaiveDateTime;
  updatedAt: NaiveDateTime;
}

export type WebhookDeliveryStatus = "PENDING" | "SUCCEEDED" | "FAILED";

export interface WebhookDelivery {
  id: UUID;
  webhookId: UUID;
  eventType: string;
  status: WebhookDeliveryStatus;
  attempts: number;
  lastStatusCode: number | null;
  lastError: string | null;
  nextAttemptAt: NaiveDateTime;
  deliveredAt: NaiveDateTime | null;
  createdAt: NaiveDateTime;
}

export interface WebhookHeader {
  name: string;
  value: string;
}
