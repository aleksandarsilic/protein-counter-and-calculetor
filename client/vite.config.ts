import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// The dev server proxies /api to the local Rust server, so `npm run dev` uses
// the same same-origin "/api" paths as production and the client needs no
// environment variable.
//
// 5000 must match PORT in server/.env, which is also the server's built-in
// default. Override with API_PROXY_TARGET if you run the API elsewhere.
const apiTarget = process.env.API_PROXY_TARGET ?? "http://127.0.0.1:5000";

export default defineConfig({
  plugins: [react()],
  server: {
    port: 5173,
    proxy: {
      "/api": {
        target: apiTarget,
        changeOrigin: false,
      },
    },
  },
});