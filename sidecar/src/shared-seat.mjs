// The thread config carries only a disposable path, never room credentials.
import { readFileSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
// After the file: what the sidecar is run with on this Node.js — `<runner>
// <entry>` in a development tree, the bundled `<entry>` alone in an install
// (#699). The first is imported with the rest as its argv.
const [file, ...launch] = process.argv.slice(2);
try {
  const values = JSON.parse(readFileSync(file, "utf8"));
  for (const [key, value] of Object.entries(values)) {
    if (!key.startsWith("PULLCEPT_") || typeof value !== "string") throw new Error();
    process.env[key] = value;
  }
  writeFileSync(file.replace(/\.json$/, ".ready"), "ready", {mode: 0o600});
  if (!launch.length) throw new Error();
  process.argv = [process.execPath, ...launch];
  await import(pathToFileURL(launch[0]).href);
} catch {
  // Do not expose native arguments, file contents, URLs, or credentials.
  process.stderr.write("Pullcept seat admission is no longer available.\n");
  process.exitCode = 1;
}
