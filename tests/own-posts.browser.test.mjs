// own-posts R-2 to R-7 (#673): which lines are the screen person's, and how
// they are drawn and coloured, in real Edge against the real screen modules,
// with Tauri stubbed and the app's startup left out.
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
      name: "own-posts-test-entry",
      enforce: "pre",
      transform(code, id) {
        if (id.endsWith("/src/main.ts")) {
          return code.replace(
            "void main();",
            `window.roomTest = {
              drawTopic, appendMessage, drawMissed, join,
              setAccounts: (value) => { accounts.splice(0, accounts.length, ...value); },
              setLocal: (id) => { localAccountId = id; },
            };`,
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
  const page = await browser.newPage({ viewport: { width: 1200, height: 900 } });
  await page.addInitScript(() => {
    window.calls = [];
    window.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
      transformCallback: () => 1,
      unregisterCallback() {},
      async invoke(cmd, args) {
        window.calls.push({ cmd, args });
        if (cmd === "plugin:event|listen") return 1;
      },
    };
  });
  await page.goto(server.resolvedUrls.local[0]);
  await page.waitForFunction(() => window.roomTest);
  await page.evaluate(() => {
    window.roomTest.setAccounts([
      { id: "me", name: "Hal", nickname: "Master", kind: "admin", hue: 120, command: "", args: [] },
      { id: "lin", name: "Lin", kind: "claude_code", hue: 200, command: "", args: [] },
      { id: "mcp-github-webhook-mcp", name: "GitHub 通知", kind: "mcp", hue: 30, command: "", args: [] },
    ]);
    window.roomTest.setLocal("me");
    let n = 0;
    window.post = (speaker, extra = {}) => ({
      message_id: `m-${n++}`, speaker, account: null, content: `said by ${speaker}`, to: [],
      hue: null, own: false, from_app: false, ts: "2026-12-10T01:00:00Z", ...extra,
    });
    window.lines = () => [...document.querySelectorAll("#room > .message, #room > details > .message")].map((el) => ({
      speaker: el.querySelector(".speaker")?.textContent ?? null,
      text: [...el.querySelectorAll(".body .post-readable-text")].map((one) => one.textContent).join("").trim(),
      mine: el.classList.contains("mine"),
      folded: el.parentElement.matches("details"),
    }));
  });
  return page;
}

test("own-posts R-2 and R-3: the side is decided by the speaker's name, the same live, read back and refused, and a notice is never on the right", { timeout: 30000 }, async (t) => {
  const page = await openRoom(t);
  const drawn = await page.evaluate(() => {
    const { drawTopic, appendMessage, drawMissed } = window.roomTest;
    drawTopic([
      // Read back: the log carries no `own`.
      window.post("Master"),
      window.post("Lin"),
      // A notice said under this screen's name still folds.
      window.post("Master", { account: "mcp-github-webhook-mcp", content: "notice" }),
    ]);
    // Live, from another connection under the same name: still on the right.
    appendMessage(window.post("Master", { own: false, content: "same name elsewhere" }));
    // Live, own on the connection but under another name: on the left.
    appendMessage(window.post("Old name", { own: true, content: "renamed" }));
    // Handed back by a refusal.
    drawMissed([window.post("Master", { content: "refused back" }), window.post("Lin", { content: "refused lin" })]);
    return window.lines();
  });
  assert.deepEqual(drawn.map(({ text, mine, folded }) => ({ text, mine, folded })), [
    { text: "said by Master", mine: true, folded: false },
    { text: "said by Lin", mine: false, folded: false },
    { text: "notice", mine: false, folded: true },
    { text: "same name elsewhere", mine: true, folded: false },
    { text: "renamed", mine: false, folded: false },
    { text: "refused back", mine: true, folded: false },
    { text: "refused lin", mine: false, folded: false },
  ]);
});

test("own-posts R-4 and R-5: a right line is a bubble with no circle or name, its addressee at the head and its clock at the foot, and a run shows one clock", { timeout: 30000 }, async (t) => {
  const page = await openRoom(t);
  const shape = await page.evaluate(() => {
    const { drawTopic, appendMessage } = window.roomTest;
    drawTopic([
      window.post("Master", { to: ["Lin"], content: "一つめ" }),
      window.post("Master", { content: "二つめ" }),
      window.post("Lin", { content: "挟まる" }),
      window.post("Master", { content: "三つめ" }),
      // The next day: the divider ends the run.
      window.post("Master", { content: "翌日", ts: "2026-12-11T01:00:00Z" }),
    ]);
    appendMessage(window.post("Master", { content: "続けて", ts: "2026-12-11T01:05:00Z" }));
    const room = document.querySelector("#room");
    const mine = [...room.querySelectorAll(".message.mine")];
    const first = mine[0];
    const kids = [...first.children].map((el) => el.className.split(" ")[0] || el.tagName.toLowerCase());
    return {
      kids,
      avatar: mine.some((el) => el.querySelector(".avatar")),
      speaker: mine.some((el) => el.querySelector(".speaker")),
      head: first.querySelector(":scope > .meta")?.textContent,
      clocks: mine.map((el) => getComputedStyle(el.querySelector(":scope > .ts")).display !== "none"),
      direction: getComputedStyle(first.querySelector(".body")).direction,
      textAlign: getComputedStyle(first.querySelector(".body")).textAlign,
      maxWidth: getComputedStyle(first).maxWidth,
      otherMaxWidth: getComputedStyle(room.querySelector(".message:not(.mine)")).maxWidth,
      width: first.getBoundingClientRect().width,
      roomWidth: room.getBoundingClientRect().width,
      rightGap: room.getBoundingClientRect().right - first.getBoundingClientRect().right,
      leftGap: room.querySelector(".message:not(.mine)").getBoundingClientRect().left - room.getBoundingClientRect().left,
      lineClasses: [...room.children].map((el) => el.classList.contains("day") ? "day" : el.classList.contains("mine") ? "mine" : "other"),
    };
  });
  // The head carries the addressee, and the clock is last.
  assert.deepEqual(shape.kids, ["meta", "body", "ts"]);
  assert.equal(shape.head, "@Lin");
  assert.equal(shape.avatar, false);
  assert.equal(shape.speaker, false);
  assert.equal(shape.direction, "ltr");
  assert.notEqual(shape.textAlign, "right");
  assert.equal(shape.maxWidth, shape.otherMaxWidth, "the same 46em bound as every line");
  assert.ok(shape.width < shape.roomWidth / 2, "as wide as the line, not the column");
  assert.ok(shape.rightGap < shape.leftGap + 1, "the bubble stands at the right edge");
  // Runs: [一つめ, 二つめ] | Lin | [三つめ] | day | [翌日, 続けて].
  assert.deepEqual(shape.clocks, [false, true, true, false, true]);
  assert.deepEqual(shape.lineClasses.filter((one) => one !== "day").length, 6);
});

test("own-posts R-6 and R-7: the screen person's lines take the account's colour from one value, and joining after a save repaints them and declares the seat again", { timeout: 30000 }, async (t) => {
  const page = await openRoom(t);
  const before = await page.evaluate(async () => {
    const { drawTopic, appendMessage, join } = window.roomTest;
    await join();
    drawTopic([window.post("Master"), window.post("Lin")]);
    appendMessage(window.post("Master", { own: true, content: "live" }));
    const mine = [...document.querySelectorAll("#room .message.mine")];
    return {
      speakers: mine.map((el) => el.style.getPropertyValue("--speaker")),
      colours: mine.map((el) => getComputedStyle(el).backgroundColor),
      roomValue: document.querySelector("#room").style.getPropertyValue("--mine-speaker"),
    };
  });
  assert.equal(new Set(before.speakers).size, 1);
  assert.match(before.speakers[0], /var\(--mine-speaker/);
  assert.equal(before.colours[0], before.colours[1], "the read-back and the live line share the colour");
  assert.ok(before.roomValue, "the room carries the account's colour");

  const after = await page.evaluate(async () => {
    const { appendMessage, join, setAccounts } = window.roomTest;
    window.calls.length = 0;
    // The account saved with a new colour: the save joins again (account-dialog.ts).
    setAccounts([{ id: "me", name: "Hal", nickname: "Master", kind: "admin", hue: 300, command: "", args: [] }]);
    await join();
    appendMessage(window.post("Master", { content: "after" }));
    const mine = [...document.querySelectorAll("#room .message.mine")];
    return {
      colours: mine.map((el) => getComputedStyle(el).backgroundColor),
      roomValue: document.querySelector("#room").style.getPropertyValue("--mine-speaker"),
      join: window.calls.find(({ cmd }) => cmd === "room_join")?.args,
    };
  });
  assert.notEqual(after.roomValue, before.roomValue);
  assert.equal(new Set(after.colours).size, 1, "every line of the screen person, old and new, in one colour");
  assert.notEqual(after.colours[0], before.colours[0], "lines already drawn took the new colour");
  assert.deepEqual(after.join, { name: "Master", hue: 300, accountId: "me" });
});
