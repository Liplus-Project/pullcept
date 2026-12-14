// display-settings, conversation-text-size and terminal-pane (#676): the three
// size axes, the settings dialog, and the terminal pane, in real Edge against
// the app's own screen with Tauri stubbed.
import assert from "node:assert/strict";
import { test } from "node:test";
import { useApp, run, called, style, token, pick, post, stub, accounts, roster } from "./screen-app.mjs";

const app = useApp();
const px = (value) => parseFloat(value);
const fontSize = (page, selector) => style(page, selector, "font-size").then(px);
const width = (page, selector) => page.locator(selector).first().evaluate((e) => e.getBoundingClientRect().width);

/** Launch an account's session in the open topic and wait for its terminal to be followed. */
const start = (page, id) => run(page, "startSession(accounts.find((one) => one.id === arg))", id);
/** The view of an account's terminal in the open topic, read with `code` (`view` in scope). */
const view = (page, id, code) => run(page, `(() => { const view = sessions.getView(seatKey('t', '${id}')); return ${code}; })()`);
/** What a terminal shows, line by line, trailing blanks dropped. */
const screen = (page, id) => view(page, id, "Array.from({ length: view.term.buffer.active.length }, (_, i) => view.term.buffer.active.getLine(i).translateToString(true)).join('\\n').trim()");
/** Output and exit, as the PTY reports them. */
const output = (page, id, text) => page.evaluate(([id, text]) => window.emitEvent(`pty-data-pty-${id}`, text), [id, text]);
const exit = (page, id, code, requested) => page.evaluate(([id, code, requested]) => window.emitEvent(`pty-exit-pty-${id}`, { code, requested }), [id, code, requested]);
const waitWritten = (page, id) => page.waitForFunction((id) => window.appTest.run(`sessions.getView(seatKey('t', '${id}')).term.buffer.active.getLine(0).translateToString(true)`) !== "", id);
const paneOpen = (page) => page.locator("#diagnostics").evaluate((e) => !e.hidden);

// ---------------------------------------------------------------- display-settings

test("display-settings R-1: 設定 opens a dialog in the webview, items on the left and 表示 on the right; a value takes effect when changed, and 閉じる is the only answer", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  const dialog = page.locator("#settings-dialog");
  assert.equal(await dialog.evaluate((e) => e.open), false);
  await page.locator("#open-settings").click();
  assert.equal(await dialog.evaluate((e) => e.open && e.matches(":modal") && e.tagName), "DIALOG");
  const where = await dialog.evaluate((e) => ({ nav: e.querySelector(".settings-nav").getBoundingClientRect().right, body: e.querySelector(".settings-body").getBoundingClientRect().left }));
  assert.ok(where.nav <= where.body + 0.5, JSON.stringify(where));
  assert.deepEqual(await dialog.locator(".settings-nav .settings-item").allTextContents(), ["表示"]);
  assert.equal(await dialog.locator(".settings-body h3").textContent(), "表示");
  assert.deepEqual(await dialog.locator("button").allTextContents(), ["閉じる"]);
  await dialog.locator("#settings-ui-scale").selectOption("1.2");
  assert.equal(await page.evaluate(() => getComputedStyle(document.documentElement).fontSize), "19.2px", "at once, with the dialog still open");
  await page.locator("#settings-close").click();
  assert.equal(await dialog.evaluate((e) => e.open), false);
});

test("display-settings R-2: 表示 holds the conversation, terminal and UI sizes as three axes that do not ride on each other, and the keys' size shows in the picker", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await run(page, "appendMessage(arg)", post("a", "Lin", "words", { hue: 200 }));
  await start(page, "lay");
  assert.deepEqual(await page.locator("#settings-dialog .settings-row label").allTextContents(), ["会話の文字サイズ", "端末の文字サイズ", "端末のカーソル", "UI の大きさ"]);
  const sizes = async () => [await fontSize(page, "#room .message .body"), await view(page, "lay", "view.term.options.fontSize"), px(await page.evaluate(() => getComputedStyle(document.documentElement).fontSize))];
  assert.deepEqual(await sizes(), [16, 13, 16]);
  await pick(page, "#settings-room-font-size", "1.25");
  assert.deepEqual(await sizes(), [20, 13, 16]);
  await pick(page, "#settings-terminal-font-size", "18");
  assert.deepEqual(await sizes(), [20, 18, 16]);
  await pick(page, "#settings-ui-scale", "1.5");
  assert.deepEqual(await sizes(), [20, 18, 24], "the UI's size moves neither of the others");
  // The pickers are the only controls for them on the screen.
  const controls = await page.evaluate(() => [...document.querySelectorAll("select, input[type=range], button")].filter((e) => /font-size|ui-scale|zoom/.test(e.id) || /文字サイズ|拡大|縮小/.test(e.title + (e.getAttribute("aria-label") ?? ""))).map((e) => e.id));
  assert.deepEqual(controls, ["settings-room-font-size", "settings-terminal-font-size", "settings-ui-scale"]);
  await page.keyboard.press("Control+-");
  assert.equal(await page.locator("#settings-room-font-size").inputValue(), "1.1");
});

test("display-settings R-3: the UI's size moves the panels, topic list, title bar, composer controls, @ list, status line, terminal header and dialogs, but not the conversation, the composer's text or the terminal, and not by the webview's zoom", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { data: stub({ roster: [...roster, { id: "lay", name: "Lay", account: "lay", own: false, hue: 30 }] }) });
  await run(page, "appendMessage(arg)", post("a", "Lin", "words", { hue: 200 }));
  await start(page, "lay");
  await page.locator("#toggle-diagnostics").click();
  await page.locator("#input .ProseMirror").click();
  await page.keyboard.type("@");
  const ui = ["#participants .member .who", "#history", "#titlebar", "#composer-keys", "#mention-list li", "#status", "#terminal-head", "#settings-dialog", "#end-dialog", "#account-dialog"];
  const own = ["#room .message .body", "#room .message .speaker", "#room .message .ts", "#input"];
  const read = () => Promise.all([...ui, ...own].map((one) => fontSize(page, one)));
  const before = await read();
  const terminal = await view(page, "lay", "view.term.options.fontSize");
  await pick(page, "#settings-ui-scale", "1.5");
  const after = await read();
  ui.forEach((one, i) => assert.ok(Math.abs(after[i] / before[i] - 1.5) < 0.01, `${one}: ${before[i]} -> ${after[i]}`));
  own.forEach((one, i) => assert.equal(after[ui.length + i], before[ui.length + i], one));
  assert.equal(await view(page, "lay", "view.term.options.fontSize"), terminal);
  assert.equal(await page.evaluate(() => [document.documentElement.style.zoom, document.body.style.zoom].join("")), "");
  assert.deepEqual((await page.evaluate(() => window.calls.map((one) => one.cmd))).filter((cmd) => /zoom/i.test(cmd)), []);
});

test("display-settings R-4: the UI's size is one of 80% to 150% in tenths, 100% (16px) by default", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  const options = await page.locator("#settings-ui-scale option").evaluateAll((all) => all.map((o) => [o.value, o.textContent]));
  assert.deepEqual(options, [["0.8", "80%"], ["0.9", "90%"], ["1", "100%"], ["1.1", "110%"], ["1.2", "120%"], ["1.3", "130%"], ["1.4", "140%"], ["1.5", "150%"]]);
  assert.equal(await page.locator("#settings-ui-scale").inputValue(), "1");
  assert.equal(await page.evaluate(() => getComputedStyle(document.documentElement).fontSize), "16px");
});

test("display-settings R-5: the UI's size is kept under pullcept.ui-scale, and a value off the ladder is read as the default", { timeout: 60000 }, async (t) => {
  const kept = await app.open(t, { storage: { "pullcept.ui-scale": "1.3" } });
  assert.equal(await kept.locator("#settings-ui-scale").inputValue(), "1.3");
  assert.equal(await kept.evaluate(() => getComputedStyle(document.documentElement).fontSize), "20.8px");
  await pick(kept, "#settings-ui-scale", "0.9");
  assert.equal(await kept.evaluate(() => localStorage.getItem("pullcept.ui-scale")), "0.9");
  const off = await app.open(t, { storage: { "pullcept.ui-scale": "1.25" } });
  assert.equal(await off.locator("#settings-ui-scale").inputValue(), "1");
  assert.equal(await off.evaluate(() => getComputedStyle(document.documentElement).fontSize), "16px");
});

test("display-settings R-6: when the UI's size changes the terminal's frame, the columns and rows are fitted again and the shown session is told", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await start(page, "lay");
  await page.locator("#toggle-diagnostics").click();
  await page.waitForFunction(() => window.calls.some((one) => one.cmd === "resize_pty"));
  const before = await view(page, "lay", "[view.term.cols, view.term.rows]");
  await pick(page, "#settings-ui-scale", "1.5");
  await page.waitForFunction((rows) => window.calls.some((one) => one.cmd === "resize_pty" && one.args.rows !== rows), before[1]);
  const told = (await called(page, "resize_pty")).at(-1);
  const after = await view(page, "lay", "[view.term.cols, view.term.rows]");
  assert.ok(after[1] < before[1], "the larger header leaves fewer rows");
  assert.deepEqual(told, { id: "pty-lay", cols: after[0], rows: after[1] });
});

// ---------------------------------------------------------------- conversation-text-size

test("conversation-text-size R-1: the room's lines, their name, time and circle, their measure and the column, and the composer's text follow it; the composer's controls, @ list, panel names, diagnostics and terminal do not, the panel's circles do", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { data: stub({ roster: [...roster, { id: "lay", name: "Lay", account: "lay", own: false, hue: 30 }] }) });
  await run(page, "appendMessage(arg)", post("a", "Lin", "words", { hue: 200 }));
  await start(page, "lay");
  await page.locator("#toggle-diagnostics").click();
  await page.locator("#input .ProseMirror").click();
  await page.keyboard.type("@");
  const follow = {
    body: () => fontSize(page, "#room .message .body"),
    name: () => fontSize(page, "#room .message .speaker"),
    time: () => fontSize(page, "#room .message .ts"),
    circle: () => width(page, "#room .message .avatar"),
    measure: () => style(page, "#room .message", "max-width").then(px),
    column: () => style(page, "#composer-box", "max-width").then(px),
    input: () => fontSize(page, "#input"),
    panelCircle: () => width(page, "#participants .member .avatar"),
  };
  const stay = {
    keys: () => fontSize(page, "#composer-keys"),
    list: () => fontSize(page, "#mention-list li"),
    panelName: () => fontSize(page, "#participants .member .who"),
    diagnostics: () => fontSize(page, "#diagnostics"),
    terminal: () => view(page, "lay", "view.term.options.fontSize"),
  };
  const read = async (set) => Object.fromEntries(await Promise.all(Object.entries(set).map(async ([k, f]) => [k, await f()])));
  const [a, b] = [await read(follow), await read(stay)];
  await pick(page, "#settings-room-font-size", "1.25");
  const [c, d] = [await read(follow), await read(stay)];
  for (const k of Object.keys(follow)) assert.ok(Math.abs(c[k] / a[k] - 1.25) < 0.02, `${k}: ${a[k]} -> ${c[k]}`);
  assert.deepEqual(d, b);
});

test("conversation-text-size R-2: --room-font-size sits on #room, #input, #participants and #composer-box themselves, not on a shared ancestor; the composer's box reads only its width from it", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await pick(page, "#settings-room-font-size", "1.4");
  const inline = await page.evaluate(() => ["#room", "#input", "#participants", "#composer-box"].map((s) => document.querySelector(s).style.getPropertyValue("--room-font-size")));
  assert.deepEqual(inline, Array(4).fill("calc(1.4rem / var(--ui-scale))"));
  const ancestors = await page.evaluate(() => {
    const out = [];
    for (let e = document.querySelector("#room").parentElement; e; e = e.parentElement) out.push(e.style.getPropertyValue("--room-font-size"));
    return out.join("");
  });
  assert.equal(ancestors, "");
  assert.equal(await fontSize(page, "#composer-box"), 16, "the box's own type is not the conversation's");
  assert.ok(Math.abs(px(await style(page, "#composer-box", "max-width")) - 1.4 * 16 * 46) < 0.01, "only its width is");
});

test("conversation-text-size R-3: the conversation's type does not move with the UI's size", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await run(page, "appendMessage(arg)", post("a", "Lin", "words", { hue: 200 }));
  for (const scale of ["0.8", "1.5"]) {
    await pick(page, "#settings-ui-scale", scale);
    assert.equal(await fontSize(page, "#room .message .body"), 16, scale);
    assert.equal(await fontSize(page, "#input"), 16, scale);
  }
});

test("conversation-text-size R-4: the sizes are 0.7 to 1.6rem on a ladder whose ends are the bounds, 1rem (16px) by default, shown as a percentage of it", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  const options = await page.locator("#settings-room-font-size option").evaluateAll((all) => all.map((o) => [o.value, o.textContent]));
  assert.deepEqual(options, [["0.7", "70%"], ["0.75", "75%"], ["0.8", "80%"], ["0.85", "85%"], ["0.9", "90%"], ["1", "100%"], ["1.1", "110%"], ["1.25", "125%"], ["1.4", "140%"], ["1.6", "160%"]]);
  assert.equal(await page.locator("#settings-room-font-size").inputValue(), "1");
  assert.equal(await fontSize(page, "#input"), 16);
  for (let i = 0; i < 12; i++) await page.keyboard.press("Control+=");
  assert.equal(await page.locator("#settings-room-font-size").inputValue(), "1.6");
  for (let i = 0; i < 12; i++) await page.keyboard.press("Control+-");
  assert.equal(await page.locator("#settings-room-font-size").inputValue(), "0.7");
});

test("conversation-text-size R-5: kept under pullcept.room-font-size, an off-ladder value is the default, and every speaker's lines are drawn at the one size", { timeout: 60000 }, async (t) => {
  const kept = await app.open(t, { storage: { "pullcept.room-font-size": "1.4" } });
  await run(kept, "appendMessage(arg[0]); appendMessage(arg[1]); appendMessage(arg[2])", [post("a", "Lin", "a", { hue: 200 }), post("b", "Lay", "b", { hue: 30 }), post("c", "マスター", "c", { own: true })]);
  assert.deepEqual(await kept.locator("#room .message .body").evaluateAll((all) => all.map((e) => getComputedStyle(e).fontSize)), ["22.4px", "22.4px", "22.4px"]);
  await kept.keyboard.press("Control+=");
  assert.equal(await kept.evaluate(() => localStorage.getItem("pullcept.room-font-size")), "1.6");
  const off = await app.open(t, { storage: { "pullcept.room-font-size": "1.3" } });
  assert.equal(await off.locator("#settings-room-font-size").inputValue(), "1");
  assert.equal(await fontSize(off, "#input"), 16);
});

test("conversation-text-size R-6: Ctrl with = (or +), - (or _) and 0 steps up, down and back, instead of the webview's zoom, and the picker shows the result", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await page.evaluate(() => { window.zoomed = []; window.addEventListener("keydown", (e) => { if (e.key !== "Control" && e.key !== "Shift") window.zoomed.push(e.defaultPrevented); }); });
  const value = () => page.locator("#settings-room-font-size").inputValue();
  await page.keyboard.press("Control+=");
  assert.equal(await value(), "1.1");
  await page.keyboard.press("Control+Shift+=");
  assert.equal(await value(), "1.25", "+ steps up as = does");
  await page.keyboard.press("Control+-");
  assert.equal(await value(), "1.1");
  await page.keyboard.press("Control+0");
  assert.equal(await value(), "1");
  await page.keyboard.press("Control+-");
  assert.equal(await value(), "0.9");
  assert.equal(await fontSize(page, "#input"), 14.4);
  assert.deepEqual(await page.evaluate(() => window.zoomed), [true, true, true, true, true], "the webview's own zoom is stopped");
});

// ---------------------------------------------------------------- terminal-pane

test("terminal-pane R-1: the terminal is xterm in its own pane, apart from the room and the panel, and its output never reaches the room", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await start(page, "lay");
  const where = await page.evaluate(() => ({
    pane: !!document.querySelector("#diagnostics .xterm"),
    room: !!document.querySelector("#room .xterm, #room-frame .xterm, #participants .xterm"),
    apart: !document.querySelector("#diagnostics").closest("#room, #room-frame, #participants") && !document.querySelector("#room").closest("#diagnostics"),
  }));
  assert.deepEqual(where, { pane: true, room: false, apart: true });
  const lines = await page.locator("#room > *").count();
  await output(page, "lay", "\x1b[2J\x1b[H╭ Claude Code ╮\r\n> hello room?\r\n");
  await waitWritten(page, "lay");
  assert.match(await screen(page, "lay"), /Claude Code/);
  assert.equal(await page.locator("#room > *").count(), lines);
  assert.deepEqual(await called(page, "room_post"), []);
});

test("terminal-pane R-2: folded by default; 端末 opens and ✕ folds without ending anything; a launch or a refused launch leaves it as it was", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  const toggle = page.locator("#toggle-diagnostics");
  assert.equal(await paneOpen(page), false);
  assert.equal(await toggle.getAttribute("aria-expanded"), "false");
  await start(page, "lay");
  assert.equal(await paneOpen(page), false, "▶ does not open it");
  await output(page, "lay", "kept\r\n");
  await waitWritten(page, "lay");
  await toggle.click();
  assert.equal(await paneOpen(page), true);
  assert.equal(await toggle.getAttribute("aria-expanded"), "true");
  assert.equal(await page.evaluate(() => sessionStorage.getItem("pullcept.diagnostics-open")), "1");
  await page.locator("#diagnostics-close").click();
  assert.equal(await paneOpen(page), false);
  assert.equal(await toggle.getAttribute("aria-expanded"), "false");
  assert.equal(await page.evaluate(() => sessionStorage.getItem("pullcept.diagnostics-open")), "0");
  assert.deepEqual(await called(page, "kill_pty"), [], "nothing ended");
  assert.match(await screen(page, "lay"), /kept/, "the terminal and its scrollback stay");
  await toggle.click();
  assert.equal(await page.locator("#terminal .term").count(), 1);
  // A refused launch opens nothing, folded or open.
  await page.locator("#diagnostics-close").click();
  await page.evaluate(() => { window.handlers.start_session = () => { throw "refused"; }; });
  await start(page, "lin");
  assert.equal(await paneOpen(page), false);
});

test("terminal-pane R-2: an exit nobody asked for opens the pane when that terminal is shown, a launch that dies at once included", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await start(page, "lay");
  await exit(page, "lay", 1, false);
  assert.equal(await paneOpen(page), true);
  await page.locator("#diagnostics-close").click();
  // Lin is shown now; Lay's terminal is not, and its exit opens nothing.
  await page.evaluate(() => { window.handlers.start_session = ({ account }) => ({ pty_id: `pty-${account.id}-2`, started_at: new Date().toISOString(), resumed_from: null, dropped_resume: null, mcp_config: "mcp.json" }); });
  await start(page, "lay");
  await start(page, "lin");
  await page.evaluate(() => window.emitEvent("pty-exit-pty-lay-2", { code: 2, requested: false }));
  assert.equal(await paneOpen(page), false);
});

test("terminal-pane R-2: reconnected to the seats after a reload, the pane opens only if it was open before the reload", { timeout: 60000 }, async (t) => {
  const seats = [{ account_id: "lay", topic_id: "t", session: { pty_id: "pty-lay", started_at: new Date().toISOString(), command: "claude", cwd: "D:/work", topic_id: "t", resumed_from: null } }];
  for (const [was, expected] of [["1", true], ["0", false]]) {
    const page = await app.open(t, { data: stub({ seats }), init: `sessionStorage.setItem("pullcept.diagnostics-open", "${was}")` });
    await page.waitForFunction(() => document.querySelector("#terminal .term"));
    assert.equal(await paneOpen(page), expected, `was ${was}`);
  }
});

test("terminal-pane R-3: a launch while folded is fitted to the pane in one unseen unfold, and a window resized since is measured again when the pane opens", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { viewport: { width: 1280, height: 900 } });
  await page.evaluate(() => {
    window.flips = [];
    new MutationObserver((records) => window.flips.push(...records.map((r) => r.oldValue !== null))).observe(document.querySelector("#diagnostics"), { attributes: true, attributeOldValue: true, attributeFilter: ["hidden"] });
  });
  await start(page, "lay");
  const [launch] = await called(page, "start_session");
  assert.deepEqual(await page.evaluate(() => window.flips), [true, false], "unfolded once from folded, then folded again");
  assert.equal(await paneOpen(page), false);
  assert.ok(launch.cols !== 80 || launch.rows !== 24, `measured, not xterm's default: ${launch.cols}x${launch.rows}`);
  await page.locator("#toggle-diagnostics").click();
  await page.waitForFunction(() => window.calls.some((one) => one.cmd === "resize_pty"));
  assert.deepEqual((await called(page, "resize_pty")).at(-1), { id: "pty-lay", cols: launch.cols, rows: launch.rows }, "the size it started at was the pane's");
  await page.locator("#diagnostics-close").click();
  await page.setViewportSize({ width: 900, height: 700 });
  await page.locator("#toggle-diagnostics").click();
  await page.waitForFunction((cols) => window.calls.some((one) => one.cmd === "resize_pty" && one.args.cols !== cols), launch.cols);
  const told = (await called(page, "resize_pty")).at(-1);
  assert.ok(told.cols < launch.cols && told.rows < launch.rows, JSON.stringify(told));
});

test("terminal-pane R-6: a pane with 8px corners, a header of 端末, the tabs and ✕ on the window's --bg, 0.15rem around the terminal, and no viewport strip", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await start(page, "lay");
  await page.locator("#toggle-diagnostics").click();
  assert.equal(await style(page, "#diagnostics", "border-top-left-radius"), "8px");
  assert.equal(await style(page, "#diagnostics", "overflow"), "hidden");
  assert.equal(await style(page, "#diagnostics", "background-color"), await token(page, "--bg"));
  assert.equal(await page.locator("#diagnostics > :first-child").getAttribute("id"), "terminal-head");
  const head = await page.locator("#terminal-head").evaluate((e) => [...e.children].map((one) => one.id || one.className));
  assert.deepEqual(head, ["pane-title", "terminal-tabs", "diagnostics-close"].map((one, i) => (i === 0 ? head[0] : one)));
  assert.equal(await page.locator("#terminal-head > :first-child").textContent(), "端末");
  assert.equal(await page.locator("#terminal-head > :last-child").getAttribute("id"), "diagnostics-close");
  assert.equal(await style(page, "#terminal-head", "background-color"), "rgba(0, 0, 0, 0)");
  assert.equal(await style(page, "#terminal", "padding-top"), `${0.15 * 16}px`);
  assert.equal(await style(page, "#terminal .xterm-viewport", "display"), "none");
  const fill = await page.locator("#terminal").evaluate((e) => { const t = e.getBoundingClientRect(), x = e.querySelector(".xterm").getBoundingClientRect(); return t.bottom - x.bottom; });
  assert.ok(fill <= 0.15 * 16 + 0.5, `nothing drawn under the terminal: ${fill}`);
});

test("terminal-pane R-7: where WebGL cannot start the terminal is drawn by the DOM renderer and is not blank", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { init: "const original = HTMLCanvasElement.prototype.getContext; HTMLCanvasElement.prototype.getContext = function (kind, ...rest) { return /webgl/.test(kind) ? null : original.call(this, kind, ...rest); };" });
  await start(page, "lay");
  await page.locator("#toggle-diagnostics").click();
  await output(page, "lay", "drawn by the DOM\r\n");
  await page.waitForFunction(() => document.querySelector("#terminal .xterm-rows")?.textContent.includes("drawn by the DOM"));
});

test("terminal-pane R-7: every terminal is opened on WebGL, and a lost context falls back to the DOM renderer without going blank", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await start(page, "lay");
  await start(page, "lin");
  await page.locator("#toggle-diagnostics").click();
  const webgl = await page.evaluate(() => [...document.querySelectorAll("#terminal .term")].map((term) => [...term.querySelectorAll("canvas")].some((c) => !!c.getContext("webgl2"))));
  if (!webgl.some(Boolean)) return t.skip("this browser has no WebGL; the test above covers the fallback");
  assert.deepEqual(webgl, [true, true], "both terminals, by the one function");
  await output(page, "lin", "still here\r\n");
  await page.evaluate(() => { for (const c of document.querySelectorAll("#terminal .term:not([hidden]) canvas")) c.getContext("webgl2")?.getExtension("WEBGL_lose_context")?.loseContext(); });
  await page.waitForFunction(() => document.querySelector("#terminal .term:not([hidden]) .xterm-rows")?.textContent.includes("still here"));
});

test("terminal-pane R-8: the terminal is drawn in --fg on --bg with a --fg cursor over --bg, and a cursor shape picked reaches every open terminal at once without changing its size", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await start(page, "lay");
  await start(page, "lin");
  const vars = await page.evaluate(() => { const s = getComputedStyle(document.documentElement); return { bg: s.getPropertyValue("--bg").trim(), fg: s.getPropertyValue("--fg").trim() }; });
  for (const id of ["lay", "lin"]) {
    assert.deepEqual(await view(page, id, "view.term.options.theme"), { background: vars.bg, foreground: vars.fg, cursor: vars.fg, cursorAccent: vars.bg }, id);
    assert.equal(await view(page, id, "view.term.options.cursorStyle"), "block");
  }
  assert.deepEqual(await page.locator("#settings-terminal-cursor-style option").evaluateAll((all) => all.map((o) => [o.value, o.textContent])), [["block", "四角"], ["bar", "縦線"], ["underline", "下線"]]);
  const sizes = await Promise.all(["lay", "lin"].map((id) => view(page, id, "[view.term.cols, view.term.rows]")));
  await pick(page, "#settings-terminal-cursor-style", "bar");
  for (const id of ["lay", "lin"]) assert.equal(await view(page, id, "view.term.options.cursorStyle"), "bar", id);
  assert.deepEqual(await Promise.all(["lay", "lin"].map((id) => view(page, id, "[view.term.cols, view.term.rows]"))), sizes);
  assert.equal(await page.evaluate(() => localStorage.getItem("pullcept.terminal-cursor-style")), "bar");
});

test("terminal-pane R-10: keys, a paste and a resize go to the shown terminal's session only, and nothing answers a trust prompt for the person", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { init: "window.handlers['plugin:clipboard-manager|read_text'] = () => 'pasted';" });
  await start(page, "lin");
  await start(page, "lay");
  await page.locator("#toggle-diagnostics").click();
  await output(page, "lay", "Do you trust the files in this folder?\r\n❯ 1. Yes, proceed\r\n  2. No, exit\r\n");
  await page.waitForTimeout(500);
  assert.deepEqual(await called(page, "write_pty"), [], "no answer of the app's own");
  await page.evaluate(() => { window.calls.length = 0; });
  await page.locator("#terminal .term:not([hidden]) .xterm").click();
  await page.keyboard.type("y");
  await page.keyboard.press("Control+v");
  await page.waitForFunction(() => window.calls.filter((one) => one.cmd === "write_pty").length >= 2);
  assert.deepEqual(await called(page, "write_pty"), [{ id: "pty-lay", data: "y" }, { id: "pty-lay", data: "pasted" }]);
  await page.setViewportSize({ width: 1000, height: 700 });
  await page.waitForFunction(() => window.calls.some((one) => one.cmd === "resize_pty"));
  await page.waitForTimeout(200);
  assert.deepEqual([...new Set((await called(page, "resize_pty")).map((one) => one.id))], ["pty-lay"]);
});

test("terminal-pane R-11: ending a session from the row or the menu asks in the webview's own dialog, 取消 focused and Esc cancelling, and nothing ends before 終了; deleting an account asks the same way", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { init: "window.confirm = () => { window.confirmed = true; return true; };" });
  await start(page, "lay");
  const dialog = page.locator("#end-dialog");
  await page.locator('#roster button.stop[aria-label="Claude Lay のセッションを終了する"]').click();
  assert.equal(await dialog.evaluate((e) => e.open && e.matches(":modal")), true);
  assert.deepEqual(await dialog.locator("button").allTextContents(), ["取消", "終了"]);
  assert.equal(await page.evaluate(() => document.activeElement.id), "end-cancel");
  assert.deepEqual(await called(page, "kill_pty"), [], "nothing ends while it asks");
  await page.keyboard.press("Escape");
  assert.equal(await dialog.evaluate((e) => e.open), false);
  assert.deepEqual(await called(page, "kill_pty"), [], "Esc is 取消");
  // From the menu, answered.
  await page.locator("#roster .member", { hasText: "Lay" }).locator("button.more").click();
  await page.getByRole("menuitem", { name: "終了" }).click();
  assert.equal(await dialog.evaluate((e) => e.open), true);
  await page.locator("#end-commit").click();
  await page.waitForFunction(() => window.calls.some((one) => one.cmd === "kill_pty"));
  assert.deepEqual(await called(page, "kill_pty"), [{ id: "pty-lay" }]);
  // Deleting an account.
  await run(page, "openAccountDialog(accounts.find((one) => one.id === 'lin'))");
  await page.locator("#dialog-delete").click();
  const ask = page.locator("#account-delete-dialog");
  assert.equal(await ask.evaluate((e) => e.open && e.matches(":modal")), true);
  assert.deepEqual(await ask.locator("button").allTextContents(), ["取消", "削除"]);
  assert.equal(await page.evaluate(() => document.activeElement.id), "account-delete-cancel");
  await page.keyboard.press("Escape");
  assert.equal(await ask.evaluate((e) => e.open), false);
  assert.equal(await run(page, "accounts.some((one) => one.id === 'lin')"), true);
  assert.equal(await page.evaluate(() => window.confirmed ?? false), false, "window.confirm is never asked");
});

test("terminal-pane R-12: an ended terminal's tab carries ✕ and keeps its output until pressed; a running one has none; a relaunch replaces the old terminal and a failed launch leaves none", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await start(page, "lay");
  await page.locator("#toggle-diagnostics").click();
  const tab = page.locator("#terminal-tabs .tab", { hasText: "Claude Lay" });
  assert.equal(await tab.locator(".close").count(), 0, "running: no ✕");
  await output(page, "lay", "last words\r\n");
  await waitWritten(page, "lay");
  await exit(page, "lay", 0, false);
  await page.waitForFunction(() => document.querySelector("#terminal-tabs .tab.ended .close"));
  assert.equal(await tab.locator(".close").getAttribute("aria-label"), "Claude Lay の端末を閉じる");
  assert.match(await screen(page, "lay"), /last words/);
  await tab.locator(".close").click();
  assert.equal(await page.locator("#terminal-tabs .tab").count(), 0);
  assert.equal(await page.locator("#terminal .term").count(), 0);
  // Relaunched: one terminal, the new one.
  await start(page, "lay");
  await output(page, "lay", "first run\r\n");
  await waitWritten(page, "lay");
  await exit(page, "lay", 0, true);
  await page.evaluate(() => { window.handlers.start_session = ({ account }) => ({ pty_id: `pty-${account.id}-2`, started_at: new Date().toISOString(), resumed_from: null, dropped_resume: null, mcp_config: "mcp.json" }); });
  await start(page, "lay");
  assert.equal(await page.locator("#terminal .term").count(), 1);
  assert.equal(await page.locator("#terminal-tabs .tab").count(), 1);
  // Read once the new run has printed: a screen still blank would pass whatever it held.
  await output(page, "lay-2", "second run\r\n");
  await waitWritten(page, "lay");
  const relaunched = await screen(page, "lay");
  assert.match(relaunched, /second run/);
  assert.doesNotMatch(relaunched, /first run/);
  // A launch that fails leaves no terminal behind.
  await page.evaluate(() => { window.handlers.start_session = () => { throw "no such command"; }; });
  await start(page, "lin");
  assert.equal(await page.locator("#terminal .term").count(), 1);
  assert.deepEqual(await page.locator("#terminal-tabs .tab .name").allTextContents(), ["Claude Lay"]);
});

test("terminal-pane R-13: an exit the app asked for says only that it ended, opens nothing and shows 終了; one nobody asked for is an error with the code that opens the shown terminal", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await start(page, "lay");
  await exit(page, "lay", 0, true);
  assert.equal(await page.locator("#status").textContent(), "Claude Lay を終了しました。");
  assert.equal(await page.locator("#status").getAttribute("data-kind"), "info");
  assert.equal(await paneOpen(page), false);
  assert.equal(await page.locator("#terminal-tabs .tab .name").getAttribute("title"), "Claude Lay の端末（終了）");
  assert.equal(await page.locator("#session-state").textContent(), "Claude Lay 終了");
  await page.locator("#terminal-tabs .tab .close").dispatchEvent("click");
  await start(page, "lay");
  await exit(page, "lay", 3, false);
  assert.equal(await page.locator("#status").textContent(), "Claude Lay が終了しました（終了コード 3）。端末を確認してください。");
  assert.equal(await page.locator("#status").getAttribute("data-kind"), "error");
  assert.equal(await paneOpen(page), true);
  assert.equal(await page.locator("#terminal-tabs .tab .name").getAttribute("title"), "Claude Lay の端末（終了コード 3）");
});
