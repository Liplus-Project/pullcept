// The CI build and the release as the workflows write them (#677, #734). Each test names
// the ci-cd requirement it checks. The workflows themselves are not run here
// (the lock check of R-7 is, on a made-up repository): the test reads .github/workflows/*.yml and checks that the steps the
// requirement names are there, in order, on the runner and trigger it names.
//
// Run: npm run sidecar:test
import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { MSI_LANGUAGES } from "../../scripts/release-verified.mjs";

// LF, whatever the checkout wrote.
const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8").replace(/\r\n?/g, "\n");
const CI = read("../../.github/workflows/ci.yml");
const CD = read("../../.github/workflows/cd.yml");
const SCRIPTS = JSON.parse(read("../../package.json")).scripts;

/** A workflow's jobs: id -> { text, steps }, each step its own text with `name`, `run` and `dir` read out. */
function jobs(workflow) {
  const lines = workflow.slice(workflow.indexOf("\njobs:\n") + "\njobs:\n".length).split("\n");
  const found = {};
  let current;
  for (const line of lines) {
    const head = line.match(/^ {2}([\w-]+):\s*$/);
    if (head) found[(current = head[1])] = [];
    else if (current) found[current].push(line);
  }
  return Object.fromEntries(
    Object.entries(found).map(([id, body]) => {
      const text = body.join("\n");
      const steps = text
        .split(/^ {6}- /m)
        .slice(1)
        .map((step) => {
          const run = step.match(/^(?: {8})?run: \|\n((?: {10}.*\n?)+)/m)?.[1].replace(/^ {10}/gm, "").trim() ?? step.match(/run: (.+)/)?.[1].trim();
          return {
            text: step,
            name: step.match(/name: (.+)/)?.[1].trim(),
            uses: step.match(/^uses: (.+)/)?.[1].trim(),
            run,
            dir: step.match(/working-directory: (.+)/)?.[1].trim(),
          };
        });
      return [id, { text, steps }];
    }),
  );
}

/** The index of the one step `match` accepts, failing when none or several do. */
function stepIndex(job, label, match) {
  const hits = job.steps.flatMap((step, index) => (match(step) ? [index] : []));
  assert.equal(hits.length, 1, `exactly one step ${label} (found ${hits.length})`);
  return hits[0];
}

/** The steps' indexes in the order given, asserting they run in that order. */
function inOrder(job, matchers) {
  const at = matchers.map(([label, match]) => [label, stepIndex(job, label, match)]);
  for (let i = 1; i < at.length; i++) assert.ok(at[i - 1][1] < at[i][1], `${at[i - 1][0]} runs before ${at[i][0]}`);
  return at.map(([, index]) => index);
}

const runs = (command) => (step) => step.run === command;

test("ci-cd R-1: CI runs every check the requirement names on Windows, on push to main and on pull requests to main", () => {
  assert.match(CI, /^on:\n {2}push:\n {4}branches: \[main\]\n {2}pull_request:\n {4}branches: \[main\]\n/m);
  const { check } = jobs(CI);
  assert.match(check.text, /^ {4}runs-on: windows-latest$/m);

  // The steps run in the order the requirement lists them.
  inOrder(check, [
    ["installs with npm ci", runs("npm ci")],
    ["type-checks and builds the frontend", runs("npm run build")],
    ["type-checks the sidecar", runs("npm run sidecar:check")],
    ["tests the sidecar", runs("npm run sidecar:test")],
    ["bundles the sidecar", runs("npm run sidecar:bundle")],
    [
      "tests the bundled sidecar on the shipped Node.js",
      (step) => /node --test sidecar\/test\/round-trip\.test\.mjs sidecar\/test\/webhook-bridge\.test\.mjs/.test(step.run ?? ""),
    ],
    ["tests the HTML preview in Edge", runs("npm run preview:test")],
    ["checks src-tauri compiles for x86_64-pc-windows-gnu", (step) => step.dir === "src-tauri" && step.run === "cargo check --target x86_64-pc-windows-gnu"],
  ]);
  assert.equal(SCRIPTS.build, "tsc && vite build");
  assert.equal(SCRIPTS["sidecar:check"], "tsc -p sidecar/tsconfig.json");
  assert.match(SCRIPTS["preview:test"], /tests\/html-preview\.browser\.test\.mjs/);

  // The bundled run points the tests at sidecar/dist and the pinned node.exe.
  const bundled = check.steps[stepIndex(check, "tests the bundled sidecar", (step) => /PULLCEPT_TEST_SIDECAR_DIR/.test(step.run ?? ""))].run;
  assert.match(bundled, /\$env:PULLCEPT_TEST_SIDECAR_DIR = \(Resolve-Path sidecar\/dist\)\.Path/);
  assert.match(bundled, /\$env:PULLCEPT_TEST_NODE = \(Get-Item src-tauri\/binaries\/node-\*\.exe/);
  assert.match(bundled, /node --test .*\n\s*if \(\$LASTEXITCODE -ne 0\) \{ exit \$LASTEXITCODE \}/);

  // Every crate under crates/ that has tests, none of them tied to tauri, has its own cargo test.
  const crates = readdirSync(new URL("../../crates/", import.meta.url)).filter((name) => {
    const src = new URL(`../../crates/${name}/src/`, import.meta.url);
    const tests = new URL(`../../crates/${name}/tests/`, import.meta.url);
    const sources = (dir) => (existsSync(dir) ? readdirSync(dir, { recursive: true }).filter((file) => file.endsWith(".rs")).map((file) => readFileSync(new URL(file.replaceAll("\\", "/"), dir), "utf8")) : []);
    return [...sources(src), ...sources(tests)].some((text) => text.includes("#[test]"));
  });
  assert.ok(crates.length >= 10, "the crates were read");
  for (const name of crates) {
    assert.doesNotMatch(read(`../../crates/${name}/Cargo.toml`), /^tauri\b/m, `crates/${name} does not depend on tauri`);
    stepIndex(check, `tests crates/${name}`, (step) =>
      (step.dir === `crates/${name}` && step.run === "cargo test") || step.run === `cargo test --manifest-path crates/${name}/Cargo.toml`,
    );
  }

  // The patched portable-pty's ConPTY exit, the pinned Codex CLI, and the large icon.
  stepIndex(check, "tests the patched ConPTY exit", (step) => step.dir === "portable-pty-patch" && step.run === "cargo test --test conpty_exit");
  inOrder(check, [
    ["installs the Codex CLI at a pinned version", (step) => /^npm install --prefix \.artifacts\/native-cli .*@openai\/codex@\d+\.\d+\.\d+$/.test(step.run ?? "")],
    ["runs the native Codex seat requirements", runs("node scripts/test-tauri-codex.mjs")],
    ["runs the shared native threads", runs("node scripts/test-codex-shared.mjs")],
  ]);
  assert.match(read("../../scripts/test-tauri-codex.mjs"), /OPENAI_API_KEY\|CODEX_API_KEY/, "the seat requirements run without an API key");
  stepIndex(check, "checks the large icon", runs("cargo run --locked --manifest-path scripts/window-icon-check/Cargo.toml"));

  // A failing step fails the job: nothing is let through.
  assert.doesNotMatch(CI, /continue-on-error/);
  assert.ok(!check.steps.some((step) => /^ {8}if:/m.test(step.text)), "no step of check is conditional");
});

test("ci-cd R-2: the webhook bridge test runs again as its own job on Node 24", () => {
  const { "bridge-node24": job } = jobs(CI);
  assert.ok(job, "the bridge-node24 job exists");
  assert.match(job.text, /^ {4}runs-on: windows-latest$/m);
  const node = job.steps[stepIndex(job, "sets up Node.js", (step) => step.uses?.startsWith("actions/setup-node@"))];
  assert.match(node.text, /node-version: "24"/);
  inOrder(job, [
    ["installs with npm ci", runs("npm ci")],
    ["tests the webhook bridge", runs("node --test sidecar/test/webhook-bridge.test.mjs")],
  ]);
  assert.doesNotMatch(job.text, /^ {4}if:/m, "the job runs on every CI trigger");
});

test("ci-cd R-3: the CI gate waits on every other job and fails unless each succeeded", () => {
  const all = jobs(CI);
  const gate = all.CI;
  assert.ok(gate, "the CI job exists");
  assert.match(gate.text, /^ {4}if: always\(\)$/m, "the gate runs even when a job it waits on failed");
  const needs = gate.text.match(/^ {4}needs: \[(.+)\]$/m)?.[1].split(",").map((one) => one.trim());
  const others = Object.keys(all).filter((id) => id !== "CI");
  assert.deepEqual([...needs].sort(), [...others].sort(), "the gate waits on every other job");
  assert.deepEqual([...others].sort(), ["bridge-node24", "check", "installer"]);
  const script = gate.steps[0].run;
  for (const id of needs) assert.ok(script.includes(`"\${{ needs.${id}.result }}" != "success"`), `the gate fails unless ${id} succeeded`);
  assert.match(script, /\bexit 1\b/);
});

test("ci-cd R-4: CI follows stable Rust, and the Rust caches are keyed by the installed version", () => {
  for (const [file, workflow] of [["ci.yml", CI]]) {
    const rust = Object.values(jobs(workflow)).filter((job) => job.steps.some((step) => step.uses?.startsWith("dtolnay/rust-toolchain@")));
    assert.ok(rust.length > 0, `${file} installs Rust`);
    for (const job of rust) {
      inOrder(job, [
        ["installs stable Rust", (step) => step.uses === "dtolnay/rust-toolchain@stable" && /^ +id: rust$/m.test(step.text) && !/ toolchain: (?!stable-)/.test(step.text)],
        ["restores the Rust cache of that version", (step) => step.uses?.startsWith("actions/cache@") && /~\/\.cargo\/registry/.test(step.text)],
      ]);
      const caches = job.steps.filter((step) => step.uses?.startsWith("actions/cache@") && /~\/\.cargo\/registry/.test(step.text));
      for (const step of caches) {
        assert.match(step.text, /^ +key: .*\$\{\{ steps\.rust\.outputs\.cachekey \}\}/m, `${file}'s Rust cache key carries the version`);
        assert.match(step.text, /^ +restore-keys: .*\$\{\{ steps\.rust\.outputs\.cachekey \}\}/m, `${file} restores only caches of the same version`);
      }
    }
    assert.doesNotMatch(workflow, /RUST_TOOLCHAIN|cargo \+/, `${file} runs no other toolchain`);
  }
  // The tauri build passes on that Rust: the installer job builds it.
  const { installer } = jobs(CI);
  inOrder(installer, [
    ["installs stable Rust", (step) => step.uses === "dtolnay/rust-toolchain@stable"],
    ["builds the app with tauri", runs("npm run tauri:build")],
  ]);
});

test("ci-cd R-5: the release is started by hand, builds nothing and runs the verified release script", () => {
  assert.match(CD, /^on:\n {2}workflow_dispatch:\n {4}inputs:\n/m);
  const triggers = CD.match(/^on:\n((?: .*\n|\n)*)/m)[1].match(/^ {2}[\w-]+:/gm);
  assert.deepEqual(triggers, ["  workflow_dispatch:"], "nothing but a dispatch starts it");
  for (const input of ["tag", "acceptance_record", "summary"]) {
    assert.match(CD, new RegExp(`^ {6}${input}:\\n(?: {8}.*\\n)*? {8}required: true$`, "m"), `the ${input} input is required`);
  }
  const all = jobs(CD);
  assert.deepEqual(Object.keys(all), ["release"]);
  const { release } = all;
  assert.match(release.text, /^ {6}contents: write$/m);
  assert.match(release.text, /^ {6}actions: read$/m);
  // No build: the installers come from CI's artifact, never from this run.
  assert.doesNotMatch(CD, /tauri:build|check-bundle|rust-toolchain|npm ci|gh release upload/);
  const [, run, cleanup] = inOrder(release, [
    ["checks out the script", (step) => step.uses?.startsWith("actions/checkout@")],
    ["runs the verified release", runs("node scripts/release-verified.mjs")],
    ["deletes a draft a killed run left", runs("node scripts/release-verified.mjs cleanup")],
  ]);
  // Inputs reach the script through the environment, never spliced into the command.
  const step = release.steps[run];
  for (const [env, input] of [["TAG", "tag"], ["ACCEPTANCE_RECORD", "acceptance_record"], ["SUMMARY", "summary"]]) {
    assert.match(step.text, new RegExp(`^ +${env}: \\$\\{\\{ inputs\\.${input} \\}\\}$`, "m"));
  }
  assert.doesNotMatch(step.run, /inputs\./);
  // The commit and the SHA-256 come from the acceptance record, never from whoever starts the run.
  assert.doesNotMatch(CD, /^ {6}(commit|\w*sha256\w*):/m);
  assert.doesNotMatch(step.text, /continue-on-error|if:/, "a failed match stops the job");
  assert.match(release.steps[cleanup].text, /if: \$\{\{ failure\(\) \|\| cancelled\(\) \}\}/);
});

test("ci-cd R-6: push-to-main runs keep the installers artifact longer than pull request runs", () => {
  const { installer } = jobs(CI);
  const keep = installer.steps[stepIndex(installer, "keeps the installers", (step) => /uses: actions\/upload-artifact@/.test(step.text))];
  assert.match(keep.text, /name: pullcept-installers-\$\{\{ github\.sha \}\}/);
  assert.match(keep.text, /retention-days: \$\{\{ github\.event_name == 'push' && 30 \|\| 7 \}\}/);
  assert.match(keep.text, /if-no-files-found: error/);
});

test("ci-cd R-9: the setup asks for English or Japanese, English first, and an MSI is built in each", () => {
  const { windows } = JSON.parse(read("../../src-tauri/tauri.conf.json")).bundle;
  assert.deepEqual(windows.nsis.languages, ["English", "Japanese"]);
  assert.equal(windows.nsis.displayLanguageSelector, true);
  assert.deepEqual(windows.wix.language, ["en-US", "ja-JP"]);
  assert.deepEqual(MSI_LANGUAGES, windows.wix.language, "the bundle check and the release expect the MSIs that are built");
});

test("ci-cd R-9: the setup asks for the language even where an earlier version was installed", () => {
  const { installerHooks } = JSON.parse(read("../../src-tauri/tauri.conf.json")).bundle.windows.nsis;
  // Tauri resolves the path from src-tauri.
  assert.match(read(`../../src-tauri/${installerHooks}`), /^!define MUI_LANGDLL_ALWAYSSHOW$/m);
});

test("ci-cd R-7: CI checks the Cargo.lock files before any other cargo step", () => {
  const { check } = jobs(CI);
  const at = stepIndex(check, "checks the Cargo.lock files", runs("node scripts/check-cargo-locks.mjs"));
  assert.ok(at > stepIndex(check, "installs Rust", (step) => step.uses?.startsWith("dtolnay/rust-toolchain@")), "Rust is installed first");
  // npm scripts and node scripts start cargo too, so nothing else runs before it.
  assert.equal(check.steps.findIndex((step) => step.run), at, "no command runs before the lock check");
});

test("ci-cd R-7: the lock check finds every tracked Cargo.lock itself and names the ones that are out of date", () => {
  const root = mkdtempSync(join(tmpdir(), "pullcept-locks-"));
  const put = (path, text) => {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  };
  const crate = (path, name, dependencies = "") => {
    put(`${path}/Cargo.toml`, `[package]\nname = "${name}"\nversion = "0.1.0"\nedition = "2021"\n\n[workspace]\n\n[dependencies]\n${dependencies}`);
    put(`${path}/src/lib.rs`, "");
  };
  const check = () => spawnSync(process.execPath, [fileURLToPath(new URL("../../scripts/check-cargo-locks.mjs", import.meta.url)), root], { encoding: "utf8" });
  try {
    execFileSync("git", ["init", "-q"], { cwd: root });
    assert.equal(check().status, 1, "finding no lock at all is a failure");

    // app -> middle by path; alone stands by itself, deeper in the tree.
    crate("leaf", "leaf");
    crate("middle", "middle");
    crate("app", "app", 'middle = { path = "../middle" }\n');
    crate("tools/deep/alone", "alone");
    for (const path of ["middle", "app", "tools/deep/alone"]) {
      execFileSync("cargo", ["generate-lockfile", "--offline", "--manifest-path", join(root, path, "Cargo.toml")], { stdio: "ignore" });
    }
    execFileSync("git", ["-c", "core.autocrlf=false", "add", "."], { cwd: root });
    const current = check();
    assert.equal(current.status, 0, current.stderr);
    for (const path of ["middle", "app", "tools/deep/alone"]) assert.match(current.stdout, new RegExp(`^ok   ${path}/Cargo\\.lock$`, "m"));

    // middle gains a dependency and neither its lock nor app's follows (#751).
    crate("middle", "middle", 'leaf = { path = "../leaf" }\n');
    const before = readFileSync(join(root, "app/Cargo.lock"), "utf8");
    const stale = check();
    assert.equal(stale.status, 1);
    assert.match(stale.stderr, /^FAIL middle\/Cargo\.lock$/m);
    assert.match(stale.stderr, /^FAIL app\/Cargo\.lock$/m);
    assert.match(stale.stdout, /^ok   tools\/deep\/alone\/Cargo\.lock$/m);
    assert.equal(readFileSync(join(root, "app/Cargo.lock"), "utf8"), before, "the check does not rewrite the lock");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
