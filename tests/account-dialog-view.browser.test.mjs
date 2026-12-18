// account-dialog-view (#676): the account window's layout, switches, sections
// and environment field, in real Edge against the app's own screen with Tauri
// stubbed.
import assert from "node:assert/strict";
import { test } from "node:test";
import { useApp, run, called, style, token, stub, accounts } from "./screen-app.mjs";

const app = useApp();
const dialog = "#account-dialog";
const open = (page, id) => run(page, "openAccountDialog(accounts.find((one) => one.id === arg))", id);
const tabs = (page) => page.locator(`${dialog} [data-section-tab]:not([hidden])`).allTextContents();
const shown = (page) => page.locator(`${dialog} [data-section]:not([hidden])`).getAttribute("data-section");
const box = (page, selector) => page.locator(selector).first().evaluate((e) => { const r = e.getBoundingClientRect(); return { left: r.left, right: r.right, top: r.top, bottom: r.bottom, width: r.width, height: r.height }; });
const seal = "window.handlers.seal_account_env = ({ text }) => text.split('\\n').filter(Boolean).map((line) => { const [key, ...rest] = line.split('='); return { key, value: rest.join('=') }; });";
const codex = { id: "codex", name: "Codex", kind: "codex_cli", command: "codex", args: [], cwd: "D:/work", hue: 90, env: [], avatar: false };

test("account-dialog-view R-1: at most 70rem by 58rem and 3rem inside the screen; only the body scrolls, the buttons below stay; a narrow window puts the section menu across the top", { timeout: 60000 }, async (t) => {
  const wide = await app.open(t, { viewport: { width: 1600, height: 1100 } });
  await open(wide, "lin");
  const big = await box(wide, dialog);
  assert.deepEqual([big.width, big.height], [70 * 16, 58 * 16]);
  const page = await app.open(t, { viewport: { width: 900, height: 560 } });
  await open(page, "lin");
  const small = await box(page, dialog);
  assert.deepEqual([small.width, small.height], [900 - 48, 560 - 48]);
  await page.locator('[data-section-tab="launch"]').click();
  const body = page.locator(`${dialog} .account-body`);
  assert.ok(await body.evaluate((e) => e.scrollHeight > e.clientHeight && getComputedStyle(e).overflowY === "auto"), "the body scrolls");
  await body.evaluate((e) => { e.scrollTop = e.scrollHeight; });
  const foot = await box(page, `${dialog} .account-foot`);
  assert.ok(foot.top >= small.top && foot.bottom <= small.top + small.height + 0.5, "the buttons are in view");
  assert.equal(await page.locator("#dialog-commit").isVisible(), true);
  // Narrow: the menu is a row across the top.
  const narrow = await app.open(t, { viewport: { width: 520, height: 700 } });
  await open(narrow, "lin");
  const tabBoxes = await narrow.locator(`${dialog} [data-section-tab]:not([hidden])`).evaluateAll((all) => all.map((e) => e.getBoundingClientRect().top));
  assert.equal(new Set(tabBoxes.map(Math.round)).size, 1, "side by side");
  assert.ok((await box(narrow, `${dialog} .account-tabs`)).bottom <= (await box(narrow, `${dialog} .account-body`)).top + 0.5, "above the body");
});

test("account-dialog-view R-2: each switch has its name and the words under it at the left and the switch at the right, close within and ruled apart, in a narrow window too with the words wrapping", { timeout: 60000 }, async (t) => {
  for (const viewport of [{ width: 1280, height: 900 }, { width: 520, height: 900 }]) {
    const page = await app.open(t, { viewport, data: stub({ accounts: [...accounts, codex] }) });
    for (const [id, switches] of [["lin", ["claude-remote", "resume-notice", "heartbeat"]], ["codex", ["codex-app-server", "codex-remote", "resume-notice", "heartbeat"]]]) {
      await open(page, id);
      for (const name of switches) {
        // The heartbeat has its own section (#777); the others are in 起動.
        await page.locator(`[data-section-tab="${name === "heartbeat" ? "heartbeat" : "launch"}"]`).click();
        const field = page.locator(`#dialog-${name}-field`);
        assert.equal(await field.isVisible(), true, `${id} ${name}`);
        const parts = await field.evaluate((e) => {
          const r = (el) => el?.getBoundingClientRect();
          const title = r(e.querySelector(".launch-check-title")), help = r(e.querySelector(".launch-check-help")), input = r(e.querySelector("input"));
          return { titleLeft: title.right <= input.left, helpLeft: !help || help.right <= input.left, below: !help || help.top >= title.bottom - 0.5, gap: help ? help.top - title.bottom : 0, rule: getComputedStyle(e).borderBottomStyle, pad: parseFloat(getComputedStyle(e).paddingTop), wrap: getComputedStyle(e.querySelector(".launch-check-title")).whiteSpace };
        });
        assert.deepEqual([parts.titleLeft, parts.helpLeft, parts.below, parts.rule, parts.wrap], [true, true, true, "solid", "normal"], `${viewport.width} ${id} ${name}`);
        assert.ok(parts.gap < parts.pad, `${name}: name and words closer than the items are apart`);
      }
      await page.locator("#dialog-cancel").click();
    }
  }
});

test("account-dialog-view R-3: a switch is a native checkbox with the switch role, named and described by its words, toggled by its name and by Space, focus shown, disabled and hidden as its kind says, told apart on and off in light and dark", { timeout: 60000 }, async (t) => {
  for (const colorScheme of ["light", "dark"]) {
    const page = await app.open(t, { colorScheme, data: stub({ accounts: [...accounts, codex] }) });
    await open(page, "lin");
    await page.locator('[data-section-tab="launch"]').click();
    const input = page.locator("#dialog-claude-remote");
    assert.deepEqual(await input.evaluate((e) => [e.tagName, e.type, e.getAttribute("role")]), ["INPUT", "checkbox", "switch"]);
    assert.equal(await page.getByRole("switch", { name: "スマホから接続（Remote Control）" }).count(), 1);
    assert.match(await input.evaluate((e) => e.ariaDescription ?? document.getElementById(e.getAttribute("aria-describedby")).textContent), /--remote-control/);
    const before = await input.isChecked();
    const off = await input.evaluate((e) => getComputedStyle(e).backgroundColor);
    await page.locator("#dialog-claude-remote-title").click();
    assert.equal(await input.isChecked(), !before, "its name toggles it");
    const on = await input.evaluate((e) => getComputedStyle(e).backgroundColor);
    assert.notEqual(on, off, `${colorScheme}: on and off differ`);
    await input.focus();
    await page.keyboard.press("Space");
    assert.equal(await input.isChecked(), before, "Space toggles it");
    await page.keyboard.press("Shift+Tab");
    await page.keyboard.press("Tab");
    assert.equal(await input.evaluate((e) => e.matches(":focus-visible") && getComputedStyle(e).outlineStyle), "solid");
    // Disabled: the plan switch waits while the environment it reads is being drawn.
    await page.locator("#dialog-cancel").click();
    if (await page.locator("#account-close-dialog").evaluate((e) => e.open)) await page.locator("#account-close-discard").click();
    await page.evaluate(() => { window.handlers.account_env_text = () => new Promise(() => {}); });
    await open(page, "lin");
    await page.locator('[data-section-tab="launch"]').click();
    assert.equal(await page.locator("#dialog-claude-plan").isDisabled(), true);
    assert.ok(Number(await page.locator("#dialog-claude-plan").evaluate((e) => getComputedStyle(e).opacity)) < 1, "drawn as disabled");
    await page.locator("#dialog-cancel").click();
    await page.evaluate(() => { delete window.handlers.account_env_text; });
    await open(page, "codex");
    await page.locator('[data-section-tab="launch"]').click();
    assert.equal(await page.locator("#dialog-claude-remote-field").isHidden(), true, "Claude Code's switch is not on a Codex account");
  }
});

test("account-dialog-view R-5: the sections are the kind's own, the window opens on 基本 every time and goes back to it when a change of kind takes the shown section away; narrow, the names sit above their boxes", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { data: stub({ accounts: [...accounts, codex, { id: "plain", name: "Plain", kind: "cli", command: "x", args: [], cwd: "D:/", hue: 1, env: [], avatar: false }, { id: "hook", name: "hook", kind: "mcp", command: "", args: [], cwd: null, hue: 120, env: [], avatar: false, server: "github" }] }) });
  const launched = ["基本", "キャラクター", "起動", "環境変数"];
  // The heartbeat is a section of the two kinds whose seats take it (#777).
  const beating = ["基本", "キャラクター", "起動", "ハートビート", "環境変数"];
  for (const [id, expected] of [["human", ["基本"]], ["lin", beating], ["codex", beating], ["plain", launched], ["hook", ["基本", "サーバ"]]]) {
    await open(page, id);
    assert.deepEqual(await tabs(page), expected, id);
    assert.equal(await shown(page), "basic", `${id} opens on 基本`);
    await page.locator(`${dialog} [data-section-tab]:not([hidden])`).last().click();
    await page.locator("#dialog-cancel").click();
  }
  await open(page, "lin");
  assert.equal(await shown(page), "basic", "again on 基本");
  await page.locator('[data-section-tab="env"]').click();
  await page.locator('[data-section-tab="basic"]').click();
  await page.locator("#dialog-kind").selectOption("admin");
  await page.locator('[data-section-tab="basic"]').click();
  assert.deepEqual(await tabs(page), ["基本"]);
  await page.locator("#dialog-kind").selectOption("claude_code");
  await page.locator('[data-section-tab="env"]').click();
  await page.evaluate(() => { const kind = document.querySelector("#dialog-kind"); kind.value = "admin"; kind.dispatchEvent(new Event("change", { bubbles: true })); });
  assert.equal(await shown(page), "basic", "環境変数 went with the kind");
  // Narrow: a field's name above its box.
  const narrow = await app.open(t, { viewport: { width: 520, height: 800 } });
  await open(narrow, "lin");
  const field = await narrow.locator("#dialog-name").evaluate((e) => { const label = e.closest(".field"); const words = document.createRange(); words.selectNodeContents(label.firstChild.nodeType === 3 && label.firstChild.textContent.trim() ? label.firstChild : label.querySelector("span, :scope > *:not(input)") ?? label.firstChild); return { wordsBottom: words.getBoundingClientRect().bottom, boxTop: e.getBoundingClientRect().top }; });
  assert.ok(field.wordsBottom <= field.boxTop + 0.5, JSON.stringify(field));
});

test("account-dialog-view R-6: the sections are one form: a switch of section keeps what is written, 保存 reads every section, and a refusal about a field out of view brings its section and focuses it, under every section with the buttons", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, { init: seal });
  await open(page, "lin");
  await page.locator("#dialog-nickname").fill("リン");
  await page.locator('[data-section-tab="launch"]').click();
  await page.locator("#dialog-cwd").fill("D:/elsewhere");
  await page.locator('[data-section-tab="env"]').click();
  await page.locator("#dialog-env").fill("TOKEN_DIR=D:/t");
  await page.locator('[data-section-tab="basic"]').click();
  assert.equal(await page.locator("#dialog-nickname").inputValue(), "リン", "kept across sections");
  for (const section of ["basic", "character", "launch", "env"]) {
    await page.locator(`[data-section-tab="${section}"]`).click();
    for (const id of ["#dialog-error", "#dialog-delete", "#dialog-commit", "#dialog-cancel"]) {
      assert.ok(await page.locator(id).evaluate((e) => !e.closest("[data-section]")), `${id} is under every section`);
    }
    assert.equal(await page.locator("#dialog-commit").isVisible(), true, section);
  }
  await page.locator("#dialog-commit").click();
  await page.waitForFunction(() => window.calls.some((one) => one.cmd === "save_config"));
  const saved = (await called(page, "save_config")).at(-1).config.accounts.find((one) => one.id === "lin");
  assert.deepEqual([saved.nickname, saved.cwd, saved.env], ["リン", "D:/elsewhere", [{ key: "TOKEN_DIR", value: "D:/t" }]], "fields of sections not in view were read");
  // A refusal about a field in another section.
  await page.locator('[data-section-tab="basic"]').click();
  await page.locator("#dialog-name").fill("");
  await page.locator('[data-section-tab="env"]').click();
  await page.locator("#dialog-commit").click();
  assert.match(await page.locator("#dialog-error").textContent(), /名前を入力してください/);
  assert.equal(await shown(page), "basic", "its section is brought");
});

test("account-dialog-view R-6: a refusal about a field out of view leaves the focus on that field", { timeout: 60000 }, async (t) => {
  const page = await app.open(t);
  await open(page, "lin");
  await page.locator("#dialog-name").fill("");
  await page.locator('[data-section-tab="env"]').click();
  await page.locator("#dialog-commit").click();
  await page.waitForFunction(() => document.querySelector("#dialog-error").textContent);
  assert.equal(await page.evaluate(() => document.activeElement?.id), "dialog-name");
});

test("account-dialog-view R-6: a refusal over the character's body, the image or the server brings its section and leaves the focus on 保存", { timeout: 60000 }, async (t) => {
  const page = await app.open(t, {
    data: stub({ accounts: accounts.map((one) => (one.id === "lin" ? { ...one, character: "one" } : one.id === "lay" ? { ...one, avatar: true } : one)) }),
    init: `
      window.handlers.open_character_file = () => ({ body: "before", exists: true, folder_exists: true, path: "one.md", stamp: "first", name_in_file: null, crlf: false, bom: false });
      window.handlers.character_file_wearers = () => ["Claude Lay"];
      window.handlers.delete_account_avatar = () => Promise.reject("画像を消せません");
      window.handlers.create_mcp_server = () => Promise.reject("コマンドを入力してください。");`,
  });
  const refused = async (from, reason, section) => {
    await page.locator(`[data-section-tab="${from}"]`).click();
    await page.locator("#dialog-commit").click();
    await page.waitForFunction(() => document.querySelector("#dialog-error").textContent && !document.querySelector("#dialog-commit").closest("[inert]"));
    assert.match(await page.locator("#dialog-error").textContent(), reason);
    assert.equal(await shown(page), section);
    assert.equal(await page.evaluate(() => document.activeElement?.id), "dialog-commit", section);
  };
  const discard = async () => {
    await page.locator("#dialog-cancel").click();
    await page.locator("#account-close-discard").click();
  };

  await open(page, "lin");
  await page.waitForFunction(() => document.querySelector("#dialog-character-body").value === "before");
  await page.locator('[data-section-tab="character"]').click();
  await page.locator("#dialog-character-body").fill("after");
  await refused("basic", /もう一度「保存」/, "character");
  await discard();

  await open(page, "lay");
  await page.locator("#dialog-avatar-clear").click();
  await refused("env", /画像を消せません/, "basic");
  await discard();

  await run(page, "openAccountDialog(null)");
  await page.locator("#dialog-name").fill("bridge");
  await page.locator("#dialog-kind").selectOption("mcp");
  await refused("basic", /サーバを設定ファイルに書けませんでした/, "server");
});

test("account-dialog-view R-7: 環境変数 has its heading above a field that fills the section's width and the rest of its height, never under 10 lines, monospace and unwrapped, with the line under it", { timeout: 60000 }, async (t) => {
  for (const viewport of [{ width: 1280, height: 900 }, { width: 520, height: 900 }]) {
    const page = await app.open(t, { viewport });
    await open(page, "lin");
    await page.locator('[data-section-tab="env"]').click();
    const env = page.locator("#dialog-env");
    const shape = await env.evaluate((e) => {
      const pane = e.closest("[data-section]").getBoundingClientRect(), field = e.getBoundingClientRect(), label = e.closest(".field");
      const words = document.createRange(); words.selectNodeContents(label.firstChild);
      const hint = label.nextElementSibling;
      const body = e.closest(".account-body"), bodyBox = body.getBoundingClientRect(), bodyStyle = getComputedStyle(body);
      const line = parseFloat(getComputedStyle(e).lineHeight);
      return {
        above: words.getBoundingClientRect().bottom <= field.top + 0.5,
        full: Math.abs(field.width - pane.width) < 1,
        tall: field.height >= 10 * line,
        rest: Math.abs(hint.getBoundingClientRect().bottom - (bodyBox.bottom - parseFloat(bodyStyle.paddingBottom))) < 2 || field.height > 10 * line + 4 || body.scrollHeight > body.clientHeight,
        font: getComputedStyle(e).fontFamily, white: getComputedStyle(e).whiteSpace, overflowX: getComputedStyle(e).overflowX,
        hint: hint.textContent, hintBelow: hint.getBoundingClientRect().top >= field.bottom - 0.5,
      };
    });
    assert.deepEqual([shape.above, shape.full, shape.tall, shape.rest, shape.white, shape.overflowX, shape.hint, shape.hintBelow], [true, true, true, true, "pre", "auto", "1 行に 1 つ、名前=値 の形で書きます。", true], `${viewport.width}: ${JSON.stringify(shape)}`);
    assert.match(shape.font, /monospace/);
    await env.fill(`LONG=${"x".repeat(400)}`);
    assert.ok(await env.evaluate((e) => e.scrollWidth > e.clientWidth), "a long line scrolls sideways");
  }
});
