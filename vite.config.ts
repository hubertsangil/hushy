import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

const page = (name: string) => fileURLToPath(new URL(`./ui/${name}.html`, import.meta.url));

export default defineConfig({
  root: "ui",
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: {
    outDir: "../dist",
    emptyOutDir: true,
    // The window, and the popup the tray icon opens.
    rollupOptions: { input: { index: page("index"), tray: page("tray") } },
  },
});
