// Room requirements the round trip does not already hold literally (#673).
//
// Each test names the requirement page and number it checks. The harness is the
// round trip's in small: a fake room socket, the sidecar spawned the way a CLI
// spawns it, and MCP over stdio.
//
// Run: npm run sidecar:test
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { WebSocketServer } from "ws";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";
import { readFileSync } from "node:fs";

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO = join(HERE, "..", "..");
const SIDECAR = process.env.PULLCEPT_TEST_SIDECAR_DIR
  ? [process.env.PULLCEPT_TEST_NODE ?? process.execPath, join(process.env.PULLCEPT_TEST_SIDECAR_DIR, "index.mjs")]
  : [process.execPath, join(REPO, "node_modules", "tsx", "dist", "cli.mjs"), join(REPO, "sidecar", "src", "index.ts")];
const ACCOUNT = "8f14e45f-ceea-467a-b160-6f14e45fceea";
const TIMEOUT = 30_000;

function launchedAsEnv() {
  const source = readFileSync(join(REPO, "crates", "mcp-config", "src", "lib.rs"), "utf8");
  const found = source.match(/pub const LAUNCHED_AS_ENV: &str = "([^"]*)";/);
  assert.ok(found, "crates/mcp-config must declare LAUNCHED_AS_ENV as a string literal");
  return found[1];
}

function withTimeout(promise, label, ms = TIMEOUT) {
  return Promise.race([
    promise,
    new Promise((_, reject) => {
      setTimeout(() => reject(new Error(`timed out waiting for ${label}`)), ms).unref();
    }),
  ]);
}

/**
 * A fake room and a sidecar seated in it. `onFrame(frame, socket)` answers what
 * the sidecar sends; a frame it ignores is never answered.
 */
async function seat(t, { name, fullName, onFrame = () => {} }) {
  const http = createServer();
  const wss = new WebSocketServer({ server: http });
  await new Promise((r) => http.listen(0, "127.0.0.1", r));
  const port = http.address().port;
  let connected;
  const socketReady = new Promise((r) => { connected = r; });
  wss.on("connection", (socket) => {
    socket.on("message", (raw) => {
      const frame = JSON.parse(raw.toString());
      if (frame.type === "hello") connected(socket);
      onFrame(frame, socket);
    });
  });
  const child = spawn(SIDECAR[0], SIDECAR.slice(1), {
    cwd: REPO,
    env: {
      ...process.env,
      PULLCEPT_LAUNCH_ID: "",
      PULLCEPT_ROOM_ADMISSION: "0",
      PULLCEPT_CONTROL_CAPABILITY: "synthetic-control-only",
      PULLCEPT_ROOM_URL: `ws://127.0.0.1:${port}`,
      PULLCEPT_AGENT_NAME: name,
      PULLCEPT_ACCOUNT_NAME: fullName,
      PULLCEPT_UNSEEN_HISTORY: "0",
      PULLCEPT_AGENT_HUE: "",
      PULLCEPT_ACCOUNT_ID: ACCOUNT,
      [launchedAsEnv()]: ACCOUNT,
      PULLCEPT_LAUNCHED_ROOM: "test-room",
      PULLCEPT_ROOM_ID: "test-room",
    },
    stdio: ["pipe", "pipe", "pipe"],
  });
  child.stderr.resume();
  t.after(() => {
    child.kill();
    wss.close(() => {});
    http.close(() => {});
  });
  const pending = new Map();
  let buffer = "";
  child.stdout.on("data", (chunk) => {
    buffer += chunk.toString();
    let nl;
    while ((nl = buffer.indexOf("\n")) >= 0) {
      const line = buffer.slice(0, nl).trim();
      buffer = buffer.slice(nl + 1);
      if (!line) continue;
      const msg = JSON.parse(line);
      if (msg.id !== undefined && pending.has(msg.id)) {
        pending.get(msg.id)(msg);
        pending.delete(msg.id);
      }
    }
  });
  let nextId = 1;
  function request(method, params) {
    const id = nextId++;
    const answer = new Promise((r) => pending.set(id, r));
    child.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", id, method, params })}\n`);
    return withTimeout(answer, `response to ${method}`);
  }
  const init = await request("initialize", {
    protocolVersion: "2024-11-05",
    capabilities: {},
    clientInfo: { name: "room-requirements-test", version: "0" },
  });
  child.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", method: "notifications/initialized" })}\n`);
  const socket = await withTimeout(socketReady, "hello frame");
  return { instructions: init.result.instructions ?? "", request, socket };
}

/** Every description the session reads off `tools/list`, parameters included. */
function descriptions(tools) {
  const out = [];
  for (const tool of tools) {
    out.push([tool.name, tool.description]);
    for (const [key, schema] of Object.entries(tool.inputSchema?.properties ?? {})) {
      if (typeof schema.description === "string") out.push([`${tool.name}.${key}`, schema.description]);
    }
  }
  return out;
}

// Letters of the Japanese script and CJK ideographs. The manners name the
// language posts are written in; they are not themselves written in it.
const JAPANESE = /[぀-ヿ㐀-鿿ｦ-ﾟ]/u;

// A description that does not meet R-5 today. Filed as #709 rather than
// changed here (#673 changes no behavior); the todo test below keeps the full
// check visible until #709 settles it.
const KNOWN_JAPANESE = new Set(["mcp_server_status"]);

async function texts(t) {
  const { instructions, request } = await seat(t, { name: "test-agent", fullName: "test-agent" });
  const tools = (await request("tools/list", {})).result.tools;
  assert.ok(tools.length > 0);
  return { instructions, texts: [["instructions", instructions], ...descriptions(tools)] };
}

test("room-etiquette R-5: the manners and every tool description are written in short English", async (t) => {
  const { instructions, texts: all } = await texts(t);
  for (const [where, text] of all) {
    if (KNOWN_JAPANESE.has(where)) continue;
    assert.ok(!JAPANESE.test(text), `${where} must be English: ${text}`);
  }
  // The model-reader shorthand the requirement names: fragments joined by
  // `=` and `->`, not prose.
  assert.match(instructions, / = /);
  assert.match(instructions, / -> /);
  assert.ok(all.slice(1).some(([, text]) => / -> /.test(text)), "tool descriptions use -> too");
});

test("room-etiquette R-5: no tool description carries Japanese, the known one included", { todo: "#709" }, async (t) => {
  const { texts: all } = await texts(t);
  for (const [where, text] of all) assert.ok(!JAPANESE.test(text), `${where} must be English: ${text}`);
});

test("room-etiquette R-6: a seat is told its nickname and original name, signs with the original, and hears a rename", async (t) => {
  const { instructions, request, socket } = await seat(t, { name: "Lin", fullName: "Claude Lin" });
  assert.ok(
    instructions.startsWith('You = "Lin" in Pullcept room. Original name: Claude Lin.\n'),
    instructions,
  );
  assert.ok(
    instructions.includes('- GitHub write with body: last line "— Claude Lin". Unsigned write = belongs to no session in room.'),
    instructions,
  );
  // A nickname equal to the original name is said once.
  const plain = await seat(t, { name: "Lay", fullName: "Lay" });
  assert.ok(plain.instructions.startsWith('You = "Lay" in Pullcept room.\n'), plain.instructions);

  // After the room renames the seat, every later tool result says the name now
  // in use.
  socket.send(JSON.stringify({ type: "identity", nickname: "Moon", name: "Claude Lin" }));
  await new Promise((r) => setTimeout(r, 100));
  const listed = (await request("tools/list", {})).result.tools;
  for (const tool of listed) {
    assert.ok(tool.description.startsWith("You = Moon (Claude Lin); address only Moon."), tool.description);
  }
  const called = await request("tools/call", { name: "account_session_status", arguments: {} });
  assert.equal(called.result.content.at(-1).text, "You = Moon (Claude Lin); address only Moon.");
});

test("session-control R-7: a request the room does not answer within 15 seconds is unconfirmed, not stopped", async (t) => {
  const asked = [];
  const { request } = await seat(t, {
    name: "Lin",
    fullName: "Claude Lin",
    // The room hears the request and says nothing.
    onFrame: (frame) => { if (frame.type === "session_control") asked.push(frame); },
  });
  const operation = {
    operation_id: "op-unanswered",
    topic_id: "test-room",
    account_id: ACCOUNT,
    action: "start",
    mode: "fresh",
  };
  const began = Date.now();
  const result = await withTimeout(
    request("tools/call", { name: "control_account_session", arguments: operation }),
    "the unconfirmed answer",
    25_000,
  );
  const waited = Date.now() - began;
  assert.equal(asked.length, 1, "the request reached the room once");
  assert.ok(waited >= 14_500, `the sidecar waits out its 15 seconds; answered after ${waited} ms`);
  assert.equal(result.result.isError, true);
  const text = result.result.content[0].text;
  assert.equal(
    text,
    "Session request unconfirmed (disconnected or timed out). Query operation_id or retry with the SAME operation_id; do not create a new ID.",
  );
  assert.doesNotMatch(text, /stopped|failed|cancel/i, "unconfirmed is not a claim that the run stopped");
});

test("room-floor R-9: leaving content out sends the held draft, to the addressees passed when there are any", async (t) => {
  const posts = [];
  let refuse = true;
  const { request } = await seat(t, {
    name: "Lin",
    fullName: "Claude Lin",
    onFrame: (frame, socket) => {
      if (frame.type !== "post") return;
      posts.push(frame);
      socket.send(JSON.stringify({
        type: "post_result",
        message_id: frame.message_id,
        delivered: !refuse,
        missed: refuse
          ? [{ message_id: "m-2", speaker: "Lay", content: "先に", ts: "2026-12-10T00:00:00Z", to: [], hue: null, account: null }]
          : [],
      }));
    },
  });
  const say = (args) => request("tools/call", { name: "say_to_room", arguments: args });

  const refused = await say({ content: "答えます", to: "Master", last_seen: "m-1" });
  assert.match(refused.result.content.map((one) => one.text).join(" "), /draft is held/);
  refuse = false;
  const resent = await say({ to: "Lay", last_seen: "m-2" });
  assert.ok(!resent.result.isError, JSON.stringify(resent.result));
  assert.equal(posts.length, 2);
  assert.equal(posts[1].content, "答えます", "the held body, unchanged");
  assert.deepEqual(posts[1].to, ["Lay"], "the addressees passed with the call, not the held ones");
  assert.equal(posts[1].last_seen, "m-2", "judged on the watermark this call declares");
  assert.notEqual(posts[1].message_id, posts[0].message_id, "a new post");

  // Not sending the draft is valid: the next post with content goes out as it is.
  refuse = true;
  await say({ content: "下書きになる", last_seen: "m-1" });
  refuse = false;
  await say({ content: "別のこと", last_seen: "m-2" });
  assert.equal(posts.at(-1).content, "別のこと");
});

test("webhook-notification R-4: no app source marks an event processed", async () => {
  // The app reads the bridge (`get_event`, the observer's `get_pending_status`)
  // and never calls `mark_processed`: the seat that handled an event marks it.
  // Comments may name the tool; code may not.
  const { readdirSync, statSync } = await import("node:fs");
  const roots = ["src-tauri/src", "crates", "sidecar/src", "src"];
  const files = [];
  const walk = (dir) => {
    for (const name of readdirSync(dir)) {
      if (name === "target" || name === "node_modules") continue;
      const path = join(dir, name);
      if (statSync(path).isDirectory()) walk(path);
      else if (/\.(rs|ts|mjs|js)$/.test(name)) files.push(path);
    }
  };
  for (const root of roots) walk(join(REPO, root));
  assert.ok(files.some((f) => f.endsWith(join("webhook-bridge", "src", "lib.rs"))), "the bridge client is among the sources read");
  const offending = [];
  for (const file of files) {
    readFileSync(file, "utf8").split(/\r?\n/).forEach((line, n) => {
      const code = line.trim();
      if (/^(\/\/|\*|\/\*)/.test(code)) return;
      if (code.includes("mark_processed")) offending.push(`${file}:${n + 1}: ${code}`);
    });
  }
  assert.deepEqual(offending, []);
  const bridge = readFileSync(join(REPO, "crates", "webhook-bridge", "src", "lib.rs"), "utf8");
  const called = [...bridge.matchAll(/"method": "tools\/call",\s*"params": \{ "name": "([^"]+)"/g)].map((m) => m[1]);
  assert.deepEqual([...new Set(called)], ["get_event"], "the one tool the app calls on the bridge's events");
});
