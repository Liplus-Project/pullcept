import {test} from "node:test";
import assert from "node:assert/strict";
import {chromium} from "playwright-core";
import {createServer} from "vite";
import {existsSync,mkdirSync} from "node:fs";
const edge=process.env.PREVIEW_BROWSER ?? ["C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe","C:/Program Files/Microsoft/Edge/Application/msedge.exe","/usr/bin/chromium"].find(existsSync);
const entry = `import {createAccountDialog} from './account-dialog';
import {codexPlanEnabled,withCodexPlan} from './codex-plan';
const accounts=[]; const avatars=new Map();
const invoke=async(cmd,args)=>window.invokeTest(cmd,args);
const dialog=createAccountDialog({invoke,listen:async()=>()=>{},accounts,shownTopicId:()=>'',joinArgs:args=>args.map(a=>/\\s/.test(a)?JSON.stringify(a):a).join(' '),homeDir:'',localAccountId:'human',speakerColor:()=>'',declaredHue:()=>null,initialOf:()=>'',avatarImages:avatars,drawAvatar:()=>{},asciiJson:JSON.stringify,setAvatarImage:()=>{},saveConfig:async()=>{await invoke('save_config',{accounts:structuredClone(accounts)});return true;},renderPanel:()=>{},status:(text,kind)=>window.statuses.push({text,kind}),seatedAnywhere:()=>false,renderSessionFacts:()=>{},join:async()=>{},allViews:()=>[],discardView:()=>{},fillHues:()=>{}});
dialog.wireForm(); await dialog.wireMcp(); window.test={accounts,avatars,open:(account=null)=>dialog.openAccountDialog(account),codexPlanEnabled,withCodexPlan};`;
test('account save stays open, retries preserve identity and Codex options', {timeout:60000}, async t=>{
 const server=await createServer({server:{host:'127.0.0.1',port:0},logLevel:'error',plugins:[{name:'account-test',enforce:'pre',transform(code,id){if(id.endsWith('/src/main.ts'))return entry;}}]});await server.listen();t.after(()=>server.close());
 const browser=await chromium.launch({executablePath:edge,headless:true});t.after(async()=>{await browser.close();});const page=await browser.newPage();
 const errors=[];page.on('pageerror',e=>errors.push(String(e)));
 await page.addInitScript(()=>{
  window.calls=[];window.statuses=[];window.failConfig=false;window.created=null;
  window.invokeTest=async(cmd,args)=>{
   window.calls.push({cmd,args});
   if(cmd==='parse_launch_options')return (args.text.match(/"(?:\\.|[^"\\])*"|\S+/g)||[]).map(v=>v.startsWith('"')?JSON.parse(v):v);
   if(cmd==='account_env_text')return (args.env??[]).map(e=>e.key+'='+e.value).join('\n');
   if(cmd==='seal_account_env')return [{key:'CHECK',value:args.text.split('=')[1]}];
   if(cmd==='preview_launch_args')return {args:args.args};
   if(cmd==='setup_codex_output_style'){if(window.failSetup)throw Error('style setup denied');return null;}
   if(cmd==='save_config'){if(window.delayConfig)await new Promise(r=>window.releaseConfig=r);if(window.failConfig)throw Error('disk unavailable');window.saved=args.accounts;return;}
   if(cmd==='restart_mcp_server'&&window.failRestart)throw Error('cannot start');
   if(cmd==='create_mcp_server'){window.created={name:'server',command:args.command,args:args.args,env:args.env,listed:true,state:null,log:[]};return {server:'server',account_id:'mcp-id'};}
   if(cmd==='mcp_servers')return {file:'fixture',error:null,servers:window.created?[window.created]:[]};
   if(cmd==='delete_account_avatar'&&window.failAvatar)throw Error('avatar unavailable');
   if(cmd==='save_mcp_server'){Object.assign(window.created,args);return;}
   if(cmd==='delete_mcp_server'){window.created=null;return;}
   if(cmd==='open_character_file')return {body:'original',exists:true,folder_exists:true,path:'fixture.md',stamp:'first',name_in_file:'persona'};
   if(cmd==='character_file_wearers')return [];
   if(cmd==='save_character_file')return {written:true,opened:{body:args.body,exists:true,folder_exists:true,path:'fixture.md',stamp:'second'}};
   return null;
  };
 });
 await page.goto(server.resolvedUrls.local[0]);await page.waitForFunction(()=>window.test);
 const save=async()=>{const n=await page.evaluate(()=>window.calls.filter(c=>c.cmd==='save_config').length);await page.locator('#dialog-commit').click();await page.waitForFunction(n=>window.calls.filter(c=>c.cmd==='save_config').length>n,n,{timeout:4000}).catch(async e=>{throw Error(e.message+' '+await page.locator('#dialog-error').innerText())});await page.waitForFunction(()=>!document.querySelector('#dialog-commit').closest('form').inert);};
 await page.evaluate(()=>window.test.open());await page.locator('#dialog-kind').selectOption('codex_cli');await page.locator('#dialog-name').fill('one');
 await page.locator('[data-section-tab="launch"]').click();
 assert.equal(await page.locator('#dialog-codex-plan').isChecked(),false);
 await page.locator('#dialog-options').fill('--model model -c tools.update_plan.enabled=false --config=tools.update_plan.enabled=true -c unrelated=true');
 await page.waitForFunction(()=>document.querySelector('#dialog-codex-plan').checked);
 await page.locator('#dialog-codex-plan').uncheck();await save();
 // #557: the outcome shows beside 保存, which is back to its label.
 assert.equal(await page.locator('#dialog-saved').innerText(),'保存しました');assert.equal(await page.locator('#dialog-commit').innerText(),'保存');
 assert.equal(await page.locator('#account-dialog').evaluate(e=>e.open),true);
 const first=await page.evaluate(()=>window.test.accounts[0]);assert.equal(first.args.filter(a=>a.startsWith('tools.update_plan.enabled=')).length,1);assert.ok(first.args.includes('tools.update_plan.enabled=false'));assert.ok(first.args.includes('unrelated=true'));
 await page.locator('#dialog-codex-plan').check();await save();assert.ok(await page.evaluate(()=>window.test.accounts[0].args.includes('tools.update_plan.enabled=true')));assert.equal(await page.locator('#account-dialog').evaluate(e=>e.open),true);await page.locator('#dialog-cancel').click();await page.evaluate(()=>window.test.open(window.test.accounts[0]));await page.locator('[data-section-tab="launch"]').click();assert.equal(await page.locator('#dialog-codex-plan').isChecked(),true);
 await page.locator('[data-section-tab="basic"]').click();await page.locator('#dialog-name').fill('two');await save();assert.equal(await page.evaluate(()=>window.test.accounts.length),1);assert.equal(await page.evaluate(()=>window.test.accounts[0].id),first.id);
 // The Claude plan switch is the environment field's line (#551).
 await page.evaluate(()=>window.test.open());await page.locator('#dialog-kind').selectOption('claude_code');await page.locator('[data-section-tab="launch"]').click();
 assert.equal(await page.locator('#dialog-claude-plan-field').isHidden(),false);assert.equal(await page.locator('#dialog-codex-plan-field').isHidden(),true);
 await page.waitForFunction(()=>!document.querySelector('#dialog-claude-plan').disabled);assert.equal(await page.locator('#dialog-claude-plan').isChecked(),false);
 await page.locator('#dialog-claude-plan').check();assert.equal(await page.locator('#dialog-env').inputValue(),'CLAUDE_CODE_ENABLE_TODO_TOOLS=1');
 await page.locator('#dialog-claude-plan').uncheck();assert.equal(await page.locator('#dialog-env').inputValue(),'');
 await page.locator('[data-section-tab="env"]').click();await page.locator('#dialog-env').fill('CLAUDE_CODE_ENABLE_TODO_TOOLS=1');assert.equal(await page.locator('#dialog-claude-plan').isChecked(),true);
 await page.locator('#dialog-cancel').click();await page.locator('#account-close-discard').click();await page.evaluate(()=>window.test.open(window.test.accounts[0]));
 // Unsaved edits ask before closing (#549); nothing edited since open or the last save closes at once.
 const isOpen=id=>page.locator('#'+id).evaluate(e=>e.open);
 await page.locator('#dialog-name').fill('unsaved');await page.locator('#dialog-cancel').click();
 assert.equal(await isOpen('account-close-dialog'),true);assert.equal(await page.evaluate(()=>document.activeElement.id),'account-close-keep');
 await page.locator('#account-close-keep').click();assert.equal(await isOpen('account-close-dialog'),false);assert.equal(await isOpen('account-dialog'),true);assert.equal(await page.locator('#dialog-name').inputValue(),'unsaved');
 await page.locator('#dialog-cancel').click();await page.locator('#account-close-discard').click();assert.equal(await isOpen('account-dialog'),false);assert.equal(await page.evaluate(()=>window.test.accounts[0].name),'two');
 await page.evaluate(()=>window.test.open(window.test.accounts[0]));await page.locator('#dialog-cancel').click();assert.equal(await isOpen('account-close-dialog'),false);assert.equal(await isOpen('account-dialog'),false);
 await page.evaluate(()=>window.test.open(window.test.accounts[0]));await page.locator('#dialog-name').click();await page.locator('#dialog-name').fill('escaped');await page.keyboard.press('Escape');assert.equal(await isOpen('account-close-dialog'),true);assert.equal(await isOpen('account-dialog'),true);
 await page.keyboard.press('Escape');assert.equal(await isOpen('account-close-dialog'),false);assert.equal(await page.locator('#dialog-name').inputValue(),'escaped');
 await page.locator('#dialog-name').fill('two');await page.locator('#dialog-cancel').click();await page.locator('#account-close-save').click();await page.waitForFunction(()=>!document.querySelector('#account-dialog').open);assert.equal(await page.evaluate(()=>window.saved.at(-1).name),'two');
 await page.evaluate(()=>{window.test.open(window.test.accounts[0]);window.failConfig=true;});await page.locator('#dialog-name').fill('failed');await save();assert.match(await page.locator('#dialog-error').innerText(),/disk unavailable/);assert.equal(await page.evaluate(()=>window.test.accounts[0].name),'two');
 await page.evaluate(()=>{window.failConfig=false;window.delayConfig=true;});await page.locator('#dialog-commit').click();await page.waitForFunction(()=>window.releaseConfig);assert.equal(await page.locator('#dialog-saved').innerText(),'保存中…');assert.equal(await page.locator('#dialog-commit').innerText(),'保存');await page.keyboard.press('Escape');assert.equal(await page.locator('#account-dialog').evaluate(e=>e.open),true);await page.evaluate(()=>{window.delayConfig=false;window.releaseConfig();});await page.waitForFunction(()=>!document.querySelector('#dialog-commit').closest('form').inert);await page.locator('#dialog-cancel').click();
 // The character write refreshes its stamp/body baseline for a second save.
 await page.evaluate(()=>window.test.open(window.test.accounts[0]));await page.locator('[data-section-tab="character"]').click();await page.locator('#dialog-character').fill('persona');await page.waitForFunction(()=>!document.querySelector('#dialog-character-body').disabled);await page.locator('#dialog-character-body').fill('changed');await save();await save();assert.equal(await page.evaluate(()=>window.calls.filter(c=>c.cmd==='save_character_file').length),1);await page.locator('#dialog-cancel').click();
 await page.evaluate(()=>window.test.open(window.test.accounts[0]));await page.locator('[data-section-tab="env"]').click();await page.locator('#dialog-env').fill('CHECK=value');await save();assert.equal(await page.locator('#dialog-env').inputValue(),'CHECK=value');assert.equal(await page.locator('#dialog-env').evaluate(e=>e.readOnly),false);await save();assert.equal(await page.evaluate(()=>window.calls.filter(c=>c.cmd==='seal_account_env').length),1);await page.locator('#dialog-cancel').click();
 // Setup precedes body creation, off is seat-only, and failure leaves account/body unsaved.
 await page.evaluate(()=>{window.test.open(window.test.accounts[0]);window.calls=[];});
 await page.locator('[data-section-tab="character"]').click();await page.locator('#dialog-codex-style').selectOption('on');
 await page.waitForFunction(()=>!document.querySelector('#dialog-character-body').disabled);await page.locator('#dialog-character-body').fill('setup body');
 await save();assert.equal(await page.evaluate(()=>window.test.accounts[0].codex_output_style),true);
 await page.waitForFunction(()=>!document.querySelector('#account-form').inert && getComputedStyle(document.querySelector('#dialog-codex-style-field').closest('.pane')).opacity==='1');
 const help=await page.locator('#dialog-codex-style-field .field-note').boundingBox();assert.ok(help.width>500,'setup help spans the field width');
 mkdirSync('.artifacts/style559-evidence',{recursive:true});await page.screenshot({path:'.artifacts/style559-evidence/codex-output-style-account.png'});
 const setupCalls=await page.evaluate(()=>window.calls.map(c=>c.cmd));assert.ok(setupCalls.indexOf('setup_codex_output_style')<setupCalls.indexOf('save_character_file'));
 await page.locator('#dialog-codex-style').selectOption('off');await save();assert.equal(await page.evaluate(()=>window.test.accounts[0].codex_output_style),false);
 assert.equal(await page.evaluate(()=>window.calls.filter(c=>c.cmd==='setup_codex_output_style').length),1);
 await page.locator('#dialog-codex-style').selectOption('on');await page.locator('#dialog-character-body').fill('must not write');await page.evaluate(()=>{window.failSetup=true;window.calls=[];});
 await page.locator('#dialog-commit').click();await page.waitForFunction(()=>!document.querySelector('#dialog-commit').closest('form').inert);
 assert.match(await page.locator('#dialog-error').innerText(),/style setup denied/);assert.equal(await page.evaluate(()=>window.calls.some(c=>c.cmd==='save_character_file'||c.cmd==='save_config')),false);assert.equal(await page.evaluate(()=>window.test.accounts[0].codex_output_style),false);
 await page.evaluate(()=>window.failSetup=false);await page.locator('#dialog-cancel').click();await page.locator('#account-close-discard').click();
 // Avatar failure remains editable; the successful baseline avoids repeat deletion.
 await page.evaluate(()=>{window.test.accounts[0].avatar=true;window.test.avatars.set(window.test.accounts[0].id,"fixture.png");window.test.open(window.test.accounts[0]);window.failAvatar=true;});
 await page.locator('#dialog-avatar-clear').click();await page.locator('#dialog-commit').click();await page.waitForFunction(()=>!document.querySelector('#dialog-commit').closest('form').inert);assert.match(await page.locator('#dialog-error').innerText(),/avatar unavailable/);
 await page.evaluate(()=>window.failAvatar=false);await save();await save();assert.equal(await page.evaluate(()=>window.calls.filter(c=>c.cmd==='delete_account_avatar').length),2);assert.equal(await page.evaluate(()=>window.test.accounts[0].avatar),false);await page.locator('#dialog-cancel').click();
 // A new MCP entry survives a failed account-config write without being created twice.
 await page.evaluate(()=>{window.test.open();window.failConfig=true;});await page.locator('#dialog-kind').selectOption('mcp');await page.locator('[data-section-tab="server"]').click();await page.locator('#mcp-command').fill('fixture-server');await save();assert.equal(await page.evaluate(()=>window.test.accounts.length),1);await page.evaluate(()=>{window.failConfig=false;window.failRestart=true;});await save();await save();assert.equal(await page.evaluate(()=>window.calls.filter(c=>c.cmd==='create_mcp_server').length),1);assert.equal(await page.evaluate(()=>window.test.accounts.filter(a=>a.id==='mcp-id').length),1);assert.equal(await page.evaluate(()=>window.calls.filter(c=>c.cmd==='restart_mcp_server').length),1);
 // local-mcp-servers R-3 (#673): the entry is written, then the account saved, then the server started; a start that fails leaves the account.
 const order=await page.evaluate(()=>window.calls.map(c=>c.cmd));const created=order.indexOf('create_mcp_server'),started=order.indexOf('restart_mcp_server');assert.ok(created>=0&&started>created,order.join());assert.ok(order.slice(created,started).includes('save_config'),order.join());assert.ok(await page.evaluate(()=>window.statuses.some(s=>s.kind==='error'&&/サーバ「server」を起動できませんでした/.test(s.text))));assert.ok(await page.evaluate(()=>window.saved.some(a=>a.id==='mcp-id')));await page.evaluate(()=>window.failRestart=false);
 for(const id of ['dialog-commit','dialog-cancel']){assert.equal(await page.locator('#'+id).evaluate(e=>getComputedStyle(e).backgroundColor),'rgba(0, 0, 0, 0)');await page.locator('#'+id).focus();assert.equal(await page.locator('#'+id).evaluate(e=>document.activeElement===e),true);}
 // Footer order (#549): 削除 on the left, then 保存 before 閉じる — in the DOM (Tab order) and on screen.
 assert.deepEqual(await page.locator('#account-dialog .actions button').evaluateAll(bs=>bs.map(b=>b.id)),['dialog-delete','dialog-commit','dialog-cancel']);assert.ok(await page.evaluate(()=>document.getElementById('dialog-commit').getBoundingClientRect().right<=document.getElementById('dialog-cancel').getBoundingClientRect().left));
 assert.equal(await page.evaluate(()=>window.calls.some(c=>['start_session','start_codex_session'].includes(c.cmd))),false);
 // 削除 asks in its own dialog over the form (#72), as 終了 does since #71: no armed second click on the button.
 // The deletion is read from its status line and calls: the form replaces its list, so this page's copy is not it.
 await page.evaluate(()=>{window.test.open(window.test.accounts.find(a=>a.id!=='mcp-id'));window.calls=[];window.statuses=[];});const doomed=await page.evaluate(()=>window.test.accounts.find(a=>a.id!=='mcp-id').id);
 await page.locator('#dialog-delete').click();assert.equal(await isOpen('account-delete-dialog'),true);assert.equal(await isOpen('account-dialog'),true);assert.equal(await page.evaluate(()=>document.activeElement.id),'account-delete-cancel');
 assert.match(await page.locator('#account-delete-message').innerText(),/を削除します/);assert.equal(await page.locator('#dialog-delete').innerText(),'削除');
 await page.keyboard.press('Escape');assert.equal(await isOpen('account-delete-dialog'),false);assert.equal(await isOpen('account-dialog'),true);
 await page.locator('#dialog-delete').click();await page.locator('#account-delete-cancel').click();assert.equal(await isOpen('account-delete-dialog'),false);assert.equal(await isOpen('account-dialog'),true);
 assert.ok(await page.evaluate(id=>window.test.accounts.some(a=>a.id===id),doomed));assert.equal(await page.evaluate(()=>window.calls.some(c=>c.cmd==='save_config')),false);
 await page.locator('#dialog-delete').click();await page.locator('#account-delete-commit').click();await page.waitForFunction(()=>!document.querySelector('#account-dialog').open);
 assert.equal(await isOpen('account-delete-dialog'),false);assert.ok(await page.evaluate(()=>window.statuses.some(s=>/を削除しました。$/.test(s.text))));assert.ok(await page.evaluate(id=>window.calls.some(c=>c.cmd==='delete_account_avatar'&&c.args.accountId===id),doomed));assert.equal(await page.evaluate(()=>window.calls.some(c=>c.cmd==='delete_mcp_server')),false);
 // local-mcp-servers R-5 (#673): an unsaved edit is said instead of restarted; a server the file no longer lists offers 停止.
 await page.evaluate(()=>window.test.open(window.test.accounts.find(a=>a.id==='mcp-id')));await page.locator('[data-section-tab="server"]').click();await page.locator('#mcp-restart').waitFor();const fixtureCommand=await page.locator('#mcp-command').inputValue();await page.evaluate(()=>window.calls=[]);await page.locator('#mcp-command').fill('edited-not-saved');await page.locator('#mcp-restart').click();assert.equal(await page.locator('#mcp-error').innerText(),'保存していない変更があります。先に保存してください。');assert.equal(await page.evaluate(()=>window.calls.some(c=>c.cmd==='restart_mcp_server')),false);await page.locator('#mcp-command').fill(fixtureCommand);
 await page.evaluate(()=>{window.created.listed=false;window.test.open(window.test.accounts.find(a=>a.id==='mcp-id'));});await page.locator('[data-section-tab="server"]').click();await page.waitForFunction(()=>document.getElementById('mcp-restart').textContent==='停止');await page.evaluate(()=>window.created.listed=true);
 // A server's account names its server in the question, and the entry comes out before the account goes (#200).
 await page.evaluate(()=>{window.test.open(window.test.accounts.find(a=>a.id==='mcp-id'));window.calls=[];});
 await page.locator('#dialog-delete').click();assert.match(await page.locator('#account-delete-message').innerText(),/サーバ「server」を外し/);
 await page.locator('#account-delete-commit').click();await page.waitForFunction(()=>!document.querySelector('#account-dialog').open);
 const deleteCalls=await page.evaluate(()=>window.calls.map(c=>c.cmd));assert.ok(deleteCalls.indexOf('delete_mcp_server')>=0&&deleteCalls.indexOf('delete_mcp_server')<deleteCalls.indexOf('delete_account_avatar'));
 assert.deepEqual(await page.evaluate(()=>{const a=['--model','x','--config=tools.update_plan.enabled=false','-ctools.update_plan.enabled=true','--','tools.update_plan.enabled=prompt'];return [window.test.codexPlanEnabled(a),window.test.withCodexPlan(a,false)];}),[true,['--model','x','-c','tools.update_plan.enabled=false','--','tools.update_plan.enabled=prompt']]);
 assert.deepEqual(errors,[]);
});

async function previewFixture(t) {
 const server = await createServer({
  server: {host: '127.0.0.1', port: 0}, logLevel: 'error',
  plugins: [{name: 'account-preview-test', enforce: 'pre', transform(_code, id) {
   if (id.endsWith('/src/main.ts')) return entry;
  }}],
 });
 await server.listen();
 t.after(() => server.close());
 const browser = await chromium.launch({executablePath: edge, headless: true});
 t.after(() => browser.close());
 const page = await browser.newPage();
 await page.clock.install({time: new Date('2026-01-01T00:00:00Z')});
 await page.clock.pauseAt(new Date('2026-01-01T00:01:00Z'));
 await page.addInitScript(() => {
  window.statuses = [];
  window.previewCalls = [];
  window.invokeTest = async (cmd, args) => {
   if (cmd === 'parse_launch_options') return args.text.trim().split(/\s+/).filter(Boolean);
   if (cmd !== 'preview_launch_args' || args.kind !== 'codex_cli') return [];
   window.previewCalls.push(args);
   if (window.holdPreview) await new Promise(resolve => { window.releasePreview = resolve; });
   return window.previewReply ?? {args: args.args};
  };
 });
 await page.goto(server.resolvedUrls.local[0]);
 await page.evaluate(() => window.test.open());
 await page.locator('#dialog-kind').selectOption('codex_cli');
 await page.locator('[data-section-tab="launch"]').click();
 return page;
}

test('Codex preview debounces edits and renders only the newest queued result', {timeout: 30000}, async t => {
 const page = await previewFixture(t);
 const options = page.locator('#dialog-options');
 await page.evaluate(() => { window.holdPreview = true; });
 await options.fill('--model first');
 await page.clock.runFor(150);
 await options.fill('--model in-flight');
 await page.clock.runFor(249);
 assert.deepEqual(await page.evaluate(() => window.previewCalls), []);
 await page.clock.runFor(1);
 assert.deepEqual(await page.evaluate(() => window.previewCalls.map(c => c.args)), [['--model', 'in-flight']]);

 await options.fill('--model intermediate');
 await page.clock.runFor(250);
 await options.fill('--model latest');
 await page.clock.runFor(250);
 assert.equal(await page.evaluate(() => window.previewCalls.length), 1);
 await page.evaluate(() => { window.holdPreview = false; window.releasePreview(); });
 assert.deepEqual(await page.evaluate(() => window.previewCalls.map(c => c.args)), [
  ['--model', 'in-flight'], ['--model', 'latest'],
 ]);
 assert.match(await page.locator('#dialog-preview').textContent(), /--model latest/);
});

test('codex-launch R-11: an edit after a queued preview waits its own 250 ms', {timeout: 30000}, async t => {
 const page = await previewFixture(t);
 const options = page.locator('#dialog-options');
 const lines = () => page.evaluate(() => window.previewCalls.map(c => c.args.join(' ')));
 await page.evaluate(() => { window.holdPreview = true; });
 await options.fill('--model a');
 await page.clock.runFor(250);
 await options.fill('--model b');
 await page.clock.runFor(250);
 await options.fill('--model c');
 await page.clock.runFor(10);
 await page.evaluate(() => { window.holdPreview = false; window.releasePreview(); });
 await page.clock.runFor(239);
 assert.deepEqual(await lines(), ['--model a']);
 await page.clock.runFor(1);
 assert.deepEqual(await lines(), ['--model a', '--model c']);
 assert.match(await page.locator('#dialog-preview').textContent(), /--model c/);
});

test('app-server preview displays the mode and both placeholder command lines', {timeout: 30000}, async t => {
 const page = await previewFixture(t);
 await page.evaluate(() => {
  window.previewReply = {
   args: ['resume', '<会話 id>', '--remote', 'ws://127.0.0.1:<port>', '--remote-auth-token-env', 'PULLCEPT_CODEX_REMOTE_TOKEN'],
   server_args: ['app-server', '--listen', 'ws://127.0.0.1:0', '--ws-token-sha256', '<sha256>'],
  };
 });
 await page.clock.runFor(250);
 const preview = await page.locator('#dialog-preview').textContent();
 assert.match(preview, /方式: app-server/);
 assert.match(preview, /app-server: codex app-server .*--ws-token-sha256 <sha256>/);
 assert.match(preview, /画面: codex resume "<会話 id>" --remote ws:\/\/127\.0\.0\.1:<port> --remote-auth-token-env PULLCEPT_CODEX_REMOTE_TOKEN/);
 assert.equal(await page.evaluate(() => window.previewCalls[0].codexAppServer), true);
});
