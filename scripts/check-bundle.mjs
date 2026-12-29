// Checks what `npm run tauri:build` produced (#699): that the installers carry
// the Node.js and the bundled sidecar the installed app runs seats with, and
// that the sidecar starts on that Node.js out of the installer's own files.
//
//   node scripts/check-bundle.mjs [target dir]   default src-tauri/target/release
//
// - the bundle must hold one NSIS setup and one MSI per language (ci-cd R-9),
//   and nothing else beside the MSIs;
// - every installer must also carry LICENSE, NOTICE.txt and the two
//   THIRD-PARTY-NOTICES files beside pullcept.exe (third-party-notices R-5);
// - each MSI is unpacked with `msiexec /a` (an administrative image: nothing is
//   installed) and must hold node.exe beside pullcept.exe and sidecar/ beside
//   them with index.mjs, webhook-bridge.mjs and the helpers;
// - the NSIS setup is listed with 7-Zip where it is on PATH (CI's runner);
// - from each unpacked MSI, node.exe runs sidecar/index.mjs and answers MCP
//   `initialize` over stdio, and runs sidecar/webhook-bridge.mjs to a clean
//   exit on stdin EOF, with no module missing.
//
// Prints the installers' sizes. Exits non-zero on the first failure.
import { execFileSync, spawn, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readdirSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { COPIED } from "./build-sidecar.mjs";
import { MSI_LANGUAGES } from "./release-verified.mjs";

const REPO = join(dirname(fileURLToPath(import.meta.url)), "..");
const TARGET = process.argv[2] ?? join(REPO, "src-tauri", "target", "release");
const SIDECAR_FILES = ["index.mjs", "webhook-bridge.mjs", ...COPIED];
/** The licence and notice files tauri.conf.json's bundle.resources puts beside pullcept.exe. */
const NOTICE_FILES = ["LICENSE", "NOTICE.txt", "THIRD-PARTY-NOTICES.txt", "THIRD-PARTY-NOTICES-RUST.txt"];

const fail = (message) => {
  console.error(`check-bundle: ${message}`);
  process.exit(1);
};

/**
 * Remove a temporary folder when the check ends. A file in it may still be held
 * for a moment (#816), so a busy one is retried a bounded number of times; one
 * that stays held throws and fails the check.
 */
const removeOnExit = (dir) =>
  process.on("exit", () => rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 }));

/** Every file under `dir`, as paths relative to it with `/`. */
function walk(dir, base = dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((one) =>
    one.isDirectory() ? walk(join(dir, one.name), base) : [relative(base, join(dir, one.name)).replaceAll("\\", "/")],
  );
}

function only(dir, suffix) {
  const found = existsSync(dir) ? readdirSync(dir).filter((name) => name.endsWith(suffix)) : [];
  if (found.length !== 1) fail(`expected one ${suffix} in ${dir}, found ${found.length}`);
  return join(dir, found[0]);
}

const mib = (path) => `${(statSync(path).size / 1048576).toFixed(1)} MiB`;

// tauri-build copies both beside the release executable too.
for (const file of ["node.exe", "sidecar/index.mjs"]) {
  if (!existsSync(join(TARGET, file))) fail(`${file} is not beside the built executable in ${TARGET}`);
}

const msiDir = join(TARGET, "bundle", "msi");
const msis = MSI_LANGUAGES.map((language) => ({ language, path: only(msiDir, `_${language}.msi`) }));
const allMsis = readdirSync(msiDir).filter((name) => name.endsWith(".msi"));
if (allMsis.length !== msis.length) fail(`expected ${msis.length} MSIs in ${msiDir}, found ${allMsis.join(", ")}`);
const nsis = only(join(TARGET, "bundle", "nsis"), "-setup.exe");
for (const { path } of msis) console.log(`MSI  ${mib(path)}  ${path}`);
console.log(`NSIS ${mib(nsis)}  ${nsis}`);

// The NSIS setup's file list, where 7-Zip can read it.
const sevenZip = spawnSync("7z", ["l", nsis], { encoding: "utf8", windowsHide: true });
if (sevenZip.error) {
  console.log("NSIS contents not listed: 7z is not on PATH");
} else {
  const listing = sevenZip.stdout.replaceAll("\\", "/");
  for (const file of ["node.exe", "sidecar/index.mjs", "sidecar/webhook-bridge.mjs"]) {
    if (!listing.includes(file)) fail(`the NSIS setup holds no ${file}`);
  }
  const entries = listing.split(/\r?\n/).map((line) => line.trim().split(/\s+/).at(-1));
  for (const file of NOTICE_FILES) {
    if (!entries.some((entry) => entry === file || entry.endsWith(`/${file}`))) fail(`the NSIS setup holds no ${file}`);
  }
  console.log("NSIS setup holds node.exe, the sidecar and the notices");
}

/** An MSI's files, unpacked without installing: its node.exe and sidecar/, once everything is found there. */
function unpackMsi({ language, path }) {
  const image = mkdtempSync(join(tmpdir(), "pullcept-msi-"));
  removeOnExit(image);
  const unpack = spawnSync("msiexec", ["/a", path, "/qn", `TARGETDIR=${image}`], { stdio: "inherit", windowsHide: true });
  if (unpack.status !== 0) fail(`msiexec /a exited ${unpack.status} on the ${language} MSI`);
  const files = walk(image);
  const exe = files.find((file) => file.toLowerCase().endsWith("/pullcept.exe"));
  if (!exe) fail(`the ${language} MSI holds no pullcept.exe`);
  const appDir = dirname(exe);
  for (const file of ["node.exe", ...SIDECAR_FILES.map((name) => `sidecar/${name}`), ...NOTICE_FILES]) {
    if (!files.includes(`${appDir}/${file}`)) fail(`the ${language} MSI holds no ${file} beside pullcept.exe`);
  }
  return { node: join(image, appDir, "node.exe"), sidecar: join(image, appDir, "sidecar") };
}

/** Run `script` of `sidecar` on `node`, send `input`, and collect until `done` or a timeout. */
function run({ node, sidecar }, script, input, env, done) {
  return new Promise((resolve) => {
    const child = spawn(node, [join(sidecar, script)], { env: { ...process.env, ...env }, windowsHide: true });
    let stdout = "";
    let stderr = "";
    const finish = (code) => {
      clearTimeout(timer);
      resolve({ code, stdout, stderr });
    };
    const timer = setTimeout(() => {
      child.kill();
      finish("timeout");
    }, 20000);
    child.stdout.on("data", (chunk) => {
      stdout += chunk;
      if (done?.(stdout)) {
        child.kill();
        finish("done");
      }
    });
    child.stderr.on("data", (chunk) => (stderr += chunk));
    child.on("exit", (code) => finish(code));
    child.stdin.end(input);
  });
}

const initialize = JSON.stringify({
  jsonrpc: "2.0",
  id: 1,
  method: "initialize",
  params: { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "check-bundle", version: "1" } },
});

for (const msi of msis) {
  const app = unpackMsi(msi);
  const version = execFileSync(app.node, ["--version"], { encoding: "utf8" }).trim();
  console.log(`${msi.language} MSI: holds the sidecar, the notices and Node.js ${version}`);

  // No room: the sidecar answers `initialize` offline (round-trip.test.mjs).
  const room = await run(app, "index.mjs", `${initialize}\n`, { PULLCEPT_ROOM_ADMISSION: "0", PULLCEPT_ROOM_URL: "", PULLCEPT_LAUNCH_ID: "" }, (out) =>
    out.includes('"pullcept-room"'),
  );
  if (room.code !== "done") fail(`the ${msi.language} MSI's sidecar/index.mjs did not answer initialize (${room.code}): ${room.stderr}`);
  console.log(`${msi.language} MSI: sidecar/index.mjs answers initialize on the bundled Node.js`);

  // A fresh home with no token file: the bridge has nothing to open and ends on EOF.
  const home = mkdtempSync(join(tmpdir(), "pullcept-bridge-home-"));
  removeOnExit(home);
  const bridge = await run(app, "webhook-bridge.mjs", "", { USERPROFILE: home, HOME: home });
  if (bridge.code !== 0 || /Cannot find (module|package)|ERR_MODULE_NOT_FOUND|package\.json/.test(bridge.stderr)) {
    fail(`the ${msi.language} MSI's sidecar/webhook-bridge.mjs exited ${bridge.code}: ${bridge.stderr}`);
  }
  console.log(`${msi.language} MSI: sidecar/webhook-bridge.mjs starts and ends on EOF on the bundled Node.js`);
}
