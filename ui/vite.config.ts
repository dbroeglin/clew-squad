import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";
import desktop from "../apps/desktop/tauri.conf.json" with { type: "json" };

export default defineConfig(({ mode }) =>
  mode === "desktop"
    ? {
        // Vite serves this page, so Tauri cannot apply the header. React Fast
        // Refresh injects an inline script; use Vite's normal reloads instead.
        server: { headers: { "Content-Security-Policy": desktop.app.security.devCsp } },
      }
    : { plugins: [react()] },
);
