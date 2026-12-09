import {test} from "node:test";
import assert from "node:assert/strict";
import {mkdtempSync,writeFileSync,rmSync,existsSync} from "node:fs";
import {tmpdir} from "node:os";
import {join,resolve} from "node:path";
import {spawnSync} from "node:child_process";
test("seat bootstrap stays reusable during its lease and fails closed after revocation", t=>{
 const root=mkdtempSync(join(tmpdir(),"pullcept-bootstrap-"));t.after(()=>rmSync(root,{recursive:true,force:true}));
 const file=join(root,"seat.json"),runner=join(root,"runner.mjs");
 writeFileSync(file,JSON.stringify({PULLCEPT_AGENT_NAME:"fixture",PULLCEPT_ROOM_TOKEN:"fixture-secret"}),{mode:0o600});
 writeFileSync(runner,'process.stdout.write(process.env.PULLCEPT_AGENT_NAME === "fixture" && process.env.PULLCEPT_ROOM_TOKEN === "fixture-secret" ? "matched" : "wrong");');
 const run=()=>spawnSync(process.execPath,[resolve("sidecar/src/shared-seat.mjs"),file,runner,"unused"],{encoding:"utf8",windowsHide:true});
 for(let i=0;i<2;i++){const r=run();assert.equal(r.status,0);assert.equal(r.stdout,"matched");assert.ok(existsSync(file));assert.ok(existsSync(join(root,"seat.ready")));}
 rmSync(file);const r=run();assert.equal(r.status,1);assert.equal(r.stdout,"");assert.match(r.stderr,/no longer available/);assert.ok(!r.stderr.includes(root));assert.ok(!r.stderr.includes("fixture-secret"));
});
test("seat bootstrap runs a bundled entry alone, with it as argv[1] (#699)", t=>{
 const root=mkdtempSync(join(tmpdir(),"pullcept-bootstrap-"));t.after(()=>rmSync(root,{recursive:true,force:true}));
 const file=join(root,"seat.json"),entry=join(root,"index.mjs");
 writeFileSync(file,JSON.stringify({PULLCEPT_AGENT_NAME:"fixture"}),{mode:0o600});
 writeFileSync(entry,'process.stdout.write(JSON.stringify([process.argv.length, process.argv[1] === process.env.EXPECTED, process.env.PULLCEPT_AGENT_NAME]));');
 const r=spawnSync(process.execPath,[resolve("sidecar/src/shared-seat.mjs"),file,entry],{encoding:"utf8",windowsHide:true,env:{...process.env,EXPECTED:entry}});
 assert.equal(r.status,0,r.stderr);assert.deepEqual(JSON.parse(r.stdout),[2,true,"fixture"]);
 const none=spawnSync(process.execPath,[resolve("sidecar/src/shared-seat.mjs"),file],{encoding:"utf8",windowsHide:true});
 assert.equal(none.status,1);assert.match(none.stderr,/no longer available/);
});
