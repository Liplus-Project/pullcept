// Seats, what a running seat is doing, and the permission card (#675), in real
// Edge against the app's own screen with Tauri stubbed.
import assert from "node:assert/strict";
import { test } from "node:test";
import { useApp, run, called, token, post, stub, accounts, roster } from "./screen-app.mjs";

const app = useApp();
const timeout = 60000;
const [human, lin, lay] = accounts;
const session = (account, topic = "t", pty = `pty-${account}`) => ({ account_id: account, topic_id: topic, session: {
  pty_id: pty, started_at: new Date().toISOString(), command: "claude", cwd: "D:/work", topic_id: topic, resumed_from: null,
} });
const starting = (account, topic = "t") => ({ account_id: account, topic_id: topic, session: null });
const here = [...roster, { id: "lay", name: "Lay", full_name: "Claude Lay", account: "lay", own: false, hue: 30 }];
const emit = (page, event, payload) => page.evaluate(([event, payload]) => window.emitEvent(event, payload), [event, payload]);
const row = (page, name) => page.locator("#roster .member", { hasText: name });
const word = async (page, name) => { const note = row(page, name).locator(".note"); return await note.count() ? note.textContent() : null; };
const says = (page, name, word) => row(page, name).locator(".note", { hasText: new RegExp(`^${word}$`) }).waitFor({ timeout: 5000 });
/** A seat's terminal: its PTY, whether it is on the glass, and what it shows. */
const terminal = (page, account, topic = "t") => run(page, `(() => {
  const view = sessions.getView(seatKey(arg.topic, arg.account));
  if (!view) return null;
  const buffer = view.term.buffer.active, lines = [];
  for (let at = 0; at < buffer.length; at += 1) {
    const line = buffer.getLine(at);
    const text = line.translateToString(true);
    if (line.isWrapped) lines[lines.length - 1] += text; else lines.push(text);
  }
  return { pty: view.ptyId, visible: !view.host.hidden, lines: lines.filter(Boolean) };
})()`, { account, topic });
const shows = async (page, account, text, topic) => {
  for (let i = 0; i < 50; i += 1) {
    const now = await terminal(page, account, topic);
    if (now?.lines.some((line) => line.includes(text))) return now;
    await new Promise((done) => setTimeout(done, 50));
  }
  assert.fail(`${account} never showed ${text}: ${JSON.stringify(await terminal(page, account, topic))}`);
};
const ENDED_BEFORE = "端末への接続より前の出力は復元されません";

test("account-seats R-5, R-7 and R-9: a screen opened over running seats connects to their terminals, output, input and end, says what is not restored, and calls the row what any running row is called", { timeout }, async (t) => {
  const page = await app.open(t, { data: stub({ roster: here, seats: [session("lin"), session("gone")] }) });
  assert.match(await page.locator("#status").textContent(), /Lin の稼働中の端末に接続しました。接続より前の出力は復元されません。$/);
  assert.deepEqual((await terminal(page, "lin")).pty, "pty-lin");
  assert.equal(await terminal(page, "gone"), null, "a seat of no account on this screen");
  await emit(page, "pty-data-pty-lin", "printed after\r\n");
  const { lines } = await shows(page, "lin", "printed after");
  assert.match(lines[0], new RegExp(`稼働中のセッションに接続しました.*${ENDED_BEFORE}`));
  assert.equal(lines[1], "printed after");
  await run(page, "sessions.getView(seatKey('t', 'lin')).term.input('typed')");
  assert.deepEqual(await called(page, "write_pty"), [{ id: "pty-lin", data: "typed" }]);
  assert.equal(await row(page, "Claude Lin").locator("button.stop").count(), 1);

  // The row's word beside one started on this screen, in the room and out of it.
  await run(page, "startSession(accounts.find((one) => one.id === 'lay'))");
  await emit(page, "pty-data-pty-lay", "x");
  await emit(page, "pty-data-pty-lin", "x");
  await says(page, "Claude Lay", "出力中");
  assert.equal(await word(page, "Claude Lin"), "出力中");
  await emit(page, "room-participants", { topic_id: "t", participants: [roster[0]] });
  assert.deepEqual([await word(page, "Claude Lin"), await word(page, "Claude Lay")], ["起動中", "起動中"]);

  await page.evaluate(() => { window.stub.seats = []; });
  await emit(page, "pty-exit-pty-lin", { code: 0, requested: false });
  assert.equal(await word(page, "Claude Lin"), "終了");
  assert.equal(await row(page, "Claude Lin").locator("button.start").count(), 1);
});

test("account-seats R-5: a seat the app started or restarted gets its terminal here, one left from the PTY before it is replaced, and the same one is left alone", { timeout }, async (t) => {
  const page = await app.open(t, { data: stub({ roster: here }) });
  const change = async (...seats) => {
    await page.evaluate((seats) => { window.stub.seats = seats; return window.emitEvent("session-seats-changed", null); }, seats);
  };
  assert.equal(await terminal(page, "lin"), null);
  await change(session("lin", "t", "pty-1"));
  await shows(page, "lin", ENDED_BEFORE);
  await emit(page, "pty-data-pty-1", "from the first\r\n");
  await shows(page, "lin", "from the first");
  await change(session("lin", "t", "pty-1"));
  assert.ok((await terminal(page, "lin")).lines.includes("from the first"));
  await change(session("lin", "t", "pty-2"));
  await page.waitForFunction(() => window.listeners.some((one) => one.event === "pty-data-pty-2"));
  await emit(page, "pty-data-pty-1", "late from the first\r\n");
  await emit(page, "pty-data-pty-2", "from the second\r\n");
  const now = await shows(page, "lin", "from the second");
  assert.equal(now.pty, "pty-2");
  assert.ok(!now.lines.some((line) => line.includes("first")));
  assert.equal(await page.locator("#terminal .term").count(), 1);
});

test("account-seats R-6: a seat still starting is not connected to; 開始 reads the seats again, connects to what is up by then, and only then refuses", { timeout }, async (t) => {
  const page = await app.open(t, { data: stub({ roster: here, seats: [starting("lin"), starting("lay")] }) });
  assert.deepEqual([await terminal(page, "lin"), await terminal(page, "lay")], [null, null]);
  await page.evaluate((seats) => { window.stub.seats = seats; window.calls.length = 0; }, [session("lin"), starting("lay")]);
  await row(page, "Claude Lin").locator("button.start").click();
  await page.waitForFunction(() => /「Lin」は既にこのトピックに居ます/.test(document.querySelector("#status").textContent));
  assert.equal((await called(page, "seated_accounts")).length, 1);
  await shows(page, "lin", ENDED_BEFORE);
  assert.equal(await row(page, "Claude Lin").locator("button.stop").count(), 1);
  // One not up yet stays without a terminal.
  await row(page, "Claude Lay").locator("button.start").click();
  await page.waitForFunction(() => /「Lay」は既にこのトピックに居ます/.test(document.querySelector("#status").textContent));
  assert.equal(await terminal(page, "lay"), null);
  // One that went away meanwhile is started.
  await page.evaluate((seats) => { window.stub.seats = seats; }, [session("lin")]);
  assert.deepEqual(await called(page, "start_session"), []);
  await row(page, "Claude Lay").locator("button.start").click();
  await page.waitForFunction(() => window.calls.some((one) => one.cmd === "start_session"));
});

test("account-seats R-8: a terminal connected to again belongs to its seat's topic, hidden until that topic is opened", { timeout }, async (t) => {
  const at = new Date().toISOString();
  const topics = [{ topic_id: "t", title: "設計の相談", created_at: at, updated_at: at, sessions: {} }, { topic_id: "u", title: "別の話", created_at: at, updated_at: at, sessions: {} }];
  const page = await app.open(t, { data: stub({ topics, seats: [session("lin", "u")] }), init: `window.handlers.room_open_topic = ({ topicId }) => window.stub.topics.find((one) => one.topic_id === topicId);` });
  assert.equal(await terminal(page, "lin", "t"), null);
  assert.equal((await terminal(page, "lin", "u")).visible, false);
  assert.equal(await row(page, "Claude Lin").locator("button.start").count(), 1, "not this topic's row");
  await emit(page, "pty-data-pty-lin", "printed while hidden\r\n");
  await page.getByText("別の話", { exact: true }).first().click();
  await page.waitForFunction(() => window.appTest.run("shownTopicId()") === "u");
  const now = await shows(page, "lin", "printed while hidden", "u");
  assert.equal(now.visible, true);
});

/** Note the time of every change of Lin's word, on the page's own clock. */
const clock = (page) => run(page, `(() => {
  const read = () => [...document.querySelectorAll("#roster .member")].find((e) => e.textContent.includes("Claude Lin"))?.querySelector(".note")?.textContent ?? "";
  window.words = [[performance.now(), read()]];
  window.draws = 0;
  new MutationObserver(() => {
    window.draws += 1;
    const now = read();
    if (now !== window.words.at(-1)[1]) window.words.push([performance.now(), now]);
  }).observe(document.querySelector("#roster"), { childList: true });
})()`);
const print = (page, data) => page.evaluate(async (data) => { await window.emitEvent("pty-data-pty-lin", data); window.printed = performance.now(); }, data);
const times = (page) => page.evaluate(() => ({ words: window.words, printed: window.printed, draws: window.draws }));
const QUIET = 1000;

test("seat-activity R-1, R-2 and R-12: the word is read off bytes arriving, a second's silence and who was addressed, never off what was printed, and the list is drawn again only when it changes", { timeout }, async (t) => {
  const page = await app.open(t, { init: `window.handlers.start_session = () => new Promise((resolve) => { window.launched = () => { window.attached = performance.now(); resolve({ pty_id: "pty-lin", started_at: new Date().toISOString(), resumed_from: null, dropped_resume: null, mcp_config: "mcp.json" }); }; });` });
  const launch = run(page, "startSession(accounts.find((one) => one.id === 'lin')); undefined");
  await launch;
  await page.waitForFunction(() => window.launched);
  await clock(page);
  await page.evaluate(() => window.launched());
  // Connected: no word for the first second, then 待機 for a terminal that never printed.
  await says(page, "Claude Lin", "待機");
  const first = await page.evaluate(() => ({ attached: window.attached, words: window.words }));
  const settledAt = first.words.findIndex(([, one]) => one === "待機");
  assert.equal(first.words[settledAt - 1][1], "");
  assert.ok(first.words[settledAt][0] - first.attached >= QUIET - 50, JSON.stringify(first));

  for (const data of ["plain", "usage limit reached 制限中 考え中…", "\u001b[2J\u001b[H", " "]) {
    await page.evaluate(() => { window.words = [[performance.now(), "待機"]]; });
    await print(page, data);
    await says(page, "Claude Lin", "待機");
    const { words, printed } = await times(page);
    assert.deepEqual(words.map(([, one]) => one), ["待機", "出力中", "待機"], JSON.stringify(data));
    assert.ok(words[2][0] - printed >= QUIET - 50 && words[2][0] - printed < QUIET * 2.5, JSON.stringify(words));
  }

  // A burst longer than a second is one word, drawn when it starts and when it ends.
  await page.evaluate(() => { window.words = [[performance.now(), "待機"]]; window.draws = 0; });
  await page.evaluate(async () => {
    for (let i = 0; i < 30; i += 1) { await window.emitEvent("pty-data-pty-lin", `${i}`); await new Promise((done) => setTimeout(done, 50)); }
    window.printed = performance.now();
  });
  await says(page, "Claude Lin", "待機");
  const burst = await times(page);
  assert.deepEqual([burst.words.map(([, one]) => one), burst.draws], [["待機", "出力中", "待機"], 2]);

  // Addressed is a reason for the word only while something is printed.
  await emit(page, "room-message", post("q1", "マスター", "どう？", { to: ["Lin"] }));
  assert.equal(await word(page, "Claude Lin"), "待機");
  await print(page, "x");
  assert.equal(await word(page, "Claude Lin"), "考え中…");
  await says(page, "Claude Lin", "待機");
  await print(page, "x");
  assert.equal(await word(page, "Claude Lin"), "考え中…", "still owed");
  await emit(page, "room-message", post("a1", "Lin", "こう", { account: "lin" }));
  assert.equal(await word(page, "Claude Lin"), "出力中", "answered");
  await emit(page, "room-message", post("q2", "マスター", "全員へ"));
  assert.equal(await word(page, "Claude Lin"), "出力中", "to the room is to no name");
});

const stats = (over) => ({ topic_id: "t", account_id: "lin", pty_id: "pty-lin", model: null, effort: null, five_hour: null, seven_day: null, context: null, limited: null, five_hour_resets_at: null, seven_day_resets_at: null, login: null, ...over });
const reported = (over) => ({ topic_id: "t", account_id: "lin", pty_id: "pty-lin", connected: true, thread_status: null, word: null, line: null, waiting: false, ...over });

test("seat-activity R-3, R-9 and R-10: 制限中 at 100% of either window and gone with the next lower report; badges of four characters with the longer form on their title and under the room; work pulses in --ok, waits do not pulse, the rest are muted", { timeout }, async (t) => {
  const page = await app.open(t, { data: stub({ seats: [session("lin")] }) });
  await says(page, "Claude Lin", "待機");
  const say = async (over, expected) => { await emit(page, "session-stats", stats(over)); assert.equal(await word(page, "Claude Lin"), expected, JSON.stringify(over)); };
  await say({ five_hour: 99.9, seven_day: 99.9 }, "待機");
  await say({ five_hour: 100 }, "制限中");
  await say({ five_hour: 40 }, "待機");
  await say({ seven_day: 100 }, "制限中");
  await say({}, "待機");
  await say({ five_hour: 12, seven_day: 130, seven_day_resets_at: Math.floor(Date.now() / 1000) + 7200 }, "制限中");
  const note = row(page, "Claude Lin").locator(".note");
  const look = () => note.evaluate((e) => ({ color: getComputedStyle(e).color, pulses: getComputedStyle(e).animationName !== "none" }));
  const [ok, muted] = [await token(page, "--ok"), await token(page, "--muted")];
  assert.deepEqual(await look(), { color: muted, pulses: false });
  assert.doesNotMatch(await row(page, "Claude Lin").innerText(), /リセット|\d:\d\d/);
  await say({}, "待機");
  assert.deepEqual(await look(), { color: muted, pulses: false });

  for (const [short, long, waiting] of [["ツール", "ツール使用中（Bash）", false], ["委任中", "委任中（Explore）", false], ["許可待ち", "許可待ち（Bash）", true], ["答え待ち", "答え待ち", true]]) {
    await emit(page, "seat-activity", reported({ word: short, line: long, waiting }));
    assert.equal(await word(page, "Claude Lin"), short);
    assert.ok([...short].length <= 4);
    assert.equal(await note.getAttribute("title"), long === short ? null : long);
    assert.match(await page.locator("#room-busy .busy-text").textContent(), new RegExp(`^Lin ?が${long.replace(/[（）]/g, ".")}$`));
    assert.deepEqual(await look(), { color: ok, pulses: !waiting }, short);
  }
  await emit(page, "seat-activity", reported({}));
  await emit(page, "pty-data-pty-lin", "x");
  assert.equal(await word(page, "Claude Lin"), "出力中");
  assert.deepEqual(await look(), { color: ok, pulses: true });
  await emit(page, "room-message", post("q", "マスター", "？", { to: ["Lin"] }));
  assert.equal(await word(page, "Claude Lin"), "考え中…");
  assert.deepEqual(await look(), { color: ok, pulses: true });
  // 様子不明 is a connection lost, not work.
  await emit(page, "seat-activity", reported({ connected: false }));
  await says(page, "Claude Lin", "様子不明");
  assert.deepEqual(await look(), { color: muted, pulses: false });
});

test("seat-activity R-6 and R-8: a seat told idle says 待機, or 制限中 at its limit, while its terminal keeps printing and the room waits on it", { timeout }, async (t) => {
  const page = await app.open(t, { data: stub({ seats: [session("lin")] }) });
  await emit(page, "room-message", post("q", "マスター", "？", { to: ["Lin"] }));
  await emit(page, "pty-data-pty-lin", "x");
  assert.equal(await word(page, "Claude Lin"), "考え中…");
  await emit(page, "seat-activity", reported({ thread_status: "idle" }));
  assert.equal(await word(page, "Claude Lin"), "待機");
  await emit(page, "pty-data-pty-lin", "x");
  assert.equal(await word(page, "Claude Lin"), "待機");
  await emit(page, "session-stats", stats({ five_hour: 100 }));
  assert.equal(await word(page, "Claude Lin"), "制限中");
  await emit(page, "session-stats", stats({}));
  await emit(page, "seat-activity", reported({}));
  await emit(page, "pty-data-pty-lin", "x");
  assert.equal(await word(page, "Claude Lin"), "考え中…");
});

const card = (id, over = {}) => ({ id, topic_id: "t", account_id: "lin", pty_id: "pty-lin", at: new Date().toISOString(), tool_name: "Bash", server: null, tool: "Bash", agent_type: null,
  fields: [{ name: "command", value: `run ${id}`, cut: false }], more_fields: 0, always_rules: [], can_always: false, hold_secs: 180, ...over });

test("permission-prompts R-3 and R-6: a card is drawn as no post, loses its buttons and says how it ended, and a topic opened again shows after its log only those still held", { timeout }, async (t) => {
  const at = new Date().toISOString();
  const topics = [{ topic_id: "t", title: "設計の相談", created_at: at, updated_at: at, sessions: {} }, { topic_id: "u", title: "別の話", created_at: at, updated_at: at, sessions: {} }];
  const said = { ...post("m1", "Lin", "ログの発言", { account: "lin" }), role: "ai" };
  const page = await app.open(t, {
    data: stub({ topics, logs: { t: [said] } }),
    init: `window.handlers.room_open_topic = ({ topicId }) => window.stub.topics.find((one) => one.topic_id === topicId);
      window.handlers.permission_requests = () => [${JSON.stringify(card("held-before"))}];
      window.handlers.permission_answer = () => true;`,
  });
  const cards = () => page.locator("#room .permission").evaluateAll((all) => all.map((e) => [e.dataset.permission, e.querySelectorAll("button").length, e.querySelector(".permission-state").textContent]));
  const held = (id) => [id, 2, "端末からも答えられます"];
  assert.deepEqual(await cards(), [held("held-before")], "held when the screen opened");
  const outcomes = { elsewhere: "端末で答えたか、待ちが終わりました", closed: "セッションが答えを待つのをやめました", timeout: "部屋での受付を終えました。端末から答えてください", allow: "部屋から「一度だけ許可」を返しました", deny: "部屋から「拒否」を返しました", always: "部屋から「常に許可」を返しました" };
  for (const id of [...Object.keys(outcomes), "still"]) await emit(page, "permission-request", card(id));
  for (const [outcome, says] of Object.entries(outcomes)) {
    assert.ok((await cards()).some(([id, buttons]) => id === outcome && buttons === 2));
    await emit(page, "permission-resolved", { id: outcome, topic_id: "t", account_id: "lin", outcome });
    assert.deepEqual((await cards()).find(([id]) => id === outcome), [outcome, 0, says]);
  }
  for (const cmd of ["room_post", "write_pty"]) assert.deepEqual(await called(page, cmd), []);

  const go = async (title, id) => { await page.getByText(title, { exact: true }).first().click(); await page.waitForFunction((id) => window.appTest.run("shownTopicId()") === id, id); };
  await go("別の話", "u");
  assert.deepEqual(await cards(), []);
  await emit(page, "permission-request", card("came-while-away"));
  assert.deepEqual(await cards(), []);
  await go("設計の相談", "t");
  await page.locator('#room .permission[data-permission="came-while-away"]').waitFor();
  assert.deepEqual(await cards(), [held("held-before"), held("still"), held("came-while-away")]);
  const order = await page.locator("#room .message").evaluateAll((all) => all.map((e) => e.classList.contains("permission")));
  assert.deepEqual(order, [false, true, true, true]);
});
