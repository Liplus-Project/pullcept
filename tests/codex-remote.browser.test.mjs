import {test} from "node:test";
import assert from "node:assert/strict";
import {chromium} from "playwright-core";
import {createServer} from "vite";
import {existsSync} from "node:fs";
const edge=process.env.PREVIEW_BROWSER ?? ["C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe","C:/Program Files/Microsoft/Edge/Application/msedge.exe","/usr/bin/chromium"].find(existsSync);
test("shared remote dialog confirms global stop in the app without native confirm",{timeout:60000},async t=>{
 const server=await createServer({server:{host:"127.0.0.1",port:0},logLevel:"error"});await server.listen();t.after(()=>server.close());
 const browser=await chromium.launch({executablePath:edge,headless:true});t.after(()=>browser.close());const page=await browser.newPage();
 const errors=[];page.on("pageerror",error=>errors.push(String(error)));
 const base=server.resolvedUrls.local[0].replace(/\/$/,"");
 await page.route(`${base}/remote-fixture`,route=>route.fulfill({contentType:"text/html; charset=utf-8",body:`<!doctype html><meta charset="utf-8"><link rel="stylesheet" href="/src/styles.css"><script type="module">
 import {openCodexRemote} from '/src/codex-remote.ts';
 window.calls=[];window.confirm=()=>{throw new Error('native confirm must not run');};
 window.openRemote=(shared=true)=>openCodexRemote('fixture-pty','fixture',()=>true,{invoke:async(_method,args)=>{window.calls.push(args);return {epoch:'fixture-launch',shared,status:'connected',pairing:null,error:null,notice:shared?null:'共通接続を利用できないため従来の席別接続'};},renderQr:async()=>{}});
 window.ready=true;</script>`}));
 await page.goto(`${base}/remote-fixture`);await page.waitForFunction(()=>window.ready);await page.evaluate(()=>window.openRemote());
 await page.getByRole('heading',{name:'共通の Codex スマホ接続'}).waitFor();
 await page.getByRole('button',{name:'共有接続を停止',exact:true}).click();
 assert.equal(await page.evaluate(()=>window.calls.filter(c=>c.action==='disable').length),0);
 await page.getByRole('button',{name:'全席の共有接続を停止する',exact:true}).click();
 await page.waitForFunction(()=>window.calls.some(c=>c.action==='disable'&&c.confirmShared===true));
 await page.getByRole('button',{name:'閉じる',exact:true}).click();
 await page.locator('.codex-remote-dialog').waitFor({state:'detached'});
 await page.evaluate(()=>window.openRemote(false));await page.getByRole('heading',{name:'fixture — スマホから接続'}).waitFor();
 await page.getByText('共通接続を利用できないため従来の席別接続',{exact:true}).waitFor();
 assert.match(await page.locator('.codex-remote-dialog p').first().innerText(),/従来の席別接続/);
 await page.getByRole('button',{name:'閉じる',exact:true}).click();assert.deepEqual(errors,[]);
});

async function remoteFixture(t) {
 const server = await createServer({server: {host: '127.0.0.1', port: 0}, logLevel: 'error'});
 await server.listen();
 t.after(() => server.close());
 const browser = await chromium.launch({executablePath: edge, headless: true});
 t.after(() => browser.close());
 const page = await browser.newPage();
 await page.clock.install({time: new Date('2026-01-01T00:00:00Z')});
 await page.clock.pauseAt(new Date('2026-01-01T00:01:00Z'));
 const url = new URL('/remote-fixture', server.resolvedUrls.local[0]).href;
 await page.route(url, route => route.fulfill({contentType: 'text/html; charset=utf-8', body: `
  <!doctype html><meta charset="utf-8"><script type="module">
  import {openCodexRemote} from '/src/codex-remote.ts';
  window.calls = [];
  window.openRemote = () => openCodexRemote('fixture-pty', 'fixture', () => true, {
   invoke: async (_method, args) => {
    window.calls.push(args);
    if (window.remoteError) throw window.remoteError;
    return {epoch: 'fixture-launch', ...window.remoteReply};
   },
   renderQr: async () => {},
  });
  </script>`}));
 await page.goto(url);
 return page;
}

test('remote dialog presents controls and refreshes the visible connection state', {timeout: 30000}, async t => {
 const page = await remoteFixture(t);
 await page.evaluate(() => {
  window.remoteReply = {status: 'disabled'};
  window.openRemote();
 });
 const state = page.getByRole('status');
 const pair = page.getByRole('button', {name: 'ペアリングを更新'});
 const close = page.getByRole('button', {name: '閉じる', exact: true});
 assert.equal(await state.innerText(), '接続は停止中');
 assert.equal(await page.getByRole('button', {name: '接続を開始'}).isEnabled(), true);
 assert.equal(await page.getByRole('button', {name: '接続を停止'}).isEnabled(), true);
 assert.equal(await pair.isDisabled(), true);
 assert.equal(await page.evaluate(() => window.calls.at(-1).action), 'status');

 await page.evaluate(() => { window.remoteReply = {status: 'connecting'}; });
 await page.clock.runFor(3000);
 assert.equal(await state.innerText(), '接続中…');
 assert.equal(await pair.isDisabled(), true);
 await page.evaluate(() => { window.remoteReply = {status: 'connected'}; });
 await page.clock.runFor(3000);
 assert.equal(await state.innerText(), '接続済み');
 assert.equal(await pair.isEnabled(), true);
 await page.evaluate(() => { window.remoteReply = {status: 'errored'}; });
 await page.clock.runFor(3000);
 assert.match(await state.innerText(), /^接続に失敗しました/);
 assert.equal(await pair.isDisabled(), true);
 await close.click();
 await page.clock.runFor(50);
 await page.locator('.codex-remote-dialog').waitFor({state: 'detached'});
 const count = await page.evaluate(() => window.calls.length);
 await page.clock.runFor(6000);
 assert.equal(await page.evaluate(() => window.calls.length), count);

 await page.evaluate(() => {
  window.remoteError = 'この席ではリモート接続が有効ではありません。アカウント設定を確認し、席を起動し直してください。';
  window.openRemote();
 });
 assert.match(await page.getByRole('alert').innerText(), /この席ではリモート接続が有効ではありません.*起動し直してください/);
 assert.equal(await page.getByRole('button', {name: '接続を開始'}).isDisabled(), true);
});

test('codex-remote-control R-2: the state is read on opening and then every three seconds', {timeout: 30000}, async t => {
 const page = await remoteFixture(t);
 await page.evaluate(() => {
  window.remoteReply = {status: 'connected'};
  window.openRemote();
 });
 const reads = () => page.evaluate(() => window.calls.filter(c => c.action === 'status').length);
 assert.equal(await reads(), 1);
 await page.clock.runFor(2999);
 assert.equal(await reads(), 1);
 await page.clock.runFor(1);
 assert.equal(await reads(), 2);
 await page.clock.runFor(2999);
 assert.equal(await reads(), 2);
 await page.clock.runFor(1);
 assert.equal(await reads(), 3);
});

test('relay in-use notice distinguishes connecting and failed states without naming the holder', {timeout: 30000}, async t => {
 const page = await remoteFixture(t);
 await page.evaluate(() => {
  window.remoteReply = {status: 'connecting', reason: 'relay_in_use'};
  window.openRemote();
 });
 const state = page.getByRole('status');
 const inUse = /^別の接続が中継を使用中です。Codex デスクトップアプリなど.*少し待ってください/;
 assert.match(await state.innerText(), inUse);
 await page.evaluate(() => { window.remoteReply.status = 'errored'; });
 await page.clock.runFor(3000);
 assert.match(await state.innerText(), inUse);
 await page.evaluate(() => { window.remoteReply.reason = null; });
 await page.clock.runFor(3000);
 assert.match(await state.innerText(), /^接続に失敗しました/);
 await page.evaluate(() => { window.remoteReply = {status: 'connected', reason: 'relay_in_use'}; });
 await page.clock.runFor(3000);
 assert.equal(await state.innerText(), '接続済み');
});
