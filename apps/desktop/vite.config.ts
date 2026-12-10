import { svelte } from "@sveltejs/vite-plugin-svelte";
import { svelteTesting } from "@testing-library/svelte/vite";
import tailwindcss from "@tailwindcss/vite";
import Icons from "unplugin-icons/vite";
import { defineConfig } from "vitest/config";

export default defineConfig({
  define: {
    // Only the debug fixture build sets this. Release builds tree-shake
    // the dynamic import of ./lib/fixture when it is false.
    __GHOUL_FIXTURE__: JSON.stringify(process.env.GHOUL_FIXTURE === "1"),
  },
  plugins: [
    svelte(),
    svelteTesting(),
    tailwindcss(),
    Icons({ compiler: "svelte", autoInstall: false }),
  ],
  clearScreen: false,
  server: {
    host: "127.0.0.1",
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  test: {
    environment: "node",
  },
});
