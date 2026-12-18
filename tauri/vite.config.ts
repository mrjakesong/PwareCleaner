import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { translations } from "./ui/plugins/translations.ts";

// The window of the app: Svelte + TypeScript, built into ui/dist (tauri.conf.json frontendDist).
export default defineConfig({
  root: "ui",
  plugins: [svelte(), translations()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: {
    outDir: "dist",
    emptyOutDir: true,
    target: "safari17",
    // No inline style or script: the window's content security policy allows only files.
    assetsInlineLimit: 0,
  },
});
