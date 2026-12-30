// The app's own screen in real Edge, for the screen requirement tests (#676):
// index.html, src/main.ts and every module it starts, with Tauri stubbed.
//
// One Vite server and one browser per test file; each test opens its own page.
// `page.evaluate(() => appTest.run("..."))` runs code inside src/main.ts's
// module scope (direct eval), so a test reaches the screen's own functions and
// state by the names the source gives them, rather than through a list of
// exports kept beside it.
import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { after, before } from "node:test";
import { chromium } from "playwright-core";
import { createServer } from "vite";

export const edge = process.env.PREVIEW_BROWSER ?? [
  "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
  "C:/Program Files/Microsoft/Edge/Application/msedge.exe",
  "/usr/bin/chromium", "/usr/bin/chromium-browser", "/usr/bin/google-chrome",
].find(existsSync);
if (!edge) throw new Error("Install Chromium/Edge or set PREVIEW_BROWSER to its executable");

export const accounts = [
  { id: "human", name: "マスター", kind: "admin", command: "", args: [], cwd: null, hue: null, env: [], avatar: false },
  { id: "lin", name: "Claude Lin", nickname: "Lin", kind: "claude_code", command: "claude", args: [], cwd: "D:/work", hue: 200, env: [], avatar: false },
  { id: "lay", name: "Claude Lay", nickname: "Lay", kind: "claude_code", command: "claude", args: [], cwd: "D:/work", hue: 30, env: [], avatar: false },
];
export const roster = [
  { id: "me", name: "マスター", account: "human", own: true, hue: null },
  { id: "lin", name: "Lin", full_name: "Claude Lin", account: "lin", own: false, hue: 200 },
];

/** The default stub: one topic open, Lin in the room, Lay not started. */
export function stub(overrides = {}) {
  return {
    accounts, roster,
    root: "C:\\Users\\test\\AppData\\pullcept\\logs\\main\\attachments",
    current: { topic_id: "t", created_at: new Date().toISOString() },
    topics: [{ topic_id: "t", title: "設計の相談", created_at: new Date().toISOString(), updated_at: new Date().toISOString(), sessions: {} }],
    logs: {}, seats: [], panels: { history: true, participants: true },
    ...overrides,
  };
}

/**
 * Where a page that did not start in time stands, for the CI log (#826). A stuck
 * page may never answer, so the wait for its answer ends on this side; the page
 * waits for a frame against a timer, so stopped frames do not stop the answer.
 */
async function startState(page, errors, failedRequests) {
  let timer;
  const state = await Promise.race([
    page.evaluate(async () => ({
      started: window.started ?? false,
      readyState: document.readyState,
      visibilityState: document.visibilityState,
      frame: await Promise.race([
        new Promise((resolve) => requestAnimationFrame(() => resolve("came"))),
        new Promise((resolve) => setTimeout(resolve, 1000, "none within 1s")),
      ]),
      calls: window.calls?.length ?? 0,
      lastCall: window.calls?.at(-1)?.cmd ?? "none",
    })).catch((error) => ({ page: `could not be asked: ${error.message}` })),
    new Promise((resolve) => { timer = setTimeout(resolve, 5000, { page: "did not answer within 5s" }); }),
  ]);
  clearTimeout(timer);
  return Object.entries({ ...state, pageErrors: errors, failedRequests })
    .map(([name, value]) => `  ${name}: ${Array.isArray(value) ? value.join("; ") || "none" : value}`).join("\n");
}

/** Register the file's server and browser; `open(t, options)` gives a page. */
export function useApp() {
  let server;
  let browser;
  before(async () => {
    server = await createServer({
      server: { host: "127.0.0.1", port: 0 },
      logLevel: "error",
      plugins: [{
        name: "screen-test-entry",
        enforce: "pre",
        transform(code, id) {
          if (id.endsWith("/src/main.ts")) {
            return code.replace(
              "void main();",
              "window.appTest = { run: (code, arg) => eval(code) };\nvoid main().then(() => { window.started = true; });",
            );
          }
        },
      }],
    });
    await server.listen();
    // Scroll animation as on a desktop with Windows' animation effects on, which the
    // CI runner has off: Edge then jumps where `scroll-behavior: smooth` asks for a
    // glide. Reduced motion is still the page's own (`reducedMotion` below).
    browser = await chromium.launch({ executablePath: edge, headless: true, args: ["--enable-smooth-scrolling"] });
  });
  after(async () => {
    await browser?.close();
    await server?.close();
  });
  return {
    /**
     * A started app. `init` is script source run before the page's own, after
     * the stub is in place: it may set `window.handlers[cmd] = (args) => …`.
     * `storage` seeds localStorage before the app reads it.
     */
    async open(t, { data = stub(), viewport = { width: 1280, height: 900 }, colorScheme = "light", reducedMotion = "no-preference", init = "", storage = {}, wait = true } = {}) {
      // The screen is read in Japanese, whatever the runner's own locale: 23:58, not 11:58 PM.
      const context = await browser.newContext({ viewport, colorScheme, reducedMotion, locale: "ja-JP" });
      const page = await context.newPage();
      const errors = [];
      page.on("pageerror", (error) => errors.push(String(error)));
      const failedRequests = [];
      page.on("requestfailed", (request) => failedRequests.push(`${request.url()} ${request.failure()?.errorText}`));
      page.on("response", (response) => { if (response.status() >= 400) failedRequests.push(`${response.url()} ${response.status()}`); });
      t.after(async () => {
        await context.close();
        assert.deepEqual(errors, [], "no error on the page");
      });
      await page.addInitScript(({ data, storage }) => {
        for (const [key, value] of Object.entries(storage)) localStorage.setItem(key, value);
        window.calls = [];
        window.stub = data;
        window.handlers = {};
        window.callbacks = new Map();
        window.listeners = [];
        let next = 1;
        // Deliver an app event to every listener the screen registered for it.
        window.emitEvent = async (event, payload) => {
          for (const one of window.listeners.filter((l) => l.event === event)) {
            await window.callbacks.get(one.handler)?.({ event, id: one.id, payload });
          }
        };
        window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
          unregisterListener(event, id) { window.listeners = window.listeners.filter((l) => !(l.event === event && l.id === id)); },
        };
        window.__TAURI_INTERNALS__ = {
          metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
          transformCallback(callback) { const id = next++; window.callbacks.set(id, callback); return id; },
          unregisterCallback(id) { window.callbacks.delete(id); },
          async invoke(cmd, args) {
            window.calls.push({ cmd, args });
            if (window.handlers[cmd]) return window.handlers[cmd](args);
            const s = window.stub;
            switch (cmd) {
              case "plugin:event|listen": { const id = next++; window.listeners.push({ event: args.event, handler: args.handler, id }); return id; }
              case "plugin:event|unlisten": return null;
              case "plugin:window|is_maximized": return s.maximized ?? false;
              case "load_config": return { accounts: s.accounts, panels: s.panels };
              case "room_topics": return s.topics;
              case "room_current_topic": return s.current;
              case "room_topic_log": return s.logs[args.topicId] ?? [];
              case "seated_accounts": return s.seats;
              case "home_dir": return "C:/Users/test";
              case "room_attachments_dir": return s.root;
              case "permission_requests": return [];
              case "room_participants": return s.roster;
              case "room_port": return 49152;
              case "room_post": return { delivered: true, message_id: `sent-${window.calls.length}`, missed: [] };
              case "mcp_servers": return s.mcp ?? { file: "C:\\Users\\test\\mcp.json", error: null, servers: [] };
              case "topic_status": return null;
              case "account_env_text": return (args.env ?? []).map((one) => `${one.key}=${one.value}`).join("\n");
              case "parse_launch_options": return (args.text ?? "").trim().split(/\s+/).filter(Boolean);
              case "preview_launch_args": return { args: args.args ?? [] };
              case "start_session": return { pty_id: `pty-${args.account.id}`, started_at: new Date().toISOString(), resumed_from: null, dropped_resume: null, mcp_config: "mcp.json" };
              default: return null;
            }
          },
        };
      }, { data, storage });
      if (init) await page.addInitScript(init);
      await page.goto(server.resolvedUrls.local[0]);
      if (wait) {
        try {
          await page.waitForFunction(() => window.started);
        } catch (error) {
          if (error.name !== "TimeoutError") throw error;
          throw new Error(`${error.message}\nThe page did not start in time:\n${await startState(page, errors, failedRequests)}`, { cause: error });
        }
      }
      return page;
    },
  };
}

/** Run `code` in src/main.ts's scope; `arg` is in scope as `arg`. */
export const run = (page, code, arg) => page.evaluate(([code, arg]) => window.appTest.run(code, arg), [code, arg]);

/** The commands the screen invoked, by name. */
export const called = (page, cmd) => page.evaluate((cmd) => window.calls.filter((one) => one.cmd === cmd).map((one) => one.args), cmd);

/** A computed style property of the first element `selector` finds. */
export const style = (page, selector, property, pseudo = null) =>
  page.locator(selector).first().evaluate((element, [property, pseudo]) => getComputedStyle(element, pseudo).getPropertyValue(property), [property, pseudo]);

/** The value a custom property resolves to on :root, as a colour the browser computes. */
export const token = (page, name) => page.evaluate((name) => {
  const probe = document.createElement("div");
  probe.style.color = `var(${name})`;
  document.body.appendChild(probe);
  const value = getComputedStyle(probe).color;
  probe.remove();
  return value;
}, name);

/** Change a settings picker as the person would, whether or not its dialog is open. */
export const pick = (page, id, value) => page.locator(id).evaluate((select, value) => {
  select.value = value;
  select.dispatchEvent(new Event("change"));
}, value);

/** One post as the room delivers it (`room-message`). */
export const post = (id, speaker, content, extra = {}) => ({
  topic_id: "t", message_id: id, speaker, full_name: null, hue: null, account: null, from_app: false,
  own: false, to: [], ts: new Date().toISOString(), content, ...extra,
});
