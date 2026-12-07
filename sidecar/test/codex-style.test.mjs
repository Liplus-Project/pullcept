import {test} from "node:test";
import assert from "node:assert/strict";
import {mkdtempSync, mkdirSync, writeFileSync, readFileSync, rmSync, realpathSync} from "node:fs";
import {join} from "node:path";
import {createHash} from "node:crypto";
import {tmpdir} from "node:os";
import {fileModeRoot, resolveOutputStyle, run, failureReply} from "../src/codex-style.mjs";
import {spawnSync} from "node:child_process";

test("process outcomes carry only a fixed stage code and preserve generic errors", async () => {
  for (const stage of ["discovery", "helper", "hook"]) {
    for (const [outcome, error, stdout] of [
      ["execution", new Error("SECRET command and path"), "SECRET stdout"],
      ["timeout", Object.assign(new Error("SECRET timeout"), {killed:true}), "{}"],
      ["json", null, "SECRET malformed JSON"],
    ]) {
      await assert.rejects(run("unused", [], ".", {}, stage, null, (_bin, _args, options, callback) => {
        assert.equal(options.timeout, 15000);
        queueMicrotask(() => callback(error, stdout));
      }), error => {
        const reply = failureReply(error);
        assert.equal(reply.diagnostic_code, `${stage}_${outcome}`);
        assert.equal(JSON.stringify(reply).includes("SECRET"), false);
        return true;
      });
    }
  }
});

// A protocol peer fixture, not a copy of the installed style parser.
const peer = `import sys,json,hashlib,pathlib,os
args=sys.argv[1:]
root=pathlib.Path(args[args.index('--root')+1]).resolve()
settings=json.loads((root/'peer.json').read_text())
if settings.get('failure'):
 print(json.dumps({'protocol_version':1,'status':'blocked','reason':'invalid_style_or_project'}))
 sys.stderr.write('SECRET_FIXTURE')
 sys.exit(1)
name=args[args.index('--style')+1] if '--style' in args else settings.get('name','character_instance')
if os.environ.get('LI_PLUS_OUTPUT_STYLE'): name='INHERITED_BAD'
mode=settings.get('mode','file')
if '--style' in args: mode='file'
if mode=='disabled': name=None
helper=pathlib.Path(__file__).resolve()
if args[0]=='hook':
 event=json.loads(sys.stdin.read())
 if event.get('hook_event_name')!='SessionStart' or not os.environ.get('LI_PLUS_OUTPUT_STYLE'): sys.exit(3)
 print(json.dumps({'hookSpecificOutput':{'hookEventName':'SessionStart','additionalContext':settings.get('body','')+os.environ['LI_PLUS_OUTPUT_STYLE']}},ensure_ascii=False))
 sys.exit(0)
reply={'protocol_version':1,'mode':mode,'name':name,'root':str(root),'sha256':'a'*64 if mode=='file' else None,
 'byte_count':100000 if mode=='file' else 0,'handler':{'path':str(helper),'sha256':hashlib.sha256(helper.read_bytes()).hexdigest(),
 'additional_context_limit':0,'matchers':['startup','resume','clear','compact']}}
reply.update(settings.get('reply',{}))
print(json.dumps(reply))
`;
function fixture() {
  const scratch = mkdtempSync(join(tmpdir(), "pullcept styles "));
  const root = realpathSync.native(scratch), nested = join(root, "nested");
  mkdirSync(nested); mkdirSync(join(root, ".codex/hooks"), {recursive:true});
  mkdirSync(join(root, ".codex/output-styles"));
  for (const name of ["character_codex_luna", "character_Codex_Lala"]) writeFileSync(join(root, ".codex/output-styles", `${name}.md`), "fixture");
  const helper = join(root, ".codex/hooks/codex-output-style.py"), path = join(root, ".codex/hooks.json");
  writeFileSync(helper, peer); writeFileSync(path, "{}"); writeFileSync(join(root, "peer.json"), "{}");
  const discovery = {projects:[{folder:join(root, ".codex"), disabled:null}], styleHooks:[{
    key:`${path}:session_start:0:1`, source:"project", path, trust:"trusted", enabled:true, async:false, additionalContextLimit:0,
    matcher:"startup|resume|clear|compact",
    command:`${process.platform === "win32" ? "python" : "python3"} "${root}/.codex/hooks/codex-output-style.py" hook --root "${root}"`,
  }]};
  return {root, nested, helper, discovery, settings(value) { writeFileSync(join(root, "peer.json"), JSON.stringify(value)); },
    close() { rmSync(root, {recursive:true, force:true}); }};
}

test("file-mode roots use only active native layers, nested priority and default directory", async () => {
  const f = fixture();
  try {
    const folder = join(f.root, ".codex");
    assert.equal(await fileModeRoot([{folder, disabled:"untrusted", outputStyle:"A"}], f.nested), null);
    assert.equal(await fileModeRoot([{folder, disabled:null}], f.nested), f.root);
    mkdirSync(join(f.nested, ".codex/output-styles"), {recursive:true});
    assert.equal(await fileModeRoot([{folder:join(f.nested, ".codex"), disabled:null}, {folder, disabled:null, outputStyle:false}], f.nested), f.nested);
    await assert.rejects(fileModeRoot([{folder:join(f.root, ".codex"), disabled:null, outputStyle:"A"}], tmpdir()));
    rmSync(join(f.root, ".codex/output-styles"), {recursive:true});
    assert.equal(await fileModeRoot([{folder, disabled:null}], f.root), null);
    assert.equal(await fileModeRoot([{folder, disabled:null, outputStyle:false}], f.root), f.root);
  } finally { f.close(); }
});

test("default, false, account replacement and independent environments return metadata only", async () => {
  const f = fixture();
  try {
    const env = {...process.env, LI_PLUS_OUTPUT_STYLE:"INHERITED_SECRET"};
    assert.equal((await resolveOutputStyle(f.discovery, f.nested, "", env)).name, "character_instance");
    const [luna, lala] = await Promise.all(["character_codex_luna", "character_Codex_Lala"].map(name => resolveOutputStyle(f.discovery, f.nested, name, env)));
    assert.equal(luna.name, "character_codex_luna"); assert.equal(lala.name, "character_Codex_Lala");
    assert.equal(luna.byte_count, 100000); assert.equal(luna.protocol_version, 1);
    assert.equal(Object.hasOwn(luna, "diagnostic_code"), false);
    assert.equal(Object.hasOwn(luna, "body"), false); assert.equal(Object.hasOwn(luna, "instructions"), false);
    assert.equal(env.LI_PLUS_OUTPUT_STYLE, "INHERITED_SECRET");
    f.settings({mode:"disabled"});
    assert.equal((await resolveOutputStyle(f.discovery, f.root, "", env)).mode, "disabled");
    assert.equal((await resolveOutputStyle(f.discovery, f.root, "character_codex_luna", env)).mode, "file");
    f.discovery.projects[0].disabled = "untrusted";
    // #555: no loader in reach — a selected character stops the launch, none runs without a style.
    await assert.rejects(resolveOutputStyle(f.discovery, f.root, "character_Lin", env), /フォルダー.*未信頼/);
    assert.deepEqual(await resolveOutputStyle(f.discovery, f.root, "", env), {mode:"disabled", name:null});
  } finally { f.close(); }
});

test("seat off suppresses only style keys without executing a broken loader; on never silently drops style", async () => {
  const f = fixture();
  try {
    f.settings({failure:true});
    f.discovery.styleHooks[0].trust = "untrusted";
    const off = await resolveOutputStyle(f.discovery, f.root, "Luna", process.env, true, false);
    assert.equal(off.mode, "disabled");
    assert.deepEqual(off.hook_keys, [f.discovery.styleHooks[0].key]);
    f.discovery.styleHooks[0].trust = "trusted";
    f.settings({mode:"disabled"});
    await assert.rejects(resolveOutputStyle(f.discovery, f.root, "", process.env, true, true), /名前と本文/);
    await assert.rejects(resolveOutputStyle({projects:[]}, f.root, "", process.env, true, true), /読み込み役/);
  } finally { f.close(); }
});

test("selected characters distinguish missing body, untrusted folder, untrusted hook and missing loader", async (t) => {
  const f = fixture();
  t.after(() => f.close());
  const selected = "character_codex_luna";
  const resolve = (name = selected) => resolveOutputStyle(f.discovery, f.root, name);
  await assert.rejects(resolve("missing_character"), /本文ファイル missing_character\.md が見つかりません/);
  f.discovery.projects[0].disabled = "untrusted";
  await assert.rejects(resolve(), /作業フォルダーが Codex で未信頼/);
  f.discovery.projects[0].disabled = null;
  f.discovery.styleHooks[0].trust = "untrusted";
  await assert.rejects(resolve(), /専用 SessionStart hook が Codex で未信頼/);
  f.discovery.projects = [];
  f.discovery.styleHooks = [];
  await assert.rejects(resolve(), /読み込み役.*が見つかりません/);
  assert.deepEqual(await resolve(""), {mode: "disabled", name: null});
});

test("file mode rejects missing, untrusted, modified, duplicate and partial handlers before helper execution", async () => {
  const f = fixture();
  try {
    const original = {...f.discovery.styleHooks[0]};
    for (const change of [{trust:"untrusted"}, {trust:"modified"}, {async:true}, {additionalContextLimit:2500},
      {matcher:"startup"}, {source:"user"}, {command:original.command + " SECRET_FIXTURE"}, {enabled:false}]) {
      f.discovery.styleHooks = [{...original, ...change}];
      await assert.rejects(resolveOutputStyle(f.discovery, f.root, ""), error => !error.message.includes("SECRET_FIXTURE"));
    }
    f.discovery.styleHooks = [original, original];
    await assert.rejects(resolveOutputStyle(f.discovery, f.root, ""));
    f.discovery.styleHooks = [];
    await assert.rejects(resolveOutputStyle(f.discovery, f.root, ""));
    f.discovery.styleHooks = [original]; rmSync(f.helper);
    await assert.rejects(resolveOutputStyle(f.discovery, f.root, ""));
  } finally { f.close(); }
});

test("loader failures and malformed protocol fail closed without exposing output", async () => {
  const f = fixture();
  try {
    for (const settings of [{failure:true}, {reply:{protocol_version:2}}, {reply:{mode:"legacy"}},
      {reply:{root:tmpdir()}}, {reply:{byte_count:131073}}, {reply:{name:"wrong"}},
      {reply:{sha256:null}}, {reply:{handler:null}}]) {
      f.settings(settings);
      await assert.rejects(resolveOutputStyle(f.discovery, f.root, "character_codex_luna"), error => !error.message.includes("SECRET_FIXTURE"));
    }
    writeFileSync(f.helper, "print('SECRET_FIXTURE')\n");
    await assert.rejects(resolveOutputStyle(f.discovery, f.root, ""), error => !error.message.includes("SECRET_FIXTURE"));
    const idHelper = readFileSync(new URL("../src/codex-session.mjs", import.meta.url), "utf8");
    assert.equal(idHelper.includes("LI_PLUS_OUTPUT_STYLE"), false);
  } finally { f.close(); }
});

test("body mode returns the loader's own hook text and the hook keys to turn off (#299)", async () => {
  const f = fixture();
  try {
    const text = "キャラ本文 & | %PATH%\n", name = "character_codex_luna";
    const full = text + name, bytes = Buffer.byteLength(full, "utf8");
    const sha = createHash("sha256").update(full, "utf8").digest("hex");
    f.settings({body:text, reply:{sha256:sha, byte_count:bytes}});
    const plain = await resolveOutputStyle(f.discovery, f.nested, name);
    assert.equal(Object.hasOwn(plain, "body"), false);
    const result = await resolveOutputStyle(f.discovery, f.nested, name, process.env, true);
    assert.equal(result.body, full);
    assert.deepEqual(result.hook_keys, [f.discovery.styleHooks[0].key]);
    // Text that does not match what resolve measured is refused, not delivered.
    f.settings({body:"other", reply:{sha256:sha, byte_count:bytes}});
    await assert.rejects(resolveOutputStyle(f.discovery, f.nested, name, process.env, true));
    f.settings({mode:"disabled"});
    const disabled = await resolveOutputStyle(f.discovery, f.root, "", process.env, true);
    assert.equal(disabled.body, null);
    assert.deepEqual(disabled.hook_keys, [f.discovery.styleHooks[0].key]);
  } finally { f.close(); }
});

// Run the actual CLI envelope with a model-free discovery peer beside it.
test("CLI failure JSON carries one code without child output and keeps existing error", () => {
  const f = fixture();
  try {
    const script = join(f.root, "codex-style.mjs");
    writeFileSync(script, readFileSync(new URL("../src/codex-style.mjs", import.meta.url)));
    const discovery = join(f.root, "codex-project.mjs");
    const invoke = () => spawnSync(process.execPath, [script, "unused", f.root, "[]", f.root, "character_codex_luna"], {encoding:"utf8"});
    writeFileSync(discovery, `process.stdout.write(${JSON.stringify(JSON.stringify(f.discovery))})`);
    f.settings({failure:true});
    let reply = invoke();
    assert.equal(reply.status, 1);
    let value = JSON.parse(reply.stdout);
    assert.equal(value.diagnostic_code, "helper_execution");
    assert.match(value.error, /UTF-8/);
    assert.equal(reply.stdout.includes("SECRET_FIXTURE"), false);
    assert.equal(reply.stderr, "");
    writeFileSync(discovery, 'process.stdout.write(JSON.stringify({error:"SECRET discovery"}))');
    value = JSON.parse(invoke().stdout);
    assert.equal(value.diagnostic_code, "discovery_error");
    assert.equal(JSON.stringify(value).includes("SECRET"), false);
    writeFileSync(discovery, 'process.stdout.write("SECRET invalid JSON")');
    assert.equal(JSON.parse(invoke().stdout).diagnostic_code, "discovery_json");
  } finally { f.close(); }
});

test("validation failures retain their stage through the failure envelope", async () => {
  const f = fixture();
  try {
    const check = async code => assert.rejects(resolveOutputStyle(f.discovery, f.root, ""), error => {
      assert.equal(failureReply(error).diagnostic_code, code);
      return true;
    });
    const original = {...f.discovery.styleHooks[0]};
    f.discovery.styleHooks[0].trust = "untrusted";
    await check("hook_validation");
    f.discovery.styleHooks = [original, original];
    await check("matcher_validation");
    f.discovery.styleHooks = [original];
    f.settings({reply:{protocol_version:2}});
    await check("metadata_validation");
    f.settings({reply:{handler:null}});
    await check("handler_validation");
    f.settings({});
    await assert.rejects(resolveOutputStyle(f.discovery, f.root, "", process.env, true), error => {
      assert.equal(failureReply(error).diagnostic_code, "hook_hash_validation");
      return true;
    });
    f.settings({reply:{handler:{path:f.helper, additional_context_limit:0,
      matchers:["startup", "resume", "clear", "compact"], sha256:"0".repeat(64)}}});
    await check("helper_hash_validation");
    rmSync(f.helper);
    await check("helper_resolve");
    f.discovery.projects = null;
    await check("project_validation");
  } finally { f.close(); }
});
