/** The `SessionStart` reporter of a Claude Code seat (claude-hooks R-13, #725). */
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { fileURLToPath } from "node:url";

const SCRIPT = fileURLToPath(new URL("../src/claude-session.mjs", import.meta.url));
const ID = "7b31bcbf-129c-4b91-8a05-c53f6c414626";
const SEAT = { PULLCEPT_ROOM_TOKEN: "secret-token", PULLCEPT_CLAUDE_LAUNCH: "this-launch" };

const STARTED = JSON.stringify({
  session_id: ID, transcript_path: "/private/path.jsonl", cwd: "/private",
  hook_event_name: "SessionStart", source: "fork", model: "fixture",
});
const SILENT = { code: 0, out: "", err: "" };
/** The whole of what a failure leaves: exact, so nothing private rides along. */
const failed = (kind) => ({ code: 0, out: "", err: `pullcept claude-session: ${kind}\n` });

/** A server on a free port, and the seat's address on it. */
async function listen(handler) {
  const server = createServer(handler);
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  return {
    url: `http://127.0.0.1:${server.address().port}/hooks/claude-session/room/seat?private=query`,
    close: () => new Promise((resolve) => {
      server.close(resolve);
      server.closeAllConnections();
    }),
  };
}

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

test("a seat names the conversation it starts in and prints nothing, and a background copy says nothing", { timeout: 60_000 }, async () => {
  const received = [];
  const { url, close } = await listen((request, response) => {
    let raw = "";
    request.on("data", (chunk) => (raw += chunk));
    request.on("end", () => {
      received.push({ url: request.url, headers: request.headers, body: JSON.parse(raw) });
      response.writeHead(200).end("{}");
    });
  });
  try {
    assert.deepEqual(await run(url, SEAT, STARTED), SILENT);
    assert.equal(received.length, 1);
    const [post] = received;
    assert.equal(post.url, "/hooks/claude-session/room/seat?private=query");
    assert.equal(post.headers.authorization, "Bearer secret-token");
    assert.equal(post.headers["x-pullcept-claude-launch"], "this-launch");
    assert.deepEqual(post.body, { hook_event_name: "SessionStart", session_id: ID, source: "fork" });

    for (const env of [
      { ...SEAT, CLAUDE_JOB_DIR: "/home/jobs/1" },
      { ...SEAT, PULLCEPT_CLAUDE_LAUNCH: "" },
      { ...SEAT, PULLCEPT_ROOM_TOKEN: "" },
    ]) assert.deepEqual(await run(url, env, STARTED), SILENT);
    assert.equal(received.length, 1);
  } finally {
    await close();
  }
});

test("an answer that is not a success leaves its number", { timeout: 60_000 }, async () => {
  const { url, close } = await listen((request, response) => {
    request.resume().on("end", () => response.writeHead(409).end("private answer"));
  });
  try {
    assert.deepEqual(await run(url, SEAT, STARTED), failed("the app answered 409"));
  } finally {
    await close();
  }
});

test("an app that does not answer in time leaves that the time ran out", { timeout: 60_000 }, async () => {
  const { url, close } = await listen((request) => request.resume());
  try {
    assert.deepEqual(await run(url, SEAT, STARTED), failed("timed out"));
  } finally {
    await close();
  }
});

test("a closed app leaves that it could not connect", { timeout: 60_000 }, async () => {
  const { url, close } = await listen(() => {});
  await close();
  assert.deepEqual(await run(url, SEAT, STARTED), failed("could not connect"));
});

test("an input that cannot be read is not sent and leaves only that", { timeout: 60_000 }, async () => {
  let requests = 0;
  const { url, close } = await listen((request, response) => {
    requests += 1;
    response.end();
  });
  try {
    for (const input of ["private, not json", "", "null", JSON.stringify("x".repeat(1024 * 1024))]) {
      assert.deepEqual(await run(url, SEAT, input), failed("could not read the input"));
    }
    assert.equal(requests, 0);
  } finally {
    await close();
  }
});
