import { useEffect, useState } from "preact/hooks";
import {
  resultError,
  useCreateWebhook,
  useDeleteWebhook,
  useRotateWebhookSecret,
  useSendTestWebhook,
  useUpdateWebhook,
  useWebhookDeliveries,
  useWebhooks,
} from "../services/webhooks/hooks.ts";
import type { Webhook, WebhookHeader } from "../domains/webhooks.ts";
import type { WebhookMutationResult } from "../services/webhooks/types.ts";
import {
  cleanHeaderRows,
  headerRowsError,
  MAX_WEBHOOK_HEADERS,
} from "../utils/webhook_headers.ts";
import { Button } from "./Button.tsx";

interface NewSecret {
  url: string;
  secret: string;
}

const INPUT =
  "rounded-md border-gray-300 border px-2 py-1 text-sm shadow-sm min-w-0";

interface HeaderRowsProps {
  rows: WebhookHeader[];
  onChange: (rows: WebhookHeader[]) => void;
}

function HeaderRows({ rows, onChange }: HeaderRowsProps) {
  const set = (i: number, patch: Partial<WebhookHeader>) =>
    onChange(rows.map((r, j) => (j === i ? { ...r, ...patch } : r)));
  return (
    <div class="space-y-2">
      {rows.map((r, i) => (
        <div key={i} class="flex gap-2">
          <input
            class={`${INPUT} w-2/5`}
            placeholder="Header name"
            value={r.name}
            onInput={(e) => set(i, { name: e.currentTarget.value })}
          />
          <input
            class={`${INPUT} flex-1`}
            placeholder="Value"
            type="password"
            autoComplete="off"
            value={r.value}
            onInput={(e) => set(i, { value: e.currentTarget.value })}
          />
          <button
            type="button"
            aria-label="Remove header"
            class="text-gray-400 hover:text-gray-700"
            onClick={() => onChange(rows.filter((_, j) => j !== i))}
          >
            ×
          </button>
        </div>
      ))}
      {rows.length < MAX_WEBHOOK_HEADERS && (
        <button
          type="button"
          class="text-xs text-blue-600 hover:text-blue-800"
          onClick={() => onChange([...rows, { name: "", value: "" }])}
        >
          + Add header
        </button>
      )}
    </div>
  );
}

function SecretBanner({
  url,
  secret,
  onDismiss,
}: {
  url: string;
  secret: string;
  onDismiss: () => void;
}) {
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const t = setTimeout(() => setCopied(false), 2000);
    return () => clearTimeout(t);
  }, [copied]);
  return (
    <div class="rounded-md bg-green-50 p-4">
      <p class="text-sm font-medium text-green-800 mb-2">
        Signing secret — copy it now, it won't be shown again.
      </p>
      <p class="text-xs text-green-800 mb-2 break-all">{url}</p>
      <div class="flex items-center gap-2">
        <code class="flex-1 text-xs bg-white border rounded px-2 py-1 overflow-x-auto">
          {secret}
        </code>
        <button
          type="button"
          class="text-sm text-green-700 underline"
          onClick={() =>
            // no clipboard (insecure ctx) → select <code> text manually
            navigator.clipboard?.writeText(secret).then(
              () => setCopied(true),
              () => {},
            )
          }
        >
          {copied ? "Copied!" : "Copy"}
        </button>
      </div>
      <button
        type="button"
        class="mt-2 text-xs text-gray-500 underline"
        onClick={onDismiss}
      >
        Dismiss
      </button>
    </div>
  );
}

const STATUS_CLASS = {
  PENDING: "text-amber-700",
  SUCCEEDED: "text-green-700",
  FAILED: "text-red-700",
};

function Deliveries({ webhookId }: { webhookId: string }) {
  const { data, isLoading } = useWebhookDeliveries(webhookId);
  if (isLoading) return <p class="text-xs text-gray-500">Loading...</p>;
  if (!data?.length)
    return <p class="text-xs text-gray-400">No deliveries yet.</p>;
  return (
    <ul class="space-y-1 text-xs">
      {data.map((d) => (
        <li key={d.id} class="flex flex-wrap gap-x-3">
          <span class={`font-medium ${STATUS_CLASS[d.status]}`}>
            {d.status.toLowerCase()}
          </span>
          <span class="font-mono">{d.eventType}</span>
          <span>{d.lastStatusCode ?? "-"}</span>
          <span class="text-gray-500">
            {/* NaiveDateTime is UTC */}
            {new Date(`${d.createdAt}Z`).toLocaleString()}
          </span>
          {d.attempts > 1 && (
            <span class="text-gray-500">{d.attempts} attempts</span>
          )}
          {d.lastError && (
            <span class="w-full text-gray-500 truncate" title={d.lastError}>
              {d.lastError}
            </span>
          )}
        </li>
      ))}
    </ul>
  );
}

function WebhookRow({
  webhook,
  onSecret,
}: {
  webhook: Webhook;
  onSecret: (s: NewSecret) => void;
}) {
  const update = useUpdateWebhook();
  const remove = useDeleteWebhook();
  const rotate = useRotateWebhookSecret();
  const test = useSendTestWebhook();
  const [error, setError] = useState<string | null>(null);
  const [showLog, setShowLog] = useState(false);
  // existing values are hidden → editing re-enters all values
  const [headers, setHeaders] = useState<WebhookHeader[] | null>(null);

  const onResult = (r: WebhookMutationResult) => {
    const e = resultError(r);
    setError(e);
    return !e;
  };

  const saveHeaders = () => {
    if (!headers) return;
    const rows = cleanHeaderRows(headers);
    const err = headerRowsError(rows);
    if (err) return setError(err);
    update.mutate(
      { id: webhook.id, headers: rows },
      { onSuccess: (r) => onResult(r) && setHeaders(null) },
    );
  };

  const busy =
    update.isPending || remove.isPending || rotate.isPending || test.isPending;
  const link = "text-sm text-gray-600 hover:text-gray-900 disabled:opacity-50";

  return (
    <li class="px-4 py-3 space-y-2">
      <div class="flex items-start justify-between gap-3">
        <div class="min-w-0">
          <p class="text-sm font-medium text-gray-900 break-all">
            {webhook.url}
          </p>
          <p class="text-xs text-gray-500">
            {webhook.headerNames.length
              ? `Headers: ${webhook.headerNames.join(", ")}`
              : "No custom headers"}
          </p>
        </div>
        <label class="flex items-center gap-1 text-xs text-gray-600 shrink-0">
          <input
            type="checkbox"
            checked={webhook.enabled}
            disabled={busy}
            onChange={(e) =>
              update.mutate(
                { id: webhook.id, enabled: e.currentTarget.checked },
                { onSuccess: onResult },
              )
            }
          />
          Enabled
        </label>
      </div>

      <div class="flex flex-wrap gap-3">
        <button
          type="button"
          class={link}
          disabled={busy || !webhook.enabled}
          onClick={() =>
            test.mutate(webhook.id, {
              onSuccess: (r) => onResult(r) && setShowLog(true),
            })
          }
        >
          Send test
        </button>
        <button type="button" class={link} onClick={() => setShowLog(!showLog)}>
          {showLog ? "Hide deliveries" : "Deliveries"}
        </button>
        <button
          type="button"
          class={link}
          disabled={busy}
          onClick={() =>
            setHeaders(webhook.headerNames.map((name) => ({ name, value: "" })))
          }
        >
          Edit headers
        </button>
        <button
          type="button"
          class={link}
          disabled={busy}
          onClick={() => {
            if (!confirm("Rotate secret? The current one stops working now."))
              return;
            rotate.mutate(webhook.id, {
              onSuccess: (r) => {
                if (onResult(r) && r.__typename === "WebhookWithSecret")
                  onSecret({ url: r.webhook.url, secret: r.secret });
              },
            });
          }}
        >
          Rotate secret
        </button>
        <button
          type="button"
          class="text-sm text-red-600 hover:text-red-800 disabled:opacity-50"
          disabled={busy}
          onClick={() => {
            if (confirm(`Delete webhook ${webhook.url}?`))
              remove.mutate(webhook.id, { onSuccess: onResult });
          }}
        >
          Delete
        </button>
      </div>

      {headers && (
        <div class="space-y-2 rounded-md bg-gray-50 p-3">
          <p class="text-xs text-gray-500">
            Saved values are hidden. Re-enter every value; the list is replaced
            as a whole.
          </p>
          <HeaderRows rows={headers} onChange={setHeaders} />
          <div class="flex justify-end gap-2">
            <button
              type="button"
              class="text-sm text-gray-500"
              onClick={() => {
                setHeaders(null);
                setError(null);
              }}
            >
              Cancel
            </button>
            <button
              type="button"
              class="text-sm text-blue-600"
              disabled={update.isPending}
              onClick={saveHeaders}
            >
              Save headers
            </button>
          </div>
        </div>
      )}

      {error && <p class="text-xs text-red-600">{error}</p>}
      {showLog && <Deliveries webhookId={webhook.id} />}
    </li>
  );
}

export default function WebhooksSection({ siteId }: { siteId: string }) {
  const { data: webhooks, isLoading, isError } = useWebhooks(siteId);
  const create = useCreateWebhook(siteId);
  const [url, setUrl] = useState("");
  const [headers, setHeaders] = useState<WebhookHeader[]>([]);
  const [secret, setSecret] = useState<NewSecret | null>(null);
  const [error, setError] = useState<string | null>(null);

  const handleCreate = (e: Event) => {
    e.preventDefault();
    const rows = cleanHeaderRows(headers);
    const err = headerRowsError(rows);
    if (err) return setError(err);
    create.mutate(
      { url: url.trim(), headers: rows },
      {
        onSuccess: (r) => {
          setError(resultError(r));
          if (r.__typename === "WebhookWithSecret") {
            setSecret({ url: r.webhook.url, secret: r.secret });
            setUrl("");
            setHeaders([]);
          }
        },
      },
    );
  };

  return (
    <div class="space-y-4">
      <h3 class="text-lg font-medium text-gray-900">Webhooks</h3>
      <p class="text-sm text-gray-500">
        POST a <code>contents_updated</code> event when published content
        changes, e.g. to trigger a static rebuild. Deploy hook URLs (Netlify,
        Vercel, Cloudflare Pages) and GitHub <code>repository_dispatch</code>{" "}
        work as is.
      </p>

      {secret && <SecretBanner {...secret} onDismiss={() => setSecret(null)} />}

      <form onSubmit={handleCreate} class="space-y-2">
        <div class="flex gap-2">
          <input
            class="flex-1 rounded-md border-gray-300 border px-3 py-2 text-sm shadow-sm"
            type="url"
            placeholder="https://api.netlify.com/build_hooks/..."
            value={url}
            onInput={(e) => setUrl(e.currentTarget.value)}
            required
          />
          <Button type="submit" isLoading={create.isPending}>
            Add
          </Button>
        </div>
        <HeaderRows rows={headers} onChange={setHeaders} />
        {error && <p class="text-xs text-red-600">{error}</p>}
      </form>

      {isLoading ? (
        <p class="text-sm text-gray-500">Loading webhooks...</p>
      ) : isError ? (
        <p class="text-sm text-red-600">Failed to load webhooks.</p>
      ) : (
        <ul class="divide-y divide-gray-200 border rounded-md">
          {webhooks && webhooks.length === 0 && (
            <li class="px-4 py-3 text-sm text-gray-400">No webhooks yet.</li>
          )}
          {webhooks?.map((w) => (
            <WebhookRow key={w.id} webhook={w} onSecret={setSecret} />
          ))}
        </ul>
      )}
    </div>
  );
}
