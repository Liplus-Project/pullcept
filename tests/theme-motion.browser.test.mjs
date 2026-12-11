// screen-theme and motion (#676): the screen's colours and its movement, in
// real Edge against the app's own screen with Tauri stubbed.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { useApp, run, style, token, pick, post, stub, accounts, roster } from "./screen-app.mjs";

const app = useApp();
const raw = (page, name) => page.evaluate((name) => getComputedStyle(document.documentElement).getPropertyValue(name).trim(), name);
const bg = (page, selector) => style(page, selector, "background-color");
const start = (page, id) => run(page, "startSession(accounts.find((one) => one.id === arg))", id);
const inRoom = (page, ...ids) => page.evaluate((ids) => window.emitEvent("room-participants", { topic_id: "t", participants: [{ id: "me", name: "マスター", account: "human", own: true, hue: null }, ...ids.map((id) => ({ id, name: id === "lin" ? "Lin" : "Lay", full_name: id === "lin" ? "Claude Lin" : "Claude Lay", account: id, own: false, hue: id === "lin" ? 200 : 30 }))] }), ids);
const activity = (page, id, word, line, waiting = false) => page.evaluate(([id, word, line, waiting]) => window.emitEvent("seat-activity", { topic_id: "t", account_id: id, pty_id: `pty-${id}`, connected: true, thread_status: "active", word, line, waiting }), [id, word, line, waiting]);
/** The colour a CSS colour expression computes to, as the page draws it. */
const colour = (page, css) => page.evaluate((css) => { const p = document.createElement("div"); p.style.backgroundColor = css; document.body.append(p); const c = getComputedStyle(p).backgroundColor; p.remove(); return c; }, css);
/** Every style sheet under src/styles, comments taken out. */
const sheets = () => readdirSync("src/styles").filter((f) => f.endsWith(".css")).map((f) => [f, readFileSync(`src/styles/${f}`, "utf8").replace(/\/\*[\s\S]*?\*\//g, "")]);

// ---------------------------------------------------------------- screen-theme

test("screen-theme R-1: --bg is the window's ground, --surface the topics list and the settings' item column, --tint the chips, the dialog's log and notes and the picked @ candidate, and the accounts panel is on --participants-ground", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  assert.equal(await bg(page, "body"), await token(page, "--bg"));
  assert.equal(await bg(page, "#history"), await token(page, "--surface"));
  assert.equal(await bg(page, "#settings-dialog .settings-nav"), await token(page, "--surface"));
  assert.equal(await bg(page, "#participants"), await token(page, "--participants-ground"));
  await run(page, "attachPaths(arg)", ["D:\\a.txt"]);
  assert.equal(await bg(page, "#attachments li"), await token(page, "--tint"));
  await page.locator("#input .ProseMirror").click();
  await page.keyboard.type("@");
  assert.equal(await bg(page, '#mention-list li[aria-selected="true"]'), await token(page, "--tint"));
  for (const selector of ["#account-dialog .log", "#account-dialog .notice"]) {
    assert.equal(await page.locator(selector).first().evaluate((e) => getComputedStyle(e).backgroundColor), await token(page, "--tint"), selector);
  }
});

test("screen-theme R-2: the buttons on the screen are line drawings with no frame or fill until the pointer brings --hover", { timeout: 60000 }, async (t) => {
  const at = new Date().toISOString();
  const page = await app.open(t, { data: stub({ topics: [{ topic_id: "t", title: "設計の相談", created_at: at, updated_at: at, sessions: {} }, { topic_id: "u", title: "別の話", created_at: at, updated_at: at, sessions: {} }] }) });
  await start(page, "lay");
  await page.locator("#toggle-diagnostics").click();
  const selectors = ["#titlebar #toggle-history", "#titlebar #open-settings", "#history .panel-head button", "#history .topic:not(.current) .pick", "#participants .panel-head button", "#roster .member .more", "#roster .member .stop", "#session-id-copy", "#terminal-head #diagnostics-close"];
  const hover = await token(page, "--hover");
  for (const selector of selectors) {
    const button = page.locator(selector).first();
    await page.mouse.move(0, 899);
    assert.deepEqual(await button.evaluate((e) => [getComputedStyle(e).borderTopStyle === "none" || getComputedStyle(e).borderTopWidth === "0px", getComputedStyle(e).backgroundColor]), [true, "rgba(0, 0, 0, 0)"], selector);
    if (!(await button.isVisible())) continue;
    await button.hover();
    assert.equal(await button.evaluate((e) => getComputedStyle(e).backgroundColor), hover, `${selector} under the pointer`);
  }
  await page.locator("#roster .member .more").first().click();
  const item = page.locator('#account-menu [role="menuitem"]').nth(1);
  assert.equal(await item.evaluate((e) => getComputedStyle(e).backgroundColor), "rgba(0, 0, 0, 0)");
});

test("screen-theme R-3: a button with no words says what it does on title and aria-label, a keyed one with its key in brackets", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  const unnamed = await page.evaluate(() => [...document.querySelectorAll("#titlebar button, #composer button, #history .panel-head button, #participants .panel-head button, #terminal-head button, #scroll-latest")].filter((b) => !b.textContent.trim() && (!b.title || !b.getAttribute("aria-label"))).map((b) => b.id || b.className));
  assert.deepEqual(unnamed, []);
  assert.equal(await page.locator("#toggle-history").getAttribute("title"), "トピックの開閉（Ctrl+B）");
  assert.equal(await page.locator("#send").getAttribute("title"), "送信（Enter）");
});

test("screen-theme R-4: 設定 is a gear, 添付 a slanted clip, 送信 a paper plane and 最新の発言へ a chevron down, Tabler's outlines on the 16 grid, credited in NOTICE.txt", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  const icons = await page.evaluate(() => Object.fromEntries(["#open-settings", "#attach", "#send", "#scroll-latest"].map((s) => { const svg = document.querySelector(`${s} svg`); return [s, { viewBox: svg.getAttribute("viewBox"), icon: document.querySelector(s).dataset.icon ?? svg.dataset.icon ?? null, d: [...svg.querySelectorAll("path")].map((p) => p.getAttribute("d")).join(" ") }]; })));
  for (const [selector, one] of Object.entries(icons)) assert.equal(one.viewBox, "0 0 16 16", selector);
  // Each button draws the shapes ICONS holds under its name in base.ts.
  const base = readFileSync("src/screen/base.ts", "utf8");
  const drawing = (name) => { const from = base.indexOf(`\n  ${name}: [`); const rest = base.slice(from + 1); const end = rest.slice(1).search(/\n  (\/\/|"?[a-z-]+"?: \[)/); return rest.slice(0, end + 1).replace(/" \+\s*"/g, ""); };
  for (const [name, selector] of [["settings", "#open-settings"], ["attach", "#attach"], ["send", "#send"], ['"chevron-down"', "#scroll-latest"]]) {
    const paths = [...drawing(name).matchAll(/\bd:\s*"([^"]+)"/g)].map((m) => m[1]);
    assert.ok(paths.length, `${name} is drawn in base.ts`);
    assert.equal(icons[selector].d, paths.join(" "), `${selector} draws ${name}`);
  }
  const notice = readFileSync("NOTICE.txt", "utf8");
  assert.match(notice, /Tabler Icons/);
  assert.match(notice, /MIT/);
});

test("screen-theme R-5: 送信 alone is filled, --send-ground #1e9be8 with a white --send-ink in light and dark alike, 15% toward black under the pointer, never --accent", { timeout: 60000 }, async (t) => {
  for (const colorScheme of ["light", "dark"]) {
    const page = await app.open(t, { colorScheme });
    const send = page.locator("#send");
    assert.equal(await send.evaluate((e) => getComputedStyle(e).backgroundColor), "rgb(30, 155, 232)", colorScheme);
    assert.equal(await send.evaluate((e) => getComputedStyle(e).color), "rgb(255, 255, 255)");
    assert.notEqual(await send.evaluate((e) => getComputedStyle(e).backgroundColor), await token(page, "--accent"));
    await send.hover();
    assert.equal(await send.evaluate((e) => getComputedStyle(e).backgroundColor), await colour(page, "color-mix(in oklch, #1e9be8 85%, #000000)"));
    const filled = await page.evaluate(() => [...document.querySelectorAll("#composer button")].filter((b) => getComputedStyle(b).backgroundColor !== "rgba(0, 0, 0, 0)").map((b) => b.id));
    assert.deepEqual(filled, ["send"], "the only filled one in the composer");
  }
});

test("screen-theme R-6: --hover is translucent black in light and white in dark, lifting any ground by the same", { timeout: 60000 }, async (t) => {
  const light = await app.open(t, { colorScheme: "light" });
  assert.equal(await token(light, "--hover"), "rgba(0, 0, 0, 0.04)");
  const dark = await app.open(t, { colorScheme: "dark" });
  assert.match(await token(dark, "--hover"), /^rgba\(255, 255, 255, 0\.\d+\)$/);
});

test("screen-theme R-7: the picked terminal tab, account row, topic row (and 新規 off the index) and the open settings item are --selected, a step darker than --hover", { timeout: 60000 }, async (t) => {
  for (const colorScheme of ["light", "dark"]) {
    const page = await app.open(t, { colorScheme });
    const selected = await token(page, "--selected");
    await start(page, "lay");
    await page.locator("#toggle-diagnostics").click();
    assert.equal(await bg(page, "#terminal-tabs .tab.shown"), selected, "the tab");
    assert.equal(await bg(page, "#roster .member.shown button.pick"), selected, "the row");
    assert.equal(await bg(page, "#history .topic.current .pick"), selected, "the topic");
    assert.equal(await bg(page, "#settings-dialog .settings-item"), selected, "the settings item");
    // A step darker than --hover over the same ground.
    const over = await page.evaluate(() => {
      const lum = (css) => { const p = document.createElement("div"); p.style.cssText = `position:fixed;width:4px;height:4px;background:var(--bg)`; const q = document.createElement("div"); q.style.cssText = `width:4px;height:4px;background:${css}`; p.append(q); document.body.append(p); const c = getComputedStyle(q).backgroundColor; p.remove(); return c; };
      return [lum("var(--hover)"), lum("var(--selected)")];
    });
    const alpha = (c) => { const m = /rgba?\(([^)]+)\)/.exec(c)[1].split(",").map(Number); return m.length === 4 ? m[3] : 1; };
    const value = (c) => { const m = /rgba?\(([^)]+)\)/.exec(c)[1].split(",").map(Number); return m.slice(0, 3).reduce((a, b) => a + b, 0) / 3; };
    if (colorScheme === "light") assert.ok(value(over[1]) < 255 * (1 - alpha(over[0])) + 0.5 * alpha(over[0]) * 0 + 255 * 0.001 || value(over[1]) < 255 - 255 * alpha(over[0]), `light: ${over}`);
    else assert.ok(alpha(over[1]) > alpha(over[0]), `dark: ${over}`);
    // The new-topic mark while the room is in a topic off the index.
    const fresh = await app.open(t, { colorScheme, data: stub({ topics: [] }) });
    assert.equal(await bg(fresh, "#history .new.current"), await token(fresh, "--selected"));
  }
});

test("screen-theme R-7: the picked terminal tab's words turn from --muted to the participant's colour", { timeout: 60000, todo: "#718: the tab's name is a button that keeps its own colour" }, async (t) => {
  const page = await app.open(t);
  await start(page, "lin");
  await start(page, "lay");
  await page.locator("#toggle-diagnostics").click();
  assert.equal(await page.locator("#terminal-tabs .tab:not(.shown) .name").evaluate((e) => getComputedStyle(e).color), await token(page, "--muted"));
  assert.equal(await page.locator("#terminal-tabs .tab.shown .name").evaluate((e) => getComputedStyle(e).color), await colour(page, "oklch(0.54 0.16 30)"));
});

const dialogButtons = async (page, dialog, plain, acting) => {
  await page.evaluate((d) => document.querySelector(d).showModal(), dialog);
  const read = (id) => page.locator(id).evaluate((e) => [getComputedStyle(e).borderTopStyle, getComputedStyle(e).borderTopWidth, getComputedStyle(e).borderTopColor, getComputedStyle(e).backgroundColor]);
  const got = { plain: await read(plain), acting: await read(acting) };
  await page.evaluate((d) => document.querySelector(d).close(), dialog);
  return got;
};

test("screen-theme R-8: fields are --bg framed in --line; a dialog's worded buttons are framed and the acting one filled; the account window's 保存 and 閉じる are clear but framed; a state badge may be filled", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await run(page, "openAccountDialog(accounts.find((one) => one.id === 'lin'))");
  const [ground, line, danger] = [await token(page, "--bg"), await token(page, "--line"), await token(page, "--danger")];
  for (const selector of ["#dialog-name", "#dialog-hue", "#dialog-env"]) {
    assert.deepEqual(await page.locator(selector).evaluate((e) => [getComputedStyle(e).backgroundColor, getComputedStyle(e).borderTopColor, getComputedStyle(e).borderTopStyle]), [ground, line, "solid"], selector);
  }
  for (const id of ["#dialog-commit", "#dialog-cancel"]) {
    assert.deepEqual(await page.locator(id).evaluate((e) => [getComputedStyle(e).backgroundColor, getComputedStyle(e).borderTopStyle]), ["rgba(0, 0, 0, 0)", "solid"], id);
    await page.locator(id).focus();
    assert.notEqual(await page.locator(id).evaluate((e) => getComputedStyle(e).outlineStyle), "none", `${id} keeps its focus ring`);
  }
  await page.locator("#dialog-cancel").click();
  for (const [dialog, plain, acting] of [["#end-dialog", "#end-cancel", "#end-commit"], ["#topic-delete-dialog", "#topic-delete-cancel", "#topic-delete-commit"], ["#account-delete-dialog", "#account-delete-cancel", "#account-delete-commit"]]) {
    const got = await dialogButtons(page, dialog, plain, acting);
    assert.deepEqual(got.plain, ["solid", "1px", line, ground], `${plain}: framed`);
    assert.deepEqual([got.acting[0], got.acting[3]], ["solid", danger], `${acting}: filled`);
  }
  assert.notEqual(await bg(page, "#roster .note.badge"), "rgba(0, 0, 0, 0)");
});

test("screen-theme R-8: the quit question's 取消 is framed like the other dialogs' and its 終了 filled", { timeout: 60000, todo: "#722: #quit-dialog has no rule in end-confirm.css, so its buttons are the browser's" }, async (t) => {
  const page = await app.open(t);
  const reference = await dialogButtons(page, "#end-dialog", "#end-cancel", "#end-commit");
  assert.deepEqual(await dialogButtons(page, "#quit-dialog", "#quit-cancel", "#quit-commit"), reference);
});

test("screen-theme R-9: the light theme's values, the dark theme's own, and the circles, bubbles and badges mixed as written", { timeout: 60000 }, async (t) => {
  const light = await app.open(t, { colorScheme: "light" });
  const values = { "--muted": "#73726c", "--accent": "#185fa5", "--line": "#e2e2e1", "--surface": "#fbfbf9", "--participants-ground": "#fcfcfb", "--tint": "#f4f4f7", "--selected": "#edece8", "--ok-ground": "#eaf3de", "--ok": "#3b6d11", "--badge-ground": "#f1efe8" };
  for (const [name, value] of Object.entries(values)) assert.equal(await raw(light, name), value, name);
  assert.equal(await token(light, "--hover"), "rgba(0, 0, 0, 0.04)");
  assert.equal(await token(light, "--composer-line"), "rgba(0, 0, 0, 0.2)");
  const dark = await app.open(t, { colorScheme: "dark" });
  for (const name of Object.keys(values)) assert.notEqual(await raw(dark, name), await raw(light, name), `dark has its own ${name}`);
  for (const [page, avatar, ink, mine, edge, scheme] of [[light, "13%", "color-mix(in oklch, S 75%, #000000)", "9%", "35%", "light"], [dark, "22%", "S", "14%", null, "dark"]]) {
    await run(page, "appendMessage(arg[0]); appendMessage(arg[1])", [post("a", "Lin", "x", { hue: 200 }), post("b", "マスター", "y", { own: true })]);
    const speaker = await page.locator("#room .message:not(.mine) .avatar").evaluate((e) => getComputedStyle(e).getPropertyValue("--speaker").trim() || getComputedStyle(e.closest(".message")).getPropertyValue("--speaker").trim());
    assert.equal(await page.locator("#room .message:not(.mine) .avatar").evaluate((e) => getComputedStyle(e).backgroundColor), await colour(page, `color-mix(in oklch, ${speaker} ${avatar}, var(--bg))`), `${scheme} circle ground`);
    assert.equal(await page.locator("#room .message:not(.mine) .avatar").evaluate((e) => getComputedStyle(e).color), await colour(page, ink.replace("S", speaker)), `${scheme} circle ink`);
    const mineSpeaker = await page.locator("#room .message.mine").evaluate((e) => getComputedStyle(e).getPropertyValue("--speaker").trim());
    assert.equal(await bg(page, "#room .message.mine"), await colour(page, `color-mix(in oklch, ${mineSpeaker} ${mine}, var(--bg))`), `${scheme} bubble`);
    const shadow = await style(page, "#room .message.mine", "box-shadow");
    if (edge) assert.ok(shadow.includes(await colour(page, `color-mix(in oklch, ${mineSpeaker} ${edge}, var(--bg))`)) && /inset/.test(shadow) && /1px/.test(shadow), shadow);
    else assert.ok(shadow.startsWith(await bg(page, "#room .message.mine")), `dark: the edge is the bubble's own colour: ${shadow}`);
  }
  // Badges: dark mixes the word's colour at 14%; 起動失敗 is a thin --danger in both.
  const idle = dark.locator("#roster .note.badge", { hasText: "未起動" }).first();
  assert.equal(await idle.evaluate((e) => getComputedStyle(e).backgroundColor), await idle.evaluate((e) => { const p = document.createElement("span"); p.style.cssText = "background: color-mix(in oklch, currentColor 14%, transparent)"; e.append(p); const c = getComputedStyle(p).backgroundColor; p.remove(); return c; }));
  for (const page of [light, dark]) {
    await page.evaluate(() => { window.handlers.start_session = async () => { throw "no"; }; });
    await start(page, "lay").catch(() => {});
    const failed = page.locator('#roster .note[data-kind="error"]');
    await failed.waitFor();
    assert.equal(await failed.textContent(), "起動失敗");
    assert.equal(await failed.evaluate((e) => getComputedStyle(e).backgroundColor), await failed.evaluate((e) => { const p = document.createElement("span"); p.style.cssText = "background: color-mix(in oklch, currentColor 14%, transparent)"; e.append(p); const c = getComputedStyle(p).backgroundColor; p.remove(); return c; }));
  }
});

test("screen-theme R-10: every colour token has its value in light and in dark", { timeout: 60000 }, async (t) => {
  const css = readFileSync("src/styles/base.css", "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
  const tokens = [...new Set([...(/:root\s*\{([^}]*)\}/.exec(css)[1]).matchAll(/(--[\w-]+)\s*:/g)].map((m) => m[1]))].filter((name) => !["--ui-scale", "--speaker-l", "--speaker-c", "--avatar-ground", "--avatar-ink", "--mine-ground", "--mine-edge", "--float-shadow"].includes(name));
  for (const colorScheme of ["light", "dark"]) {
    const page = await app.open(t, { colorScheme });
    const empty = await page.evaluate((tokens) => tokens.filter((name) => { const p = document.createElement("div"); p.style.backgroundColor = `var(${name})`; document.body.append(p); const ok = getComputedStyle(p).backgroundColor !== "" && p.style.backgroundColor !== ""; p.remove(); return !ok || !getComputedStyle(document.documentElement).getPropertyValue(name).trim(); }), tokens);
    assert.deepEqual(empty, [], colorScheme);
  }
});

test("screen-theme R-10: no colour is written as a literal outside the token blocks", { todo: "#723: backdrops, the viewer's ✕, the switch knob, the preview's white and the phone dialog are literal colours" }, () => {
  const literals = [];
  for (const [file, css] of sheets()) {
    const outside = css.replace(/:root\s*\{[^}]*\}/g, "").replace(/@keyframes[^{]*\{(?:[^{}]*\{[^}]*\})*[^}]*\}/g, "");
    for (const m of outside.matchAll(/[\w-]+\s*:[^;{}]*?(#[0-9a-fA-F]{3,8}\b|rgba?\([^)]*\)|\bwhite\b|\bblack\b)[^;{}]*/g)) {
      if (/^white-space/.test(m[0])) continue;
      literals.push(`${file}: ${m[0].trim()}`);
    }
  }
  assert.deepEqual(literals, []);
});

test("screen-theme R-11: the accounts panel's cards are framed by their own token, the separator's colour in dark", { timeout: 60000 }, async (t) => {
  for (const colorScheme of ["light", "dark"]) {
    const page = await app.open(t, { colorScheme });
    const frame = await style(page, "#participants #terminal-facts", "border-top-color");
    assert.equal(frame, await token(page, "--participants-card-line"), colorScheme);
    if (colorScheme === "dark") assert.equal(frame, await token(page, "--line"));
  }
  assert.match(readFileSync("src/styles/participants.css", "utf8"), /#participants #terminal-diagnostics \{[^}]*border: 1px solid var\(--participants-card-line\)/);
});

// ---------------------------------------------------------------- motion

test("motion R-1: with reduced motion nothing moves: no pulse, the room jumps, lines appear at once, sections switch at once", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { reducedMotion: "reduce" });
  await start(page, "lay");
  await inRoom(page, "lay");
  await page.evaluate(() => window.emitEvent("pty-data-pty-lay", "x"));
  await page.waitForFunction(() => document.querySelector('#roster .note[data-kind="active"]'));
  await run(page, "appendMessage(arg)", post("a", "Lin", "new", { hue: 200 }));
  await run(page, "openAccountDialog(accounts.find((one) => one.id === 'lin'))");
  await page.locator('[data-section-tab="env"]').click();
  const still = await page.evaluate(() => ({
    badge: getComputedStyle(document.querySelector('#roster .note[data-kind="active"]')).animationName,
    room: getComputedStyle(document.querySelector("#room")).scrollBehavior,
    line: getComputedStyle(document.querySelector("#room .message:last-of-type")).animationName,
    dots: getComputedStyle(document.querySelector("#room-busy .busy-dots i")).animationName,
    busy: getComputedStyle(document.querySelector("#room-busy > *")).animationName,
    tab: getComputedStyle(document.querySelector("#account-dialog [role=tab]")).transitionDuration,
    pane: getComputedStyle(document.querySelector('#account-dialog [data-section="env"]')).animationName,
  }));
  assert.deepEqual(still, { badge: "none", room: "auto", line: "none", dots: "none", busy: "none", tab: "0s", pane: "none" });
});

test("motion R-1: every animation and transition in the style sheets is inside prefers-reduced-motion: no-preference", { todo: "#721: .html-preview-open (motion.css) and .todo-card (participants.css) carry transitions outside it" }, () => {
  const outside = [];
  for (const [file, css] of sheets()) {
    const rest = css.replace(/@media \(prefers-reduced-motion: no-preference\)\s*\{(?:[^{}]*\{[^}]*\})*[^}]*\}/g, "").replace(/@keyframes[^{]*\{(?:[^{}]*\{[^}]*\})*[^}]*\}/g, "");
    for (const m of rest.matchAll(/[^{};]*\{[^}]*?\b(transition|animation)[\w-]*\s*:[^}]*\}/g)) outside.push(`${file}: ${m[0].split("{")[0].trim()}`);
  }
  assert.deepEqual(outside, []);
});

test("motion R-2: only the working words pulse, every 1.6s, phased by the page clock so a redraw does not restart it; 待機 and the waits do not", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await start(page, "lin");
  await start(page, "lay");
  await inRoom(page, "lin", "lay");
  await activity(page, "lay", "ツール使用中", "ツール使用中（Bash）");
  await activity(page, "lin", "許可待ち", "許可待ち（Bash）", true);
  const badge = (text) => page.locator("#roster .note", { hasText: text });
  await badge("ツール使用中").waitFor();
  const pulse = () => badge("ツール使用中").evaluate((e) => ({ name: getComputedStyle(e).animationName, duration: getComputedStyle(e).animationDuration, delay: parseFloat(getComputedStyle(e).animationDelay), now: performance.now() }));
  const first = await pulse();
  assert.deepEqual([first.name, first.duration], ["busy-pulse", "1.6s"]);
  assert.ok(Math.abs(-first.delay * 1000 - first.now) < 1000, `phased on the page clock: ${JSON.stringify(first)}`);
  await page.waitForTimeout(300);
  await run(page, "renderPanel()");
  const again = await pulse();
  assert.ok(Math.abs((again.now + again.delay * 1000) - (first.now + first.delay * 1000)) < 100, "a redraw keeps the phase");
  assert.equal(await badge("許可待ち").evaluate((e) => getComputedStyle(e).animationName), "none");
  await activity(page, "lin", null, null);
  await run(page, "sessions.getView(seatKey('t', 'lin')).silent = true; sessions.getView(seatKey('t', 'lin')).outputting = false; renderPanel()");
  assert.equal(await badge("待機").evaluate((e) => getComputedStyle(e).animationName), "none");
  assert.equal(await page.locator("#roster .note", { hasText: "（あなた）" }).evaluate((e) => getComputedStyle(e).animationName), "none");
});

test("motion R-3: under the room, one line names the seats still at it in their colours with their long words, joined by 、, after three --ok dots, from the badges' own reading", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await start(page, "lin");
  await start(page, "lay");
  await inRoom(page, "lin", "lay");
  await activity(page, "lay", "ツール使用中", "ツール使用中（Bash）ほか 2 件");
  await page.evaluate(() => window.emitEvent("pty-data-pty-lin", "x"));
  await page.waitForFunction(() => document.querySelector("#room-busy .busy-text")?.textContent.includes("、"));
  assert.match(await page.locator("#room-busy .busy-text").textContent(), /^Lin ?が出力中、Lay ?がツール使用中（Bash）ほか 2 件$/);
  const names = await page.locator("#room-busy .who").evaluateAll((all) => all.map((e) => getComputedStyle(e).color));
  const rows = await page.locator("#roster .member").evaluateAll((all) => Object.fromEntries(all.map((e) => [e.querySelector(".who").firstChild.textContent, getComputedStyle(e.querySelector(".who")).color])));
  assert.deepEqual(names, [rows.Lin, rows.Lay]);
  const dots = await page.locator("#room-busy .busy-dots i").evaluateAll((all) => all.map((e) => [getComputedStyle(e).backgroundColor, getComputedStyle(e).animationName, parseFloat(getComputedStyle(e).animationDelay)]));
  assert.equal(dots.length, 3);
  const ok = await token(page, "--ok");
  assert.ok(dots.every(([c, name]) => c === ok && name === "busy-dot"));
  assert.ok(dots[0][2] < dots[1][2] && dots[1][2] < dots[2][2], "left to right");
  assert.equal(await page.locator("#room-busy .busy-text").evaluate((e) => e.previousElementSibling.classList.contains("busy-dots")), true, "the dots before the words");
  // A seat the badges say nothing of is not on the line.
  await run(page, "const v = sessions.getView(seatKey('t', 'lin')); v.outputting = false; v.silent = true; renderPanel()");
  assert.match(await page.locator("#room-busy .busy-text").textContent(), /^Lay ?がツール使用中（Bash）ほか 2 件$/);
});

test("motion R-4: the line keeps one line's height when empty, cuts with … rather than wrapping, follows the UI's size, is drawn again only when its words change, fades in what is new, and is not read aloud", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { viewport: { width: 900, height: 800 } });
  const busy = page.locator("#room-busy");
  const empty = await busy.evaluate((e) => e.getBoundingClientRect().height);
  assert.ok(empty > 0);
  await start(page, "lay");
  await inRoom(page, "lay");
  await activity(page, "lay", "ツール使用中", `ツール使用中（${"とても長い説明".repeat(40)}）`);
  await busy.locator(".busy-text").waitFor();
  assert.equal(await busy.evaluate((e) => e.getBoundingClientRect().height), empty, "one line, the empty line's height");
  assert.deepEqual(await busy.locator(".busy-text").evaluate((e) => [getComputedStyle(e).textOverflow, getComputedStyle(e.parentElement).whiteSpace, e.scrollWidth > e.clientWidth]), ["ellipsis", "nowrap", true]);
  assert.equal(await busy.locator(".busy-text").evaluate((e) => getComputedStyle(e).animationName), "line-arrive");
  await busy.locator(".busy-text").evaluate((e) => { e.marked = true; });
  await run(page, "renderPanel()");
  assert.equal(await busy.locator(".busy-text").evaluate((e) => e.marked), true, "the same words are not drawn again");
  await activity(page, "lay", "編集中", "編集中（a.ts）");
  assert.equal(await busy.locator(".busy-text").evaluate((e) => e.marked ?? false), false, "new words are");
  const size = await busy.evaluate((e) => parseFloat(getComputedStyle(e).fontSize));
  await pick(page, "#settings-room-font-size", "1.6");
  assert.equal(await busy.evaluate((e) => parseFloat(getComputedStyle(e).fontSize)), size, "not the conversation's size");
  await pick(page, "#settings-ui-scale", "1.5");
  assert.ok(Math.abs(await busy.evaluate((e) => parseFloat(getComputedStyle(e).fontSize)) - size * 1.5) < 0.05, "the UI's");
  assert.equal(await busy.evaluate((e) => { for (let n = e; n; n = n.parentElement) if (n.hasAttribute?.("aria-live") || n.getAttribute?.("role") === "status" || n.getAttribute?.("role") === "log") return n.id || n.tagName; return null; }), null);
});

test("motion R-5: a post that arrives fades in from clear in 0.26s, opacity only; the lines of a topic opened do not", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { data: stub({ logs: { t: [post("old", "Lin", "earlier", { hue: 200 })] } }) });
  assert.equal(await page.locator("#room .message").first().evaluate((e) => getComputedStyle(e).animationName), "none", "read back");
  await run(page, "appendMessage(arg)", post("a", "Lin", "new", { hue: 200 }));
  const arrived = page.locator("#room .message").last();
  assert.deepEqual(await arrived.evaluate((e) => [getComputedStyle(e).animationName, getComputedStyle(e).animationDuration]), ["line-arrive", "0.26s"]);
  const frames = await page.evaluate(() => { for (const sheet of document.styleSheets) for (const rule of sheet.cssRules) if (rule instanceof CSSKeyframesRule && rule.name === "line-arrive") return [...rule.cssRules].map((f) => [f.keyText, [...f.style].join(","), f.style.opacity]); return null; });
  assert.deepEqual(frames, [["0%", "opacity", "0"], ["100%", "opacity", "1"]]);
});

test("motion R-6: in the account window the picked section's --selected moves softly and the opened section fades in", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await run(page, "openAccountDialog(accounts.find((one) => one.id === 'lin'))");
  assert.match(await page.locator('[data-section-tab="env"]').evaluate((e) => `${getComputedStyle(e).transitionProperty} ${getComputedStyle(e).transitionDuration}`), /background-color 0\.16s/);
  await page.locator('[data-section-tab="env"]').click();
  await page.waitForTimeout(400);
  assert.equal(await page.locator('[data-section-tab="env"]').evaluate((e) => getComputedStyle(e).backgroundColor), await token(page, "--selected"));
  assert.equal(await page.locator('#account-dialog [data-section="env"]').evaluate((e) => getComputedStyle(e).animationName), "line-arrive");
});
