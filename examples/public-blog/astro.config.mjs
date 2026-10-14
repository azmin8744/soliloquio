// @ts-check
import { defineConfig } from "astro/config";
import node from "@astrojs/node";

export default defineConfig({
  output: "server",
  adapter: node({ mode: "standalone" }),
  // dev/preview port; standalone server reads PORT/HOST at runtime
  server: { port: Number(process.env.PORT) || 3000 },
  // vite inlines envPrefix vars (default PUBLIC_) from .env + shell into
  // bundle at build -> would bake PUBLIC_API_KEY into dist. env read via
  // process.env at runtime instead; prefix nothing uses
  vite: { envPrefix: "ASTRO_INLINE_" },
});
