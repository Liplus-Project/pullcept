// Resolves once a Codex child has ended and everything it wrote was read, then
// closes its stdout. `codex app-server` leaves a git process that keeps the
// same pipe open for seconds, so "close" alone may come far too late (#830).
const QUIET_MS = 50;
export function outputAfterExit(child) {
  return new Promise(accept => {
    child.once("close", accept);
    child.once("exit", () => {
      let arrived = true;
      child.stdout.on("data", () => { arrived = true; });
      // The exit notice can overtake output still in the pipe. setImmediate runs
      // after pending reads, so a late timer cannot take unread output for silence.
      const check = () => {
        if (arrived) { arrived = false; setTimeout(() => setImmediate(check), QUIET_MS); }
        else { child.stdout.destroy(); accept(); }
      };
      check();
    });
  });
}
