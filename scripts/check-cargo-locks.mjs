// Fails when a committed Cargo.lock no longer matches its Cargo.toml, or the
// Cargo.toml of a crate it depends on by path (#751). Without --locked cargo
// rewrites such a lock silently, so the other cargo steps do not notice.
//
// The locks are the ones git tracks, so a new crate is covered by committing
// its lock. Every lock is checked before exiting, and each failing one is named.
//
// Run: node scripts/check-cargo-locks.mjs [repository root]
import { execFileSync, spawnSync } from "node:child_process";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(process.argv[2] ?? fileURLToPath(new URL("..", import.meta.url)));
const locks = execFileSync("git", ["ls-files", "-z", "--", ":(glob)**/Cargo.lock"], { cwd: root, encoding: "utf8" })
  .split("\0")
  .filter(Boolean);
if (locks.length === 0) {
  console.error(`no Cargo.lock is tracked under ${root}`);
  process.exit(1);
}

const failed = [];
for (const lock of locks) {
  const manifest = join(root, dirname(lock), "Cargo.toml");
  const { status, error, stderr } = spawnSync("cargo", ["metadata", "--locked", "--format-version", "1", "--manifest-path", manifest], {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
    maxBuffer: 256 * 1024 * 1024,
  });
  if (status === 0) {
    console.log(`ok   ${lock}`);
    continue;
  }
  failed.push(lock);
  console.error(`FAIL ${lock}\n${error?.message ?? stderr.trim()}`);
}

if (failed.length > 0) {
  console.error(`\n${failed.length} of ${locks.length} Cargo.lock files failed the --locked check: ${failed.join(", ")}`);
  console.error("If a lock is out of date, run `cargo metadata --format-version 1 --manifest-path <crate>/Cargo.toml` without --locked and commit it.");
  process.exit(1);
}
console.log(`${locks.length} Cargo.lock files match their Cargo.toml`);
