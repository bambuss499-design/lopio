import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Lopio frontend build.
// - dev server on 1420 (Tauri devUrl)
// - multiple HTML entries: main window + corner overlay
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: "0.0.0.0",
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
  build: {
    outDir: "dist",
    emptyOutDir: true,
    rollupOptions: {
      input: {
        main: "index.html",
        overlay: "overlay.html",
      },
    },
  },
});
