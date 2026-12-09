// Writes THIRD-PARTY-NOTICES.txt (#354): the copyright notices and licence
// texts of the libraries the input box's editor brings into the app, and of
// everything they depend on, at the versions package-lock.json holds.
//
//   node scripts/third-party-notices.mjs          write the file
//   node scripts/third-party-notices.mjs --check  fail when the file is stale
//
// The roots are the packages the window's code under src/ imports: the editor
// (src/composer.ts), the pairing screen (src/codex-remote.ts), Markdown
// (src/markdown.ts, #431), and since #360 the terminal (xterm) and the Tauri
// API the window calls. Their dependencies are
// followed through package-lock.json, peers included, and each package's
// licence is read from the LICENSE file it ships in node_modules. A package
// with no licence file, or with a licence outside ALLOWED, stops the run: it is
// a package to look at before it is shipped, not one to list.
//
// Since #699 the installer also carries the sidecar bundled into JavaScript
// and the Node.js that runs it (scripts/build-sidecar.mjs). The sidecar's
// packages are the ones esbuild puts into that bundle, read from its
// metafile rather than followed through the lock, and Node.js's own licence is
// the file kept for the pinned version in scripts/node-licence/LICENSE.
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { buildSync } from "esbuild";
import { bundleOptions, NODE_VERSION } from "./build-sidecar.mjs";

const REPO = join(dirname(fileURLToPath(import.meta.url)), "..");
export const NOTICES = join(REPO, "THIRD-PARTY-NOTICES.txt");

/** Browser libraries the window's code imports (#354, #360). */
export const ROOTS = [
  "@tauri-apps/api",
  "@tauri-apps/plugin-clipboard-manager",
  "@xterm/xterm",
  "@xterm/addon-fit",
  "@xterm/addon-webgl",
  "@tiptap/core",
  "@tiptap/pm",
  "@tiptap/extension-code-block",
  "@tiptap/extension-code-block-lowlight",
  "@tiptap/extension-document",
  "@tiptap/extension-paragraph",
  "@tiptap/extension-text",
  "@tiptap/extensions",
  "lowlight",
  "highlight.js",
  "qrcode",
  "marked",
  "mermaid",
  "parse5",
];

/** Node.js's licence for the pinned version (#699). */
export const NODE_LICENCE = join(REPO, "scripts", "node-licence", "LICENSE");

/**
 * The packages the sidecar bundle is made of (#699), by name, from esbuild's
 * metafile. Built in memory and without the bundle's plugin: what it changes
 * is one line of a file, not which files go in.
 */
export function sidecarPackages() {
  const { plugins: _, ...options } = bundleOptions(join(REPO, "sidecar", "dist"));
  const { metafile } = buildSync({ ...options, write: false, logLevel: "silent" });
  const names = new Set();
  for (const input of Object.keys(metafile.inputs)) {
    const nested = input.split("node_modules/").length > 2;
    const name = /^node_modules\/((?:@[^/]+\/)?[^/]+)\//.exec(input)?.[1];
    if (nested) throw new Error(`${input}: a nested package; list it by its lock key first`);
    if (name) names.add(name);
  }
  return [...names].sort();
}

/** Permissive licences only (#354: nothing GPL-like goes into the app). */
const ALLOWED = new Set(["MIT", "BSD-3-Clause", "BSD-2-Clause", "ISC", "Apache-2.0", "0BSD", "Unlicense"]);

/**
 * Packages whose package.json declares no licence (#431: khroma, pulled in by
 * mermaid), with the licence their own licence file states. The file is checked
 * to name it, so a changed licence still stops the run.
 */
const UNDECLARED = { khroma: "MIT" };

/**
 * Packages that ship their licence only as the README's `## License` section
 * (#431: fastdom, pulled in by mermaid). Named one by one, so any other package
 * without a licence file still stops the run.
 */
const README_LICENCE = new Set(["fastdom"]);

/**
 * Packages that ship only an SPDX record (#360: the Tauri clipboard plugin's
 * LICENSE.spdx), with the package whose licence files carry the same licences'
 * texts. The record's copyright line goes first, and both licences it declares
 * must be the ones the text package ships.
 */
const SPDX_LICENCE = { "@tauri-apps/plugin-clipboard-manager": "@tauri-apps/api" };

/** The SPDX record's copyright and the borrowed licence texts. */
function spdxLicence(name, version, dir, texts) {
  const record = readFileSync(join(dir, "LICENSE.spdx"), "utf8");
  const copyright = /^PackageCopyrightText: *(.+)$/m.exec(record)?.[1];
  const declared = [...record.matchAll(/^PackageLicenseDeclared: *(\S+)$/gm)].map((m) => m[1]).sort();
  if (!copyright || declared.join(" ") !== "Apache-2.0 MIT") throw new Error(`${name}@${version}: unexpected LICENSE.spdx`);
  return [`Copyright (c) ${copyright.trim()}`, texts(SPDX_LICENCE[name])].join("\n\n");
}

/**
 * Packages whose published files carry no licence (#699: github-webhook-mcp
 * ships only server/), with the NOTICE and LICENSE of the package's own
 * repository kept in scripts/npm-licences/. Named one by one, so any other
 * package without a licence file still stops the run.
 */
const UPSTREAM_LICENCE = { "github-webhook-mcp": "github-webhook-mcp.txt" };

/** The kept upstream text, for a package in UPSTREAM_LICENCE. */
function upstreamLicence(name) {
  const file = UPSTREAM_LICENCE[name];
  return file ? readFileSync(join(REPO, "scripts", "npm-licences", file), "utf8").replace(/\r\n?/g, "\n").trim() : "";
}

/** The README's `## License` section, for a package in README_LICENCE. */
function readmeLicence(name, version, dir) {
  if (!README_LICENCE.has(name)) throw new Error(`${name}@${version} ships no licence file`);
  const readme = readFileSync(join(dir, "README.md"), "utf8").replace(/\r\n?/g, "\n");
  const section = /^#+ *Licen[cs]e *\n([\s\S]*?)(?=^#+ |(?![\s\S]))/im.exec(readme);
  if (!section || !/copyright/i.test(section[1])) throw new Error(`${name}@${version}: no licence section in README.md`);
  return section[1].trim();
}

/**
 * Whether a licence expression may ship (#431): a single allowed id, or an
 * SPDX `(A OR B)` choice with at least one allowed alternative (dompurify,
 * MPL-2.0 OR Apache-2.0, is taken under Apache-2.0). The parentheses may be
 * absent (#360: @tauri-apps/api declares `Apache-2.0 OR MIT`). `AND` is not
 * accepted.
 */
function allowed(license) {
  if (typeof license !== "string") return false;
  if (ALLOWED.has(license)) return true;
  const choice = /^\((.+)\)$/.exec(license)?.[1] ?? license;
  if (!/ OR /.test(choice) || / AND /.test(choice)) return false;
  return choice.split(" OR ").some((one) => ALLOWED.has(one.trim()));
}

/** The licence files `name` ships in node_modules, joined; empty when none. */
function licenceFiles(name) {
  const dir = join(REPO, "node_modules", name);
  return readdirSync(dir)
    .filter((one) => /^(licen[cs]e|copying)([._-][a-z0-9.-]+)?$/i.test(one) && !/\.spdx$/i.test(one))
    .sort()
    .map((one) => readFileSync(join(dir, one), "utf8").replace(/\r\n?/g, "\n").trim())
    .join("\n\n");
}

/** Every package the roots reach, by name, with its version and licence, sorted. */
export function collect(sidecar = sidecarPackages()) {
  const lock = JSON.parse(readFileSync(join(REPO, "package-lock.json"), "utf8")).packages;
  const found = new Map();
  // Exactly what the bundle holds: its dependencies are in the list already
  // when they were bundled, and not shipped when they were not.
  for (const name of sidecar) {
    const entry = lock[`node_modules/${name}`];
    if (!entry) throw new Error(`${name} is not in package-lock.json at the top level`);
    found.set(name, entry);
  }
  const queue = [...ROOTS];
  while (queue.length) {
    const name = queue.shift();
    if (found.has(name)) continue;
    const entry = lock[`node_modules/${name}`];
    if (!entry) throw new Error(`${name} is not in package-lock.json at the top level`);
    found.set(name, entry);
    // qrcode's browser entry imports only dijkstrajs; pngjs and yargs are
    // server/CLI dependencies and are absent from Vite's browser bundle.
    // fastdom's strictdom is used only by fastdom-strict.js, which mermaid does not
    // import (it imports fastdom and fastdom-promised, #431).
    const dependencies =
      name === "qrcode" ? ["dijkstrajs"] : name === "fastdom" ? [] : Object.keys(entry.dependencies ?? {});
    queue.push(...dependencies, ...Object.keys(entry.peerDependencies ?? {}));
  }
  return [...found.entries()]
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([name, entry]) => {
      const license = entry.license ?? UNDECLARED[name];
      if (!allowed(license)) throw new Error(`${name}@${entry.version}: licence ${license} is not allowed`);
      const dir = join(REPO, "node_modules", name);
      const installed = JSON.parse(readFileSync(join(dir, "package.json"), "utf8")).version;
      if (installed !== entry.version) throw new Error(`${name}: node_modules has ${installed}, the lock ${entry.version}`);
      // One licence file, or one per licence of a choice (#360: the Tauri
      // packages ship LICENSE_MIT and LICENSE_APACHE-2.0): every one is kept.
      const text = Object.hasOwn(SPDX_LICENCE, name)
        ? spdxLicence(name, entry.version, dir, licenceFiles)
        : licenceFiles(name) || upstreamLicence(name) || readmeLicence(name, entry.version, dir);
      if (!entry.license && !text.includes(`${license} License`)) throw new Error(`${name}@${entry.version}: licence file is not ${license}`);
      return { name, version: entry.version, license, text };
    });
}

/** Node.js as the installer ships it (#699). */
export function nodeRuntime() {
  return {
    name: "Node.js",
    version: NODE_VERSION,
    license: "MIT and bundled third-party licences",
    text: readFileSync(NODE_LICENCE, "utf8").replace(/\r\n?/g, "\n").trim(),
  };
}

/** The file's text. */
export function render(packages, node = nodeRuntime()) {
  const rule = "=".repeat(78);
  const head = [
    "Pullcept: third-party notices",
    "",
    "Pullcept includes the following libraries in its window (the terminal, the",
    "Tauri API, the input box's editor, code colouring, local pairing QR and post",
    "Markdown / diagrams, #354 / #360 / #419 / #431) and in its sidecar, which",
    "the installer carries as JavaScript together with the Node.js that runs it",
    "(#699). Each has the version shipped, its licence, and the licence text and",
    "copyright notice it is distributed under. Generated by",
    "scripts/third-party-notices.mjs from package-lock.json, the packages' own",
    "licence files, and Node.js's LICENSE for the version shipped.",
    "",
    ...[...packages, node].map((one) => `- ${one.name} ${one.version} (${one.license})`),
  ];
  const bodies = [...packages, node].map((one) => [rule, `${one.name} ${one.version} (${one.license})`, rule, "", one.text].join("\n"));
  return [head.join("\n"), ...bodies].join("\n\n") + "\n";
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const text = render(collect());
  if (process.argv.includes("--check")) {
    const current = readFileSync(NOTICES, "utf8").replace(/\r\n?/g, "\n");
    if (current !== text) {
      console.error("THIRD-PARTY-NOTICES.txt is stale: run node scripts/third-party-notices.mjs");
      process.exit(1);
    }
  } else {
    writeFileSync(NOTICES, text);
  }
}
