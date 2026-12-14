/** The `SessionStart` reporter of a Claude Code seat (claude-hooks R-13, #725). */
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { fileURLToPath } from "node:url";

const SCRIPT = fileURLToPath(new URL("../src/claude-session.mjs", import.meta.url));
const ID = "7b31bcbf-129c-4b91-8a05-c53f6c414626";
const SEAT = { PULLCEPT_ROOM_TOKEN: "secret-token", PULLCEPT_CLAUDE_LAUNCH: "this-launch" };

function run(url, env, input) {
  return new Promise((resolve, reject) => {
    const child = spawn(process.execPath, [SCRIPT, url], {
      env: { PATH: process.env.PATH, SystemRoot: process.env.SystemRoot, ...env }, windowsHide: true,
    });
    let out = "", err = "";
    child.stdout.on("data", (chunk) => (out += chunk));
    child.stderr.on("data", (chunk) => (err += chunk));
    child.once("error", reject);
    child.once("close", (code) => resolve({ code, out, err }));
    child.stdin.on("error", () => {}); // It may end without reading.
    child.stdin.end(input);
  });
}

test("a seat names the conversation it starts in, prints nothing, and a background copy says nothing", { timeout: 60_000 }, async () => {
  const received = [];
  const server = createServer((request, response) => {
    let raw = "";
    request.on("data", (chunk) => (raw += chunk));
    request.on("end", () => {
      received.push({ url: request.url, headers: request.headers, body: JSON.parse(raw) });
      response.writeHead(409).end("{}");
    });
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  const url = `http://127.0.0.1:${server.address().port}/hooks/claude-session/room/seat`;
  const started = JSON.stringify({
    session_id: ID, transcript_path: "/private/path.jsonl", cwd: "/private",
    hook_event_name: "SessionStart", source: "fork", model: "fixture",
  });
  const silent = { code: 0, out: "", err: "" };
  try {
    assert.deepEqual(await run(url, SEAT, started), silent);
    assert.equal(received.length, 1);
    const [post] = received;
    assert.equal(post.url, "/hooks/claude-session/room/seat");
    assert.equal(post.headers.authorization, "Bearer secret-token");
    assert.equal(post.headers["x-pullcept-claude-launch"], "this-launch");
    assert.deepEqual(post.body, { hook_event_name: "SessionStart", session_id: ID, source: "fork" });

    for (const env of [
      { ...SEAT, CLAUDE_JOB_DIR: "/home/jobs/1" },
      { ...SEAT, PULLCEPT_CLAUDE_LAUNCH: "" },
      { ...SEAT, PULLCEPT_ROOM_TOKEN: "" },
    ]) assert.deepEqual(await run(url, env, started), silent);
    assert.deepEqual(await run(url, SEAT, "not json"), silent);
    assert.equal(received.length, 1);
  } finally {
    await new Promise((resolve) => server.close(resolve));
  }
  assert.deepEqual(await run(url, SEAT, started), silent, "the app is closed");
});
