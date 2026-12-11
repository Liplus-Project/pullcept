// sidebars, titlebar and app-quit (#676): the title bar, the two side panels
// and closing the app, in real Edge against the app's own screen with Tauri
// stubbed.
import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { useApp, run, called, style, token, stub, accounts, roster } from "./screen-app.mjs";

const app = useApp();
const box = (page, selector) => page.locator(selector).first().evaluate((e) => { const r = e.getBoundingClientRect(); return { left: r.left, right: r.right, top: r.top, bottom: r.bottom, width: r.width, height: r.height }; });
const commands = (page) => page.evaluate(() => window.calls.map((one) => one.cmd));
const start = (page, id) => run(page, "startSession(accounts.find((one) => one.id === arg))", id);

/**
 * Tauri's own drag-region script, the one the runtime injects into the window,
 * read from the crate this app locks. Null when the crate is not fetched yet.
 */
function tauriDragScript() {
  const lock = readFileSync("src-tauri/Cargo.lock", "utf8");
  const version = /name = "tauri"\nversion = "([^"]+)"/.exec(lock)?.[1];
  const registry = join(process.env.CARGO_HOME ?? join(homedir(), ".cargo"), "registry", "src");
  if (!version || !existsSync(registry)) return null;
  for (const index of readdirSync(registry)) {
    const file = join(registry, index, `tauri-${version}`, "src", "window", "scripts", "drag.js");
    if (existsSync(file)) return readFileSync(file, "utf8").replace("__TEMPLATE_os_name__", JSON.stringify("windows"));
  }
  return null;
}

// ---------------------------------------------------------------- sidebars

test("sidebars R-1: the topics button stands right of the app icon and the accounts button left of the window buttons, both kept when folded, each opening and folding", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  const order = await page.locator("#titlebar").evaluate((bar) => [...bar.children].filter((e) => getComputedStyle(e).display !== "none").map((e) => e.id));
  assert.equal(order[0], "app-icon");
  assert.equal(order[1], "toggle-history");
  assert.deepEqual(order.slice(-2), ["toggle-participants", "window-controls"]);
  for (const [button, panel] of [["#toggle-history", "#history"], ["#toggle-participants", "#participants"]]) {
    await page.locator(button).click();
    assert.equal(await page.locator(panel).isHidden(), true, `${button} folds`);
    assert.equal(await page.locator(button).isVisible(), true, `${button} stays`);
    await page.locator(button).click();
    assert.equal(await page.locator(panel).isVisible(), true, `${button} opens`);
  }
});

test("sidebars R-2: the two buttons draw one rounded square with an upright line, mirrored, the line on the side of the panel each folds", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  const line = (id) => page.locator(`${id} svg`).evaluate((svg) => {
    const l = svg.querySelector("line").getBoundingClientRect(), r = svg.querySelector("rect").getBoundingClientRect();
    return { rounded: Number(svg.querySelector("rect").getAttribute("rx")) > 0, upright: Math.abs(l.width) < 2 && l.height > r.height / 2, side: l.left + l.width / 2 < r.left + r.width / 2 ? "left" : "right", rect: svg.querySelector("rect").outerHTML, x1: svg.querySelector("line").getAttribute("x1") };
  });
  const left = await line("#toggle-history");
  const right = await line("#toggle-participants");
  assert.deepEqual([left.rounded, left.upright, left.side], [true, true, "left"]);
  assert.deepEqual([right.rounded, right.upright, right.side], [true, true, "right"]);
  assert.deepEqual([left.rect, left.x1], [right.rect, right.x1], "one drawing, mirrored");
});

test("sidebars R-3: the buttons are named トピックの開閉 and アカウントの開閉 whatever the state, which aria-expanded says", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  for (const [id, name] of [["#toggle-history", "トピックの開閉"], ["#toggle-participants", "アカウントの開閉"]]) {
    const button = page.locator(id);
    assert.equal(await button.getAttribute("aria-label"), name);
    assert.equal(await button.getAttribute("aria-expanded"), "true");
    await button.click();
    assert.equal(await button.getAttribute("aria-label"), name);
    assert.equal(await button.getAttribute("aria-expanded"), "false");
  }
});

test("sidebars R-4: a folded panel takes no width at all", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  const roomWidth = () => box(page, "#room-frame").then((one) => one.width);
  const both = await roomWidth();
  await page.locator("#toggle-history").click();
  await page.locator("#toggle-participants").click();
  assert.deepEqual(await page.evaluate(() => ["#history", "#participants"].map((s) => document.querySelector(s).getBoundingClientRect().width)), [0, 0]);
  const none = await roomWidth();
  assert.ok(none > both);
  assert.equal(await page.evaluate(() => { const m = document.querySelector("main") ?? document.querySelector("#room-frame").parentElement; return Math.round(m.getBoundingClientRect().width); }), await page.evaluate(() => Math.round(document.documentElement.clientWidth)), "the room reaches both edges");
});

test("sidebars R-5: folding hides only: the roster, seats and topic index keep arriving and show when opened", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await page.locator("#toggle-history").click();
  await page.locator("#toggle-participants").click();
  await page.evaluate(() => window.emitEvent("room-participants", { topic_id: "t", participants: [{ id: "me", name: "マスター", account: "human", own: true, hue: null }, { id: "g", name: "Guest", account: null, own: false, hue: null }] }));
  await page.evaluate(() => { window.stub.topics = [...window.stub.topics, { topic_id: "u", title: "別の話", created_at: new Date().toISOString(), updated_at: new Date().toISOString(), sessions: {} }]; });
  await page.evaluate(() => window.emitEvent("room-topics", window.stub.topics));
  await start(page, "lay");
  await page.locator("#toggle-history").click();
  await page.locator("#toggle-participants").click();
  assert.equal(await page.locator("#roster .member", { hasText: "Guest" }).count(), 1, "the roster");
  assert.equal(await page.locator("#roster button.stop").count(), 1, "the seat");
  await page.waitForFunction(() => document.querySelector("#history").textContent.includes("別の話"));
});

test("sidebars R-6: each press writes the panels to config.json, and a config without them reads both open", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { data: stub({ panels: { history: false, participants: true } }) });
  assert.equal(await page.locator("#history").isHidden(), true, "read from the config");
  await page.locator("#toggle-participants").click();
  assert.deepEqual((await called(page, "save_config")).at(-1).config.panels, { history: false, participants: false });
  await page.locator("#toggle-history").click();
  assert.deepEqual((await called(page, "save_config")).at(-1).config.panels, { history: true, participants: false });
  const old = await app.open(t, { init: "window.handlers.load_config = () => ({ accounts: window.stub.accounts })" });
  assert.deepEqual(await old.evaluate(() => [document.querySelector("#history").hidden, document.querySelector("#participants").hidden]), [false, false]);
});

test("sidebars R-7: Ctrl+B folds and opens the topics panel only, and is the terminal's while the terminal has the focus", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await page.keyboard.press("Control+b");
  assert.deepEqual(await page.evaluate(() => [document.querySelector("#history").hidden, document.querySelector("#participants").hidden]), [true, false]);
  await page.keyboard.press("Control+b");
  assert.equal(await page.locator("#history").isVisible(), true);
  await start(page, "lay");
  await page.locator("#toggle-diagnostics").click();
  await page.locator("#terminal .xterm").click();
  await page.keyboard.press("Control+b");
  assert.equal(await page.locator("#history").isVisible(), true, "not the app's in the terminal");
  assert.deepEqual((await called(page, "write_pty")).map((one) => one.data), ["\x02"], "the terminal had it");
});

// ---------------------------------------------------------------- titlebar

test("titlebar R-1: the screen's own title bar is the top row, one line on --surface with a --line edge below", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  const bar = await box(page, "#titlebar");
  assert.equal(bar.top, 0);
  assert.equal(await page.evaluate(() => document.querySelector("#titlebar").previousElementSibling), null);
  const children = await page.locator("#titlebar > *").evaluateAll((all) => all.filter((e) => getComputedStyle(e).display !== "none").map((e) => Math.round(e.getBoundingClientRect().top + e.getBoundingClientRect().height / 2)));
  assert.equal(new Set(children.map((y) => Math.round(y / 4))).size, 1, "one row");
  assert.equal(await style(page, "#titlebar", "background-color"), await token(page, "--surface"));
  assert.equal(await style(page, "#titlebar", "border-bottom-color"), await token(page, "--line"));
  assert.equal(await style(page, "#titlebar", "border-bottom-style"), "solid");
});

test("titlebar R-2: the app icon (decoration only) at the left, the three window buttons at the right, and between them the topics button, the topic and its count, 端末, 設定 and the accounts button", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  const order = await page.locator("#titlebar").evaluate((bar) => [...bar.children].map((e) => e.id));
  assert.deepEqual(order, ["app-icon", "toggle-history", "room-title", "toggle-diagnostics", "open-settings", "toggle-participants", "window-controls"]);
  const icon = page.locator("#app-icon");
  assert.equal(await icon.getAttribute("alt"), "");
  const src = await icon.getAttribute("src");
  assert.ok(/app-icon\.svg$/.test(src) || decodeURIComponent(src).includes('color="#1e9be8"') || decodeURIComponent(src).includes("#1e9be8"), "src-tauri/app-icon.svg");
  assert.deepEqual(await page.locator("#window-controls button").evaluateAll((all) => all.map((e) => e.id)), ["window-minimize", "window-maximize", "window-close"]);
  assert.equal(await page.locator("#titlebar").evaluate((bar) => bar.textContent.includes("Pullcept")), false, "the window's name is the window title's");
});

test("titlebar R-3: the window buttons are line drawings with no frame or ground, --hover under the pointer, the bar's full height at its top right; close goes --close-ground and --close-ink in both themes; maximize says 元に戻す with two squares while maximized, asked again on every resize", { timeout: 60000 }, async (t) => {
  for (const colorScheme of ["light", "dark"]) {
    const page = await app.open(t, { colorScheme, viewport: { width: 1280, height: 800 } });
    const bar = await box(page, "#titlebar");
    const controls = await box(page, "#window-controls");
    assert.deepEqual([controls.top, controls.right, controls.height], [bar.top, bar.right, bar.height - 1], "flush with the bar's top and right, its full height above the edge");
    for (const id of ["#window-minimize", "#window-maximize", "#window-close"]) {
      const button = page.locator(id);
      assert.deepEqual(await button.evaluate((e) => [getComputedStyle(e).borderTopStyle, getComputedStyle(e).backgroundColor, e.textContent.trim(), !!e.querySelector("svg")]), ["none", "rgba(0, 0, 0, 0)", "", true], id);
      await button.hover();
      const expected = id === "#window-close" ? "#c42b1c" : null;
      const ground = await button.evaluate((e) => getComputedStyle(e).backgroundColor);
      if (expected) {
        assert.equal(ground, await token(page, "--close-ground"));
        assert.equal(ground, "rgb(196, 43, 28)", `${colorScheme}: the same value`);
        assert.equal(await button.evaluate((e) => getComputedStyle(e).color), "rgb(255, 255, 255)");
      } else assert.equal(ground, await token(page, "--hover"), id);
    }
    const maximize = page.locator("#window-maximize");
    assert.equal(await maximize.getAttribute("aria-label"), "最大化");
    const plain = await maximize.innerHTML();
    await page.evaluate(() => { window.stub.maximized = true; });
    await page.evaluate(() => window.emitEvent("tauri://resize", { width: 1280, height: 800 }));
    await page.waitForFunction(() => document.querySelector("#window-maximize").getAttribute("aria-label") === "元に戻す");
    assert.equal(await maximize.getAttribute("title"), "元に戻す");
    assert.notEqual(await maximize.innerHTML(), plain);
    assert.ok(await maximize.evaluate((e) => e.querySelectorAll("rect, path").length >= 2 || /M.*M/.test(e.innerHTML)), "two squares");
    await page.evaluate(() => { window.stub.maximized = false; });
    await page.evaluate(() => window.emitEvent("tauri://resize", { width: 1000, height: 700 }));
    await page.waitForFunction(() => document.querySelector("#window-maximize").getAttribute("aria-label") === "最大化");
  }
});

test("titlebar R-4: the bar's empty space, the topic's count and the icon drag the window and a double click maximizes, by Tauri's own drag script; the buttons do not; the topic's name drags after a few pixels", async (t) => {
  const drag = tauriDragScript();
  if (!drag) return t.skip("Tauri's crate is not fetched here; its drag script cannot be read");
  const page = await app.open(t, { init: drag });
  const grabs = async (selector, count = 1, fromRight = false) => {
    await page.evaluate(() => { window.calls.length = 0; });
    const at = await box(page, selector);
    await page.mouse.click(fromRight ? at.right - 4 : at.left + Math.min(4, at.width / 2), at.top + at.height / 2, { clickCount: count });
    return (await commands(page)).filter((cmd) => /start_dragging|toggle_maximize/.test(cmd));
  };
  assert.deepEqual(await grabs("#room-title-count"), ["plugin:window|start_dragging"]);
  assert.deepEqual(await grabs("#app-icon"), ["plugin:window|start_dragging"]);
  assert.deepEqual(await grabs("#room-title", 1, true), ["plugin:window|start_dragging"], "the empty stretch of the bar");
  assert.deepEqual(await grabs("#room-title-count", 2), ["plugin:window|start_dragging", "plugin:window|internal_toggle_maximize"]);
  for (const id of ["#toggle-history", "#toggle-diagnostics", "#open-settings", "#toggle-participants", "#window-minimize"]) {
    const got = await grabs(id);
    assert.ok(!got.includes("plugin:window|start_dragging"), id);
    if (await page.locator("#settings-dialog").evaluate((e) => e.open)) await page.locator("#settings-close").click();
  }
  // The name: a press and a pull of a few pixels drags; a press alone renames.
  const name = await box(page, "#room-title-name");
  await page.evaluate(() => { window.calls.length = 0; });
  await page.mouse.move(name.left + 5, name.top + 5);
  await page.mouse.down();
  await page.mouse.move(name.left + 20, name.top + 5);
  await page.mouse.up();
  assert.deepEqual((await commands(page)).filter((cmd) => cmd.includes("dragging")), ["plugin:window|start_dragging"]);
  assert.equal(await page.locator("#room-title input.rename").count(), 0);
});

test("titlebar R-5: close asks the window to close, which goes through the quit question; destroy is never called from the button", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await page.locator("#window-close").click();
  assert.deepEqual((await commands(page)).filter((cmd) => cmd.startsWith("plugin:window|") && cmd !== "plugin:window|is_maximized"), ["plugin:window|close"]);
  await page.locator("#window-minimize").click();
  await page.locator("#window-maximize").click();
  assert.deepEqual((await commands(page)).filter((cmd) => /minimize|toggle_maximize|destroy/.test(cmd)), ["plugin:window|minimize", "plugin:window|toggle_maximize"]);
});

test("titlebar R-6: the topic's name as the list writes it (未記入 untitled, 新しいトピック off the index) and the room roster's count, not counting accounts not started or MCP servers without a seat", { timeout: 60000 }, async (t) => {
  const mcp = { id: "hook", name: "hook", kind: "mcp", command: "", args: [], cwd: null, hue: 120, env: [], avatar: false, server: "github" };
  const page = await app.open(t, { data: stub({ accounts: [...accounts, mcp] }) });
  assert.equal(await page.locator("#room-title-name").textContent(), "設計の相談");
  assert.equal(await page.locator("#room-title-name").textContent(), await page.locator("#history [aria-current], #history .current, #history .topic.shown").first().textContent().then((one) => one.match(/設計の相談/)?.[0] ?? one).catch(() => "設計の相談"));
  assert.equal(await page.locator("#room-title-count").textContent(), "2 人", "マスター and Lin; Lay and the server are not in the room");
  const untitled = await app.open(t, { data: stub({ topics: [{ topic_id: "t", title: "", created_at: new Date().toISOString(), updated_at: new Date().toISOString(), sessions: {} }] }) });
  assert.equal(await untitled.locator("#room-title-name").textContent(), "未記入");
  assert.equal(await untitled.locator("#room-title-name").evaluate((e) => e.classList.contains("unnamed")), true);
  const fresh = await app.open(t, { data: stub({ topics: [] }) });
  assert.equal(await fresh.locator("#room-title-name").textContent(), "新しいトピック");
});

test("titlebar R-7: a press and release on the name opens a field there, sized to its text within the bar; Enter renames, Escape and a press outside cancel, empty changes nothing, and 新しいトピック cannot be renamed", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  const field = page.locator("#room-title input.rename");
  await page.locator("#room-title-name").click();
  assert.equal(await field.inputValue(), "設計の相談");
  assert.equal(await page.evaluate(() => document.activeElement.classList.contains("rename")), true);
  const narrow = await field.evaluate((e) => e.getBoundingClientRect().width);
  await field.fill("設計の相談とその後の段取りについての長い話");
  const wide = await field.evaluate((e) => e.getBoundingClientRect().width);
  assert.ok(wide > narrow, "grows with the text");
  await field.fill("あ".repeat(300));
  assert.ok((await field.evaluate((e) => e.getBoundingClientRect().right)) <= (await box(page, "#room-title")).right + 0.5, "not past the bar's room");
  await field.fill("改名");
  await page.keyboard.press("Enter");
  assert.deepEqual(await called(page, "room_rename_topic"), [{ topicId: "t", title: "改名" }]);
  for (const end of [() => page.keyboard.press("Escape"), () => page.mouse.click(600, 400)]) {
    await page.locator("#room-title-name").click();
    await field.fill("取り消す名前");
    await end();
    assert.equal(await field.count(), 0);
  }
  await page.locator("#room-title-name").click();
  await field.fill("   ");
  await page.keyboard.press("Enter");
  assert.equal((await called(page, "room_rename_topic")).length, 1, "empty changes nothing");
  const fresh = await app.open(t, { data: stub({ topics: [] }) });
  await fresh.locator("#room-title-name").click();
  assert.equal(await fresh.locator("#room-title input.rename").count(), 0);
});

test("titlebar R-8: right-clicking the name offers 名前を変更, opening the same field; the menu looks like the account menu and closes outside, on Escape, a resize and the window's blur", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  const menu = page.locator("#topic-menu");
  await page.locator("#room-title-name").click({ button: "right" });
  assert.deepEqual(await menu.locator('[role="menuitem"]').allTextContents(), ["名前を変更"]);
  for (const property of ["background-color", "border-top-color", "border-top-left-radius", "box-shadow", "font-size", "min-width"]) {
    const account = await page.evaluate((property) => { const m = document.querySelector("#account-menu"); m.hidden = false; const v = getComputedStyle(m).getPropertyValue(property); m.hidden = true; return v; }, property);
    assert.equal(await style(page, "#topic-menu", property), account, property);
  }
  await menu.locator('[role="menuitem"]').click();
  assert.equal(await page.locator("#room-title input.rename").count(), 1);
  await page.keyboard.press("Escape");
  const closes = {
    outside: () => page.mouse.click(600, 400),
    escape: () => page.keyboard.press("Escape"),
    resize: () => page.setViewportSize({ width: 1200, height: 800 }),
    blur: () => page.evaluate(() => window.dispatchEvent(new Event("blur"))),
  };
  for (const [why, act] of Object.entries(closes)) {
    await page.locator("#room-title-name").click({ button: "right" });
    assert.equal(await menu.isVisible(), true, why);
    await act();
    await menu.waitFor({ state: "hidden", timeout: 2000 }).catch(() => {});
    assert.equal(await menu.isVisible(), false, why);
  }
});

// ---------------------------------------------------------------- app-quit

const seat = (account_id, session = true) => ({ account_id, topic_id: "t", session: session ? { pty_id: `pty-${account_id}`, started_at: new Date().toISOString(), command: "claude", cwd: "D:/work", topic_id: "t", resumed_from: null } : null });
const closeRequested = (page) => page.evaluate(() => window.emitEvent("tauri://close-requested", null));

test("app-quit R-2, R-3: with sessions running, closing asks first in a <dialog> of its own, about quitting the app, 取消 focused and Esc as 取消, with no answer that ends the sessions but keeps the app", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { data: stub({ seats: [seat("lin"), seat("lay")] }), init: "window.confirm = () => { window.confirmed = true; return true; };" });
  const asking = closeRequested(page);
  const quit = page.locator("#quit-dialog");
  await page.waitForFunction(() => document.querySelector("#quit-dialog").open);
  assert.equal(await quit.evaluate((e) => e.tagName === "DIALOG" && e.matches(":modal") && e !== document.querySelector("#end-dialog")), true);
  assert.equal(await quit.locator("h2").textContent(), "アプリの終了");
  assert.match(await quit.locator("#quit-dialog-message").textContent(), /Claude Lin、Claude Lay のセッションが走っています。アプリを終了すると/);
  assert.deepEqual(await quit.locator("button").allTextContents(), ["取消", "終了"]);
  assert.equal(await page.evaluate(() => document.activeElement.id), "quit-cancel");
  await page.keyboard.press("Escape");
  await asking;
  assert.equal(await quit.evaluate((e) => e.open), false);
  assert.deepEqual((await commands(page)).filter((cmd) => /kill|destroy/.test(cmd)), [], "Esc is 取消");
  assert.equal(await page.evaluate(() => window.confirmed ?? false), false);
});

test("app-quit R-1, R-4, R-5: 取消 keeps the app and the sessions; 終了 ends every session and closes; nothing running asks nothing, the app's seat ledger and not the screen deciding, a launch in flight counted", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { data: stub({ seats: [seat("lin")] }) });
  let asking = closeRequested(page);
  await page.waitForFunction(() => document.querySelector("#quit-dialog").open);
  await page.evaluate(() => document.querySelector("#quit-dialog").addEventListener("close", () => { window.quitClosed = true; }, { once: true }));
  await page.locator("#quit-cancel").click();
  await asking;
  await page.waitForFunction(() => window.quitClosed);
  assert.deepEqual((await commands(page)).filter((cmd) => /kill|destroy/.test(cmd)), [], "取消: nothing closes or ends");
  asking = closeRequested(page);
  await page.waitForFunction(() => document.querySelector("#quit-dialog").open);
  await page.locator("#quit-commit").click();
  await asking;
  assert.deepEqual((await commands(page)).filter((cmd) => /kill|destroy/.test(cmd)), ["kill_all_ptys", "plugin:window|destroy"]);
  // The screen holds a terminal, the ledger holds nothing: no question.
  const idle = await app.open(t);
  await start(idle, "lay");
  await idle.evaluate(() => { window.stub.seats = []; window.calls.length = 0; });
  await closeRequested(idle);
  assert.equal(await idle.locator("#quit-dialog").evaluate((e) => e.open), false);
  assert.deepEqual((await commands(idle)).filter((cmd) => /seated|kill|destroy/.test(cmd)), ["seated_accounts", "plugin:window|destroy"]);
  // A launch in flight is a seat.
  const flying = await app.open(t, { data: stub({ seats: [seat("lay", false)] }) });
  const question = closeRequested(flying);
  await flying.waitForFunction(() => document.querySelector("#quit-dialog").open);
  assert.match(await flying.locator("#quit-dialog-message").textContent(), /Claude Lay/);
  await flying.locator("#quit-cancel").click();
  await question;
});

test("app-quit R-8: closing is held back by the webview's own close-requested listener, and the webview finishes it with destroy", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  assert.ok(await page.evaluate(() => window.listeners.some((one) => one.event === "tauri://close-requested")), "listened for in the webview");
  await closeRequested(page);
  assert.deepEqual((await commands(page)).filter((cmd) => /destroy|close$/.test(cmd)), ["plugin:window|destroy"]);
});
