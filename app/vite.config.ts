import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  // The CSP allows no `data:` URLs, so every font must stay a file.
  build: { assetsInlineLimit: 0 },
  // Tauri's devUrl is fixed, so fail instead of moving to another port.
  server: { port: 5273, strictPort: true },
  preview: { port: 5298, strictPort: true },
});
