import { sobria } from "sobria/vite";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [sobria({ prefix: "koton", output: "static" })],
  // The logo, the version and the font are from the rest of the repository.
  server: { fs: { allow: [".."] } },
});
