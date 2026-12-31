import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { createServer, resolveConfig } from "vite";

const configUrl = new URL("../../apps/desktop/tauri.conf.json", import.meta.url);
const config = JSON.parse(await readFile(configUrl, "utf8"));

function assertLocalAssetsOnly(policy) {
  const directives = new Map(
    policy.split(";").map((directive) => {
      const [name, ...sources] = directive.trim().split(/\s+/);
      return [name, sources];
    }),
  );
  assert.deepEqual(directives.get("default-src"), ["'none'"]);
  assert.deepEqual(directives.get("script-src"), ["'self'"]);
  assert.deepEqual(directives.get("style-src"), ["'self'"]);
  assert.deepEqual(directives.get("font-src"), ["'self'"]);
  assert.equal(directives.has("script-src-elem"), false);
  assert.equal(directives.has("script-src-attr"), false);
  assert.equal(directives.has("style-src-elem"), false);
  assert.equal(directives.has("style-src-attr"), false);
}

test("the built desktop app permits only same-origin scripts, styles and fonts", () => {
  assertLocalAssetsOnly(config.app.security.csp);
});

test("the sample API is opt-in and cannot be selected in any static build", async () => {
  const previous = process.env.VITE_CLEW_MOCK;
  try {
    delete process.env.VITE_CLEW_MOCK;
    assert.equal((await resolveConfig({ mode: "desktop" }, "serve")).define.__CLEW_USE_MOCK__, "false");
    process.env.VITE_CLEW_MOCK = "true";
    assert.equal((await resolveConfig({ mode: "desktop" }, "serve")).define.__CLEW_USE_MOCK__, "true");
    assert.equal((await resolveConfig({ mode: "mock" }, "serve")).define.__CLEW_USE_MOCK__, "true");
    for (const mode of ["mock", "desktop"]) {
      assert.equal((await resolveConfig({ mode }, "build", mode, "development")).define.__CLEW_USE_MOCK__, "false");
    }
  } finally {
    if (previous === undefined) delete process.env.VITE_CLEW_MOCK;
    else process.env.VITE_CLEW_MOCK = previous;
  }
});

test("the simulated AI action is opt-in at build time, independently of mock data", async () => {
  const previous = process.env.VITE_CLEW_SIMULATED_AI;
  try {
    process.env.VITE_CLEW_SIMULATED_AI = "false";
    assert.equal((await resolveConfig({}, "build")).define.__CLEW_SIMULATED_AI__, "false");
    assert.equal((await resolveConfig({ mode: "mock" }, "serve")).define.__CLEW_SIMULATED_AI__, "false");
    process.env.VITE_CLEW_SIMULATED_AI = "true";
    const preview = await resolveConfig({}, "build");
    assert.equal(preview.define.__CLEW_SIMULATED_AI__, "true");
    assert.equal(preview.define.__CLEW_USE_MOCK__, "false");
  } finally {
    if (previous === undefined) delete process.env.VITE_CLEW_SIMULATED_AI;
    else process.env.VITE_CLEW_SIMULATED_AI = previous;
  }
});

test("the bootstrap reads packs and exercises through the native or same-origin HTTP adapter", async (t) => {
  const server = await createServer({
    ssr: { noExternal: ["@primer/react"] },
    server: { middlewareMode: true, ws: false, watch: null },
  });
  try {
    const { loadCore } = await server.ssrLoadModule("/src/api/bootstrap.ts");
    const packs = [{ id: "real-pack", exercises: [{ id: "real:exercise" }] }];
    const exercise = { id: "real:exercise", markdown: "Real content." };
    const fetch = t.mock.method(globalThis, "fetch", async (path) => {
      if (path === "/api/packs") return Response.json(packs);
      if (path === "/api/exercises/real%3Aexercise") return Response.json(exercise);
      throw new Error(`Unexpected fetch: ${path}`);
    });

    const web = await loadCore("?tutor=pack-load-failed");
    assert.equal(web.mock, false);
    assert.deepEqual(web.courses, packs);
    assert.deepEqual(await web.api.getExercise("real:exercise"), exercise);
    assert.deepEqual(fetch.mock.calls.map(({ arguments: [path, { credentials }] }) => [path, credentials]), [
      ["/api/packs", "same-origin"],
      ["/api/exercises/real%3Aexercise", "same-origin"],
    ]);

    const invoke = t.mock.fn(async (command, args) => {
      if (command === "list_packs") return packs;
      if (command === "get_exercise" && args?.id === "real:exercise") return exercise;
      throw new Error(`Unexpected command: ${command}`);
    });
    globalThis.isTauri = true;
    globalThis.window = { __TAURI_INTERNALS__: { invoke } };
    try {
      const desktop = await loadCore("");
      assert.equal(desktop.mock, false);
      assert.deepEqual(desktop.courses, packs);
      assert.deepEqual(await desktop.api.getExercise("real:exercise"), exercise);
      assert.deepEqual(invoke.mock.calls.map(({ arguments: [command, args] }) => [command, args]), [
        ["list_packs", {}], ["get_exercise", { id: "real:exercise" }],
      ]);
      assert.equal(fetch.mock.callCount(), 2);
    } finally {
      delete globalThis.isTauri;
      delete globalThis.window;
    }

    fetch.mock.mockImplementation(async () => Response.json({ code: "packLoadFailed" }, { status: 500 }));
    const log = t.mock.method(console, "error", () => {});
    const failed = await loadCore("");
    assert.equal(failed.courses, null);
    assert.deepEqual(log.mock.calls[0].arguments[1], { code: "packLoadFailed" });
    const { AppShell } = await server.ssrLoadModule("/src/layout/AppShell.tsx");
    const { I18nProvider } = await server.ssrLoadModule("/src/i18n/I18nProvider.tsx");
    const html = renderToStaticMarkup(createElement(I18nProvider, null, createElement(AppShell, failed)));
    assert.match(html, /The course pack could not be loaded\. Hints are unavailable\./);
    assert.match(html, /<button[^>]*aria-haspopup="dialog"[^>]*>Cloud AI settings<\/button>/);
  } finally {
    await server.close();
  }
});

test("the desktop CSP allows connections only to Tauri IPC", () => {
  const connect = config.app.security.csp.split(";").map((directive) => directive.trim().split(/\s+/))
    .find(([name]) => name === "connect-src");
  assert.deepEqual(connect?.slice(1), ["ipc:", "http://ipc.localhost"]);
});

test("the contract test app runs under the production CSP", async () => {
  const contract = JSON.parse(await readFile(
    new URL("../../apps/desktop/examples/contract_desktop/tauri.conf.json", import.meta.url), "utf8"));
  assert.equal(contract.app.security.csp, config.app.security.csp);
  assert.equal(contract.app.security.devCsp, undefined);
});

test("the main window may call only the CoreApi commands", async () => {
  const capability = JSON.parse(await readFile(new URL("../../apps/desktop/capabilities/core-api.json", import.meta.url), "utf8"));
  assert.deepEqual(capability.windows, ["main"]);
  assert.equal(capability.local, true);
  assert.equal(capability.remote, undefined);
  assert.deepEqual(capability.permissions, [
    "list-packs", "get-exercise", "next-hint", "cancel-hint",
    "record-progress", "consent-status", "give-consent", "withdraw-consent",
  ].map((command) => `allow-${command}`));
});

test("Vite sends the desktop CSP when serving the dev webview", async () => {
  const server = await createServer({
    mode: "desktop",
    server: { host: "127.0.0.1", port: 0, ws: false, watch: null },
  });
  try {
    await server.listen();
    const response = await fetch(server.resolvedUrls.local[0]);
    assert.equal(response.status, 200);
    const policy = response.headers.get("content-security-policy");
    assert.ok(policy, "the externally served dev document must carry a CSP header");
    assertLocalAssetsOnly(policy);
    const page = await response.text();
    assert.doesNotMatch(page, /<script\b(?![^>]*\bsrc=)[^>]*>/i);
    const path = new URL("/src/markdown/MarkdownContent.module.css", response.url);
    const module = await (await fetch(`${path}?import`)).text();
    assert.match(module, /createElement\("link"\)/);
    assert.match(module, /export default/);
    assert.doesNotMatch(module, /__vite__updateStyle/);
    const stylesheet = await fetch(`${path}?direct`);
    assert.match(stylesheet.headers.get("content-type"), /^text\/css\b/);
    const css = await stylesheet.text();
    assert.match(css, /@font-face\s*{/);
    const localFont = /url\(([^)]+\.woff2)\)/.exec(css)?.[1];
    assert.ok(localFont);
    const font = await fetch(new URL(localFont, stylesheet.url));
    assert.equal(new URL(font.url).origin, new URL(response.url).origin);
    assert.equal(font.status, 200);
    assert.equal(Buffer.from(await font.arrayBuffer()).subarray(0, 4).toString(), "wOF2");
  } finally {
    await server.close();
  }
});

test("macOS localizations use the catalogue's app name", async () => {
  for (const locale of ["en", "fr"]) {
    const messages = JSON.parse(
      await readFile(new URL(`../src/i18n/messages/${locale}.json`, import.meta.url), "utf8"),
    );
    const resource = `Resources/${locale}.lproj/InfoPlist.strings`;
    const path = config.bundle.macOS.files[resource];
    assert.ok(path, `${resource} must be included in the bundle`);
    const names = await readFile(new URL(path, configUrl), "utf8");
    for (const key of ["CFBundleDisplayName", "CFBundleName"]) {
      const value = names.match(new RegExp(`^"${key}" = (".*");$`, "m"))?.[1];
      assert.ok(value, `${resource} is missing ${key}`);
      assert.equal(JSON.parse(value), messages["app.title"]);
    }
  }
});
