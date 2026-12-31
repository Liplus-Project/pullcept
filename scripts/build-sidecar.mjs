// Builds what the installed app runs its sidecar with (#699): the sidecar as
// plain JavaScript, and the Node.js the installer ships to run it.
//
//   node scripts/build-sidecar.mjs            bundle into sidecar/dist/ and fetch node.exe
//   node scripts/build-sidecar.mjs --no-node  bundle only
//
// The installed app has no repository beside it: no node_modules, no tsx, and
// on a PC without Node.js no `node` on PATH. So the sidecar is bundled here,
// and the installer carries both (src-tauri/tauri.bundle.conf.json):
//
//   sidecar/dist/index.mjs            sidecar/src/index.ts and its packages, one file
//   sidecar/dist/webhook-bridge.mjs   the wrapper and github-webhook-mcp, one file
//   sidecar/dist/<helper>.mjs         the helpers, copied as they are (Node built-ins only)
//   src-tauri/binaries/node-<target triple>.exe   Node.js, pinned below by version and SHA-256
//
// A development tree keeps running sidecar/src through tsx; nothing here is
// read by `tauri dev` (session.rs `resolve_sidecar`).
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const REPO = join(dirname(fileURLToPath(import.meta.url)), "..");
export const SIDECAR_SRC = join(REPO, "sidecar", "src");
export const SIDECAR_DIST = join(REPO, "sidecar", "dist");
export const BINARIES = join(REPO, "src-tauri", "binaries");

/**
 * The Node.js the installer ships. Raise all three together, from
 * https://nodejs.org/dist/v<version>/SHASUMS256.txt (the `win-x64/node.exe`
 * line), and replace scripts/node-licence/LICENSE with that tag's LICENSE
 * (THIRD-PARTY-NOTICES.txt carries it).
 */
export const NODE_VERSION = "22.24.0";
const NODE_SHA256 = "f691be7921d1e32d13307f3ed4ef16958d2ea36b69586c5a51043cbd220ca825";
const NODE_URL = `https://nodejs.org/dist/v${NODE_VERSION}/win-x64/node.exe`;

/** The targets the pinned node.exe runs on. */
const TARGETS = new Set(["x86_64-pc-windows-msvc", "x86_64-pc-windows-gnu"]);

/** Bundled: they import npm packages, or TypeScript. */
const BUNDLED = { "index.mjs": "index.ts", "webhook-bridge.mjs": "webhook-bridge.mjs" };

/**
 * Copied as written: each imports only Node built-ins and files in this list,
 * and several are found beside the entry by name (`status.mjs`,
 * `shared-seat.mjs`, …) or check `import.meta.url` against `process.argv[1]`,
 * which bundling one into another would break.
 */
export const COPIED = [
  "status.mjs",
  "claude-session.mjs",
  "shared-seat.mjs",
  "codex-session.mjs",
  "codex-character.mjs",
  "codex-output.mjs",
  "codex-project.mjs",
  "codex-style.mjs",
  "codex-style-setup.mjs",
];

/**
 * github-webhook-mcp reads its own version with
 * `createRequire(import.meta.url)` + `require("../package.json")`
 * (server/index.js:53-54). Bundled, `import.meta.url` is the bundle's, and
 * there is no package.json above it in the install, so the bridge would end
 * on start. The version is inlined instead (#699). When the package stops
 * reading it that way the pattern no longer matches and this does nothing;
 * `checkBundle` still refuses any bundle that reads ../package.json.
 */
const inlinePackageVersion = {
  name: "inline-github-webhook-mcp-version",
  setup(build) {
    build.onLoad({ filter: /[\\/]github-webhook-mcp[\\/]server[\\/]index\.js$/ }, (args) => {
      const source = readFileSync(args.path, "utf8");
      const manifest = JSON.parse(readFileSync(join(dirname(args.path), "..", "package.json"), "utf8"));
      const contents = source.replace(
        /const require = createRequire\(import\.meta\.url\);\s*const \{ version: PACKAGE_VERSION \} = require\("\.\.\/package\.json"\);/,
        `const PACKAGE_VERSION = ${JSON.stringify(manifest.version)};`,
      );
      return { contents, loader: "js" };
    });
  },
};

/**
 * esbuild's options for the two bundles. CommonJS packages (ws) call
 * `require` for Node built-ins; an ESM bundle has none, so the banner gives
 * it one. ws's optional native add-ons are left out: it loads them in a
 * try/catch and runs without them.
 */
export function bundleOptions(outdir) {
  return {
    entryPoints: Object.entries(BUNDLED).map(([out, src]) => ({ in: join(SIDECAR_SRC, src), out: out.replace(/\.mjs$/, "") })),
    outdir,
    outExtension: { ".js": ".mjs" },
    bundle: true,
    platform: "node",
    format: "esm",
    target: "node22",
    external: ["bufferutil", "utf-8-validate"],
    banner: { js: 'import { createRequire as __pullceptRequire } from "node:module"; const require = __pullceptRequire(import.meta.url);' },
    plugins: [inlinePackageVersion],
    legalComments: "none",
    logLevel: "warning",
    metafile: true,
  };
}

/** Refuse a bundle that would still look for files beside a package. */
export function checkBundle(dir) {
  for (const name of Object.keys(BUNDLED)) {
    const text = readFileSync(join(dir, name), "utf8");
    if (text.includes('require("../package.json")')) {
      throw new Error(`${name} still reads ../package.json at run time (#699)`);
    }
  }
}

/** Bundle and copy into sidecar/dist/, replacing what was there. */
export async function buildSidecar() {
  const { build } = await import("esbuild");
  rmSync(SIDECAR_DIST, { recursive: true, force: true });
  mkdirSync(SIDECAR_DIST, { recursive: true });
  await build(bundleOptions(SIDECAR_DIST));
  for (const name of COPIED) copyFileSync(join(SIDECAR_SRC, name), join(SIDECAR_DIST, name));
  checkBundle(SIDECAR_DIST);
}

/** The Rust target the installer is being built for. */
export function targetTriple() {
  const fromTauri = process.env.TAURI_ENV_TARGET_TRIPLE;
  if (fromTauri) return fromTauri;
  const host = /^host: (\S+)$/m.exec(execFileSync("rustc", ["-vV"], { encoding: "utf8" }))?.[1];
  if (!host) throw new Error("could not read the Rust host target from rustc -vV");
  return host;
}

/** Where tauri's `bundle.externalBin` (`binaries/node`) looks for node.exe. */
export function nodeBinary(triple = targetTriple()) {
  return join(BINARIES, `node-${triple}.exe`);
}

const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");

/** Whether `path` is there and is the pinned node.exe. */
const pinned = (path) => existsSync(path) && sha256(readFileSync(path)) === NODE_SHA256;

/**
 * Fetch the pinned node.exe, unless the one there already has its hash, and
 * put it under every target name it runs on. The bundler names the file by the
 * target it bundles for, which need not be the one cargo built with: a
 * `-gnu` host toolchain still bundles as `-msvc` (measured, tauri-cli 2.11).
 * Returns the path for `triple`.
 */
export async function fetchNode(triple = targetTriple()) {
  if (!TARGETS.has(triple)) throw new Error(`no pinned Node.js for ${triple}`);
  const names = [...TARGETS].map(nodeBinary);
  let source = names.find(pinned);
  if (!source) {
    const response = await fetch(NODE_URL);
    if (!response.ok) throw new Error(`${NODE_URL}: HTTP ${response.status}`);
    const bytes = Buffer.from(await response.arrayBuffer());
    const got = sha256(bytes);
    if (got !== NODE_SHA256) throw new Error(`${NODE_URL}: SHA-256 ${got}, expected ${NODE_SHA256}`);
    mkdirSync(BINARIES, { recursive: true });
    source = nodeBinary(triple);
    const partial = `${source}.partial`;
    writeFileSync(partial, bytes);
    renameSync(partial, source);
  }
  for (const name of names) if (!pinned(name)) copyFileSync(source, name);
  return nodeBinary(triple);
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  await buildSidecar();
  console.log(`sidecar bundled into ${SIDECAR_DIST}`);
  if (!process.argv.includes("--no-node")) console.log(`Node.js ${NODE_VERSION}: ${await fetchNode()}`);
}
