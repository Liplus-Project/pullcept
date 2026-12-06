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

async function openRoom(t, options) {
  const server = await createServer({
    server: { host: "127.0.0.1", port: 0 },
    logLevel: "error",
    plugins: [{
      name: "room-accessibility-test-entry",
      enforce: "pre",
      transform(code, id) {
        if (id.endsWith("/src/main.ts")) {
          return code.replace("void main();", "window.roomTest = { drawTopic, appendMessage };");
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
  const page = await browser.newPage(options);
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
  return page;
}

test("room posts expose readable Markdown and controls with a single selectable copy", { timeout: 30000 }, async t => {
  const page = await openRoom(t, { permissions: ["clipboard-read", "clipboard-write"] });

  const markdown = [
    "# 聞き取れる見出し",
    "Before **strong words** and a [post link](https://example.test/) after.",
    "- First item\n- Second item",
    "| Header |\n| --- |\n| Readable cell |",
    "```html fixture.html\n<h1>Preview fixture</h1>\n```",
  ].join("\n\n");
  await page.evaluate(content => {
    const post = { speaker: "Fixture speaker", ts: "2026-11-25T00:00:00Z", to: [], account: null, hue: null, own: false };
    window.roomTest.drawTopic([{ ...post, message_id: "history", content: `History post\n\n${content}` }]);
    window.roomTest.appendMessage({ ...post, message_id: "live", content: `Live post\n\n${content}` });
  }, markdown);
  const room = page.locator("#room");
  assert.equal(await room.getAttribute("aria-live"), "polite");
  const posts = await room.getByRole("article").all();
  assert.equal(posts.length, 2);
  for (const [index, post] of posts.entries()) {
    const snapshot = await post.ariaSnapshot();
    assert.match(snapshot, index === 0 ? /History post/ : /Live post/);
    assert.match(snapshot, /heading "聞き取れる見出し"/);
    assert.match(snapshot, /listitem: Second item/);
    assert.match(snapshot, /cell "Readable cell"/);
    assert.match(snapshot, /link "post link"/);
    assert.match(snapshot, /button "fixture.html のプレビューを開く"/);
    assert.equal(snapshot.match(/strong words/g)?.length, 1);
  }

  const live = posts[1];
  const paragraph = live.locator("p").filter({ hasText: "post link" });
  const selected = await paragraph.evaluate(el => {
    const selection = getSelection();
    selection.selectAllChildren(el);
    return selection.toString();
  });
  const expected = "Before strong words and a post link after.";
  assert.equal(selected, expected);
  await page.keyboard.press("ControlOrMeta+c");
  assert.equal(await page.evaluate(() => navigator.clipboard.readText()), expected);
  const richClipboard = await page.evaluate(async () => {
    const [item] = await navigator.clipboard.read();
    const html = await (await item.getType("text/html")).text();
    return new DOMParser().parseFromString(html, "text/html").body.textContent;
  });
  assert.equal(richClipboard, expected);
  await page.evaluate(() => getSelection().removeAllRanges());
  await live.getByRole("link", { name: "post link" }).click();
  await page.waitForFunction(() => window.calls.some(({ cmd, args }) => cmd === "open_post_url" && args.url === "https://example.test/"));
  await live.getByRole("button", { name: "fixture.html のプレビューを開く" }).click();
  await page.waitForFunction(() => window.calls.some(({ cmd, args }) => cmd === "html_preview" && args.pane?.document.includes("Preview fixture")));
});

test("Windows paths retain their Markdown escapes when displayed and clicked", { timeout: 30000 }, async t => {
  const page = await openRoom(t);
  const drive = String.raw`D:\Users\hal\Codex_Luna\.artifacts\ntl-logo\ntl.png`;
  const unc = String.raw`\\server\share\.dir\file.txt`;
  const quoted = String.raw`C:\a\[b]\c.png`;
  const root = "C:\\";
  const url = String.raw`https://example.test/a\.b`;
  const markdown = [
    `**${drive}**、${unc}、"${quoted}"、${url}。`,
    `${root}\nNext line`,
    `\\*literal\\* \\. \`${drive}\``,
    "Before hard break\\\nAfter hard break",
  ].join("\n\n");
  await page.evaluate(content => {
    window.roomTest.drawTopic([{
      speaker: "Fixture speaker", ts: "2026-11-25T00:00:00Z", to: [], account: null, hue: null,
      own: false, message_id: "path", content,
    }]);
  }, markdown);

  const post = page.locator("#room").getByRole("article");
  assert.equal(await post.getByRole("link").count(), 5);
  assert.equal(await post.locator("strong").getByRole("link").count(), 1);
  for (const path of [drive, unc, quoted, root]) {
    await post.getByRole("link", { name: path, exact: true }).click({ timeout: 5000 });
    await page.waitForFunction(path => window.calls.some(({ cmd, args }) =>
      cmd === "open_post_path" && args.path === path), path, { timeout: 5000 });
  }
  await post.getByRole("link", { name: url, exact: true }).click({ timeout: 5000 });
  await page.waitForFunction(url => window.calls.some(({ cmd, args }) =>
    cmd === "open_post_url" && args.url === url), url, { timeout: 5000 });
  assert.equal(await post.locator('code [aria-hidden="true"]').innerText(), drive);
  assert.match(await post.ariaSnapshot(), /\*literal\* \./);
  const hardBreak = post.locator("p").filter({ hasText: "Before hard break" });
  assert.deepEqual(await hardBreak.locator(':scope > [aria-hidden="true"]').allTextContents(),
    ["Before hard break", "\n", "After hard break"]);
});

test("long history and arriving posts scroll inside the room", { timeout: 30000 }, async t => {
  const page = await openRoom(t, { viewport: { width: 1000, height: 640 }, reducedMotion: "reduce" });
  const measurements = await page.evaluate(() => {
    const post = {
      speaker: "Fixture speaker", ts: "2026-11-25T00:00:00Z", to: [], account: null, hue: null, own: false,
      content: "A short paragraph with **readable Markdown**.\n\nOne more paragraph.",
    };
    const room = document.querySelector("#room");
    const composer = document.querySelector("#composer");
    const root = document.scrollingElement;
    const measure = () => ({
      pageHeight: root.clientHeight,
      pageScrollHeight: root.scrollHeight,
      roomHeight: room.clientHeight,
      roomScrollHeight: room.scrollHeight,
      composerBottom: composer.getBoundingClientRect().bottom,
    });

    window.roomTest.drawTopic(Array.from({ length: 40 }, (_, i) => ({ ...post, message_id: `history-${i}` })));
    const history = measure();
    window.roomTest.appendMessage({ ...post, message_id: "arriving" });
    return { history, arriving: measure() };
  });

  assert.deepEqual(
    Object.values(measurements).map(({ pageHeight, pageScrollHeight }) => pageScrollHeight - pageHeight),
    [0, 0],
    `The page should fit after loading history and after an append: ${JSON.stringify(measurements)}`,
  );
  for (const { pageHeight, roomHeight, roomScrollHeight, composerBottom } of Object.values(measurements)) {
    assert.ok(roomScrollHeight > roomHeight, "The room has its own scroll range");
    assert.ok(composerBottom <= pageHeight, "The composer fits in the viewport");
  }
  assert.ok(measurements.arriving.roomScrollHeight > measurements.history.roomScrollHeight, "The arriving post extends the room");
  await page.locator("#room").evaluate(room => { room.scrollTop = 0; });
  await page.locator("#room").hover();
  await page.mouse.wheel(0, 130);
  await page.waitForFunction(() => document.querySelector("#room").scrollTop > 0);
  assert.equal(await page.evaluate(() => document.scrollingElement.scrollTop), 0);
});

test("reading text stays inside horizontally scrolling code and tables", { timeout: 30000 }, async t => {
  const page = await openRoom(t, { viewport: { width: 1000, height: 640 }, reducedMotion: "reduce" });
  const longLine = Array.from({ length: 60 }, (_, i) => `token${i}`).join("_");
  const wideRow = Array.from({ length: 30 }, (_, i) => `wide-cell-${i}`);
  const content = [
    "```\n" + longLine + "\n```",
    `| ${wideRow.join(" | ")} |\n| ${wideRow.map(() => "---").join(" | ")} |\n| ${wideRow.join(" | ")} |`,
  ].join("\n\n");
  const measured = await page.evaluate(content => {
    const post = { speaker: "Fixture speaker", ts: "2026-11-25T00:00:00Z", to: [], account: null, hue: null, own: false };
    window.roomTest.drawTopic([{ ...post, message_id: "wide-history", content }]);
    window.roomTest.appendMessage({ ...post, message_id: "wide-live", content });
    const room = document.querySelector("#room");
    const root = document.scrollingElement;
    const pre = room.querySelector(".message .code-block pre");
    const table = room.querySelector(".message .body .md-table");
    return {
      roomScrollWidth: room.scrollWidth,
      roomClientWidth: room.clientWidth,
      pageScrollHeight: root.scrollHeight,
      pageHeight: root.clientHeight,
      pageScrollWidth: root.scrollWidth,
      pageWidth: root.clientWidth,
      preScrollWidth: pre.scrollWidth,
      preClientWidth: pre.clientWidth,
      tableScrollWidth: table.scrollWidth,
      tableClientWidth: table.clientWidth,
    };
  }, content);
  const detail = JSON.stringify(measured);
  assert.ok(measured.roomScrollWidth <= measured.roomClientWidth + 1, `The room does not scroll sideways: ${detail}`);
  assert.ok(measured.pageScrollWidth <= measured.pageWidth + 1, `The page does not scroll sideways: ${detail}`);
  assert.ok(measured.pageScrollHeight <= measured.pageHeight, `The page fits vertically: ${detail}`);
  assert.ok(measured.preScrollWidth > measured.preClientWidth, `Long code still scrolls inside its box: ${detail}`);
  assert.ok(measured.tableScrollWidth > measured.tableClientWidth, `A wide table still scrolls inside its frame: ${detail}`);
});

async function measureColumn(page) {
  return page.evaluate(() => {
    const post = { speaker: "Fixture speaker", ts: "2026-11-25T00:00:00Z", to: [], account: null, hue: null };
    const long = "A paragraph long enough to fill the line's whole measure. ".repeat(8);
    window.roomTest.drawTopic([
      { ...post, own: false, message_id: "other", content: long },
      { ...post, speaker: "human", own: true, message_id: "mine", content: "My own short line." },
    ]);
    const room = document.querySelector("#room");
    const roomRect = room.getBoundingClientRect();
    const style = getComputedStyle(room);
    const contentLeft = roomRect.left + room.clientLeft + parseFloat(style.paddingLeft);
    const contentRight = roomRect.left + room.clientLeft + room.clientWidth - parseFloat(style.paddingRight);
    const other = room.querySelector(".message:not(.mine)").getBoundingClientRect();
    const mine = room.querySelector(".message.mine").getBoundingClientRect();
    const composer = document.querySelector("#composer");
    const composerRect = composer.getBoundingClientRect();
    const composerStyle = getComputedStyle(composer);
    const box = document.querySelector("#composer-box").getBoundingClientRect();
    return {
      contentLeft, contentRight,
      otherLeft: other.left, otherRight: other.right,
      mineRight: mine.right,
      composerLeft: composerRect.left + parseFloat(composerStyle.paddingLeft),
      composerRight: composerRect.right - parseFloat(composerStyle.paddingRight),
      boxLeft: box.left, boxRight: box.right,
      pageScrollWidth: document.scrollingElement.scrollWidth,
      pageWidth: document.scrollingElement.clientWidth,
      roomScrollWidth: room.scrollWidth, roomClientWidth: room.clientWidth,
    };
  });
}

test("on a wide window the conversation and the composer share one centred column", { timeout: 30000 }, async t => {
  const page = await openRoom(t, { viewport: { width: 1900, height: 1000 }, reducedMotion: "reduce" });
  const m = await measureColumn(page);
  const detail = JSON.stringify(m);
  const columnWidth = m.otherRight - m.otherLeft;
  const near = (a, b, tolerance, what) => assert.ok(Math.abs(a - b) <= tolerance, `${what}: ${detail}`);
  assert.ok(columnWidth < m.contentRight - m.contentLeft - 100, `The column is narrower than the room: ${detail}`);
  near(m.otherLeft - m.contentLeft, m.contentRight - m.otherRight, 3, "The column stands at the room's middle");
  near(m.mineRight, m.otherRight, 2, "One's own bubble ends at the column's right edge");
  near(m.boxRight - m.boxLeft, columnWidth, 2, "The composer box is as wide as the column");
  near(m.boxLeft - m.composerLeft, m.composerRight - m.boxRight, 3, "The composer box stands at the composer's middle");
  assert.ok(m.roomScrollWidth <= m.roomClientWidth + 1, `The room does not scroll sideways: ${detail}`);
  assert.ok(m.pageScrollWidth <= m.pageWidth + 1, `The page does not scroll sideways: ${detail}`);
  const shot = process.env.COLUMN_SCREENSHOT;
  if (shot) await page.screenshot({ path: shot });

  // The column is counted in the conversation's size, so it grows with the text.
  await page.evaluate(() => {
    for (const el of document.querySelectorAll("#room, #input, #composer-box")) {
      el.style.setProperty("--room-font-size", "calc(1.25rem / var(--ui-scale))");
    }
  });
  const larger = await measureColumn(page);
  const largerDetail = JSON.stringify(larger);
  near((larger.otherRight - larger.otherLeft) / columnWidth, 1.25, 0.01, `The column grows with the room's size (${largerDetail})`);
  near(larger.boxRight - larger.boxLeft, larger.otherRight - larger.otherLeft, 2, `The composer box grows with it (${largerDetail})`);
});

test("on a narrow window the column is the room's whole width", { timeout: 30000 }, async t => {
  const page = await openRoom(t, { viewport: { width: 700, height: 640 }, reducedMotion: "reduce" });
  const m = await measureColumn(page);
  const detail = JSON.stringify(m);
  const near = (a, b, tolerance, what) => assert.ok(Math.abs(a - b) <= tolerance, `${what}: ${detail}`);
  near(m.otherLeft, m.contentLeft, 1, "Everyone else's line starts at the room's left edge");
  near(m.mineRight, m.contentRight, 1, "One's own bubble ends at the room's right edge");
  near(m.boxLeft, m.composerLeft, 1, "The composer box starts at the composer's left edge");
  near(m.boxRight, m.composerRight, 1, "The composer box ends at the composer's right edge");
});
