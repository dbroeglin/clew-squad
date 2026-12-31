import react from "@vitejs/plugin-react";
import { fileURLToPath } from "node:url";
import { defineConfig, loadEnv, searchForWorkspaceRoot, type Plugin } from "vite";
import desktop from "../apps/desktop/tauri.conf.json" with { type: "json" };

const root = fileURLToPath(new URL(".", import.meta.url));
const sample = fileURLToPath(new URL("../packs/sample-pt/chapters/01-reduction/iterations.md", import.meta.url));

function desktopDevStyles(): Plugin {
  return {
    name: "clew-desktop-dev-styles",
    apply: "serve",
    enforce: "post",
    transform(code, id) {
      if (!id.endsWith(".css") || !code.startsWith("import { updateStyle as __vite__updateStyle,")) return;

      // Keep Vite's CSS module exports, but load its direct CSS response via
      // a same-origin link instead of injecting the CSS as an inline style.
      const [, , , , ...exports] = code.split("\n");
      exports.pop(); // Vite's inline stylesheet cleanup.
      return `
        const url = new URL(import.meta.url);
        url.searchParams.delete("import");
        url.searchParams.set("direct", "");
        const stylesheet = document.createElement("link");
        stylesheet.rel = "stylesheet";
        stylesheet.href = url.href;
        document.head.append(stylesheet);
        ${exports.join("\n")}
        import.meta.hot?.dispose(() => stylesheet.remove());
        import.meta.hot?.prune(() => stylesheet.remove());
      `;
    },
  };
}

export default defineConfig(({ command, mode }) => ({
  define: {
    __CLEW_SIMULATED_AI__: JSON.stringify(loadEnv(mode, root).VITE_CLEW_SIMULATED_AI === "true"),
    __CLEW_USE_MOCK__: JSON.stringify(command === "serve" && (
      mode === "mock" || (mode === "desktop" && loadEnv(mode, root).VITE_CLEW_MOCK === "true")
    )),
  },
  // React Fast Refresh injects an inline script; use full reloads in the webview.
  plugins: mode === "desktop" ? [desktopDevStyles()] : [react()],
  server: {
    fs: { allow: [searchForWorkspaceRoot(root), sample] },
    // Vite serves this page, so Tauri cannot apply the header.
    headers: mode === "desktop" ? { "Content-Security-Policy": desktop.app.security.devCsp } : undefined,
  },
}));
