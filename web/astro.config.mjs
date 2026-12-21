import { defineConfig } from "astro/config";

export default defineConfig({
  site: "https://migu.mercen.net",
  output: "static",
  outDir: "../dist/site",
  trailingSlash: "always",
  vite: { build: { emptyOutDir: true } },
});
