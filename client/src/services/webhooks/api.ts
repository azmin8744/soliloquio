import { getGraphQLClient } from "../../utils/graphql_client.ts";
import {
  Webhook,
  WebhookDelivery,
  WebhookHeader,
} from "../../domains/webhooks.ts";
import { UUID } from "../../domains/common.ts";
import { UpdateWebhookInput, WebhookMutationResult } from "./types.ts";

const WEBHOOK_FIELDS = `id siteId url enabled headerNames createdAt updatedAt`;
const DELIVERY_FIELDS = `id webhookId eventType status attempts lastStatusCode lastError nextAttemptAt deliveredAt createdAt`;

const RESULT = `
  __typename
  ... on Webhook { ${WEBHOOK_FIELDS} }
  ... on WebhookWithSecret { secret webhook { ${WEBHOOK_FIELDS} } }
  ... on DeletedWebhook { id }
  ... on WebhookDelivery { ${DELIVERY_FIELDS} }
  ... on ValidationErrorType { message }
  ... on AuthError { message }
  ... on NotFoundError { message }
  ... on DbError { message }
`;

const WEBHOOKS_QUERY = `query Webhooks($siteId: UUID!) { webhooks(siteId: $siteId) { ${WEBHOOK_FIELDS} } }`;
const DELIVERIES_QUERY = `query WebhookDeliveries($webhookId: UUID!, $first: Int!) {
  webhookDeliveries(webhookId: $webhookId, first: $first) { ${DELIVERY_FIELDS} }
}`;

const mutation = (name: string, input: string) =>
  `mutation ${name}($input: ${input}!) { r: ${name[0].toLowerCase()}${name.slice(1)}(input: $input) { ${RESULT} } }`;

async function run(
  name: string,
  input: string,
  vars: unknown,
): Promise<WebhookMutationResult> {
  const data = await getGraphQLClient().request<{ r: WebhookMutationResult }>(
    mutation(name, input),
    { input: vars },
  );
  return data.r;
}

export async function getWebhooks(siteId: UUID): Promise<Webhook[]> {
  const data = await getGraphQLClient().request<{ webhooks: Webhook[] }>(
    WEBHOOKS_QUERY,
    { siteId },
  );
  return data.webhooks;
}

export async function getWebhookDeliveries(
  webhookId: UUID,
  first = 20,
): Promise<WebhookDelivery[]> {
  const data = await getGraphQLClient().request<{
    webhookDeliveries: WebhookDelivery[];
  }>(DELIVERIES_QUERY, { webhookId, first });
  return data.webhookDeliveries;
}

export const createWebhook = (
  siteId: UUID,
  url: string,
  headers: WebhookHeader[],
) => run("CreateWebhook", "CreateWebhookInput", { siteId, url, headers });

export const updateWebhook = (input: UpdateWebhookInput) =>
  run("UpdateWebhook", "UpdateWebhookInput", input);

export const deleteWebhook = (id: UUID) =>
  run("DeleteWebhook", "WebhookIdInput", { id });

export const rotateWebhookSecret = (id: UUID) =>
  run("RotateWebhookSecret", "WebhookIdInput", { id });

export const sendTestWebhook = (id: UUID) =>
  run("SendTestWebhook", "WebhookIdInput", { id });
