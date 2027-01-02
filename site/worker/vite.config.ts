import { cloudflare } from "@cloudflare/vite-plugin";
import { defineConfig } from "vite";

/** Puts the Worker in front of the files that the build of the site has written. */
export default defineConfig({
  publicDir: "dist/client",
  plugins: [cloudflare()],
});
