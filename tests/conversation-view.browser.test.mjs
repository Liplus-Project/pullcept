// conversation-view, participant-colors, post-attachments-view, room-scrolling,
// post-links R-6 / R-11 and post-rendering R-6 (#676): how the room draws its
// lines, in real Edge against the app's own screen with Tauri stubbed.
import assert from "node:assert/strict";
import { test } from "node:test";
import { readFileSync } from "node:fs";
import { useApp, run, called, style, token, post, pick, stub, accounts, roster } from "./screen-app.mjs";

const app = useApp();

/** A colour as the browser computes it, from any CSS colour text. */
const colour = (page, text) => page.evaluate((text) => {
  const probe = document.createElement("div");
  probe.style.color = text;
  document.body.appendChild(probe);
  const value = getComputedStyle(probe).color;
  probe.remove();
  return value;
}, text);

/** An image's bytes, made in the page: `w`×`h` of one colour. */
const PNG = `async (w, h) => { const c = document.createElement("canvas"); c.width = w; c.height = h; const g = c.getContext("2d"); g.fillStyle = "#c00"; g.fillRect(0, 0, w, h); return await (await new Promise((r) => c.toBlob(r, "image/png"))).arrayBuffer(); }`;

test("conversation-view R-1: everyone else's line opens with their initial on their colour thinned into the ground, hidden from the reader, and a notice fold carries the same circle", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { data: stub({ accounts: [...accounts, { id: "hook", name: "GitHub", kind: "mcp", command: "", args: [], cwd: null, hue: 120, env: [], avatar: false }] }) });
  await run(page, "appendMessage(arg[0]); appendMessage(arg[1]); appendMessage(arg[2])", [
    post("a", "Lin", "hello", { account: "lin", hue: 200 }),
    post("b", "マスター", "mine", { account: "human", own: true }),
    post("c", "GitHub", "notice", { account: "hook" }),
  ]);
  const line = page.locator('#room > article.message:not(.mine)').first();
  const avatar = line.locator(":scope > .avatar");
  assert.equal(await avatar.textContent(), "L");
  assert.equal(await avatar.getAttribute("aria-hidden"), "true");
  assert.equal(await page.locator("#room .message.mine .avatar").count(), 0, "the screen person's line has none");
  // The ground is the speaker's colour mixed into the page's ground, the letter made from the colour.
  const speaker = await line.evaluate((e) => getComputedStyle(e).getPropertyValue("--speaker"));
  const ground = await colour(page, `color-mix(in oklch, ${speaker} 13%, var(--bg))`);
  const ink = await colour(page, `color-mix(in oklch, ${speaker} 75%, black)`);
  assert.equal(await style(page, "#room .message:not(.mine) > .avatar", "background-color"), ground);
  assert.equal(await style(page, "#room .message:not(.mine) > .avatar", "color"), ink);
  assert.notEqual(ground, await token(page, "--bg"));
  // Readers hear the name, not the letter.
  const snapshot = await line.ariaSnapshot();
  assert.match(snapshot, /Lin/);
  assert.doesNotMatch(snapshot, /^\s*- text: L$/m);
  // The fold's heading has the server's circle.
  const fold = page.locator("#room details.notice-fold > summary .avatar");
  assert.equal(await fold.textContent(), "G");
  assert.equal(await fold.getAttribute("aria-hidden"), "true");
});

test("conversation-view R-2: an account's image fills the circle, looked up by the line's account id; no account, no image or a broken image keep the initial", { timeout: 60000 }, async (t) => {
  const withImages = accounts.map((one) => (one.id === "lin" || one.id === "lay" ? { ...one, avatar: true } : one));
  const page = await app.open(t, {
    data: stub({ accounts: withImages }),
    init: `window.handlers.account_avatar = async ({ accountId }) => accountId === "lin" ? await (${PNG})(20, 20) : new Uint8Array([1, 2, 3]).buffer;`,
  });
  await run(page, "arg.forEach((one) => appendMessage(one))", [
    post("a", "Lin", "with its image", { account: "lin", hue: 200 }),
    post("b", "Lin", "same name, no account", { hue: 200 }),
    post("c", "Lay", "a broken image", { account: "lay", hue: 30 }),
    post("d", "Luna", "an account without an image", { account: "human" }),
  ]);
  const circles = page.locator("#room .message:not(.mine) > .avatar");
  await page.waitForFunction(() => document.querySelectorAll("#room .avatar.image img").length === 1 && document.querySelector("#room .avatar.image img").complete);
  assert.equal(await circles.nth(0).locator("img").count(), 1);
  assert.equal(await style(page, "#room .avatar.image > img", "object-fit"), "cover");
  assert.equal(await style(page, "#room .avatar.image", "overflow"), "hidden");
  assert.ok(await circles.nth(0).locator("img").evaluate((img) => {
    const a = img.getBoundingClientRect(), b = img.parentElement.getBoundingClientRect();
    return Math.abs(a.width - b.width) < 1 && Math.abs(a.height - b.height) < 1;
  }), "the image fills the circle");
  assert.equal(await circles.nth(1).textContent(), "L", "by account id, not by name");
  await page.waitForFunction(() => document.querySelectorAll("#room .message:not(.mine) > .avatar")[2].textContent === "L");
  assert.equal(await circles.nth(2).locator("img").count(), 0, "a broken image falls back to the initial");
  assert.equal(await circles.nth(3).textContent(), "L");
});

test("conversation-view R-3: a post marked from_app carries the app's icon whole, inset in the circle, live and read back; a participant named Pullcept keeps an initial", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { data: stub({ logs: { t: [{ message_id: "old", speaker: "Pullcept", content: "利用上限に達しました", ts: new Date().toISOString(), from_app: true }] } }) });
  await run(page, "appendMessage(arg[0]); appendMessage(arg[1])", [
    post("a", "Pullcept", "アプリの知らせ", { from_app: true }),
    post("b", "Pullcept", "a participant who calls themself so"),
  ]);
  const circles = page.locator("#room .message > .avatar");
  assert.equal(await circles.count(), 3);
  for (const at of [0, 1]) {
    const img = circles.nth(at).locator("img");
    const src = await img.getAttribute("src");
    const drawing = /d="([^"]+)"/.exec(readFileSync("src-tauri/app-icon.svg", "utf8"))[1];
    assert.ok(/app-icon\.svg$/.test(src) || decodeURIComponent(src).includes(drawing), "src-tauri/app-icon.svg");
    assert.equal(await img.evaluate((e) => getComputedStyle(e).objectFit), "contain");
    assert.notEqual(await img.evaluate((e) => getComputedStyle(e).paddingTop), "0px", "inset inside the circle");
  }
  assert.equal(await circles.nth(2).textContent(), "P", "decided by the mark, not the name");
});

test("conversation-view R-4: the circle is 2.1em across at a 1.265em letter and grows with the conversation's text size", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await run(page, "appendMessage(arg)", post("a", "Lin", "hello", { hue: 200 }));
  const measure = () => page.locator("#room .message > .avatar").evaluate((e) => ({ width: e.getBoundingClientRect().width, font: parseFloat(getComputedStyle(e).fontSize), room: parseFloat(getComputedStyle(e.parentElement).fontSize) }));
  const before = await measure();
  assert.ok(Math.abs(before.font - before.room * 1.265) < 0.05);
  assert.ok(Math.abs(before.width - before.font * 2.1) < 0.5);
  await pick(page, "#settings-room-font-size", "1.4");
  const after = await measure();
  assert.ok(Math.abs(after.room / before.room - 1.4) < 0.01);
  assert.ok(Math.abs(after.width / before.width - 1.4) < 0.02, "the circle follows the text size");
});

test("conversation-view R-5: the heading is the words' own size, the name in the speaker's colour and the clock in --muted", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await run(page, "appendMessage(arg)", post("a", "Lin", "hello", { hue: 200, to: ["Lay"] }));
  const meta = await style(page, "#room .message .meta", "font-size");
  assert.equal(await style(page, "#room .message .body", "font-size"), meta);
  assert.equal(await style(page, "#room .message .meta .speaker", "font-size"), meta);
  assert.equal(await style(page, "#room .message .meta .ts", "font-size"), meta);
  assert.equal(await style(page, "#room .message .meta .speaker", "color"), await colour(page, "oklch(0.54 0.16 200)"));
  assert.equal(await style(page, "#room .message .meta .ts", "color"), await token(page, "--muted"));
});

test("conversation-view R-6: each addressee is @name in their colour: this screen's own, a participant's in the topic, an absent account's, else the name's", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { data: stub({ roster: [...roster, { id: "x", name: "Rin", account: null, own: false, hue: 95 }] }) });
  await run(page, "appendMessage(arg)", post("a", "Lin", "どう？", { hue: 200, to: ["マスター", "Rin", "Claude Lay", "Nobody"] }));
  const addressees = page.locator("#room .message .meta .to .addressee");
  assert.deepEqual(await addressees.allTextContents(), ["@マスター", "@Rin", "@Claude Lay", "@Nobody"]);
  const colours = await addressees.evaluateAll((all) => all.map((e) => getComputedStyle(e).color));
  assert.equal(colours[0], await token(page, "--accent"), "this screen's name: the screen person's colour");
  assert.equal(colours[1], await colour(page, "oklch(0.54 0.16 95)"), "in the topic: their hue");
  assert.equal(colours[2], await colour(page, "oklch(0.54 0.16 30)"), "not in the room: the account's hue");
  const derived = await run(page, "speakerColor('Nobody', null, false)");
  assert.equal(colours[3], await colour(page, derived.replace("var(--speaker-l)", "0.54").replace("var(--speaker-c)", "0.16")), "anyone else: from the name");
  assert.equal(await page.locator("#room .message .meta .to").evaluate((e) => e.textContent), "@マスター@Rin@Claude Lay@Nobody", "no characters between them; the gap is spacing");
  assert.notEqual(await style(page, "#room .message .meta .to", "column-gap"), "0px");
});

test("conversation-view R-8: lines stand 1.15rem apart and the words are 1.7 lines high", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await run(page, "appendMessage(arg[0]); appendMessage(arg[1])", [post("a", "Lin", "one", { hue: 200 }), post("b", "Lin", "two", { hue: 200 })]);
  const rem = await page.evaluate(() => parseFloat(getComputedStyle(document.documentElement).fontSize));
  assert.equal(parseFloat(await style(page, "#room", "row-gap")), rem * 1.15);
  const gap = await page.locator("#room > article.message").evaluateAll((all) => all[1].getBoundingClientRect().top - all[0].getBoundingClientRect().bottom);
  assert.ok(Math.abs(gap - rem * 1.15) < 0.5);
  const body = await page.locator("#room .message .body").first().evaluate((e) => [parseFloat(getComputedStyle(e).lineHeight), parseFloat(getComputedStyle(e).fontSize)]);
  assert.ok(Math.abs(body[0] / body[1] - 1.7) < 0.01);
});

test("conversation-view R-10: one divider per day, the clock alone on a line with the full stamp on its tooltip, and every divider relabelled when a new one is drawn", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  const day1 = new Date(new Date().getFullYear(), 8, 28, 23, 58);
  const lastYear = new Date(new Date().getFullYear() - 1, 2, 3, 9, 0);
  await page.clock.setFixedTime(day1);
  await run(page, "drawTopic(arg)", [
    { message_id: "y", speaker: "Lin", content: "去年", ts: lastYear.toISOString() },
    { message_id: "a", speaker: "Lin", content: "one", ts: day1.toISOString() },
    { message_id: "b", speaker: "Lin", content: "two", ts: new Date(day1.getTime() + 60000).toISOString() },
  ]);
  const days = page.locator("#room > .day");
  assert.deepEqual(await days.allTextContents(), [`${lastYear.getFullYear()}年3月3日`, "今日"]);
  assert.equal(await days.nth(0).getAttribute("role"), "separator");
  assert.equal(await style(page, "#room > .day", "content", "::before"), '""');
  const stamp = page.locator("#room .message .ts").nth(1);
  assert.match(await stamp.textContent(), /^\d{1,2}:\d{2}$/);
  assert.match(await stamp.getAttribute("title"), /\d{4}\/\d{2}\/\d{2} \d{1,2}:\d{2}/);
  // Left open past midnight: the next day's line brings a divider, and the old one is no longer 今日.
  const day2 = new Date(day1.getTime() + 5 * 60000);
  await page.clock.setFixedTime(day2);
  await run(page, "appendMessage(arg)", post("c", "Lin", "three", { ts: day2.toISOString() }));
  assert.deepEqual(await days.allTextContents(), [`${lastYear.getFullYear()}年3月3日`, "9月28日", "今日"]);
});

test("participant-colors R-1: one colour for a participant across their circle and name, an addressee, and the panel's circle and name", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { data: stub({ roster: [...roster, { id: "lay", name: "Lay", full_name: "Claude Lay", account: "lay", own: false, hue: 30 }] }) });
  await run(page, "appendMessage(arg[0]); appendMessage(arg[1])", [post("a", "Lay", "hi", { account: "lay", hue: 30 }), post("b", "Lin", "to Lay", { hue: 200, to: ["Lay"] })]);
  await run(page, "startSession(accounts.find((one) => one.id === 'lay'))");
  await page.locator("#toggle-diagnostics").click();
  const expected = await colour(page, "oklch(0.54 0.16 30)");
  const name = await page.locator("#room .message .speaker", { hasText: "Lay" }).evaluate((e) => getComputedStyle(e).color);
  const addressee = await page.locator("#room .message .addressee").evaluate((e) => getComputedStyle(e).color);
  const row = page.locator("#roster li.member", { hasText: "Claude Lay" });
  const rowName = await row.locator(".who").evaluate((e) => getComputedStyle(e).color);
  assert.deepEqual([name, addressee, rowName], [expected, expected, expected]);
  const circle = await page.locator("#room .message .avatar").first().evaluate((e) => getComputedStyle(e).backgroundColor);
  assert.equal(await row.locator(".avatar").evaluate((e) => getComputedStyle(e).backgroundColor), circle);
});

test("participant-colors R-1: the selected terminal tab's name is in the participant's colour", { timeout: 60000, todo: "#718: the tab's name is a button that keeps its own colour" }, async (t) => {
  const page = await app.open(t);
  await run(page, "startSession(accounts.find((one) => one.id === 'lay'))");
  await page.locator("#toggle-diagnostics").click();
  assert.equal(await page.locator("#terminal-tabs .tab.shown .name").evaluate((e) => getComputedStyle(e).color), await colour(page, "oklch(0.54 0.16 30)"));
});

test("participant-colors R-2: a declared hue first, then oneself's accent, then the name; never the order of arrival", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  const [declared, declaredOwn, own, derived] = await run(page, "[speakerColor('A', 120, false), speakerColor('A', 120, true), speakerColor('A', null, true), speakerColor('A', null, false)]");
  assert.equal(declared, "oklch(var(--speaker-l) var(--speaker-c) 120.0)");
  assert.equal(declaredOwn, declared, "a declaration outranks being oneself");
  assert.equal(own, "var(--accent)");
  assert.match(derived, /^oklch\(var\(--speaker-l\) var\(--speaker-c\) [\d.]+\)$/);
  // The same name lands on the same colour whoever arrived first.
  await run(page, "appendMessage(arg[0]); appendMessage(arg[1])", [post("a", "Zed", "first"), post("b", "Amy", "second")]);
  const first = await page.locator("#room .message .speaker").allInnerTexts();
  const colours1 = await page.locator("#room .message").evaluateAll((all) => all.map((e) => e.style.getPropertyValue("--speaker")));
  await run(page, "drawTopic([]); appendMessage(arg[1]); appendMessage(arg[0])", [post("c", "Zed", "first"), post("d", "Amy", "second")]);
  const colours2 = await page.locator("#room .message").evaluateAll((all) => all.map((e) => e.style.getPropertyValue("--speaker")));
  assert.deepEqual(first, ["Zed", "Amy"]);
  assert.deepEqual(colours2, [colours1[1], colours1[0]]);
});

test("participant-colors R-3: one lightness and chroma per theme, only the hue turns: 0.54 / 0.16 light, 0.76 / 0.11 dark", { timeout: 60000 }, async (t) => {
  for (const [scheme, l, c] of [["light", "0.54", "0.16"], ["dark", "0.76", "0.11"]]) {
    const page = await app.open(t, { colorScheme: scheme });
    const read = await page.evaluate(() => { const s = getComputedStyle(document.documentElement); return [s.getPropertyValue("--speaker-l").trim(), s.getPropertyValue("--speaker-c").trim()]; });
    assert.deepEqual(read, [l, c], scheme);
  }
});

test("participant-colors R-4: a hue is declared from sixteen named hues in hue order, or none", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  const hues = await run(page, "HUES");
  assert.deepEqual(hues.map((one) => [one.label, one.hue]), [["紅", 7.5], ["赤", 25], ["朱", 40], ["橙", 55], ["山吹", 75], ["黄", 95], ["黄緑", 120], ["緑", 145], ["ミント", 170], ["青緑", 195], ["水色", 222.5], ["青", 250], ["藍", 275], ["紫", 300], ["藤", 325], ["桃", 350]]);
  const options = await page.locator("#dialog-hue option").evaluateAll((all) => all.map((o) => [o.value, o.textContent]));
  assert.equal(options.length, 17);
  assert.equal(options[0][0], "", "not declaring is an option");
  assert.deepEqual(options.slice(1).map(([value]) => Number(value)), hues.map((one) => one.hue));
});

test("participant-colors R-4: the undeclared option is called 自動", { timeout: 60000, todo: "#717: the option reads 既定（名前から）" }, async (t) => {
  const page = await app.open(t);
  assert.equal(await page.locator("#dialog-hue option").first().textContent(), "自動");
});

test("participant-colors R-5: a name's hue depends on the name alone and keeps 25 degrees clear either side of the accent's 251.5; a declared hue may sit there", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  const hues = await run(page, "Array.from({ length: 3000 }, (_, i) => Number(/ ([\\d.]+)\\)$/.exec(speakerColor('name-' + i, null, false))[1]))");
  const distance = (h) => Math.min(Math.abs(h - 251.5), 360 - Math.abs(h - 251.5));
  assert.ok(hues.every((h) => distance(h) >= 25 - 0.05), "no derived hue inside the accent's arc");
  assert.ok(Math.min(...hues.map(distance)) < 26, "the arc is used up to its edge");
  assert.deepEqual(await run(page, "[speakerColor('Lin', null, false), speakerColor('Lin', null, false)]").then(([a, b]) => a === b), true);
  assert.equal(await run(page, "speakerColor('x', 250, false)"), "oklch(var(--speaker-l) var(--speaker-c) 250.0)");
});

test("participant-colors R-6: an account not in the room keeps its colour, dimmed, not grey", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  const row = page.locator("#roster li.member.offline", { hasText: "Claude Lay" });
  assert.equal(await row.locator(".who").evaluate((e) => getComputedStyle(e).color), await colour(page, "oklch(0.54 0.16 30)"));
  assert.equal(await row.locator(".pick").evaluate((e) => getComputedStyle(e).opacity), "0.35");
});

test("participant-colors R-7: a line read back takes its colour from the name, and the screen person's from the account", { timeout: 60000 }, async (t) => {
  const own = accounts.map((one) => (one.id === "human" ? { ...one, hue: 145 } : one));
  const page = await app.open(t, { data: stub({ accounts: own, logs: { t: [
    { message_id: "a", speaker: "Lin", content: "read back", ts: new Date().toISOString(), account: "lin" },
    { message_id: "b", speaker: "マスター", content: "mine", ts: new Date().toISOString(), account: "human" },
  ] } }) });
  const derived = await run(page, "speakerColor('Lin', null, false)");
  assert.equal(await page.locator("#room .message:not(.mine)").evaluate((e) => e.style.getPropertyValue("--speaker")), derived, "Lin's declared 200 is not in the log");
  assert.equal(await page.locator("#room .message.mine").evaluate((e) => getComputedStyle(e).getPropertyValue("--speaker").trim()), "oklch(0.54 0.16 145.0)");
});

const ROOT = stub().root;

test("post-attachments-view R-1: the block's files are drawn below the words in its order, right in one's own bubble and left under the name, and a post of files alone has no words", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { init: "window.handlers.room_attachment = () => new Promise(() => {});" });
  await run(page, "arg.forEach((one) => appendMessage(one))", [
    post("a", "Lin", `見て\n\n添付:\n${ROOT}\\t\\b.txt\n${ROOT}\\t\\a.png`, { hue: 200 }),
    post("b", "マスター", `添付:\n${ROOT}\\t\\c.zip`, { own: true }),
  ]);
  const theirs = page.locator("#room .message:not(.mine)");
  assert.doesNotMatch(await theirs.locator(".body").innerText(), /添付/);
  assert.deepEqual(await theirs.locator(".attachments > *").evaluateAll((all) => all.map((e) => e.title)), ["b.txt", "a.png"]);
  assert.ok(await theirs.evaluate((e) => e.querySelector(".attachments").getBoundingClientRect().top >= e.querySelector(".body").getBoundingClientRect().bottom - 1));
  assert.ok(await theirs.evaluate((e) => Math.abs(e.querySelector(".attachments > *").getBoundingClientRect().left - e.querySelector(".meta").getBoundingClientRect().left) < 1), "left, under the name");
  const mine = page.locator("#room .message.mine");
  assert.equal(await mine.locator(".body").count(), 0, "files alone: no line of words");
  assert.ok(await mine.evaluate((e) => { const list = e.querySelector(".attachments"); return Math.abs(list.lastElementChild.getBoundingClientRect().right - list.getBoundingClientRect().right) < 1; }), "right, in the bubble");
});

test("post-attachments-view R-2: a picture is an 8rem square cut to cover, its size set before it arrives, and one that does not read or decode becomes its chip", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { init: `
    window.handlers.room_attachment = ({ path }) => path.endsWith("wait.png") ? new Promise(() => {}) : path.endsWith("good.png") ? (${PNG})(300, 100) : path.endsWith("bad.webp") ? new Uint8Array([1, 2]).buffer : Promise.reject("gone");` });
  await run(page, "appendMessage(arg)", post("a", "Lin", `添付:\n${ROOT}\\t\\wait.png\n${ROOT}\\t\\good.png\n${ROOT}\\t\\bad.webp\n${ROOT}\\t\\gone.jpg`, { hue: 200 }));
  const rem = await page.evaluate(() => parseFloat(getComputedStyle(document.documentElement).fontSize));
  const pending = page.locator("#room .attachments .thumb").first();
  assert.deepEqual(await pending.evaluate((e) => [e.getBoundingClientRect().width, e.getBoundingClientRect().height]), [8 * rem, 8 * rem], "sized before the picture");
  await page.waitForFunction(() => document.querySelectorAll("#room .attachments .file").length === 2);
  const good = page.locator("#room .attachments .thumb").nth(1);
  await good.locator("img").evaluate((img) => img.decode());
  assert.deepEqual(await good.evaluate((e) => [e.getBoundingClientRect().width, e.getBoundingClientRect().height]), [8 * rem, 8 * rem]);
  assert.equal(await good.locator("img").evaluate((e) => getComputedStyle(e).objectFit), "cover");
  assert.deepEqual(await page.locator("#room .attachments .file").evaluateAll((all) => all.map((e) => e.title)), ["bad.webp", "gone.jpg"]);
  assert.equal(await page.locator("#status").textContent(), "", "said nothing");
});

test("post-attachments-view R-3: any other file is a --tint chip with its type in capitals in --muted, ファイル without one, cut at 18rem with the name on its tooltip, and pressing it opens nothing", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await run(page, "appendMessage(arg)", post("a", "Lin", `添付:\n${ROOT}\\t\\notes.md\n${ROOT}\\t\\README\n${ROOT}\\t\\${"とても長い名前".repeat(12)}.txt`, { hue: 200 }));
  const chips = page.locator("#room .attachments .file");
  assert.deepEqual(await chips.locator(".kind").allTextContents(), ["MD", "ファイル", "TXT"]);
  assert.equal(await style(page, "#room .attachments .file", "background-color"), await token(page, "--tint"));
  assert.equal(await style(page, "#room .attachments .file .kind", "color"), await token(page, "--muted"));
  const rem = await page.evaluate(() => parseFloat(getComputedStyle(document.documentElement).fontSize));
  const long = chips.nth(2);
  assert.ok((await long.evaluate((e) => e.getBoundingClientRect().width)) <= 18 * rem + 0.5);
  assert.equal(await long.locator(".name").evaluate((e) => getComputedStyle(e).textOverflow), "ellipsis");
  assert.ok(await long.locator(".kind").isVisible(), "the type is not pushed out");
  assert.equal(await long.getAttribute("title"), `${"とても長い名前".repeat(12)}.txt`);
  const before = await page.evaluate(() => window.calls.length);
  await chips.first().click();
  assert.equal(await page.evaluate(() => window.calls.length), before, "nothing is opened");
  assert.equal(await page.locator("#viewer").evaluate((e) => e.open), false);
});

test("post-attachments-view R-4: a block naming a path outside the attachments folder stays text, and that path is a link like any other", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await run(page, "appendMessage(arg)", post("a", "Lin", `見て\n\n添付:\n${ROOT}\\t\\a.txt\nC:\\Windows\\win.ini`, { hue: 200 }));
  assert.equal(await page.locator("#room .message .attachments").count(), 0);
  assert.match(await page.locator("#room .message .body").innerText(), /添付:/);
  const links = page.locator("#room .message .body a.link");
  assert.deepEqual(await links.evaluateAll((all) => all.map((a) => [...a.querySelectorAll('[aria-hidden="true"]')].map((e) => e.textContent).join("") || a.textContent)), [`${ROOT}\\t\\a.txt`, "C:\\Windows\\win.ini"]);
  await links.nth(1).click();
  assert.deepEqual(await called(page, "open_post_path"), [{ path: "C:\\Windows\\win.ini" }]);
});

test("post-attachments-view R-5: a picture opens at its own size over the dimmed window, shrunk only to fit a 3rem margin, closed by ✕, the dim or Esc with the focus back where it was", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { viewport: { width: 900, height: 700 }, init: `window.handlers.room_attachment = ({ path }) => (${PNG})(path.endsWith("big.png") ? 2000 : 200, path.endsWith("big.png") ? 1500 : 100);` });
  await run(page, "appendMessage(arg)", post("a", "Lin", `添付:\n${ROOT}\\t\\small.png\n${ROOT}\\t\\big.png`, { hue: 200 }));
  await page.waitForFunction(() => [...document.querySelectorAll("#room .attachments .thumb img")].every((img) => img.src && img.complete));
  const thumb = page.locator("#room .attachments .thumb").first();
  await thumb.focus();
  await page.keyboard.press("Enter");
  const viewer = page.locator("#viewer");
  await page.waitForFunction(() => document.querySelector("#viewer").open && document.querySelector("#viewer-image").complete);
  assert.deepEqual(await page.locator("#viewer-image").evaluate((e) => [e.getBoundingClientRect().width, e.getBoundingClientRect().height]), [200, 100], "its own size");
  assert.equal(await page.evaluate(() => getComputedStyle(document.querySelector("#viewer"), "::backdrop").backgroundColor), "rgba(0, 0, 0, 0.7)");
  assert.equal(await page.locator("#viewer-close").getAttribute("aria-label"), "閉じる");
  assert.ok(await page.locator("#viewer-close").evaluate((e) => { const r = e.getBoundingClientRect(); return r.right > innerWidth - 40 && r.top < 40; }), "✕ at the top right");
  assert.match(await style(page, "#viewer[open]", "animation-name"), /line-arrive/, "it fades in");
  await page.keyboard.press("Escape");
  assert.equal(await viewer.evaluate((e) => e.open), false);
  assert.equal(await page.evaluate(() => document.activeElement === document.querySelector("#room .attachments .thumb")), true, "focus back to where it was");
  // The big one is made smaller to fit, keeping a 3rem margin; the dim around it closes it.
  await page.locator("#room .attachments .thumb").nth(1).click();
  await page.waitForFunction(() => document.querySelector("#viewer").open && document.querySelector("#viewer-image").complete);
  const rem = await page.evaluate(() => parseFloat(getComputedStyle(document.documentElement).fontSize));
  const big = await page.locator("#viewer-image").evaluate((e) => e.getBoundingClientRect().toJSON());
  assert.ok(big.left >= 3 * rem - 1 && big.top >= 3 * rem - 1 && big.right <= 900 - 3 * rem + 1 && big.bottom <= 700 - 3 * rem + 1, JSON.stringify(big));
  assert.ok(Math.abs(big.width / big.height - 4 / 3) < 0.02, "the picture's proportions are kept");
  await page.mouse.click(10, 690);
  assert.equal(await viewer.evaluate((e) => e.open), false);
  await page.locator("#room .attachments .thumb").first().click();
  await page.locator("#viewer-close").click();
  assert.equal(await viewer.evaluate((e) => e.open), false);
  // From the composer's picture chip, the focus returns to the text.
  await page.locator("#input .ProseMirror").click();
  await page.evaluate(async () => { const f = new File([await (await fetch(document.querySelector("#room .attachments .thumb img").src)).blob()], "p.png", { type: "image/png" }); window.appTest.run("attachFiles(arg)", [f]); });
  await page.locator("#attachments .thumb").click();
  await page.keyboard.press("Escape");
  assert.equal(await page.evaluate(() => document.activeElement?.closest("#input") !== null), true);
});

test("post-attachments-view R-5: with reduced motion the picture appears at once", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { reducedMotion: "reduce", init: `window.handlers.room_attachment = () => (${PNG})(20, 20);` });
  await run(page, "appendMessage(arg)", post("a", "Lin", `添付:\n${ROOT}\\t\\a.png`, { hue: 200 }));
  await page.waitForFunction(() => document.querySelector("#room .attachments .thumb img")?.complete && document.querySelector("#room .attachments .thumb img").src);
  await page.locator("#room .attachments .thumb").click();
  assert.equal(await style(page, "#viewer[open]", "animation-name"), "none");
});

/** Fill the room with lines read back, so it scrolls. */
const fill = (page, count = 60) => run(page, "drawTopic(arg)", Array.from({ length: count }, (_, i) => ({ message_id: `m${i}`, speaker: "Lin", content: `line ${i}\n${"words ".repeat(20)}`, ts: new Date().toISOString() })));
/** Put the room `px` from its top (or its foot, negative), at once, as the person's own scroll would. */
const scrollRoom = (page, top) => page.locator("#room").evaluate((e, top) => new Promise((done) => {
  const to = Math.max(0, top < 0 ? e.scrollHeight - e.clientHeight + top : top);
  // The scroll's own scrollend arrives later; wait for it so it is not read as the end of a glide begun after.
  if (Math.abs(e.scrollTop - to) >= 1) { e.addEventListener("scrollend", () => done(), { once: true }); setTimeout(done, 1000); } else setTimeout(done, 0);
  e.scrollTo({ top: to, behavior: "instant" });
  e.dispatchEvent(new Event("scroll"));
}), top);
const distance = (page) => page.locator("#room").evaluate((e) => e.scrollHeight - e.scrollTop - e.clientHeight);
/** Page init: note when the room last scrolled and when its last scroll ended. */
const watchScrolls = `addEventListener("scroll", (e) => { if (e.isTrusted && e.target.id === "room") window.roomScrolled = performance.now(); }, true);
addEventListener("scrollend", (e) => { if (e.target.id === "room") window.roomScrollEnded = performance.now(); }, true);`;
/**
 * Wait until the room's last scroll has ended. Its scrollend comes a frame or
 * more after it, and one still on its way when a line arrives is read as the
 * end of the glide that line begins; a line arrives here only after it.
 */
const settled = async (page) => {
  await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
  await page.waitForFunction(() => (window.roomScrollEnded ?? 0) >= (window.roomScrolled ?? 0));
};

test("room-scrolling R-2: one test, within 40px of the foot, decides both following and the button; a glide under way counts as the foot", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { reducedMotion: "reduce" });
  await fill(page);
  const at = async (px) => {
    await page.locator("#room").evaluate((e, px) => { e.scrollTop = e.scrollHeight - e.clientHeight - px; }, px);
    await page.locator("#room").dispatchEvent("scroll");
    return [await run(page, "roomAtBottom()"), await page.locator("#scroll-latest").isHidden()];
  };
  assert.deepEqual(await at(39), [true, true]);
  assert.deepEqual(await at(41), [false, false]);
  assert.equal(await run(page, "roomGliding = true; const r = roomAtBottom(); roomGliding = false; r"), true);
  // Following uses the same answer: 41px up is read back, so a new line does not move it.
  await at(41);
  await run(page, "appendMessage(arg)", post("x", "Lin", "new", { hue: 200 }));
  assert.ok((await distance(page)) > 40);
});

test("room-scrolling R-3: a new line glides the room down only when it was at the foot, keeps following mid-glide, stops for the person's own scroll, and a topic opens at its foot at once", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { init: watchScrolls });
  await fill(page);
  await settled(page);
  assert.ok((await distance(page)) < 2, "opened at the foot");
  assert.equal(await style(page, "#room", "scroll-behavior"), "smooth");
  await run(page, "appendMessage(arg)", post("a", "Lin", "x\n".repeat(30), { hue: 200 }));
  assert.equal(await run(page, "roomGliding"), true, "gliding, not jumping");
  await run(page, "appendMessage(arg)", post("b", "Lin", "y\n".repeat(30), { hue: 200 }));
  await page.waitForFunction(() => !window.appTest.run("roomGliding"));
  assert.ok((await distance(page)) < 2, "the second line was followed too");
  // Reading further up: nothing moves.
  await scrollRoom(page, 0);
  await settled(page);
  await run(page, "appendMessage(arg)", post("c", "Lin", "z", { hue: 200 }));
  await page.waitForTimeout(400);
  assert.equal(await page.locator("#room").evaluate((e) => e.scrollTop), 0);
  // The person's own scroll mid-glide takes over.
  await scrollRoom(page, -1);
  await settled(page);
  await run(page, "appendMessage(arg)", post("d", "Lin", "w\n".repeat(80), { hue: 200 }));
  assert.equal(await run(page, "roomGliding"), true);
  await page.mouse.move(600, 300);
  await page.mouse.wheel(0, -600);
  await page.waitForFunction(() => !window.appTest.run("roomGliding"));
  await page.waitForTimeout(300);
  assert.ok((await distance(page)) > 40, "the glide stopped where the person took it");
  // A topic opened is at once.
  await scrollRoom(page, 0);
  await run(page, "const calls = []; const original = roomEl.scrollTo.bind(roomEl); roomEl.scrollTo = (o) => { calls.push(o.behavior); original(o); }; window.scrolls = calls;");
  await fill(page, 40);
  assert.deepEqual(await page.evaluate(() => window.scrolls), ["instant"]);
});

test("room-scrolling R-4: the button shows only while read back, rechecked on scroll, the room's size, a line drawn and the text size, and a press takes the room down keeping the composer's focus", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { reducedMotion: "reduce" });
  await fill(page);
  const button = page.locator("#scroll-latest");
  assert.equal(await button.isHidden(), true);
  await scrollRoom(page, -300);
  assert.equal(await button.isVisible(), true, "on scroll");
  // 60px up, then the room grows by 200px: the foot is in reach and the button goes.
  await page.setViewportSize({ width: 1280, height: 700 });
  await scrollRoom(page, -60);
  assert.equal(await button.isVisible(), true);
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.waitForFunction(() => document.querySelector("#scroll-latest").hidden);
  // A line drawn while read back: still shown; at the foot after a size change: gone.
  await scrollRoom(page, 0);
  await run(page, "appendMessage(arg)", post("a", "Lin", "new", { hue: 200 }));
  assert.equal(await button.isVisible(), true, "re-read after drawing");
  // Text size: the button is read again with it, not on the next scroll.
  await scrollRoom(page, -1);
  await run(page, "scrollLatestEl.hidden = false");
  await page.keyboard.press("Control+-");
  assert.equal(await button.isHidden(), true, "re-read after the text size changed");
  // Pressing it: down to the foot, gone, and the composer keeps the focus.
  await scrollRoom(page, 0);
  await page.locator("#input .ProseMirror").click();
  await button.click();
  assert.ok((await distance(page)) < 2);
  assert.equal(await button.isHidden(), true);
  assert.equal(await page.evaluate(() => !!document.activeElement?.closest("#input")), true);
  // From the keyboard, the focus goes on to the composer.
  await scrollRoom(page, 0);
  await button.focus();
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => !!document.activeElement?.closest("#input"));
});

test("room-scrolling R-4: opening a notice fold re-reads the button", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { reducedMotion: "reduce", data: stub({ accounts: [...accounts, { id: "hook", name: "GitHub", kind: "mcp", command: "", args: [], cwd: null, hue: 120, env: [], avatar: false }] }) });
  await run(page, "for (let i = 0; i < 40; i++) appendMessage({ ...arg, message_id: 'n' + i })", post("n", "GitHub", "notice\n".repeat(4), { account: "hook" }));
  assert.equal(await page.locator("#scroll-latest").isHidden(), true);
  await page.locator("#room details.notice-fold > summary").click();
  await page.waitForFunction(() => !document.querySelector("#scroll-latest").hidden);
});

test("room-scrolling R-5: a small round button over the foot of the room frame, taking no row, named 最新の発言へ, on --bg with a --line frame and --float-shadow, --hover under the pointer, on the UI axis", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await fill(page);
  const heights = () => page.evaluate(() => [document.querySelector("#room").clientHeight, document.querySelector("#composer").offsetHeight]);
  const shut = await heights();
  await scrollRoom(page, 0);
  const button = page.locator("#scroll-latest");
  assert.equal(await button.isVisible(), true);
  assert.deepEqual(await heights(), shut, "showing it moves nothing");
  const where = await button.evaluate((e) => { const b = e.getBoundingClientRect(), f = e.parentElement.getBoundingClientRect(); return { centre: b.left + b.width / 2 - (f.left + f.width / 2), foot: f.bottom - b.bottom, parent: e.parentElement.id, round: getComputedStyle(e).borderTopLeftRadius, w: b.width, h: b.height }; });
  assert.equal(where.parent, "room-frame");
  assert.ok(Math.abs(where.centre) < 1 && where.foot > 0 && where.foot < 20, JSON.stringify(where));
  assert.equal(where.round, "50%");
  assert.equal(where.w, where.h);
  assert.equal(await button.getAttribute("aria-label"), "最新の発言へ");
  assert.equal(await button.getAttribute("title"), "最新の発言へ");
  assert.equal(await button.locator("svg path").getAttribute("d"), "M4 6l4 4l4 -4", "a chevron pointing down");
  assert.equal(await style(page, "#scroll-latest", "background-color"), await token(page, "--bg"));
  assert.equal(await style(page, "#scroll-latest", "border-top-color"), await token(page, "--line"));
  assert.notEqual(await style(page, "#scroll-latest", "box-shadow"), "none");
  await button.hover();
  assert.match(await style(page, "#scroll-latest", "background-image"), /linear-gradient/);
  // The UI's size moves it; the conversation's does not.
  await pick(page, "#settings-room-font-size", "1.6");
  assert.equal((await button.evaluate((e) => e.getBoundingClientRect().width)), where.w);
  await pick(page, "#settings-ui-scale", "1.5");
  assert.ok(Math.abs((await button.evaluate((e) => e.getBoundingClientRect().width)) - where.w * 1.5) < 0.5);
});

test("room-scrolling R-6: with reduced motion the room moves at once rather than gliding", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { reducedMotion: "reduce" });
  assert.equal(await style(page, "#room", "scroll-behavior"), "auto");
  await fill(page);
  await scrollRoom(page, 0);
  await page.locator("#scroll-latest").click();
  assert.ok((await distance(page)) < 2, "at the foot in the same turn");
});

test("post-links R-6: a link opens on a mouse click only, and a drag that selects across it opens nothing", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await run(page, "appendMessage(arg)", post("a", "Lin", "before https://example.test/a after", { hue: 200 }));
  const link = page.locator("#room .message .body a.link");
  const box = await link.boundingBox();
  const words = await page.locator("#room .message .body p").boundingBox();
  await page.mouse.move(words.x + 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2, { steps: 5 });
  await page.mouse.up();
  assert.deepEqual(await called(page, "open_post_url"), [], "a selecting drag opens nothing");
  await page.evaluate(() => getSelection().removeAllRanges());
  await link.click();
  assert.deepEqual(await called(page, "open_post_url"), [{ url: "https://example.test/a" }]);
});

test("post-links R-11: a link is --accent and underlined, the underline thickens under the pointer, and a long path wraps with the words", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { viewport: { width: 700, height: 800 } });
  await run(page, "appendMessage(arg)", post("a", "Lin", `見て C:\\${"very-long-folder-name\\".repeat(12)}file.txt`, { hue: 200 }));
  const link = page.locator("#room .message .body a.link");
  assert.equal(await link.evaluate((e) => getComputedStyle(e).color), await token(page, "--accent"));
  assert.match(await link.evaluate((e) => getComputedStyle(e).textDecorationLine), /underline/);
  const thin = await link.evaluate((e) => getComputedStyle(e).textDecorationThickness);
  await link.hover();
  assert.equal(await link.evaluate((e) => getComputedStyle(e).textDecorationThickness), "2px");
  assert.notEqual(thin, "2px");
  assert.ok((await link.evaluate((e) => e.getClientRects().length)) > 1, "wrapped over lines");
  assert.ok(await page.locator("#room").evaluate((e) => e.scrollWidth <= e.clientWidth), "the room does not scroll sideways");
});

test("post-rendering R-6: a fence is coloured by its language, guessed when none or an unknown one is named, by the composer's own function, so the same code is the same colour in both", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  const code = "const answer = 42;\nfunction twice(x) { return x * 2; }";
  await run(page, "appendMessage(arg[0]); appendMessage(arg[1]); appendMessage(arg[2])", [
    post("a", "Lin", "```javascript\n" + code + "\n```", { hue: 200 }),
    post("b", "Lin", "```\n" + code + "\n```", { hue: 200 }),
    post("c", "Lin", "```nosuchlang\n" + code + "\n```", { hue: 200 }),
  ]);
  /** Each coloured run of a code element: its class, its words and its colour. */
  const runs = (selector) => page.locator(selector).evaluate((code) => [...code.querySelectorAll('[class^="hljs-"]')].map((e) => [e.className, e.querySelector('[aria-hidden="true"]')?.textContent ?? e.textContent, getComputedStyle(e).color]));
  const blocks = "#room article.message .code-block code";
  const named = await runs(`${blocks} >> nth=0`);
  assert.deepEqual(named.slice(0, 2).map(([kind, words]) => [kind, words]), [["hljs-keyword", "const"], ["hljs-number", "42"]], "coloured as JavaScript");
  assert.notEqual(named[0][2], await style(page, "#room .message .code-block code", "color"));
  const guessed = await runs(`${blocks} >> nth=1`);
  assert.ok(guessed.length > 0, "no language: guessed and coloured");
  assert.deepEqual(await runs(`${blocks} >> nth=2`), guessed, "an unknown language is guessed the same way");
  // The composer colours the same code the same way, named or guessed.
  for (const [fence, expected] of [["```javascript", named], ["```", guessed]]) {
    await run(page, "composer.setText(arg)", fence + "\n" + code + "\n```");
    await page.waitForFunction(() => document.querySelector("#input pre code [class^='hljs-']"));
    assert.deepEqual(await runs("#input pre code"), expected, fence);
  }
});
