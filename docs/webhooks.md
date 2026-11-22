# Webhooks

A site can register webhooks. Soliloquio sends an HTTP `POST` to each one when the public site changes, so an external static build can rebuild without polling.

Manage webhooks in **Site settings → Webhooks** or through the GraphQL API (`webhooks`, `createWebhook`, …).

## Events

| `event_type`       | When                                         |
| ------------------ | -------------------------------------------- |
| `contents_updated` | Something visible on the public site changed |
| `ping`             | "Send test" button / `sendTestWebhook`       |

`contents_updated` fires on:

| Operation                    | Fires |
| ---------------------------- | ----- |
| create published post        | ✓     |
| create draft                 | -     |
| update draft → published     | ✓     |
| update published → published | ✓     |
| update published → draft     | ✓     |
| update draft → draft         | -     |
| delete published post        | ✓     |
| delete draft                 | -     |
| update site settings         | ✓     |
| rename / delete tag          | ✓     |
| create tag                   | -     |

The event carries no per-post detail: a receiver is expected to rebuild the whole site and fetch content from the `/public` API.

### Debounce

Consecutive changes (e.g. editor autosave every 5s) are coalesced into one delivery per webhook. A delivery is sent `WEBHOOK_DEBOUNCE_SECONDS` (default 30) after the **last** change, but never later than 5 minutes after the **first** one. `ping` is sent immediately and never coalesced.

## Request

```http
POST <your url>
Content-Type: application/json
User-Agent: Soliloquio-Webhook/1
X-Soliloquio-Event: contents_updated
X-Soliloquio-Delivery: 0b9f6c1e-…
X-Soliloquio-Signature: t=1795323235,v1=9d35c7a8…
<custom headers>
```

The body is always GitHub `repository_dispatch` shaped:

```json
{
  "event_type": "contents_updated",
  "client_payload": {
    "id": "0b9f6c1e-…",
    "created_at": "2026-11-21T12:00:00Z",
    "site": { "id": "…", "slug": "blog" }
  }
}
```

- `client_payload.id` = `X-Soliloquio-Delivery`: the same on every retry. Use it as an idempotency key.
- `created_at`: time of the latest coalesced change.

### Custom headers

Each webhook can have up to 5 custom headers (e.g. `Authorization`). Values are treated as secrets: stored as-is, never returned by the API (only names are shown). Editing replaces the whole list, so every value must be entered again.

Rejected names: `Content-Type`, `Content-Length`, `Host`, `Connection`, `Transfer-Encoding`, `X-Soliloquio-*`. `User-Agent` may be overridden.

## Signature

`X-Soliloquio-Signature: t=<unix seconds>,v1=<hex HMAC-SHA256(secret, "<t>.<raw body>")>`

The secret (`whsec_…`) is shown once, when the webhook is created or its secret is rotated. Verify against the **raw** body bytes and reject old timestamps:

```js
import crypto from "node:crypto";

export function verify(secret, header, rawBody, toleranceSec = 300) {
  const parts = Object.fromEntries(header.split(",").map((p) => p.split("=")));
  const t = Number(parts.t);
  if (!t || Math.abs(Date.now() / 1000 - t) > toleranceSec) return false;
  const expected = crypto
    .createHmac("sha256", secret)
    .update(`${t}.${rawBody}`)
    .digest("hex");
  const a = Buffer.from(expected);
  const b = Buffer.from(parts.v1 ?? "");
  return a.length === b.length && crypto.timingSafeEqual(a, b);
}
```

Deploy hooks (Netlify / Vercel / Cloudflare) ignore the signature; the secret URL itself is the credential there.

## Delivery and retries

- Any `2xx` response = success (GitHub returns `204`).
- Anything else, a timeout (10s) or a connection error is retried after 30s → 2m → 10m → 1h → 6h. After 6 attempts the delivery is `failed`.
- Redirects are **not** followed.
- Delivery is at-least-once: a delivery may arrive more than once (e.g. after a server restart mid-send). Deduplicate by delivery id.
- The first 1KB of a failed response body is kept in the delivery log. Deliveries older than 30 days are deleted.

## URL rules

- `https` only, no `user:pass@` credentials, ≤ 2000 chars.
- At send time the host is resolved and **every** address is checked: loopback, private, link-local, CGNAT, ULA, multicast, reserved and unspecified addresses are rejected. The connection is then pinned to the checked address (DNS rebinding protection).
- `WEBHOOK_ALLOW_PRIVATE_NETWORKS=true` allows `http` and private destinations. For local development only.

## Setup examples

### Netlify / Vercel / Cloudflare Pages

Create a deploy hook in the hosting dashboard and paste its URL. No headers needed.

| Host             | Deploy hook URL looks like                                              |
| ---------------- | ----------------------------------------------------------------------- |
| Netlify          | `https://api.netlify.com/build_hooks/<id>`                              |
| Vercel           | `https://api.vercel.com/v1/integrations/deploy/<project>/<hook>`        |
| Cloudflare Pages | `https://api.cloudflare.com/client/v4/pages/webhooks/deploy_hooks/<id>` |

### GitHub Actions (`repository_dispatch`)

- URL: `https://api.github.com/repos/<owner>/<repo>/dispatches`
- Headers:
  - `Authorization`: `Bearer <token>` (fine-grained token, repository _Contents: Read and write_)
  - `Accept`: `application/vnd.github+json`
  - `X-GitHub-Api-Version`: `2022-11-28`

Workflow:

```yaml
on:
  repository_dispatch:
    types: [contents_updated]

jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - run: echo "site ${{ github.event.client_payload.site.slug }} changed"
      # build + deploy …
```

`github.event.action` is the `event_type`. GitHub limits `event_type` to 100 chars and `client_payload` to 10 top-level keys; the payload above uses 3.

## Environment variables

| Variable                         | Default | Description                                          |
| -------------------------------- | ------- | ---------------------------------------------------- |
| `WEBHOOK_DEBOUNCE_SECONDS`       | `30`    | Delay after the last change before sending (max 300) |
| `WEBHOOK_ALLOW_PRIVATE_NETWORKS` | `false` | Allow `http` + private destinations (dev)            |
