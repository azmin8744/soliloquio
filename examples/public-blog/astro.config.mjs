// @ts-check
import { defineConfig } from "astro/config";
import node from "@astrojs/node";

export default defineConfig({
  output: "server",
  adapter: node({ mode: "standalone" }),
  // dev/preview port; standalone server reads PORT/HOST at runtime
  server: { port: Number(process.env.PORT) || 3000 },
});
