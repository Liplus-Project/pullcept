#!/usr/bin/env node
/**
 * Pullcept conversation reporter (#725)
 *
 * The `SessionStart` hook of a Claude Code seat. The CLI can leave the
 * conversation it was launched with and go on in another one in the same
 * terminal (a copy of it, `/clear`, `/resume`); this tells the app which one
 * the seat is in now.
 *
 * - Nothing is printed: what a `SessionStart` hook prints goes into Claude's
 *   context (Claude Code docs, `hooks`, read 2026-12-14).
 * - A background session says nothing. The copy `/fork` makes is launched with
 *   this seat's `--settings`, so it runs this hook too, while the seat stays in
 *   its own conversation. `CLAUDE_JOB_DIR` is set in every background session
 *   and in no other (same docs, `env-vars` and `agent-view`).
 * - Failing is silent: the seat starts without it.
 */
const env = process.env;
const url = process.argv[2];

async function report() {
  if (!url || !env.PULLCEPT_ROOM_TOKEN || !env.PULLCEPT_CLAUDE_LAUNCH || env.CLAUDE_JOB_DIR) return;
  let raw = "";
  for await (const chunk of process.stdin) {
    raw += chunk;
    if (raw.length > 1024 * 1024) return;
  }
  const { hook_event_name, session_id, source, agent_id } = JSON.parse(raw);
  await fetch(url, {
    method: "POST",
    headers: {
      "Content-Type": "application/json",
      Authorization: `Bearer ${env.PULLCEPT_ROOM_TOKEN}`,
      "X-Pullcept-Claude-Launch": env.PULLCEPT_CLAUDE_LAUNCH,
    },
    body: JSON.stringify({ hook_event_name, session_id, source, agent_id }),
    signal: AbortSignal.timeout(3000),
  });
}

await report().catch(() => {});
