// Runs the shared CoreApi contract suite against the HTTP adapter and the real
// axum router, and checks the localhost guard over a real socket (#15).
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { request } from "node:http";
import { createInterface } from "node:readline";
import { after, before, describe, test } from "node:test";
import { fileURLToPath } from "node:url";
import { createHttpCoreApi } from "../src/api/http/http-core-api.ts";
import { coreApiContract } from "./core-api-contract.ts";

const repoRoot = fileURLToPath(new URL("../..", import.meta.url));
const servers = new Set();
let executable;

before(() => {
  const build = spawnSync(
    "cargo",
    ["build", "--locked", "-p", "clew-server", "--example", "contract_server", "--message-format=json-render-diagnostics"],
    { cwd: repoRoot, encoding: "utf8", stdio: ["ignore", "pipe", "inherit"], maxBuffer: 64 * 1024 * 1024 },
  );
  assert.equal(build.status, 0, "cargo build of the contract server failed");
  executable = build.stdout.split("\n")
    .filter((line) => line.startsWith("{"))
    .map((line) => JSON.parse(line))
    .find((message) => message.reason === "compiler-artifact" && message.target?.name === "contract_server")
    ?.executable;
  assert.ok(executable, "contract server executable not found in cargo output");
});

after(() => {
  for (const server of servers) server.kill();
});

async function startServer(scenario) {
  const child = spawn(executable, [scenario], { stdio: ["ignore", "pipe", "inherit"] });
  servers.add(child);
  const lines = createInterface({ input: child.stdout });
  const [launchUrl] = await Promise.race([
    new Promise((resolve) => lines.once("line", (line) => resolve([line]))),
    new Promise((_, reject) => child.once("exit", (code) => reject(new Error(`server exited: ${code}`)))),
  ]);
  lines.close();
  const url = new URL(launchUrl);
  return {
    url,
    origin: url.origin,
    stop() {
      child.kill();
      servers.delete(child);
    },
  };
}

async function signIn(server) {
  const response = await fetch(server.url, { redirect: "manual" });
  assert.equal(response.status, 303);
  return response.headers.get("set-cookie").split(";")[0];
}

/** Raw HTTP so the test can set Host, which fetch does not allow. */
function rawRequest(server, { method = "GET", path = "/api/packs", headers = {} }) {
  return new Promise((resolve, reject) => {
    const req = request(
      { host: "127.0.0.1", port: server.url.port, method, path, headers, setHost: !("host" in headers) },
      (res) => {
        res.resume();
        res.on("end", () => resolve(res));
      },
    );
    req.on("error", reject);
    req.end();
  });
}

describe("HTTP adapter: shared CoreApi contract", () => {
  const cases = coreApiContract(async (scenario) => {
    const server = await startServer(scenario);
    const cookie = await signIn(server);
    // Stand in for the browser, which sends the cookie and Origin itself.
    const browserFetch = (input, init = {}) =>
      fetch(input, { ...init, headers: { ...init.headers, cookie, origin: server.origin } });
    const probe = (path) => browserFetch(`${server.origin}/api/__contract/${path}`);
    return {
      api: createHttpCoreApi({ baseUrl: server.origin, fetch: browserFetch }),
      dispose: () => server.stop(),
      hintRequestsStarted: async () => (await probe("hint-requests")).json(),
      async waitForHintCancellation() {
        assert.equal((await probe("hint-stopped")).status, 204, "the server did not stop the hint producer");
      },
    };
  });
  for (const [name, run] of Object.entries(cases)) test(name, { timeout: 20_000 }, run);
});

describe("HTTP adapter: localhost hardening over a socket", () => {
  let server;
  let cookie;
  before(async () => {
    server = await startServer("normal");
    cookie = await signIn(server);
  });
  after(() => server.stop());

  test("the launch URL sets a strict HttpOnly cookie and redirects without the token", async () => {
    const response = await fetch(server.url, { redirect: "manual" });
    assert.equal(response.headers.get("location"), "/");
    assert.match(response.headers.get("set-cookie"), /^clew_session_\d+=[0-9a-f]{64}; Path=\/; HttpOnly; SameSite=Strict$/);
    assert.equal(response.headers.get("referrer-policy"), "no-referrer");
  });

  test("requests without a valid token get 401", async () => {
    assert.equal((await rawRequest(server, {})).statusCode, 401);
    assert.equal((await rawRequest(server, { headers: { cookie: `${cookie}0` } })).statusCode, 401);
    assert.equal((await rawRequest(server, { path: "/?token=wrong" })).statusCode, 401);
    assert.equal((await rawRequest(server, { headers: { cookie } })).statusCode, 200);
  });

  test("a wrong Host gets 403 (DNS rebinding)", async () => {
    for (const host of [`localhost:${server.url.port}`, `attacker.example:${server.url.port}`, "127.0.0.1"]) {
      const response = await rawRequest(server, { headers: { host, cookie } });
      assert.equal(response.statusCode, 403, host);
    }
  });

  test("a cross-origin or missing Origin on writes gets 403", async () => {
    const write = { method: "DELETE", path: "/api/consent" };
    for (const origin of ["http://attacker.example", `http://localhost:${server.url.port}`, "null"]) {
      const response = await rawRequest(server, { ...write, headers: { cookie, origin } });
      assert.equal(response.statusCode, 403, origin);
    }
    assert.equal((await rawRequest(server, { ...write, headers: { cookie } })).statusCode, 403);
    const sameOrigin = await rawRequest(server, { ...write, headers: { cookie, origin: server.origin } });
    assert.equal(sameOrigin.statusCode, 200);
  });

  test("a rejected session surfaces as a typed error from the adapter", async () => {
    const api = createHttpCoreApi({ baseUrl: server.origin });
    await assert.rejects(api.listPacks(), { code: "transportFailed" });
    const events = [];
    for await (const event of api.nextHint({ exerciseId: "x", mode: "authored", replyLanguage: null })) events.push(event);
    assert.deepEqual(events, [{ kind: "error", error: { code: "transportFailed" } }]);
  });
});
