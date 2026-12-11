// html-preview R-4 (#676): the separate preview window's own title bar, the
// page the native window loads (html-preview.html with its host script), in
// real Edge. The page holds no capability; each window operation is a fixed
// navigation the native guard carries out, and here it is caught by a route.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { chromium } from "playwright-core";
import { createServer } from "vite";
import { edge } from "./screen-app.mjs";

async function openWindow(t) {
  const server = await createServer({ server: { host: "127.0.0.1", port: 0, strictPort: false }, logLevel: "error" });
  await server.listen();
  const base = server.resolvedUrls.local[0].replace(/\/$/, "");
  const browser = await chromium.launch({ executablePath: edge, headless: true });
  t.after(async () => { await browser.close(); await server.close(); });
  const page = await browser.newPage({ viewport: { width: 900, height: 600 } });
  const asked = [];
  // Aborted: the page stays where it is, as it does when the native guard blocks the navigation.
  await page.route(/\/html-preview-(window\/[a-z-]+|return)$/, (route) => { asked.push(new URL(route.request().url()).pathname); return route.abort("aborted"); });
  const errors = [];
  page.on("pageerror", (e) => errors.push(e));
  t.after(() => assert.deepEqual(errors, []));
  await page.goto(`${base}/html-preview.html`);
  await page.waitForFunction(() => document.querySelector("#window-maximize")?.title === "最大化");
  // What the native side hands over (src-tauri/src/html_preview.rs).
  await page.evaluate(() => { window.__htmlPreviewDocument = "<p>本文</p>"; window.__htmlPreviewName = "report.html"; window.__htmlPreviewCode = "<b class=\"x\">太字</b>\n<script>1</script>"; window.dispatchEvent(new Event("html-preview-update")); });
  const settle = async () => { await page.waitForTimeout(150); const got = asked.splice(0); return got.map((path) => path.replace(/^\/html-preview-/, "")); };
  return { page, settle };
}

test("html-preview R-4: no standard frame; the top row reads file name, プレビュー｜コード, メインウィンドウで開く, then the window's three at the right edge, drawn as the main window's", { timeout: 60000 }, async (t) => {
  const { page } = await openWindow(t);
  assert.equal(await page.locator("#file-name").textContent(), "report.html");
  const row = await page.locator("#titlebar").evaluate((bar) => ({ top: bar.getBoundingClientRect().top, first: document.body.firstElementChild === bar, order: [...bar.children].map((e) => e.id || e.className), right: bar.lastElementChild.getBoundingClientRect().right, width: document.documentElement.clientWidth }));
  assert.deepEqual([row.top, row.first], [0, true], "the top row");
  assert.deepEqual(row.order, ["file-name", "views", "return-main", "window-controls"]);
  assert.equal(row.right, row.width, "the window's three at the right edge");
  assert.deepEqual(await page.locator(".views button").allTextContents(), ["プレビュー", "コード"]);
  assert.equal((await page.locator("#return-main").textContent()).trim(), "メインウィンドウで開く");
  // The main window's shapes (src/screen/base.ts ICONS) and its 2.75rem buttons.
  const icons = readFileSync("src/screen/base.ts", "utf8");
  const shapes = await page.locator(".window-controls svg > *").evaluateAll((all) => all.map((e) => [...e.attributes].map((a) => `${a.name}: "${a.value}"`).join(", ")));
  assert.equal(shapes.length, 6);
  for (const shape of shapes) assert.ok(icons.includes(shape) || icons.replace(/" \+\s*"/g, "").includes(shape), shape);
  assert.deepEqual(await page.locator(".window-controls button").evaluateAll((all) => all.map((e) => [e.id, e.getAttribute("aria-label"), getComputedStyle(e).width])), [["window-minimize", "最小化", "44px"], ["window-maximize", "最大化", "44px"], ["window-close", "閉じる", "44px"]]);
  // The native window is made without decorations, titled after the file.
  const native = readFileSync("src-tauri/src/html_preview.rs", "utf8");
  assert.match(native, /\.title\(window_title\(&shown\.name\)\)[\s\S]{0,200}\.decorations\(false\)/);
  assert.equal(await page.title(), "Pullcept", "the page's own title before the native one is set");
});

test("html-preview R-4: the bar's empty space moves the window, a double click maximizes or restores, the buttons do their own and not a drag", { timeout: 60000 }, async (t) => {
  const { page, settle } = await openWindow(t);
  const name = await page.locator("#file-name").boundingBox();
  await page.mouse.click(name.x + 4, name.y + name.height / 2);
  assert.deepEqual(await settle(), ["window/drag"]);
  await page.mouse.dblclick(name.x + 4, name.y + name.height / 2);
  // The first press's drag may be overtaken by the second's navigation; the double click ends in the toggle.
  assert.equal((await settle()).at(-1), "window/toggle-maximize");
  for (const [id, action] of [["#window-minimize", "minimize"], ["#window-maximize", "toggle-maximize"], ["#window-close", "close"]]) {
    await page.locator(id).click();
    assert.deepEqual(await settle(), [`window/${action}`], id);
  }
  await page.locator("#show-code").click();
  await page.locator("#show-preview").click();
  assert.deepEqual(await settle(), [], "the switch does not drag");
  await page.locator("#return-main").click();
  assert.deepEqual(await settle(), ["return"]);
});

test("html-preview R-4: 最大化 turns to 元に戻す with the two-square drawing at every size change the native side reports, and back", { timeout: 60000 }, async (t) => {
  const { page } = await openWindow(t);
  const maximize = page.locator("#window-maximize");
  const drawn = () => maximize.evaluate((e) => [...e.querySelectorAll("svg")].filter((svg) => getComputedStyle(svg).display !== "none").map((svg) => svg.getAttribute("class")));
  assert.deepEqual(await drawn(), ["maximize"]);
  for (const [maximized, label, shape] of [[true, "元に戻す", "restore"], [false, "最大化", "maximize"], [true, "元に戻す", "restore"]]) {
    await page.evaluate((m) => { window.__htmlPreviewMaximized = m; window.dispatchEvent(new Event("html-preview-window")); }, maximized);
    assert.deepEqual([await maximize.getAttribute("aria-label"), await maximize.getAttribute("title"), await drawn()], [label, label, [shape]]);
  }
});

test("html-preview R-4: the note sits under the bar, and the code view shows the source as text, uncoloured", { timeout: 60000 }, async (t) => {
  const { page } = await openWindow(t);
  const bar = await page.locator("#titlebar").boundingBox();
  const note = await page.locator("body > p").boundingBox();
  assert.ok(note.y >= bar.y + bar.height, "under the bar");
  assert.match(await page.locator("body > p").textContent(), /この枠の中だけで動きます/);
  await page.locator("#show-code").click();
  const code = page.locator("#code");
  assert.equal(await code.isVisible(), true);
  assert.equal(await code.textContent(), "<b class=\"x\">太字</b>\n<script>1</script>");
  assert.equal(await code.evaluate((e) => e.children.length), 0, "text only: no highlighting spans, nothing parsed");
  assert.equal(await page.locator("#preview").isHidden(), true);
});
