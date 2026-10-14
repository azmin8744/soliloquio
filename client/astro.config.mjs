// @ts-check
import { defineConfig } from "astro/config";
import node from "@astrojs/node";
import preact from "@astrojs/preact";

export default defineConfig({
  output: "server",
  adapter: node({ mode: "standalone" }),
  integrations: [preact({ compat: true })],
  // dev/preview port; standalone server reads PORT/HOST at runtime
  server: { port: Number(process.env.PORT) || 3000 },
  // off: default check 403s same-origin uploads over plain http (no
  // Sec-Fetch-Site). Fresh parity; csrf relies on SameSite=Lax cookies
  security: { checkOrigin: false },
  vite: { ssr: { noExternal: ["@tanstack/react-query"] } },
});
