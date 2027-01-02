import { defineConfig } from "cf/config";

export default defineConfig({
  worker: {
    name: "koton",
    compatibilityDate: "2027-01-01",
    assets: { notFoundHandling: "404-page" },
    domains: ["koton.yu7400ki.me"],
    workersDev: false,
    previewUrls: false,
  },
});
