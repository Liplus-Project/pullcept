// account-panel (#676): the right-hand list of accounts and the room's roster,
// in real Edge against the app's own screen with Tauri stubbed.
import assert from "node:assert/strict";
import { test } from "node:test";
import { useApp, run, called, style, token, pick, post, stub, accounts, roster } from "./screen-app.mjs";

const app = useApp();
const row = (page, text) => page.locator("#roster .member", { has: page.locator(".who", { hasText: new RegExp(`^${text}`) }) });
const note = (page, text) => row(page, text).locator(".note");
const start = (page, id) => run(page, "startSession(accounts.find((one) => one.id === arg))", id);
const menu = (page) => page.locator("#account-menu");
const items = (page) => menu(page).locator('[role="menuitem"], [role="separator"]').evaluateAll((all) => all.map((e) => e.getAttribute("role") === "separator" ? "—" : e.textContent));
const focused = (page) => page.evaluate(() => document.activeElement?.textContent || document.activeElement?.getAttribute("aria-label"));
const roomRoster = (page, participants) => page.evaluate((participants) => window.emitEvent("room-participants", { topic_id: "t", participants }), participants);

const mcpAccount = (id, server) => ({ id, name: id, kind: "mcp", command: "", args: [], cwd: null, hue: 120, env: [], avatar: false, server });
const mcpServer = (name, state, listed = true) => ({ name, listed, command: "node", args: "", env: "", state, stale: false, log: [] });

test("account-panel R-1: the panel is headed and named アカウント, and an empty list says 参加者なし", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  assert.equal(await page.locator("#participants").getAttribute("aria-label"), "アカウント");
  assert.equal(await page.locator("#participants .panel-title").textContent(), "アカウント");
  assert.equal(await page.locator("#roster .empty").count(), 0);
  await run(page, "accounts.length = 0; rosters.set(shownTopicId(), []); renderPanel()");
  assert.deepEqual(await page.locator("#roster > li").allTextContents(), ["参加者なし"]);
});

test("account-panel R-2: the roster and the accounts are one list, matched by account id and not by name, with accounts not started listed from the start", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, {
    data: stub({ roster: [roster[0], { id: "p1", name: "Lin", account: "lin", own: false, hue: 200 }, { id: "p2", name: "Lay", full_name: "Claude Lay", account: null, own: false, hue: 30 }] }),
  });
  const rows = await page.locator("#roster .member").evaluateAll((all) => all.map((e) => [e.querySelector(".who").firstChild.textContent, e.classList.contains("offline"), !!e.querySelector("button.more")]));
  assert.deepEqual(rows, [["マスター", false, true], ["Lay", true, true], ["Lin", false, true], ["Lay", false, false]], "Lay's account row and the guest called Lay stay two rows");
});

test("account-panel R-3: grouped by declared kind, admin, Claude Code, Codex CLI, CLI, MCP, then guests, each headed with its count, and an empty kind not drawn", { timeout: 60000 }, async (t) => {
  const all = [
    ...accounts,
    { id: "codex", name: "Codex", kind: "codex_cli", command: "codex", args: [], cwd: "D:/work", hue: 90, env: [], avatar: false },
    { id: "plain", name: "Plain", kind: "cli", command: "claude", args: [], cwd: "D:/work", hue: 300, env: [], avatar: false },
    mcpAccount("hook", "github"),
  ];
  const page = await app.open(t, { data: stub({ accounts: all, roster: [...roster, { id: "g", name: "Guest", account: null, own: false, hue: null }] }) });
  assert.deepEqual(await page.locator("#roster .group").allTextContents(), ["admin — 1", "Claude Code — 2", "Codex CLI — 1", "CLI — 1", "MCP — 1", "ゲスト — 1"]);
  assert.equal(await page.locator("#roster > li").evaluateAll((all) => all.map((e) => e.className === "group" ? `[${e.textContent}]` : e.querySelector(".who").firstChild.textContent).join(" ")), "[admin — 1] マスター [Claude Code — 2] Lay Lin [Codex CLI — 1] Codex [CLI — 1] Plain [MCP — 1] hook [ゲスト — 1] Guest", "a cli account launching claude stays under CLI");
  const few = await app.open(t);
  assert.deepEqual(await few.locator("#roster .group").allTextContents(), ["admin — 1", "Claude Code — 2"]);
});

test("account-panel R-4: an MCP row reads its server's run state, not the roster: nothing while running, otherwise 起動中, 終了, 起動失敗, 未起動, 停止 or 未登録, with the reason a run ended on its tooltip", { timeout: 60000 }, async (t) => {
  const names = ["running", "starting", "ended", "failed", "idle", "stopped", "gone", "unlisted"];
  const mcp = { file: "C:\\Users\\test\\mcp.json", error: null, servers: [
    mcpServer("running", { state: "running" }),
    mcpServer("starting", { state: "starting" }),
    mcpServer("ended", { state: "ended", detail: "exit code 1" }),
    mcpServer("failed", { state: "failed", detail: "spawn node ENOENT" }),
    mcpServer("idle", null),
    mcpServer("stopped", { state: "stopped" }),
    mcpServer("unlisted", null, false),
  ] };
  const page = await app.open(t, { data: stub({ mcp, accounts: [accounts[0], ...names.map((n) => mcpAccount(n, n))], roster: [roster[0], { id: "e", name: "ended", account: "ended", own: false, hue: 120 }] }) });
  await page.waitForFunction(() => document.querySelectorAll("#roster .member .note").length >= 8);
  const notes = await page.locator("#roster .member").evaluateAll((all) => Object.fromEntries(all.map((e) => [e.querySelector(".who").firstChild.textContent, [e.querySelector(".note")?.textContent ?? "", e.querySelector(".note")?.title ?? ""]])));
  assert.deepEqual(notes, {
    マスター: ["（あなた）", ""],
    ended: ["終了", "exit code 1"],
    failed: ["起動失敗", "spawn node ENOENT"],
    gone: ["未登録", "設定ファイルにこのサーバはありません。"],
    idle: ["未起動", ""],
    running: ["", ""],
    starting: ["起動中", ""],
    stopped: ["停止", ""],
    unlisted: ["未登録", ""],
  });
});

test("account-panel R-5: names in their colour; a row not in the room fades its names and circle to 0.35 but not its controls; the circle is the room's own, 2.31 and 1.2375 times the conversation's size, 1/1.15 of the room's, and an image is the one the room read", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, {
    data: stub({ accounts: accounts.map((one) => (one.id === "lin" ? { ...one, avatar: true } : one)) }),
    init: "window.handlers.account_avatar = async () => { const c = document.createElement('canvas'); c.width = c.height = 8; c.getContext('2d').fillRect(0, 0, 8, 8); return await (await new Promise((r) => c.toBlob(r, 'image/png'))).arrayBuffer(); };",
  });
  await run(page, "appendMessage(arg)", post("a", "Lin", "x", { hue: 200, account: "lin" }));
  const lay = row(page, "Lay");
  assert.equal(await lay.locator(".who").evaluate((e) => getComputedStyle(e).color), await lay.evaluate((e) => { const p = document.createElement("span"); p.style.color = e.style.getPropertyValue("--speaker"); document.body.append(p); const c = getComputedStyle(p).color; p.remove(); return c; }));
  for (const [part, expected] of [[".pick", "0.35"], [".lifecycle", "1"], [".more", "1"]]) {
    assert.equal(await lay.locator(part).evaluate((e) => { let o = 1; for (let n = e; n; n = n.parentElement) o *= Number(getComputedStyle(n).opacity); return String(o); }), expected, part);
  }
  assert.equal(await row(page, "Lin").locator(".pick").evaluate((e) => getComputedStyle(e).opacity), "1");
  const panel = lay.locator(".avatar");
  assert.equal(await panel.getAttribute("data-initial"), "L");
  assert.equal(await panel.getAttribute("aria-hidden"), "true");
  const sizes = await page.evaluate(() => {
    const room = parseFloat(getComputedStyle(document.querySelector("#room .message")).fontSize);
    const p = document.querySelector("#roster .member .avatar");
    const r = document.querySelector("#room .message .avatar");
    return { room, panel: p.getBoundingClientRect().width, initial: parseFloat(getComputedStyle(p).fontSize), inRoom: r.getBoundingClientRect().width };
  });
  assert.ok(Math.abs(sizes.panel - sizes.room * 2.31) < 0.05 && Math.abs(sizes.initial - sizes.room * 1.2375) < 0.05, JSON.stringify(sizes));
  assert.ok(Math.abs(sizes.panel * 1.15 - sizes.inRoom) < 0.1, JSON.stringify(sizes));
  await page.waitForFunction(() => document.querySelectorAll("img").length >= 2 && [...document.querySelectorAll(".avatar img")].every((i) => i.complete));
  const sources = await page.locator(".avatar.image img").evaluateAll((all) => [...new Set(all.map((i) => i.src))]);
  assert.equal(sources.length, 1, "one image, read once, drawn in both places");
  assert.equal((await called(page, "account_avatar")).filter((one) => one.accountId === "lin").length, 1);
});

test("account-panel R-6: the nickname above and the original name below, and a name with no nickname once", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  const lines = await row(page, "Lin").locator(".who").evaluate((e) => {
    const small = e.querySelector(".original-name");
    const range = document.createRange(); range.selectNodeContents(e.firstChild);
    return { top: e.firstChild.textContent, below: small.textContent, under: small.getBoundingClientRect().top >= range.getBoundingClientRect().bottom - 0.5 };
  });
  assert.deepEqual(lines, { top: "Lin", below: "Claude Lin", under: true });
  assert.equal(await row(page, "マスター").locator(".who").textContent(), "マスター");
  assert.equal(await row(page, "マスター").locator(".original-name").count(), 0);
});

test("account-panel R-7: the note says （あなた）, 起動中 while the process lives but is not in the roster, 未起動, 終了, or 起動失敗 with its reason until the next 開始, and the seat's activity word once it is in the room", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { init: "window.handlers.start_session = (args) => new Promise((resolve, reject) => { window.launch = { resolve, reject, args }; });" });
  assert.equal(await note(page, "マスター").textContent(), "（あなた）");
  assert.equal(await note(page, "Lay").textContent(), "未起動");
  const launching = start(page, "lay");
  await page.waitForFunction(() => window.launch);
  assert.equal(await note(page, "Lay").textContent(), "起動中", "launch in flight");
  await page.evaluate(() => window.launch.resolve({ pty_id: "pty-lay", started_at: new Date().toISOString(), resumed_from: null, dropped_resume: null, mcp_config: "mcp.json" }));
  await launching;
  assert.equal(await note(page, "Lay").textContent(), "起動中", "alive, not in the roster yet");
  await roomRoster(page, [...roster, { id: "lay", name: "Lay", full_name: "Claude Lay", account: "lay", own: false, hue: 30 }]);
  await page.evaluate(() => window.emitEvent("pty-data-pty-lay", "working\r\n"));
  await page.waitForFunction(() => [...document.querySelectorAll("#roster .member")].some((e) => e.textContent.includes("出力中")));
  await roomRoster(page, roster);
  await page.evaluate(() => window.emitEvent("pty-exit-pty-lay", { code: 0, requested: true }));
  assert.equal(await note(page, "Lay").textContent(), "終了");
  // A failed launch: 起動失敗, the reason on its tooltip and in full on the status line.
  await page.evaluate(() => { window.launch = null; });
  const failing = start(page, "lin");
  await page.waitForFunction(() => window.launch);
  await page.evaluate(() => window.launch.reject("claude: command not found"));
  await failing;
  await roomRoster(page, [roster[0]]);
  assert.equal(await note(page, "Lin").textContent(), "起動失敗");
  assert.equal(await note(page, "Lin").getAttribute("title"), "claude: command not found");
  assert.equal(await page.locator("#status").textContent(), "Lin を起動できませんでした: claude: command not found");
  await page.evaluate(() => { window.launch = null; });
  const again = start(page, "lin");
  await page.waitForFunction(() => window.launch);
  assert.equal(await note(page, "Lin").textContent(), "起動中", "cleared by the next 開始");
  await page.evaluate(() => window.launch.reject("again"));
  await again;
});

test("account-panel R-8: a state word is a rounded badge, --ok for activity, --danger for 起動失敗, --muted otherwise; （あなた） is not one; a badge does not shrink and the name gives way", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { init: "window.handlers.start_session = ({ account }) => { if (account.id === 'lin') throw 'no'; return { pty_id: 'pty-' + account.id, started_at: new Date().toISOString(), resumed_from: null, dropped_resume: null, mcp_config: 'mcp.json' }; };" });
  await start(page, "lin");
  await roomRoster(page, [roster[0]]);
  await start(page, "lay");
  await roomRoster(page, [roster[0], { id: "lay", name: "Lay", full_name: "Claude Lay", account: "lay", own: false, hue: 30 }]);
  await page.evaluate(() => window.emitEvent("pty-data-pty-lay", "x"));
  await page.waitForFunction(() => document.querySelector('#roster .note[data-kind="active"]'));
  const badge = async (text) => note(page, text).evaluate((e) => ({ badge: e.classList.contains("badge"), color: getComputedStyle(e).color, radius: parseFloat(getComputedStyle(e).borderTopLeftRadius), shrink: getComputedStyle(e).flexShrink }));
  const [ok, danger, muted] = [await token(page, "--ok"), await token(page, "--danger"), await token(page, "--muted")];
  assert.deepEqual(await badge("Lay"), { badge: true, color: ok, radius: (await badge("Lay")).radius, shrink: "0" });
  assert.ok((await badge("Lay")).radius > 0);
  assert.equal((await badge("Lin")).color, danger);
  await run(page, "accounts.push({ ...accounts[2], id: 'idle', name: 'Idle', nickname: 'Idle' }); renderPanel()");
  assert.equal((await badge("Idle")).color, muted);
  assert.equal((await badge("Idle")).badge, true);
  assert.equal((await badge("マスター")).badge, false);
  // A long name is cut, the badge is whole.
  await run(page, "accounts.find((one) => one.id === 'idle').nickname = 'とても長い呼び名のアカウントでパネルに収まらない'; renderPanel()");
  const fit = await note(page, "とても").evaluate((e) => { const who = e.parentElement.querySelector(".who"); return { cut: who.scrollWidth > who.clientWidth, whole: e.scrollWidth <= e.clientWidth + 0.5, inside: e.getBoundingClientRect().right <= e.closest(".member").getBoundingClientRect().right + 0.5 }; });
  assert.deepEqual(fit, { cut: true, whole: true, inside: true });
});

test("account-panel R-9: two fixed columns after the name, 開始 or 終了 then ⋯, standing still whatever the row's state, drawn in line with the words on aria-label and title", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { data: stub({ accounts: [...accounts, mcpAccount("hook", "github")] }) });
  await start(page, "lay");
  const columns = await page.locator("#roster .member").evaluateAll((all) => all.map((e) => {
    const l = e.querySelector(".lifecycle").getBoundingClientRect(), m = e.querySelector(".more").getBoundingClientRect();
    const button = e.querySelector(".lifecycle button");
    return { name: e.querySelector(".who").firstChild.textContent, l: [Math.round(l.left), Math.round(l.width)], m: [Math.round(m.left), Math.round(m.width), Math.round(m.height)], button: button?.className ?? "", size: button ? [Math.round(button.getBoundingClientRect().width), Math.round(button.getBoundingClientRect().height)] : null };
  }));
  const [first] = columns;
  for (const one of columns) {
    assert.deepEqual(one.l, first.l, `${one.name}: the first column`);
    assert.deepEqual(one.m, first.m, `${one.name}: the menu column`);
  }
  assert.deepEqual(columns.map((one) => one.button), ["", "stop", "start", ""], "admin and mcp keep the column empty");
  assert.deepEqual(columns[1].size, columns[2].size, "■ is the size ▶ is");
  for (const selector of ["button.start", "button.stop", "button.more"]) {
    const button = page.locator(`#roster ${selector}`).first();
    assert.equal(await button.evaluate((e) => [e.textContent.trim(), !!e.querySelector("svg.icon")].join()), ",true", selector);
    assert.ok((await button.getAttribute("aria-label")) && (await button.getAttribute("aria-label")) === (await button.getAttribute("title")), selector);
  }
});

test("account-panel R-10: ▶ on a launched kind not running, dead until the launch returns; ■ then in its place and colour, asking before it ends", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { data: stub({ accounts: [...accounts, mcpAccount("hook", "github")] }), init: "window.handlers.start_session = (args) => new Promise((resolve) => { window.launch = resolve; });" });
  assert.equal(await row(page, "マスター").locator(".lifecycle button").count(), 0);
  assert.equal(await row(page, "hook").locator(".lifecycle button").count(), 0);
  const play = row(page, "Lay").locator("button.start");
  assert.equal(await play.getAttribute("aria-label"), "Claude Lay のセッションを開始する");
  const at = await play.boundingBox();
  const colour = await play.evaluate((e) => getComputedStyle(e).color);
  await play.click();
  assert.equal(await page.locator("#end-dialog").evaluate((e) => e.open), false);
  assert.equal((await called(page, "start_session")).length, 1, "no question before a start");
  assert.equal(await row(page, "Lay").locator("button.start").isDisabled(), true);
  assert.equal(await row(page, "Lay").locator("button.start").getAttribute("aria-label"), "Claude Lay を起動しています");
  await page.evaluate(() => window.launch({ pty_id: "pty-lay", started_at: new Date().toISOString(), resumed_from: null, dropped_resume: null, mcp_config: "mcp.json" }));
  const stop = row(page, "Lay").locator("button.stop");
  await stop.waitFor();
  assert.deepEqual(await stop.boundingBox(), at);
  assert.equal(await stop.evaluate((e) => getComputedStyle(e).color), colour);
  await stop.click();
  assert.equal(await page.locator("#end-dialog").evaluate((e) => e.open), true);
  assert.deepEqual(await called(page, "kill_pty"), []);
});

test("account-panel R-11: the menu opens by right-click, ⋯, the context menu key and Shift+F10, with only the items that apply, 開始 or 終了 last under a line, 終了 in --danger, and none on a row with no account", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { data: stub({ roster: [...roster, { id: "g", name: "Guest", account: null, own: false, hue: null }] }), init: "window.handlers.start_session = ({ account }) => account.id === 'lin' ? new Promise(() => {}) : { pty_id: 'pty-' + account.id, started_at: new Date().toISOString(), resumed_from: null, dropped_resume: null, mcp_config: 'mcp.json' };" });
  const close = () => page.keyboard.press("Escape");
  await row(page, "Lay").locator(".who").click({ button: "right" });
  assert.deepEqual(await items(page), ["編集", "色を変える", "—", "開始"]);
  await close();
  await row(page, "Lay").locator("button.more").click();
  assert.equal(await menu(page).isVisible(), true);
  await close();
  for (const key of ["ContextMenu", "Shift+F10"]) {
    await row(page, "Lay").locator("button.pick").focus();
    await page.keyboard.press(key);
    assert.equal(await menu(page).isVisible(), true, key);
    await close();
  }
  assert.deepEqual(await (async () => { await row(page, "マスター").locator("button.more").click(); const got = await items(page); await close(); return got; })(), ["編集", "色を変える"]);
  await start(page, "lay");
  await row(page, "Lay").locator("button.more").click();
  assert.deepEqual(await items(page), ["端末を開く", "編集", "色を変える", "—", "終了"]);
  const danger = await token(page, "--danger");
  assert.deepEqual(await menu(page).locator(".danger").evaluate((e) => [getComputedStyle(e).color, getComputedStyle(e.querySelector("svg")).color]), [danger, danger]);
  await close();
  start(page, "lin").catch(() => {});
  await page.waitForFunction(() => document.querySelector("#roster button.start:disabled"));
  await row(page, "Lin").locator("button.more").click();
  assert.deepEqual(await items(page), ["端末を開く", "編集", "色を変える"], "its terminal is there; neither 開始 nor 終了 while the launch is out");
  await close();
  const guest = row(page, "Guest");
  assert.equal(await guest.locator("button.more").count(), 0);
  await guest.locator(".who").click({ button: "right" });
  assert.equal(await menu(page).isVisible(), false);
});

test("account-panel R-12: 端末を開く shows and opens the terminal with the focus; 編集 opens the account; 色を変える opens it at 色 with the colour's dot; an item acts on the state when chosen", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await start(page, "lin");
  await start(page, "lay");
  await row(page, "Lin").locator("button.more").click();
  await page.getByRole("menuitem", { name: "端末を開く" }).click();
  assert.equal(await page.locator("#diagnostics").isVisible(), true);
  assert.equal(await run(page, "sessions.selectedAccount()"), "lin");
  assert.equal(await page.evaluate(() => !!document.activeElement?.closest("#terminal .term:not([hidden])")), true);
  await row(page, "Lay").locator("button.more").click();
  const dot = await menu(page).locator(".swatch").evaluate((e) => getComputedStyle(e, "::before").backgroundColor);
  assert.equal(dot, await row(page, "Lay").locator(".who").evaluate((e) => getComputedStyle(e).color));
  await page.getByRole("menuitem", { name: "色を変える" }).click();
  assert.equal(await page.locator("#account-dialog").evaluate((e) => e.open), true);
  assert.equal(await page.evaluate(() => document.activeElement?.id), "dialog-hue");
  await page.locator("#dialog-cancel").click();
  await row(page, "Lay").locator("button.more").click();
  await page.getByRole("menuitem", { name: "編集" }).click();
  assert.equal(await page.locator("#account-dialog").evaluate((e) => e.open), true);
  assert.equal(await page.locator("#dialog-name").inputValue(), "Claude Lay");
  await page.locator("#dialog-cancel").click();
  // 終了 chosen after the session ended while the menu was open: nothing.
  await row(page, "Lay").locator("button.more").click();
  const end = page.getByRole("menuitem", { name: "終了" });
  await page.evaluate(() => window.emitEvent("pty-exit-pty-lay", { code: 0, requested: false }));
  await end.dispatchEvent("click");
  assert.equal(await page.locator("#end-dialog").evaluate((e) => e.open), false);
});

test("account-panel R-13: arrows, Home and End move, Esc and Tab close back to ⋯; outside, ⋯ again, the panel's scroll, a resize and the window's blur close it, the room's and terminal's scroll do not; ⋯ is --selected meanwhile; items are line and word with --hover only under pointer or focus", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { viewport: { width: 1280, height: 500 } });
  await start(page, "lay");
  const more = row(page, "Lay").locator("button.more");
  await page.evaluate(() => { document.querySelector('#roster button.more[data-account="lay"]').marked = true; });
  await more.click();
  assert.equal(await more.getAttribute("aria-expanded"), "true");
  assert.equal(await more.evaluate((e) => e.marked), true, "the row was not drawn again");
  assert.equal(await more.evaluate((e) => getComputedStyle(e).backgroundColor), await token(page, "--selected"));
  assert.equal(await focused(page), "端末を開く");
  await page.keyboard.press("ArrowDown");
  assert.equal(await focused(page), "編集");
  await page.keyboard.press("End");
  assert.equal(await focused(page), "終了");
  await page.keyboard.press("ArrowDown");
  assert.equal(await focused(page), "端末を開く", "round");
  await page.keyboard.press("ArrowUp");
  assert.equal(await focused(page), "終了");
  await page.keyboard.press("Home");
  assert.equal(await focused(page), "端末を開く");
  const item = menu(page).locator('[role="menuitem"]').nth(1);
  assert.deepEqual(await item.evaluate((e) => [getComputedStyle(e).borderTopStyle, getComputedStyle(e).backgroundColor]), ["none", "rgba(0, 0, 0, 0)"]);
  await item.hover();
  assert.equal(await item.evaluate((e) => getComputedStyle(e).backgroundColor), await token(page, "--hover"));
  for (const key of ["Escape", "Tab"]) {
    if (!(await menu(page).isVisible())) await more.click();
    await page.keyboard.press(key);
    assert.equal(await menu(page).isVisible(), false, key);
    assert.equal(await page.evaluate(() => document.activeElement?.dataset.account), "lay", key);
    assert.equal(await more.getAttribute("aria-expanded"), "false");
  }
  const closes = {
    outside: () => page.mouse.click(600, 200),
    again: () => more.click(),
    panel: () => page.locator("#participants").evaluate((e) => e.dispatchEvent(new Event("scroll"))),
    resize: () => page.setViewportSize({ width: 1200, height: 500 }),
    blur: () => page.evaluate(() => window.dispatchEvent(new Event("blur"))),
  };
  for (const [why, act] of Object.entries(closes)) {
    await more.click();
    assert.equal(await menu(page).isVisible(), true, why);
    await act();
    await menu(page).waitFor({ state: "hidden", timeout: 2000 }).catch(() => {});
    assert.equal(await menu(page).isVisible(), false, why);
  }
  await more.click();
  await page.locator("#room").evaluate((e) => e.dispatchEvent(new Event("scroll")));
  await page.locator("#terminal").evaluate((e) => e.dispatchEvent(new Event("scroll")));
  assert.equal(await menu(page).isVisible(), true, "the room and the terminal scroll on");
});

test("account-panel R-14: the @ list is the room's roster alone: a row not in the room is not offered", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { data: stub({ roster: [...roster, { id: "g", name: "Guest", account: null, own: false, hue: null }] }) });
  await page.locator("#input .ProseMirror").click();
  await page.keyboard.type("@");
  assert.deepEqual((await page.locator("#mention-list li").allTextContents()).sort(), ["Guest", "Lin"]);
  await roomRoster(page, [roster[0], { id: "lay", name: "Lay", full_name: "Claude Lay", account: "lay", own: false, hue: 30 }]);
  assert.deepEqual(await page.locator("#mention-list li").allTextContents(), ["Lay"]);
});

test("account-panel R-16: no launcher row elsewhere; ＋ アカウントを追加 stands beside the panel's heading", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  const add = page.locator("#account-new");
  assert.equal(await add.getAttribute("aria-label"), "アカウントを追加");
  assert.equal(await add.getAttribute("title"), "アカウントを追加");
  assert.equal(await add.evaluate((e) => e.parentElement === document.querySelector("#participants .panel-title").parentElement), true);
  const starters = await page.evaluate(() => [...document.querySelectorAll("button, select")].filter((e) => !e.closest("#roster, #account-menu, dialog") && /起動|開始|launch/i.test(`${e.id} ${e.title} ${e.getAttribute("aria-label") ?? ""} ${e.textContent}`)).map((e) => e.id || e.outerHTML.slice(0, 60)));
  assert.deepEqual(starters, []);
  await add.click();
  assert.equal(await page.locator("#account-dialog").evaluate((e) => e.open), true);
});

test("codex-launch R-8: a seat launched without its session-id hook says the hook is not registered with the reason, never 登録済み; a registered one names the file", { timeout: 60000 }, async (t) => {
  const reason = "Node.js のパス（D:\\8dot3テスト 用\\node.exe）に空白か ASCII 外の文字があり、8.3 形式の短い名前もありません。この席の会話 id は記録されず、続きから再開できません";
  const page = await app.open(t, { init: `window.handlers.start_session = ({ account }) => ({ pty_id: 'pty-' + account.id, started_at: new Date().toISOString(), resumed_from: account.id === 'lay' ? 'resumed-id' : null, dropped_resume: null, mcp_config: 'D:\\\\work\\\\.codex\\\\hooks.json', not_registered: account.id === 'lay' ? ${JSON.stringify(reason)} : null });` });
  await roomRoster(page, [roster[0]]);
  await start(page, "lay");
  const status = page.locator("#status");
  assert.equal(await status.textContent(), `Lay を再開しました。フックは未登録（${reason}）。`);
  assert.equal(await status.getAttribute("data-kind"), "error");
  assert.doesNotMatch(await status.textContent(), /登録済み/);
  await start(page, "lin");
  assert.equal(await status.textContent(), "Lin を起動しました。D:\\work\\.codex\\hooks.json に登録済み。");
  assert.equal(await status.getAttribute("data-kind"), "info");
});
