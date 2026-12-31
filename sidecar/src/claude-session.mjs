#!/usr/bin/env node
/**
 * Pullcept conversation reporter (#725)
 *
 * The `SessionStart` hook of a Claude Code seat. The CLI can leave the
 * conversation it was launched with and go on in another one in the same
 * terminal (a copy of it, `/clear`, `/resume`); this tells the app which one
 * the seat is in now.
 *
 * - Nothing goes to stdout: what a `SessionStart` hook prints there goes into
 *   Claude's context (Claude Code docs, `hooks`, read 2026-12-14).
 * - A background session says nothing. The copy `/fork` makes is launched with
 *   this seat's `--settings`, so it runs this hook too, while the seat stays in
 *   its own conversation. `CLAUDE_JOB_DIR` is set in every background session
 *   and in no other (same docs, `env-vars` and `agent-view`).
 * - Failing never stops the seat: it exits 0, and one line on stderr names the
 *   kind of failure and nothing else (no token, launch mark, address, body or
 *   error text). "Claude never sees stderr from a hook that exits 0"; it is
 *   read in the debug log (same docs, "Exit code 0", read 2026-12-30).
 */
const env = process.env;
const url = process.argv[2];
const TIMED_OUT = "timed out";

/** What this seat's conversation is, or `undefined` when stdin does not say. */
async function read() {
  let raw = "";
  try {
    for await (const chunk of process.stdin) {
      raw += chunk;
      if (raw.length > 1024 * 1024) return undefined;
    }
    const { hook_event_name, session_id, source, agent_id } = JSON.parse(raw);
    return { hook_event_name, session_id, source, agent_id };
  } catch {
    return undefined;
  }
}

/** One POST to the app; the kind of failure, or `undefined` when it went through. */
async function send(started) {
  try {
    const response = await fetch(url, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Authorization: `Bearer ${env.PULLCEPT_ROOM_TOKEN}`,
        "X-Pullcept-Claude-Launch": env.PULLCEPT_CLAUDE_LAUNCH,
      },
      body: JSON.stringify(started),
      signal: AbortSignal.timeout(3000),
    });
    return response.ok ? undefined : `the app answered ${response.status}`;
  } catch (error) {
    return error?.name === "TimeoutError" ? TIMED_OUT : "could not connect";
  }
}

/**
 * Tells the app; the kind of the last failure, or `undefined` when it went
 * through. A time-out alone is sent once more (#828): on a busy PC this process
 * can stand still past the limit before anything leaves it. A notice that
 * arrives twice names the same conversation, which changes nothing.
 */
async function report() {
  if (!url || !env.PULLCEPT_ROOM_TOKEN || !env.PULLCEPT_CLAUDE_LAUNCH || env.CLAUDE_JOB_DIR) return undefined;
  const started = await read();
  if (!started) return "could not read the input";
  const failure = await send(started);
  return failure === TIMED_OUT ? send(started) : failure;
}

const failure = await report();
if (failure) {
  process.stderr.on("error", () => {}); // A closed stderr must not fail the hook.
  process.stderr.write(`pullcept claude-session: ${failure}\n`);
}
