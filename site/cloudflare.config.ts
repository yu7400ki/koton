import { bindings, defineConfig } from "cf/config";

export default defineConfig({
  worker: {
    name: "koton",
    entrypoint: "./worker/index.ts",
    compatibilityDate: "2026-12-17",
    // The Worker also answers the requests that no file matches.
    assets: { runWorkerFirst: ["/"] },
    env: { ASSETS: bindings.assets() },
    domains: ["koton.yu7400ki.me"],
    workersDev: false,
    previewUrls: false,
  },
});
