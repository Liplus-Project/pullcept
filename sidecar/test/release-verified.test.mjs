// The verified release script (ci-cd R-5, #734), run against a fake `gh`: no
// request reaches GitHub. Each test names what the release does or refuses.
//
// Run: npm run sidecar:test
import { test } from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { cleanup, release, ReleaseError } from "../../scripts/release-verified.mjs";

const REPO = "owner/pullcept";
const COMMIT = "0123456789abcdef0123456789abcdef01234567";
const NSIS = Buffer.from("nsis installer bytes");
const MSI = Buffer.from("msi installer bytes");
const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");

/**
 * A fake `gh` over a made-up repository. `state` shapes what it answers; every
 * call is recorded as its argument list.
 */
function fakeGh(state = {}) {
  const calls = [];
  const s = {
    tags: [],
    releases: [],
    runs: [{ id: 42, head_sha: COMMIT, event: "push", head_branch: "main", conclusion: "success", html_url: "https://example.test/run/42" }],
    artifacts: [{ name: `pullcept-installers-${COMMIT}`, expired: false }],
    files: { "nsis/pullcept_0.1.7_x64-setup.exe": NSIS, "msi/pullcept_0.1.7_x64_en-US.msi": MSI },
    failUpload: false,
    ...state,
  };
  const gh = (args) => {
    calls.push(args);
    const [cmd, ...rest] = args;
    if (cmd === "run" && rest[0] === "download") {
      const dir = rest[rest.indexOf("-D") + 1];
      for (const [path, bytes] of Object.entries(s.files)) {
        mkdirSync(join(dir, path, ".."), { recursive: true });
        writeFileSync(join(dir, path), bytes);
      }
      return "";
    }
    const method = rest.includes("--method") ? rest[rest.indexOf("--method") + 1] : "GET";
    const url = rest.find((arg) => arg.startsWith("repos/") || arg.startsWith("https://"));
    if (method === "GET" && url.includes("/git/matching-refs/tags/")) return JSON.stringify(s.tags.map((tag) => ({ ref: `refs/tags/${tag}` })));
    if (method === "GET" && url.startsWith(`repos/${REPO}/releases?`)) return s.releases.join("\n");
    if (method === "GET" && url.includes("/actions/workflows/ci.yml/runs?")) return JSON.stringify({ workflow_runs: s.runs });
    if (method === "GET" && url.includes("/artifacts?name=")) return JSON.stringify({ artifacts: s.artifacts });
    if (method === "POST" && url === `repos/${REPO}/releases`) return JSON.stringify({ id: 7, draft: true });
    if (method === "POST" && url.startsWith("https://uploads.github.com/")) {
      if (s.failUpload) throw new Error("upload failed");
      const path = rest[rest.indexOf("--input") + 1];
      const name = path.endsWith(".msi") ? MSI : NSIS;
      return JSON.stringify({ digest: `sha256:${hash(name)}` });
    }
    if (method === "PATCH") return JSON.stringify({ id: 7, draft: false, html_url: "https://example.test/release" });
    if (method === "GET" && url === `repos/${REPO}/releases/7`) return `${s.stillDraft ?? true}\n`;
    if (method === "DELETE") return "";
    throw new Error(`unexpected gh call: ${args.join(" ")}`);
  };
  return { gh, calls };
}

const kinds = (calls) =>
  calls.map(([cmd, ...rest]) => {
    if (cmd === "run") return "download";
    const method = rest.includes("--method") ? rest[rest.indexOf("--method") + 1] : "GET";
    if (method === "POST" && rest.includes(`repos/${REPO}/releases`)) return "draft";
    if (method === "POST") return "upload";
    if (method === "PATCH") return "publish";
    if (method === "DELETE") return "delete";
    return "read";
  });

function withDir(fn) {
  const dir = mkdtempSync(join(tmpdir(), "release-verified-"));
  try {
    return fn(dir);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

const inputs = (over = {}) => ({ tag: "v0.1.7", commit: COMMIT, nsisSha256: hash(NSIS), msiSha256: `sha256:${hash(MSI).toUpperCase()}`, summary: "概要", ...over });

test("release: matching installers are attached to a draft, and the draft is published as Latest only after both", () => {
  withDir((workDir) => {
    const { gh, calls } = fakeGh();
    const published = release({ gh, repo: REPO, workDir, log: () => {}, ...inputs() });
    assert.equal(published.draft, false);
    assert.deepEqual(kinds(calls), ["read", "read", "read", "read", "download", "draft", "upload", "upload", "publish"]);
    const draft = calls.find((args) => kinds([args])[0] === "draft");
    for (const field of ["tag_name=v0.1.7", `target_commitish=${COMMIT}`, "body=概要"]) assert.ok(draft.includes(field), field);
    assert.ok(draft.includes("draft=true") && draft.includes("generate_release_notes=true"));
    const publish = calls.at(-1);
    assert.ok(publish.includes("draft=false") && publish.includes("make_latest=true"));
    assert.ok(calls.find((args) => args[0] === "run").includes(`pullcept-installers-${COMMIT}`), "the artifact of that commit");
    const runsQuery = calls.find((args) => args.some((arg) => arg.includes("/runs?")));
    assert.ok(runsQuery.some((arg) => arg.includes(`head_sha=${COMMIT}`) && arg.includes("event=push") && arg.includes("branch=main") && arg.includes("status=success")));
    assert.equal(existsSync(join(workDir, "release-draft-id")), false, "no draft marker is left");
  });
});

for (const [label, state, over, reason] of [
  ["the tag already exists", { tags: ["v0.1.7"] }, {}, /already exists/],
  ["a release or draft already carries the tag", { releases: ["v0.1.6", "v0.1.7"] }, {}, /already exists/],
  ["no successful push-to-main CI run exists for the commit", { runs: [] }, {}, /no successful CI run/],
  ["the run has no installers artifact", { artifacts: [] }, {}, /has no artifact/],
  ["the artifact has expired", { artifacts: [{ name: `pullcept-installers-${COMMIT}`, expired: true }] }, {}, /expired/],
  ["an installer is missing", { files: { "msi/pullcept_0.1.7_x64_en-US.msi": MSI } }, {}, /one NSIS .* and one MSI/],
  ["the NSIS SHA-256 does not match the acceptance record", {}, { nsisSha256: "f".repeat(64) }, /NSIS .* has SHA-256/],
  ["the MSI SHA-256 does not match the acceptance record", {}, { msiSha256: "0".repeat(64) }, /MSI .* has SHA-256/],
  ["the installers are of another version", {}, { tag: "v0.1.8" }, /not version 0\.1\.8/],
  ["the commit is not a full SHA", {}, { commit: "0123456" }, /40-digit/],
  ["the SHA-256 input is malformed", {}, { msiSha256: "xyz" }, /not a SHA-256/],
]) {
  test(`release: publishes nothing and creates no draft when ${label}`, () => {
    withDir((workDir) => {
      const { gh, calls } = fakeGh(state);
      assert.throws(() => release({ gh, repo: REPO, workDir, log: () => {}, ...inputs(over) }), (error) => error instanceof ReleaseError && reason.test(error.message));
      assert.deepEqual(kinds(calls).filter((kind) => kind !== "read" && kind !== "download"), [], "no draft, upload or publish");
    });
  });
}

test("release: a failed attach deletes the draft and publishes nothing", () => {
  withDir((workDir) => {
    const { gh, calls } = fakeGh({ failUpload: true });
    assert.throws(() => release({ gh, repo: REPO, workDir, log: () => {}, ...inputs() }), /upload failed/);
    const done = kinds(calls).filter((kind) => kind !== "read");
    assert.deepEqual(done, ["download", "draft", "upload", "delete"]);
    assert.equal(existsSync(join(workDir, "release-draft-id")), false);
  });
});

test("cleanup: deletes a draft a killed run left, and never a published release", () => {
  withDir((workDir) => {
    assert.equal(cleanup({ gh: fakeGh().gh, repo: REPO, workDir, log: () => {} }), false, "nothing to do without a marker");
    writeFileSync(join(workDir, "release-draft-id"), "7");
    const draft = fakeGh();
    assert.equal(cleanup({ gh: draft.gh, repo: REPO, workDir, log: () => {} }), true);
    assert.deepEqual(kinds(draft.calls), ["read", "delete"]);
    writeFileSync(join(workDir, "release-draft-id"), "7");
    const live = fakeGh({ stillDraft: false });
    assert.equal(cleanup({ gh: live.gh, repo: REPO, workDir, log: () => {} }), false);
    assert.deepEqual(kinds(live.calls), ["read"]);
  });
});
