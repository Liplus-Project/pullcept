// The account form and the person at the screen (#675), in real Edge against
// the app's own screen with Tauri stubbed.
import assert from "node:assert/strict";
import { test } from "node:test";
import { useApp, run, called, stub, accounts, roster } from "./screen-app.mjs";

const app = useApp();
const timeout = 60000;
const [human, lin, lay] = accounts;
const open = (page, id) => run(page, "openAccountDialog(accounts.find((one) => one.id === arg) ?? null)", id ?? "");
const tab = (page, name) => page.locator(`[data-section-tab="${name}"]`).click();
const tabs = (page) => page.locator("[data-section-tab]").evaluateAll((all) => all.filter((e) => !e.hidden).map((e) => e.dataset.sectionTab));
const shown = (page, id) => page.locator(`#${id}`).evaluate((e) => e.open);
const text = (page, id) => page.locator(`#${id}`).textContent();
const list = (page) => run(page, "JSON.parse(JSON.stringify(accounts))");
const saves = async (page) => (await called(page, "save_config")).length;
const settled = (page) => page.waitForFunction(() => !document.querySelector("#account-form").inert);
/** Press 保存 and wait for the form to take it or say why not. */
async function commit(page) {
  await page.locator("#dialog-commit").click();
  await settled(page);
}
/** 保存, and the config it was answered with. */
async function saved(page) {
  const before = await saves(page);
  await commit(page);
  assert.equal(await text(page, "dialog-error"), "");
  assert.equal(await saves(page), before + 1);
  return list(page);
}
/** 保存 refused: the reason is on the form, and nothing was saved or changed. */
async function refused(page, reason) {
  const [before, was] = [await saves(page), await list(page)];
  await commit(page);
  assert.match(await text(page, "dialog-error"), reason);
  assert.equal(await shown(page, "account-dialog"), true);
  assert.equal(await saves(page), before);
  assert.deepEqual(await list(page), was);
}

test("claude-character R-5 and R-7: the character is an account's field, refused beside a --settings of its own, and an admin has none", { timeout }, async (t) => {
  const page = await app.open(t);
  await open(page, "lin");
  await tab(page, "character");
  await page.locator("#dialog-character").fill("character_Lin");
  for (const own of ["--model opus --settings mine.json", "--settings=mine.json"]) {
    await tab(page, "launch");
    await page.locator("#dialog-options").fill(own);
    await refused(page, /--settings とキャラクターは同じ設定を指します/);
  }
  await page.locator("#dialog-options").fill("--model opus");
  assert.equal((await saved(page))[1].character, "character_Lin");
  // Either alone is accepted.
  await page.locator("#dialog-options").fill("--settings mine.json");
  await tab(page, "character");
  await page.locator("#dialog-character").fill("");
  const own = (await saved(page))[1];
  assert.deepEqual([own.character, own.args], [null, ["--settings", "mine.json"]]);
  await page.locator("#dialog-cancel").click();

  await open(page, "human");
  assert.deepEqual(await tabs(page), ["basic"]);
  assert.equal(await page.locator("#dialog-character").isVisible(), false);
  await page.locator("#dialog-cancel").click();
  // An account turned into a person keeps none of what it had.
  await open(page, "lay");
  await tab(page, "character");
  await page.locator("#dialog-character").fill("character_Lay");
  await tab(page, "basic");
  await page.locator("#dialog-kind").selectOption("admin");
  assert.deepEqual(await tabs(page), ["basic"]);
  assert.equal((await saved(page))[2].character, null);
});

const characterFiles = `
  window.opened = [];
  window.wearers = [];
  window.handlers.open_character_file = (place) => {
    window.opened.push([place.kind, place.cwd, place.name]);
    const missing = place.name === "new";
    return { body: missing ? "" : "body of " + [place.kind, place.cwd, place.name].join(" "), exists: !missing, folder_exists: true,
      path: place.cwd + "/" + place.name + ".md", stamp: "first", name_in_file: null, crlf: false, bom: false };
  };
  window.handlers.character_file_wearers = () => window.wearers;
  window.handlers.save_character_file = (args) => ({ written: true, opened: { body: args.body, exists: true, folder_exists: true, path: "saved.md", stamp: "second", name_in_file: null, crlf: false, bom: false } });
`;

test("character-file R-2: the file is read on opening and whenever its place changes, an unsaved edit is kept until 読み直す, and a save with the place moved is stopped", { timeout }, async (t) => {
  const page = await app.open(t, { data: stub({ accounts: [human, { ...lin, character: "one" }, lay] }), init: characterFiles });
  const body = page.locator("#dialog-character-body");
  const holds = (value) => page.waitForFunction((value) => document.querySelector("#dialog-character-body").value === value, value);
  const opened = () => page.evaluate(() => window.opened.length);
  await open(page, "lin");
  await holds("body of claude_code D:/work one");
  await tab(page, "character");
  assert.equal(await body.isEnabled(), true);
  assert.equal(await text(page, "dialog-character-path"), "D:/work/one.md");

  await page.locator("#dialog-character").fill("two");
  await holds("body of claude_code D:/work two");
  await tab(page, "launch");
  await page.locator("#dialog-cwd").fill("D:/other");
  await holds("body of claude_code D:/other two");
  await tab(page, "basic");
  await page.locator("#dialog-kind").selectOption("codex_cli");
  await holds("body of codex_cli D:/other two");
  await page.locator("#dialog-kind").selectOption("claude_code");
  await holds("body of claude_code D:/other two");

  // A file that is not there opens empty, and says so.
  await tab(page, "character");
  await page.locator("#dialog-character").fill("new");
  await page.waitForFunction(() => /まだありません/.test(document.querySelector("#dialog-character-notice").textContent));
  assert.deepEqual([await body.inputValue(), await body.isEnabled()], ["", true]);
  // No name, no file: the field cannot be used, and says what to write.
  await page.locator("#dialog-character").fill("");
  await page.waitForFunction(() => document.querySelector("#dialog-character-body").disabled);
  assert.match(await text(page, "dialog-character-notice"), /名前を書くと/);

  await page.locator("#dialog-character").fill("one");
  await holds("body of claude_code D:/other one");
  await body.fill("written, not saved");
  const reads = await opened();
  await page.locator("#dialog-character").fill("two");
  await page.locator("#dialog-character-reload").waitFor();
  assert.match(await text(page, "dialog-character-notice"), /変更は捨てられます/);
  assert.deepEqual([await body.inputValue(), await opened()], ["written, not saved", reads]);
  await refused(page, /場所が変わりました/);
  assert.equal((await called(page, "save_character_file")).length, 0);
  await page.locator("#dialog-character-reload").click();
  await holds("body of claude_code D:/other two");
  assert.equal(await page.locator("#dialog-character-reload").isVisible(), false);
});

test("character-file R-4 and R-10: a file others wear names them and is written at the second 保存; the form says it takes effect from the next launch", { timeout }, async (t) => {
  const page = await app.open(t, { data: stub({ accounts: [human, { ...lin, character: "one" }, { ...lay, character: "one" }] }), init: characterFiles });
  await page.evaluate(() => { window.wearers = ["Claude Lay"]; });
  await open(page, "lin");
  await tab(page, "character");
  const body = page.locator("#dialog-character-body");
  await page.waitForFunction(() => !document.querySelector("#dialog-character-body").disabled);
  await body.fill("first");
  await refused(page, /「Claude Lay」 のキャラクターでもあります.*もう一度「保存」/);
  // What was asked about was the first body: another one is asked about again.
  await body.fill("second");
  await refused(page, /「Claude Lay」/);
  assert.deepEqual(await called(page, "save_character_file"), []);
  await saved(page);
  assert.deepEqual((await called(page, "save_character_file")).map((one) => one.body), ["second"]);
  const [asked] = await called(page, "character_file_wearers");
  assert.deepEqual(asked.others.map((one) => one.name), ["マスター", "Claude Lay"]);

  const hint = page.locator("#dialog-character-file", { has: body }).getByText("次の起動から");
  assert.equal(await hint.isVisible(), true);
  assert.ok((await hint.boundingBox()).y >= (await body.boundingBox()).y + (await body.boundingBox()).height);
});

test("launch-options R-5: the line that would run stands under the options, folded under 起動コマンドの詳細, whole and wrapped when opened, and holds still while the name is edited", { timeout }, async (t) => {
  const page = await app.open(t, { init: `window.handlers.preview_launch_args = (args) => ({ args: [...args.args, "--approve", "server_" + args.accountId, JSON.stringify(args).includes("Renamed") ? "named" : "unnamed"] });` });
  await open(page, "lin");
  await tab(page, "launch");
  const preview = page.locator("#dialog-preview");
  const long = Array.from({ length: 60 }, (_, i) => `--option-${i}`).join(" ");
  await page.locator("#dialog-options").fill(long);
  await page.waitForFunction(() => document.querySelector("#dialog-preview").textContent.includes("--option-59"));
  const line = await preview.textContent();
  assert.equal(line.trim(), `claude ${long} --approve server_lin unnamed`);
  // Folded by default (#779), under a heading that says what opens.
  const fold = page.locator("#dialog-preview-fold");
  assert.equal(await fold.evaluate((e) => e.open), false);
  assert.equal(await preview.isVisible(), false);
  assert.equal((await fold.locator("summary").textContent()).trim(), "起動コマンドの詳細");
  await fold.locator("summary").click();
  assert.equal(await preview.isVisible(), true);
  const drawn = await preview.evaluate((e) => ({ cutX: e.scrollWidth > e.clientWidth + 1, cutY: e.scrollHeight > e.clientHeight + 1, rows: new Set([...(() => { const r = document.createRange(); r.selectNodeContents(e); return r.getClientRects(); })()].map((r) => Math.round(r.top))).size }));
  assert.deepEqual([drawn.cutX, drawn.cutY, drawn.rows > 1], [false, false, true]);
  const [options, box] = [await page.locator("#dialog-options").boundingBox(), await preview.boundingBox()];
  assert.ok(box.y >= options.y + options.height && box.y - options.y - options.height < 200);

  await tab(page, "basic");
  await page.locator("#dialog-name").fill("Renamed");
  await page.locator("#dialog-nickname").fill("Renamed");
  await tab(page, "launch");
  await run(page, "new Promise((done) => setTimeout(done, 400))");
  assert.equal(await preview.textContent(), line);
  // Nor when another field draws it again under the new name.
  await page.locator("#dialog-options").fill("--other");
  await page.waitForFunction(() => !document.querySelector("#dialog-preview").textContent.includes("--option-59"));
  await page.locator("#dialog-options").fill(long);
  await page.waitForFunction(() => document.querySelector("#dialog-preview").textContent.includes("--option-59"));
  assert.equal(await preview.textContent(), line);
});

test("launch-field-check R-5: while the fields of a launched kind are written, the form says what a launch would do with each, and saves them", { timeout }, async (t) => {
  // The app's own judgment, on the one character this test writes.
  const page = await app.open(t, { init: `window.handlers.launch_field_report = (args) => {
    const clean = (value) => !String(value ?? "").includes("&");
    return { character: clean(args.character), options: clean(args.options), command: clean(args.command), resume: clean(args.resume) };
  };` });
  const notice = async (expected) => {
    await page.waitForFunction((expected) => document.querySelector("#dialog-notice").textContent.split("\n").filter(Boolean).length === expected.length, expected);
    const lines = (await text(page, "dialog-notice")).split("\n").filter(Boolean);
    expected.forEach((one, at) => assert.match(lines[at], one));
  };
  await open(page, "lin");
  await page.locator("#dialog-kind").selectOption("cli");
  await notice([]);
  await tab(page, "character");
  await page.locator("#dialog-character").fill("a&b");
  await notice([/キャラクターを指定せず、作業ディレクトリの既定で立ちます/]);
  await tab(page, "launch");
  await page.locator("#dialog-options").fill("--x a&b");
  await notice([/既定で立ちます/, /この欄を丸ごと載せずに起動します/]);
  await page.locator("#dialog-cli-command").fill("a&b.exe");
  await notice([/既定で立ちます/, /丸ごと載せず/, /このままでは起動できません/]);
  await page.locator("#dialog-resume").fill("cli --resume a&b");
  await notice([/既定で立ちます/, /丸ごと載せず/, /起動できません/, /このトピックが持つセッションへは戻れません/]);
  const now = (await saved(page))[1];
  assert.deepEqual([now.character, now.args, now.command, now.resume_command], ["a&b", ["--x", "a&b"], "a&b.exe", "cli --resume a&b"]);
  // A person is not launched: nothing is said of them.
  await tab(page, "basic");
  await page.locator("#dialog-kind").selectOption("admin");
  assert.equal(await page.locator("#dialog-notice").isVisible(), false);
});

test("working-directory R-1 to R-3: the directory is the account's own, edited in its form; a new form shows home to be saved; without one the launch is refused and the form opened", { timeout }, async (t) => {
  const page = await app.open(t, { data: stub({ accounts: [human, lin, { ...lay, cwd: null }] }) });
  const cwd = page.locator("#dialog-cwd");
  const reveal = async () => { for (const name of await tabs(page)) { await tab(page, name); if (await cwd.isVisible()) return; } assert.fail("no directory field"); };
  await open(page, "lin");
  await reveal();
  assert.equal(await cwd.inputValue(), "D:/work");
  await cwd.fill("D:/moved");
  assert.deepEqual((await saved(page)).map((one) => one.cwd), [null, "D:/moved", null]);
  await page.locator("#dialog-cancel").click();

  await page.locator('#roster .member', { hasText: "Claude Lay" }).locator("button.start").click();
  await page.waitForFunction(() => document.querySelector("#account-dialog").open);
  assert.match(await text(page, "status"), /「Lay」に作業ディレクトリがありません/);
  assert.equal(await page.locator("#dialog-name").inputValue(), "Claude Lay");
  assert.equal(await cwd.inputValue(), "");
  assert.deepEqual(await called(page, "start_session"), []);
  await page.locator("#dialog-cancel").click();

  await page.locator("#account-new").click();
  await reveal();
  assert.equal(await cwd.inputValue(), "C:/Users/test");
  assert.equal((await list(page)).length, 3);
  assert.equal((await saved(page)).at(-1).cwd, "C:/Users/test");
});

test("accounts R-4: who is at this screen is the admin localStorage names, else the first, else one made from the name and colour kept there", { timeout }, async (t) => {
  const other = { ...human, id: "other", name: "Other" };
  const own = (page) => page.evaluate(() => localStorage.getItem("pullcept.local-account"));
  const joined = async (page) => (await called(page, "room_join")).at(-1);
  const named = await app.open(t, { data: stub({ accounts: [human, other, lin] }), storage: { "pullcept.local-account": "other" } });
  assert.deepEqual([await own(named), (await joined(named)).accountId, (await joined(named)).name], ["other", "other", "Other"]);
  assert.equal(await saves(named), 0);
  // Only a person is the person: an id that is not an admin's is not taken.
  const wrong = await app.open(t, { data: stub({ accounts: [lin, human] }), storage: { "pullcept.local-account": "lin" } });
  assert.deepEqual([await own(wrong), (await joined(wrong)).accountId], ["human", "human"]);

  const hue = await run(named, "HUES[2].hue");
  for (const [storage, as] of [[{}, ["human", null]], [{ "pullcept.display-name": " 春 ", "pullcept.display-hue": String(hue) }, ["春", hue]]]) {
    const none = await app.open(t, { data: stub({ accounts: [lin] }), storage });
    const made = (await list(none)).find((one) => one.kind === "admin");
    assert.deepEqual([made.name, made.hue], as);
    assert.equal(await own(none), made.id);
    const [config] = await called(none, "save_config");
    assert.ok(JSON.stringify(config).includes(made.id));
    assert.ok(!/local/i.test(JSON.stringify(config)), "not an attribute of the account");
  }
});

const elsewhere = { account_id: "lin", topic_id: "another", session: null };

test("accounts R-5 to R-7: the person stays and stays admin, an admin and a server have no 開始, and a seated account's kind and any server's kind stand", { timeout }, async (t) => {
  const server = { id: "mcp-hook", name: "hook", kind: "mcp", command: "", args: [], cwd: null, hue: null, env: [], avatar: false, server: "hook" };
  const page = await app.open(t, { data: stub({ accounts: [human, lin, lay, server], seats: [elsewhere] }) });
  await open(page, "human");
  await page.locator("#dialog-delete").click();
  assert.equal(await shown(page, "account-delete-dialog"), false);
  assert.match(await text(page, "dialog-error"), /本人のアカウントは削除できません/);
  await page.locator("#dialog-kind").selectOption("claude_code");
  await refused(page, /種別 admin のまま/);
  await page.locator("#dialog-cancel").click();
  await page.locator("#account-close-discard").click();

  for (const name of ["マスター", "hook"]) {
    const row = page.locator("#roster .member", { hasText: name });
    assert.equal(await row.locator("button.start, button.stop").count(), 0, name);
  }

  await open(page, "lin");
  await page.locator("#dialog-kind").selectOption("codex_cli");
  await refused(page, /「Claude Lin」は起動中です。種別を変えるには/);
  assert.equal(await page.locator('#dialog-kind option[value="mcp"]').evaluate((e) => e.disabled && e.hidden), true);
  await page.locator("#dialog-cancel").click();
  await page.locator("#account-close-discard").click();
  // One with no seat may change, and still not into a server.
  await open(page, "lay");
  assert.equal(await page.locator('#dialog-kind option[value="mcp"]').evaluate((e) => e.disabled), true);
  await page.locator("#dialog-kind").selectOption("codex_cli");
  assert.equal((await saved(page))[2].kind, "codex_cli");
  await page.locator("#dialog-cancel").click();
  await open(page, "mcp-hook");
  assert.deepEqual([await page.locator("#dialog-kind").inputValue(), await page.locator("#dialog-kind").isEnabled()], ["mcp", false]);
});

test("accounts R-8 and account-save R-7: ＋ opens a form on a free name and makes nothing until 保存, which refuses an empty one", { timeout }, async (t) => {
  const page = await app.open(t, { data: stub({ accounts: [human, lin, { ...lay, name: "アカウント 4" }] }) });
  const was = await list(page);
  await page.locator("#account-new").click();
  assert.equal(await shown(page, "account-dialog"), true);
  assert.equal(await page.locator("#dialog-name").inputValue(), "アカウント 5");
  await page.locator("#dialog-nickname").fill("Draft");
  await page.locator("#dialog-nickname").press("Tab");
  assert.deepEqual([await list(page), await saves(page)], [was, 0]);
  for (const empty of ["", "   "]) {
    await page.locator("#dialog-name").fill(empty);
    await refused(page, /名前を入力してください/);
  }
  await page.locator("#dialog-cancel").click();
  await page.locator("#account-close-discard").click();
  assert.equal(await shown(page, "account-dialog"), false);
  assert.deepEqual([await list(page), await saves(page)], [was, 0]);
  assert.equal(await page.locator("#roster .member").count(), 3);
  // Untouched, it closes without asking and leaves as little.
  await page.locator("#account-new").click();
  assert.deepEqual([await page.locator("#dialog-name").inputValue(), await page.locator("#dialog-nickname").inputValue()], ["アカウント 5", ""]);
  await page.locator("#dialog-cancel").click();
  assert.deepEqual([await shown(page, "account-dialog"), await list(page), await saves(page)], [false, was, 0]);
  await page.locator("#account-new").click();
  assert.equal((await saved(page)).length, 4);
});

test("account-delete R-2: an account seated in any topic is refused with no question, and one seated while the question stood is refused at its answer", { timeout }, async (t) => {
  const page = await app.open(t, { data: stub({ seats: [elsewhere] }) });
  await open(page, "lin");
  await page.locator("#dialog-delete").click();
  assert.equal(await shown(page, "account-delete-dialog"), false);
  assert.match(await text(page, "dialog-error"), /「Claude Lin」は起動中です。セッションを終了してから削除/);
  await page.locator("#dialog-cancel").click();

  await open(page, "lay");
  await page.locator("#dialog-delete").click();
  assert.equal(await shown(page, "account-delete-dialog"), true);
  await page.evaluate(async () => {
    window.stub.seats = [{ account_id: "lay", topic_id: "another", session: null }];
    await window.emitEvent("session-seats-changed", null);
  });
  await page.waitForFunction(() => window.calls.filter((one) => one.cmd === "seated_accounts").length >= 2);
  await page.locator("#account-delete-commit").click();
  assert.match(await text(page, "dialog-error"), /「Claude Lay」は起動中です/);
  assert.equal(await shown(page, "account-dialog"), true);
  assert.deepEqual([(await list(page)).length, await saves(page), (await called(page, "delete_account_avatar")).length], [3, 0, 0]);
});

/** A picture three times as wide as high: red, then blue in the middle, then red. */
const picture = (page, type) => page.evaluate(async (type) => {
  const canvas = document.createElement("canvas");
  [canvas.width, canvas.height] = [900, 300];
  const context = canvas.getContext("2d");
  context.fillStyle = "#f00"; context.fillRect(0, 0, 900, 300);
  context.fillStyle = "#00f"; context.fillRect(300, 0, 300, 300);
  const blob = await new Promise((done) => canvas.toBlob(done, type));
  if (blob.type !== type) throw Error(`${type} not made`);
  return [...new Uint8Array(await blob.arrayBuffer())];
}, type).then((bytes) => Buffer.from(bytes));

/** Two 2×2 frames, blue and then red. */
function movingGif() {
  const frame = (index) => {
    // LZW at 3 bits a code: clear, two pixels, clear, two pixels, end.
    let bits = 0n;
    [4, index, index, 4, index, index, 5].forEach((code, at) => { bits |= BigInt(code) << BigInt(at * 3); });
    const data = [0, 8, 16].map((shift) => Number((bits >> BigInt(shift)) & 0xffn));
    return [0x21, 0xf9, 4, 4, 2, 0, 0, 0, 0x2c, 0, 0, 0, 0, 2, 0, 2, 0, 0, 2, 3, ...data, 0];
  };
  const colours = [0, 0, 0, 0, 0, 255, 255, 0, 0, 255, 255, 255];
  return Buffer.from([...Buffer.from("GIF89a"), 2, 0, 2, 0, 0x91, 0, 0, ...colours, ...frame(1), ...frame(2), 0x3b]);
}

test("account-avatar R-1, R-3 and R-5: 画像 stands under 基本 with 外す only beside an image; a picture is handed over as its centre square, 128×128 and PNG, and the account keeps only that there is one", { timeout }, async (t) => {
  const page = await app.open(t, { init: `window.images = []; window.handlers.save_account_avatar = async (bytes) => {
    const bitmap = await createImageBitmap(new Blob([bytes]));
    const canvas = document.createElement("canvas");
    [canvas.width, canvas.height] = [bitmap.width, bitmap.height];
    const context = canvas.getContext("2d");
    context.drawImage(bitmap, 0, 0);
    const at = (x, y) => [...context.getImageData(x, y, 1, 1).data].map((one) => Math.round(one / 255));
    window.images.push({ png: [...bytes.slice(0, 8)], size: [bitmap.width, bitmap.height], colours: [at(3, 3), at(64, 64), at(124, 124)] });
  };` });
  await open(page, "lin");
  const [pick, clear] = [page.locator("#dialog-avatar-pick"), page.locator("#dialog-avatar-clear")];
  assert.equal(await page.locator('[data-section="basic"] #dialog-avatar').isVisible(), true);
  assert.deepEqual([await pick.textContent(), await pick.isVisible(), await clear.textContent(), await clear.isVisible()], ["選ぶ", true, "外す", false]);
  const choose = (name, mimeType, buffer) => page.locator("#dialog-avatar-input").setInputFiles({ name, mimeType, buffer });
  await choose("picture.bmp", "image/bmp", Buffer.from("BM"));
  await page.waitForFunction(() => /png・jpeg・webp・gif のどれか/.test(document.querySelector("#dialog-error").textContent));
  assert.equal(await clear.isVisible(), false);
  await choose("broken.png", "image/png", Buffer.from("not an image"));
  await page.waitForFunction(() => /broken\.png を画像として読めません/.test(document.querySelector("#dialog-error").textContent));

  const blue = [0, 0, 1, 1];
  for (const type of ["png", "jpeg", "webp", "gif"]) {
    await choose(`one.${type}`, `image/${type}`, type === "gif" ? movingGif() : await picture(page, `image/${type}`));
    await clear.waitFor();
    const config = (await saved(page))[1];
    assert.equal(config.avatar, true);
    assert.ok(Object.entries(config).every(([key, value]) => key === "avatar" || !/avatar|png|blob/i.test(key + JSON.stringify(value))));
    const image = await page.evaluate(() => window.images.at(-1));
    assert.deepEqual(image, { png: [137, 80, 78, 71, 13, 10, 26, 10], size: [128, 128], colours: [blue, blue, blue] }, type);
    await clear.click();
    assert.equal(await clear.isVisible(), false);
    assert.equal((await saved(page))[1].avatar, false);
  }
  await page.locator("#dialog-cancel").click();
  // Not on a row's menu.
  await page.locator('#roster .member', { hasText: "Claude Lin" }).locator("button.more").click();
  assert.doesNotMatch(await page.locator("#account-menu").textContent(), /画像|アバター/);
});

test("account-avatar R-6 and R-7: each image is read once and drawn by account id wherever the circle already stands; a file that will not read leaves the initial and the account as it was", { timeout }, async (t) => {
  const line = (id, speaker, account) => ({ topic_id: "t", message_id: id, speaker, full_name: null, hue: null, account, from_app: false, own: false, to: [], ts: new Date().toISOString(), content: id, role: "ai" });
  const page = await app.open(t, {
    data: stub({
      accounts: [human, { ...lin, avatar: true }, { ...lay, avatar: true }],
      roster: [...roster, { id: "guest", name: "Lin", account: null, own: false, hue: null }],
      logs: { t: [line("m1", "Lin", "lin"), line("m2", "Lin", null), line("m3", "Lay", "lay")] },
    }),
    init: `window.handlers.account_avatar = ({ accountId }) => accountId === "lay" ? Promise.reject("no file") : new Promise((resolve) => { window.arrive = resolve; });`,
  });
  const image = (selector) => page.locator(selector).evaluateAll((all) => all.map((e) => !!e.querySelector("img") || getComputedStyle(e).backgroundImage.includes("blob:")));
  const circles = async () => [...await image("#room .message .avatar"), ...await image("#roster .member .avatar")];
  assert.ok((await circles()).every((one) => one === false));
  const before = await page.locator("#room .message .avatar").first().evaluate((e) => { window.firstCircle = e; return e.dataset.initial; });
  assert.equal(before, "L");
  const bytes = [...await picture(page, "image/png")];
  await page.evaluate((bytes) => window.arrive(new Uint8Array(bytes).buffer), bytes);
  await page.waitForFunction(() => document.querySelector("#room .message .avatar img, #room .message .avatar[style*='blob:']"));
  assert.deepEqual(await image("#room .message .avatar"), [true, false, false], "by account, never by name");
  assert.equal(await page.evaluate(() => window.firstCircle.isConnected), true, "the circle drawn before it");
  const rows = await page.locator("#roster .member").evaluateAll((all) => all.filter((e) => e.querySelector("img") || [...e.querySelectorAll(".avatar")].some((a) => getComputedStyle(a).backgroundImage.includes("blob:"))).length);
  assert.equal(rows, 1);
  assert.deepEqual((await called(page, "account_avatar")).map((one) => one.accountId).sort(), ["lay", "lin"]);
  assert.equal((await list(page))[2].avatar, true);
  assert.equal(await saves(page), 0);
  assert.doesNotMatch(await text(page, "status"), /画像/);
  for (const cmd of ["room_join", "room_post"]) assert.ok(!/avatar|image/i.test(JSON.stringify(await called(page, cmd))));
});
