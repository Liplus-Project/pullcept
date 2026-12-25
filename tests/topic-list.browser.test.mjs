// topic-list (#673): the topic list as the app draws it at startup, in real
// Edge against the real screen modules and the app's own startup, with Tauri
// stubbed. What the stub answers stands in for the room and the index.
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

const now = new Date();
const iso = (date) => date.toISOString();
const today = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 9, 5);
const thisYear = new Date(now.getFullYear(), now.getMonth() === 0 ? 0 : now.getMonth() - 1, 2, 10, 0);
const lastYear = new Date(now.getFullYear() - 1, 8, 28, 10, 0);

const accounts = [
  { id: "human", name: "マスター", kind: "admin", command: "", args: [], cwd: null, hue: null },
  { id: "lin", name: "Claude Lin", kind: "claude_code", command: "claude", args: [], cwd: null, hue: 200 },
  { id: "lay", name: "Claude Lay", kind: "claude_code", command: "claude", args: [], cwd: null, hue: 30 },
];

/** The index, oldest first, as the app hands it over. */
const index = [
  { topic_id: "old", title: "去年の話", created_at: iso(lastYear), sessions: {} },
  { topic_id: "untitled", title: "", created_at: iso(thisYear), sessions: {} },
  { topic_id: "long", title: "とても長い題が一覧の幅を超えて続いていくときにどう見えるかを確かめるための題です。".repeat(2), created_at: iso(today), sessions: {} },
];

async function openApp(t, stub) {
  const server = await createServer({
    server: { host: "127.0.0.1", port: 0 },
    logLevel: "error",
    plugins: [{
      name: "topic-list-test-entry",
      enforce: "pre",
      transform(code, id) {
        if (id.endsWith("/src/main.ts")) {
          return code.replace(
            "void main();",
            "window.topicTest = { refreshSeats: () => refreshSeats() };\nvoid main().then(() => { window.started = true; });",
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
          case "room_attachments_dir": return "C:/Users/test/attachments";
          case "permission_requests": return [];
          case "room_participants": return [];
          case "room_post": return s.post ?? { delivered: true, message_id: `sent-${window.calls.length}`, missed: [] };
          case "room_search_topics": {
            const answer = s.searches?.[args.phrase] ?? { found: [], unread: [] };
            if (answer.wait) await new Promise((done) => setTimeout(done, answer.wait));
            if (answer.error) throw answer.error;
            return answer;
          }
          case "room_archive_topic": return s.archiveMoves?.[args.topicId] ?? null;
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

const seat = (account_id, topic_id, running) => ({
  account_id, topic_id,
  session: running ? { pty_id: `pty-${account_id}`, started_at: "now", command: "claude", cwd: "", topic_id, resumed_from: null } : null,
});

const rows = (page) => page.evaluate(() => [...document.querySelectorAll("#topic-list > li")].map((row) => ({
  id: row.classList.contains("empty") ? null : row.dataset.topic ?? null,
  name: row.querySelector(".name")?.textContent ?? row.textContent,
  when: row.querySelector(".when")?.textContent ?? null,
  tip: row.querySelector(".when")?.title ?? null,
  running: row.querySelector(".running-mark")?.textContent ?? null,
  current: row.classList.contains("current"),
})));

test("topic-list R-2 to R-5 and R-13: newest first, named and dated, the open topic not drawn as a row, 新規 beside the heading", { timeout: 60000 }, async (t) => {
  const page = await openApp(t, {
    accounts, topics: index, current: { topic_id: "fresh", created_at: iso(now) },
  });
  const drawn = await rows(page);
  assert.deepEqual(drawn.map(({ name }) => name.slice(0, 6)), ["とても長い題", "未記入", "去年の話"]);
  assert.equal(drawn[0].when, "今日");
  assert.equal(drawn[2].when, `${lastYear.getFullYear()}年9月28日`);
  if (thisYear.toDateString() !== today.toDateString()) {
    assert.equal(drawn[1].when, `${thisYear.getMonth() + 1}月${thisYear.getDate()}日`);
  }
  for (const row of drawn) assert.match(row.tip, /\d{1,2}:\d{2}/, "the time is on the tooltip");

  const look = await page.evaluate(() => {
    const list = document.querySelector("#history");
    const name = document.querySelector("#topic-list .name");
    const fresh = document.querySelector("#topic-new");
    const add = document.querySelector("#participants button[title*='追加'], #participants .add, #participants header button");
    const css = (el) => getComputedStyle(el);
    const probe = document.createElement("div");
    probe.style.background = "var(--selected)";
    document.body.appendChild(probe);
    const selected = css(probe).backgroundColor;
    probe.remove();
    return {
      overflow: [css(name).whiteSpace, css(name).textOverflow, css(name).overflow],
      clipped: name.scrollWidth > name.clientWidth,
      newTitle: fresh.title || fresh.getAttribute("aria-label"),
      newCurrent: fresh.classList.contains("current"),
      newGround: css(fresh).backgroundColor,
      selected,
      newShape: add ? [css(fresh).width, css(fresh).height, css(fresh).borderRadius] : null,
      addShape: add ? [css(add).width, css(add).height, css(add).borderRadius] : null,
      width: list.getBoundingClientRect().width,
      rem: parseFloat(css(document.documentElement).fontSize),
      border: [css(list).borderRightStyle, css(list).borderLeftStyle],
    };
  });
  // R-3: one line, cut with an ellipsis.
  assert.deepEqual(look.overflow, ["nowrap", "ellipsis", "hidden"]);
  assert.ok(look.clipped);
  // R-4: the open topic is not a row; 新規 is painted as picked.
  assert.ok(drawn.every((row) => !row.current));
  assert.ok(look.newCurrent);
  assert.equal(look.newGround, look.selected);
  // R-5
  assert.equal(look.newTitle, "新しいトピックを始める");
  if (look.addShape) assert.deepEqual(look.newShape, look.addShape);
  // R-13
  assert.ok(Math.abs(look.width - 16.5 * look.rem) < 1, `width ${look.width}`);
  assert.deepEqual(look.border, ["solid", "none"]);
  const grounds = async (colorScheme) => {
    await page.emulateMedia({ colorScheme });
    return page.evaluate(() => {
      const probe = document.createElement("div");
      probe.style.background = "var(--surface)";
      document.body.appendChild(probe);
      const [list, accounts, surface] = [document.querySelector("#history"), document.querySelector("#participants"), probe].map((el) => getComputedStyle(el).backgroundColor);
      probe.remove();
      return { list, accounts, surface };
    });
  };
  const light = await grounds("light");
  assert.equal(light.list, light.surface);
  assert.notEqual(light.list, light.accounts, "light: the account list has a ground of its own");
  const dark = await grounds("dark");
  assert.equal(dark.list, dark.surface);
  assert.equal(dark.list, dark.accounts, "dark: one ground");
});

test("topic-list R-6: a row is renamed in place by double-click or the menu; Enter commits, Escape and blur cancel, and an untitled row opens empty", { timeout: 60000 }, async (t) => {
  const page = await openApp(t, { accounts, topics: index, current: { topic_id: "fresh", created_at: iso(now) } });
  const row = (name) => page.locator("#topic-list > li.topic", { hasText: name });

  await row("未記入").locator(".pick").dblclick();
  const field = page.locator("#topic-list input.rename");
  assert.equal(await field.inputValue(), "", "an untitled row opens on an empty field");
  await field.fill("捨てる名前");
  await page.keyboard.press("Escape");
  assert.equal(await field.count(), 0);

  await row("去年の話").locator(".pick").dblclick();
  await field.fill("ぼかして捨てる");
  await page.locator("#room").click({ force: true });
  assert.equal(await field.count(), 0);

  await row("去年の話").click({ button: "right" });
  await page.getByRole("menuitem", { name: "名前を変更" }).click();
  assert.equal(await field.inputValue(), "去年の話");
  await field.fill("付け直した");
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => window.calls.some(({ cmd }) => cmd === "room_rename_topic"));
  const renames = await page.evaluate(() => window.calls.filter(({ cmd }) => cmd === "room_rename_topic").map(({ args }) => args));
  assert.deepEqual(renames, [{ topicId: "old", title: "付け直した" }], "only Enter renamed");
});

test("topic-list R-7 to R-9: ✕ only on a row with a running session and only while pointed at, stopping its seats after its own dialog; 削除 in the row's menu, asked in its own dialog naming the sessions that stop; the running mark", { timeout: 60000 }, async (t) => {
  const page = await openApp(t, {
    accounts, topics: index, current: { topic_id: "fresh", created_at: iso(now) },
    // Lin runs in the long topic, Lay is still starting in the untitled one,
    // and Lin is starting in the open topic that has no row yet.
    seats: [seat("lin", "long", true), seat("lay", "untitled", false), seat("lin", "fresh", false)],
  });
  await page.evaluate(() => window.topicTest.refreshSeats());
  const drawn = await rows(page);
  assert.deepEqual(drawn.map(({ running }) => running), ["●", "●", null]);
  const marks = await page.evaluate(() => {
    const css = (el) => getComputedStyle(el);
    const probe = document.createElement("span");
    probe.style.color = "var(--accent)";
    document.body.appendChild(probe);
    const accent = css(probe).color;
    probe.style.color = "var(--danger)";
    const danger = css(probe).color;
    probe.remove();
    const long = document.querySelector("#topic-list .topic");
    const fresh = document.querySelector("#topic-new");
    return {
      accent, danger,
      mark: css(long.querySelector(".running-mark")).color,
      freshRunning: fresh.classList.contains("running"),
      freshDot: getComputedStyle(fresh, "::after").backgroundColor,
      stopColour: css(long.querySelector(".stop")).color,
      stopRight: long.querySelector(".stop").getBoundingClientRect().right,
      rowRight: long.getBoundingClientRect().right,
      stops: [...document.querySelectorAll("#topic-list .topic")].map((row) => row.querySelector(".stop") !== null),
      deletes: document.querySelectorAll("#topic-list .topic .delete").length,
    };
  });
  // R-9
  assert.equal(marks.mark, marks.accent);
  assert.ok(marks.freshRunning);
  assert.equal(marks.freshDot, marks.accent);
  // R-7: only on the row with a running session — not on the one whose seat is
  // still starting, nor on the one with nothing — in the danger colour, not
  // pushed out by a long title. No row carries a delete button.
  assert.deepEqual(marks.stops, [true, false, false]);
  assert.equal(marks.deletes, 0);
  assert.equal(marks.stopColour, marks.danger);
  assert.ok(marks.stopRight <= marks.rowRight + 0.5);

  const longRow = page.locator("#topic-list > li.topic").first();
  const opacity = () => longRow.locator(".stop").evaluate((el) => getComputedStyle(el).opacity);
  await page.mouse.move(640, 450);
  assert.equal(await opacity(), "0");
  await longRow.hover();
  assert.equal(await opacity(), "1");
  await page.locator("#room").hover({ force: true });
  await longRow.locator(".pick").focus();
  assert.equal(await opacity(), "1", "the keyboard's row shows it too");

  // R-7: ✕ asks first, in a dialog of its own naming the sessions that stop.
  await longRow.hover();
  await longRow.locator(".stop").click();
  const stopDialog = page.locator("#topic-stop-dialog");
  await page.waitForFunction(() => document.querySelector("#topic-stop-dialog").open);
  const asked = await page.evaluate(() => ({
    message: document.querySelector("#topic-stop-message").textContent,
    sessions: document.querySelector("#topic-stop-sessions").textContent,
    focused: document.activeElement.id,
    separate: !document.querySelector("#end-dialog").open && !document.querySelector("#topic-delete-dialog").open,
    radius: [getComputedStyle(document.querySelector("#topic-stop-dialog")).borderRadius, getComputedStyle(document.querySelector("#end-dialog")).borderRadius],
  }));
  assert.match(asked.message, /^トピック「とても長い題/);
  assert.match(asked.message, /動いている席をすべて止めます。トピックと発言は残ります。$/);
  assert.equal(asked.sessions, "Claude Lin のセッションを終了します。", "only the session already running in this topic");
  assert.equal(asked.focused, "topic-stop-cancel");
  assert.ok(asked.separate);
  assert.equal(asked.radius[0], asked.radius[1]);
  await page.keyboard.press("Escape");
  assert.equal(await stopDialog.evaluate((el) => el.open), false);
  await longRow.hover();
  await longRow.locator(".stop").click();
  await page.waitForFunction(() => document.querySelector("#topic-stop-dialog").open);
  await page.locator("#topic-stop-cancel").click();
  await longRow.hover();
  await longRow.locator(".stop").click();
  await page.waitForFunction(() => document.querySelector("#topic-stop-dialog").open);
  await page.locator("#topic-stop-commit").click();
  await page.waitForFunction(() => document.querySelector("#status").textContent.includes("の席を止めました"));
  const stopped = await page.evaluate(() => window.calls.filter(({ cmd }) => cmd === "room_stop_topic").map(({ args }) => args.topicId));
  assert.deepEqual(stopped, ["long"], "Escape and 取消 stopped nothing");
  assert.equal(await page.evaluate(() => window.calls.some(({ cmd }) => cmd === "room_delete_topic")), false, "✕ deletes nothing");

  // R-8: 削除 is in the row's menu, apart below a divider in the danger colour.
  const menu = page.locator("#topic-menu");
  const openDelete = async (name) => {
    await page.locator("#topic-list > li.topic", { hasText: name }).click({ button: "right" });
    await page.getByRole("menuitem", { name: "削除" }).click();
    await page.waitForFunction(() => document.querySelector("#topic-delete-dialog").open);
  };
  await page.locator("#topic-list > li.topic", { hasText: "去年の話" }).click({ button: "right" });
  assert.deepEqual(await menu.locator('[role="menuitem"]').allTextContents(), ["名前を変更", "アーカイブ", "削除"]);
  assert.equal(await menu.locator('[role="separator"]').count(), 1);
  assert.equal(await menu.getByRole("menuitem", { name: "削除" }).evaluate((el) => getComputedStyle(el).color), marks.danger);
  await page.keyboard.press("Escape");

  // R-8: a row with a running session names it on the second line.
  await openDelete("とても長い題");
  const deleteAsked = await page.evaluate(() => ({
    message: document.querySelector("#topic-delete-message").textContent,
    sessions: document.querySelector("#topic-delete-sessions").textContent,
    sessionsShown: !document.querySelector("#topic-delete-sessions").hidden,
    focused: document.activeElement.id,
    separate: !document.querySelector("#end-dialog").open && !document.querySelector("#quit-dialog").open && !document.querySelector("#topic-stop-dialog").open,
    radius: [getComputedStyle(document.querySelector("#topic-delete-dialog")).borderRadius, getComputedStyle(document.querySelector("#end-dialog")).borderRadius],
  }));
  assert.match(deleteAsked.message, /^トピック「とても長い題/);
  assert.match(deleteAsked.message, /発言の記録と、セッションへの戻り道が消えます/);
  assert.ok(deleteAsked.sessionsShown);
  assert.equal(deleteAsked.sessions, "Claude Lin のセッションも終了します。", "only the session already running in this topic");
  assert.equal(deleteAsked.focused, "topic-delete-cancel");
  assert.ok(deleteAsked.separate);
  assert.equal(deleteAsked.radius[0], deleteAsked.radius[1]);
  await page.keyboard.press("Escape");
  assert.equal(await page.locator("#topic-delete-dialog").evaluate((el) => el.open), false);

  // R-8 and R-3: a row with nothing running has no second line, and an untitled row is asked about as 未記入.
  await openDelete("去年の話");
  assert.equal(await page.locator("#topic-delete-sessions").isHidden(), true);
  await page.locator("#topic-delete-cancel").click();
  await openDelete("未記入");
  assert.match(await page.locator("#topic-delete-message").textContent(), /^トピック「未記入」を削除します。/);
  await page.locator("#topic-delete-commit").click();
  await page.waitForFunction(() => document.querySelector("#status").textContent.includes("「未記入」を削除しました"));
  const deletes = await page.evaluate(() => window.calls.filter(({ cmd }) => cmd === "room_delete_topic").map(({ args }) => args.topicId));
  assert.deepEqual(deletes, ["untitled"], "Escape and 取消 deleted nothing");
});

test("topic-list R-14 and R-15: ≡ left of ＋ picks normal or archived topics and the heading says which; アーカイブ and 元に戻す in the row's menu, a topic with running seats asked about its seats first, the open topic left for a new one", { timeout: 60000 }, async (t) => {
  const page = await openApp(t, {
    accounts,
    topics: [
      { topic_id: "idle", title: "止まっている話", created_at: iso(lastYear), sessions: {} },
      { topic_id: "shelved", title: "しまった話", created_at: iso(thisYear), sessions: {}, archived_at: iso(now) },
      { topic_id: "busy", title: "動いている話", created_at: iso(today), sessions: {} },
    ],
    current: { topic_id: "idle", created_at: iso(lastYear) },
    seats: [seat("lin", "busy", true)],
    archiveMoves: { idle: { topic_id: "after-archive", created_at: iso(now) } },
  });
  await page.evaluate(() => window.topicTest.refreshSeats());
  const names = async () => (await rows(page)).map(({ name }) => name);
  const heading = () => page.locator("#topic-heading").textContent();
  const menu = page.locator("#topic-menu");
  const calls = (...cmds) => page.evaluate((cmds) => window.calls.filter(({ cmd }) => cmds.includes(cmd)).map(({ cmd, args }) => `${cmd}:${args.topicId}`), cmds);

  // R-14: ≡ stands left of ＋, and the list shows the normal topics.
  const place = await page.evaluate(() => {
    const filter = document.querySelector("#topic-filter").getBoundingClientRect();
    const add = document.querySelector("#topic-new").getBoundingClientRect();
    return { filterRight: filter.right, addLeft: add.left, sameRow: Math.abs(filter.top - add.top) < 1, label: document.querySelector("#topic-filter").title };
  });
  assert.ok(place.filterRight <= place.addLeft && place.sameRow, JSON.stringify(place));
  assert.equal(place.label, "表示するトピックを選ぶ");
  assert.equal(await heading(), "トピック");
  assert.deepEqual(await names(), ["動いている話", "止まっている話"]);

  const pick = async (label) => {
    await page.locator("#topic-filter").click();
    const items = menu.locator('[role="menuitemradio"]');
    const state = { labels: await items.allTextContents(), checked: await items.evaluateAll((els) => els.map((el) => el.getAttribute("aria-checked"))) };
    await menu.getByRole("menuitemradio", { name: label }).click();
    return state;
  };
  assert.deepEqual(await pick("アーカイブ済み"), { labels: ["通常のトピック", "アーカイブ済み"], checked: ["true", "false"] });
  assert.equal(await heading(), "アーカイブ済み");
  assert.deepEqual(await names(), ["しまった話"]);

  // R-15: an archived row offers 元に戻す, which puts it back without asking.
  await page.locator("#topic-list > li.topic", { hasText: "しまった話" }).click({ button: "right" });
  assert.deepEqual(await menu.locator('[role="menuitem"]').allTextContents(), ["名前を変更", "元に戻す", "削除"]);
  await menu.getByRole("menuitem", { name: "元に戻す" }).click();
  await page.waitForFunction(() => document.querySelector("#status").textContent.includes("「しまった話」を元に戻しました"));
  assert.deepEqual(await calls("room_unarchive_topic"), ["room_unarchive_topic:shelved"]);

  assert.deepEqual(await pick("通常のトピック"), { labels: ["通常のトピック", "アーカイブ済み"], checked: ["false", "true"] });
  assert.equal(await heading(), "トピック");

  // R-15: a topic with a running seat is asked about its seats first, in ✕'s
  // dialog; Escape and 取消 stop nothing and archive nothing.
  const archiveBusy = async () => {
    await page.locator("#topic-list > li.topic", { hasText: "動いている話" }).click({ button: "right" });
    assert.deepEqual(await menu.locator('[role="menuitem"]').allTextContents(), ["名前を変更", "アーカイブ", "削除"]);
    await menu.getByRole("menuitem", { name: "アーカイブ" }).click();
    await page.waitForFunction(() => document.querySelector("#topic-stop-dialog").open);
  };
  await archiveBusy();
  const asked = await page.evaluate(() => ({
    message: document.querySelector("#topic-stop-message").textContent,
    sessions: document.querySelector("#topic-stop-sessions").textContent,
    commit: document.querySelector("#topic-stop-commit").textContent,
    focused: document.activeElement.id,
  }));
  assert.equal(asked.message, "トピック「動いている話」をアーカイブする前に、動いている席をすべて止めます。トピックと発言は残ります。");
  assert.equal(asked.sessions, "Claude Lin のセッションを終了します。");
  assert.equal(asked.commit, "停止してアーカイブ");
  assert.equal(asked.focused, "topic-stop-cancel");
  await page.keyboard.press("Escape");
  await archiveBusy();
  await page.locator("#topic-stop-cancel").click();
  assert.deepEqual(await calls("room_stop_topic", "room_archive_topic"), [], "Escape and 取消 stop and archive nothing");
  await archiveBusy();
  await page.locator("#topic-stop-commit").click();
  await page.waitForFunction(() => document.querySelector("#status").textContent.includes("「動いている話」をアーカイブしました"));
  assert.deepEqual(await calls("room_stop_topic", "room_archive_topic"), ["room_stop_topic:busy", "room_archive_topic:busy"], "the seats stop first");

  // ✕'s own question is still its own.
  const busyRow = page.locator("#topic-list > li.topic", { hasText: "動いている話" });
  await busyRow.hover();
  await busyRow.locator(".stop").click();
  await page.waitForFunction(() => document.querySelector("#topic-stop-dialog").open);
  assert.equal(await page.locator("#topic-stop-commit").textContent(), "停止");
  assert.match(await page.locator("#topic-stop-message").textContent(), /で動いている席をすべて止めます。/);
  await page.keyboard.press("Escape");

  // R-15: a topic with nothing running is archived at once, and the open one
  // leaves the screen for a new topic, as a delete does.
  await page.locator("#topic-list > li.topic", { hasText: "止まっている話" }).click({ button: "right" });
  await menu.getByRole("menuitem", { name: "アーカイブ" }).click();
  await page.waitForFunction(() => document.querySelector("#status").textContent.includes("「止まっている話」をアーカイブしました"));
  assert.equal(await page.locator("#topic-stop-dialog").evaluate((el) => el.open), false, "nothing to ask");
  assert.deepEqual(await calls("room_stop_topic", "room_archive_topic"), ["room_stop_topic:busy", "room_archive_topic:busy", "room_archive_topic:idle"]);
  assert.equal(await page.locator("#topic-new").evaluate((el) => el.classList.contains("current")), true, "the screen is in a new topic");
  assert.equal(await page.locator("#topic-list > li.current").count(), 0);
});

test("topic-list R-14: an empty archive says アーカイブ済みのトピックなし", { timeout: 60000 }, async (t) => {
  const page = await openApp(t, { accounts, topics: index, current: { topic_id: "fresh", created_at: iso(now) } });
  await page.locator("#topic-filter").click();
  await page.getByRole("menuitemradio", { name: "アーカイブ済み" }).click();
  assert.deepEqual((await rows(page)).map(({ name }) => name), ["アーカイブ済みのトピックなし"]);
  assert.equal(await page.locator("#topic-heading").textContent(), "アーカイブ済み");
});

test("topic-list R-16: a phrase in the field puts the topics it is found in where the list is, archived ones marked, unreadable ones told from nothing found; picking one opens it, and Escape or the filter brings the list back", { timeout: 60000 }, async (t) => {
  const found = (n, before, hit, after) => ({ speaker: `話者${n}`, ts: iso(today), before, hit, after });
  const page = await openApp(t, {
    accounts,
    topics: [
      { topic_id: "shelved", title: "しまった話", created_at: iso(lastYear), sessions: {}, archived_at: iso(now) },
      { topic_id: "quiet", title: "当たらない話", created_at: iso(thisYear), sessions: {} },
      { topic_id: "talk", title: "検索の話", created_at: iso(today), sessions: {} },
    ],
    current: { topic_id: "fresh", created_at: iso(now) },
    logs: { shelved: [{ message_id: "m-1", speaker: "Claude Lin", content: "しまった発言", ts: iso(lastYear), to: [] }] },
    searches: {
      "検索": {
        found: [
          { topic_id: "shelved", count: 1, posts: [found(4, "", "検索", "<b>の古い話")] },
          { topic_id: "talk", count: 5, posts: [found(1, "…新しい", "検索", "の話"), found(2, "", "検索", "二つめ"), found(3, "", "検索", "三つめ")] },
          { topic_id: "deleted-since", count: 1, posts: [found(5, "", "検索", "消えた")] },
        ],
        unread: [],
      },
      "一部": { found: [{ topic_id: "talk", count: 1, posts: [found(1, "", "一部", "")] }], unread: [{ topic_id: "quiet", reason: "壊れている" }] },
      "無い": { found: [], unread: [{ topic_id: "quiet", reason: "壊れている" }] },
      "失敗": { error: "索引が読めない" },
      "遅い": { wait: 600, found: [{ topic_id: "quiet", count: 1, posts: [found(1, "", "遅い", "")] }], unread: [] },
    },
  });
  const field = page.locator("#topic-search");
  const heading = () => page.locator("#topic-heading").textContent();
  const lines = async () => (await rows(page)).map(({ name }) => name);
  const settle = (text) => page.waitForFunction((text) => document.querySelector("#topic-list").textContent.includes(text), text);
  const searched = () => page.evaluate(() => window.calls.filter(({ cmd }) => cmd === "room_search_topics").map(({ args }) => args.phrase));

  // Under the heading, above the list.
  const place = await page.evaluate(() => ["#history .panel-head", "#topic-search", "#topic-list"].map((s) => document.querySelector(s).getBoundingClientRect()).map(({ top, bottom }) => ({ top, bottom })));
  assert.ok(place[0].bottom <= place[1].top && place[1].bottom <= place[2].top, JSON.stringify(place));
  assert.deepEqual(await lines(), ["検索の話", "当たらない話"]);

  await field.fill(" 検索 ");
  await settle("三つめ");
  assert.equal(await heading(), "検索結果");
  const drawn = await page.evaluate(() => [...document.querySelectorAll("#topic-list > li")].map((row) => ({
    name: row.querySelector(".name").textContent,
    archived: row.querySelector(".archived-mark")?.textContent ?? null,
    posts: [...row.querySelectorAll(".found-post")].map((one) => [one.querySelector(".found-meta").textContent, one.querySelector(".found-text").textContent]),
    hits: [...row.querySelectorAll("mark")].map((one) => one.textContent),
    rest: row.querySelector(".rest")?.textContent ?? null,
  })));
  assert.deepEqual(drawn.map(({ name, archived, rest }) => ({ name, archived, rest })), [
    { name: "検索の話", archived: null, rest: "ほか 2 件" },
    { name: "しまった話", archived: "アーカイブ済み", rest: null },
  ], "in the list's order, and the topic no longer in the list is not drawn");
  assert.deepEqual(drawn[0].posts.map(([, text]) => text), ["…新しい検索の話", "検索二つめ", "検索三つめ"]);
  assert.match(drawn[0].posts[0][0], /^話者1 今日 .*\d{1,2}:\d{2}/);
  assert.deepEqual(drawn[0].hits, ["検索", "検索", "検索"]);
  assert.equal(drawn[1].posts[0][1], "検索<b>の古い話", "what was said is text");
  assert.ok(await page.evaluate(() => document.querySelector("#history").scrollWidth <= document.querySelector("#history").clientWidth), "nothing runs out of the column");

  // Picking one puts that topic back in the room; the results stay.
  await page.locator("#topic-list > li.topic", { hasText: "しまった話" }).locator(".pick").click();
  await page.waitForFunction(() => document.querySelector("#room").textContent.includes("しまった発言"));
  assert.deepEqual(await page.locator("#topic-list > li.current .name").allTextContents(), ["しまった話"]);
  assert.equal(await heading(), "検索結果");

  // Unreadable is told from not found.
  await field.fill("一部");
  await settle("壊れている");
  assert.deepEqual(await lines(), ["検索の話", "「当たらない話」を読めませんでした: 壊れている"]);
  await field.fill("無い");
  await settle("読めたトピック");
  assert.deepEqual(await lines(), ["読めたトピックには「無い」を含む発言なし", "「当たらない話」を読めませんでした: 壊れている"]);
  await field.fill("ほかの語");
  await settle("ほかの語");
  assert.deepEqual(await lines(), ["「ほかの語」を含む発言なし"]);
  await field.fill("失敗");
  await settle("検索できませんでした");
  assert.deepEqual(await lines(), ["検索できませんでした: 索引が読めない"]);

  // Escape empties the field and puts the list back, and a late answer to
  // what was typed before does not take the list's place again.
  await field.fill("遅い");
  await page.waitForFunction(() => window.calls.some(({ cmd, args }) => cmd === "room_search_topics" && args.phrase === "遅い"));
  await field.press("Escape");
  await page.waitForTimeout(800);
  assert.equal(await field.inputValue(), "");
  assert.equal(await heading(), "トピック");
  assert.deepEqual(await lines(), ["検索の話", "当たらない話"]);

  // Picking a list from ≡ ends the search as well.
  await field.fill("検索");
  await settle("三つめ");
  await page.locator("#topic-filter").click();
  await page.getByRole("menuitemradio", { name: "アーカイブ済み" }).click();
  assert.equal(await field.inputValue(), "");
  assert.equal(await heading(), "アーカイブ済み");
  assert.deepEqual(await lines(), ["しまった話"]);

  // Nothing is searched for while an IME is composing; what it settles on is.
  const before = (await searched()).length;
  await field.evaluate((el) => {
    el.focus();
    el.dispatchEvent(new CompositionEvent("compositionstart"));
    el.value = "けんさ";
    el.dispatchEvent(new InputEvent("input", { isComposing: true }));
  });
  await page.waitForTimeout(400);
  assert.equal((await searched()).length, before);
  await field.evaluate((el) => {
    el.value = "検索";
    el.dispatchEvent(new CompositionEvent("compositionend", { data: "検索" }));
  });
  await settle("三つめ");
  assert.deepEqual((await searched()).slice(before), ["検索"]);
});

test("topic-list R-11 and R-12: after a reload the open topic's posts are drawn, and an empty index says トピックなし", { timeout: 60000 }, async (t) => {
  const page = await openApp(t, {
    accounts, topics: [], current: { topic_id: "open", created_at: iso(now) },
    logs: { open: [{ message_id: "m-1", speaker: "Claude Lin", content: "再読み込みの前の発言", ts: iso(now), to: [] }] },
  });
  assert.deepEqual((await rows(page)).map(({ name }) => name), ["トピックなし"]);
  assert.equal(await page.locator("#topic-new").isVisible(), true, "新規 is there with an empty index");
  assert.match(await page.locator("#room").textContent(), /再読み込みの前の発言/);
});

test("topic-list R-12: a failed read of the index is said with its reason", { timeout: 60000 }, async (t) => {
  const failed = await openApp(t, { accounts, topicsError: "索引が読めない", current: { topic_id: "open", created_at: iso(now) } });
  assert.deepEqual((await rows(failed)).map(({ name }) => name), ["トピックを読めませんでした: 索引が読めない"]);
});

test("topic-list R-1 and R-10: picking a row puts its posts in the room, drawn as room lines, with the last one as the watermark and none drawn twice", { timeout: 60000 }, async (t) => {
  const post = (n, speaker) => ({ message_id: `old-${n}`, speaker, content: `前の発言 ${n}`, ts: iso(lastYear), to: [] });
  const page = await openApp(t, {
    accounts, topics: index, current: { topic_id: "fresh", created_at: iso(now) },
    logs: { old: [post(1, "Claude Lin"), post(2, "Claude Lay")] },
  });
  await page.locator("#topic-list > li.topic", { hasText: "去年の話" }).locator(".pick").click();
  await page.waitForFunction(() => document.querySelectorAll("#room .message").length === 2);
  const opened = await page.evaluate(() => ({
    order: window.calls.filter(({ cmd }) => cmd === "room_select_topic" || cmd === "room_topic_log").map(({ cmd, args }) => `${cmd}:${args.topicId}`),
    current: [...document.querySelectorAll("#topic-list > li.current .name")].map((el) => el.textContent),
    lines: [...document.querySelectorAll("#room .message")].map((el) => ({
      speaker: el.querySelector(".speaker")?.textContent,
      mine: el.classList.contains("mine"),
      colour: el.style.getPropertyValue("--speaker"),
    })),
  }));
  assert.deepEqual(opened.order.slice(-2), ["room_select_topic:old", "room_topic_log:old"]);
  assert.deepEqual(opened.current, ["去年の話"]);
  assert.deepEqual(opened.lines.map(({ speaker, mine }) => ({ speaker, mine })), [
    { speaker: "Claude Lin", mine: false },
    { speaker: "Claude Lay", mine: false },
  ]);
  assert.ok(opened.lines.every(({ colour }) => colour && !colour.includes("mine-speaker")));

  // The next send declares the last line drawn; a refusal handing back the
  // whole window draws only what was not on the glass.
  await page.evaluate(() => {
    window.stub.post = { delivered: false, message_id: null, missed: [
      { message_id: "old-1", speaker: "Claude Lin", content: "前の発言 1", ts: "2025-09-28T01:00:00Z", to: [], hue: null, account: null },
      { message_id: "old-2", speaker: "Claude Lay", content: "前の発言 2", ts: "2025-09-28T01:00:00Z", to: [], hue: null, account: null },
      { message_id: "new-3", speaker: "Claude Lin", content: "新しい発言", ts: "2025-09-28T01:01:00Z", to: [], hue: null, account: null },
    ] };
  });
  await page.locator("#input").click();
  await page.keyboard.type("送ります");
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => document.querySelectorAll("#room .message").length === 3);
  const sent = await page.evaluate(() => window.calls.filter(({ cmd }) => cmd === "room_post").map(({ args }) => args.lastSeen));
  assert.deepEqual(sent, ["old-2"]);
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => window.calls.filter(({ cmd }) => cmd === "room_post").length === 2);
  const again = await page.evaluate(() => window.calls.filter(({ cmd }) => cmd === "room_post").map(({ args }) => args.lastSeen));
  assert.deepEqual(again, ["old-2", "new-3"]);
  assert.equal(await page.locator("#room .message").count(), 3);
});
