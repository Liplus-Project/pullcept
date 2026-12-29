// composer and composer-attachments (#676): the input box and what is attached
// to it, in real Edge against the app's own screen with Tauri stubbed.
import assert from "node:assert/strict";
import { test } from "node:test";
import { useApp, run, called, style, token, pick, stub, roster } from "./screen-app.mjs";

const app = useApp();
const editor = "#input .ProseMirror";
const posts = (page) => called(page, "room_post").then((all) => all.map((one) => one.content));
const typed = (page) => run(page, "composer.text()");
const rem = (page) => page.evaluate(() => parseFloat(getComputedStyle(document.documentElement).fontSize));

/** Paste into the editor as the system clipboard would hand it over. */
const paste = (page, { text, files = [] }) => page.locator(editor).evaluate(async (element, { text, files }) => {
  const data = new DataTransfer();
  if (text !== undefined) data.setData("text/plain", text);
  for (const name of files) data.items.add(new File([new Uint8Array([137, 80, 78, 71])], name, { type: name.endsWith(".png") ? "image/png" : "application/octet-stream" }));
  element.dispatchEvent(new ClipboardEvent("paste", { clipboardData: data, bubbles: true, cancelable: true }));
}, { text, files });

test("composer R-1: one rounded box, the text over a row of icon buttons (添付, 宛先) at the left and 送信 at the right; the frame is the box's, and --accent while the text has the focus", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  const layout = await page.locator("#composer-box").evaluate((box) => {
    const at = (selector) => box.querySelector(selector).getBoundingClientRect();
    return {
      children: [...box.children].filter((e) => !e.hidden).map((e) => e.id),
      tools: [...box.querySelector("#composer-tools").querySelectorAll("button")].map((b) => b.id),
      textAbove: at("#input").bottom <= at("#composer-actions").top + 1,
      toolsLeft: at("#composer-tools").left - box.getBoundingClientRect().left < 20,
      sendRight: box.getBoundingClientRect().right - at("#send").right < 20,
      radius: parseFloat(getComputedStyle(box).borderTopLeftRadius),
    };
  });
  assert.deepEqual(layout.children, ["input", "composer-actions"]);
  assert.deepEqual(layout.tools, ["attach", "mention"]);
  assert.ok(layout.textAbove && layout.toolsLeft && layout.sendRight, JSON.stringify(layout));
  assert.ok(layout.radius > 0);
  assert.equal(await style(page, "#composer-box", "border-top-color"), await token(page, "--composer-line"));
  for (const selector of ["#input", editor]) {
    assert.equal(await style(page, selector, "border-top-style"), "none", selector);
    assert.equal(await style(page, selector, "background-color"), "rgba(0, 0, 0, 0)", selector);
  }
  await page.locator(editor).click();
  assert.equal(await style(page, "#composer-box", "border-top-color"), await token(page, "--accent"));
});

test("composer R-2: 宛先 types @ at the caret, with a space before it against a word, opens the same list @ does, and leaves the focus in the text", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { data: stub({ roster: [...roster, { id: "lay", name: "Lay", account: "lay", own: false, hue: 30 }] }) });
  await page.locator(editor).click();
  await page.keyboard.type("こんにちは");
  await page.locator("#mention").click();
  assert.equal(await typed(page), "こんにちは @");
  assert.equal(await page.evaluate(() => !!document.activeElement?.closest("#input")), true, "the focus stayed");
  const fromButton = await page.locator("#mention-list li").allTextContents();
  assert.deepEqual([...fromButton].sort(), ["Lay", "Lin"]);
  await page.keyboard.press("Enter");
  assert.equal(await typed(page), `こんにちは @${fromButton[0]} `);
  assert.deepEqual(await posts(page), [], "Enter picked, it did not send");
  // After a space, no second space; the list is the one @ opens.
  await page.locator("#mention").click();
  assert.equal(await typed(page), `こんにちは @${fromButton[0]} @`);
  await page.keyboard.press("Escape");
  await page.keyboard.press("Backspace");
  await page.keyboard.type("@");
  assert.deepEqual(await page.locator("#mention-list li").allTextContents(), fromButton, "the list @ opens");
});

/** Each key hint: whole on the one line, dropped below it, or cut. */
const hints = (page) => page.locator("#composer-keys").evaluate((e) => {
  const box = e.getBoundingClientRect();
  return [...e.children].map((one) => { const r = one.getBoundingClientRect(); return r.top >= box.top - 0.5 && r.bottom <= box.bottom + 0.5 && r.right <= box.right + 0.5 ? "whole" : r.top >= box.bottom - 0.5 ? "dropped" : "cut"; });
});

test("composer R-3: the keys are small in --muted between the buttons on one line, dropped whole from the end as the room narrows; the placeholder is drawn outside the editor only while it is one empty line", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { data: stub({ panels: { history: false, participants: false } }) });
  const keys = page.locator("#composer-keys");
  assert.deepEqual(await keys.locator(":scope > span").allTextContents(), ["@ 宛先", "Enter 送信", "Shift+Enter 改行"]);
  assert.equal(await keys.evaluate((e) => getComputedStyle(e).color), await token(page, "--muted"));
  assert.ok(parseFloat(await style(page, "#composer-keys", "font-size")) < parseFloat(await style(page, "#send", "font-size")));
  assert.ok(await page.evaluate(() => { const k = document.querySelector("#composer-keys").getBoundingClientRect(); return k.left > document.querySelector("#mention").getBoundingClientRect().right && k.right < document.querySelector("#send").getBoundingClientRect().left; }));
  assert.deepEqual(await hints(page), ["whole", "whole", "whole"]);
  const seen = new Set();
  for (let width = 700; width >= 220; width -= 20) {
    await page.setViewportSize({ width, height: 800 });
    const now = await hints(page);
    assert.ok(!now.includes("cut"), `${width}: ${now}`);
    assert.ok(now.indexOf("dropped") < 0 || now.slice(now.indexOf("dropped")).every((one) => one === "dropped"), `${width}: dropped from the end: ${now}`);
    seen.add(now.join());
  }
  assert.deepEqual([...seen], ["whole,whole,whole", "whole,whole,dropped", "whole,dropped,dropped"], "one at a time");
  await page.setViewportSize({ width: 1280, height: 900 });
  // The placeholder.
  const input = page.locator("#input");
  assert.equal(await input.getAttribute("data-placeholder"), "部屋に発言する");
  assert.equal(await input.evaluate((e) => e.hasAttribute("data-empty")), true);
  assert.equal(await style(page, "#input", "content", "::before"), '"部屋に発言する"');
  assert.equal(await page.locator(editor).getAttribute("placeholder"), null, "drawn by the element outside the editor");
  await page.locator(editor).click();
  await page.keyboard.type("x");
  assert.equal(await input.evaluate((e) => e.hasAttribute("data-empty")), false);
  await page.keyboard.press("Backspace");
  await page.keyboard.press("Shift+Enter");
  assert.equal(await input.evaluate((e) => e.hasAttribute("data-empty")), false, "two empty lines are not one empty line");
});

test("composer R-3: a hint wider than the room left for the keys is dropped too, not cut", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { viewport: { width: 420, height: 800 } });
  assert.ok(!(await hints(page)).includes("cut"), String(await hints(page)));
});

/** Home, pressed again until the editor's own caret is at the line start: one
 *  pressed right after typing can be undone by the editor (#820). */
const home = async (page) => {
  for (let press = 0; press < 10; press += 1) {
    await page.keyboard.press("Home");
    const there = await page.waitForFunction((selector) => document.querySelector(selector).editor.state.selection.$from.parentOffset === 0, editor, { timeout: 500 })
      .then(() => true, (error) => { if (error.name === "TimeoutError") return false; throw error; });
    if (there) return;
  }
  assert.fail("the caret did not reach the start of the line after 10 presses of Home");
};

test("composer R-4: three backticks at the start of a line make that line a code block as the third is typed, taking what follows it, monospace and wrapped inside, the room's face outside", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await page.locator(editor).click();
  await page.keyboard.type("before");
  await page.keyboard.press("Shift+Enter");
  await page.keyboard.type("tail");
  await home(page);
  await page.keyboard.type("``");
  assert.equal(await page.locator("#input .code-block").count(), 0, "two are only backticks");
  await page.keyboard.type("`");
  assert.equal(await page.locator("#input .code-block").count(), 1);
  assert.equal(await page.locator("#input .code-block pre").textContent(), "tail", "the backticks went; the rest of the line is the code");
  assert.equal(await typed(page), "before\n```\ntail\n```");
  assert.match(await style(page, "#input .code-block pre", "font-family"), /monospace/);
  assert.equal(await style(page, "#input .code-block pre", "white-space"), "pre-wrap");
  assert.equal(await style(page, "#input p", "font-family"), await style(page, "#room", "font-family"));
});

test("composer R-7: Enter sends in a code block and on an empty line alike, but not while an IME is composing nor while the @ list is open", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { data: stub({ roster: [...roster, { id: "lay", name: "Lay", account: "lay", own: false, hue: 30 }] }) });
  await page.locator(editor).click();
  await page.keyboard.type("```");
  await page.keyboard.type("let a = 1;");
  await page.keyboard.press("Enter");
  assert.deepEqual(await posts(page), ["```\nlet a = 1;\n```"], "from inside the block");
  await page.keyboard.type("words");
  await page.keyboard.press("Shift+Enter");
  await page.keyboard.press("Enter");
  assert.deepEqual((await posts(page))[1], "words", "from the empty line under them");
  await page.keyboard.type("変換中");
  await page.locator(editor).evaluate((e) => e.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", isComposing: true, bubbles: true, cancelable: true })));
  assert.equal((await posts(page)).length, 2, "the IME's Enter is the conversion's");
  await run(page, "composer.setText('変換中')");
  await page.keyboard.type(" @L");
  assert.equal(await page.locator("#mention-list").isVisible(), true);
  const first = await page.locator("#mention-list li").first().textContent();
  await page.keyboard.press("Enter");
  assert.equal((await posts(page)).length, 2, "the list's Enter picks");
  assert.equal(await typed(page), `変換中 @${first} `);
});

test("composer R-10: Ctrl+Z and Ctrl+Y / Ctrl+Shift+Z go through the editor's history, which does not hold what sending and putting back did", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { init: "window.handlers.room_post = () => window.refuse ? { delivered: false, message_id: null, missed: [] } : { delivered: true, message_id: 'x', missed: [] };" });
  await page.locator(editor).click();
  await page.keyboard.type("one");
  await page.waitForTimeout(600);
  await page.keyboard.type(" two");
  await page.keyboard.press("Control+z");
  assert.equal(await typed(page), "one");
  await page.keyboard.press("Control+y");
  assert.equal(await typed(page), "one two");
  await page.keyboard.press("Control+z");
  await page.keyboard.press("Control+Shift+z");
  assert.equal(await typed(page), "one two");
  // Sent: the box empties, and undo does not bring the sent text back.
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => window.calls.some((c) => c.cmd === "room_post"));
  assert.equal(await typed(page), "");
  await page.keyboard.press("Control+z");
  assert.equal(await typed(page), "", "the send is not on the history");
  // Refused: the text is put back, and undo does not take it away again.
  await page.evaluate(() => { window.refuse = true; });
  await page.keyboard.type("again");
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => window.calls.filter((c) => c.cmd === "room_post").length === 2);
  assert.equal(await typed(page), "again");
  await page.keyboard.press("Control+z");
  assert.notEqual(await typed(page), "", "the putting back is not on the history either");
});

test("composer R-11: the box is two lines high empty, grows as it is written, scrolls inside past 40% of the window, and has no grip", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { viewport: { width: 1280, height: 800 } });
  const height = () => page.locator(editor).evaluate((e) => e.getBoundingClientRect().height);
  const line = parseFloat(await style(page, editor, "line-height"));
  assert.ok(Math.abs((await height()) - 2 * line) < 1, "two lines");
  await run(page, "composer.setText(arg)", "1\n2\n3\n4");
  assert.ok(Math.abs((await height()) - 4 * line) < 1, "grows");
  await run(page, "composer.setText(arg)", Array.from({ length: 60 }, (_, i) => String(i)).join("\n"));
  assert.ok(Math.abs((await height()) - 800 * 0.4) < 1, "stops at 40% of the window");
  assert.ok(await page.locator(editor).evaluate((e) => e.scrollHeight > e.clientHeight && getComputedStyle(e).overflowY === "auto"));
  for (const selector of ["#input", editor, "#composer-box"]) assert.equal(await style(page, selector, "resize"), "none", selector);
});

test("composer R-12: the text follows the conversation's size; the row of buttons and the @ list follow the UI's", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { data: stub({ roster: [...roster, { id: "lay", name: "Lay", account: "lay", own: false, hue: 30 }] }) });
  const sizes = () => page.evaluate(() => ["#input", "#composer-keys", "#mention-list", "#send svg"].map((s) => { const e = document.querySelector(s); return s.endsWith("svg") ? e.getBoundingClientRect().width : parseFloat(getComputedStyle(e).fontSize); }));
  const [text, keys, list, send] = await sizes();
  await pick(page, "#settings-room-font-size", "1.4");
  const after = await sizes();
  assert.ok(Math.abs(after[0] / text - 1.4) < 0.01, "the text grew with the conversation");
  assert.deepEqual(after.slice(1), [keys, list, send], "the rest did not");
  await pick(page, "#settings-ui-scale", "1.2");
  const scaled = await sizes();
  assert.ok(Math.abs(scaled[0] - after[0]) < 0.05, "the text is not on the UI's axis");
  assert.ok(Math.abs(scaled[1] / keys - 1.2) < 0.01 && Math.abs(scaled[2] / list - 1.2) < 0.01 && Math.abs(scaled[3] / send - 1.2) < 0.02);
});

test("composer-attachments R-1: 添付 opens the system's file window for any number of files; Ctrl+V makes chips only of a clipboard holding files and no text, and pastes the text otherwise", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  const button = page.locator("#composer-tools > button").first();
  assert.equal(await button.getAttribute("id"), "attach");
  assert.equal(await button.getAttribute("aria-label"), "添付");
  const [chooser] = await Promise.all([page.waitForEvent("filechooser"), button.click()]);
  assert.equal(chooser.isMultiple(), true);
  await chooser.setFiles([{ name: "a.txt", mimeType: "text/plain", buffer: Buffer.from("a") }, { name: "b.md", mimeType: "text/markdown", buffer: Buffer.from("b") }]);
  assert.deepEqual(await page.locator("#attachments li").allTextContents(), ["a.txt", "b.md"]);
  await page.locator(editor).click();
  await paste(page, { files: ["c.zip"] });
  assert.deepEqual(await page.locator("#attachments li").allTextContents(), ["a.txt", "b.md", "c.zip"]);
  await paste(page, { text: "表の文字", files: ["picture-of-the-table.png"] });
  assert.equal(await page.locator("#attachments li").count(), 3, "files beside text: the text is the paste");
  assert.equal(await typed(page), "表の文字");
});

test("composer-attachments R-3: a chip above the text per file, --tint with an outline ✕ (外す) that only the pointer shades, cut at 18rem keeping the ✕, the name on the tooltip, on the UI's axis", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  const long = `${"長いファイル名".repeat(10)}.txt`;
  await run(page, "attachPaths(arg)", ["D:\\a.txt", `D:\\${long}`]);
  const chips = page.locator("#attachments li");
  assert.ok(await page.evaluate(() => document.querySelector("#attachments").getBoundingClientRect().bottom <= document.querySelector("#input").getBoundingClientRect().top + 1));
  assert.equal(await chips.first().evaluate((e) => getComputedStyle(e).backgroundColor), await token(page, "--tint"));
  const remove = chips.first().locator("button");
  assert.equal(await remove.getAttribute("title"), "外す");
  assert.equal(await remove.getAttribute("aria-label"), "a.txt を外す");
  assert.equal(await remove.evaluate((e) => [getComputedStyle(e).borderTopStyle, getComputedStyle(e).backgroundColor].join()), "none,rgba(0, 0, 0, 0)");
  assert.equal(await remove.locator("svg").evaluate((e) => getComputedStyle(e).fill), "none", "a line drawing");
  await remove.hover();
  assert.equal(await remove.evaluate((e) => getComputedStyle(e).backgroundColor), await token(page, "--hover"));
  const r = await rem(page);
  const cut = chips.nth(1);
  assert.ok((await cut.evaluate((e) => e.getBoundingClientRect().width)) <= 18 * r + 0.5);
  assert.equal(await cut.locator(".name").evaluate((e) => getComputedStyle(e).textOverflow), "ellipsis");
  assert.ok(await cut.evaluate((e) => e.querySelector("button").getBoundingClientRect().right <= e.getBoundingClientRect().right + 0.5), "the ✕ is not pushed out");
  assert.equal(await cut.locator(".name").getAttribute("title"), long);
  const size = () => chips.first().evaluate((e) => parseFloat(getComputedStyle(e).fontSize));
  const before = await size();
  await pick(page, "#settings-room-font-size", "1.6");
  assert.equal(await size(), before, "not the conversation's size");
  await pick(page, "#settings-ui-scale", "1.5");
  assert.ok(Math.abs((await size()) / before - 1.5) < 0.01, "the UI's");
  await remove.click();
  assert.deepEqual(await chips.locator(".name").allTextContents(), [long]);
});

test("composer-attachments R-4: a picture picked or pasted is a 3.5rem square with its ✕ on a round ground at the corner, named on its tooltip and to the reader, opening the larger view; a dropped one stays a name", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  const png = await page.evaluate(async () => { const c = document.createElement("canvas"); c.width = 30; c.height = 20; c.getContext("2d").fillRect(0, 0, 30, 20); return [...new Uint8Array(await (await new Promise((r) => c.toBlob(r, "image/png"))).arrayBuffer())]; });
  const [chooser] = await Promise.all([page.waitForEvent("filechooser"), page.locator("#attach").click()]);
  await chooser.setFiles([{ name: "shot.png", mimeType: "image/png", buffer: Buffer.from(png) }]);
  await page.locator(editor).click();
  await paste(page, { files: ["pasted.png"] });
  await run(page, "attachPaths(arg)", ["D:\\dropped.webp"]);
  const chips = page.locator("#attachments li");
  assert.deepEqual(await chips.evaluateAll((all) => all.map((e) => e.classList.contains("image"))), [true, true, false]);
  const r = await rem(page);
  const thumb = chips.first().locator(".thumb");
  assert.deepEqual(await thumb.evaluate((e) => [e.getBoundingClientRect().width, e.getBoundingClientRect().height]), [3.5 * r, 3.5 * r]);
  assert.equal(await thumb.locator("img").evaluate((e) => getComputedStyle(e).objectFit), "cover");
  assert.equal(await thumb.getAttribute("title"), "shot.png");
  assert.equal(await thumb.getAttribute("aria-label"), "shot.png を大きく見る");
  const corner = await chips.first().evaluate((e) => { const t = e.querySelector(".thumb").getBoundingClientRect(), x = e.querySelector(".thumb + button").getBoundingClientRect(); return { right: t.right - x.right, top: x.top - t.top, round: getComputedStyle(e.querySelector(".thumb + button")).borderTopLeftRadius, ground: getComputedStyle(e.querySelector(".thumb + button")).backgroundColor }; });
  assert.ok(corner.right >= 0 && corner.right < 8 && corner.top >= 0 && corner.top < 8, JSON.stringify(corner));
  assert.equal(corner.round, "999px");
  assert.equal(corner.ground, await token(page, "--bg"));
  assert.equal(await chips.nth(2).locator(".name").textContent(), "dropped.webp");
  await thumb.click();
  assert.equal(await page.locator("#viewer").evaluate((e) => e.open), true);
  assert.equal(await page.locator("#viewer-image").getAttribute("alt"), "shot.png");
  await page.keyboard.press("Escape");
  await chips.first().locator(".thumb + button").click();
  assert.equal(await page.locator("#viewer").evaluate((e) => e.open), false, "✕ only removes");
  assert.equal(await chips.count(), 2);
});

test("composer-attachments R-5: 添付 and ✕ do not take the focus, and the text has it back after the file window and after a drop", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await page.locator(editor).click();
  await page.keyboard.type("書きかけ");
  const [chooser] = await Promise.all([page.waitForEvent("filechooser"), page.locator("#attach").click()]);
  assert.equal(await page.evaluate(() => !!document.activeElement?.closest("#input")), true, "the press did not take it");
  await chooser.setFiles([{ name: "a.txt", mimeType: "text/plain", buffer: Buffer.from("a") }]);
  await page.waitForFunction(() => !!document.activeElement?.closest("#input"));
  await page.locator("#attachments li button").click();
  assert.equal(await page.evaluate(() => !!document.activeElement?.closest("#input")), true, "✕ did not take it");
  // A drop on the composer: the text has the focus afterwards.
  await page.locator("#settings-close").focus();
  const box = await page.locator("#composer").boundingBox();
  await page.evaluate((position) => window.emitEvent("tauri://drag-drop", { paths: ["D:\\dropped.txt"], position }), { x: box.x + 10, y: box.y + 10 });
  assert.deepEqual(await page.locator("#attachments li").allTextContents(), ["dropped.txt"]);
  await page.waitForFunction(() => !!document.activeElement?.closest("#input"));
  assert.equal(await typed(page), "書きかけ");
});

test("composer-attachments R-6: sent, the chips are gone and the paths follow the words; a post that fails to go puts the words and the chips back", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { init: "window.handlers.room_attach_path = ({ topicId, path }) => ['C:', 'saved', topicId, path.split(String.fromCharCode(92)).pop()].join(String.fromCharCode(92)); window.handlers.room_post = () => { if (window.fail) throw 'offline'; return { delivered: true, message_id: 'x', missed: [] }; };" });
  await run(page, "attachPaths(arg)", ["D:\\a.txt", "D:\\b.png"]);
  await page.locator(editor).click();
  await page.keyboard.type("見て");
  await page.evaluate(() => { window.fail = true; });
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => document.querySelector("#status").textContent.includes("発言を送れませんでした"));
  assert.equal(await typed(page), "見て");
  assert.deepEqual(await page.locator("#attachments li").evaluateAll((all) => all.map((e) => e.textContent)), ["a.txt", "b.png"]);
  await page.evaluate(() => { window.fail = false; });
  await page.locator(editor).click();
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => window.calls.filter((c) => c.cmd === "room_post").length === 2);
  assert.equal((await posts(page))[1], "見て\n\n添付:\nC:\\saved\\t\\a.txt\nC:\\saved\\t\\b.png");
  assert.equal(await page.locator("#attachments li").count(), 0);
  assert.equal(await page.locator("#attachments").isHidden(), true);
});
