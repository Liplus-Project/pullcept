// room-attachments R-1, R-3, R-5 and room-addressing R-3, R-7 to R-9 (#673):
// what the composer sends and puts back, and how a post's addressees and
// attachments are drawn, in real Edge against the real screen modules and the
// app's own startup, with Tauri stubbed.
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

const root = "C:\\Users\\test\\AppData\\pullcept\\logs\\main\\attachments";
const accounts = [
  { id: "human", name: "マスター", kind: "admin", command: "", args: [], cwd: null, hue: null },
  { id: "lin", name: "Claude Lin", nickname: "Lin", kind: "claude_code", command: "claude", args: [], cwd: null, hue: 200 },
  { id: "lay", name: "Claude Lay", nickname: "Lay", kind: "claude_code", command: "claude", args: [], cwd: null, hue: 30 },
];
const roster = [
  { id: "me", name: "マスター", account: "human", own: true, hue: null },
  { id: "lin-1", name: "Lin", account: "lin", own: false, hue: 200 },
  { id: "lin-2", name: "Lin", account: "lin", own: false, hue: 200 },
  { id: "lay", name: "Lay", account: "lay", own: false, hue: 30 },
  { id: "luna", name: "Luna", account: null, own: false, hue: null },
];
const current = { topic_id: "t", created_at: new Date().toISOString() };
const base = { accounts, roster, root, current, topics: [] };

async function openApp(t, stub) {
  const server = await createServer({
    server: { host: "127.0.0.1", port: 0 },
    logLevel: "error",
    plugins: [{
      name: "composer-test-entry",
      enforce: "pre",
      transform(code, id) {
        if (id.endsWith("/src/main.ts")) {
          return code.replace(
            "void main();",
            "window.appTest = { attachPaths: (paths) => attachPaths(paths), drawTopic: (posts) => drawTopic(posts) };\nvoid main().then(() => { window.started = true; });",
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
    window.stub = stub;
    window.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
      transformCallback: () => 1,
      unregisterCallback() {},
      async invoke(cmd, args) {
        window.calls.push({ cmd, args });
        const s = window.stub;
        switch (cmd) {
          case "plugin:event|listen": return 1;
          case "load_config": return { accounts: s.accounts, panels: { history: true, participants: true } };
          case "room_topics": if (s.topicsError) throw s.topicsError; return s.topics;
          case "room_current_topic": return s.current;
          case "room_topic_log": return s.logs?.[args.topicId] ?? [];
          case "seated_accounts": return s.seats ?? [];
          case "home_dir": return "C:/Users/test";
          case "room_attachments_dir": return s.root;
          case "permission_requests": return [];
          case "room_participants": return s.roster ?? [];
          case "room_attach_path": if (s.attachError) throw s.attachError; return `${s.root}\\${args.topicId}\\saved-${args.path.split(/[\\/]/).pop()}`;
          case "room_post": { const answer = s.posts?.shift(); if (answer instanceof Error || typeof answer === "string") throw answer; return answer ?? { delivered: true, message_id: `sent-${window.calls.length}`, missed: [] }; }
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

const posts = (page) => page.evaluate(() => window.calls.filter(({ cmd }) => cmd === "room_post").map(({ args }) => args.content));
const typed = (page) => page.evaluate(() => document.querySelector("#input").innerText.replace(/\n$/, ""));
const status = (page) => page.locator("#status").textContent();

test("room-attachments R-1 and R-3: files are saved first, in order, and named in the post under 添付:; a failed save sends nothing and puts everything back; a refused post is not saved twice", { timeout: 60000 }, async (t) => {
  const page = await openApp(t, { ...base, posts: [{ delivered: false, message_id: null, missed: [] }] });
  await page.evaluate(() => window.appTest.attachPaths(["D:\\work\\a.png", "D:\\work\\b.txt"]));
  await page.locator("#input").click();
  await page.keyboard.type("見てください");
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => window.calls.some(({ cmd }) => cmd === "room_post"));
  const saves = await page.evaluate(() => window.calls.filter(({ cmd }) => cmd === "room_attach_path").map(({ cmd, args }) => `${cmd}:${args.topicId}:${args.path}`));
  assert.deepEqual(saves, ["room_attach_path:t:D:\\work\\a.png", "room_attach_path:t:D:\\work\\b.txt"], "the copy is taken, in the order of the chips");
  const order = await page.evaluate(() => window.calls.map(({ cmd }) => cmd).filter((cmd) => cmd === "room_attach_path" || cmd === "room_post"));
  assert.deepEqual(order, ["room_attach_path", "room_attach_path", "room_post"]);
  assert.deepEqual(await posts(page), [`見てください\n\n添付:\n${root}\\t\\saved-a.png\n${root}\\t\\saved-b.txt`]);

  // Refused: the text and the chips are back, and sending again saves nothing.
  assert.equal(await typed(page), "見てください");
  assert.equal(await page.locator("#attachments li").count(), 2);
  await page.locator("#input").click();
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => window.calls.filter(({ cmd }) => cmd === "room_post").length === 2);
  assert.equal(await page.evaluate(() => window.calls.filter(({ cmd }) => cmd === "room_attach_path").length), 2);
  assert.equal(await page.locator("#attachments li").count(), 0);

  // Files alone: the block alone.
  await page.evaluate(() => window.appTest.attachPaths(["D:\\work\\c.pdf"]));
  await page.locator("#input").click();
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => window.calls.filter(({ cmd }) => cmd === "room_post").length === 3);
  assert.equal((await posts(page))[2], `添付:\n${root}\\t\\saved-c.pdf`);

  // A save that fails: nothing goes to the room, and the text and chips are back.
  await page.evaluate(() => { window.stub.attachError = "disk full"; window.appTest.attachPaths(["D:\\work\\d.png"]); });
  await page.locator("#input").click();
  await page.keyboard.type("失敗する");
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => document.querySelector("#status").textContent.includes("添付を保存できませんでした"));
  assert.equal((await posts(page)).length, 3);
  assert.equal(await typed(page), "失敗する");
  assert.equal(await page.locator("#attachments li").count(), 1);
});

test("room-attachments R-5: a 添付: block whose every path is under this room's attachments is drawn as pictures and chips; any other block stays text", { timeout: 60000 }, async (t) => {
  const page = await openApp(t, base);
  const drawn = await page.evaluate((root) => {
    const post = (id, content) => ({ message_id: id, speaker: "Lin", content, ts: new Date().toISOString(), to: [] });
    window.appTest.drawTopic([
      post("inside", `見て\n\n添付:\n${root}\\t\\a.txt\n${root}\\t\\b.png`),
      post("alone", `添付:\n${root}\\t\\c.zip`),
      post("outside", `見て\n\n添付:\n${root}\\t\\a.txt\nC:\\Windows\\win.ini`),
    ]);
    return [...document.querySelectorAll("#room .message")].map((line) => ({
      text: [...line.querySelectorAll(".body .post-readable-text")].map((one) => one.textContent).join(""),
      chips: [...line.querySelectorAll(".attachments .file")].map((one) => `${one.querySelector(".name").textContent}/${one.querySelector(".kind").textContent}`),
      pictures: line.querySelectorAll(".attachments .thumb, .attachments .file").length,
    }));
  }, root);
  assert.equal(drawn[0].text, "見て");
  assert.equal(drawn[0].pictures, 2);
  assert.ok(drawn[0].chips.includes("a.txt/TXT"));
  assert.deepEqual(drawn[1], { text: "", chips: ["c.zip/ZIP"], pictures: 1 });
  assert.equal(drawn[2].pictures, 0);
  assert.match(drawn[2].text, /添付:.*win\.ini/s);
});

test("room-addressing R-3 and R-8: a post the room does not take is put back as it was written, @names included", { timeout: 60000 }, async (t) => {
  const page = await openApp(t, { ...base, posts: [
    "宛先の @名前 のほかに本文がありません。",
    { delivered: false, message_id: null, missed: [{ message_id: "x", speaker: "Lay", content: "先に", ts: new Date().toISOString(), to: [], hue: null, account: null }] },
    "network down",
  ] });
  for (const [said, expected] of [["@Lin ", /宛先の @名前 のほかに本文がありません。/], ["@Lin @Lay 見て", /送っていません/], ["@Lay 返して", /発言を送れませんでした/]]) {
    await page.locator("#input").click();
    await page.keyboard.type(said);
    await page.keyboard.press("Escape");
    await page.keyboard.press("Enter");
    await page.waitForFunction((pattern) => new RegExp(pattern).test(document.querySelector("#status").textContent), expected.source);
    assert.equal(await typed(page), said.trim(), "the text as written, before the room took the @names out");
    await page.locator("#input").click();
    await page.keyboard.press("Control+a");
    await page.keyboard.press("Delete");
  }
});

test("room-addressing R-7: @ opens the roster's names but one's own, one entry per name, narrowed, moved and picked by key or click, and shut by Esc", { timeout: 60000 }, async (t) => {
  const page = await openApp(t, base);
  const options = () => page.evaluate(() => [...document.querySelectorAll("#mention-list [role=option]")].map((one) => `${one.getAttribute("aria-selected") === "true" ? ">" : ""}${one.textContent}`));
  const list = page.locator("#mention-list");
  await page.locator("#input").click();
  await page.keyboard.type("a@");
  assert.equal(await list.isHidden(), true, "not in the middle of a word");
  await page.keyboard.press("Control+a");
  await page.keyboard.press("Delete");
  await page.keyboard.type("@");
  assert.deepEqual(await options(), [">Lin（同名の全参加者宛て）", "Lay", "Luna"]);
  await page.keyboard.type("l");
  assert.deepEqual(await options(), [">Lin（同名の全参加者宛て）", "Lay", "Luna"], "case aside");
  await page.keyboard.type("U");
  assert.deepEqual(await options(), [">Luna"]);
  await page.keyboard.press("Backspace");
  assert.deepEqual(await options(), ["Lin（同名の全参加者宛て）", "Lay", ">Luna"], "the keys stay on the one picked as the list widens");
  await page.keyboard.press("ArrowDown");
  assert.deepEqual(await options(), [">Lin（同名の全参加者宛て）", "Lay", "Luna"]);
  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("ArrowUp");
  assert.deepEqual(await options(), ["Lin（同名の全参加者宛て）", ">Lay", "Luna"]);
  await page.keyboard.press("Tab");
  assert.equal(await typed(page), "@Lay ");
  assert.equal(await list.isHidden(), true);
  await page.keyboard.type("＠");
  assert.equal(await list.isHidden(), false, "the full-width ＠ opens it too");
  await page.keyboard.press("Enter");
  assert.equal(await typed(page), "@Lay @Lin ");
  await page.keyboard.type("@");
  await page.locator("#mention-list [role=option]", { hasText: "Luna" }).click();
  assert.equal(await typed(page), "@Lay @Lin @Luna ");
  await page.keyboard.type("@");
  await page.keyboard.press("Escape");
  assert.equal(await list.isHidden(), true);
  await page.keyboard.type(" @");
  assert.equal(await list.isHidden(), false);
  await page.keyboard.press("Shift+Enter");
  assert.equal(await list.isHidden(), true);
  assert.match(await typed(page), /@Luna @ @\n+$/, "Shift+Enter is a line break, not a pick");
  // Picking only writes: nothing was sent.
  assert.deepEqual(await posts(page), []);
});

test("room-addressing R-9: a line's heading lists its addressees as @name, separated by spaces", { timeout: 60000 }, async (t) => {
  const page = await openApp(t, base);
  const head = await page.evaluate(() => {
    window.appTest.drawTopic([{ message_id: "m", speaker: "Lin", content: "二人へ", ts: new Date().toISOString(), to: ["Lay", "マスター"] }]);
    const to = document.querySelector("#room .message .to");
    return { names: [...to.querySelectorAll(".addressee")].map((one) => one.textContent), gap: getComputedStyle(to).columnGap, text: to.innerText };
  });
  assert.deepEqual(head.names, ["@Lay", "@マスター"]);
  assert.ok(head.text.includes(" ") || parseFloat(head.gap) > 0, "set apart from each other");
});
