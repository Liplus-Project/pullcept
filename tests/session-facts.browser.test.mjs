// session-facts R-6 to R-9 (#673): the セッション ID row with no terminal on
// the glass, in real Edge against the real screen modules and the app's own
// startup, with Tauri stubbed. The rows read with a terminal on the glass need
// a running CLI and are not covered here.
import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { test } from "node:test";
import { chromium } from "playwright-core";
import { createServer } from "vite";

const edge = process.env.PREVIEW_BROWSER ?? [
  "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
  "C:/Program Files/Microsoft/Edge/Application/msedge.exe",
  "/usr/bin/chromium", "/usr/bin/chromium-browser", "/usr/bin/google-chrome",
].find(existsSync);
if (!edge) throw new Error("Install Chromium/Edge or set PREVIEW_BROWSER to its executable");

const accounts = [
  { id: "human", name: "マスター", kind: "admin", command: "", args: [], cwd: null, hue: null },
  { id: "lin", name: "Claude Lin", kind: "claude_code", command: "claude", args: [], cwd: null, hue: 200 },
  { id: "lay", name: "Claude Lay", kind: "claude_code", command: "claude", args: [], cwd: null, hue: 30 },
];
const created_at = new Date().toISOString();
const topics = [
  { topic_id: "open", title: "開いている", created_at, sessions: { lay: "sid-lay", lin: "sid-lin" } },
  { topic_id: "other", title: "別の", created_at, sessions: { lay: "sid-other" } },
];

async function openApp(t, stub) {
  const server = await createServer({
    server: { host: "127.0.0.1", port: 0 },
    logLevel: "error",
    plugins: [{
      name: "session-facts-test-entry",
      enforce: "pre",
      transform(code, id) {
        if (id.endsWith("/src/main.ts")) {
          return code.replace(
            "void main();",
            "\nvoid main().then(() => { window.started = true; });",
          );
        }
      },
    }],
  });
  await server.listen();
  let browser;
  t.after(async () => {
    await browser?.close();
    await server.close();
  });
  browser = await chromium.launch({ executablePath: edge, headless: true });
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
  const errors = [];
  page.on("pageerror", (error) => errors.push(String(error)));
  t.after(() => assert.deepEqual(errors, []));
  await page.addInitScript((stub) => {
    window.calls = [];
    window.callbacks = new Map();
    window.listeners = new Map();
    window.emit = (event, payload) => window.callbacks.get(window.listeners.get(event))?.({ event, id: 1, payload });
    window.stub = stub;
    window.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
      transformCallback(callback) { const id = window.nextCallback = (window.nextCallback ?? 0) + 1; window.callbacks.set(id, callback); return id; },
      unregisterCallback() {},
      async invoke(cmd, args) {
        window.calls.push({ cmd, args });
        const s = window.stub;
        switch (cmd) {
          case "plugin:event|listen": window.listeners.set(args.event, args.handler); return args.handler;
          case "load_config": return { accounts: s.accounts, panels: { history: true, participants: true } };
          case "room_topics": if (s.topicsError) throw s.topicsError; return s.topics;
          case "room_current_topic": return s.current;
          case "room_topic_log": return s.logs?.[args.topicId] ?? [];
          case "seated_accounts": return s.seats ?? [];
          case "home_dir": return "C:/Users/test";
          case "room_attachments_dir": return "C:/Users/test/attachments";
          case "permission_requests": return [];
          case "room_participants": return [];
          case "room_post": return s.post ?? { delivered: true, message_id: `sent-${window.calls.length}`, missed: [] };
          case "mcp_servers": return [];
          default: return null;
        }
      },
    };
  }, stub);
  await page.goto(server.resolvedUrls.local[0]);
  await page.waitForFunction(() => window.started);
  return page;
}

const facts = (page) => page.evaluate(() => ({
  id: document.querySelector("#session-id").textContent,
  copy: !document.querySelector("#session-id-copy").hidden,
  state: document.querySelector("#session-state").textContent,
}));

test("session-facts R-6 to R-9: with no terminal the row reads the open topic's record for the first AI account, なし without one, a copy beside a value, and gone when the record is; a chosen row without a terminal hides 詳細", { timeout: 60000 }, async (t) => {
  const page = await openApp(t, { accounts, topics, current: { topic_id: "open", created_at } });
  // R-9: nothing chosen, the first AI account in the list's order (Claude Lay).
  assert.deepEqual(await facts(page), { id: "sid-lay", copy: true, state: "未起動" });

  // R-8: the copy carries the value on screen. 詳細 is closed by default (R-3).
  await page.locator("#toggle-diagnostics").click();
  await page.locator("#terminal-diagnostics > summary").click();
  assert.ok(await page.locator("#session-id-copy").evaluate((el) => el.querySelector("svg") && el.title === "セッション ID をコピー"));
  await page.locator("#session-id-copy").click();
  await page.waitForFunction(() => window.calls.some(({ cmd }) => cmd.startsWith("plugin:clipboard-manager|write")));
  const copied = await page.evaluate(() => window.calls.find(({ cmd }) => cmd.startsWith("plugin:clipboard-manager|write")).args);
  assert.match(JSON.stringify(copied), /"sid-lay"/);

  // R-6 and R-7: the record withdrawn, the row says なし and has no copy.
  await page.evaluate((topics) => window.emit("room-topics", [{ ...topics[0], sessions: { lin: "sid-lin" } }, topics[1]]), topics);
  await page.waitForFunction(() => document.querySelector("#session-id").textContent === "なし");
  assert.deepEqual(await facts(page), { id: "なし", copy: false, state: "未起動" });

  // R-9 and R-2: a row chosen whose account has no terminal hides 詳細.
  const details = page.locator("#terminal-diagnostics");
  assert.equal(await details.isVisible(), true);
  await page.locator('#roster button.pick[title="Claude Lin の作業と判断待ち"]').click();
  await details.waitFor({ state: "hidden" });
});

test("session-facts R-6: the value is the record's, so the app opened again shows the same one", { timeout: 60000 }, async (t) => {
  const page = await openApp(t, { accounts, topics, current: { topic_id: "other", created_at } });
  assert.deepEqual(await facts(page), { id: "sid-other", copy: true, state: "未起動" });
});
