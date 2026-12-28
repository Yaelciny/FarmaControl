import { resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { defineConfig } from "vite"
import react from "@vitejs/plugin-react"
import tailwindcss from "@tailwindcss/vite"

const root = fileURLToPath(new URL(".", import.meta.url))

export default defineConfig({
  root: resolve(root, "src/renderer"),
  base: "./",
  plugins: [react(), tailwindcss()],
  resolve: {
    alias: { "@renderer": resolve(root, "src/renderer/src") }
  },
  server: { host: "127.0.0.1", port: 1420, strictPort: true },
  build: { outDir: resolve(root, "dist/tauri-web"), emptyOutDir: true }
})
