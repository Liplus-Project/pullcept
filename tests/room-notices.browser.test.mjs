// webhook-notification R-10 (#673): how the screen draws notices, in real
// Edge against the real screen modules, with Tauri stubbed and the app's
// startup left out.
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

async function openRoom(t) {
  const server = await createServer({
    server: { host: "127.0.0.1", port: 0 },
    logLevel: "error",
    plugins: [{
      name: "room-notices-test-entry",
      enforce: "pre",
      transform(code, id) {
        if (id.endsWith("/src/main.ts")) {
          return code.replace(
            "void main();",
            "window.roomTest = { drawTopic, appendMessage, setAccounts: (value) => { accounts = value; } };",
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
  const page = await browser.newPage();
  await page.addInitScript(() => {
    window.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
      transformCallback: () => 1,
      unregisterCallback() {},
      async invoke(cmd) {
        if (cmd === "plugin:event|listen") return 1;
      },
    };
  });
  await page.goto(server.resolvedUrls.local[0]);
  await page.waitForFunction(() => window.roomTest);
  return page;
}

test("webhook-notification R-10: notices fold per run of one server, headed by the account as it is now", { timeout: 30000 }, async (t) => {
  const page = await openRoom(t);
  const drawn = await page.evaluate(() => {
    window.roomTest.setAccounts([
      { id: "mcp-github-webhook-mcp", name: "GitHub 通知", kind: "mcp", hue: 30, command: "", args: [] },
      { id: "lin", name: "Lin", kind: "claude_code", hue: 200, command: "", args: [] },
    ]);
    let n = 0;
    const post = (speaker, account, content) => ({
      message_id: `m-${n++}`, speaker, account, content, to: [], hue: null, own: false,
      ts: "2026-12-10T00:00:00Z",
    });
    // Said under the server's old name: the fold reads the account now.
    const notice = (content) => post("old-name", "mcp-github-webhook-mcp", content);
    window.roomTest.drawTopic([
      notice("push 1"),
      notice("push 2"),
      post("Lin", "lin", "読みました"),
      notice("push 3"),
      post("webhook", null, "古い通知 1"),
      post("webhook", null, "古い通知 2"),
    ]);
    // A live notice after the legacy run starts its own fold; the next one joins it.
    window.roomTest.appendMessage(notice("push 4"));
    window.roomTest.appendMessage(notice("push 5"));
    const room = document.querySelector("#room");
    return [...room.children].filter((el) => el.matches("details.notice-fold, .message")).map((el) => ({
      fold: el.matches("details.notice-fold"),
      open: el.open ?? null,
      label: el.querySelector(":scope > summary > .label")?.textContent ?? null,
      lines: el.matches("details") ? el.querySelectorAll(":scope > .message").length : 1,
      colour: el.style.getPropertyValue("--speaker"),
    }));
  });
  assert.deepEqual(drawn.map(({ fold, open, label, lines }) => ({ fold, open, label, lines })), [
    { fold: true, open: false, label: "GitHub 通知 2 件", lines: 2 },
    { fold: false, open: null, label: null, lines: 1 },
    { fold: true, open: false, label: "GitHub 通知 1 件", lines: 1 },
    { fold: true, open: false, label: "webhook 2 件", lines: 2 },
    { fold: true, open: false, label: "GitHub 通知 2 件", lines: 2 },
  ]);
  // The account's colour, the same on every fold of it.
  assert.ok(drawn[0].colour);
  assert.equal(drawn[2].colour, drawn[0].colour);

  // A click opens a fold, and each notice inside is still its own line.
  await page.locator("#room details.notice-fold > summary").first().click();
  const opened = await page.evaluate(() => {
    const fold = document.querySelector("#room details.notice-fold");
    return { open: fold.open, ids: [...fold.querySelectorAll(":scope > .message")].length };
  });
  assert.deepEqual(opened, { open: true, ids: 2 });
});
