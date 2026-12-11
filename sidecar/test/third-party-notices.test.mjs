// The licences shipped with the input box's editor (#354): THIRD-PARTY-NOTICES.txt
// matches the versions the lock holds, every library src/composer.ts imports
// is covered, and the file goes into the installer.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { collect, render, NOTICES, ROOTS } from "../../scripts/third-party-notices.mjs";

// LF, whatever the checkout wrote.
const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8").replace(/\r\n?/g, "\n");

test("THIRD-PARTY-NOTICES.txt is what the script writes from the lock (run it after a bump)", () => {
  assert.equal(readFileSync(NOTICES, "utf8").replace(/\r\n?/g, "\n"), render(collect()));
});

test("every package src/composer.ts imports is a root of the notices and a dependency of the app", () => {
  const imported = [...read("../../src/composer.ts").matchAll(/^import .* from "([^".][^"]*)";$/gm)].map(([, spec]) => {
    const parts = spec.split("/");
    return spec.startsWith("@") ? parts.slice(0, 2).join("/") : parts[0];
  });
  assert.ok(imported.length >= 10, "the imports were read");
  const dependencies = JSON.parse(read("../../package.json")).dependencies;
  for (const name of new Set(imported)) {
    assert.ok(ROOTS.includes(name), `${name} is imported but not in ROOTS`);
    assert.ok(name in dependencies, `${name} is imported but not a dependency`);
  }
});

test("the installer carries the notices", () => {
  const resources = JSON.parse(read("../../src-tauri/tauri.conf.json")).bundle.resources;
  assert.equal(resources["../THIRD-PARTY-NOTICES.txt"], "THIRD-PARTY-NOTICES.txt");
  assert.equal(resources["../NOTICE.txt"], "NOTICE.txt");
});


test("local QR's browser renderer and browser dependency carry notices", () => {
  const packages=collect().map(p=>p.name);
  assert.ok(ROOTS.includes("qrcode"));
  assert.ok(packages.includes("qrcode"));
  assert.ok(packages.includes("dijkstrajs"));
  assert.ok(!packages.includes("yargs"));
  assert.ok(!packages.includes("pngjs"));
});

test("the post renderer's libraries are roots of the notices and dependencies of the app (#431)", () => {
  const dependencies = JSON.parse(read("../../package.json")).dependencies;
  const imported = [...read("../../src/markdown.ts").matchAll(/(?:from |import\()"([^".][^"]*)"/g)].map(([, spec]) => spec);
  assert.deepEqual([...new Set(imported)].sort(), ["marked", "mermaid"]);
  for (const name of ["marked", "mermaid"]) {
    assert.ok(ROOTS.includes(name), `${name} is imported but not in ROOTS`);
    assert.ok(name in dependencies, `${name} is imported but not a dependency`);
  }
  const packages = collect().map(p => p.name);
  assert.ok(packages.includes("dompurify"));
  assert.ok(!packages.includes("elkjs"), "EPL-2.0 elkjs is not shipped");
  assert.ok(!packages.includes("strictdom"), "fastdom-strict is not imported");
});

test("THIRD-PARTY-NOTICES-RUST.txt lists only crates at the versions Cargo.lock holds, and ships (#360)", async () => {
  const { RUST_NOTICES, listed } = await import("../../scripts/rust-notices.mjs");
  const crates = listed(readFileSync(RUST_NOTICES, "utf8"));
  assert.ok(crates.length > 200, "the crates were read");
  const locked = new Set(
    [...read("../../src-tauri/Cargo.lock").matchAll(/^name = "([^"]+)"\nversion = "([^"]+)"/gm)].map(([, n, v]) => `${n} ${v}`),
  );
  for (const one of crates) assert.ok(locked.has(one), `${one} is not in Cargo.lock: run node scripts/rust-notices.mjs`);
  assert.ok(crates.includes("tauri " + [...locked].find((one) => one.startsWith("tauri ")).split(" ")[1]));
  const resources = JSON.parse(read("../../src-tauri/tauri.conf.json")).bundle.resources;
  assert.equal(resources["../THIRD-PARTY-NOTICES-RUST.txt"], "THIRD-PARTY-NOTICES-RUST.txt");
});

test("the sidecar bundle's packages and the shipped Node.js carry notices, and the installer carries both (#699)", async () => {
  const { sidecarPackages, NODE_LICENCE } = await import("../../scripts/third-party-notices.mjs");
  const { NODE_VERSION } = await import("../../scripts/build-sidecar.mjs");
  const notices = readFileSync(NOTICES, "utf8").replace(/\r\n?/g, "\n");
  const bundled = sidecarPackages();
  for (const name of ["@modelcontextprotocol/sdk", "ws", "github-webhook-mcp"]) assert.ok(bundled.includes(name), `${name} is in the bundle`);
  assert.ok(!bundled.includes("tsx"), "the runner is not shipped");
  const listed = notices.split("\n").filter((line) => line.startsWith("- ")).map((line) => line.slice(2).split(" (")[0]);
  const names = listed.map((line) => line.slice(0, line.lastIndexOf(" ")));
  for (const name of bundled) assert.ok(names.includes(name), `${name} is bundled but has no notice`);
  assert.ok(listed.includes(`Node.js ${NODE_VERSION}`), "the shipped Node.js is listed at its version");
  assert.ok(notices.includes(readFileSync(NODE_LICENCE, "utf8").replace(/\r\n?/g, "\n").trim()));
  const bundle = JSON.parse(read("../../src-tauri/tauri.bundle.conf.json")).bundle;
  assert.deepEqual(bundle.externalBin, ["binaries/node"]);
  assert.equal(bundle.resources["../sidecar/dist/"], "sidecar/");
});

test("THIRD-PARTY-NOTICES-RUST.txt is what the script writes from cargo metadata (run it after a crate bump)", async () => {
  const { RUST_NOTICES, collect, render } = await import("../../scripts/rust-notices.mjs");
  assert.equal(readFileSync(RUST_NOTICES, "utf8").replace(/\r\n?/g, "\n"), render(collect()));
});

test("the Rust notices take only allowed licences and stop on a crate with none (third-party-notices R-4)", async () => {
  const { collect } = await import("../../scripts/rust-notices.mjs");
  const { mkdtempSync, mkdirSync, writeFileSync, rmSync } = await import("node:fs");
  const { tmpdir } = await import("node:os");
  const { join } = await import("node:path");
  const home = mkdtempSync(join(tmpdir(), "pullcept-rust-notices-"));
  try {
    /** A fake `cargo metadata` of the app reaching `crates` as normal dependencies. */
    const meta = (crates, dev = []) => {
      const packages = [...crates, ...dev].map((one) => {
        const dir = join(home, `${one.name}-${one.version ?? "1.0.0"}`);
        mkdirSync(dir, { recursive: true });
        if (one.licenceFile) writeFileSync(join(dir, one.licenceFile), `${one.name} licence text\n`);
        return {
          id: one.name,
          name: one.name,
          version: one.version ?? "1.0.0",
          license: one.license,
          source: "registry+https://github.com/rust-lang/crates.io-index",
          manifest_path: join(dir, "Cargo.toml"),
        };
      });
      const deps = (names, kind) => names.map((one) => ({ pkg: one.name, dep_kinds: [{ kind, target: null }] }));
      return {
        packages: [...packages, { id: "app", name: "pullcept", version: "0.1.0", license: "Apache-2.0", source: null, manifest_path: join(home, "Cargo.toml") }],
        resolve: {
          root: "app",
          nodes: [
            { id: "app", deps: [...deps(crates, null), ...deps(dev, "dev")] },
            ...packages.map((one) => ({ id: one.id, deps: [] })),
          ],
        },
      };
    };
    const names = (crates) => collect(meta(crates)).map((one) => `${one.name} ${one.license}`);

    // Every AND term needs an allowed OR choice; `/` reads as OR.
    assert.deepEqual(
      names([
        { name: "either", license: "MIT OR Apache-2.0", licenceFile: "LICENSE-MIT" },
        { name: "slash", license: "MIT/Apache-2.0", licenceFile: "LICENSE" },
        { name: "both", license: "(MIT OR Apache-2.0) AND Unicode-3.0", licenceFile: "COPYING" },
        { name: "pick-one", license: "GPL-3.0 OR MIT", licenceFile: "LICENSE.txt" },
      ]),
      ["both (MIT OR Apache-2.0) AND Unicode-3.0", "either MIT OR Apache-2.0", "pick-one GPL-3.0 OR MIT", "slash MIT/Apache-2.0"],
    );
    assert.throws(() => names([{ name: "copyleft", license: "GPL-3.0", licenceFile: "LICENSE" }]), /copyleft@1\.0\.0: licence GPL-3\.0 is not allowed/);
    assert.throws(() => names([{ name: "half", license: "MIT AND GPL-3.0", licenceFile: "LICENSE" }]), /half@1\.0\.0: licence MIT AND GPL-3\.0 is not allowed/);
    assert.throws(() => names([{ name: "unknown", license: undefined, licenceFile: "LICENSE" }]), /unknown@1\.0\.0: licence undefined is not allowed/);

    // MPL-2.0 only for the five crates named, used unmodified.
    for (const name of ["cssparser", "cssparser-macros", "dtoa-short", "option-ext", "selectors"]) {
      // selectors ships no licence file; its text is kept in scripts/rust-licences/.
      const licenceFile = name === "selectors" ? undefined : "LICENSE";
      assert.deepEqual(names([{ name, license: "MPL-2.0", licenceFile }]), [`${name} MPL-2.0`]);
    }
    assert.throws(() => names([{ name: "other-mpl", license: "MPL-2.0", licenceFile: "LICENSE" }]), /other-mpl@1\.0\.0: licence MPL-2\.0 is not allowed/);

    // No licence file stops the run, except a crate named with its text in scripts/rust-licences/.
    assert.throws(() => names([{ name: "bare", license: "MIT" }]), /bare@1\.0\.0 ships no licence file/);
    const [webview] = collect(meta([{ name: "webview2-com", license: "MIT" }]));
    assert.equal(webview.text, read("../../scripts/rust-licences/webview2-rs.txt").trim());

    // Only normal dependencies are walked: a dev-dependency is not shipped.
    assert.deepEqual(names([{ name: "shipped", license: "MIT", licenceFile: "LICENSE" }], [{ name: "dev-only", license: "GPL-3.0" }]), ["shipped MIT"]);
  } finally {
    rmSync(home, { recursive: true, force: true });
  }
});

test("the installer carries Pullcept's own LICENSE beside the notices (third-party-notices R-5)", () => {
  const resources = JSON.parse(read("../../src-tauri/tauri.conf.json")).bundle.resources;
  assert.deepEqual(resources, {
    "../LICENSE": "LICENSE",
    "../NOTICE.txt": "NOTICE.txt",
    "../THIRD-PARTY-NOTICES.txt": "THIRD-PARTY-NOTICES.txt",
    "../THIRD-PARTY-NOTICES-RUST.txt": "THIRD-PARTY-NOTICES-RUST.txt",
  });
  assert.match(read("../../LICENSE"), /Apache License\s+Version 2\.0/);
});
