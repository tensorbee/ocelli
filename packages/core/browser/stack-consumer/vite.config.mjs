// The migration target's own shape: the app at /app/, the imaging library
// vendored same-origin at /vendor/ and the files at /files/, both answered
// by the host server. `npm run dev` proxies both to it, as the target does.
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

const host = process.env.OCELLI_CONSUMER_HOST ?? "http://127.0.0.1:8765";

export default defineConfig({
  base: "/app/",
  plugins: [react()],
  server: {
    proxy: Object.fromEntries(["/files", "/vendor"].map((path) => [path, host])),
  },
});
