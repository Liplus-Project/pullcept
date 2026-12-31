import {test} from "node:test";
import assert from "node:assert/strict";
import {execFile} from "node:child_process";
import {chmodSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync} from "node:fs";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {fileURLToPath} from "node:url";

// A stand-in `codex app-server`. It leaves a process holding its stdout, as the
// real one leaves git. "wait" answers each request and ends when stdin closes;
// "early" writes every answer at the first request and ends at once.
const FAKE = `import {spawn} from "node:child_process";
import {createInterface} from "node:readline";
import {writeFileSync} from "node:fs";
const [dir, mode] = process.argv.slice(2);
const holder = spawn(process.execPath, ["-e", "setTimeout(() => {}, 60000)"], {stdio:["ignore", "inherit", "ignore"], detached:true, windowsHide:true});
holder.unref();
writeFileSync(dir + "/holder", String(holder.pid));
const answers = {1:{codexHome:dir}, 2:{layers:[]}, 3:{data:[{hooks:Array.from({length:4000}, (_, i) => ({eventName:"sessionStart", command:"codex-session.mjs", source:"project", sourcePath:"hook " + i}))}]}};
const answer = id => process.stdout.write(JSON.stringify({id, result:answers[id]}) + "\\n");
const lines = createInterface({input:process.stdin});
lines.on("line", line => {
  const {id} = JSON.parse(line);
  if (mode === "early") { for (const each of [1, 2, 3]) answer(each); lines.close(); process.stdin.destroy(); }
  else if (id) answer(id);
});
`;

async function withFake(mode, script, args, check) {
  const scratch = mkdtempSync(join(tmpdir(), "pullcept-codex-output-"));
  const alive = pid => { try { process.kill(pid, 0); return true; } catch { return false; } };
  const holder = () => existsSync(join(scratch, "holder")) ? Number(readFileSync(join(scratch, "holder"), "utf8")) : null;
  try {
    const fake = join(scratch, "fake.mjs"), windows = process.platform === "win32";
    const bin = join(scratch, windows ? "fake.cmd" : "fake");
    writeFileSync(fake, FAKE);
    writeFileSync(bin, windows ? `@echo off\r\n"${process.execPath}" "${fake}" "${scratch}" ${mode}\r\n`
      : `#!/bin/sh\nexec "${process.execPath}" "${fake}" "${scratch}" ${mode}\n`);
    chmodSync(bin, 0o755);
    const path = fileURLToPath(new URL(`../src/${script}`, import.meta.url));
    const result = await new Promise(accept => execFile(process.execPath, [path, bin, process.cwd(), "[]", ...args(scratch)],
      {env:{...process.env, CODEX_HOME:scratch}, windowsHide:true, timeout:30000, maxBuffer:4 * 1024 * 1024},
      (error, stdout) => accept({killed:error?.killed ?? false, stdout})));
    assert.equal(result.killed, false, "ended on its own");
    assert.ok(alive(holder()), "the process holding stdout is neither waited for nor stopped");
    check(JSON.parse(result.stdout));
  } finally {
    if (holder()) try { process.kill(holder()); } catch {}
    rmSync(scratch, {recursive:true, force:true, maxRetries:10, retryDelay:100});
  }
}

for (const mode of ["wait", "early"])
  test(`codex-launch R-14: discovery reads the whole answer and does not wait for a process the CLI left (${mode})`, () =>
    withFake(mode, "codex-project.mjs", () => [], reply => {
      assert.equal(reply.error, undefined);
      assert.equal(reply.hooks.length, 4000);
    }));

test("codex-launch R-14: loader approval does not wait for a process the CLI left", () =>
  // No helper is installed, so the approval stops with its own error after the first answers.
  withFake("wait", "codex-style-setup.mjs", scratch => [scratch, "0".repeat(64), "project"], reply =>
    assert.match(reply.error, /ENOENT/)));
